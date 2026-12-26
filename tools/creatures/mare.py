import numpy as np

from detail import folds, hollows, pucker, threads
from rig import Skeleton
from sdf import Field, Noise, nearest_on, orb, orb_line, side_of_a_box, smoothstep, spline, taper, to_path, unit, vertex_normals

NAME = "mare"
STEP = 0.004
ROUNDS = 1
TRIANGLES = 33500
FAR = 6000
MAP = 2048
PORES = ((0.0060, 0.00028), (0.0026, 0.00012))
CAGE = 0.016
STRAY = 0.015
SHIPS_STILLS = True
SHADE = 0.75
BUMP = 0.0028
TEXTURE = "leather_white"
TEXTURE_SIZE = 0.7
TEXTURE_MIX = 0.8
MATERIALS = ["skin", "wet", "eye"]
POSE_VIEW = ((0.2, 0, 0.95), 5.4)
CLAY_VIEWS = [
    ("front", (0.2, 0, 1.0), 6.0, 20),
    ("side", (0.3, 0, 1.0), 6.0, 90),
    ("back", (0.0, 0, 1.0), 6.0, 235),
    ("head", (1.42, 0, 1.5), 1.9, 55),
    ("foot", (0.4, 0.15, 0.2), 1.5, 40),
]
CLOSE_VIEWS = {
    "upper": [
        ("face", "stand", "head", (0.10, 0, -0.10), 1.30, 10, 0.05),
        ("face_side", "stand", "head", (0.10, 0, -0.15), 1.30, 80, 0.05),
        ("mouth", "attack", "jaw", (0.15, 0, -0.10), 0.90, 30, -0.05),
        ("eye", "stand", "head", (0.05, 0.05, -0.12), 0.60, 60, 0.05),
        ("neck_side", "attack", "neck2", (0, 0, 0), 1.40, 85, 0.10),
        ("neck_below", "walk", "neck2", (0, 0, 0), 1.40, 50, -0.50),
        ("mane", "stand", "neck3", (0, 0, 0), 1.10, 120, 0.40),
        ("chest", "stand", "base", (0, 0, -0.15), 1.40, 15, 0.0),
        ("ribs", "walk", "loins", (0, 0, -0.20), 1.80, 90, 0.10),
        ("belly", "walk", "loins", (0, 0, -0.30), 1.60, 80, -0.45),
        ("back", "stand", "loins", (0, 0, 0), 1.80, 120, 0.90),
        ("rump", "stand", "pelvis", (0, 0, -0.10), 1.60, 160, 0.20),
    ],
    "lower": [
        ("shoulder", "attack", "upper_l", (0, 0, 0), 1.10, 70, 0.10),
        ("elbow", "attack", "fore_l", (0, 0, 0), 0.90, 60, 0.05),
        ("knee", "walk", "cannon_l", (0, 0, 0), 0.80, 60, 0.05),
        ("fetlock", "walk", "pastern_l", (0, 0, 0), 0.55, 70, 0.08),
        ("hoof", "stand", "pastern_r", (0.05, 0, -0.08), 0.60, 30, 0.20),
        ("groin", "walk", "thigh_l", (0, 0, -0.10), 1.20, 100, 0.0),
        ("stifle", "attack", "gaskin_l", (0, 0, 0), 0.90, 70, 0.05),
        ("hock", "walk", "hcannon_l", (0, 0, 0), 0.80, 110, 0.05),
        ("tail", "stand", "tail2", (0, 0, -0.10), 1.40, 150, 0.10),
    ],
}
PAIR_VIEWS = [
    ("whole_front", "stand", "loins", (0.30, 0, -0.20), 5.00, 25, 0.15),
    ("whole_side", "walk", "loins", (0.30, 0, -0.20), 5.00, 90, 0.15),
    ("whole_attack", "attack", "loins", (0.30, 0, -0.20), 5.00, 40, 0.15),
    ("head", "stand", "head", (0.10, 0, -0.15), 1.50, 50, 0.05),
    ("flank", "walk", "loins", (0, 0, -0.20), 2.00, 80, 0.10),
    ("leg", "walk", "cannon_l", (0, 0, 0), 1.10, 60, 0.05),
]
SIDES = {"l": 1, "r": -1}
POLL = np.array((1.24, 0, 1.72))
NOSE = np.array((1.60, 0, 1.36))
FACE = unit(NOSE - POLL)
BROW = np.array((-FACE[2], 0, FACE[0]))
LONG = np.linalg.norm(NOSE - POLL)


def on_head(along, up, side=0.0):
    return POLL + FACE * along * LONG + BROW * up + np.array((0, side, 0))


def strands():
    rng = np.random.default_rng(8)
    path = [(0.31, 0, 1.22), (0.50, 0, 1.18), (0.72, 0, 1.33), (0.92, 0, 1.50), (1.09, 0, 1.63), tuple(on_head(0.03, -0.01))]
    ridge = [np.array(p) + unit((-0.62, 0, 0.8)) * w for p, w in zip(path[1:], (0.145, 0.108, 0.088, 0.076, 0.05))]
    out = []
    for i, at in enumerate(spline(ridge, 17)):
        y = -1 if i % 4 == 2 else 1
        length, lean = rng.uniform(0.18, 0.40), rng.uniform(-0.06, 0.06)
        out.append(np.array([at + (0, -0.006 * y, -0.012), at + (0, 0.040 * y, 0.004), at + (lean * 0.5, 0.072 * y, -length * 0.45), at + (lean, 0.070 * y, -length)]))
    return out


MANE = strands()


def build_joints():
    j = {
        "root": (-0.50, 0, 1.20),
        "loin": (-0.22, 0, 1.235),
        "back": (0.08, 0, 1.22),
        "withers": (0.36, 0, 1.24),
        "n0": (0.50, 0, 1.18),
        "n1": (0.72, 0, 1.33),
        "n2": (0.92, 0, 1.50),
        "n3": (1.09, 0, 1.63),
        "poll": POLL,
        "nose": NOSE,
        "hinge": on_head(0.17, -0.075),
        "chin": on_head(0.88, -0.115),
        "t0": (-0.66, 0, 1.20),
        "t1": (-0.80, 0, 1.08),
        "t2": (-0.86, 0, 0.80),
        "t3": (-0.88, 0, 0.45),
    }
    for s, y in SIDES.items():
        j[f"blade_{s}"] = (0.30, 0.09 * y, 1.24)
        j[f"shoulder_{s}"] = (0.50, 0.135 * y, 0.98)
        j[f"elbow_{s}"] = (0.33, 0.145 * y, 0.82)
        j[f"knee_{s}"] = (0.36, 0.15 * y, 0.46)
        j[f"fet_{s}"] = (0.345, 0.152 * y, 0.155)
        j[f"hoof_{s}"] = (0.42, 0.155 * y, 0.045)
        j[f"hip_{s}"] = (-0.50, 0.115 * y, 1.08)
        j[f"stifle_{s}"] = (-0.31, 0.165 * y, 0.80)
        j[f"hock_{s}"] = (-0.62, 0.15 * y, 0.50)
        j[f"hfet_{s}"] = (-0.555, 0.15 * y, 0.155)
        j[f"hhoof_{s}"] = (-0.475, 0.152 * y, 0.045)
        j[f"ear0_{s}"] = on_head(0.02, 0.055, 0.045 * y)
        j[f"ear1_{s}"] = on_head(-0.17, 0.19, 0.085 * y)
    for i, strand in enumerate(MANE):
        j[f"mane{i}a"], j[f"mane{i}b"] = strand[0], strand[-1]
    return j


