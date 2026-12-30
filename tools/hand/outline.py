import argparse
import json
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import resleeve
import seen
import sleeve

RING_KEYS = 5000.0
ELBOW_FROM, BESIDE = 0.45, 2.5 / 28.8
ZONES = ((0.02, 0.4), (0.45, 0.9))
PLACED = {
    "hand_lamp": lambda at: at + seen.LAMP_REST,
    "hand_carry": lambda at: seen.yawed(seen.leaned(at, seen.CAN_LEANS), seen.CAN_TURNS) + seen.CAN_REST,
}


def rings_of(corners):
    rows = corners.reshape(-1, corners.shape[-1])
    spots = rows[:, [0, 2, 1]] * 100.0
    keys = np.round((1.0 - rows[:, 7]) * RING_KEYS).astype(int)
    found = []
    for key in np.unique(keys):
        ring = keys == key
        _, first = np.unique(np.round(rows[ring, 6], 4), return_index=True)
        found.append((key / RING_KEYS, spots[ring][first], rows[ring, 6][first]))
    return found


def middle(ring, turns):
    return ring[turns < 0.999].mean(axis=0)


def steepest(rings):
    bends = [ring for ring in rings if ring[0] > ELBOW_FROM]
    worst = 0.0
    for (_, near, near_turns), (_, far, far_turns) in zip(bends, bends[1:]):
        middles = middle(near, near_turns), middle(far, far_turns)
        out = [np.linalg.norm(ring - at, axis=1) for ring, at in zip((near, far), middles)]
        worst = max(worst, float(np.abs(out[1] - out[0]).max() / np.linalg.norm(middles[1] - middles[0])))
    return worst


def hills(rings, placed):
    found = [(part, placed(ring)) for part, ring, _ in rings if len(ring) > 20]
    parts = np.array([part for part, _ in found])
    middles = np.array([ring.mean(axis=0) for _, ring in found])
    least = []
    for side in (1.0, -1.0):
        outline = []
        for index, (_, ring) in enumerate(found):
            along = middles[min(index + 4, len(found) - 1)] - middles[max(index, 4) - 4]
            beside = np.cross(along, middles[index])
            outline.append(float(((ring - middles[index]) @ (beside * side / np.linalg.norm(beside))).max()))
        outline = np.array(outline)
        near = lambda part: outline[np.abs(parts - part).argmin()]
        for low, high in ZONES:
            high_and_low = [outline[index] - (near(part - BESIDE) + near(part + BESIDE)) / 2.0 for index, part in enumerate(parts) if low <= part < high]
            least.append(max(high_and_low) - min(high_and_low))
    return least


def main():
    parser = argparse.ArgumentParser(description="Measure a held sleeve as the game's own tests do, without the game: the steepest step from ring to ring beyond the elbow, which the game allows up to 0.4, and how far hills and hollows break the outline seen from the eye, on each side at wrist and elbow, which the game asks to be over 0.5 cm.")
    parser.parse_args()
    frames = json.loads(resleeve.FRAMES.read_text(encoding="utf-8"))
    for name in resleeve.HELD:
        cloth = sleeve.laid(frames[name])
        cloth[..., :3] = resleeve.to_the_file(cloth[..., :3])
        rings = rings_of(cloth)
        print("outline:", name, "steepest beyond the elbow", round(steepest(rings), 3), "hill to hollow in cm", [round(float(value), 2) for value in hills(rings, PLACED[name])])


if __name__ == "__main__":
    main()
