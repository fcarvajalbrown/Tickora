import math

import numpy as np
from mathutils import Vector

from grip import FINGER_GIVES_M, FINGERS, Finger, Flesh, hand_frame, side_by_side, straighten_wrist, wrist_bend
from miner import spin
from thumb import INTO_COSTS, Thumb

OPENS_BY = 0.01
PALM_OVER_THE_WIRE_M = 0.007
BEFORE_THE_WIRE_M = 0.022


class Wire:
    def __init__(self, starts, ends, radius):
        self.starts, self.lines, self.radius = starts, ends - starts, radius
        self.squares = np.maximum((self.lines**2).sum(axis=1), 1e-12)

    @classmethod
    def arched(cls, spec):
        tilt = math.radians(spec["knuckles_up"])
        yaw = math.atan2(-spec["first"][0], -spec["first"][1]) + math.radians(spec["arch_turns"])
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

    def placed(self, on_wire, axes):
        turn = np.array(axes)
        starts = np.array(on_wire) + self.starts @ turn
        return starts, starts + self.lines @ turn


class WireFinger(Finger):
    def __init__(self, wire, *hold):
        super().__init__(*hold)
        self.wire = wire.beside(self.sides.min() - 0.004, self.sides.max() + 0.004)
        self.curled = self.parts[1] | self.parts[2]

    def gaps(self, points):
        out = self.wire.gaps(np.column_stack([points, self.sides]))
        return [float(out[part].min()) for part in self.parts]


class FingerInAFist(WireFinger):
    def __init__(self, wanted, *hold):
        super().__init__(*hold)
        self.wanted = wanted

    def looseness(self, bends):
        points = self.bent(bends)
        into_the_wire = max(FINGER_GIVES_M - min(self.gaps(points)), 0.0)
        under_the_palm = self.curled & (points[:, 0] < 0.0)
        into_the_palm = max(float(points[under_the_palm, 1].max(initial=0.0)) - PALM_OVER_THE_WIRE_M, 0.0)
        before_the_wire = max(BEFORE_THE_WIRE_M - float(points[self.parts[1], 0].max()), 0.0)
        opened = sum(abs(wanted - bend) for wanted, bend in zip(self.wanted, bends)) / 100.0
        return OPENS_BY * opened + INTO_COSTS * (into_the_wire + into_the_palm + before_the_wire)


def close_on_a_wire(rig, signs, side, skin, spec):
    flesh = Flesh(skin, rig, side)
    bones = rig.pose.bones
    normal, heads, bar, ahead, up = hand_frame(rig, signs, side)
    axes = (ahead, up, bar)
    side_by_side(bones, side, bar, ahead, up, spec["gather"])
    for finger in FINGERS:
        spin(bones[f"finger{finger}-1.{side}"], bar, -spec["knuckles_bend"])
    wire = Wire.arched(spec)
    knuckles = sum(heads, Vector()) / len(heads) + ahead * spec["past_the_knuckles"] - bar * spec["aside"]
    on_wire = knuckles - up * spec["under_the_knuckles"]
    for finger in spec["free"]:
        for joint, bend in enumerate(spec["fist"][finger], 1):
            spin(bones[f"finger{finger}-{joint}.{side}"], bar, -bend)
    for finger in (finger for finger in FINGERS if finger not in spec["free"]):
        hold = (wire, flesh, finger, on_wire, bar, ahead, up, spec["wire"])
        closed = FingerInAFist(spec["fist"][finger], *hold)
        bends = closed.close()
        gaps = [round(gap * 1000.0, 1) for gap in closed.gaps(closed.bent(bends))]
        print("wire: finger", finger, "bends", bends, "millimetres from the wire at each bone", gaps, "beside the middle", round(float(closed.sides.mean()) * 1000.0, 1))
    Thumb(flesh, normal, ahead, bar, wire.placed(on_wire, axes), spec["wire"]).fold(spec["thumb_bends"], spec["thumb_over"])
    held = bones[f"metacarpal2.{side}"].matrix.inverted() @ on_wire
    tilt = math.radians(spec["knuckles_up"])
    straighten_wrist(rig, side, bar, ahead * math.cos(tilt) - up * math.sin(tilt), spec)
    print("wire: below the knuckles", round((knuckles - on_wire).length, 4), "wrist", round(wrist_bend(rig, side), 1))
    return held, None