def build_bones():
    b = [
        ("pelvis", None, "root", "loin"),
        ("loins", "pelvis", "loin", "back"),
        ("chest", "loins", "back", "withers"),
        ("base", "chest", "withers", "n0"),
        ("neck1", "base", "n0", "n1"),
        ("neck2", "neck1", "n1", "n2"),
        ("neck3", "neck2", "n2", "n3"),
        ("neck4", "neck3", "n3", "poll"),
        ("head", "neck4", "poll", "nose"),
        ("jaw", "head", "hinge", "chin"),
        ("tail1", "pelvis", "t0", "t1"),
        ("tail2", "tail1", "t1", "t2"),
        ("tail3", "tail2", "t2", "t3"),
    ]
    for s in SIDES:
        b += [
            (f"scapula_{s}", "chest", f"blade_{s}", f"shoulder_{s}"),
            (f"upper_{s}", f"scapula_{s}", f"shoulder_{s}", f"elbow_{s}"),
            (f"fore_{s}", f"upper_{s}", f"elbow_{s}", f"knee_{s}"),
            (f"cannon_{s}", f"fore_{s}", f"knee_{s}", f"fet_{s}"),
            (f"pastern_{s}", f"cannon_{s}", f"fet_{s}", f"hoof_{s}"),
            (f"thigh_{s}", "pelvis", f"hip_{s}", f"stifle_{s}"),
            (f"gaskin_{s}", f"thigh_{s}", f"stifle_{s}", f"hock_{s}"),
            (f"hcannon_{s}", f"gaskin_{s}", f"hock_{s}", f"hfet_{s}"),
            (f"hpastern_{s}", f"hcannon_{s}", f"hfet_{s}", f"hhoof_{s}"),
            (f"ear_{s}", "head", f"ear0_{s}", f"ear1_{s}"),
        ]
    for i in range(len(MANE)):
        b.append((f"mane{i}", f"neck{min(1 + 4 * i // len(MANE), 4)}", f"mane{i}a", f"mane{i}b"))
    return b


J = {name: np.array(at, float) for name, at in build_joints().items()}
SKELETON = Skeleton(J, build_bones())
CLOSER = [{"centre": on_head(0.5, 0), "path": [POLL, NOSE], "inner": 0.18, "outer": 0.42, "scale": 1.6}]
EYES = [on_head(0.34, 0.026, 0.07 * y) for y in (1, -1)]
CREASED = (("elbow", "fore", 0.11, 0.011), ("knee", "cannon", 0.075, 0.008), ("fet", "pastern", 0.055, 0.007), ("stifle", "gaskin", 0.12, 0.012), ("hock", "hcannon", 0.085, 0.009), ("hfet", "hpastern", 0.055, 0.007))
WARPS = [{"path": [J[f"ear0_{_s}"], J[f"ear1_{_s}"]], "inner": 0.035, "outer": 0.10, "scale": 1.7} for _s in SIDES]
WARPS += [{"path": [J["t0"], J["t1"], J["t1"] * 0.7 + J["t2"] * 0.3], "inner": 0.035, "outer": 0.12, "scale": 1.6}]
WARPS += [{"centre": on_head(0.4, 0), "path": [POLL, NOSE], "inner": 0.16, "outer": 0.34, "scale": 1.5}]
for _s in SIDES:
    for _name in ("fet", "hfet"):
        WARPS.append({"centre": J[f"{_name}_{_s}"], "path": [J[f"{_name}_{_s}"], J[f"{_name}_{_s}"] + (0.03, 0, -0.08)], "inner": 0.09, "outer": 0.30, "scale": 1.45})


def head(f):
    f.ball(on_head(0.10, 0.0), (0.110, 0.084, 0.085), 0.03, forward=FACE, up=BROW)
    f.tube([on_head(0.08, 0.01), on_head(0.4, 0.018), on_head(0.72, 0.018), on_head(0.95, 0.0)], [0.075, 0.062, 0.043, 0.042], 0.03, flat=(1, 0.86), up=BROW)
    f.tube([on_head(0.2, 0.055), on_head(0.5, 0.052), on_head(0.80, 0.043)], [0.024, 0.020, 0.014], 0.025, flat=(0.8, 1.2), up=BROW)
    f.tube([on_head(0.80, -0.012), on_head(0.95, -0.012), on_head(1.03, -0.018)], [0.042, 0.047, 0.03], 0.03, flat=(1, 1.05), up=BROW)
    for y in (1, -1):
        f.tube([on_head(0.22, 0.054, 0.046 * y), on_head(0.33, 0.056, 0.076 * y), on_head(0.45, 0.024, 0.074 * y)], [0.014, 0.018, 0.013], 0.012)
        f.tube([on_head(0.14, 0.012, 0.066 * y), on_head(0.33, -0.018, 0.074 * y), on_head(0.52, -0.012, 0.055 * y), on_head(0.64, -0.006, 0.042 * y)], [0.010, 0.013, 0.012, 0.007], 0.014)
        f.ball(on_head(0.34, 0.026, 0.084 * y), (0.036, 0.026, 0.028), 0.012, forward=FACE, up=BROW, carve=True)
        f.ball(on_head(0.20, 0.047, 0.066 * y), (0.03, 0.02, 0.022), 0.02, forward=FACE, up=BROW, carve=True)
        f.ball(on_head(0.57, 0.032, 0.070 * y), (0.085, 0.028, 0.026), 0.025, forward=FACE, up=BROW, carve=True)
        f.ball(on_head(0.24, -0.062, 0.050 * y), (0.082, 0.019, 0.066), 0.025, forward=FACE, up=BROW)
        f.tube([on_head(0.15, -0.03, 0.052 * y), on_head(0.27, -0.125, 0.045 * y), on_head(0.6, -0.105, 0.027 * y), on_head(0.90, -0.088, 0.019 * y)], [0.015, 0.019, 0.019, 0.020], 0.022)
        f.tube([on_head(0.985, 0.022, 0.033 * y), on_head(0.93, 0.010, 0.051 * y), on_head(0.90, -0.012, 0.048 * y)], [0.013, 0.019, 0.010], 0.008, carve=True)
        ear0, ear1 = J["ear0_l" if y > 0 else "ear0_r"], J["ear1_l" if y > 0 else "ear1_r"]
        mid = ear0 * 0.5 + ear1 * 0.5 + np.array((0, 0.012 * y, 0))
        f.tube([ear0, mid, ear1 * 0.50 + mid * 0.50], [0.026, 0.028, 0.009], 0.014, flat=(0.75, 1.0), up=FACE)
        f.tube([ear0 + FACE * 0.024 + BROW * 0.012, mid + FACE * 0.024, ear1 * 0.55 + mid * 0.45 + FACE * 0.022], [0.010, 0.013, 0.003], 0.006, carve=True)
    f.ball(on_head(0.92, -0.082), (0.055, 0.034, 0.026), 0.02, forward=FACE, up=BROW)
    f.tube([on_head(0.50, -0.060, 0.058), on_head(0.75, -0.056, 0.056), on_head(1.04, -0.052, 0.036), on_head(1.10, -0.052, 0), on_head(1.04, -0.052, -0.036), on_head(0.75, -0.056, -0.056), on_head(0.50, -0.060, -0.058)], [0.004, 0.012, 0.021, 0.023, 0.021, 0.012, 0.004], 0.008, count=31, carve=True)
    f.tube([on_head(0.46, -0.060), on_head(0.8, -0.054), on_head(1.0, -0.052)], [0.008, 0.020, 0.024], 0.008, flat=(0.9, 1.5), up=BROW, carve=True)


