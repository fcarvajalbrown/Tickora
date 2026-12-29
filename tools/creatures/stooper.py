import numpy as np

from detail import folds, hollows, pucker, threads
from rig import Skeleton
<<<<<<< HEAD
from sdf import Field, Noise, nearest_on, smoothstep, spline, taper, to_path, unit, vertex_normals
=======
from sdf import Field, Noise, nearest_on, side_of_a_box, smoothstep, spline, taper, to_path, unit, vertex_normals
>>>>>>> origin/overnight/mine-next

NAME = "stooper"
STEP = 0.003
ROUNDS = 1
TRIANGLES = 45000
FAR = 6000
MAP = 2048
PORES = ((0.0042, 0.00022), (0.0017, 0.00010))
CAGE = 0.012
SHADE = 0.95
BUMP = 0.0022
TEXTURE = "leather_white"
TEXTURE_SIZE = 0.55
TEXTURE_MIX = 0.75
MATERIALS = ["skin", "wet"]
POSE_VIEW = ((0.25, 0, 1.05), 4.4)
CLAY_VIEWS = [
    ("front", (0, 0, 1.4), 5.6, 12),
    ("side", (0, 0, 1.4), 5.6, 80),
    ("back", (0, 0, 1.4), 5.6, 215),
    ("head", (0.12, 0, 2.5), 1.1, 25),
    ("hand", (0.05, 1.5, 1.5), 1.2, 40),
]
CLOSE_VIEWS = {
    "upper": [
        ("face", "stand", "head", (0.05, 0, 0.0), 0.85, 5, -0.05),
        ("face_side", "stand", "head", (0.05, 0, 0.0), 0.75, -85, 0.0),
        ("mouth", "attack", "jaw", (0.05, 0, 0.0), 0.45, 25, -0.08),
        ("mouth_side", "attack", "jaw", (0.05, 0, 0.0), 0.50, 80, 0.05),
        ("neck_side", "shy", "neck1", (0.05, 0, 0.0), 0.75, 70, 0.10),
        ("neck_below", "stand", "neck1", (0.05, 0, 0.0), 0.80, 20, -0.50),
        ("chest", "attack", "cage", (0.05, 0, 0.12), 1.00, 0, -0.10),
        ("ribs", "search", "cage", (0.0, 0, 0.0), 0.95, 60, -0.05),
        ("waist", "search", "waist", (0.0, 0, 0.0), 0.80, 40, 0.0),
        ("back", "stand", "top", (-0.05, 0, 0.0), 1.20, 205, 0.45),
        ("armpit", "search", "arm_l", (0.0, 0, -0.02), 0.65, 15, -0.20),
        ("shoulder", "walk", "arm_r", (0.0, 0, 0.0), 0.65, 250, 0.25),
    ],
    "lower": [
        ("palm", "search", "f11_l", (0, 0, 0.03), 0.70, 5, 0.0),
        ("back_of_the_hand", "search", "f11_l", (0, 0, 0.03), 0.70, 185, 0.05),
        ("fingers", "stand", "f22_l", (0, 0, 0), 0.45, 60, 0.05),
        ("claws", "stand", "f23_l", (0, 0, -0.02), 0.22, 60, 0.0),
        ("elbow", "stand", "fore_l", (0, 0, 0), 0.50, 160, 0.10),
        ("elbow_inside", "attack", "fore_l", (0, 0, 0), 0.50, 10, 0.20),
        ("forearm", "search", "palm_l", (0, 0, -0.14), 0.60, 100, 0.0),
        ("hips", "walk", "pelvis", (0, 0, 0.05), 0.95, 50, 0.05),
        ("knee", "stand", "shin_l", (0, 0, 0), 0.55, 60, 0.05),
        ("knee_behind", "stand", "shin_l", (0, 0, 0), 0.55, 150, 0.0),
        ("ankle", "walk", "foot_l", (0, 0, 0), 0.50, 100, 0.05),
        ("toes", "stand", "toes_l", (0.03, 0, 0), 0.42, 40, 0.22),
    ],
}
PAIR_VIEWS = [
    ("whole_front", "stand", "pelvis", (0.25, 0, 0.15), 4.20, 20, 0.15),
    ("whole_side", "walk", "pelvis", (0.25, 0, 0.05), 4.20, 75, 0.15),
    ("whole_attack", "attack", "pelvis", (0.25, 0, 0.15), 4.20, 35, 0.15),
    ("head", "stand", "head", (0.05, 0, 0.0), 1.00, 25, -0.05),
    ("chest", "attack", "cage", (0.05, 0, 0.12), 1.20, 15, -0.10),
    ("hand", "search", "f11_l", (0, 0, 0.03), 0.80, 10, 0.0),
]
SIDES = {"l": 1, "r": -1}
FINGERS = 4
LOWER_RIBS = {6: 0.92, 7: 0.78, 8: 0.66}


def build_joints():
    j = {
        "root": (0, 0, 1.30),
        "belly": (0.02, 0, 1.52),
        "ribs": (0.0, 0, 1.76),
        "chest": (-0.03, 0, 2.0),
        "nape": (-0.01, 0, 2.17),
        "throat": (0.05, 0, 2.31),
        "skull": (0.07, 0, 2.44),
        "crown": (0.09, 0, 2.70),
        "hinge": (0.075, 0, 2.485),
        "chin": (0.185, 0, 2.375),
    }
    for s, y in SIDES.items():
        j[f"collar_{s}"] = (0.0, 0.03 * y, 2.09)
        j[f"shoulder_{s}"] = (-0.03, 0.205 * y, 2.07)
        j[f"elbow_{s}"] = (-0.06, 0.70 * y, 1.80)
        j[f"wrist_{s}"] = (0.03, 1.20 * y, 1.52)
        reach = unit((0.12, 0.86 * y, -0.5))
        across = unit(np.cross(reach, np.cross((1, 0, 0), reach)))
        across = unit(np.array((1, 0, 0)) - reach * reach[0])
        wrist = np.array(j[f"wrist_{s}"])
        for f in range(FINGERS):
            spread = (f - 1.5) / 1.5
            way = unit(reach + across * -spread * 0.42)
            length = (0.92, 1.05, 1.0, 0.82)[f]
            knuckle = wrist + reach * 0.105 + across * -spread * 0.042
            j[f"f{f}a_{s}"] = knuckle
            j[f"f{f}b_{s}"] = knuckle + way * 0.125 * length
            j[f"f{f}c_{s}"] = knuckle + way * 0.225 * length
            j[f"f{f}d_{s}"] = knuckle + way * 0.315 * length
        way = unit(reach * 0.55 + across * 0.85)
        base = wrist + reach * 0.02 + across * 0.028
        j[f"ta_{s}"] = base
        j[f"tb_{s}"] = base + way * 0.075
        j[f"tc_{s}"] = base + way * 0.15 + reach * 0.015
        j[f"td_{s}"] = base + way * 0.215 + reach * 0.04
        j[f"hip_{s}"] = (0.0, 0.10 * y, 1.27)
        j[f"knee_{s}"] = (0.04, 0.15 * y, 0.70)
        j[f"ankle_{s}"] = (-0.02, 0.18 * y, 0.10)
        j[f"ball_{s}"] = (0.15, 0.205 * y, 0.032)
        j[f"toe_{s}"] = (0.25, 0.215 * y, 0.022)
    return j


