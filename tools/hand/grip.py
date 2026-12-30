import math
from itertools import product

import numpy as np
from mathutils import Matrix, Vector

from miner import direction, palm_normal, spin
from thumb import FINGER_GIVES_M, FINGERS, Thumb

METACARPALS = (1, 2, 3, 4)
WIDE_STEP = 5
PALM_GIVES_M = -0.002
DEEPEST_M, DEPTH_STEP_M = 0.05, 0.00025
MOST = (80, 110, 76)
BEHIND_IS_ENOUGH_M = 0.014
GAPS_COUNT = 0.3
OUTER_PART = 0.35
MOST_TILT = 45
BAR_REACH_M = 0.06
UP = Vector((0.0, 0.0, 1.0))


class Flesh:
    def __init__(self, skin, rig, side):
        self.rig, self.side = rig, side
        names = {group.index: group.name for group in skin.vertex_groups if group.name in rig.data.bones}
        self.bones = sorted(names.values())
        column = {name: at for at, name in enumerate(self.bones)}
        points = np.array([vertex.co for vertex in skin.data.vertices])
        self.rest = np.hstack([points, np.ones((len(points), 1))])
        self.weights = np.zeros((len(points), len(self.bones)))
        for vertex in skin.data.vertices:
            for group in vertex.groups:
                if group.group in names:
                    self.weights[vertex.index, column[names[group.group]]] = group.weight
        self.weights /= np.maximum(self.weights.sum(axis=1), 1e-9)[:, None]
        self.leading = self.weights.argmax(axis=1)
        self.back = [np.array(rig.data.bones[name].matrix_local.inverted()) for name in self.bones]

    def moves(self):
        return np.array([np.array(self.rig.pose.bones[name].matrix) @ back for name, back in zip(self.bones, self.back)])

    def now(self):
        return np.einsum("vb,bij,vj->vi", self.weights, self.moves(), self.rest)[:, :3]

    def part(self, name, beyond=None):
        name = f"{name}.{self.side}"
        chosen = self.leading == self.bones.index(name)
        if beyond is None:
            return chosen
        bone = self.rig.data.bones[name]
        head, tail = np.array(bone.head_local), np.array(bone.tail_local)
        share = (self.rest[:, :3] - head) @ (tail - head) / ((tail - head) @ (tail - head))
        return chosen & (share > beyond)

    def thickness(self, name):
        bone = self.rig.data.bones[f"{name}.{self.side}"]
        head, tail = np.array(bone.head_local), np.array(bone.tail_local)
        axis = (tail - head) / np.linalg.norm(tail - head)
        off = self.rest[self.part(name), :3] - head
        return float(np.median(np.linalg.norm(off - (off @ axis)[:, None] * axis, axis=1)))


def gap(points, on_bar, bar, radius):
    off = points - np.array(on_bar)
    along = np.array(bar)
    off = off - (off @ along)[:, None] * along
    return float((np.linalg.norm(off, axis=1) - radius).min())


def side_by_side(bones, side, bar, ahead, up, gather=(0.0, 0.0, 0.0, 0.0)):
    for finger, aside in zip(FINGERS, gather):
        bone = bones[f"finger{finger}-1.{side}"]
        now = direction(bone)
        spin(bone, up, math.degrees(math.atan2(now.dot(bar), now.dot(ahead))) - aside)


def laid_in_the_palm(flesh, knuckles, bar, up, radius, least):
    palm = np.any([flesh.part(f"metacarpal{index}") for index in METACARPALS], axis=0)
    points = flesh.now()[palm]
    depth = DEEPEST_M
    while depth > radius and gap(points, knuckles - up * depth, bar, radius) > PALM_GIVES_M:
        depth -= DEPTH_STEP_M
    return knuckles - up * max(depth, least)


