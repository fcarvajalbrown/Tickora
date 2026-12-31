import argparse
import json
import math
import struct
import sys
from pathlib import Path

JSON_CHUNK = 0x4E4F534A
BIN_CHUNK = 0x004E4942
FLOAT = 5126
HIPS = 1.01
KEYS = 24
PARTS = {
    "leg_left": ("creature_leg", (0.0, 0.0, -0.10)),
    "leg_right": ("creature_leg", (0.0, 0.0, 0.10)),
    "body": ("creature_body", (0.0, -HIPS, 0.0)),
    "head": ("creature_head", (0.27, 0.75, 0.0)),
    "arm_left": ("creature_arm", (0.09, 0.49, -0.20)),
    "arm_right": ("creature_arm", (0.09, 0.49, 0.20)),
}


def read(path):
    data = path.read_bytes()
    length = struct.unpack_from("<I", data, 12)[0]
    document = json.loads(data[20:20 + length])
    return document, data[28 + length:]


def aligned(data):
    return data + b"\0" * (-len(data) % 4)


class Writer:
    def __init__(self):
        self.document = {
            "asset": {"version": "2.0", "generator": "walker"},
            "scene": 0,
            "scenes": [{"nodes": [0]}],
            "nodes": [{"name": "hips", "translation": [0.0, HIPS, 0.0], "children": []}],
            "meshes": [],
            "materials": [],
            "accessors": [],
            "bufferViews": [],
            "animations": [],
        }
        self.data = b""

    def view(self, data, target=None):
        self.data = aligned(self.data)
        view = {"buffer": 0, "byteOffset": len(self.data), "byteLength": len(data)}
        if target:
            view["target"] = target
        self.data += data
        self.document["bufferViews"].append(view)
        return len(self.document["bufferViews"]) - 1

    def material(self, material):
        known = self.document["materials"]
        for at, other in enumerate(known):
            if other["name"] == material["name"]:
                return at
        known.append(material)
        return len(known) - 1

    def mesh(self, folder, name):
        for at, mesh in enumerate(self.document["meshes"]):
            if mesh["name"] == name:
                return at
        part, data = read(folder / f"{name}.glb")

        def accessor(at):
            taken = dict(part["accessors"][at])
            view = part["bufferViews"][taken["bufferView"]]
            start = view.get("byteOffset", 0)
            taken["bufferView"] = self.view(data[start:start + view["byteLength"]], view.get("target"))
            self.document["accessors"].append(taken)
            return len(self.document["accessors"]) - 1

        primitives = [
            {
                "attributes": {kind: accessor(at) for kind, at in primitive["attributes"].items()},
                "indices": accessor(primitive["indices"]),
                "material": self.material(part["materials"][primitive["material"]]),
            }
            for primitive in part["meshes"][0]["primitives"]
        ]
        self.document["meshes"].append({"name": name, "primitives": primitives})
        return len(self.document["meshes"]) - 1

    def node(self, name, mesh, at):
        self.document["nodes"].append({"name": name, "mesh": mesh, "translation": list(at)})
        node = len(self.document["nodes"]) - 1
        self.document["nodes"][0]["children"].append(node)
        return node

    def floats(self, rows):
        kind = {1: "SCALAR", 3: "VEC3", 4: "VEC4"}[len(rows[0])]
        data = b"".join(struct.pack(f"<{len(row)}f", *row) for row in rows)
        accessor = {"bufferView": self.view(data), "componentType": FLOAT, "count": len(rows), "type": kind}
        if kind == "SCALAR":
            accessor["min"], accessor["max"] = list(min(rows)), list(max(rows))
        self.document["accessors"].append(accessor)
        return len(self.document["accessors"]) - 1

    def clip(self, name, seconds, tracks):
        times = self.floats([(seconds * key / KEYS,) for key in range(KEYS + 1)])
        samplers, channels = [], []
        for (node, path), pose in tracks.items():
            rows = [pose(key / KEYS) for key in range(KEYS + 1)]
            samplers.append({"input": times, "output": self.floats(rows), "interpolation": "LINEAR"})
            channels.append({"sampler": len(samplers) - 1, "target": {"node": node, "path": path}})
        self.document["animations"].append({"name": name, "samplers": samplers, "channels": channels})

    def write(self, path):
        data = aligned(self.data)
        self.document["buffers"] = [{"byteLength": len(data)}]
        text = json.dumps(self.document, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        chunks = struct.pack("<II", len(text), JSON_CHUNK) + text + struct.pack("<II", len(data), BIN_CHUNK) + data
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks)


def turned(pitch, roll=0.0):
    half_pitch, half_roll = math.radians(pitch) / 2, math.radians(roll) / 2
    sp, cp, sr, cr = math.sin(half_pitch), math.cos(half_pitch), math.sin(half_roll), math.cos(half_roll)
    return (cp * sr, sp * sr, sp * cr, cp * cr)


def going(nodes, stride, lean, reach, swing, bob):
    def wave(part):
        return math.sin(part * math.tau)

    head = PARTS["head"][1]
    tracks = {
        (0, "translation"): lambda part: (0.0, HIPS + bob * math.cos(2 * part * math.tau), 0.0),
        (0, "rotation"): lambda part: turned(-lean, 2 * wave(part)),
        (nodes["leg_left"], "rotation"): lambda part: turned(stride * wave(part) + lean),
        (nodes["leg_right"], "rotation"): lambda part: turned(-stride * wave(part) + lean),
        (nodes["head"], "translation"): lambda part: head,
        (nodes["head"], "rotation"): lambda part: turned(lean - 6, 8 * wave(part)),
    }
    for side, name in ((-1, "arm_left"), (1, "arm_right")):
        tracks[nodes[name], "rotation"] = lambda part, side=side: turned(
            reach + lean - swing * side * wave(part), -7 * side
        )
    return tracks


def standing(nodes):
    def breath(part):
        return math.sin(part * math.tau)

    x, y, z = PARTS["head"][1]
    tracks = {
        (0, "translation"): lambda part: (0.0, HIPS, 0.0),
        (0, "rotation"): lambda part: turned(0.0),
        (nodes["leg_left"], "rotation"): lambda part: turned(3.0),
        (nodes["leg_right"], "rotation"): lambda part: turned(-3.0),
        (nodes["head"], "translation"): lambda part: (x, y + 0.01 * breath(part), z),
        (nodes["head"], "rotation"): lambda part: turned(3 * breath(part) - 6, 4 * breath(part)),
    }
    for side, name in ((-1, "arm_left"), (1, "arm_right")):
        tracks[nodes[name], "rotation"] = lambda part, side=side: turned(6 + 2 * breath(part), -7 * side)
    return tracks


def main(argv=None):
    parser = argparse.ArgumentParser(description="Join the body, head, arms and legs of the starter's creature into one model with the animations still, walk and run.")
    parser.add_argument("--parts", type=Path, required=True, help="folder with creature_body.glb, creature_head.glb, creature_arm.glb and creature_leg.glb")
    parser.add_argument("--out", type=Path, required=True, help="the GLB to write")
    args = parser.parse_args(argv)
    writer = Writer()
    nodes = {name: writer.node(name, writer.mesh(args.parts, mesh), at) for name, (mesh, at) in PARTS.items()}
    writer.clip("still", 3.0, standing(nodes))
    writer.clip("walk", 1.2, going(nodes, stride=26, lean=2, reach=6, swing=16, bob=0.02))
    writer.clip("run", 0.6, going(nodes, stride=46, lean=16, reach=50, swing=24, bob=0.05))
    writer.write(args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
