import argparse
import json
import re
import struct
import sys
from pathlib import Path

import numpy as np

CENTIMETRES = 100.0
JSON_CHUNK = 0x4E4F534A


def document(path):
    data = path.read_bytes()
    if data[:4] != b"glTF":
        return json.loads(data)
    length, kind = struct.unpack_from("<II", data, 12)
    if kind != JSON_CHUNK:
        raise ValueError(f"{path} does not start with its description")
    return json.loads(data[20:20 + length])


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


def placed_meshes(gltf):
    nodes = gltf.get("nodes", [])
    scene = gltf["scenes"][gltf.get("scene", 0)]
    stack = [(index, np.eye(4)) for index in scene.get("nodes", [])]
    while stack:
        index, parent = stack.pop()
        node = nodes[index]
        place = parent @ node_matrix(node)
        stack.extend((child, place) for child in node.get("children", []))
        if "mesh" in node:
            yield node.get("name", ""), gltf["meshes"][node["mesh"]], place


def measure(path):
    gltf = document(path)
    accessors = gltf.get("accessors", [])
    triangles = corners = 0
    low, high = np.full(3, np.inf), np.full(3, -np.inf)
    parts = []
    for name, mesh, place in placed_meshes(gltf):
        own = 0
        for primitive in mesh["primitives"]:
            if primitive.get("mode", 4) != 4:
                raise ValueError(f"{path} holds something other than plain triangles")
            points = accessors[primitive["attributes"]["POSITION"]]
            count = accessors[primitive["indices"]]["count"] if "indices" in primitive else points["count"]
            own += count // 3
            corners += points["count"]
            box = np.array([points["min"], points["max"]])
            for pick in np.ndindex(2, 2, 2):
                corner = place @ np.append(box[list(pick), range(3)], 1.0)
                low, high = np.minimum(low, corner[:3]), np.maximum(high, corner[:3])
        triangles += own
        parts.append((name, own))
    size = (high - low) * CENTIMETRES
    return {"triangles": triangles, "corners": corners, "size_cm": [round(float(size[i]), 1) for i in (0, 2, 1)],
            "parts": sorted(parts), "materials": [m.get("name", "") for m in gltf.get("materials", [])]}


def used_in(name, sources):
    short = name.removeprefix("dress_")
    names = {name, short} if short != name else {name}
    asked = re.compile("|".join(rf'"(?:[^"]*/)?{re.escape(n)}(?:\.glb)?"' for n in sorted(names)))
    return [source for source, text in sources.items() if asked.search(text)]


def placements(folder):
    layout = folder / "layout.csv"
    if not layout.exists():
        return {}
    counts = {}
    for line in layout.read_text(encoding="utf-8").splitlines()[1:]:
        piece = line.split(",")[0]
        counts[piece] = counts.get(piece, 0) + 1
    return counts


def rows(folders, code):
    sources = {str(path.relative_to(code)).replace("\\", "/"): path.read_text(encoding="utf-8") for path in sorted(code.rglob("*.rs"))}
    for folder in folders:
        placed = placements(folder)
        for path in sorted((folder / "meshes").glob("*.glb") if (folder / "meshes").exists() else folder.glob("*.gl*")):
            found = measure(path)
            yield {"folder": folder.name, "name": path.stem, "placed": placed.get(path.stem), "used_in": used_in(path.stem, sources), **found}


def main(argv=None):
    parser = argparse.ArgumentParser(description="List every model in asset folders with its triangles, its size in centimetres (length, width, height), how often the layout places it and which source files name it.")
    parser.add_argument("folders", nargs="+", type=Path)
    parser.add_argument("--code", type=Path, default=Path("crates/tickora-mine/src"))
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--parts", action="store_true", help="also list the separate objects inside each file")
    args = parser.parse_args(argv)
    found = list(rows(args.folders, args.code))
    if args.json:
        print(json.dumps(found, indent=1))
        return 0
    print("| Model | Triangles | Size, cm | Placed | Named in |")
    print("| --- | ---: | --- | ---: | --- |")
    for row in found:
        size = " x ".join(f"{value:g}" for value in row["size_cm"])
        print(f"| `{row['folder']}/{row['name']}` | {row['triangles']} | {size} | {row['placed'] or ''} | {', '.join(row['used_in'])} |")
        if args.parts:
            for name, triangles in row["parts"]:
                print(f"| - {name} | {triangles} | | | |")
    counts = sorted(row["triangles"] for row in found)
    print(f"\n{len(counts)} models, {sum(counts)} triangles, median {counts[len(counts) // 2]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
