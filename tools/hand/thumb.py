import math
from itertools import product

import numpy as np
from mathutils import Vector

from miner import direction, spin

FINGERS = (2, 3, 4, 5)
FINGER_GIVES_M = -0.0012
FLESH_GIVES_M = -0.006
INTO_COSTS = 8.0
EFFORT_COSTS = 0.00003
ALONG_A_BONE = np.linspace(0.0, 1.0, 6)
THUMB_TURNS = (range(-60, 41, 10), range(-50, 61, 10), range(0, 61, 15), range(0, 76, 15))
THUMB_TRIES = 24
THUMB_STEPS = (5, 5, 2, 2, 1, 1)
THUMB_LIMITS = ((-60, 45), (0, 65), (0, 65), (0, 80))
LAID_LIMITS = ((-60, 60), (-50, 65), (0, 65), (0, 80))
OVER = (2, 3)


def about(axis, degrees):
    x, y, z = axis
    turn = math.radians(degrees)
    cross = np.array([[0.0, -z, y], [z, 0.0, -x], [-y, x, 0.0]])
    return np.eye(3) + math.sin(turn) * cross + (1.0 - math.cos(turn)) * cross @ cross


class Thumb:
    def __init__(self, flesh, normal, ahead, bar, wire_ends, wire_radius, wire_gives=FINGER_GIVES_M):
        bones = flesh.rig.pose.bones
        self.bones = [bones[f"finger1-{joint}.{flesh.side}"] for joint in (1, 2, 3)]
        self.joints = [np.array(bone.head) for bone in self.bones] + [np.array(self.bones[2].tail)]
        lower = direction(self.bones[1])
        self.normal = normal
        self.sideways = lower.cross((normal * 0.05 - bar).normalized()).normalized()
        self.down = lower.cross((normal + ahead * 0.6).normalized()).normalized()
        self.across = lower.cross((normal * 0.6 - bar).normalized()).normalized()
        self.thick = np.repeat([flesh.thickness(f"finger1-{joint}") for joint in (1, 2, 3)], len(ALONG_A_BONE))
        names = [f"finger{finger}-{joint}" for finger in FINGERS for joint in (1, 2, 3)]
        self.names = names
        held = [bones[f"{name}.{flesh.side}"] for name in names]
        starts, ends = wire_ends
        self.starts = np.vstack([[np.array(bone.head) for bone in held], starts])
        self.lines = np.vstack([[np.array(bone.tail) for bone in held], ends]) - self.starts
        self.round = np.array([flesh.thickness(name) for name in names] + [wire_radius] * len(starts))
        self.gives = np.array([FLESH_GIVES_M] * len(names) + [wire_gives] * len(starts))
        self.target = None
        self.held = {name: (np.array(bone.head), np.array(bone.tail)) for name, bone in zip(names, held)}
        self.flesh = {name: flesh.thickness(name) for name in names}
        self.over = [[names.index(f"finger{finger}-{joint}") for joint in (2, 3)] for finger in OVER]

    def spots(self, turns):
        swing, down, second, third = turns
        first = about(self.down, down) @ about(self.normal, swing)
        across = first @ np.array(self.across)
        middle = about(across, second) @ first
        last = about(across, third) @ middle
        joints = [self.joints[0]]
        for turn, start, end in zip((first, middle, last), self.joints, self.joints[1:]):
            joints.append(joints[-1] + turn @ (end - start))
        return np.vstack([start + ALONG_A_BONE[:, None] * (end - start) for start, end in zip(joints, joints[1:])])

    def gaps(self, turns):
        off = self.spots(turns)[:, None, :] - self.starts
        share = np.clip((off * self.lines).sum(axis=2) / (self.lines**2).sum(axis=1), 0.0, 1.0)
        return np.linalg.norm(off - share[..., None] * self.lines, axis=2) - self.thick[:, None] - self.round

    def laid_over(self, shares):
        first, second = (self.held[f"finger{finger}-2"] for finger in OVER)
        spots = [start + (end - start) * shares[0] for start, end in (first, second)]
        outward = np.array(self.normal)
        line = first[1] - first[0]
        before = self.held["finger2-1"][1] - self.held["finger2-1"][0]
        outward = before - line * (before @ line) / (line @ line)
        outward /= np.linalg.norm(outward)
        middle = spots[0] + (spots[1] - spots[0]) * shares[1]
        return middle + outward * (self.flesh["finger2-2"] + self.thick[-1])

    def pressed_under(self, shares):
        ends = [self.held[f"finger{finger}-3"] for finger in OVER]
        spots = [start + (end - start) * shares[0] for start, end in ends]
        middle = spots[0] + (spots[1] - spots[0]) * shares[1]
        bar_start, bar_line = self.starts[len(self.names)], self.lines[len(self.names)]
        off = middle - bar_start
        away = off - bar_line * (off @ bar_line) / (bar_line @ bar_line)
        return middle + away / np.linalg.norm(away) * (self.flesh["finger2-3"] + self.thick[-1])

    def looseness(self, turns):
        gaps = self.gaps(turns)
        if self.target is not None:
            pad = self.spots(turns)[-2]
            into = np.maximum(self.gives - gaps[len(ALONG_A_BONE):].min(axis=0), 0.0).sum()
            return float(np.linalg.norm(pad - self.target)) + INTO_COSTS * float(into) + EFFORT_COSTS * sum(abs(turn) for turn in turns)
        tip = gaps[-len(ALONG_A_BONE):]
        away = sum(max(float(tip[:, over].min()), 0.0) for over in self.over)
        into = np.maximum(FINGER_GIVES_M - gaps.min(axis=0), 0.0).sum()
        return away + INTO_COSTS * float(into) + EFFORT_COSTS * sum(abs(turn) for turn in turns)

    def settled(self, best, limits):
        for step in THUMB_STEPS:
            near = [[turn for turn in (at - step, at, at + step) if low <= turn <= high] for at, (low, high) in zip(best, limits)]
            best = min(product(*near), key=self.looseness)
        return best

    def fold(self, least_bends=(0, 0), over=None, under=None):
        if under is not None:
            self.across = self.sideways
            self.target = self.pressed_under(under)
        elif over is not None:
            self.across = self.sideways
            self.target = self.laid_over(over)
        reach = THUMB_LIMITS if self.target is None else LAID_LIMITS
        limits = (*reach[:2], *((least, most) for least, (_, most) in zip(least_bends, reach[2:])))
        allowed = [[turn for turn in turns if low <= turn <= high] for turns, (low, high) in zip(THUMB_TURNS, limits)]
        starts = sorted(product(*allowed), key=self.looseness)[:THUMB_TRIES]
        best = min((self.settled(start, limits) for start in starts), key=self.looseness)
        swing, down, second, third = best
        across = Vector(about(self.down, down) @ about(self.normal, swing) @ np.array(self.across))
        gaps = self.gaps(best)
        for bone, axis, degrees in ((self.bones[0], self.normal, swing), (self.bones[0], self.down, down), (self.bones[1], across, second), (self.bones[2], across, third)):
            spin(bone, axis, degrees)
        over = [round(float(gaps[-len(ALONG_A_BONE):][:, chosen].min()) * 1000.0, 1) for chosen in self.over]
        print("thumb: turns", best, "tip from the first and second finger", over, "deepest", round(float(gaps.min()) * 1000.0, 1), "millimetres")
        if self.target is not None:
            nearest = gaps[len(ALONG_A_BONE):].min(axis=0)
            print("thumb: laid", round(float(np.linalg.norm(self.spots(best)[-2] - self.target)) * 1000.0, 1), "millimetres from where it should lie; nearest to it", {self.names[at] if at < len(self.names) else "wire": round(float(nearest[at]) * 1000.0, 1) for at in np.argsort(nearest)[:4]})