class Finger:
    def __init__(self, flesh, finger, on_bar, bar, ahead, up, radius):
        names = [f"finger{finger}-{joint}.{flesh.side}" for joint in (1, 2, 3)]
        parts = [flesh.part(f"finger{finger}-{joint}", OUTER_PART if joint == 1 else None) for joint in (1, 2, 3)]
        chosen = np.any(parts, axis=0)
        across = np.array([[*axis, -axis.dot(on_bar)] for axis in (ahead, up)] + [[0.0, 0.0, 0.0, 1.0]])
        moves = across @ flesh.moves()
        led = flesh.weights[chosen][:, :, None] * np.einsum("bij,vj->vbi", moves, flesh.rest[chosen])
        columns = [flesh.bones.index(name) for name in names]
        self.led = [led[:, column] for column in columns]
        self.still = led.sum(axis=1) - sum(self.led)
        self.parts = [part[chosen] for part in parts]
        self.bones = [flesh.rig.pose.bones[name] for name in names]
        self.heads = [(across @ np.array([*bone.head, 1.0]))[:2] for bone in self.bones]
        self.bar, self.radius = bar, radius
        self.sides = (flesh.now()[chosen] - np.array(on_bar)) @ np.array(bar)

    def bent(self, bends):
        points, turn = self.still.copy(), np.eye(3)
        for led, head, bend in zip(self.led, self.heads, bends):
            turn = turn @ turned_about(head, -bend)
            points += led @ turn.T
        return points[:, :2]

    def gaps(self, points):
        out = np.linalg.norm(points, axis=1) - self.radius
        return [float(out[part].min()) for part in self.parts]

    def looseness(self, bends):
        points = self.bent(bends)
        gaps = self.gaps(points)
        if min(gaps) < self.deepest:
            return math.inf
        behind = max(float(points[self.parts[2], 0].min()), -BEHIND_IS_ENOUGH_M)
        return behind + GAPS_COUNT * sum(max(gap, 0.0) for gap in gaps)

    def close(self, at_the_knuckle=MOST[0], gives=FINGER_GIVES_M, least=0):
        limits = (at_the_knuckle, *MOST[1:])
        self.deepest = min(gives, self.gaps(self.bent((0, 0, 0)))[0])
        firm = [range(least, limits[0] + 1, WIDE_STEP), *(range(0, most + 1, WIDE_STEP) for most in limits[1:])]
        best = min(product(*firm), key=self.looseness)
        if math.isinf(self.looseness(best)):
            print("grip: no hold with the knuckle bent by", least, "or more; closed without that")
            least = 0
            best = min(product(*(range(0, most + 1, WIDE_STEP) for most in limits)), key=self.looseness)
        lows = (least, 0, 0)
        near = [range(max(bend - WIDE_STEP, low), min(bend + WIDE_STEP, most) + 1) for bend, most, low in zip(best, limits, lows)]
        best = min(product(*near), key=self.looseness)
        for bone, bend in zip(self.bones, best):
            spin(bone, self.bar, -bend)
        print("grip: finger tip", round(float(self.bent(best)[self.parts[2], 0].min()) * 1000.0, 1), "millimetres ahead of the middle of the bar")
        return list(best)


def turned_about(head, degrees):
    turn = math.radians(degrees)
    sin, cos = math.sin(turn), math.cos(turn)
    (x, y) = head
    return np.array([[cos, -sin, x - cos * x + sin * y], [sin, cos, y - sin * x - cos * y], [0.0, 0.0, 1.0]])


def tilted_over(flesh, on_bar, bar, ahead, up, spec):
    skin = np.any([flesh.part(name) for name in ("wrist", *(f"metacarpal{index}" for index in METACARPALS))], axis=0)
    points = flesh.now()[skin]
    for degrees in range(spec["heel_up"], MOST_TILT + 1):
        turn = math.radians(degrees)
        level = ahead * math.cos(turn) + up * math.sin(turn)
        near = on_bar - level * spec["next_bar"]
        if gap(points, near, bar, spec["bar"]) > PALM_GIVES_M:
            break
    return degrees, level, near