def build_bones():
    b = [
        ("pelvis", None, "root", "belly"),
        ("waist", "pelvis", "belly", "ribs"),
        ("cage", "waist", "ribs", "chest"),
        ("top", "cage", "chest", "nape"),
        ("neck1", "top", "nape", "throat"),
        ("neck2", "neck1", "throat", "skull"),
        ("head", "neck2", "skull", "crown"),
        ("jaw", "head", "hinge", "chin"),
    ]
    for s in SIDES:
        b += [
            (f"clavicle_{s}", "top", f"collar_{s}", f"shoulder_{s}"),
            (f"arm_{s}", f"clavicle_{s}", f"shoulder_{s}", f"elbow_{s}"),
            (f"fore_{s}", f"arm_{s}", f"elbow_{s}", f"wrist_{s}"),
            (f"palm_{s}", f"fore_{s}", f"wrist_{s}", f"f1a_{s}"),
        ]
        for f in range(FINGERS):
            b += [
                (f"f{f}1_{s}", f"palm_{s}", f"f{f}a_{s}", f"f{f}b_{s}"),
                (f"f{f}2_{s}", f"f{f}1_{s}", f"f{f}b_{s}", f"f{f}c_{s}"),
                (f"f{f}3_{s}", f"f{f}2_{s}", f"f{f}c_{s}", f"f{f}d_{s}"),
            ]
        b += [
            (f"t1_{s}", f"palm_{s}", f"ta_{s}", f"tb_{s}"),
            (f"t2_{s}", f"t1_{s}", f"tb_{s}", f"tc_{s}"),
            (f"t3_{s}", f"t2_{s}", f"tc_{s}", f"td_{s}"),
            (f"thigh_{s}", "pelvis", f"hip_{s}", f"knee_{s}"),
            (f"shin_{s}", f"thigh_{s}", f"knee_{s}", f"ankle_{s}"),
            (f"foot_{s}", f"shin_{s}", f"ankle_{s}", f"ball_{s}"),
            (f"toes_{s}", f"foot_{s}", f"ball_{s}", f"toe_{s}"),
        ]
    return b


J = {name: np.array(at, float) for name, at in build_joints().items()}
SKELETON = Skeleton(J, build_bones())
SKULL = np.array((0.08, 0, 2.55))
<<<<<<< HEAD
WARPS = [{"centre": J[f"f1b_{_s}"], "inner": 0.21, "outer": 0.60, "scale": 2.2} for _s in SIDES]
for _s in SIDES:
    for _path, _scale, _outer in (((f"shoulder_{_s}", f"elbow_{_s}", f"wrist_{_s}"), 1.9, 0.12), ((f"knee_{_s}", f"ankle_{_s}"), 1.7, 0.105)):
=======


def toe_path(side, n):
    ankle, ball, y = J[f"ankle_{side}"], J[f"ball_{side}"], (n - 1.5) / 1.5
    start = ankle * 0.45 + ball * 0.55 + (0, y * 0.028, 0.004)
    knuckle = ball + (0.005 - abs(y) * 0.012, y * 0.043, 0.0)
    end = knuckle + (0.105 - abs(y) * 0.012, y * 0.02, -0.013)
    return [start, knuckle, knuckle * 0.5 + end * 0.5 + (0, 0, 0.012), end]


FINGER_TIPS = [[J[f"f{_f}{_k}_{_s}"] for _k in "bcd"] for _s in SIDES for _f in range(FINGERS)] + [[J[f"t{_k}_{_s}"] for _k in "bcd"] for _s in SIDES]
WARPS = [{"path": _path, "inner": 0.012, "outer": 0.024, "scale": 1.45} for _path in FINGER_TIPS]
WARPS += [{"path": toe_path(_s, _n)[2:], "inner": 0.012, "outer": 0.021, "scale": 1.35} for _s in SIDES for _n in range(4)]
WARPS += [{"centre": J[f"f1b_{_s}"], "inner": 0.23, "outer": 0.98, "scale": 2.2} for _s in SIDES]
WARPS += [{"centre": J[f"ankle_{_s}"] * 0.4 + J[f"ball_{_s}"] * 0.6, "inner": 0.17, "outer": 0.38, "scale": 1.35} for _s in SIDES]
WARPS += [{"centre": (J[f"ball_{_s}"] + J[f"toe_{_s}"]) / 2, "inner": 0.09, "outer": 0.36, "scale": 1.6} for _s in SIDES]
for _s in SIDES:
    for _path, _scale, _outer in (((f"shoulder_{_s}", f"elbow_{_s}", f"wrist_{_s}"), 1.75, 0.25), ((f"knee_{_s}", f"ankle_{_s}"), 1.35, 0.14)):
>>>>>>> origin/overnight/mine-next
        _line = [J[_name] for _name in _path]
        _line[0] = _line[0] * 0.85 + _line[1] * 0.15
        _line[-1] = _line[-1] * 0.92 + _line[-2] * 0.08
        WARPS.append({"path": _line, "inner": 0.05, "outer": _outer, "scale": _scale})
<<<<<<< HEAD
WARPS.append({"centre": SKULL, "inner": 0.15, "outer": 0.30, "scale": 1.5})
CLOSER = [{"centre": SKULL, "inner": 0.15, "outer": 0.34, "scale": 1.7}]
CLOSER += [{"centre": J[f"f1b_{_s}"], "inner": 0.21, "outer": 0.42, "scale": 1.35} for _s in SIDES]
=======
WARPS.append({"centre": (J["shoulder_l"] + J["shoulder_r"]) / 2, "inner": 0.27, "outer": 0.85, "scale": 1.4})
WARPS.append({"path": [J["nape"], J["throat"], J["skull"]], "inner": 0.08, "outer": 0.32, "scale": 1.5})
WARPS.append({"centre": SKULL, "inner": 0.16, "outer": 0.50, "scale": 1.5})
CLOSER = [{"centre": SKULL, "inner": 0.15, "outer": 0.50, "scale": 1.7}]
CLOSER += [{"centre": J[f"f1b_{_s}"], "inner": 0.21, "outer": 0.60, "scale": 1.35} for _s in SIDES]
>>>>>>> origin/overnight/mine-next
MOUTH = np.array((0.178, 0, 2.425))
SOCKETS = [np.array((0.150, y * 0.039, 2.553)) for y in (1, -1)]
CREASED = (("elbow", "arm", 0.085, 0.0075), ("wrist", "fore", 0.055, 0.0055), ("knee", "thigh", 0.095, 0.0085), ("ankle", "shin", 0.070, 0.0065))


def mirrored(point):
    return np.array(point) * (1, -1, 1)


def on_the_belly(point):
    x, y, z = point
    ball = np.sqrt(max(1 - ((z - 1.90) / 0.24) ** 2, 0.0))
    waist = np.interp(z, (1.36, 1.55, 1.74), (0.092, 0.066, 0.088))
    middle = np.interp(z, (1.36, 1.55, 1.74), (-0.01, -0.02, 0.0))
    deep, wide = max(0.122 * ball, waist), max(0.156 * ball, waist * 1.18)
    far = np.hypot((x - middle) / deep, y / wide)
    inward = min(1.0, 1.0 / far) if far > 0 else 1.0
    return np.array((middle + (x - middle) * inward, y * inward, z))


