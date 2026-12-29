import argparse
import math
from pathlib import Path

import numpy as np
import trimesh

ROOT = Path(__file__).resolve().parent.parent.parent
GEN = ROOT / "assets" / "gen"
LAMP_REST = np.array([44.0, -21.5, -12.0])
LANTERN_TURNS = 50.0
CAN_REST, CAN_AT_THE_FILLER = np.array([57.0, 19.0, -19.0]), np.array([9.0, 0.4, 20.3])
CAN_LEANS, CAN_TURNS, CAN_POURS, CAN_LEANS_POURED = 24.0, -22.0, 58.0, 36.0
CAN_HANDLE, CAN_SCALE, CAN_YAW = np.array([-1.6, 0.3, 44.2]), 0.8, -100.0
NEAR_CM = 10.0 / 0.34
HALF_WIDE = math.tan(math.radians(40.0))
HALF_HIGH = HALF_WIDE * 9.0 / 16.0
BEYOND_CM = 20.0
FIST_CM = 9.0
CAN_SET_DOWN, CAN_REACH = np.array([-23.0, -11.0, -39.0]), np.array([9.0, -6.0, 4.0])
SCALE, BODY_CM = 0.34, 35.0
PITCHES = (-80.0, -30.0, 0.0, 45.0, 80.0)
BOBS = ((0.0, 0.0, 0.0), (0.0, 0.6, 3.0), (0.0, -0.8, -3.0), (-2.5, -0.8, -8.0))
SPOUT_CM = np.array([14.0, -3.6, 43.0])


def yawed(points, degrees):
    turn = math.radians(degrees)
    sin, cos = math.sin(turn), math.cos(turn)
    return np.stack([points[..., 0] * cos - points[..., 1] * sin, points[..., 0] * sin + points[..., 1] * cos, points[..., 2]], axis=-1)


def leaned(points, degrees):
    turn = math.radians(degrees)
    sin, cos = math.sin(turn), math.cos(turn)
    return np.stack([points[..., 0] * cos - points[..., 2] * sin, points[..., 1], points[..., 2] * cos + points[..., 0] * sin], axis=-1)


def tipped(points, degrees):
    turn = math.radians(degrees)
    sin, cos = math.sin(turn), math.cos(turn)
    return np.stack([points[..., 0], points[..., 1] * cos - points[..., 2] * sin, points[..., 2] * cos + points[..., 1] * sin], axis=-1)


def triangles(path):
    scene = trimesh.load(path, process=False)
    found = {}
    for node in scene.graph.nodes_geometry:
        place, name = scene.graph[node]
        part = scene.geometry[name].copy()
        part.apply_transform(place)
        found[part.visual.material.name] = np.array(part.vertices)[part.faces][..., [0, 2, 1]] * 100.0
    return found


def filled(corners, steps):
    shares = np.array([(a, b, steps - a - b) for a in range(steps + 1) for b in range(steps + 1 - a)]) / steps
    return np.einsum("sk,fkc->fsc", shares, corners).reshape(-1, 3)


def picture(points):
    return np.stack([points[..., 1] / points[..., 0], points[..., 2] / points[..., 0], points[..., 0]], axis=-1)


def nearest(corners, wide=900):
    seen = np.full((wide, wide), np.inf)
    dots = picture(filled(corners, 24))
    column, row = ((dots[:, 0] + 0.85) * wide / 1.7).astype(int), ((dots[:, 1] + 0.85) * wide / 1.7).astype(int)
    inside = (column >= 0) & (column < wide) & (row >= 0) & (row < wide) & (dots[:, 2] > 0)
    np.minimum.at(seen, (row[inside], column[inside]), dots[inside, 2])
    return seen


def hidden(seen, points, by=0.15):
    wide = len(seen)
    dots = picture(points)
    column, row = ((dots[:, 0] + 0.85) * wide / 1.7).astype(int), ((dots[:, 1] + 0.85) * wide / 1.7).astype(int)
    return seen[np.clip(row, 0, wide - 1), np.clip(column, 0, wide - 1)] < dots[:, 2] - by