def neck_path():
    return [J["withers"] + (-0.05, 0, -0.02), J["n0"] + (0.0, 0, 0.0), J["n1"], J["n2"], J["n3"], on_head(0.03, -0.01)]


def behind_the_rib(point):
    point = np.asarray(point, float)
    return point + unit(np.array((point[0], 0.0, 1.03)) - point) * 0.024


def ham(y):
    return [(-0.69, 0.085 * y, 1.07), (-0.62, 0.13 * y, 0.90), (-0.50, 0.155 * y, 0.74), (-0.50, 0.15 * y, 0.64)]


def sculpt(step):
    f = Field((-1.02, -0.42, -0.03), (1.80, 0.42, 1.98), step)
    f.ball((0.14, 0, 1.00), (0.43, 0.175, 0.255), 0.05, forward=(1, 0, 0.05))
    f.ball((-0.24, 0, 1.075), (0.30, 0.13, 0.15), 0.10, forward=(1, 0, -0.08))
    f.ball((-0.50, 0, 1.09), (0.22, 0.135, 0.13), 0.06)
    f.ball((0.42, 0, 0.99), (0.14, 0.13, 0.19), 0.05)
    crest = [(-0.68, 0, 1.19), (-0.48, 0, 1.26), (-0.2, 0, 1.262), (0.08, 0, 1.265), (0.32, 0, 1.325), (0.46, 0, 1.30)]
    f.tube(crest, [0.024, 0.032, 0.028, 0.028, 0.032, 0.03], 0.05)
    for i, at in enumerate(spline(crest, 24)):
        f.ball(at + (0, 0, 0.022), (0.013, 0.012, 0.020), 0.016)
    for y in (1, -1):
        s = "l" if y > 0 else "r"
        for i in range(13):
            x = 0.40 - i * 0.047
            wide = 0.178 * np.sqrt(max(1 - ((x - 0.14) / 0.50) ** 2, 0.1)) + 0.004
            low = 0.76 + 0.012 * max(i - 4, 0) + 0.0022 * max(i - 6, 0) ** 2
            path = [
                (x + 0.02, 0.028 * y, 1.255),
                (x, wide * 0.78 * y, 1.195),
                (x - 0.045, wide * y, 1.03),
                (x - 0.07, wide * 0.86 * y, 0.88),
                (x - 0.045, wide * 0.42 * y, low),
            ]
            f.tube([behind_the_rib(point) for point in path], [0.022, 0.028, 0.028, 0.027, 0.020], 0.018)
            f.tube(path, [0.010, 0.0155, 0.0155, 0.014, 0.009], 0.015)
        f.tube([(-0.36, 0.05 * y, 1.255), (-0.36, 0.165 * y, 1.225), (-0.40, 0.185 * y, 1.17)], [0.022, 0.028, 0.022], 0.03)
        f.tube([(-0.36, 0.165 * y, 1.21), (-0.55, 0.14 * y, 1.17), (-0.72, 0.075 * y, 1.10)], [0.026, 0.035, 0.03], 0.035)
        blade, shoulder, elbow, knee = J[f"blade_{s}"], J[f"shoulder_{s}"], J[f"elbow_{s}"], J[f"knee_{s}"]
        f.tube([blade + (-0.03, 0.03 * y, 0.02), blade * 0.5 + shoulder * 0.5 + (0, 0.035 * y, 0), shoulder + (0, 0.012 * y, 0)], [0.04, 0.036, 0.042], 0.03, flat=(1.3, 0.6), up=(1, 0, 0.6))
        f.tube([blade + (0, 0.052 * y, 0), blade * 0.4 + shoulder * 0.6 + (0, 0.052 * y, 0)], [0.012, 0.011], 0.016, count=8)
        f.tube([shoulder, shoulder * 0.5 + elbow * 0.5 + (-0.01, 0.01 * y, 0.02), elbow + (-0.02, 0, 0.02)], [0.05, 0.052, 0.036], 0.04)
        f.tube([blade + (-0.10, 0.045 * y, -0.12), (0.24, 0.15 * y, 0.97), elbow + (-0.045, 0, 0.03)], [0.022, 0.042, 0.02], 0.03)
        f.ball(elbow + (-0.045, 0, 0.022), 0.022, 0.02)
        f.tube([elbow + (0.012, 0, 0), elbow * 0.7 + knee * 0.3 + (0.012, 0.004 * y, 0), elbow * 0.25 + knee * 0.75, knee], [0.047, 0.044, 0.027, 0.029], 0.025)
        f.tube([elbow + (0.035, 0.012 * y, -0.02), elbow * 0.62 + knee * 0.38 + (0.034, 0.012 * y, 0), elbow * 0.2 + knee * 0.8 + (0.018, 0, 0)], [0.014, 0.022, 0.007], 0.012)
        f.ball(knee + (0.008, 0, 0), (0.035, 0.036, 0.044), 0.018)
        f.ball(knee + (-0.032, 0, 0.012), (0.014, 0.014, 0.025), 0.014)
        shank(f, knee, J[f"fet_{s}"], J[f"hoof_{s}"])
        hip, stifle, hock = J[f"hip_{s}"], J[f"stifle_{s}"], J[f"hock_{s}"]
        f.tube([hip + (0.03, 0.01 * y, 0.02), hip * 0.5 + stifle * 0.5 + (-0.01, 0.008 * y, 0), stifle], [0.10, 0.082, 0.055], 0.06, flat=(1.25, 0.72), up=(1, 0, 0.4))
        f.ball((-0.43, 0.125 * y, 1.175), (0.095, 0.045, 0.050), 0.03)
        f.ball((-0.41, 0.172 * y, 1.132), (0.060, 0.030, 0.045), 0.03)
        f.ball((-0.36, 0.066 * y, 1.220), (0.032, 0.030, 0.026), 0.02)
        f.ball((-0.605, 0.092 * y, 0.985), (0.036, 0.030, 0.045), 0.02)
        f.tube(ham(y), [0.036, 0.055, 0.036, 0.016], 0.035)
        f.tube([(-0.38, 0.165 * y, 1.16), (-0.27, 0.165 * y, 0.98), stifle + (0.03, 0, 0.03)], [0.02, 0.034, 0.02], 0.03)
        f.ball(stifle + (0.025, 0, 0), (0.036, 0.034, 0.045), 0.03)
        f.tube([stifle, stifle * 0.6 + hock * 0.4, hock], [0.055, 0.042, 0.030], 0.03, flat=(1.2, 0.85), up=(1, 0, 1))
        f.tube([(-0.50, 0.15 * y, 0.70), hock + (-0.023, 0, 0.10), hock + (-0.048, 0, 0.035)], [0.014, 0.015, 0.018], 0.012)
        f.tube([(-0.465, 0.155 * y, 0.690), (-0.575, 0.152 * y, 0.605), hock + (-0.028, 0, 0.040)], [0.028, 0.040, 0.034], 0.014, flat=(0.65, 1.0), up=(0, 1, 0))
        f.ball(hock + (0.004, 0, 0), (0.038, 0.034, 0.046), 0.02)
        f.ball(hock + (-0.045, 0, 0.03), (0.018, 0.017, 0.028), 0.016)
        shank(f, hock, J[f"hfet_{s}"], J[f"hhoof_{s}"])
    path = neck_path()
    f.tube(path, [0.125, 0.115, 0.082, 0.066, 0.060, 0.062], 0.06, flat=(1.25, 0.72), up=(-0.6, 0, 1))
    upper = [p + unit((-0.62, 0, 0.8)) * w for p, w in zip(path, (0.12, 0.135, 0.098, 0.078, 0.066, 0.04))]
    f.tube(upper, [0.022, 0.024, 0.020, 0.018, 0.017, 0.015], 0.03)
    for i, at in enumerate(spline(path[1:], 9)[1:-1]):
        for y in (1, -1):
            f.ball(at + (0, 0.052 * y * (1.35 - i * 0.07), 0), (0.032, 0.022, 0.026), 0.022, forward=(0.8, 0, 0.6))
    under = [p + unit((0.6, 0, -0.8)) * w for p, w in zip(path[1:], (0.13, 0.086, 0.072, 0.064, 0.055))]
    f.tube(under, [0.03, 0.025, 0.024, 0.023, 0.02], 0.022)
    for y in (1, -1):
        cord = [p + unit((0.6, 0, -0.8)) * w + (0, 0.040 * y, 0) for p, w in zip(path[1:], (0.11, 0.064, 0.050, 0.045, 0.045))]
        f.tube(cord, [0.018, 0.013, 0.012, 0.012, 0.012], 0.012)
    f.tube([J["t0"] + (0.04, 0, 0), J["t0"], J["t1"], J["t1"] * 0.7 + J["t2"] * 0.3], [0.034, 0.030, 0.023, 0.016], 0.03)
    head(f)
    points, faces = f.surface()
    normals = vertex_normals(points, faces)
    crease = Noise(4).layers(points, (0.018, 0.06, 0.06), 3) * 0.0018
    lump = Noise(2).layers(points, 0.14, 2) * 0.006 * smoothstep(0.55, 0.9, points[:, 2]) * (1 - on_face(points))
    return points + normals * (crease + lump)[:, None], faces