def fold_thumb(flesh, normal, ahead, bars, bar, spec):
    along = np.array(bar) * BAR_REACH_M
    starts = np.array([np.array(on_bar) - along for on_bar in bars])
    ends = np.array([np.array(on_bar) + along for on_bar in bars])
    Thumb(flesh, normal, ahead, bar, (starts, ends), spec["bar"], spec["thumb_gives"]).fold(spec["thumb_bends"], spec.get("thumb_over"), spec.get("thumb_under"))


def straighten_wrist(rig, side, bar, level, spec):
    first, forearm = Vector(spec["first"]).normalized(), Vector(spec["forearm"]).normalized()
    ahead = UP.cross(first)
    there = bar * forearm.dot(first) + level * forearm.dot(ahead) + bar.cross(level) * forearm.dot(UP)
    fore = -direction(rig.pose.bones[f"lowerarm02.{side}"])
    swing = there.rotation_difference(fore)
    spin(rig.pose.bones[f"wrist.{side}"], swing.axis, math.degrees(swing.angle))


def wrist_bend(rig, side):
    bones = rig.pose.bones
    hand = bones[f"finger3-1.{side}"].head - bones[f"wrist.{side}"].head
    return math.degrees(hand.angle(direction(bones[f"lowerarm02.{side}"])))


def hand_frame(rig, signs, side):
    bones = rig.pose.bones
    normal = palm_normal(rig, side, signs[side])
    heads = [bones[f"finger{finger}-1.{side}"].head.copy() for finger in FINGERS]
    bar = (heads[0] - heads[-1]).normalized()
    ahead = direction(bones[f"metacarpal2.{side}"])
    ahead = (ahead - bar * ahead.dot(bar)).normalized()
    up = bar.cross(ahead)
    assert up.dot(normal) < 0.0
    return normal, heads, bar, ahead, up


def close_on_a_bar(rig, signs, side, skin, spec):
    flesh = Flesh(skin, rig, side)
    bones = rig.pose.bones
    normal, heads, bar, ahead, up = hand_frame(rig, signs, side)
    askew = Matrix.Rotation(math.radians(spec["askew"]), 3, up)
    bar, ahead = askew @ bar, askew @ ahead
    side_by_side(bones, side, bar, ahead, up, spec["gather"])
    knuckles = sum(heads, Vector()) / len(heads) + ahead * spec["past_the_knuckles"] + bar * spec.get("aside", 0.0)
    on_bar = laid_in_the_palm(flesh, knuckles, bar, up, spec["bar"], spec["under_the_knuckles"])
    bends = {finger: Finger(flesh, finger, on_bar, bar, ahead, up, spec["bar"]).close(spec["at_the_knuckle"][finger], spec["flesh_gives"], spec.get("least_at_the_knuckle", 0)) for finger in FINGERS}
    if "next_bar" in spec:
        tilt, level, near = tilted_over(flesh, on_bar, bar, ahead, up, spec)
        bars = (on_bar, near)
    else:
        tilt, bars = -spec["knuckles_up"], (on_bar,)
        level = ahead * math.cos(math.radians(tilt)) + up * math.sin(math.radians(tilt))
    fold_thumb(flesh, normal, ahead, bars, bar, spec)
    hand = bones[f"metacarpal2.{side}"].matrix.copy()
    held, lies = hand.inverted() @ on_bar, hand.to_3x3().inverted() @ bar
    straighten_wrist(rig, side, bar, level, spec)
    print("grip: bends", bends, "bar below the knuckles", round((knuckles - on_bar).length, 4), "tilt", tilt, "wrist", round(wrist_bend(rig, side), 1))
    points = flesh.now()
    on_bar = bones[f"metacarpal2.{side}"].matrix @ held
    bar = (bones[f"metacarpal2.{side}"].matrix.to_3x3() @ lies).normalized()
    for finger in (1, *FINGERS):
        gaps = [round(gap(points[flesh.part(f"finger{finger}-{joint}")], on_bar, bar, spec["bar"]) * 1000.0, 1) for joint in (1, 2, 3)]
        print("grip: finger", finger, "millimetres from the bar at each bone", gaps)
    return held, lies
