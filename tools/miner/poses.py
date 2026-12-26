SPINE = ("spine05", "spine04", "spine03", "spine02", "spine01")
NECK = ("neck01", "neck02", "neck03")


def bend(bones, degrees):
    return [(bone, "X", angle) for bone, angle in zip(bones, degrees)]


def arm(side, upper, lower, palm=None, wrist=None):
    steps = [(f"upperarm01.{side}", "point", upper), (f"lowerarm01.{side}", "point", lower)]
    if palm is not None:
        steps.append((f"lowerarm02.{side}", "palm", palm))
    if wrist is not None:
        steps.append((f"wrist.{side}", "point", wrist))
    return steps


def leg(side, upper, lower, splay=0.0, foot=None):
    steps = [(f"upperleg01.{side}", "point", upper), (f"lowerleg01.{side}", "point", lower)]
    if foot is None:
        steps += [(f"foot.{side}", "level", None), (f"foot.{side}", "Z", splay)]
    else:
        steps.append((f"foot.{side}", "point", foot))
    return steps


LISTEN = {
    "curl": {"L": 22.0, "R": 34.0},
    "steps": [("root", "Y", 3.0)]
    + bend(SPINE, (3.0, 5.0, 7.0, 7.0, 4.0))
    + [("spine03", "Y", -4.0), ("spine02", "Z", 6.0)]
    + bend(NECK, (3.0, 0.0, -2.0))
    + [("neck01", "Z", 12.0), ("neck02", "Z", 12.0), ("head", "Z", 30.0), ("head", "Y", 9.0), ("head", "X", -4.0)]
    + [("clavicle.L", "Y", 7.0), ("clavicle.R", "Y", -4.0), ("clavicle.L", "Z", -6.0), ("clavicle.R", "Z", 8.0)]
    + arm("L", (0.16, -0.14, -1.0), (0.0, -0.6, -0.85))
    + arm("R", (-0.15, 0.03, -1.0), (-0.09, -0.24, -1.0))
    + leg("R", (-0.04, -0.01, -1.0), (-0.01, 0.05, -1.0), splay=-9.0)
    + leg("L", (0.13, -0.17, -1.0), (0.09, 0.13, -1.0), splay=17.0),
}

WASH = {
    "curl": {"L": 46.0, "R": 52.0},
    "steps": [("root", "X", 22.0), ("root", "Z", 5.0)]
    + bend(SPINE, (7.0, 8.0, 9.0, 8.0, 4.0))
    + [("spine03", "Z", -7.0)]
    + bend(NECK, (4.0, 3.0, 2.0))
    + [("head", "X", 9.0), ("head", "Z", -7.0), ("head", "Y", -4.0)]
    + [("clavicle.L", "Z", -10.0), ("clavicle.R", "Z", 12.0)]
    + arm("L", (0.14, -0.5, -1.0), (-0.34, -0.8, -0.6), palm=(-0.3, 0.2, -1.0))
    + arm("R", (-0.2, -0.3, -1.0), (0.18, -0.7, -0.75), palm=(0.5, 0.1, -1.0))
    + leg("L", (0.12, -0.22, -1.0), (0.07, 0.2, -1.0), splay=14.0)
    + leg("R", (-0.1, -0.1, -1.0), (-0.07, 0.12, -1.0), splay=-8.0),
    "prop": "trough",
}

SLUMP = {
    "curl": {"L": 30.0, "R": 38.0},
    "steps": [("root", "X", -16.0), ("root", "Y", -3.0)]
    + bend(SPINE, (7.0, 9.0, 11.0, 11.0, 7.0))
    + [("spine02", "Z", -5.0)]
    + bend(NECK, (2.0, -2.0, -4.0))
    + [("neck02", "Z", 9.0), ("head", "X", -10.0), ("head", "Z", 19.0), ("head", "Y", -8.0)]
    + [("clavicle.L", "Z", -9.0), ("clavicle.R", "Z", 9.0), ("clavicle.L", "Y", 6.0), ("clavicle.R", "Y", -6.0)]
    + arm("R", (-0.28, -0.72, -0.5), (0.16, -1.0, 0.02), wrist=(0.25, -0.55, -0.8))
    + arm("L", (0.26, -0.08, -1.0), (0.06, -0.8, -0.62), palm=(-0.3, 0.2, 1.0))
    + leg("R", (-0.2, -0.76, 0.62), (-0.02, -0.55, -0.8), splay=-10.0)
    + leg("L", (0.3, -1.0, 0.2), (0.1, -1.0, -0.15), splay=24.0),
    "prop": "wall",
}

TABLE = {
    "curl": {"L": 26.0, "R": 44.0},
    "steps": [("root", "X", 4.0)]
    + bend(SPINE, (4.0, 6.0, 8.0, 8.0, 5.0))
    + [("spine03", "Z", 6.0), ("spine04", "Y", 3.0)]
    + bend(NECK, (3.0, 2.0, 0.0))
    + [("neck01", "Z", -11.0), ("neck02", "Z", -11.0), ("head", "X", 3.0), ("head", "Z", -24.0), ("head", "Y", 6.0)]
    + [("clavicle.L", "Y", -9.0), ("clavicle.R", "Y", 8.0), ("clavicle.L", "Z", -12.0), ("clavicle.R", "Z", 12.0)]
    + arm("L", (0.34, -0.5, -0.8), (-0.7, -0.72, 0.03), palm=(0.0, 0.0, -1.0))
    + arm("R", (-0.3, -0.48, -0.82), (0.42, -0.85, 0.1), palm=(0.3, 0.0, -1.0))
    + leg("L", (0.2, -1.0, -0.04), (0.05, 0.14, -1.0), splay=12.0)
    + leg("R", (-0.17, -1.0, -0.02), (-0.05, -0.3, -1.0), splay=-6.0),
    "prop": "table",
}

PALM = {
    "curl": {"L": 30.0, "R": 9.0},
    "steps": [("root", "X", 2.0), ("root", "Y", -2.0)]
    + bend(SPINE, (4.0, 6.0, 9.0, 9.0, 4.0))
    + [("spine03", "Z", -5.0)]
    + bend(NECK, (2.0, -3.0, -5.0))
    + [("head", "X", -9.0), ("head", "Z", 14.0), ("head", "Y", 5.0)]
    + [("clavicle.L", "Y", 5.0), ("clavicle.R", "Z", 10.0)]
    + arm("L", (0.2, -0.34, -1.0), (-0.04, -1.0, -0.4), palm=(0.0, 0.3, -1.0))
    + arm("R", (-0.14, -0.58, -0.8), (-0.03, -1.0, 0.1), palm=(0.0, -0.25, 1.0))
    + leg("L", (0.22, -1.0, -0.03), (0.06, -0.06, -1.0), splay=15.0)
    + leg("R", (-0.2, -1.0, -0.03), (-0.03, 0.1, -1.0), splay=-8.0),
    "prop": "seat",
}

POSES = {"wash": WASH, "slump": SLUMP, "table": TABLE, "listen": LISTEN, "palm": PALM}