def relief(points):
    face = on_face(points)
    legs = 1 - smoothstep(0.55, 0.80, points[:, 2])
    trunk = (1 - face) * (1 - legs)
    heads = {name: (a, b) for name, _, a, b in SKELETON.bones}
    out = np.zeros(len(points))
    for s in SIDES:
        for joint, bone, reach, spacing in CREASED:
            at = J[f"{joint}_{s}"]
            start, end = (J[name] for name in heads[f"{bone}_{s}"])
            near = 1 - smoothstep(reach * 0.35, reach, np.linalg.norm(points - at, axis=1))
            out += np.clip(folds(points, (points - at) @ unit(end - start), 61, spacing, 0.06), -0.4, 1) * near * 0.0018
    neck = (1 - smoothstep(0.14, 0.22, to_path(points, neck_path()))) * (1 - face)
    out += np.clip(folds(points, points @ unit((0.7, 0, 0.7)), 81, 0.022, 0.10), -0.5, 1) * neck * 0.0026
    flank = trunk * (1 - neck) * (1 - smoothstep(0.85, 1.05, points[:, 2]))
    out += np.clip(folds(points, points[:, 0] * 0.8 + points[:, 2] * 0.4, 85, 0.024, 0.13), -0.5, 1) * flank * 0.0024
    shown = smoothstep(-0.1, 0.35, Noise(29).layers(points, 0.16, 2))
    out += threads(points, 9, 0.12, 0.05) * shown * (0.0020 * trunk + 0.0016 * legs + 0.0012 * face)
    out += threads(points, 19, 0.050, 0.075) * (0.0006 * legs + 0.0009 * face)
    for eye in EYES:
        out += pucker(points, eye, (0.2, np.sign(eye[1]), 0), 101, 15, 0.026, 0.075) * 0.0024
    muzzle = face * smoothstep(0.74, 0.90, head_axes(points)[0]) * ~inside_mouth(points)
    out += np.clip(folds(points, points @ FACE, 111, 0.010, 0.05), -0.5, 1) * muzzle * 0.0018
    return out + Noise(121).layers(points, 0.020, 3) * 0.0009


def grain_of(points):
    return np.where(inside_mouth(points), 0.0, 1.0)


def shank(f, knee, fetlock, hoof):
    f.tube([knee, knee * 0.5 + fetlock * 0.5, fetlock], [0.026, 0.0195, 0.024], 0.02)
    f.tube([knee + (-0.02, 0, -0.03), knee * 0.5 + fetlock * 0.5 + (-0.019, 0, 0), fetlock + (-0.017, 0, 0.01)], [0.012, 0.015, 0.014], 0.012)
    f.ball(fetlock, (0.030, 0.031, 0.030), 0.018)
    f.ball(fetlock + (-0.022, 0, -0.012), 0.015, 0.014)
    f.tube([fetlock, fetlock * 0.4 + hoof * 0.6, hoof], [0.024, 0.024, 0.030], 0.018, flat=(0.9, 1.15), up=(0, 0, 1))
    for spread in (-1, 0, 1):
        end = hoof + (0.022 - 0.008 * abs(spread), spread * 0.030, 0.0)
        f.tube([fetlock * 0.35 + hoof * 0.65, end], [0.016, 0.020], 0.010, count=5)


def on_face(points):
    return 1 - smoothstep(0.10, 0.17, to_path(points, [on_head(0.08, -0.02), on_head(1.0, -0.03)]))


def head_axes(points):
    local = points - POLL
    return local @ FACE / LONG, local @ BROW, points[:, 1]


def inside_mouth(points):
    along, up, side = head_axes(points)
    return (along > 0.44) & (along < 1.035) & (up < -0.033) & (up > -0.074) & (np.abs(side) < 0.034)


