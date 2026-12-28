import argparse
from pathlib import Path

import numpy as np
import trimesh


def told(path):
    scene = trimesh.load(path, process=False)
    parts = []
    for node in scene.graph.nodes_geometry:
        place, name = scene.graph[node]
        part = scene.geometry[name].copy()
        part.apply_transform(place)
        parts.append(part)
    points = np.concatenate([part.vertices for part in parts]) * 100.0
    materials = sorted({part.visual.material.name for part in parts})
    return sum(len(part.faces) for part in parts), points.min(axis=0), points.max(axis=0), materials


def main():
    parser = argparse.ArgumentParser(description="Say of every mesh in one folder how many bytes and triangles it has, which space it fills in centimetres and which materials it names, beside the mesh of the same name in another folder.")
    parser.add_argument("made", type=Path)
    parser.add_argument("held", type=Path)
    args = parser.parse_args()
    for path in sorted(args.made.glob("*.glb")):
        for word, file in (("was", args.held / path.name), ("is", path)):
            if not file.exists():
                print(f"{path.stem:24} {word:4} not there")
                continue
            count, low, high, materials = told(file)
            print(f"{path.stem:24} {word:4} {file.stat().st_size:8} bytes {count:6} triangles, x {low[0]:.1f} to {high[0]:.1f}, up {low[1]:.1f} to {high[1]:.1f}, z {low[2]:.1f} to {high[2]:.1f}, {' '.join(materials)}")


if __name__ == "__main__":
    main()
