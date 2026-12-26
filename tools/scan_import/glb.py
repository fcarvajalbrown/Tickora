import json
import struct
from pathlib import Path, PurePosixPath
from urllib.parse import unquote

import numpy as np

FORMATS = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
JSON_CHUNK, BINARY_CHUNK = 0x4E4F534A, 0x004E4942
DECIMALS = 6
MOST_SHORT = 65535
PLAIN = 8


def inside(folder, uri):
    name = unquote(uri)
    path = PurePosixPath(name)
    if path.is_absolute() or ".." in path.parts or "\\" in name or ":" in name:
        raise ValueError(f"{uri!r} is not a file beside the model")
    return folder / Path(*path.parts)


def node_matrix(node):
    if "matrix" in node:
        return np.array(node["matrix"], dtype=float).reshape(4, 4).T
    x, y, z, w = node.get("rotation", [0.0, 0.0, 0.0, 1.0])
    turn = np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])
    matrix = np.eye(4)
    matrix[:3, :3] = turn * np.array(node.get("scale", [1.0, 1.0, 1.0]))
    matrix[:3, 3] = node.get("translation", [0.0, 0.0, 0.0])
    return matrix


class Source:
    def __init__(self, path):
        self.folder = path.parent
        data = path.read_bytes()
        self.binary = None
        if data[:4] == b"glTF":
            at = 12
            while at < len(data):
                length, kind = struct.unpack_from("<II", data, at)
                body = data[at + 8:at + 8 + length]
                if kind == JSON_CHUNK:
                    self.document = json.loads(body)
                elif kind == BINARY_CHUNK:
                    self.binary = body
                at += 8 + length
        else:
            self.document = json.loads(data)
        self.buffers = [self.binary if "uri" not in buffer else inside(self.folder, buffer["uri"]).read_bytes() for buffer in self.document["buffers"]]

    def values(self, index):
        accessor = self.document["accessors"][index]
        if "sparse" in accessor or "bufferView" not in accessor:
            raise ValueError("holds sparse data, which is not read")
        view = self.document["bufferViews"][accessor["bufferView"]]
        kind, width = np.dtype(FORMATS[accessor["componentType"]]).newbyteorder("<"), WIDTHS[accessor["type"]]
        stride = view.get("byteStride", kind.itemsize * width)
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        found = np.ndarray((accessor["count"], width), kind, self.buffers[view["buffer"]], start, (stride, kind.itemsize))
        return found[:, 0].copy() if width == 1 else found.copy()

    def places(self):
        nodes = self.document["nodes"]
        stack = [(index, np.eye(4)) for index in self.document["scenes"][self.document.get("scene", 0)]["nodes"]]
        while stack:
            index, parent = stack.pop()
            node = nodes[index]
            place = parent @ node_matrix(node)
            stack.extend((child, place) for child in node.get("children", []))
            if "mesh" in node:
                yield node.get("name", ""), self.document["meshes"][node["mesh"]], place

    def corners(self, part=None):
        found = []
        for name, mesh, place in self.places():
            if part is not None and name != part:
                continue
            turn = np.linalg.inv(place[:3, :3]).T
            for primitive in mesh["primitives"]:
                if primitive.get("mode", 4) != 4:
                    raise ValueError(f"{name} holds something other than plain triangles")
                attributes = primitive["attributes"]
                points = self.values(attributes["POSITION"]).astype(float)
                order = self.values(primitive["indices"]).astype(np.int64) if "indices" in primitive else np.arange(len(points))
                if np.linalg.det(place[:3, :3]) < 0:
                    order = order.reshape(-1, 3)[:, ::-1].reshape(-1)
                normals = self.values(attributes["NORMAL"]).astype(float) @ turn.T
                corners = np.concatenate([points @ place[:3, :3].T + place[:3, 3], unit(normals), self.values(attributes["TEXCOORD_0"]).astype(float)], axis=1)
                found.append(corners[order].reshape(-1, 3, 8))
        if not found:
            raise ValueError(f"has no part {part!r}; it has {sorted(name for name, _, _ in self.places())}")
        return np.concatenate(found)

    def pictures(self, material):
        entry = next((m for m in self.document["materials"] if m.get("name") == material), None)
        if entry is None:
            raise ValueError(f"has no material {material!r}")
        metal = entry.get("pbrMetallicRoughness", {})
        asked = {"color": metal.get("baseColorTexture"), "surface": metal.get("metallicRoughnessTexture"), "bumps": entry.get("normalTexture")}
        images, textures = self.document["images"], self.document["textures"]
        pictures = {role: inside(self.folder, images[textures[slot["index"]]["source"]]["uri"]) for role, slot in asked.items() if slot}
        return pictures, metal.get("metallicFactor", 1.0), metal.get("roughnessFactor", 1.0)