def sculpt(step):
    f = Field((-0.35, -1.78, -0.03), (0.42, 1.78, 2.78), step)
    f.ball((0.0, 0, 1.90), (0.122, 0.156, 0.24), 0.03, up=(0.08, 0, 1))
    f.ball((-0.03, 0, 2.05), (0.085, 0.165, 0.09), 0.06)
    f.tube([(0.0, 0, 1.74), (-0.02, 0, 1.55), (-0.01, 0, 1.36)], [0.088, 0.066, 0.092], 0.07, flat=(1.0, 1.18), up=(1, 0, 0))
    f.ball((-0.01, 0, 1.31), (0.078, 0.118, 0.085), 0.05)
    back = [(-0.075, 0, 1.30), (-0.082, 0, 1.52), (-0.115, 0, 1.76), (-0.135, 0, 1.95), (-0.105, 0, 2.12), (-0.03, 0, 2.27), (0.0, 0, 2.42)]
    f.ball((-0.055, 0, 1.93), (0.085, 0.10, 0.20), 0.04)
    f.tube(back, [0.026, 0.024, 0.022, 0.022, 0.022, 0.018, 0.012], 0.03)
    for i, at in enumerate(spline(back, 23)):
        size = 0.017 if i < 18 else 0.013
        f.ball(at + (-0.021, 0, 0), (size * 1.1, size * 0.75, size), 0.014)
    for y in (1, -1):
        for i in range(9):
            top = 2.065 - i * 0.043
            hug = LOWER_RIBS.get(i, 1.0)
            wide = (0.146 * np.sqrt(max(1 - ((top - 0.05 - 1.90) / 0.27) ** 2, 0.1)) + 0.008) * hug
            drop = 0.045 + 0.011 * i
            front = 0.115 * hug
            inner = 0.022 if i < 7 else 0.05 + 0.02 * (i - 7)
            path = [
                (-0.115, 0.02 * y, top),
                (-0.095, wide * 0.72 * y, top - 0.012),
                (-0.01, wide * y, top - drop * 0.55),
                (front * 0.72, wide * 0.72 * y, top - drop),
                (front, inner * y, top - drop * 0.86),
            ]
            if i >= 6:
                path[-2:] = [on_the_belly(point) for point in path[-2:]]
            f.tube(path, [0.009, 0.0125, 0.012, 0.0115, 0.009 if i < 6 else 0.006], 0.013)
        s = "l" if y > 0 else "r"
        f.tube([(0.075, 0.014 * y, 2.075), (0.055, 0.10 * y, 2.105), (-0.02, 0.19 * y, 2.105)], [0.013, 0.011, 0.014], 0.016)
        f.tube([(-0.115, 0.05 * y, 2.09), (-0.135, 0.105 * y, 1.99), (-0.112, 0.10 * y, 1.86)], [0.018, 0.03, 0.012], 0.02, flat=(0.6, 1.3), up=(1, 0, 0))
        f.tube([(-0.115, 0.055 * y, 2.075), (-0.085, 0.15 * y, 2.10), (-0.035, 0.205 * y, 2.095)], [0.013, 0.015, 0.018], 0.02)
<<<<<<< HEAD
=======
        f.ball((-0.022, 0.150 * y, 2.082), (0.050, 0.050, 0.014), 0.015)
