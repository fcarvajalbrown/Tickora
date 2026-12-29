import math
from itertools import product

import numpy as np
from mathutils import Vector

from miner import direction, palm_normal, spin

FINGERS = (2, 3, 4, 5)
METACARPALS = (1, 2, 3, 4)
WIDE_STEP = 5
PALM_GIVES_M = -0.002
DEEPEST_M, DEPTH_STEP_M = 0.05, 0.00025
MOST = (80, 110, 76)
FINGER_GIVES_M = -0.0012
BEHIND_IS_ENOUGH_M = 0.008
GAPS_COUNT = 0.3
OUTER_PART = 0.35
MOST_TILT = 45
THUMB_BACK = -60
THUMB_MOST = (24, 40, 44)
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


def laid_in_the_palm(flesh, knuckles, bar, up, radius):
    palm = np.any([flesh.part(f"metacarpal{index}") for index in METACARPALS], axis=0)
    points = flesh.now()[palm]
    depth = DEEPEST_M
    while depth > radius and gap(points, knuckles - up * depth, bar, radius) > PALM_GIVES_M:
        depth -= DEPTH_STEP_M
    return knuckles - up * depth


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

    def close(self):
        self.deepest = min(FINGER_GIVES_M, self.gaps(self.bent((0, 0, 0)))[0])
        best = min(product(*(range(0, most + 1, WIDE_STEP) for most in MOST)), key=self.looseness)
        near = [range(max(bend - WIDE_STEP, 0), min(bend + WIDE_STEP, most) + 1) for bend, most in zip(best, MOST)]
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
    for degrees in range(MOST_TILT + 1):
        turn = math.radians(degrees)
        level = ahead * math.cos(turn) + up * math.sin(turn)
        near = on_bar - level * spec["next_bar"]
        if gap(points, near, bar, spec["bar"]) > PALM_GIVES_M:
            break
    return degrees, level, near


def lay_thumb(flesh, bones, normal, ahead, bars, bar, spec):
    side = flesh.side
    for joint, swing in enumerate(spec["thumb_swings"], 1):
        spin(bones[f"finger1-{joint}.{side}"], normal, swing)
    hinge = direction(bones[f"finger1-2.{side}"]).cross((normal + ahead * 0.6).normalized()).normalized()
    bends = []
    for joint, most in enumerate(THUMB_MOST, 1):
        bone = bones[f"finger1-{joint}.{side}"]
        skin = np.any([flesh.part(f"finger1-{at}", OUTER_PART if at == joint else None) for at in range(joint, 4)], axis=0)
        clear = lambda: min(gap(flesh.now()[skin], on_bar, bar, spec["bar"]) for on_bar in bars)
        bend = 0
        while bend > THUMB_BACK and clear() < FINGER_GIVES_M:
            spin(bone, hinge, -1)
            bend -= 1
        while bend < most and clear() > 0.0:
            spin(bone, hinge, 1)
            bend += 1
        if clear() < FINGER_GIVES_M:
            spin(bone, hinge, -1)
            bend -= 1
        bends.append(bend)
    return bends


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
    side_by_side(bones, side, bar, ahead, up)
    knuckles = sum(heads, Vector()) / len(heads) + ahead * spec["past_the_knuckles"]
    on_bar = laid_in_the_palm(flesh, knuckles, bar, up, spec["bar"])
    bends = {finger: Finger(flesh, finger, on_bar, bar, ahead, up, spec["bar"]).close() for finger in FINGERS}
    tilt, level, near = tilted_over(flesh, on_bar, bar, ahead, up, spec)
    bends[1] = lay_thumb(flesh, bones, normal, ahead, (on_bar, near), bar, spec)
    held = bones[f"metacarpal2.{side}"].matrix.inverted() @ on_bar
    straighten_wrist(rig, side, bar, level, spec)
    print("grip: bends", bends, "bar below the knuckles", round((knuckles - on_bar).length, 4), "tilt", tilt, "wrist", round(wrist_bend(rig, side), 1))
    points = flesh.now()
    on_bar = bones[f"metacarpal2.{side}"].matrix @ held
    bar = (bones[f"finger2-1.{side}"].head - bones[f"finger5-1.{side}"].head).normalized()
    for finger in (1, *FINGERS):
        gaps = [round(gap(points[flesh.part(f"finger{finger}-{joint}")], on_bar, bar, spec["bar"]) * 1000.0, 1) for joint in (1, 2, 3)]
        print("grip: finger", finger, "millimetres from the bar at each bone", gaps)
    return held
