import math
from itertools import product

import numpy as np
from mathutils import Vector

from grip import BEHIND_IS_ENOUGH_M, DEEPEST_M, DEPTH_STEP_M, FINGER_GIVES_M, FINGERS, GAPS_COUNT, METACARPALS, PALM_GIVES_M, Finger, Flesh, hand_frame, side_by_side, straighten_wrist, wrist_bend
from miner import direction, spin

INTO_COSTS = 8.0
EFFORT_COSTS = 0.00003
ALONG_A_BONE = np.linspace(0.0, 1.0, 6)
THUMB_TURNS = (range(-60, 41, 10), range(0, 61, 10), range(0, 61, 15), range(0, 76, 15))
THUMB_STEPS = (5, 5, 2, 2, 1, 1)
THUMB_LIMITS = ((-60, 45), (0, 65), (0, 65), (0, 80))
OVER = (2, 3)


class Wire:
    def __init__(self, starts, ends, radius):
        self.starts, self.lines, self.radius = starts, ends - starts, radius
        self.squares = np.maximum((self.lines**2).sum(axis=1), 1e-12)

    @classmethod
    def arched(cls, spec):
        tilt = math.radians(spec["knuckles_up"])
        yaw = math.atan2(-spec["first"][0], -spec["first"][1])
        half = spec["arch"]
        path = [(-aside, drop) for aside, drop in reversed(half[1:])] + list(half)
        points = np.array([
            (
                aside * math.sin(yaw) * math.cos(tilt) - drop * math.sin(tilt),
                -aside * math.sin(yaw) * math.sin(tilt) - drop * math.cos(tilt),
                aside * math.cos(yaw),
            )
            for aside, drop in path
        ])
        return cls(points[:-1], points[1:], spec["wire"])

    def beside(self, low, high):
        ends = self.starts + self.lines
        chosen = (np.maximum(self.starts[:, 2], ends[:, 2]) >= low) & (np.minimum(self.starts[:, 2], ends[:, 2]) <= high)
        return Wire(self.starts[chosen], ends[chosen], self.radius)

    def gaps(self, points):
        off = points[:, None, :] - self.starts
        share = np.clip((off * self.lines).sum(axis=2) / self.squares, 0.0, 1.0)
        return np.linalg.norm(off - share[..., None] * self.lines, axis=2).min(axis=1) - self.radius

    def ahead_at(self, side):
        ends = self.starts + self.lines
        return float(np.interp(side, np.append(self.starts[:, 2], ends[-1, 2]), np.append(self.starts[:, 0], ends[-1, 0])))

    def placed(self, on_wire, axes):
        turn = np.array(axes)
        starts = np.array(on_wire) + self.starts @ turn
        return starts, starts + self.lines @ turn


class WireFinger(Finger):
    def __init__(self, wire, *hold):
        super().__init__(*hold)
        self.wire = wire.beside(self.sides.min() - 0.004, self.sides.max() + 0.004)
        self.wire_ahead = wire.ahead_at(float(self.sides.mean()))
        self.curled = self.parts[1] | self.parts[2]

    def gaps(self, points):
        out = self.wire.gaps(np.column_stack([points, self.sides]))
        return [float(out[part].min()) for part in self.parts]

    def looseness(self, bends):
        points = self.bent(bends)
        gaps = self.gaps(points)
        behind = max(float(points[self.parts[2], 0].min()) - self.wire_ahead, -BEHIND_IS_ENOUGH_M)
        into_the_wire = max(FINGER_GIVES_M - min(gaps), 0.0)
        behind_the_wire = self.curled & (points[:, 0] < self.wire_ahead)
        into_the_palm = max(float(points[behind_the_wire, 1].max(initial=0.0)), 0.0)
        return behind + GAPS_COUNT * sum(max(gap, 0.0) for gap in gaps) + INTO_COSTS * (into_the_wire + into_the_palm)


def laid_under_the_fingers(flesh, knuckles, axes, wire):
    names = [f"metacarpal{index}" for index in METACARPALS] + [f"finger{finger}-1" for finger in FINGERS]
    skin = np.any([flesh.part(name) for name in names], axis=0)
    points = (flesh.now()[skin] - np.array(knuckles)) @ np.array(axes).T
    depth = DEEPEST_M
    while depth > wire.radius and wire.gaps(points + (0.0, depth, 0.0)).min() > PALM_GIVES_M:
        depth -= DEPTH_STEP_M
    return knuckles - axes[1] * depth