>>>>>>> origin/overnight/mine-next
        f.tube([(0.03, 0.09 * y, 1.40), (-0.02, 0.118 * y, 1.375), (-0.075, 0.075 * y, 1.36)], [0.014, 0.017, 0.012], 0.02)
        f.tube([(0.07, 0.06 * y, 2.0), (0.035, 0.14 * y, 2.0), (-0.03, 0.215 * y, 2.03)], [0.012, 0.026, 0.02], 0.03)
        f.ball(J[f"shoulder_{s}"], (0.042, 0.045, 0.042), 0.04)
        shoulder, elbow, wrist = J[f"shoulder_{s}"], J[f"elbow_{s}"], J[f"wrist_{s}"]
        f.tube([shoulder, shoulder * 0.5 + elbow * 0.5, elbow], [0.037, 0.031, 0.027], 0.03)
        f.tube([shoulder + (0.02, 0, -0.005), shoulder * 0.55 + elbow * 0.45 + (0.022, 0, 0.0), elbow + (0.012, -0.03 * y, 0.01)], [0.018, 0.024, 0.008], 0.018)
        f.tube([shoulder + (-0.02, 0, 0), shoulder * 0.6 + elbow * 0.4 + (-0.02, 0, -0.012), elbow + (-0.018, 0, 0)], [0.018, 0.021, 0.008], 0.016)
        f.tube([shoulder + (0, -0.03 * y, 0.022), shoulder + (0.0, 0.05 * y, 0.008), shoulder * 0.72 + elbow * 0.28], [0.018, 0.024, 0.008], 0.018)
        f.ball(elbow, (0.029, 0.027, 0.027), 0.02)
        f.ball(elbow + (-0.022, 0.004 * y, -0.004), 0.015, 0.014)
        way = unit(wrist - elbow)
        f.tube([elbow, elbow * 0.7 + wrist * 0.3, wrist], [0.027, 0.027, 0.0185], 0.02, flat=(1.15, 0.9), up=(1, 0, 0))
        f.tube([elbow + (0.02, 0, 0.006), elbow * 0.72 + wrist * 0.28 + (0.02, 0, 0.004), elbow * 0.3 + wrist * 0.7 + (0.01, 0, 0.004), wrist + (0.008, 0, 0.004)], [0.012, 0.018, 0.007, 0.005], 0.012)
        f.tube([elbow + (-0.018, 0, 0.004), elbow * 0.72 + wrist * 0.28 + (-0.017, 0, 0.006), wrist + (-0.012, 0, 0.004)], [0.012, 0.015, 0.006], 0.012)
        f.ball(wrist + (-0.016, 0, 0.007), 0.012, 0.01)
        f.ball(wrist + way * 0.012, (0.02, 0.025, 0.015), 0.015)
        lift = unit(np.cross(way, (1, 0, 0))) * y
        for n in range(FINGERS):
            a, b, c, d = (J[f"f{n}{k}_{s}"] for k in "abcd")
            root = wrist + (a - wrist) * 0.12
            f.tube([root, a], [0.0145, 0.0135], 0.012, count=6)
            f.tube([root + lift * 0.012, a + lift * 0.010], [0.004, 0.0045], 0.006, count=5)
            f.cone(a, b, 0.0125, 0.0098, 0.010)
            f.cone(b, c, 0.0098, 0.0085, 0.006)
            f.cone(c, d, 0.0085, 0.0070, 0.006)
            f.ball(d - unit(d - c) * 0.003, 0.0080, 0.004)
            f.ball(a + lift * 0.005, 0.0155, 0.008)
            f.ball(b + lift * 0.002, 0.0132, 0.007)
            f.ball(c + lift * 0.001, 0.0112, 0.006)
        a, b, c, d = (J[f"t{k}_{s}"] for k in "abcd")
        f.cone(a, b, 0.018, 0.0125, 0.016)
        f.cone(b, c, 0.0115, 0.0095, 0.008)
        f.cone(c, d, 0.0095, 0.0072, 0.006)
        f.ball(d - unit(d - c) * 0.003, 0.0082, 0.004)
        f.ball(b, 0.0155, 0.008)
        f.ball(c, 0.0125, 0.007)
        hip, knee, ankle = J[f"hip_{s}"], J[f"knee_{s}"], J[f"ankle_{s}"]
        f.tube([hip, hip * 0.6 + knee * 0.4, knee], [0.06, 0.046, 0.033], 0.045)
        f.tube([hip + (0.045, 0.01 * y, 0.02), hip * 0.55 + knee * 0.45 + (0.035, 0.006 * y, 0), knee + (0.024, 0, 0.035)], [0.018, 0.03, 0.01], 0.02)
        f.tube([hip + (-0.045, 0.01 * y, 0.0), hip * 0.55 + knee * 0.45 + (-0.032, 0, 0), knee + (-0.028, 0.012 * y, 0.02)], [0.036, 0.026, 0.009], 0.022)
        f.ball(knee + (0.018, 0, 0), (0.026, 0.031, 0.036), 0.016)
        f.tube([knee, knee * 0.5 + ankle * 0.5 + (0.004, 0, 0), ankle], [0.031, 0.022, 0.019], 0.02)
        f.tube([knee + (-0.026, 0, -0.015), knee * 0.72 + ankle * 0.28 + (-0.034, 0.004 * y, 0), knee * 0.35 + ankle * 0.65 + (-0.024, 0, 0), ankle + (-0.03, 0, -0.01)], [0.012, 0.03, 0.009, 0.0075], 0.016)
        f.ball(ankle + (0, 0.02 * y, 0.004), 0.014, 0.012)
        f.ball(ankle + (0, -0.02 * y, 0.01), 0.014, 0.012)
        f.ball(ankle + (-0.038, 0, -0.06), (0.032, 0.026, 0.035), 0.025)
        ball = J[f"ball_{s}"]
        f.tube([ankle + (0, 0, -0.02), ankle * 0.5 + ball * 0.5 + (0, 0, 0.018), ball], [0.03, 0.026, 0.022], 0.03, flat=(0.8, 1.35), up=(0, 0, 1))
        for n in range(4):
            f.tube(toe_path(s, n), [0.013, 0.0145, 0.0125, 0.0085], 0.012)
    f.tube([(-0.03, 0, 2.12), (0.02, 0, 2.27), (0.055, 0, 2.43)], [0.055, 0.047, 0.046], 0.045)
    f.tube([(0.040, 0, 2.09), (0.046, 0, 2.17), (0.054, 0, 2.28)], [0.020, 0.022, 0.016], 0.015)
    f.tube([(0.068, 0, 2.15), (0.082, 0, 2.27), (0.088, 0, 2.40)], [0.012, 0.018, 0.012], 0.016)
    for y in (1, -1):
        f.tube([(0.075, 0.012 * y, 2.09), (0.062, 0.035 * y, 2.24), (0.03, 0.066 * y, 2.45)], [0.008, 0.0115, 0.010], 0.011)
        f.tube([(-0.06, 0.10 * y, 2.115), (-0.02, 0.045 * y, 2.23), (0.0, 0.045 * y, 2.42)], [0.012, 0.014, 0.012], 0.02)
    f.ball((0.045, 0, 2.585), (0.118, 0.083, 0.094), 0.03, up=(-0.25, 0, 1))
    f.ball((0.098, 0, 2.525), (0.075, 0.066, 0.09), 0.03)
    f.tube([(0.135, 0, 2.515), (0.165, 0, 2.47), (0.168, 0, 2.442)], [0.032, 0.03, 0.026], 0.03, flat=(1, 1.35), up=(1, 0, 0))
    for y in (1, -1):
        f.tube([(0.04, 0.076 * y, 2.522), (0.10, 0.070 * y, 2.518), (0.148, 0.040 * y, 2.502)], [0.009, 0.014, 0.011], 0.018)
        f.tube([(0.128, 0.012 * y, 2.592), (0.128, 0.045 * y, 2.594), (0.095, 0.07 * y, 2.572)], [0.012, 0.0125, 0.008], 0.018)
        f.tube([(0.055, 0.066 * y, 2.50), (0.068, 0.058 * y, 2.41), (0.13, 0.036 * y, 2.375), (0.182, 0.010 * y, 2.376)], [0.012, 0.013, 0.012, 0.012], 0.018)
        f.tube([(0.07, 0.072 * y, 2.545), (0.09, 0.055 * y, 2.46), (0.075, 0.052 * y, 2.405)], [0.006, 0.010, 0.008], 0.02)
        f.ball((0.158, 0.037 * y, 2.552), (0.026, 0.025, 0.019), 0.026, carve=True)
        f.ball((0.122, 0.036 * y, 2.550), (0.020, 0.019, 0.015), 0.012)
        f.ball((0.135, 0.077 * y, 2.475), (0.04, 0.022, 0.03), 0.025, carve=True)
        f.tube([(0.194, 0.0065 * y, 2.512), (0.187, 0.011 * y, 2.487)], [0.0035, 0.006], 0.006, count=4, carve=True)
        f.ball((0.022, 0.082 * y, 2.538), (0.011, 0.012, 0.015), 0.008, carve=True)
    f.ball((0.148, 0, 2.394), (0.05, 0.04, 0.026), 0.02)
    f.tube([(0.142, 0.053, 2.436), (0.176, 0.040, 2.424), (0.20, 0, 2.418), (0.176, -0.040, 2.424), (0.142, -0.053, 2.436)], [0.003, 0.010, 0.013, 0.010, 0.003], 0.006, carve=True)
    f.ball((0.13, 0, 2.424), (0.065, 0.038, 0.019), 0.008, carve=True)
    points, faces = f.surface()
    normals = vertex_normals(points, faces)
    fold = Noise(4).layers(points, (0.05, 0.05, 0.012), 3) * 0.0016
    lump = Noise(2).layers(points, 0.11, 2) * 0.004 * (1 - near_hands(points))
    return points + normals * (fold * (1 - 0.6 * near_hands(points)) * (1 - 0.9 * limb_mask(points)) + lump)[:, None], faces


