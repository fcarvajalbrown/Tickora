import argparse
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import outline
import seen

GEN = seen.GEN
NEAR_CAN = GEN / "near" / "meshes" / "near_can.glb"
LANTERN_MIDDLE = np.array([25.0, 0.0, 0.0])
FLESH, SLEEVE, GRIP, BRASS = "hand_flesh", "hand_sleeve", "hand_grip", "hand_lantern"
CHUNK = 400


def can_in_the_hand(path=NEAR_CAN):
    can = np.concatenate(list(seen.triangles(path).values()))
    return seen.yawed((can - seen.CAN_HANDLE) * seen.CAN_SCALE, seen.CAN_YAW)


def before_the_eye(points):
    return np.stack([points[..., 1] / points[..., 0], points[..., 2] / points[..., 0], 1.0 / points[..., 0]], axis=-1)


def hides(faces, points, in_front_cm):
    a, b, c = (before_the_eye(faces)[:, corner] for corner in range(3))
    twice = lambda p, q, r: (q[..., 0] - p[..., 0]) * (r[..., 1] - p[..., 1]) - (r[..., 0] - p[..., 0]) * (q[..., 1] - p[..., 1])
    whole = twice(a, b, c)
    kept = np.abs(whole) >= 1e-9
    a, b, c, whole = a[kept], b[kept], c[kept], whole[kept]
    hidden = np.zeros(len(points), bool)
    for start in range(0, len(points), CHUNK):
        at = before_the_eye(points[start : start + CHUNK])[:, None, :]
        shares = np.stack([twice(at, b, c), twice(a, at, c), twice(a, b, at)], axis=-1) / whole[None, :, None]
        nearness = shares[..., 0] * a[:, 2] + shares[..., 1] * b[:, 2] + shares[..., 2] * c[:, 2]
        with np.errstate(divide="ignore", invalid="ignore"):
            nearer = 1.0 / nearness < 1.0 / at[..., 2] - in_front_cm
        hidden[start : start + CHUNK] = ((shares >= 0.0).all(axis=-1) & nearer).any(axis=1)
    return hidden


class Bar:
    def __init__(self, can):
        self.along = seen.yawed(np.array([1.0, 0.0, 0.0]), seen.CAN_YAW)
        self.ahead = np.array([-self.along[1], self.along[0], 0.0])
        points = can.reshape(-1, 3)
        points = points[np.abs(points @ self.along) < 3.0]
        section = np.stack([points @ self.ahead, points[:, 2]], axis=1)
        section = section[(np.abs(section[:, 0]) < 2.5) & (section[:, 1] > -2.0)]
        self.middle = (section.min(axis=0) + section.max(axis=0)) / 2.0
        self.half = np.ptp(section, axis=0) / 2.0

    def seen(self, points):
        return np.stack([points @ self.along, points @ self.ahead - self.middle[0], points[..., 2] - self.middle[1]], axis=-1)

    def gap(self, at):
        out = np.hypot(at[..., 1], at[..., 2])
        return out - out / np.hypot(at[..., 1] / self.half[0], at[..., 2] / self.half[1])


def pieces_below(flesh, bar):
    piece_of, pieces = {}, []
    for face, at in zip(flesh, bar.seen(flesh)):
        if (at[:, 2] > 0.0).any():
            continue
        whole = {tuple(int(v) for v in np.trunc(np.float32(corner) * np.float32(1000.0))): place for corner, place in zip(face, at)}
        for index in sorted({piece_of[key] for key in whole if key in piece_of}):
            whole.update(pieces[index])
            pieces[index] = {}
        for key in whole:
            piece_of[key] = len(pieces)
        pieces.append(whole)
    return [np.array(list(piece.values())) for piece in pieces if piece]


def fingers_under(flesh, bar):
    under = lambda piece: ((np.abs(piece[:, 1]) < bar.half[0]) & (piece[:, 2] < -bar.half[1])).any()
    return [piece for piece in pieces_below(flesh, bar) if under(piece)]


def carried(points):
    return seen.yawed(seen.leaned(points, seen.CAN_LEANS), seen.CAN_TURNS) + seen.CAN_REST