def paint(points, faces):
    along, up, side = head_axes(points)
    face = on_face(points)
    hide = np.array((0.120, 0.104, 0.088))
    bald = np.array((0.215, 0.160, 0.135))
    pale = np.array((0.31, 0.25, 0.18))
    dust = np.array((0.016, 0.015, 0.015))
    raw = np.array((0.13, 0.016, 0.012))
    patch = 0.8 * smoothstep(0.16, 0.42, Noise(33).layers(points, 0.30, 4))[:, None]
    tone = hide * (0.75 + 0.5 * Noise(8).layers(points, (0.03, 0.03, 0.12), 2)[:, None]) * (1 - patch) + bald * patch
    ribs = (smoothstep(0.13, 0.19, np.abs(points[:, 1])) * (points[:, 2] > 0.75) * (points[:, 2] < 1.2))[:, None] * 0.18
    tone = tone * (1 - ribs) + bald * ribs
    mask = face * smoothstep(-0.05, 0.03, up + 0.035 * Noise(17).layers(points, 0.07, 3)) * smoothstep(-0.02, 0.12, along)
    mask = np.maximum(mask, 0.85 * face * smoothstep(0.5, 0.72, along))[:, None]
    tone = tone * (1 - mask) + pale * (0.75 + 0.75 * Noise(3).layers(points, 0.07, 3)[:, None]) * mask
    eyes = np.min([np.linalg.norm(points - on_head(0.34, 0.026, 0.07 * y), axis=1) for y in (1, -1)], axis=0)
    ring = (1 - smoothstep(0.030, 0.075, eyes))[:, None] * 0.92
    tone = tone * (1 - ring) + np.array((0.075, 0.022, 0.020)) * ring
    nose = np.min([np.linalg.norm(points - on_head(0.94, 0.006, 0.048 * y), axis=1) for y in (1, -1)], axis=0)
    ring = (1 - smoothstep(0.018, 0.046, nose))[:, None] * 0.95
    tone = tone * (1 - ring) + raw * 0.5 * ring
    hollow = np.min([to_path(points, [on_head(0.46, 0.035, 0.05 * y), on_head(0.76, 0.028, 0.038 * y)]) for y in (1, -1)], axis=0)
    hollow = np.maximum(1 - smoothstep(0.012, 0.040, hollow), 1 - smoothstep(0.010, 0.05, to_path(points, [on_head(0.14, 0.05, 0.05), on_head(0.14, 0.05, -0.05)])))[:, None] * 0.6
    tone = tone * (1 - hollow) + np.array((0.07, 0.036, 0.030)) * hollow
    snout = (face * smoothstep(0.78, 1.0, along + 0.08 * Noise(14).layers(points, 0.05, 3)))[:, None] * 0.75
    tone = tone * (1 - snout) + np.array((0.085, 0.030, 0.026)) * snout
    lips = face * (1 - smoothstep(0.014, 0.036, np.abs(up + 0.053 + 0.008 * Noise(12).layers(points, 0.04, 2)))) * smoothstep(0.40, 0.50, along)
    lips = lips[:, None] * 0.92
    tone = tone * (1 - lips) + raw * lips
    tone[inside_mouth(points)] = (0.045, 0.006, 0.005)
    cavity = hollows(points, faces, 6, 0.0009)
    settled = np.clip(cavity, 0, 1)[:, None] * 0.60
    tone = tone * (1 - settled) + dust * settled
    tone = tone * (1 + 0.40 * np.clip(-cavity, 0, 1)[:, None])
    legs = (1 - smoothstep(0.18, 0.75, points[:, 2] + 0.2 * Noise(6).layers(points, 0.12, 3)))[:, None] * 0.75
    tone = tone * (1 - legs) + dust * legs
    return np.clip(tone, 0.004, 1)


def locks(rng, strand, spread, count):
    strand = np.asarray(strand, float)
    for _ in range(count):
        shift = rng.uniform(-1, 1, (len(strand), 3)) * spread * np.linspace(0.25, 0.9, len(strand))[:, None]
        path = spline(strand + shift, 13)
        path = path[: rng.integers(10, 14)]
        yield taper(path, np.interp(np.linspace(0, 1, len(path) - 1), [0, 0.35, 1], [0.0065, 0.0060, 0.0018]), 4, 0.2)


def extras():
    out = []
    rng, hair = np.random.default_rng(5), np.random.default_rng(77)
    for row, bone, count in (("up", "head", 6), ("down", "jaw", 6)):
        for i in range(count):
            turn = (i - (count - 1) / 2) / (count - 1) * 1.9
            along, across = 0.945 + 0.062 * np.cos(turn), 0.030 * np.sin(turn)
            lean = rng.uniform(-0.12, 0.12)
            if row == "up":
                a, way = on_head(along, -0.026, across), unit(-BROW + FACE * 0.30 + np.array((0, lean, 0)))
                size = 0.034
            else:
                a, way = on_head(along - 0.01, -0.084, across), unit(BROW + FACE * 0.38 + np.array((0, lean, 0)))
                size = 0.031
            size *= rng.uniform(0.85, 1.15)
            verts, faces = taper(spline([a - way * 0.010, a + way * size * 0.72, a + way * size], 8), np.linspace(0.0084, 0.0052, 7), 12)
            out.append({"verts": verts, "faces": faces, "colour": (0.34, 0.25, 0.12), "bones": {bone: 1.0}, "material": "wet"})
    for y in (1, -1):
        verts, faces = orb(on_head(0.34, 0.026, 0.054 * y), 0.0265, 28, 18)
        out.append({"verts": verts, "faces": faces, "colour": (0.62, 0.60, 0.50), "bones": {"head": 1.0}, "material": "eye", "seam": orb_line(len(verts), 28)})
    for s, y in SIDES.items():
        for name, bone in (("hoof", "pastern"), ("hhoof", "hpastern")):
            hoof = J[f"{name}_{s}"]
            for spread in (-1, 0, 1):
                start = hoof + np.array((0.012 - 0.008 * abs(spread), spread * 0.030, 0.002))
                way = unit((1, spread * 0.22, -0.10))
                length = (0.115 if name == "hoof" else 0.075) * (1.0 if spread == 0 else 0.88)
                path = [start, start + way * length * 0.45 + (0, 0, 0.002), start + way * length + (0, 0, -0.026)]
                verts, faces = taper(spline(path, 10), np.linspace(0.0235, 0.0060, 9), 14)
                out.append({"verts": verts, "faces": faces, "colour": (0.055, 0.042, 0.028), "bones": {f"{bone}_{s}": 1.0}, "material": "wet"})
    for i, strand in enumerate(MANE):
        over_the_skin = np.array((0, 0.006 * np.sign(strand[-1][1]), 0.008))
        for verts, faces in locks(hair, strand + over_the_skin, 0.018, 5):
            out.append({"verts": verts, "faces": faces, "colour": (0.012, 0.010, 0.009), "bones": {f"mane{i}": 1.0}, "material": "skin"})
    for i in range(5):
        turn = 2 * np.pi * i / 5
        off = np.array((np.cos(turn), np.sin(turn), 0)) * 0.018
        strand = [J["t1"] + off * 0.4 + (0.02, 0, 0.03), J["t1"] * 0.5 + J["t2"] * 0.5 + off * 1.6, J["t2"] + off * 2, J["t3"] + off * 2.2 + (0, 0, rng.uniform(-0.12, 0.08))]
        for verts, faces in locks(hair, strand, 0.020, 5):
            lower = smoothstep(0.55, 1.0, verts[:, 2])
            out.append({"verts": verts, "faces": faces, "colour": (0.012, 0.010, 0.009), "bones": {"tail2": lower, "tail3": 1 - lower}, "material": "skin"})
    return out