def relief(points):
    limbs = limb_mask(points)
    hands = near_hands(points)
    skull = 1 - smoothstep(0.10, 0.17, np.linalg.norm(points - (0.08, 0, 2.52), axis=1))
    heads = {name: (np.array(J[a]), np.array(J[b])) for name, _, a, b in SKELETON.bones}
    out = np.zeros(len(points))
    for s in SIDES:
        for joint, bone, reach, spacing in CREASED:
            start, end = heads[f"{bone}_{s}"]
            along = (points - J[f"{joint}_{s}"]) @ unit(end - start)
            near = 1 - smoothstep(reach * 0.35, reach, np.linalg.norm(points - J[f"{joint}_{s}"], axis=1))
            out += np.clip(folds(points, along, 61, spacing, 0.05), -0.4, 1) * near * 0.0014
        for finger in range(FINGERS):
            for before, joint in (("a", "b"), ("b", "c")):
                at = J[f"f{finger}{joint}_{s}"]
                along = (points - at) @ unit(at - J[f"f{finger}{before}_{s}"])
                near = 1 - smoothstep(0.006, 0.020, np.linalg.norm(points - at, axis=1))
                out += np.clip(folds(points, along, 71, 0.0034, 0.02), -0.4, 1) * near * 0.0007
    trunk = (1 - limbs) * (1 - hands) * (1 - skull)
    low = smoothstep(1.28, 1.42, points[:, 2]) * (1 - smoothstep(1.62, 1.78, points[:, 2]))
    throat = smoothstep(2.10, 2.18, points[:, 2]) * (1 - smoothstep(2.36, 2.42, points[:, 2]))
    sag = folds(points, points[:, 2] + points[:, 0] * 0.5, 81, 0.016, 0.09)
    out += np.clip(sag, -0.5, 1) * trunk * (0.0007 + 0.0022 * low + 0.0010 * throat)
    veins = threads(points, 9, 0.085, 0.055) * smoothstep(-0.1, 0.35, Noise(29).layers(points, 0.12, 2))
    thin = threads(points, 19, 0.042, 0.075)
    out += veins * (0.0013 * limbs + 0.0006 * trunk + 0.0008 * skull) * (1 - 0.7 * hands)
    out += thin * (0.0005 * limbs + 0.0005 * skull)
    brow = smoothstep(2.575, 2.60, points[:, 2]) * (1 - smoothstep(2.63, 2.67, points[:, 2])) * smoothstep(0.08, 0.12, points[:, 0])
    out += np.clip(folds(points, points[:, 2], 91, 0.0085, 0.06), -0.6, 1) * brow * 0.0015
    for socket in SOCKETS:
        out += pucker(points, socket, (1, 0.25 * np.sign(socket[1]), 0), 101, 17, 0.004, 0.040) * 0.0020
        out -= (1 - smoothstep(0.0015, 0.0055, np.abs(points[:, 2] - socket[2] + 0.002 * np.sin(points[:, 1] * 420)))) * (1 - smoothstep(0.012, 0.019, np.linalg.norm(points - socket, axis=1))) * 0.0022
    out += pucker(points, MOUTH, (1, 0, 0), 111, 26, 0.026, 0.085) * 0.0022 * (~inside_mouth(points))
    out += Noise(121).layers(points, 0.014, 3) * 0.0007
    out += hands * (threads(points, 131, 0.020, 0.10) * 0.0005 + Noise(133).layers(points, 0.006, 2) * 0.0004)
    return out


def grain_of(points):
    return np.where(inside_mouth(points), 0.0, 1.0 - 0.35 * near_hands(points))


def limb_mask(points):
    paths = []
    for s in SIDES:
        paths += [[J[f"shoulder_{s}"], J[f"elbow_{s}"], J[f"wrist_{s}"], J[f"f1a_{s}"]], [J[f"knee_{s}"], J[f"ankle_{s}"]]]
    return 1 - smoothstep(0.05, 0.10, np.min([to_path(points, p) for p in paths], axis=0))


def near_hands(points):
    return 1 - smoothstep(0.12, 0.42, np.min([to_path(points, [J[f"f1a_{s}"], J[f"f1c_{s}"]]) for s in SIDES], axis=0))


def inside_mouth(points):
    deep = (points[:, 0] < 0.188) & (points[:, 0] > 0.05) & (np.abs(points[:, 1]) < 0.052)
    return deep & (points[:, 2] > 2.399) & (points[:, 2] < 2.447)


def paint(points, faces):
    normals = vertex_normals(points, faces)
    cavity = hollows(points, faces, 6, 0.0006)
    pale = np.array((0.235, 0.185, 0.130))
    bruise = np.array((0.17, 0.085, 0.085))
    dust = np.array((0.022, 0.020, 0.019))
    raw = np.array((0.15, 0.018, 0.014))
    blotch = smoothstep(-0.2, 0.5, Noise(21).layers(points, 0.16, 3))[:, None]
    tone = pale * (0.55 + 0.60 * blotch)
    joints = [J[f"{n}_{s}"] for s in SIDES for n in ("elbow", "knee", "wrist", "ankle", "shoulder")]
    joints += [J[f"f{f}{k}_{s}"] for s in SIDES for f in range(FINGERS) for k in "abc"]
    close = np.min([np.linalg.norm(points - at, axis=1) / (0.09 if i < 10 else 0.03) for i, at in enumerate(joints)], axis=0)
    red = (1 - smoothstep(0.3, 1.0, close))[:, None] * 0.55
    tone = tone * (1 - red) + bruise * red
    sockets = np.min([np.linalg.norm(points - (0.135, y * 0.039, 2.553), axis=1) for y in (1, -1)], axis=0)
    hollow = (1 - smoothstep(0.008, 0.045, sockets))[:, None] * 0.5
    tone = tone * (1 - hollow) + bruise * hollow
    tips = np.min([to_path(points, [J[f"f{f}a_{s}"], J[f"f{f}d_{s}"]]) for s in SIDES for f in range(FINGERS)], axis=0)
    grime = 0.80 * (1 - smoothstep(0.02, 0.36, tips + 0.10 * Noise(5).layers(points, 0.08, 3)))
    grime = np.maximum(grime, 0.85 * (1 - smoothstep(0.02, 0.62, points[:, 2] + 0.22 * Noise(6).layers(points, 0.13, 3))))
    grime = np.maximum(grime, 0.85 * smoothstep(0.02, 0.5, Noise(7).layers(points, 0.3, 3)))
    grime = np.maximum(grime, 0.55 * smoothstep(0.35, 1.0, normals[:, 2]) * smoothstep(1.7, 2.1, points[:, 2]))[:, None]
    tone = tone * (1 - grime) + dust * grime
    shown = smoothstep(-0.1, 0.35, Noise(29).layers(points, 0.12, 2)) * (0.35 + 0.65 * limb_mask(points))
    vein = (threads(points, 9, 0.085, 0.09) * shown)[:, None] * 0.28
    tone = tone * (1 - vein) + np.array((0.060, 0.062, 0.078)) * vein
    speckle = smoothstep(0.25, 0.75, Noise(23).layers(points, 0.012, 2))[:, None] * 0.30
    tone = tone * (1 - speckle) + bruise * 0.7 * speckle
    settled = np.clip(cavity, 0, 1)[:, None] * 0.65
    tone = tone * (1 - settled) + dust * settled
    tone = tone * (1 + 0.45 * np.clip(-cavity, 0, 1)[:, None])
    lips = np.linalg.norm((points - MOUTH) * (0.8, 0.55, 1.5), axis=1)
    wound = (1 - smoothstep(0.022, 0.05, lips))[:, None] * 0.85
    tone = tone * (1 - wound) + raw * wound
    tone[inside_mouth(points)] = (0.05, 0.006, 0.005)
    return tone


