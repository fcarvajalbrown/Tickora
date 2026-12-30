import argparse
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "near_things"))
sys.path.insert(0, str(HERE.parent / "scan_import"))
sys.path.insert(0, str(HERE))
import glb
import preview
import sleeve

ROOT = HERE.parent.parent
MESHES = ROOT / "assets" / "gen" / "hand" / "meshes"
FRAMES = HERE / "sleeve_frames.json"
SLEEVE = "hand_sleeve"
HELD = ("hand_lamp", "hand_carry")
UP_IS_Z = [0, 2, 1]
TURNED = np.array([1.0, -1.0, 1.0])


def from_the_file(places):
    return places[..., UP_IS_Z] * TURNED


def to_the_file(places):
    return (places * TURNED)[..., UP_IS_Z]


def rings_of(corners):
    rows = corners.reshape(-1, corners.shape[-1])
    parts = np.round(1.0 - rows[:, 7], 4)
    found = {}
    for part in np.unique(parts):
        ring = rows[parts == part]
        _, first = np.unique(np.round(ring[:, 6], 4), return_index=True)
        found[float(part)] = from_the_file(ring[first][:, :3])
    return found


def frame_in(path):
    found = rings_of(dict(preview.corners_of(path))[SLEEVE])
    lip = found.pop(sleeve.LINING_IS_PAINTED[1])
    found.pop(sleeve.LINING_IS_PAINTED[0], None)
    whole = [ring[:-1] for _, ring in sorted(found.items()) if len(ring) > 20]
    rings = np.array(whole)
    middles = rings.mean(axis=1)
    along = middles[-1] - middles[len(middles) // 2]
    return sleeve.frame_of(rings, lip[:-1] if len(lip) > rings.shape[1] else lip, along / np.linalg.norm(along), len(rings) - 1)


def resleeved(path, frame):
    parts = {name: corners[..., :8] for name, corners in preview.corners_of(path)}
    cloth = sleeve.laid(frame)
    cloth[..., :3], cloth[..., 3:6] = to_the_file(cloth[..., :3]), to_the_file(cloth[..., 3:6])
    parts[SLEEVE] = cloth
    return parts


def main():
    parser = argparse.ArgumentParser(description="Lay the sleeve of a held arm again without Blender: the hand of the made file is kept and its sleeve is made by sleeve.py, as arm.py makes it. Where the sleeve starts and which way it leads is read from sleeve_frames.json, which --measure writes from files that Blender made.")
    parser.add_argument("--meshes", type=Path, default=MESHES)
    parser.add_argument("--out", type=Path, default=MESHES)
    parser.add_argument("--measure", action="store_true")
    parser.add_argument("--frames", type=Path, default=FRAMES, help="where each sleeve starts and leads; arm.py writes one beside the arms it makes")
    args = parser.parse_args()
    if args.measure:
        frames = {name: frame_in(args.meshes / f"{name}.glb") for name in HELD}
        FRAMES.write_text(json.dumps(frames, indent=1) + "\n", encoding="utf-8", newline="\n")
    frames = json.loads(args.frames.read_text(encoding="utf-8"))
    args.out.mkdir(parents=True, exist_ok=True)
    for name in (HELD if args.frames == FRAMES else frames):
        parts = resleeved(args.meshes / f"{name}.glb", frames[name])
        (args.out / f"{name}.glb").write_bytes(glb.written(name, parts))
        print("resleeve:", name, {part: len(corners) for part, corners in parts.items()})


if __name__ == "__main__":
    main()