SHELL_WIDTH = {"trunk": 2.6, "thigh": 1.6, "ham": 0.9, "shoulder": 1.4, "neck": 1.6, "head": 1.3, "jaw": 0.8, "ear": 0.7}


def shells():
    ahead, left = np.array((1.0, 0, 0)), np.array((0, 1.0, 0))
    found = [("trunk", [J[start] - (0, 0, 0.16), J[end] - (0, 0, 0.20)], left) for start, end in (("root", "loin"), ("loin", "back"), ("back", "withers"))]
    found += [("neck", [J[start], J[end]], left) for start, end in (("n0", "n1"), ("n1", "n2"), ("n2", "n3"))]
    found += [("head", [POLL, on_head(0.5, 0)], BROW), ("head", [on_head(0.5, 0), NOSE], BROW), ("jaw", [J["hinge"], J["chin"]], BROW), ("tail", [J["t0"], J["t1"]], left)]
    for s in SIDES:
        found += [("ear", [J[f"ear0_{s}"], J[f"ear1_{s}"]], FACE), ("ham", [np.array(at) for at in ham(SIDES[s])], left), ("shoulder", [J[f"shoulder_{s}"], J[f"elbow_{s}"]], ahead), ("thigh", [J[f"hip_{s}"], J[f"stifle_{s}"]], ahead)]
        found += [("leg", [J[f"{start}_{s}"], J[f"{end}_{s}"]], ahead) for start, end in (("elbow", "knee"), ("knee", "fet"), ("fet", "hoof"), ("stifle", "hock"), ("hock", "hfet"), ("hfet", "hhoof"))]
    return found


def shell_of(centres, normals):
    parts = shells()
    away = np.stack([to_path(centres, path) / SHELL_WIDTH.get(name, 1.0) for name, path, _ in parts], axis=1)
    nearest = away.argmin(axis=1)
    side = np.zeros(len(centres), int)
    for index, (_, path, facing) in enumerate(parts):
        mine = nearest == index
        side[mine] = (centres[mine] - nearest_on(centres[mine], path)) @ facing > 0
    jaw = next(index for index, part in enumerate(parts) if part[0] == "jaw")
    labels = np.where(nearest == jaw, 2 * len(parts) + 2 + side_of_a_box(normals), nearest * 2 + side)
    return np.where(inside_mouth(centres), 2 * len(parts) + (head_axes(centres)[1] > -0.054), labels)


def material_of(centres):
    along, up, _ = head_axes(centres)
    lips = (on_face(centres) > 0.5) & (np.abs(up + 0.053) < 0.022) & (along > 0.5)
    return (inside_mouth(centres) | lips).astype(int)


LIMBS = (
    (("upper", "fore"), ("shoulder", "elbow", "knee"), 0.07, 0.19),
    (("thigh", "gaskin"), ("hip", "stifle", "hock"), 0.10, 0.44),
)
SPINE = {"pelvis": -0.55, "loins": -0.20, "chest": 0.20}


def off_the_mane(table, order):
    table = table.copy()
    for name, parent, _, _ in SKELETON.bones:
        if name.startswith("mane"):
            table[:, order[parent]] += table[:, order[name]]
            table[:, order[name]] = 0
    return table


def belly_off_the_legs(points, table, order):
    spine = [order[name] for name in SPINE]
    closest = np.stack([(0.05 + np.abs(points[:, 0] - x)) ** -2 for x in SPINE.values()], axis=1)
    for side, y in SIDES.items():
        for bones, joints, inner, outer in LIMBS:
            columns = [order[f"{bone}_{side}"] for bone in bones]
            path = [J[f"{joint}_{side}"] for joint in joints]
            keep = (1 - smoothstep(inner, outer, to_path(points, path))) * smoothstep(0.0, 0.06, points[:, 1] * y)
            freed = (table[:, columns] * (1 - keep[:, None])).sum(axis=1)
            table[:, columns] *= keep[:, None]
            share = table[:, spine] + closest * 0.001
            table[:, spine] += freed[:, None] * share / share.sum(axis=1, keepdims=True)
    return table


def weigh(points, table, order):
    along, up, side = head_axes(points)
    face = on_face(points)
    ears = np.max([1 - smoothstep(0.03, 0.06, to_path(points, [J[f"ear0_{s}"] * 0.6 + J[f"ear1_{s}"] * 0.4, J[f"ear1_{s}"]])) for s in SIDES], axis=0)
    jaw = face * smoothstep(0.053, 0.060, -up) * smoothstep(0.16, 0.40, along)
    rest = face * (1 - smoothstep(0.050, 0.056, -up)) * smoothstep(0.05, 0.2, along) * (1 - ears)
    table = belly_off_the_legs(points, off_the_mane(table, order), order)
    for mask, bone in ((rest, "head"), (jaw, "jaw")):
        table = table * (1 - mask[:, None])
        table[:, order[bone]] += mask
    return table


def trunk_of(points):
    x, _, z = points.T
    withers = smoothstep(1.02, 1.16, z) * smoothstep(0.05, 0.20, x)
    return smoothstep(0.62, 0.78, z) * (1 - withers) * (1 - smoothstep(0.45, 0.60, x)) * (1 - on_face(points))


SMOOTH_TRUNK = 36
SMOOTH_WEIGHTS = 4


def neck(pose, ways, face, jaw=0.0, roll=0.0):
    for name, way in zip(("neck1", "neck2", "neck3", "neck4"), ways):
        pose.point(name, way)
    pose.point("head", face, roll)
    pose.spin("jaw", (0, 1, 0), jaw)
    return pose


def front(pose, side, at, upper=(-0.72, 0, -0.69), pastern=(0.6, 0, -0.75)):
    pose.point(f"upper_{side}", upper)
    pose.limb(f"fore_{side}", f"cannon_{side}", at, (1, 0, 0.1))
    pose.point(f"pastern_{side}", pastern)
    return pose


def hind(pose, side, at, cannon=(0.18, 0, -1), pastern=(0.6, 0, -0.75)):
    hock = np.asarray(at, float) - unit(cannon) * SKELETON.length(f"hcannon_{side}")
    pose.limb(f"thigh_{side}", f"gaskin_{side}", hock, (1, 0.15 * SIDES[side], 0.2))
    pose.point(f"hcannon_{side}", cannon)
    pose.point(f"hpastern_{side}", pastern)
    return pose


def tail(pose, swing=0.0):
    pose.point("tail1", (-0.7, swing * 0.4, -0.7)).point("tail2", (-0.2, swing, -1)).point("tail3", (0, swing * 0.6, -1))
    return pose