def extras():
    out = []
    rng = np.random.default_rng(12)
    for row, count, bone in (("up", 9, "head"), ("down", 8, "jaw")):
        for i in range(count):
            turn = (i - (count - 1) / 2) / (count - 1) * 1.9
            at = np.array((0.138 + 0.044 * np.cos(turn), 0.037 * np.sin(turn), 0))
            length = rng.uniform(0.018, 0.029)
            if row == "up":
                a, way = at + (0, 0, 2.4445), np.array((rng.uniform(-0.15, 0.1), rng.uniform(-0.2, 0.2), -1))
            else:
                a, way = at + (-0.004, 0, 2.399), np.array((rng.uniform(-0.05, 0.2), rng.uniform(-0.2, 0.2), 1))
            side = np.array((rng.uniform(-0.002, 0.002), rng.uniform(-0.002, 0.002), 0))
            path = spline([a - way * 0.006, a + way * length * 0.4 + side, a + way * length * 0.75 + side * 0.6, a + way * length], 9)
            verts, faces = taper(path, np.array([0.0050, 0.0054, 0.0052, 0.0047, 0.0041, 0.0034, 0.0025, 0.0014]), 8)
            out.append({"verts": verts, "faces": faces, "colour": (0.30, 0.22, 0.10), "bones": {bone: 1.0}, "material": "wet"})
    for s in SIDES:
        tips = [(f"f{f}c_{s}", f"f{f}d_{s}", f"f{f}3_{s}") for f in range(FINGERS)] + [(f"tc_{s}", f"td_{s}", f"t3_{s}")]
        for start, end, bone in tips:
            way = unit(J[end] - J[start])
            curl = np.array((0, 0, -1.0))
            path = [J[end] - way * 0.012, J[end] + way * 0.010, J[end] + way * 0.026 + curl * 0.004, J[end] + way * 0.044 + curl * 0.013]
            verts, faces = taper(spline(path, 11), np.interp(np.linspace(0, 1, 10), [0, 0.2, 0.4, 0.75, 1], [0.0030, 0.0056, 0.0052, 0.0036, 0.0010]), 10)
            out.append({"verts": verts, "faces": faces, "colour": (0.05, 0.036, 0.024), "bones": {bone: 1.0}, "material": "wet"})
    return out


def shells():
<<<<<<< HEAD
    front, up = np.array((1.0, 0, 0)), np.array((0, 0, 1.0))
    found = [("trunk", ["root", "belly", "ribs", "chest", "nape"], front), ("neck", ["nape", "throat", "skull"], front), ("head", ["skull", "crown"], front), ("jaw", ["hinge", "chin"], front)]
=======
    front, left, up = np.array((1.0, 0, 0)), np.array((0, 1.0, 0)), np.array((0, 0, 1.0))
    found = [("trunk", [start, end], front) for start, end in (("root", "belly"), ("belly", "ribs"), ("ribs", "chest"), ("chest", "nape"))]
    found += [("neck", ["nape", "throat"], left), ("neck", ["throat", "skull"], left), ("head", ["skull", "crown"], front), ("jaw", ["hinge", "chin"], left)]
>>>>>>> origin/overnight/mine-next
    for s in SIDES:
        reach = unit(J[f"f1a_{s}"] - J[f"wrist_{s}"])
        lift = unit(np.cross(reach, (1, 0, 0)))
        found += [("arm", [f"shoulder_{s}", f"elbow_{s}"], front), ("fore", [f"elbow_{s}", f"wrist_{s}"], front), ("palm", [f"wrist_{s}", f"f1a_{s}"], lift), ("palm", [f"wrist_{s}", f"f2a_{s}"], lift)]
        found += [("finger", [f"f{f}{k}_{s}" for k in "abcd"], lift) for f in range(FINGERS)] + [("finger", [f"t{k}_{s}" for k in "abcd"], lift)]
        found += [("thigh", [f"hip_{s}", f"knee_{s}"], front), ("shin", [f"knee_{s}", f"ankle_{s}"], front), ("foot", [f"ankle_{s}", f"ball_{s}", f"toe_{s}"], up)]
    return [(name, np.array([J[at] for at in path]), facing) for name, path, facing in found]


SHELL_WIDTH = {"trunk": 2.6, "head": 1.8, "neck": 1.2, "jaw": 0.9, "thigh": 1.3, "palm": 1.4}


<<<<<<< HEAD
def shell_of(centres):
=======
def shell_of(centres, normals):
>>>>>>> origin/overnight/mine-next
    parts = shells()
    away = np.stack([to_path(centres, path) / SHELL_WIDTH.get(name, 1.0) for name, path, _ in parts], axis=1)
    nearest = away.argmin(axis=1)
    side = np.zeros(len(centres), int)
    for index, (_, path, facing) in enumerate(parts):
        mine = nearest == index
        side[mine] = (centres[mine] - nearest_on(centres[mine], path)) @ facing > 0
    labels = nearest * 2 + side
<<<<<<< HEAD
=======
    jaw = next(index for index, part in enumerate(parts) if part[0] == "jaw")
    labels = np.where(nearest == jaw, 2 * len(parts) + 2 + side_of_a_box(normals), labels)
>>>>>>> origin/overnight/mine-next
    mouth = inside_mouth(centres)
    return np.where(mouth, 2 * len(parts) + (centres[:, 2] > 2.424), labels)


def material_of(centres):
    return (inside_mouth(centres) | (np.linalg.norm((centres - MOUTH) * (0.8, 0.55, 1.5), axis=1) < 0.03)).astype(int)


def weigh(points, table, order):
    chin = (points[:, 0] > 0.045) & (points[:, 2] > 2.33) & (points[:, 2] < 2.421) & (np.abs(points[:, 1]) < 0.09)
    share = smoothstep(0.05, 0.10, points[:, 0]) * chin
    upper = (points[:, 2] >= 2.421) & (points[:, 0] > 0.03)
    for mask, bone in ((share, "jaw"), (upper.astype(float), "head")):
        table = table * (1 - mask[:, None])
        table[:, order[bone]] += mask
    return table


SMOOTH_WEIGHTS = 1


def curl(pose, side, amounts, thumb=0.0, spread=0.0):
    y = SIDES[side]
    axis = np.cross(SKELETON.tail(f"palm_{side}") - SKELETON.head(f"palm_{side}"), (0, 0, -1))
    axis = unit(axis)
    for f in range(FINGERS):
        for k, amount in enumerate(amounts):
            pose.spin(f"f{f}{k + 1}_{side}", axis, amount * (0.9 + 0.08 * f))
        pose.spin(f"f{f}1_{side}", (0, 0, 1), y * spread * (f - 1.5))
    if thumb:
        for k in (1, 2, 3):
            pose.spin(f"t{k}_{side}", axis, thumb)
    return pose


def spine(pose, pelvis, bends):
    pose.point("pelvis", pelvis)
    for name, direction in zip(("waist", "cage", "top", "neck1", "neck2"), bends):
        pose.point(name, direction)
    return pose


def leg(pose, side, ankle, knee=(1, 0, 0.2), foot=(1, 0.18, -0.38)):
    y = SIDES[side]
    pose.limb(f"thigh_{side}", f"shin_{side}", ankle, (knee[0], knee[1] * y, knee[2]))
    pose.point(f"foot_{side}", (foot[0], foot[1] * y, foot[2]))
    pose.point(f"toes_{side}", (1, foot[1] * y, -0.06))
    return pose


def elbow_hinge(side):
    upper = SKELETON.tail(f"arm_{side}") - SKELETON.head(f"arm_{side}")
    return np.cross((-0.25, 0.85 * SIDES[side], -0.7), upper)


ELBOW = {side: elbow_hinge(side) for side in SIDES}