def cut_in_the_picture(corners):
    worst = np.inf
    for first, second in ((0, 1), (1, 2), (2, 0)):
        start, end = corners[:, first], corners[:, second]
        crossing = (start[:, 0] < NEAR_CM) != (end[:, 0] < NEAR_CM)
        start, end = start[crossing], end[crossing]
        if len(start):
            share = (NEAR_CM - start[:, 0]) / (end[:, 0] - start[:, 0])
            at = start + (end - start) * share[:, None]
            out = np.maximum(np.abs(at[:, 1]) / (NEAR_CM * HALF_WIDE), np.abs(at[:, 2]) / (NEAR_CM * HALF_HIGH))
            worst = min(worst, float(out.min()))
    return worst


def carried_on(sleeve):
    points = sleeve.reshape(-1, 3)
    cuff_to_end = points[np.linalg.norm(points, axis=1).argmax()]
    along = cuff_to_end / np.linalg.norm(cuff_to_end)
    return np.concatenate([sleeve, sleeve[-60:] + along * BEYOND_CM])


def lamp(folder):
    arm = triangles(folder / "hand_lamp.glb")
    brass = triangles(folder / "hand_lantern.glb")["hand_lantern"]
    middle = np.array([25.0, 0.0, 0.0])
    brass = yawed(brass - middle, LANTERN_TURNS) + middle
    skin = arm["hand_flesh"] + LAMP_REST
    dots = picture(filled(skin, 6))
    right = dots[:, 0].max()
    left = right - FIST_CM / 69.0
    points = filled(brass, 12)
    top = points[:, 2].max()
    turned_back = yawed(points - middle, -LANTERN_TURNS)
    near_leg = points[(points[:, 2] > top - 6.0) & (turned_back[:, 1] > 1.0)] + LAMP_REST
    shown = near_leg[~hidden(nearest(skin), near_leg, 0.05)]
    leaves = picture(shown[shown[:, 2] > shown[:, 2].max() - 0.4])[:, 0].mean()
    print("lamp: the wire leaves the fist at", round(float((leaves - left) / (right - left)), 3), "of its width,", round(float(top + LAMP_REST[2] - shown[:, 2].max()), 2), "cm under the top of the wire")
    for lowered in (0.0, 0.5, 1.0):
        away = np.array([-1.0, -1.0, -8.0]) * lowered
        print("lamp: lowered", lowered, "the cut sleeve is out of the picture by", round(cut_in_the_picture(carried_on(arm["hand_sleeve"]) + LAMP_REST + away), 2))


def smooth(value):
    share = min(max(value, 0.0), 1.0)
    return share * share * (3.0 - 2.0 * share)


def ways_of_the_can(steps=41):
    for share in np.linspace(0.0, 1.0, steps):
        lowered = max(1.0 - 3.0 * share, 0.0)
        yield "set down", CAN_LEANS * lowered, CAN_TURNS * lowered, 0.0, CAN_SET_DOWN * share
        kept = 1.0 - 0.4 * share
        yield "reaching", CAN_LEANS * kept, CAN_TURNS * kept, 0.0, CAN_REACH * share
        filling = smooth(share / 0.3) * (1.0 - smooth((share - 0.7) / 0.3))
        for name, below in (("poured", 0.0), ("poured last", smooth((share - 0.65) / 0.35))):
            kept = max(1.0 - max(3.0 * below, filling), 0.0)
            yield name, CAN_LEANS * kept + CAN_LEANS_POURED * filling, CAN_TURNS * kept, CAN_POURS * filling, CAN_AT_THE_FILLER * filling + CAN_SET_DOWN * below


def inside_the_body(arm):
    points = np.concatenate([arm["hand_flesh"], carried_on(arm["hand_sleeve"])]).reshape(-1, 3)
    furthest, cut = {}, {}
    for name, lean, turn, pour, away in ways_of_the_can():
        for bob in BOBS:
            at = tipped(yawed(leaned(points, lean), turn), pour) + CAN_REST + away + np.array(bob)
            for pitch in PITCHES:
                level = leaned(at, pitch)
                furthest[name] = max(furthest.get(name, 0.0), float(np.hypot(level[:, 0], level[:, 1]).max()) * SCALE)
            shown = (at[:, 0] > 0.0) & (at[:, 0] < NEAR_CM) & (np.abs(at[:, 1]) < at[:, 0] * HALF_WIDE) & (np.abs(at[:, 2]) < at[:, 0] * HALF_HIGH)
            cut[name] = cut.get(name, 0) + int(shown.sum())
    for name in furthest:
        print("can:", name, "the arm reaches", round(furthest[name], 1), "of", BODY_CM, "cm; corners cut inside the picture", cut[name])