def poses():
    out = {}
    p = SKELETON.pose((-0.18, 0, -0.05))
    neck(p, [(1, 0.08, 0.16), (1, 0.16, 0.10), (1, 0.14, 0.02), (1, 0.02, -0.12)], (0.30, -0.16, -1), 12, 16)
    front(p, "l", (0.22, 0.17, 0.155))
    front(p, "r", (0.10, -0.17, 0.155))
    hind(p, "l", (-0.66, 0.16, 0.155))
    hind(p, "r", (-0.82, -0.16, 0.155), (0.1, 0, -1))
    out["stand"] = tail(p, 0.05)

    p = SKELETON.pose((-0.18, 0, -0.12)).spin("pelvis", (0, 0, 1), 4)
    p.point("chest", (1, -0.05, -0.06))
    neck(p, [(1, -0.10, -0.02), (1, -0.22, -0.14), (1, -0.24, -0.12), (1, -0.05, -0.02)], (0.42, 0.24, -0.95), 18, -14)
    front(p, "l", (0.62, 0.15, 0.155), (-0.35, 0, -0.9), (0.72, 0, -0.6))
    front(p, "r", (-0.10, -0.15, 0.25), (-0.85, 0, -0.5), (0.1, 0, -1))
    hind(p, "l", (-1.02, 0.15, 0.24), (-0.35, 0, -0.95), (0.3, 0, -1))
    hind(p, "r", (-0.36, -0.15, 0.155), (0.25, 0, -1))
    out["walk"] = tail(p, 0.2)

    p = SKELETON.pose((-0.22, 0, -0.06))
    p.point("chest", (1, 0.06, 0.03))
    neck(p, [(0.95, 0.2, 0.35), (0.8, 0.5, 0.28), (0.6, 0.8, 0.0), (0.5, 0.8, -0.25)], (0.75, 0.55, -0.42), 16, -24)
    front(p, "l", (0.44, 0.16, 0.42), (-0.5, 0, -0.85), (-0.5, 0, -0.9))
    front(p, "r", (0.10, -0.17, 0.155))
    hind(p, "l", (-0.66, 0.16, 0.155))
    hind(p, "r", (-0.84, -0.16, 0.155), (0.1, 0, -1))
    out["search"] = tail(p, -0.15)

    p = SKELETON.pose((-0.45, 0, -0.12)).point("pelvis", (1, 0, 0.46))
    p.point("loins", (1, 0, 0.48)).point("chest", (1, 0, 0.42)).point("base", (1, 0, 0.20))
    neck(p, [(1, -0.10, 0.42), (1, -0.20, 0.30), (1, -0.22, 0.18), (1, -0.05, 0.05)], (0.94, 0.30, -0.32), 25, -18)
    front(p, "l", (0.98, 0.32, 1.02), (0.55, 0.25, -0.6), (1, 0.05, -0.05))
    front(p, "r", (0.80, -0.32, 0.72), (0.35, -0.25, -0.8), (0.9, -0.05, -0.35))
    hind(p, "l", (-0.60, 0.22, 0.155), (0.45, 0, -0.9))
    hind(p, "r", (-1.00, -0.22, 0.155), (0.25, 0, -1))
    out["attack"] = tail(p, 0.3)

    p = SKELETON.pose((-0.30, 0, -0.14)).point("pelvis", (1, 0.05, 0.10))
    p.point("chest", (1, 0.10, 0.02))
    neck(p, [(0.75, 0.5, 0.35), (0.2, 0.95, 0.25), (-0.45, 0.85, -0.05), (-0.8, 0.45, -0.3)], (-0.65, 0.05, -0.75), 4)
    front(p, "l", (0.34, 0.20, 0.155), (-0.4, 0, -0.9))
    front(p, "r", (0.20, -0.20, 0.155), (-0.5, 0, -0.85))
    hind(p, "l", (-0.62, 0.18, 0.155), (0.4, 0, -0.9))
    hind(p, "r", (-0.80, -0.18, 0.155), (0.35, 0, -0.9))
    out["shy"] = tail(p, -0.3)
    for pose in out.values():
        for i, strand in enumerate(MANE):
            pose.point(f"mane{i}", (strand[-1] - strand[0]) * (0.6, 0.35, 1))
    return out


CYCLE = 1.44
DUTY = 0.58
GALLOP = 2.56
GALLOP_DUTY = 0.26
WALK_LANDS = {"hl": 0.0, "fl": 0.25, "hr": 0.56, "fr": 0.75}
GALLOP_LANDS = {"hl": 0.0, "hr": 0.14, "fl": 0.30, "fr": 0.44}


def between(a, b, along):
    return np.asarray(a, float) * (1 - along) + np.asarray(b, float) * along


def footing(phase, duty, reach, lift):
    phase = phase % 1.0
    if phase < duty:
        return reach - 2 * reach * phase / duty, 0.0, 0.0
    along = (phase - duty) / (1 - duty)
    return -reach + 2 * reach * float(smoothstep(0.0, 1.0, along)), lift * np.sin(np.pi * along), float(np.sin(np.pi * along))


def striding(pose, phase, lands, duty, reach, lift, spread, centres):
    for s, y in SIDES.items():
        x, z, swing = footing(phase - lands["f" + s], duty, reach, lift)
        ahead = np.clip(x / reach * 0.5 + 0.5, 0, 1)
        front(pose, s, (centres[0] + x, spread * y, 0.155 + z), between((-0.92, 0, -0.42), (-0.12, 0, -1), ahead), between((0.6, 0, -0.75), (-0.5, 0, -0.9), swing))
        x, z, swing = footing(phase - lands["h" + s], duty, reach, lift * 0.8)
        ahead = np.clip(x / reach * 0.5 + 0.5, 0, 1)
        hind(pose, s, (centres[1] + x, spread * y, 0.155 + z), between((-0.42, 0, -0.95), (0.42, 0, -0.95), ahead), between((0.6, 0, -0.75), (-0.2, 0, -1), swing))
    return pose


def hung(pose, sway=0.0, stream=0.0):
    for i, strand in enumerate(MANE):
        way = strand[-1] - strand[0]
        wave = 0.05 * np.sin(2 * np.pi * sway + i * 0.7)
        pose.point(f"mane{i}", (way[0] * 0.6 - stream, way[1] * 0.35 + wave, way[2]))
    return pose


def walking(phase):
    turn = 2 * np.pi * phase
    nod = np.sin(2 * turn + 0.6)
    lurch = np.exp(-((((phase - 0.62) + 0.5) % 1.0 - 0.5) / 0.09) ** 2)
    p = SKELETON.pose((-0.16, 0.018 * np.sin(turn), -0.055 + 0.012 * np.cos(2 * turn) - 0.03 * lurch))
    p.spin("pelvis", (1, 0, 0), 3 * np.sin(turn)).spin("pelvis", (0, 0, 1), 3 * np.cos(turn))
    p.point("chest", (1, -0.04 * np.cos(turn), 0.05 - 0.05 * lurch))
    up = 0.05 * nod - 0.10 * lurch
    neck(p, [(1, 0.03, 0.72 + up), (1, 0.05, 0.80 + up), (1, 0.05, 0.62 + up), (1, 0.03, 0.22 + up)], (0.62, 0.06 * np.sin(turn), -0.80), 9 + 5 * lurch, 6 * np.sin(turn))
    striding(p, phase, WALK_LANDS, DUTY, 0.5 * CYCLE * DUTY, 0.13, 0.15, (0.16, -0.70))
    return hung(tail(p, 0.16 * np.sin(turn)), phase)


