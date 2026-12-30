import argparse
import sys
import types
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
for folder in (HERE, HERE.parent / "scan_import"):
    sys.path.insert(0, str(folder))
for missing in ("bpy", "bmesh"):
    try:
        __import__(missing)
    except ImportError:
        sys.modules[missing] = types.ModuleType(missing)
import glb
import shapes

import cage
import wagon

SHARP = 38.0


def welded(points):
    _, at = np.unique(np.round(points, 5), axis=0, return_inverse=True)
    return at.reshape(-1)


def outward(points, faces):
    at = welded(points)
    beside = {}
    for index, face in enumerate(faces):
        corners = at[list(face)]
        for a, b in zip(corners, np.roll(corners, -1)):
            if a != b:
                beside.setdefault((min(a, b), max(a, b)), []).append((index, a < b))
    joined = [[] for _ in faces]
    for edge in beside.values():
        if len(edge) == 2:
            (one, ahead), (other, same) = edge
            joined[one].append((other, ahead == same))
            joined[other].append((one, ahead == same))
    turned, made = {}, []
    for start in range(len(faces)):
        if start in turned:
            continue
        turned[start], group, waiting = False, [start], [start]
        while waiting:
            index = waiting.pop()
            for other, against in joined[index]:
                if other not in turned:
                    turned[other] = turned[index] != against
                    group.append(other)
                    waiting.append(other)
        thin = [np.array([[face[0], face[k], face[k + 1]] for k in range(1, len(face) - 1)]) for face in (faces[index] for index in group)]
        thin = [one[:, ::-1] if turned[index] else one for index, one in zip(group, thin)]
        solid = points[np.concatenate(thin)]
        middle = solid.reshape(-1, 3).mean(axis=0)
        inside_out = np.einsum("ij,ij->", solid[:, 0] - middle, np.cross(solid[:, 1] - middle, solid[:, 2] - middle)) < 0.0
        made += [(index, turned[index] != inside_out) for index in group]
    return dict(made)


def corners_of(work, sharp=SHARP):
    points = np.array(work.points)
    flips = outward(points, work.faces)
    solid, places = [], []
    for index, (face, place) in enumerate(zip(work.faces, work.places)):
        for step in range(1, len(face) - 1):
            order = (0, step + 1, step) if flips[index] else (0, step, step + 1)
            solid.append([points[face[corner]] for corner in order])
            places.append([place[corner] for corner in order])
    solid, places = np.array(solid)[..., [0, 2, 1]] * (1.0, 1.0, -1.0), np.array(places)
    kept = np.linalg.norm(np.cross(solid[:, 1] - solid[:, 0], solid[:, 2] - solid[:, 0]), axis=1) > 1e-10
    return shapes.skinned(solid[kept], places[kept] * (1.0, -1.0) + (0.0, 1.0), sharp)


def surfaces(name, fine):
    if name == "near_wagon_wreck":
        wagon.coal, wagon.dust = (lambda rng, fine: None,) * 2
        iron, boards, _, _ = wagon.wreck(fine)
        return {iron.sheet: np.concatenate([corners_of(iron), corners_of(boards, 50.0)])}
    work = {"near_gate": cage.gate, "near_cage": cage.cage}[name](fine)
    return {work.sheet: corners_of(work)}


def main():
    parser = argparse.ArgumentParser(description="Write the gate, the cage without its floor and the wagon without its coal as they will be made, without Blender, so that preview.py can draw them here. The game's own files come from build.py.")
    parser.add_argument("out", type=Path)
    parser.add_argument("names", nargs="*", default=["near_gate", "near_wagon_wreck"])
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for name in args.names:
        for end, fine in (("", True), ("_far", False)):
            made = surfaces(name, fine)
            (args.out / f"{name}{end}.glb").write_bytes(glb.written(f"{name}{end}", made))
            for sheet, corners in made.items():
                points = corners[..., :3].reshape(-1, 3)
                print(f"{name}{end}", sheet, len(corners), points.min(axis=0).round(3), points.max(axis=0).round(3))


if __name__ == "__main__":
    main()
