import argparse
import json
import struct
import sys
from pathlib import Path

import numpy as np

from remesh import quality

TYPES = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def triangles(path):
    data = path.read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    document = json.loads(data[20:20 + size])
    blob = data[20 + size + 8:]

    def read(index):
        accessor = document["accessors"][index]
        view = document["bufferViews"][accessor["bufferView"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        width = WIDTHS[accessor["type"]]
        return np.frombuffer(blob, TYPES[accessor["componentType"]], accessor["count"] * width, start).reshape(-1, width)

    parts = []
    for mesh in document["meshes"]:
        for primitive in mesh["primitives"]:
            points = read(primitive["attributes"]["POSITION"]).astype(float)
            parts.append(points[read(primitive["indices"]).ravel().astype(int)].reshape(-1, 3, 3))
    return np.vstack(parts)


def report(path):
    corners = triangles(path)
    _, index = np.unique(corners.reshape(-1, 3).round(6), axis=0, return_inverse=True)
    faces = index.reshape(-1, 3)
    directed = np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    _, same_way = np.unique(directed, axis=0, return_counts=True)
    _, shared = np.unique(np.sort(directed, axis=1), axis=0, return_counts=True)
    valence = np.bincount(faces.ravel())
    score = quality(corners.reshape(-1, 3), np.arange(len(corners) * 3).reshape(-1, 3))
    return {
        "file": path.name,
        "triangles": len(faces),
        "open_edges": int((shared == 1).sum()),
        "crowded_edges": int((shared > 2).sum()),
        "flipped_edges": int((same_way > 1).sum()),
        "largest_fan": int(valence.max()),
        "needles": int((score < 0.2).sum()),
        "mean_quality": round(float(score.mean()), 2),
    }


def main(argv=None):
    parser = argparse.ArgumentParser(description="Check creature GLBs: closed surface, one winding, triangle budget, largest fan and needle count.")
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--budget", type=int, default=50000)
    args = parser.parse_args(argv)
    failed = False
    for path in args.files:
        found = report(path)
        bad = found["open_edges"] or found["crowded_edges"] or found["flipped_edges"] or found["triangles"] > args.budget
        failed |= bool(bad)
        print("FAIL" if bad else "ok  ", json.dumps(found))
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