def galloping(phase):
    turn = 2 * np.pi * phase
    reach = np.sin(turn - 0.9)
    p = SKELETON.pose((-0.20, 0, -0.075 + 0.055 * np.sin(turn + 2.6)))
    p.point("pelvis", (1, 0, 0.05 + 0.13 * reach)).point("loins", (1, 0, 0.02 + 0.09 * reach)).point("chest", (1, 0, -0.02 - 0.08 * reach))
    low = 0.10 * reach
    neck(p, [(1, 0.02, 0.40 - low), (1, 0.03, 0.36 - low), (1, 0.03, 0.22 - low), (1, 0.02, 0.04)], (1, 0.03, -0.50 - low), 26 + 5 * reach, 5 * np.sin(turn))
    striding(p, phase, GALLOP_LANDS, GALLOP_DUTY, 0.5 * GALLOP * GALLOP_DUTY + 0.06, 0.24, 0.13, (0.20, -0.66))
    p.point("tail1", (-1, 0, -0.1 + 0.15 * reach)).point("tail2", (-1, 0.1 * np.sin(turn), -0.25)).point("tail3", (-1, 0.15 * np.sin(turn), -0.5))
    return hung(p, phase * 2, 0.22)


def waiting(phase):
    turn = 2 * np.pi * phase
    breath = np.sin(turn)
    p = SKELETON.pose((-0.17, 0.012 * np.sin(turn + 1), -0.045 + 0.006 * breath))
    p.point("chest", (1, 0, 0.04 + 0.012 * breath))
    neck(p, [(1, 0.06, 0.52 + 0.03 * breath), (1, 0.10, 0.50 + 0.03 * breath), (1, 0.10, 0.34), (1, 0.03, 0.02)], (0.50, -0.05 + 0.08 * np.sin(turn + 0.5), -1), 8 + 4 * breath, 9 + 3 * np.sin(turn))
    front(p, "l", (0.24, 0.16, 0.155))
    front(p, "r", (0.12, -0.16, 0.155))
    hind(p, "l", (-0.66, 0.16, 0.155))
    hind(p, "r", (-0.78, -0.16, 0.19), (0.22, 0, -1), (0.1, 0, -1))
    return hung(tail(p, 0.10 * np.sin(turn)), phase)


def listening(phase):
    turn = 2 * np.pi * phase
    aside = np.sin(turn)
    taste = max(0.0, np.sin(3 * turn)) ** 2
    p = SKELETON.pose((-0.20, 0.012 * aside, -0.035))
    p.point("chest", (1, 0.05 * aside, 0.12))
    neck(p, [(0.80, 0.08 * aside, 1), (0.62, 0.20 * aside, 1), (0.55, 0.34 * aside, 1), (0.85, 0.42 * aside, 0.55)], (0.85, 0.62 * aside, -0.42 + 0.10 * taste), 8 + 16 * taste, -16 * aside)
    paw = 0.5 - 0.5 * np.cos(2 * turn)
    front(p, "l", (0.36, 0.16, 0.34 + 0.05 * paw), (-0.42, 0, -0.9), (-0.45, 0, -0.9))
    front(p, "r", (0.12, -0.16, 0.155))
    hind(p, "l", (-0.64, 0.16, 0.155))
    hind(p, "r", (-0.80, -0.16, 0.155), (0.1, 0, -1))
    return hung(tail(p, -0.08 * aside), phase)


def striking(phase):
    up = float(smoothstep(0.0, 0.55, phase))
    down = float(smoothstep(0.55, 1.0, phase))
    rise = up * (1 - 0.35 * down)
    p = SKELETON.pose((-0.17 - 0.28 * rise + 0.22 * down, 0, -0.045 - 0.07 * rise)).point("pelvis", (1, 0, 0.55 * rise))
    p.point("loins", (1, 0, 0.66 * rise)).point("chest", (1, 0, 0.72 * rise)).point("base", (1, 0, 0.45 * rise))
    calm = [(1, 0.06, 0.52), (1, 0.10, 0.50), (1, 0.10, 0.34), (1, 0.03, 0.02)]
    reared = [(1, -0.06, 0.95 - 0.5 * down), (1, -0.10, 0.80 - 0.6 * down), (1, -0.10, 0.45 - 0.5 * down), (1, -0.03, 0.10 - 0.3 * down)]
    neck(p, [between(a, b, up) for a, b in zip(calm, reared)], between((0.50, 0, -1), (0.95, 0.16, -0.40), up), 8 + 30 * up, -12 * up)
    front(p, "l", between((0.24, 0.16, 0.155), (0.92 - 0.02 * down, 0.26, 1.22 - 0.35 * down), up), between((-0.72, 0, -0.69), (0.45, 0.2, -0.45), up), between((0.6, 0, -0.75), (0.9, 0, -0.45), up))
    front(p, "r", between((0.12, -0.16, 0.155), (0.70 + 0.12 * down, -0.26, 0.98 - 0.12 * down), up), between((-0.72, 0, -0.69), (0.25, -0.2, -0.65), up), between((0.6, 0, -0.75), (0.4, 0, -0.9), up))
    hind(p, "l", between((-0.66, 0.16, 0.155), (-0.54, 0.20, 0.155), up), between((0.18, 0, -1), (0.45, 0, -0.9), up))
    hind(p, "r", between((-0.78, -0.16, 0.19), (-0.86, -0.20, 0.155), up), (0.22, 0, -1))
    return hung(tail(p, 0.3 * up), phase, 0.15 * down)


def falling(phase):
    turn = 2 * np.pi * phase
    p = SKELETON.pose((-0.20, 0, 0.0)).point("pelvis", (1, 0, -0.18)).point("chest", (1, 0.10 * np.sin(turn), 0.16))
    neck(p, [(1, 0.15 * np.sin(turn), 0.62), (1, 0.22 * np.sin(turn), 0.80), (1, 0.20 * np.sin(turn), 0.75), (1, 0.1, 0.45)], (1, 0.15 * np.sin(turn + 1), -0.15), 34, 10 * np.sin(turn))
    for s, y in SIDES.items():
        off = 0.0 if s == "l" else 0.5
        a, b = 2 * np.pi * (phase + off), 2 * np.pi * (phase + off + 0.3)
        front(p, s, (0.62 + 0.22 * np.cos(a), 0.26 * y, 0.52 + 0.20 * np.sin(a)), (0.1 + 0.4 * np.cos(a), 0.2 * y, -0.8), (0.5, 0, -0.8))
        hind(p, s, (-0.84 + 0.24 * np.cos(b), 0.24 * y, 0.36 + 0.16 * np.sin(b)), (-0.25 + 0.4 * np.cos(b), 0, -1), (-0.1, 0, -1))
    p.point("tail1", (-0.6, 0, 0.8)).point("tail2", (-0.2, 0.2 * np.sin(turn), 1)).point("tail3", (0, 0.2 * np.sin(turn), 1))
    for i, strand in enumerate(MANE):
        p.point(f"mane{i}", (-0.9, strand[-1][1] * 0.8, 0.15))
    return p


def clips():
    def loop(make, keys, seconds):
        return seconds, [make(i / keys) for i in range(keys + 1)]

    return {
        "stand": loop(waiting, 12, 4.0),
        "listen": loop(listening, 36, 5.0),
        "walk": loop(walking, 32, 1.0),
        "hunt": loop(galloping, 32, 1.0),
        "strike": loop(striking, 20, 0.6),
        "fall": loop(falling, 16, 0.7),
    }