def unit(vectors):
    lengths = np.linalg.norm(vectors, axis=-1, keepdims=True)
    return np.where(lengths > 1e-12, vectors / np.maximum(lengths, 1e-12), 0.0)


def shared(corners):
    rows = np.round(corners.reshape(-1, corners.shape[-1]), DECIMALS) + 0.0
    _, first, inverse = np.unique(rows, axis=0, return_index=True, return_inverse=True)
    order = np.argsort(first)
    rank = np.empty(len(order), dtype=np.int64)
    rank[order] = np.arange(len(order))
    return rows[first[order]], rank[inverse.reshape(-1)]


def painted(colors):
    levels = np.round(np.clip(colors, 0.0, 1.0) * 255.0).astype(np.uint8)
    return np.concatenate([levels, np.full((len(levels), 1), 255, dtype=np.uint8)], axis=1)


def written(name, surfaces):
    binary = bytearray()
    views, accessors, primitives, materials = [], [], [], []

    def push(values, target, component, kind, bounds=False, normalized=False):
        binary.extend(b"\0" * (-len(binary) % 4))
        views.append({"buffer": 0, "byteOffset": len(binary), "byteLength": values.nbytes, "target": target})
        binary.extend(values.tobytes())
        accessor = {"bufferView": len(views) - 1, "componentType": component, "count": len(values), "type": kind}
        if bounds:
            accessor |= {"min": values.min(axis=0).tolist(), "max": values.max(axis=0).tolist()}
        if normalized:
            accessor["normalized"] = True
        accessors.append(accessor)
        return len(accessors) - 1

    for index, (material, corners) in enumerate(sorted(surfaces.items())):
        rows, order = shared(corners)
        columns = [np.ascontiguousarray(rows[:, part]).astype("<f4") for part in (slice(0, 3), slice(3, 6), slice(6, 8))]
        short = len(rows) <= MOST_SHORT
        attributes = {meaning: push(values, 34962, 5126, kind, meaning == "POSITION") for meaning, values, kind in zip(("POSITION", "NORMAL", "TEXCOORD_0"), columns, ("VEC3", "VEC3", "VEC2"))}
        if rows.shape[1] > PLAIN:
            attributes["COLOR_0"] = push(painted(rows[:, PLAIN:]), 34962, 5121, "VEC4", normalized=True)
        indices = push(order.astype("<u2" if short else "<u4"), 34963, 5123 if short else 5125, "SCALAR")
        materials.append({"name": material, "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 1.0}})
        primitives.append({"attributes": attributes, "indices": indices, "material": index})
    binary.extend(b"\0" * (-len(binary) % 4))
    document = {
        "asset": {"version": "2.0", "generator": "scan_import"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0, "name": name}],
        "meshes": [{"name": name, "primitives": primitives}], "materials": materials, "buffers": [{"byteLength": len(binary)}], "bufferViews": views, "accessors": accessors,
    }
    body = json.dumps(document, separators=(",", ":")).encode()
    body += b" " * (-len(body) % 4)
    chunks = struct.pack("<II", len(body), JSON_CHUNK) + body + struct.pack("<II", len(binary), BINARY_CHUNK) + bytes(binary)
    return struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks
