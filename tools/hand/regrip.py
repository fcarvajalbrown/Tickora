import argparse
import copy
import json
import sys
from itertools import product
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "near_things"))
sys.path.insert(0, str(HERE.parent / "scan_import"))
sys.path.insert(0, str(HERE))
import checks
import glb
import preview
import resleeve

JOINTS = HERE / "finger_joints.json"
MESHES = resleeve.MESHES
CARRY, REACH, FLESH = "hand_carry", "hand_reach", "hand_flesh"
UP_IS_Z = [0, 2, 1]
KNUCKLES_AHEAD_CM, KNUCKLES_UP_CM = -0.45, 3.35
PALM_LEANS, WRIST_CM, WRIST_BENDS_CM = -10.0, 0.0, 2.2
FINGER_ALONG_CM = {"first": 3.35, "middle": 1.15, "ring": -0.95, "little": -2.75}
LONGER = {"first": 1.0, "middle": 1.0, "ring": 1.06, "little": 1.2}
LEAST_BENDS, MOST_BENDS = np.array([-25.0, 0.0, 0.0]), np.array([75.0, 95.0, 70.0])
JOINT_HALF_CM = np.array([1.0, 0.55, 0.45])
PALM_SKIN_BENDS_LATER = 0.6
OWN_FINGER_CM = 0.35
FINGER_ENDS_CM = (1.5, 2.1)
FLESH_GIVES_CM = 0.12
SKIN_OFF_THE_BAR_CM = 0.02
BAR_SPAN_CM = (-4.5, 6.0)
NEAREST_FACES = 40
COMES_BACK_CM = 0.45
THUMB = "thumb"
THUMB_ENDS_CM = (1.5, 2.3)
THUMB_HALF_CM = (1.3, 0.9, 0.7)
THUMB_REACHES_CM, THUMB_UNDER = -0.5, 0.3


def rising(values):
    share = np.clip(values, 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


def fitted(points, places):
    middle, target = points.mean(axis=0), places.mean(axis=0)
    left, _, right = np.linalg.svd((points - middle).T @ (places - target))
    turn = (left @ np.diag([1.0, 1.0, np.sign(np.linalg.det(left @ right))]) @ right).T
    return turn, target - turn @ middle


def trimmed_fit(points, places, rounds=8):
    kept = np.ones(len(points), bool)
    for _ in range(rounds):
        turn, by = fitted(points[kept], places[kept])
        off = np.linalg.norm(points @ turn.T + by - places, axis=1)
        kept = off <= np.quantile(off, 0.6)
    return turn, by


def on_the_other_hand(corners, spots):
    flat, places = corners[..., 6:8], corners[..., UP_IS_Z] * 100.0
    one, other, last = flat[:, 0], flat[:, 1], flat[:, 2]
    twice = lambda p, q, r: (q[..., 0] - p[..., 0]) * (r[..., 1] - p[..., 1]) - (r[..., 0] - p[..., 0]) * (q[..., 1] - p[..., 1])
    whole = twice(one, other, last)
    whole = np.where(np.abs(whole) < 1e-12, 1e-12, whole)
    middles = flat.mean(axis=1)
    found = np.zeros((len(spots), 3))
    for index, spot in enumerate(spots):
        near = np.argpartition(((middles - spot) ** 2).sum(axis=1), NEAREST_FACES)[:NEAREST_FACES]
        a, b, c = one[near], other[near], last[near]
        shares = np.stack([twice(spot, b, c), twice(a, spot, c), twice(a, b, spot)], axis=1) / whole[near, None]
        best = shares.min(axis=1).argmax()
        share = np.clip(shares[best], 0.0, 1.0)
        found[index] = share @ places[near[best]] / share.sum()
    return found


def off_the_chain(points, chain):
    best = np.full(len(points), np.inf)
    for start, end in zip(chain, chain[1:]):
        line = end - start
        share = np.clip((points - start) @ line / (line @ line), 0.0, 1.0)
        best = np.minimum(best, np.linalg.norm(points - start - share[:, None] * line, axis=1))
    return best


def turned(points, degrees):
    turn = np.radians(degrees)
    sin, cos = np.sin(turn), np.cos(turn)
    return np.stack([points[:, 0], points[:, 1] * cos - points[:, 2] * sin, points[:, 1] * sin + points[:, 2] * cos], axis=1)


def swung(points, chord, along, shares):
    level = glb.unit(np.array([0.0, chord[1], chord[2]]))
    swing = (np.arctan2(along, np.hypot(chord[1], chord[2])) - np.arctan2(chord[0], np.hypot(chord[1], chord[2]))) * shares
    side, out = points[:, 0], points @ level
    rest = points - np.outer(side, [1.0, 0.0, 0.0]) - np.outer(out, level)
    return rest + np.outer(side * np.cos(swing) + out * np.sin(swing), [1.0, 0.0, 0.0]) + np.outer(out * np.cos(swing) - side * np.sin(swing), level)


def lengthened(points, chain, by):
    longer = points.copy()
    for start, end in zip(chain, chain[1:]):
        way = glb.unit(end - start)
        longer += np.outer(np.clip((points - start) @ way, 0.0, np.linalg.norm(end - start)) * (by - 1.0), way)
    return longer


class Finger:
    def __init__(self, points, chain, along, bar):
        self.bar, self.along = bar, along
        self.chain = chain
        self.shares = []
        for joint, half in enumerate(JOINT_HALF_CM):
            after = glb.unit(chain[joint + 1] - chain[joint])
            before = glb.unit(chain[joint] - chain[joint - 1]) if joint else after
            through = glb.unit(before + after)
            palmward = glb.unit(np.cross(np.array([1.0, 0.0, 0.0]), through))
            off = points - chain[joint]
            later = PALM_SKIN_BENDS_LATER * np.clip(-off @ palmward, 0.0, 1.5) if joint == 0 else 0.0
            self.shares.append(rising((off @ through - later + half) / (2.0 * half)))
        self.points = points
        self.tip = int(np.linalg.norm(points - chain[-1], axis=1).argmin())

    def bent(self, bends):
        places = self.points
        for joint in (2, 1, 0):
            head = self.chain[joint]
            places = turned(places - head, -bends[joint] * self.shares[joint]) + head
        head = self.chain[0]
        chord = places[self.tip] - head
        return swung(places - head, chord, self.along - head[0], self.shares[0]) + head

    def cost(self, bends, bones):
        places = self.bent(bends)
        gaps = self.bar.gap(places)
        deep = np.clip(SKIN_OFF_THE_BAR_CM - gaps, 0.0, None)
        cost = 4.0 * np.sqrt((deep**2).mean()) * 10.0 + 3.0 * max(deep.max() - FLESH_GIVES_CM, 0.0)
        cost += sum(weight * abs(gaps[bone].min()) for weight, bone in zip((0.5, 1.0, 1.0), bones))
        front, tip = places[bones[1]].mean(axis=0), places[bones[2]].mean(axis=0)
        cost += 0.8 * max(places[bones[2]][:, 1].min() + COMES_BACK_CM, 0.0)
        cost += max(self.bar.half[0] + 0.5 - front[1], 0.0) + max(tip[2] + self.bar.half[1], 0.0) + 0.8 * max(tip[1], 0.0)
        outside = np.clip(LEAST_BENDS - bends, 0.0, None) + np.clip(bends - MOST_BENDS, 0.0, None)
        return cost + 0.2 * outside.sum()

    def bones(self, mine):
        first, middle, last = self.shares
        return [mine & (first > 0.9) & (middle < 0.1), mine & (middle > 0.9) & (last < 0.1), mine & (last > 0.9)]

    def only(self, kept):
        small = copy.copy(self)
        small.points, small.shares = self.points[kept], [share[kept] for share in self.shares]
        small.tip = int(np.flatnonzero(np.flatnonzero(kept) == self.tip)[0])
        return small

    def closed(self, mine):
        small = self.only(mine & (self.shares[0] > 0.5))
        bones = small.bones(np.ones(len(small.points), bool))
        starts = [np.array(bends) for bends in product((-15.0, 5.0, 25.0), (10.0, 40.0, 70.0), (10.0, 45.0))]
        best = min(starts, key=lambda bends: small.cost(bends, bones))
        least, step = small.cost(best, bones), 16.0
        while step > 0.2:
            tries = [best + step * np.array(way) for way in product((-1.0, 0.0, 1.0), repeat=3)]
            costs = [small.cost(bends, bones) for bends in tries]
            if min(costs) < least - 1e-9:
                least, best = min(costs), tries[int(np.argmin(costs))]
            else:
                step /= 2.0
        gaps = self.bar.gap(self.bent(best))
        return best, [round(float(gaps[bone].min()), 2) for bone in self.bones(mine)]


def about(points, axis, turns):
    sin, cos = np.sin(turns)[:, None], np.cos(turns)[:, None]
    return points * cos + np.cross(axis, points) * sin + np.outer(points @ axis, axis) * (1.0 - cos)


class Thumb:
    def __init__(self, open_hand, held, chain, bar):
        self.bar, self.held = bar, held
        off = off_the_chain(open_hand, chain)
        self.own = 1.0 - rising((off - THUMB_ENDS_CM[0]) / (THUMB_ENDS_CM[1] - THUMB_ENDS_CM[0]))
        self.shares, heads = [], []
        for joint, half in zip((0, 1, 2), THUMB_HALF_CM):
            after = glb.unit(chain[joint + 1] - chain[joint])
            before = glb.unit(chain[joint] - chain[joint - 1]) if joint else after
            self.shares.append(self.own * rising(((open_hand - chain[joint]) @ glb.unit(before + after) + half) / (2.0 * half)))
        for place in chain:
            near = np.argsort(np.linalg.norm(open_hand - place, axis=1))[:60]
            turn, by = fitted(open_hand[near], held[near])
            heads.append(turn @ place + by)
        self.heads = np.array(heads)
        self.last = self.shares[2] > 0.9
        self.axis = glb.unit(np.cross(self.heads[3] - self.heads[1], np.array([0.0, 1.0, 0.0])))

    def bent(self, bends):
        places = self.held
        for joint in (2, 1, 0):
            head = self.heads[joint]
            places = about(places - head, self.axis, np.radians(bends[joint]) * self.shares[joint]) + head
        return places

    def closed(self):
        def cost(bends):
            places = self.bent(bends)
            gaps = self.bar.gap(places[self.shares[1] > 0.5])
            pad = places[self.last]
            under = pad[pad[:, 1].argmax()]
            return 6.0 * max(SKIN_OFF_THE_BAR_CM - gaps.min(), 0.0) + abs(self.bar.gap(pad).min()) + THUMB_UNDER * abs(under[1] - THUMB_REACHES_CM) + 0.004 * np.abs(bends).sum()

        tries = [np.array(bends, float) for bends in product(range(-10, 31, 4), range(-10, 41, 5), range(-20, 61, 5))]
        best = min(tries, key=cost)
        print("regrip: thumb bends", best.tolist(), "gap", round(float(self.bar.gap(self.bent(best)[self.last]).min()), 2))
        return self.bent(best)


def pressed_out(places, bar):
    out = np.hypot(places[:, 1], places[:, 2])
    deep = SKIN_OFF_THE_BAR_CM - bar.gap(places)
    inside = (deep > 0.0) & (places[:, 0] > BAR_SPAN_CM[0]) & (places[:, 0] < BAR_SPAN_CM[1])
    moved = places.copy()
    if inside.any():
        away = places[inside][:, 1:] / np.maximum(out[inside], 1e-6)[:, None]
        moved[inside, 1:] += away * deep[inside, None]
    return moved, float(deep.max())


class Hand:
    def __init__(self, meshes, bar):
        self.parts = {name: corners[..., :8] for name, corners in preview.corners_of(meshes / f"{CARRY}.glb")}
        reach = dict(preview.corners_of(meshes / f"{REACH}.glb"))[FLESH]
        self.bar = bar
        rows = self.parts[FLESH].reshape(-1, 8)
        _, first, self.back = np.unique(np.round(rows[:, :3], 6), axis=0, return_index=True, return_inverse=True)
        self.back = self.back.reshape(-1)
        self.held = bar.seen(rows[first][:, UP_IS_Z] * 100.0)
        open_hand = on_the_other_hand(reach, rows[first, 6:8])
        chains = {name: np.array(chain) for name, chain in json.loads(JOINTS.read_text(encoding="utf-8")).items()}
        self.thumb = chains.pop(THUMB)
        palm = np.min([np.linalg.norm(open_hand - chain[0], axis=1) for chain in chains.values()], axis=0)
        palm = (palm < 4.5) & (open_hand[:, 0] < min(chain[0, 0] for chain in chains.values()))
        turn, by = trimmed_fit(open_hand[palm], self.held[palm])
        print("regrip: the palm of the open hand lies on that of the held one within", round(float(np.median(np.linalg.norm(open_hand[palm] @ turn.T + by - self.held[palm], axis=1))), 3), "cm")
        leans = PALM_LEANS - np.degrees(np.arctan2(turn[1, 2], turn[2, 2]))
        wrist = np.abs(open_hand[:, 0] - WRIST_CM) < 0.6
        wrist = self.held[wrist].mean(axis=0)
        share = rising((open_hand[:, 0] - WRIST_CM + WRIST_BENDS_CM) / (2.0 * WRIST_BENDS_CM))
        lowered = lambda points, part: turned(points - wrist, -leans * part) + wrist
        self.held = lowered(self.held, share)
        self.open = lowered(open_hand @ turn.T + by, 1.0)
        self.chains = {name: lowered(chain @ turn.T + by, 1.0) for name, chain in chains.items()}
        self.thumb = lowered(self.thumb @ turn.T + by, 1.0)
        print("regrip: the palm leans", round(float(leans), 1), "degrees more")
        knuckles = np.mean([chain[0] for chain in self.chains.values()], axis=0)
        self.shift = np.array([0.0, KNUCKLES_AHEAD_CM - knuckles[1], KNUCKLES_UP_CM - knuckles[2]])

    def closed(self):
        open_hand, held = self.open + self.shift, self.held + self.shift
        names = list(self.chains)
        chains = [self.chains[name] + self.shift for name in names]
        off = np.array([off_the_chain(open_hand, chain) for chain in chains])
        own = np.exp(-((off / OWN_FINGER_CM) ** 2 - (off.min(axis=0) / OWN_FINGER_CM) ** 2) / 4.0)
        own /= own.sum(axis=0)
        bent, ahead = np.zeros_like(open_hand), np.zeros(len(open_hand))
        for index, name in enumerate(names):
            chain = lengthened(chains[index], chains[index], LONGER[name])
            finger = Finger(lengthened(open_hand, chains[index], LONGER[name]), chain, FINGER_ALONG_CM[name], self.bar)
            bends, gaps = finger.closed(own[index] > 0.9)
            print("regrip:", name, "bends", np.round(bends, 1).tolist(), "cm from the bar at each bone", gaps)
            bent += own[index][:, None] * finger.bent(bends)
            way = glb.unit(chains[index][1] - chains[index][0])
            ahead += own[index] * rising(((open_hand - chains[index][0]) @ way + 1.6) / 1.2)
        ahead *= 1.0 - rising((off.min(axis=0) - FINGER_ENDS_CM[0]) / (FINGER_ENDS_CM[1] - FINGER_ENDS_CM[0]))
        held = Thumb(open_hand, held, self.thumb + self.shift, self.bar).closed()
        places = held + ahead[:, None] * (bent - held)
        pushed, deepest = pressed_out(places, self.bar)
        print("regrip: flesh pressed back by at most", round(deepest, 2), "cm")
        return pushed

    def written(self, places):
        rows = self.parts[FLESH].reshape(-1, 8).copy()
        spot = places + np.array([0.0, *self.bar.middle])
        world = np.outer(spot[:, 0], self.bar.along) + np.outer(spot[:, 1], self.bar.ahead) + np.outer(spot[:, 2], [0.0, 0.0, 1.0])
        file = world[:, UP_IS_Z] / 100.0
        faces = self.back.reshape(-1, 3)
        across = np.cross(file[faces[:, 1]] - file[faces[:, 0]], file[faces[:, 2]] - file[faces[:, 0]])
        facing = np.zeros_like(file)
        for corner in range(3):
            np.add.at(facing, faces[:, corner], across)
        rows[:, :3], rows[:, 3:6] = file[self.back], glb.unit(facing)[self.back]
        return {**self.parts, FLESH: rows.reshape(-1, 3, 8)}

    def shift_in_the_world(self):
        return (self.shift[1] * self.bar.ahead + self.shift[2] * np.array([0.0, 0.0, 1.0])) / 100.0


def main():
    parser = argparse.ArgumentParser(description="Close the four fingers of the hand on the can round its bar without Blender. The palm leans to where the knuckles stand up, the arm is moved a little and the thumb closes; the fingers are taken from the open hand, which has no pinched skin, bent about their own joints until they lie on the bar, and flesh that is still inside the bar is pressed out to its surface. The frame of the sleeve moves with the arm, so resleeve.py must lay the sleeve afterwards.")
    parser.add_argument("--meshes", type=Path, default=MESHES, help="folder of hand_carry.glb and hand_reach.glb")
    parser.add_argument("--out", type=Path, default=MESHES)
    parser.add_argument("--frames", type=Path, default=resleeve.FRAMES)
    parser.add_argument("--frames-out", type=Path)
    args = parser.parse_args()
    hand = Hand(args.meshes, checks.Bar(checks.can_in_the_hand()))
    parts = hand.written(hand.closed())
    frames = json.loads(args.frames.read_text(encoding="utf-8"))
    for place in ("start", "middle"):
        frames[CARRY][place] = (np.array(frames[CARRY][place]) + resleeve.from_the_file(hand.shift_in_the_world()[UP_IS_Z])).tolist()
    (args.frames_out or args.frames).write_text(json.dumps(frames, indent=1) + "\n", encoding="utf-8", newline="\n")
    args.out.mkdir(parents=True, exist_ok=True)
    (args.out / f"{CARRY}.glb").write_bytes(glb.written(CARRY, parts))


if __name__ == "__main__":
    main()