def arm(pose, side, wrist, pole, palm, roll=0.0):
    pose.limb(f"arm_{side}", f"fore_{side}", wrist, pole, hinge=ELBOW[side])
    pose.point(f"palm_{side}", palm, roll)
    return pose


def poses():
    out = {}
    p = SKELETON.pose((-0.42, 0, -0.33))
    spine(p, (0.30, 0, 1), [(0.55, 0.02, 1), (0.95, 0.03, 0.75), (1, 0.02, 0.12), (1, 0.03, -0.35), (1, 0.05, -0.62)])
    p.point("head", (0.35, 0.22, 0.95)).spin("jaw", (0, 1, 0), 8)
    leg(p, "l", (-0.30, 0.20, 0.10))
    leg(p, "r", (-0.62, -0.22, 0.10))
    arm(p, "l", (0.78, 0.52, 1.80), (-0.2, 0.7, -0.8), (0.75, 0.05, 0.55))
    curl(p, "l", (22, 38, 34), 14)
    arm(p, "r", (0.36, -0.46, 0.42), (-0.7, -0.6, 0.1), (0.25, 0.05, -1))
    curl(p, "r", (12, 20, 22), 8)
    out["stand"] = p

    p = SKELETON.pose((-0.35, 0, -0.40))
    spine(p, (0.55, 0.03, 1), [(0.95, 0.04, 0.8), (1, 0.02, 0.35), (1, -0.03, -0.02), (1, -0.05, -0.15), (1, -0.05, -0.2)])
    p.point("head", (0.05, -0.05, 1)).spin("jaw", (0, 1, 0), 12)
    leg(p, "l", (0.08, 0.20, 0.10))
    leg(p, "r", (-0.92, -0.20, 0.24), foot=(0.75, 0.1, -0.75))
    arm(p, "l", (0.16, 0.60, 0.49), (-0.6, 0.8, 0.1), (0.5, 0.0, -0.9))
    curl(p, "l", (6, 14, 18), 5)
    arm(p, "r", (1.02, -0.55, 1.66), (-0.2, -0.8, -0.6), (0.85, 0.0, 0.5))
    curl(p, "r", (24, 40, 36), 14)
    out["walk"] = p

    p = SKELETON.pose((-0.45, 0, -0.30))
    spine(p, (0.25, 0.06, 1), [(0.5, 0.12, 1), (0.85, 0.20, 0.75), (1, 0.22, 0.22), (1, 0.4, -0.1), (0.95, 0.5, -0.25)])
    p.point("head", (0.25, 0.95, 0.42)).spin("jaw", (0, 1, 0), 22)
    leg(p, "l", (-0.28, 0.24, 0.10))
    leg(p, "r", (-0.70, -0.22, 0.10))
    arm(p, "l", (0.62, 0.90, 1.52), (-0.4, 0.5, -0.8), (0.65, 0.25, 0.72))
    curl(p, "l", (-6, 6, 8), -6, 9)
    arm(p, "r", (0.58, -0.62, 1.55), (-0.2, -0.8, -0.7), (0.5, -0.15, 0.8))
    curl(p, "r", (10, 20, 22), 6, 5)
    out["search"] = p

    p = SKELETON.pose((-0.42, 0, -0.27))
    spine(p, (0.40, 0, 1), [(0.75, 0, 1), (1, 0, 0.72), (1, 0, 0.30), (1, 0.03, 0.10), (1, 0.05, 0.05)])
    p.point("head", (-0.12, 0.24, 1)).spin("jaw", (0, 1, 0), 42)
    leg(p, "l", (-0.12, 0.24, 0.10))
    leg(p, "r", (-0.92, -0.24, 0.20), foot=(0.8, 0.1, -0.8))
    arm(p, "l", (0.70, 0.36, 1.56), (-0.4, 0.9, -0.6), (0.55, -0.22, 0.80))
    curl(p, "l", (10, 30, 32), 12, 9)
    arm(p, "r", (0.78, -0.33, 1.30), (-0.4, -0.9, -0.5), (0.60, 0.20, 0.78))
    curl(p, "r", (12, 32, 34), 12, 9)
    out["attack"] = p

    p = SKELETON.pose((-0.50, 0, -0.48))
    spine(p, (0.15, -0.05, 1), [(0.45, -0.12, 1), (0.8, -0.28, 0.7), (0.9, -0.42, 0.0), (0.7, -0.6, -0.4), (0.5, -0.7, -0.6)])
    p.point("head", (0.75, -0.45, 0.35))
    leg(p, "l", (-0.36, 0.22, 0.10))
    leg(p, "r", (-0.76, -0.24, 0.10))
    arm(p, "l", (0.52, 0.18, 1.42), (-0.2, 0.9, -0.5), (0.2, -0.75, 0.55))
    curl(p, "l", (2, 10, 14), 4, 9)
    arm(p, "r", (0.30, -0.62, 1.25), (-0.5, -0.8, -0.3), (0.55, 0.3, 0.75))
    curl(p, "r", (6, 14, 18), 4, 7)
    out["shy"] = p
    return out


CYCLE = 1.6
DUTY = 0.62
WALK_KEYS = 24


def swing(phase, front, back, lift):
    phase = phase % 1.0
    if phase < DUTY:
        return front + (back - front) * phase / DUTY, 0.0, phase / DUTY, True
    along = (phase - DUTY) / (1 - DUTY)
    eased = along * along * (3 - 2 * along)
    return back + (front - back) * eased, lift * np.sin(np.pi * along), along, False


def between(a, b, along):
    return np.asarray(a, float) * (1 - along) + np.asarray(b, float) * along


def stepping_leg(pose, side, phase, hips, reach):
    y = SIDES[side]
    x, lift, along, planted = swing(phase, hips + 0.02 + reach, hips + 0.02 - reach, 0.17)
    rise = smoothstep(0.62, 1.0, along) if planted else 1 - smoothstep(0.0, 0.75, along)
    tilt = -0.38 - 0.95 * rise
    leg(pose, side, (x, 0.205 * y, 0.10 + 0.13 * rise + lift), foot=(1, 0.14, tilt))


def roof_hand(pose, side, phase, reach):
    y = SIDES[side]
    x, lift, along, planted = swing(phase, 0.86 + reach, 0.86 - reach, 0.0)
    top = 1.49
    if planted:
        at = (x, 0.55 * y, top)
        palm = between((0.85, 0.02 * y, 0.52), (0.25, 0.10 * y, 0.95), along)
        fingers = 24 - 10 * along
    else:
        dip = np.sin(np.pi * along)
        at = (x, (0.55 + 0.10 * dip) * y, top - 0.24 * dip)
        palm = between((0.25, 0.10 * y, 0.95), (0.85, 0.02 * y, 0.52), along) + np.array((0.2, 0, -0.55)) * dip
        fingers = 14 - 22 * dip + 10 * along
    arm(pose, side, at, (-0.25, 0.85 * y, -0.7), palm)
    curl(pose, side, (fingers, fingers * 1.6, fingers * 1.45), max(fingers * 0.5, 0), 4 if not planted else 0)


def floor_hand(pose, side, phase, reach):
    y = SIDES[side]
    x, lift, along, planted = swing(phase, 0.50 + reach, 0.50 - reach, 0.20)
    palm = between((0.75, 0.0, -0.62), (0.05, 0.0, -1), along) if planted else between((0.0, 0.0, -1), (0.75, 0.0, -0.62), along)
    height = 0.24 if planted else 0.24 + lift
    arm(pose, side, (x, 0.47 * y, height), (-0.75, 0.7 * y, 0.35), palm)
    bent = -18 if planted else 10
    curl(pose, side, (bent, 8, 10), 4, 6 if planted else 2)


