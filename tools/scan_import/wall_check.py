import argparse
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import walls

PATCH, STEP = 20, 10
SAME_STONES = 0.8
OUTER_CM = 10.0
SEEN_ROWS = (walls.FLOOR_CM, walls.ROOF_CM[0])


def pieces(spec, kind, fields, places, level):
    return [walls.surface(spec, spec["kinds"][kind], fields[level], places, index, *spec["grid"][level]) for index in range(spec["pieces"])]


def depth_map(made):
    points = made["points"]
    even = np.linspace(0.0, walls.WALL_CM, points.shape[0])
    return np.stack([np.interp(even, points[:, column, 1], points[:, column, 0]) for column in range(points.shape[1])], axis=1)


def slopes_at_the_ends(made):
    points = made["points"]
    step = points[0, 1, 2] - points[0, 0, 2]
    return (points[:, -1, 0] - points[:, -2, 0]) / step, (points[:, 1, 0] - points[:, 0, 0]) / step


def rms(values):
    return float(np.sqrt(np.mean(np.square(values))))


def joints(made):
    points = made[0]["points"]
    seen = (points[:, 0, 1] > SEEN_ROWS[0]) & (points[:, 0, 1] < SEEN_ROWS[1])
    step = points[0, 1, 2] - points[0, 0, 2]
    before, after = zip(*(slopes_at_the_ends(one) for one in made))
    turns = np.array([[last - first for first in after] for last in before])[..., seen]
    along = np.stack([np.diff(one["points"][seen, :, 0], axis=1) / step for one in made])
    outer = max(1, round(OUTER_CM / step))
    edge = np.concatenate([along[..., :outer], along[..., -outer:]], axis=-1)
    middle = along[..., along.shape[-1] // 4:-(along.shape[-1] // 4)]
    ends = np.stack([one["points"][:, at, 0] for one in made for at in (0, -1)])
    normals = np.stack([one["normals"][:, at] for one in made for at in (0, -1)])
    return {
        "height_step_cm": float(np.ptp(ends, axis=0).max()),
        "normal_step": float(np.ptp(normals, axis=0).max()),
        "turn_at_joint": rms(turns),
        "turn_inside": rms(np.diff(middle, axis=-1)),
        "steepness_near_joint": rms(edge),
        "steepness_in_middle": rms(middle),
    }


def correlations(maps):
    flat = np.corrcoef([one.ravel() for one in maps])
    return flat[np.triu_indices(len(maps), 1)]


def windows(depth, step=1):
    found = np.lib.stride_tricks.sliding_window_view(depth, (PATCH, PATCH))[::step, ::step].reshape(-1, PATCH * PATCH)
    found = found - found.mean(axis=1, keepdims=True)
    return found / np.maximum(np.linalg.norm(found, axis=1, keepdims=True), 1e-9)


def twins(maps):
    everywhere = np.stack([windows(one) for one in maps]).astype(np.float32)
    asked = [windows(one, STEP).astype(np.float32) for one in maps]
    best = np.array([[(some @ there.T).max(axis=1) for there in everywhere] for some in asked])
    best[np.arange(len(maps)), np.arange(len(maps))] = 0.0
    return best > SAME_STONES


def likeness(maps):
    pairs = np.abs(correlations(maps))
    same = twins(maps)
    others = same.sum(axis=1)
    return {"most_alike": float(pairs.max()), "usual": float(np.median(pairs)), "stones_seen_in_another": float((others > 0).mean()), "other_pieces_with_them": float(others.mean())}


def report(spec, height, kinds):
    fields = walls.depth_fields(spec, height)
    places = walls.borders(spec, fields[0])
    for kind in kinds:
        for level in range(len(spec["grid"])):
            made = pieces(spec, kind, fields, places, level)
            print(kind, spec["grid"][level], *(f"{name} {value:.3f}" for name, value in joints(made).items()), f"deepest {min(one['points'][..., 0].min() for one in made):.1f} furthest {max(one['points'][..., 0].max() for one in made):.1f}")
            if level == 0:
                print(" ", *(f"{name} {value:.2f}" for name, value in likeness([depth_map(one) for one in made]).items()), flush=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Measure the tunnel walls made from scans without writing anything: whether a line can show where two stand side by side, and how alike they are.")
    parser.add_argument("--spec", type=Path, required=True)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--kinds", nargs="*", help="kinds of wall to measure; all of them when left out")
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))["walls"]
    report(spec, walls.heights(spec, args.sources), args.kinds or spec["kinds"])
    return 0


if __name__ == "__main__":
    sys.exit(main())