def about(axis, degrees):
    x, y, z = axis
    turn = math.radians(degrees)
    cross = np.array([[0.0, -z, y], [z, 0.0, -x], [-y, x, 0.0]])
    return np.eye(3) + math.sin(turn) * cross + (1.0 - math.cos(turn)) * cross @ cross


class Thumb:
    def __init__(self, flesh, normal, ahead, bar, wire_ends, wire_radius):
        bones = flesh.rig.pose.bones
        self.bones = [bones[f"finger1-{joint}.{flesh.side}"] for joint in (1, 2, 3)]
        self.joints = [np.array(bone.head) for bone in self.bones] + [np.array(self.bones[2].tail)]
        lower = direction(self.bones[1])
        self.normal = normal
        self.down = lower.cross((normal + ahead * 0.6).normalized()).normalized()
        self.across = lower.cross((normal * 0.6 - bar).normalized()).normalized()
        self.thick = np.repeat([flesh.thickness(f"finger1-{joint}") for joint in (1, 2, 3)], len(ALONG_A_BONE))
        names = [f"finger{finger}-{joint}" for finger in FINGERS for joint in (1, 2, 3)]
        held = [bones[f"{name}.{flesh.side}"] for name in names]
        starts, ends = wire_ends
        self.starts = np.vstack([[np.array(bone.head) for bone in held], starts])
        self.lines = np.vstack([[np.array(bone.tail) for bone in held], ends]) - self.starts
        self.round = np.array([flesh.thickness(name) for name in names] + [wire_radius] * len(starts))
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

    def looseness(self, turns):
        gaps = self.gaps(turns)
        tip = gaps[-len(ALONG_A_BONE):]
        away = sum(max(float(tip[:, over].min()), 0.0) for over in self.over)
        into = np.maximum(FINGER_GIVES_M - gaps.min(axis=0), 0.0).sum()
        return away + INTO_COSTS * float(into) + EFFORT_COSTS * sum(abs(turn) for turn in turns)

    def fold(self):
        best = min(product(*THUMB_TURNS), key=self.looseness)
        for step in THUMB_STEPS:
            near = [[turn for turn in (at - step, at, at + step) if low <= turn <= high] for at, (low, high) in zip(best, THUMB_LIMITS)]
            best = min(product(*near), key=self.looseness)
        swing, down, second, third = best
        across = Vector(about(self.down, down) @ about(self.normal, swing) @ np.array(self.across))
        gaps = self.gaps(best)
        for bone, axis, degrees in ((self.bones[0], self.normal, swing), (self.bones[0], self.down, down), (self.bones[1], across, second), (self.bones[2], across, third)):
            spin(bone, axis, degrees)
        over = [round(float(gaps[-len(ALONG_A_BONE):][:, chosen].min()) * 1000.0, 1) for chosen in self.over]
        print("wire: thumb turns", best, "tip from the first and second finger", over, "deepest", round(float(gaps.min()) * 1000.0, 1), "millimetres")


def close_on_a_wire(rig, signs, side, skin, spec):
    flesh = Flesh(skin, rig, side)
    bones = rig.pose.bones
    normal, heads, bar, ahead, up = hand_frame(rig, signs, side)
    axes = (ahead, up, bar)
    side_by_side(bones, side, bar, ahead, up, spec["gather"])
    for finger in FINGERS:
        spin(bones[f"finger{finger}-1.{side}"], bar, -spec["knuckles_bend"])
    wire = Wire.arched(spec)
    knuckles = sum(heads, Vector()) / len(heads) + ahead * spec["past_the_knuckles"]
    on_wire = laid_under_the_fingers(flesh, knuckles, axes, wire)
    for finger in FINGERS:
        closed = WireFinger(wire, flesh, finger, on_wire, bar, ahead, up, spec["wire"])
        bends = closed.close()
        gaps = [round(gap * 1000.0, 1) for gap in closed.gaps(closed.bent(bends))]
        print("wire: finger", finger, "bends", bends, "millimetres from the wire at each bone", gaps, "beside the middle", round(float(closed.sides.mean()) * 1000.0, 1))
    Thumb(flesh, normal, ahead, bar, wire.placed(on_wire, axes), spec["wire"]).fold()
    held = bones[f"metacarpal2.{side}"].matrix.inverted() @ on_wire
    tilt = math.radians(spec["knuckles_up"])
    straighten_wrist(rig, side, bar, ahead * math.cos(tilt) - up * math.sin(tilt), spec)
    print("wire: below the knuckles", round((knuckles - on_wire).length, 4), "wrist", round(wrist_bend(rig, side), 1))
    return held