def stepping(phase, low=0.0, hunt=0.0):
    turn = 2 * np.pi * phase
    bob = 0.022 * np.cos(2 * turn)
    sway = np.sin(turn)
    hips = -0.38
    p = SKELETON.pose((hips, 0.028 * sway, -0.40 - 0.17 * low - 0.05 * hunt + bob))
    lean = 0.62 + 0.50 * low + 0.25 * hunt
    twist = 0.10 * np.cos(turn)
    spine(
        p,
        (lean, 0.03 * sway, 1),
        [
            (0.98 + 0.6 * low, twist * 0.5, 0.78 - 0.30 * low),
            (1, twist, 0.32 - 0.26 * low - 0.08 * hunt),
            (1, twist * 0.7, -0.03 - 0.06 * low + 0.06 * hunt),
            (1, -twist * 0.4, -0.18 + 0.24 * hunt),
            (1, -twist * 0.8, -0.28 + 0.34 * hunt),
        ],
    )
    nod = 0.04 * np.cos(2 * turn + 0.8)
    p.point("head", (0.20 - 0.24 * hunt + nod, 0.16 * np.sin(turn + 0.6), 1)).spin("jaw", (0, 1, 0), 9 + 14 * hunt + 3 * np.sin(turn))
    reach = 0.5 * CYCLE * DUTY
    stepping_leg(p, "l", phase, hips, reach)
    stepping_leg(p, "r", phase + 0.5, hips, reach)
    arms = 0.46
    left, right = (floor_hand if low or hunt else roof_hand), (floor_hand if low else roof_hand)
    left(p, "l", phase + 0.42, arms)
    right(p, "r", phase - 0.08, arms)
    return p


def waiting(phase):
    turn = 2 * np.pi * phase
    breath = np.sin(turn)
    p = SKELETON.pose((-0.42, 0.010 * np.sin(turn + 1), -0.33 + 0.008 * breath))
    spine(p, (0.30, 0, 1), [(0.55, 0.02, 1), (0.95, 0.03, 0.75 + 0.03 * breath), (1, 0.02, 0.12 + 0.03 * breath), (1, 0.03, -0.35), (1, 0.05, -0.62)])
    p.point("head", (0.35, 0.22 + 0.10 * np.sin(turn), 0.95)).spin("jaw", (0, 1, 0), 8 + 3 * breath)
    leg(p, "l", (-0.30, 0.20, 0.10))
    leg(p, "r", (-0.62, -0.22, 0.10))
    arm(p, "l", (0.78, 0.52, 1.80), (-0.2, 0.7, -0.8), (0.75, 0.05, 0.55))
    curl(p, "l", (22 + 2 * breath, 38, 34), 14)
    arm(p, "r", (0.36, -0.46, 0.42 + 0.01 * breath), (-0.7, -0.6, 0.1), (0.25, 0.05, -1))
    curl(p, "r", (12, 20 + 3 * breath, 22), 8)
    return p


def listening(phase):
    turn = 2 * np.pi * phase
    slow = np.sin(turn)
    tap = max(0.0, np.sin(4 * turn)) ** 2 * (0.5 + 0.5 * np.cos(turn))
    creep = 0.05 * np.sin(turn + 0.9)
    p = SKELETON.pose((-0.45 + 0.02 * slow, 0.05 * slow, -0.30))
    spine(p, (0.25, 0.06 + 0.05 * slow, 1), [(0.5, 0.12 + 0.05 * slow, 1), (0.85, 0.20 + 0.07 * slow, 0.75), (1, 0.22 + 0.10 * slow, 0.22), (1, 0.4 + 0.14 * slow, -0.1), (0.95, 0.5 + 0.16 * slow, -0.25)])
    p.point("head", (0.25, 0.95 + 0.10 * slow, 0.42 + 0.14 * slow)).spin("jaw", (0, 1, 0), 22 - 6 * slow)
    leg(p, "l", (-0.28, 0.24, 0.10))
    leg(p, "r", (-0.70, -0.22, 0.10))
    arm(p, "l", (0.62 + creep, 0.90, 1.52), (-0.4, 0.5, -0.8), (0.65, 0.25, 0.72))
    curl(p, "l", (-6 + 16 * tap, 6 + 8 * tap, 8), -6, 9)
    arm(p, "r", (0.58 - creep, -0.62, 1.55), (-0.2, -0.8, -0.7), (0.5, -0.15, 0.8))
    curl(p, "r", (10, 20, 22), 6, 5)
    return p


def striking(phase):
    wind = smoothstep(0.0, 0.35, phase) * (1 - smoothstep(0.35, 0.75, phase))
    out = smoothstep(0.30, 0.85, phase)
    shake = 0.03 * np.sin(phase * 40) * smoothstep(0.85, 1.0, phase)
    p = SKELETON.pose((-0.42 - 0.12 * wind, shake * 0.3, -0.27 - 0.10 * wind))
    spine(p, (0.40 - 0.2 * wind, 0, 1), [(0.75 - 0.2 * wind, 0, 1), (1, 0, 0.72 + 0.1 * wind), (1, 0, 0.30), (1, 0.03, 0.10 - 0.3 * wind), (1, 0.05 + shake, 0.05 - 0.4 * wind)])
    p.point("head", (-0.12 + 0.4 * wind, 0.24 * out + shake * 4, 1)).spin("jaw", (0, 1, 0), 10 + 32 * out)
    leg(p, "l", (-0.12, 0.24, 0.10))
    leg(p, "r", (-0.92, -0.24, 0.20), foot=(0.8, 0.1, -0.8))
    left = between((0.40, 0.62, 1.62), (0.70, 0.36, 1.56), out) + np.array((-0.16, 0.08, 0.06)) * wind
    right = between((0.34, -0.60, 1.10), (0.78, -0.33, 1.30), out) + np.array((-0.20, -0.08, 0.10)) * wind
    arm(p, "l", left, (-0.4, 0.9, -0.6), (0.55, -0.22 * out, 0.80))
    curl(p, "l", (10 - 12 * wind, 30 - 20 * wind, 32 - 20 * wind), 12, 9)
    arm(p, "r", right, (-0.4, -0.9, -0.5), (0.60, 0.20 * out, 0.78))
    curl(p, "r", (12 - 14 * wind, 32 - 22 * wind, 34 - 22 * wind), 12, 9)
    return p


def clips():
    def loop(make, keys, seconds):
        return seconds, [make(i / keys) for i in range(keys + 1)]

    return {
        "stand": loop(waiting, 8, 4.0),
        "walk": loop(stepping, WALK_KEYS, 1.0),
        "low": loop(lambda phase: stepping(phase, low=1.0), WALK_KEYS, 1.0),
        "hunt": loop(lambda phase: stepping(phase, hunt=1.0), WALK_KEYS, 1.0),
        "listen": loop(listening, 16, 5.0),
        "attack": loop(striking, 12, 0.5),
        "shy": (1.0, [poses()["shy"]] * 2),
    }
