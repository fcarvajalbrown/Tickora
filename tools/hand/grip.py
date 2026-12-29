import math

import numpy as np
from mathutils import Vector

from miner import direction, palm_normal, spin

FINGERS = (2, 3, 4, 5)
METACARPALS = (1, 2, 3, 4)
STEP = 2
TOUCH_M = -0.0005
PALM_GIVES_M = -0.002
DEEPEST_M, DEPTH_STEP_M = 0.05, 0.00025
MOST = (80, 110, 76)
MISSED = (60, 90, 50)
OUTER_PART = (0.35, 0.2, 0.15)
MOST_TILT = 45
THUMB_FROM = (-16, 0, 0)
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

    def now(self):
        moves = np.array([np.array(self.rig.pose.bones[name].matrix) @ back for name, back in zip(self.bones, self.back)])
        return np.einsum("vb,bij,vj->vi", self.weights, moves, self.rest)[:, :3]

    def part(self, name, beyond=None):
        name = f"{name}.{self.side}"
        chosen = self.leading == self.bones.index(name)
        if beyond is None:
            return chosen
        bone = self.rig.data.bones[name]
        head, tail = np.array(bone.head_local), np.array(bone.tail_local)
        share = (self.rest[:, :3] - head) @ (tail - head) / ((tail - head) @ (tail - head))
        return chosen & (share > beyond)


def gap(points, on_bar, bar, radius):
    off = points - np.array(on_bar)
    along = np.array(bar)
    off = off - (off @ along)[:, None] * along
    return float((np.linalg.norm(off, axis=1) - radius).min())


def side_by_side(bones, side, bar, ahead, up):
    for finger in FINGERS:
        bone = bones[f"finger{finger}-1.{side}"]
        now = direction(bone)
        spin(bone, up, math.degrees(math.atan2(now.dot(bar), now.dot(ahead))))


def laid_in_the_palm(flesh, knuckles, bar, up, radius):
    palm = np.any([flesh.part(f"metacarpal{index}") for index in METACARPALS], axis=0)
    points = flesh.now()[palm]
    depth = DEEPEST_M
    while depth > radius and gap(points, knuckles - up * depth, bar, radius) > PALM_GIVES_M:
        depth -= DEPTH_STEP_M
    return knuckles - up * depth


def close_finger(flesh, bones, finger, on_bar, bar, radius):
    bends = []
    for joint, (most, missed, outer) in enumerate(zip(MOST, MISSED, OUTER_PART), 1):
        bone = bones[f"finger{finger}-{joint}.{flesh.side}"]
        skin = flesh.part(f"finger{finger}-{joint}", outer)
        bend = 0
        while bend < most and gap(flesh.now()[skin], on_bar, bar, radius) > TOUCH_M:
            spin(bone, bar, -STEP)
            bend += STEP
        if bend >= most:
            spin(bone, bar, most - missed)
            bend = missed
        bends.append(bend)
    return bends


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
    for joint, (start, most) in enumerate(zip(THUMB_FROM, THUMB_MOST), 1):
        bone = bones[f"finger1-{joint}.{side}"]
        skin = np.any([flesh.part(f"finger1-{at}", OUTER_PART[0] if at == joint else None) for at in range(joint, 4)], axis=0)
        touches = lambda: min(gap(flesh.now()[skin], on_bar, bar, spec["bar"]) for on_bar in bars) <= TOUCH_M
        spin(bone, hinge, start)
        bend = start
        while bend < most and not touches():
            spin(bone, hinge, STEP)
            bend += STEP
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


def close_on_a_bar(rig, signs, side, skin, spec):
    flesh = Flesh(skin, rig, side)
    bones = rig.pose.bones
    normal = palm_normal(rig, side, signs[side])
    heads = [bones[f"finger{finger}-1.{side}"].head.copy() for finger in FINGERS]
    bar = (heads[0] - heads[-1]).normalized()
    ahead = direction(bones[f"metacarpal2.{side}"])
    ahead = (ahead - bar * ahead.dot(bar)).normalized()
    up = bar.cross(ahead)
    assert up.dot(normal) < 0.0
    side_by_side(bones, side, bar, ahead, up)
    knuckles = sum(heads, Vector()) / len(heads) + ahead * spec["past_the_knuckles"]
    on_bar = laid_in_the_palm(flesh, knuckles, bar, up, spec["bar"])
    bends = {finger: close_finger(flesh, bones, finger, on_bar, bar, spec["bar"]) for finger in FINGERS}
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
