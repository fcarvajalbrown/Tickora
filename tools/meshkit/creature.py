import math

import numpy as np

import meshkit as mk


def around(angle, length):
    return np.array([math.sin(angle) * length, 0.0, -math.cos(angle) * length])


def limb(mesh, material, points, radii, sections=4):
    mesh.tube(material, [list(point) for point in points], radii, sections)


def leg(mesh, side, hip, swing, lift):
    knee = hip + around(0.55 + 0.5 * swing, 0.52) + np.array([0.0, side * 0.04, 0.0])
    hock = knee + around(-0.95 + 0.25 * swing - 0.35 * lift, 0.46)
    ankle = np.array([hock[0] + 0.08 + 0.1 * swing, hock[1], 0.05 + 0.2 * lift])
    toe = ankle + np.array([0.24, side * 0.03, -0.02 - 0.06 * lift])
    limb(mesh, "skin", [hip, knee], [0.085, 0.045])
    limb(mesh, "skin", [knee, hock], [0.055, 0.03])
    limb(mesh, "skin", [hock, ankle], [0.038, 0.026])
    limb(mesh, "skin", [ankle, toe], [0.04, 0.008], 3)


def arm(mesh, side, shoulder, swing, reach):
    if reach:
        elbow = shoulder + np.array([0.34, side * 0.25, -0.22])
        wrist = elbow + np.array([0.52, -side * 0.1, 0.02 + 0.12 * swing])
        pointing = np.array([1.0, -side * 0.1, -0.15])
    else:
        elbow = shoulder + around(-0.12 + 0.45 * swing, 0.64) + np.array([0.0, side * 0.21, 0.0])
        wrist = elbow + around(0.28 + 0.4 * swing, 0.66) + np.array([0.0, -side * 0.06, 0.0])
        pointing = np.array([0.35, 0.0, -0.94])
    pointing = pointing / np.linalg.norm(pointing)
    limb(mesh, "skin", [shoulder, elbow], [0.062, 0.036])
    limb(mesh, "skin", [elbow, wrist], [0.042, 0.028])
    for index, spread in enumerate((-0.07, 0.0, 0.07)):
        knuckle = wrist + pointing * 0.11 + np.array([0.0, spread, 0.0])
        tip = knuckle + pointing * (0.2 - 0.03 * abs(index - 1)) + np.array([0.06, spread * 0.6, 0.0 if reach else 0.02])
        limb(mesh, "skin", [wrist, knuckle, tip], [0.022, 0.017, 0.007], 3)


def head(mesh, neck, reach):
    crown = neck + np.array([0.02, 0.03, 0.14])
    brow = neck + np.array([0.2, 0.02, 0.09])
    snout = neck + np.array([0.31, 0.0, -0.05])
    limb(mesh, "skin", [neck + np.array([-0.04, 0.0, 0.05]), crown, brow, snout], [0.05, 0.11, 0.085, 0.035], 6)
    drop = 0.22 if reach else 0.13
    hinge = neck + np.array([0.06, 0.0, -0.02])
    chin = neck + np.array([0.27, 0.0, -0.1 - drop])
    limb(mesh, "skin", [hinge, chin], [0.045, 0.018], 4)
    for side in (-1.0, 1.0):
        eye = brow + np.array([0.075, side * 0.048, -0.004])
        limb(mesh, "eye", [eye, eye + np.array([0.03, side * 0.004, 0.0])], [0.017, 0.008], 4)
        for step in range(3):
            root = snout + np.array([-0.02 - 0.045 * step, side * (0.022 + 0.008 * step), -0.012])
            limb(mesh, "bone", [root, root + np.array([0.004, 0.0, -0.055 - 0.012 * (step == 0)])], [0.009, 0.005], 3)


def build(part):
    phase = float(part.get("phase", 0.0)) * 2.0 * math.pi
    reach = bool(part.get("reach", False))
    swing = math.sin(phase)
    bob = 0.03 * abs(math.cos(phase))
    mesh = mk.Mesh()
    pelvis = np.array([-0.12, 0.0, 1.04 + bob])
    waist = pelvis + np.array([0.02, 0.01 * swing, 0.22])
    chest = pelvis + np.array([0.13, 0.02 * swing, 0.52])
    hump = pelvis + np.array([0.2, 0.0, 0.74])
    neck = pelvis + np.array([0.52 if reach else 0.46, 0.03 - 0.02 * swing, 0.45 if reach else 0.52])
    limb(mesh, "skin", [pelvis + np.array([0.0, 0.0, -0.06]), waist, chest, hump, neck], [0.11, 0.06, 0.15, 0.1, 0.045], 6)
    for index in range(4):
        height = 0.5 - 0.075 * index
        root = pelvis + np.array([0.06 - 0.02 * index, 0.0, height])
        for side in (-1.0, 1.0):
            flank = root + np.array([0.09, side * (0.2 - 0.015 * index), -0.05])
            front = root + np.array([0.2 - 0.02 * index, side * 0.04, -0.12])
            limb(mesh, "bone", [root, flank, front], [0.018, 0.02, 0.008], 3)
    for index in range(4):
        base = waist + (hump - waist) * (index / 3.0) + np.array([-0.08 - 0.03 * math.sin(index), 0.0, 0.0])
        limb(mesh, "bone", [base, base + np.array([-0.1, 0.0, 0.05])], [0.03, 0.007], 3)
    for side in (-1.0, 1.0):
        lift = max(0.0, side * math.cos(phase))
        leg(mesh, side, pelvis + np.array([0.0, side * 0.12, 0.0]), side * swing, lift)
        drop = 0.0 if side > 0 else 0.07
        shoulder = chest + np.array([0.0, side * 0.34, 0.2 - drop])
        limb(mesh, "skin", [hump, shoulder], [0.06, 0.065])
        arm(mesh, side, shoulder, -side * swing, reach)
    head(mesh, neck, reach)
    return mesh