def can(folder):
    arm = triangles(folder / "hand_carry.glb")
    body = np.concatenate(list(triangles(GEN / "near" / "meshes" / "near_can.glb").values()))
    body = yawed((body - CAN_HANDLE) * CAN_SCALE, CAN_YAW)
    under = body.reshape(-1, 3)
    under = under[under[:, 2] < -8.0]
    low, high = under.min(axis=0), under.max(axis=0)
    for name, part in arm.items():
        points = part.reshape(-1, 3)
        print("can:", name, "corners inside the can", int(((points > low) & (points < high)).all(axis=1).sum()))
    along = yawed(np.array([1.0, 0.0, 0.0]), CAN_YAW)
    ahead = np.array([-along[1], along[0], 0.0])
    section = body.reshape(-1, 3)
    section = section[np.abs(section @ along) < 3.0]
    section = np.stack([section @ ahead, section[:, 2]], axis=1)
    section = section[(np.abs(section[:, 0]) < 2.5) & (section[:, 1] > -2.0)]
    middle, half = (section.min(axis=0) + section.max(axis=0)) / 2.0, np.ptp(section, axis=0) / 2.0
    skin = arm["hand_flesh"].reshape(-1, 3)
    seen_from = lambda points: np.stack([points @ along, points @ ahead - middle[0], points[:, 2] - middle[1]], axis=1)
    at = seen_from(skin)
    out = np.hypot(at[:, 1], at[:, 2])
    gap = out - out / np.hypot(at[:, 1] / half[0], at[:, 2] / half[1])
    print("can: the skin goes", round(float(-gap[(at[:, 0] > -3.0) & (at[:, 0] < 5.3)].min()), 2), "cm into the bar of", np.round(half, 2))
    carried = lambda points: yawed(leaned(points, CAN_LEANS), CAN_TURNS) + CAN_REST
    poured = lambda points: tipped(leaned(points, CAN_LEANS_POURED), CAN_POURS) + CAN_REST + CAN_AT_THE_FILLER
    faces = np.concatenate([arm["hand_flesh"], arm["hand_sleeve"], body])
    fingers = [finger for finger in (-2.6, -0.6, 1.4, 3.4)]
    fronts = skin[(at[:, 1] > 0.6) & (at[:, 2] > -1.0)]
    across = seen_from(fronts)[:, 0]
    for word, place in (("carried", carried), ("poured", poured)):
        shown = ~hidden(nearest(place(faces)), place(fronts))
        print("can:", word, "corners seen of the fronts of the fingers", {finger: int(shown[np.abs(across - finger) < 1.0].sum()) for finger in fingers})
    sleeve = carried_on(arm["hand_sleeve"])
    for step in range(0, 11, 2):
        share = step / 10.0
        lean, turn = CAN_LEANS * (1 - share) + CAN_LEANS_POURED * share, CAN_TURNS * (1 - share)
        points = tipped(yawed(leaned(sleeve, lean), turn), CAN_POURS * share) + CAN_REST + CAN_AT_THE_FILLER * share
        print("can: poured", share, "the cut sleeve is out of the picture by", round(cut_in_the_picture(points), 2))
    inside_the_body(arm)
    tip = poured(yawed((SPOUT_CM - CAN_HANDLE) * CAN_SCALE, CAN_YAW))
    print("can: the spout is at", np.round(tip, 2), "right", round(float(tip[1] / tip[0]), 3), "up", round(float(tip[2] / tip[0]), 3))


def main():
    parser = argparse.ArgumentParser(description="Measure from the player's own eye what the hands look like: where the wire leaves the left fist, which fingers on the can are seen while it is carried and poured, whether a sleeve is cut inside the picture, and where the spout ends.")
    parser.add_argument("--hand", type=Path, default=GEN / "hand" / "meshes")
    args = parser.parse_args()
    lamp(args.hand)
    can(args.hand)


if __name__ == "__main__":
    main()