def poured(points):
    return seen.tipped(seen.leaned(points, seen.CAN_LEANS_POURED), seen.CAN_POURS) + seen.CAN_REST + seen.CAN_AT_THE_FILLER


def ring_middle(rings, part):
    _, ring, turns = min(rings, key=lambda ring: abs(ring[0] - part))
    return outline.middle(ring, turns)


def unit(way):
    return way / max(np.linalg.norm(way), 1e-9)


def can_hand(arm, can):
    told = []
    say = lambda name, passes, *what: told.append((name, bool(passes), " ".join(str(part) for part in what)))
    flesh, skin = arm[FLESH], arm[FLESH].reshape(-1, 3)
    whole = np.concatenate([part.reshape(-1, 3) for part in arm.values()])
    body = can.reshape(-1, 3)
    body = body[body[:, 2] < -8.0]
    inside = ((whole > body.min(axis=0)) & (whole < body.max(axis=0))).all(axis=1)
    round_the_handle = whole[(np.hypot(whole[:, 0], whole[:, 2]) < 5.0) & (np.abs(whole[:, 1]) < 5.0)]
    sides = [(round_the_handle[:, 2] > 1.0).any(), (round_the_handle[:, 2] < -1.0).any(), (round_the_handle[:, 0] > 1.0).any()]
    say("the_hand_holds_the_can_by_its_handle_and_no_part_of_the_arm_is_in_the_can", not inside.any() and all(sides), "corners in the can", int(inside.sum()), "above, below, before", sides)

    bar = Bar(can)
    beside = np.array([bar.along[1], -bar.along[0], 0.0])
    near = skin[np.abs(skin @ bar.along) < 3.0]
    round_bar = np.stack([near @ beside, near[:, 2]], axis=1)
    out = np.hypot(round_bar[:, 0], round_bar[:, 1])
    held = {name: bool(((out < 2.4) & (round_bar @ np.array(side) > 0.8 * out)).any()) for name, side in (("over", (0.0, 1.0)), ("under", (0.0, -1.0)), ("before", (1.0, 0.0)), ("behind", (-1.0, 0.0)))}
    say("the_fist_is_closed_round_the_bar_of_the_can_and_not_through_it", out.min() > 0.35 and all(held.values()), "nearest", round(float(out.min()), 2), held)

    fingers = []
    for piece in fingers_under(flesh, bar):
        if piece[:, 1].min() > -2.6:
            fingers.append((float(piece[:, 0].mean()), float(bar.gap(piece).min()), float(piece[:, 1].min()), float(piece[:, 1].max())))
    fingers.sort()
    good = len(fingers) == 4 and (0.7 <= bar.half).all() and (bar.half < 1.3).all()
    for index, (_, gap, behind, before) in enumerate(fingers):
        good = good and -0.35 <= gap < 0.3 and before > bar.half[0] and (index not in (1, 2) or behind < -0.3)
    for (one, *_), (other, *_) in zip(fingers, fingers[1:]):
        good = good and 1.2 <= other - one < 2.8
    say("four_fingers_side_by_side_touch_the_bar_and_come_back_under_it", good, "across, gap, behind, before", [tuple(round(v, 2) for v in finger) for finger in fingers], "half", np.round(bar.half, 2).tolist())

    at = bar.seen(skin)
    deepest = float(bar.gap(at[(at[:, 0] >= -3.0) & (at[:, 0] < 5.3)]).min())
    say("no_finger_and_no_thumb_goes_into_the_bar", deepest > -0.35, round(deepest, 3), "cm")

    def slice_of(near_cm, far_cm):
        chosen = skin[(at[:, 2] > 0.0) & (np.abs(at[:, 0]) < 4.5) & (-at[:, 1] >= near_cm) & (-at[:, 1] < far_cm)]
        return chosen.mean(axis=0) if len(chosen) else np.zeros(3)

    rings = outline.rings_of(arm_rows(arm))
    hand = unit(slice_of(1.0, 3.0) - slice_of(7.0, 9.0))
    forearm = unit(ring_middle(rings, 0.05) - ring_middle(rings, 0.35))
    bend = float(np.degrees(np.arccos(np.clip(hand @ forearm, -1.0, 1.0))))
    say("the_wrist_over_the_can_is_nearly_straight", bend < 30.0, round(bend, 1), "degrees")

    across = [float(piece[:, 0].mean()) for piece in fingers_under(flesh, bar)]
    faces = np.concatenate([arm[FLESH], seen.carried_on(arm[SLEEVE]), can])
    for name, placed in (("carrying", carried), ("pouring", poured)):
        counts = []
        hidden = hides(placed(faces), placed(skin), 0.15)
        for finger in across:
            fronts = (np.abs(at[:, 0] - finger) < 1.0) & (at[:, 1] > 0.6) & (at[:, 2] > -1.0)
            counts.append(int(len(np.unique(skin[fronts & ~hidden], axis=0))))
        say(f"at_least_three_fingers_on_the_can_are_seen_{name}", sum(count >= 3 for count in counts) >= 3, counts)

    cuff, further = (before_the_eye(poured(ring_middle(rings, part))) for part in (0.05, 0.5))
    right, up = further[0] - cuff[0], further[1] - cuff[1]
    say("the_forearm_that_pours_comes_up_from_the_side_and_not_level", right > 0.0 and up < right * -0.3, round(float(right), 3), round(float(up), 3))
    return told


ROWS = {}


def arm_rows(arm):
    return ROWS[id(arm)]


def read_arm(path):
    arm = seen.triangles(path)
    ROWS[id(arm)] = dict(seen.preview.corners_of(path))[SLEEVE]
    return arm


def lamp_hand(arm, lantern):
    brass = seen.yawed(lantern[BRASS] - LANTERN_MIDDLE, seen.LANTERN_TURNS) + LANTERN_MIDDLE
    placed = lambda points: points + seen.LAMP_REST
    handle = before_the_eye(placed(seen.filled(arm[GRIP], 2)))[:, 0]
    left, right = handle.min(), handle.max()
    wire = seen.filled(brass, 8)
    top = wire[:, 2].max()
    turned_back = seen.yawed(wire - LANTERN_MIDDLE, -seen.LANTERN_TURNS)
    faces = placed(np.concatenate([arm[FLESH], arm[GRIP], seen.carried_on(arm[SLEEVE])]))
    good, what = True, []
    for side, (low, high) in ((-1.0, (0.0, 0.4)), (1.0, (0.6, 1.0))):
        leg = wire[(wire[:, 2] > top - 6.0) & (turned_back[:, 1] * side > 1.0)]
        shown = leg[~hides(faces, placed(leg), 0.05)]
        if not len(shown):
            good = False
            what.append(f"the leg at {side} is not seen")
            continue
        leaves = shown[:, 2].max()
        ends = before_the_eye(placed(shown[shown[:, 2] > leaves - 0.4]))[:, 0]
        share = float((ends.mean() - left) / (right - left))
        good = good and top - leaves > 2.0 and low <= share < high
        what.append(f"the leg at {side} is seen up to {top - leaves:.2f} cm under the top, at {share:.3f} of the handle")
    return [("from_the_eye_a_leg_of_the_wire_comes_out_of_each_end_of_the_handle", good, "; ".join(what))]


def main():
    parser = argparse.ArgumentParser(description="Measure the two held arms as the game's own tests in hands.rs measure them, without building the game: the hand on the bar of the can, and the legs of the lantern's wire seen from the eye. Each line names the test it follows. The sleeve's measures are in outline.py.")
    parser.add_argument("--hand", type=Path, default=GEN / "hand" / "meshes", help="folder of hand_lamp.glb and hand_carry.glb")
    parser.add_argument("--lantern", type=Path, default=GEN / "hand" / "meshes" / "hand_lantern.glb")
    parser.add_argument("--can", type=Path, default=NEAR_CAN)
    args = parser.parse_args()
    told = can_hand(read_arm(args.hand / "hand_carry.glb"), can_in_the_hand(args.can)) + lamp_hand(read_arm(args.hand / "hand_lamp.glb"), seen.triangles(args.lantern))
    for name, passes, what in told:
        print("checks:", "passes" if passes else "FAILS ", name, "|", what)
    return 0 if all(passes for _, passes, _ in told) else 1


if __name__ == "__main__":
    sys.exit(main())
