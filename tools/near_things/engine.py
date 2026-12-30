import math

import bpy
import numpy as np

from forge import Work, across, channel, corner, flat, unit
from strips import METRES_ROUND, strip

WHEEL = (0.70, 0.36, 0.52)
WHEEL_RADIUS = 0.393
GAUGE = (-0.36, 0.30, 0.98)
STATUS_LAMP = (-0.58, 0.30, 0.98)
FILLER = (-0.55, -0.13, 1.295)
CYLINDER = 0.22
DYNAMO = (-0.32, 0.29)
DRUM = (-0.82, 0.33)
BELT_Y, BELT_HALF = 0.245, 0.028
DRIVE, DRIVEN = (WHEEL[0], WHEEL[2], 0.115), (*DYNAMO, 0.10)
DIAL_HALF = 0.134
CELL = 0.125
HOSE_M = 0.023
FAR_ENOUGH, NEARER, NEAREST = 0, 1, 2
DUST_LIES_ON, OIL_COMES_DOWN_TO_M = 0.35, 0.34
DUSTY, OILY = 1.0, 0.0
X, Y, Z = (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)


def sides(full, level):
    if level == NEAREST:
        return full
    if level == NEARER:
        return 8 if full >= 16 else 6
    return 8 if full >= 20 else 4


def fewer(points, level):
    points = list(points)
    if level == NEAREST or len(points) < 5:
        return points
    return [points[0], *points[1:-1:2], points[-1]]


def facing_up(quads, middle):
    first, second = quads[:, 2] - quads[:, 0], quads[:, 3] - quads[:, 1]
    normals = np.cross(first, second)
    out = np.sign(((quads.mean(axis=1) - middle) * normals).sum(axis=1))
    return float((normals[:, 2] * out).sum() / max(np.linalg.norm(normals, axis=1).sum(), 1e-12))


def zone_of(up, high, spread):
    if up > DUST_LIES_ON:
        return DUSTY - 0.08 * spread
    if up < -DUST_LIES_ON or high < OIL_COMES_DOWN_TO_M:
        return OILY + 0.12 * spread
    return 0.35 + 0.35 * spread


def lid(work, spec, ring, middle):
    if isinstance(spec, str):
        points = np.asarray(ring, float)
        across_it = np.cross(points[len(points) // 3] - points[0], points[2 * len(points) // 3] - points[0])
        across_it *= np.sign((points.mean(axis=0) - middle) @ across_it) / max(np.linalg.norm(across_it), 1e-12)
        zone = zone_of(across_it[2], points[:, 2].mean(), work.shift()) if spec == "cast" else 0.5
        work.cap(spec, ring, work.shift() if spec == "cast" else 0.0, zone)
        return
    cell, half = spec
    ring = np.asarray(ring, float)
    middle = (ring.min(axis=0) + ring.max(axis=0)) / 2
    top, low = strip(work.sheet, "faces")
    scale = CELL / half
    place = tuple(((cell + 0.5) * 2 * CELL - (point[0] - middle[0]) * scale, (top + low) / 2 + (point[2] - middle[2]) * scale) for point in ring)
    work.add(ring, [tuple(range(len(ring)))], [place])


def solid(work, rings, names, lids=(None, None), worn=()):
    rings = np.asarray(rings, float)
    rows, columns = rings.shape[:2]
    gaps = np.linalg.norm(np.roll(rings, -1, axis=1) - rings, axis=2)
    round_it = np.concatenate(([0.0], np.cumsum(gaps[np.argmax(gaps.sum(axis=1))]))) / METRES_ROUND
    steps = np.linalg.norm(np.diff(rings, axis=0), axis=2).mean(axis=1) / METRES_ROUND
    base = work.shift()
    whole = rings.reshape(-1, 3).mean(axis=0)
    faces, places = [], []
    for row in range(rows - 1):
        name = names[row % len(names)]
        top, low = strip(work.sheet, name)
        used = top - low if name == "edge" else min(steps[row], top - low)
        spread = (base * 7 + row * 0.381966) % 1.0
        if name == "cast":
            around = np.stack([rings[row], np.roll(rings[row], -1, axis=0), np.roll(rings[row + 1], -1, axis=0), rings[row + 1]], axis=1)
            spread = zone_of(facing_up(around, whole), around[..., 2].mean(), spread)
        start = low + (top - low - used) * spread
        for column in range(columns):
            after = (column + 1) % columns
            faces.append((row * columns + column, row * columns + after, (row + 1) * columns + after, (row + 1) * columns + column))
            if column in worn:
                edge_top, edge_low = strip(work.sheet, "edge")
                places.append(((base, edge_top), (base, edge_low), (base + steps[row], edge_low), (base + steps[row], edge_top)))
            else:
                left, right = base + round_it[column], base + round_it[column + 1]
                places.append(((left, start), (right, start), (right, start + used), (left, start + used)))
    work.add(rings.reshape(-1, 3), faces, places)
    for spec, ring in ((lids[0], rings[0][::-1]), (lids[1], rings[-1])):
        if spec is not None:
            lid(work, spec, ring, whole)


def turned(work, base, axis, profile, count, names, lids=(None, None)):
    base, axis = np.asarray(base, float), unit(axis)
    side, other = across(axis)
    turn = 2 * math.pi * np.arange(count) / count
    circle = np.cos(turn)[:, None] * side + np.sin(turn)[:, None] * other
    solid(work, [base + axis * high + out * circle for high, out in profile], names, lids)


def block(work, base, size, high, cut, level, axis=Z, name="cast", taper=(1.0, 1.0), front=None):
    base, axis = np.asarray(base, float), np.asarray(axis, float)
    first = np.array(Y if abs(axis[0]) > 0.5 else X)
    second = np.array(Y if abs(axis[2]) > 0.5 else Z)
    a, b = size[0] / 2, size[1] / 2

    def ring(at, across_a, across_b, inset):
        a, b = across_a - inset, across_b - inset
        if level < NEAREST:
            flat_points = [(-a, -b), (a, -b), (a, b), (-a, b)]
        else:
            flat_points = [(cut - a, -b), (a - cut, -b), (a, cut - b), (a, b - cut), (a - cut, b), (cut - a, b), (-a, b - cut), (-a, cut - b)]
        return [base + first * u + second * v + axis * at for u, v in flat_points]

    if level < NEAREST:
        solid(work, [ring(0.0, a, b, 0.0), ring(high, a * taper[0], b * taper[1], 0.0)], (name,), (None, front or name))
        return
    rings = [ring(0.0, a, b, 0.0), ring(high - cut, a * taper[0], b * taper[1], 0.0), ring(high, a * taper[0], b * taper[1], cut)]
    solid(work, rings, (name, "edge"), (None, front or name), worn=(1, 3, 5, 7))


def bolts(work, places, axis, radius, level, name="iron"):
    if level < NEAREST:
        return
    for place in places:
        turned(work, place, axis, ((0.0, radius), (radius * 1.1, radius * 0.9)), 6, (name,), (None, name))


def base(cast, iron, level):
    rail = channel(0.085, 0.07, 0.010) if level > FAR_ENOUGH else flat(0.085, 0.07)
    y = 0.385 if level > FAR_ENOUGH else 0.35
    iron.beam("plate_b", (-0.98, y, 0.0425), (0.98, y, 0.0425), rail, Z)
    iron.beam("plate_b", (0.98, -y, 0.0425), (-0.98, -y, 0.0425), rail, Z)
    block(cast, (0.21, 0.0, 0.072), (0.62, 0.60), 0.028, 0.010, level)
    if level == FAR_ENOUGH:
        return
    for x in (-0.83, 0.02, 0.86):
        iron.beam("plate_a", (x, -0.376, 0.0475), (x, 0.376, 0.0475), flat(0.09, 0.05, 0.006 if level == NEAREST else 0.0), X)
    for x in (-0.74, -0.34):
        iron.beam("plate_a", (x, -0.376, 0.080), (x, 0.376, 0.080), flat(0.07, 0.012), X)
    bolts(cast, [(x, y, 0.084) for x in (-0.93, 0.93) for y in (-0.352, 0.352)], Z, 0.016, level)


CASE = [(-0.23, 0.10), (0.23, 0.10), (0.23, 0.33), (0.215, 0.385), (0.165, 0.44), (0.12, 0.46), (-0.12, 0.46), (-0.165, 0.44), (-0.215, 0.385), (-0.23, 0.33)]
CASE_ENDS = (-0.02, 0.44)


def crankcase(cast, iron, level):
    outline = np.array(CASE if level > FAR_ENOUGH else [CASE[at] for at in (0, 1, 2, 4, 7, 9)])
    middle = np.array((0.0, 0.28))
    left, right = CASE_ENDS

    def ring(x, share):
        return [(x, *(middle + (point - middle) * share)) for point in outline]

    if level == NEAREST:
        solid(cast, [ring(left, 0.945), ring(left + 0.012, 1.0), ring(right - 0.012, 1.0), ring(right, 0.945)], ("edge", "cast", "edge"), ("cast", "cast"))
    else:
        solid(cast, [ring(left, 1.0), ring(right, 1.0)], ("cast",), ("cast", "cast"))
    if level == FAR_ENOUGH:
        return
    turned(cast, (left, 0.0, 0.28), (-1.0, 0.0, 0.0), ((-0.002, 0.15), (0.024, 0.15), (0.030, 0.10), (0.070, 0.08)), sides(20, level), ("cast", "edge", "cast"), (None, "iron"))
    turns = [math.pi / 4 + math.pi / 2 * at for at in range(4)]
    bolts(cast, [(left - 0.026, 0.125 * math.cos(turn), 0.28 + 0.125 * math.sin(turn)) for turn in turns], (-1.0, 0.0, 0.0), 0.012, level)
    block(cast, (0.215, 0.228, 0.225), (0.36, 0.18), 0.018, 0.008, level, Y)
    block(cast, (0.215, 0.244, 0.225), (0.25, 0.12), 0.012, 0.006, level, Y)
    if level < NEAREST:
        return
    block(cast, (0.21, 0.0, 0.098), (0.54, 0.54), 0.024, 0.008, level)
    bolts(cast, [(x, y, 0.121) for x in (-0.04, 0.46) for y in (-0.25, 0.25)], Z, 0.015, level)
    bolts(cast, [(x, 0.245, z) for x in (0.055, 0.215, 0.375) for z in (0.151, 0.299)], Y, 0.010, level)
    plate = [(0.215 + x, y, 0.225 + z) for y in (0.2555, 0.2585) for x, z in ((-0.07, -0.042), (0.07, -0.042), (0.07, 0.042), (-0.07, 0.042))]
    solid(cast, [plate[:4], plate[4:]], ("iron",), (None, (2, 0.0705)))


def cylinder(cast, iron, level):
    if level == FAR_ENOUGH:
        turned(cast, (CYLINDER, 0.0, 0.45), Z, ((0.0, 0.165), (0.52, 0.15)), 8, ("iron",), (None, "cast"))
        return
    turned(cast, (CYLINDER, 0.0, 0.455), Z, ((0.0, 0.17), (0.020, 0.17), (0.026, 0.162), (0.026, 0.121)), sides(24, level), ("cast", "edge", "cast"))
    count, pitch = (7, 0.057) if level == NEAREST else (5, 0.082)
    fins = []
    for fin in range(count):
        z = 0.49 + pitch * fin
        fins += [(z, 0.122), (z + 0.004, 0.183), (z + 0.013, 0.183), (z + 0.019, 0.122)] if level == NEAREST else [(z, 0.122), (z + 0.010, 0.183), (z + 0.024, 0.122)]
    turned(cast, (CYLINDER, 0.0, 0.0), Z, fins, sides(20, level), ("iron", "edge", "iron", "iron") if level == NEAREST else ("iron",))
    head = ((0.0, 0.125), (0.004, 0.162), (0.026, 0.166), (0.052, 0.160), (0.074, 0.130), (0.082, 0.090))
    turned(cast, (CYLINDER, 0.0, 0.885), Z, fewer(head, level), sides(20, level), ("cast", "edge", "cast", "cast", "cast"), (None, "cast"))
    block(cast, (CYLINDER, -0.03, 0.962), (0.14, 0.10), 0.055, 0.012, level)
    if level < NEAREST:
        return
    for x in (0.165, 0.275):
        iron.tube("bar_a", [(x, 0.196, 0.45), (x, 0.165, 0.93)], 0.011, 8, ends=False)
    bolts(cast, [(CYLINDER + 0.108 * a, 0.108 * b, 0.476) for a in (-1, 1) for b in (-1, 1)], Z, 0.013, level)
    bolts(cast, [(CYLINDER + 0.098 * a, 0.098 * b, 0.942) for a in (-1, 1) for b in (-1, 1)], Z, 0.015, level)
    turned(iron, (CYLINDER, 0.06, 0.955), Z, ((0.0, 0.021), (0.036, 0.021), (0.040, 0.013), (0.080, 0.011), (0.086, 0.006)), 12, ("bronze",), (None, "bronze"))
    line = [(-0.21, -0.10, 0.93), (-0.19, -0.09, 0.86), (-0.12, -0.03, 0.80), (-0.04, 0.03, 0.81), (0.0, 0.05, 0.88), (0.02, 0.065, 0.98), (0.08, 0.07, 1.055), (0.16, 0.065, 1.075), (0.22, 0.06, 1.035)]
    cast.tube("copper", line, 0.007, 6, ends=False)


def exhaust(cast, iron, level):
    foot = np.array((0.38, -0.34, 0.0))
    if level > FAR_ENOUGH:
        pipe = [(0.22, -0.10, 0.93), (0.22, -0.21, 0.932), (0.226, -0.268, 0.937), (0.25, -0.308, 0.946), (0.29, -0.332, 0.963), (0.342, -0.34, 0.990), (0.38, -0.34, 1.03)]
        iron.tube("bar_b", fewer(pipe, level), 0.038, sides(10, level), ends=False)
        turned(iron, (0.22, -0.150, 0.93), (0.0, -1.0, 0.0), ((0.0, 0.062), (0.016, 0.062), (0.020, 0.037)), sides(12, level), ("plate_a",))
    muffler = ((0.0, 0.036), (0.020, 0.064), (0.040, 0.080), (0.052, 0.082), (0.200, 0.082), (0.212, 0.080), (0.232, 0.064), (0.252, 0.031))
    if level < NEAREST:
        muffler = ((0.0, 0.036), (0.045, 0.082), (0.205, 0.082), (0.252, 0.031))
    turned(iron, foot + (0.0, 0.0, 1.02), Z, muffler, sides(20, level), ("bar_b", "bar_b", "bar_a", "plate_b", "bar_a", "bar_b", "bar_b"))
    tail = [foot + (x, 0.0, z) for x, z in ((0.0, 1.262), (0.0, 1.355), (0.006, 1.392), (0.024, 1.422), (0.052, 1.442), (0.088, 1.457))]
    iron.tube("bar_b", fewer(tail, level) if level else [tail[0], tail[2], tail[-1]], 0.032, sides(10, level), ends=level < NEAREST)
    if level == NEAREST:
        iron.tube("bar_b", tail[-2:][::-1], 0.0312, 10, ends=False)


def chain_case(cast, level):
    small, great = (0.50, 0.28, 0.105), (WHEEL[0], WHEEL[2], 0.088)
    lean = math.atan2(great[1] - small[1], great[0] - small[0])
    count = 8 if level == NEAREST else 3

    def ring(y, inset):
        points = []
        for (x, z, radius), first in ((great, lean - math.pi / 2), (small, lean + math.pi / 2)):
            for step in range(count):
                turn = first + math.pi * step / (count - 1)
                points.append((x + (radius - inset) * math.cos(turn), y, z + (radius - inset) * math.sin(turn)))
        return points

    if level == NEAREST:
        solid(cast, [ring(-0.05, 0.0), ring(0.032, 0.0), ring(0.040, 0.008)], ("cast", "edge"), ("cast", "cast"))
    else:
        solid(cast, [ring(-0.05, 0.0), ring(0.040, 0.0)], ("cast",), ("cast", "cast"))


def pedestal(cast, iron, level):
    x, _, z = WHEEL
    block(cast, (x, 0.06, 0.080), (0.34, 0.17), 0.40, 0.012, level, taper=(0.42, 0.88))
    turned(cast, (x, 0.385, z), (0.0, -1.0, 0.0), ((0.0, 0.028), (0.24, 0.028)), sides(12, level), ("steel",))
    if level == FAR_ENOUGH:
        return
    chain_case(cast, level)
    housing = ((0.0, 0.070), (0.010, 0.084), (0.060, 0.084), (0.066, 0.076), (0.150, 0.076), (0.160, 0.060))
    turned(cast, (x, 0.020, z), Y, fewer(housing, level), sides(16, level), ("edge", "cast", "edge", "cast", "edge"), (None, "iron"))
    if level < NEAREST:
        return
    bolts(cast, [(x + side * 0.055, 0.075, 0.578) for side in (-1, 1)], Z, 0.012, level)
    turned(iron, (x, 0.050, 0.598), Z, ((0.0, 0.011), (0.022, 0.011), (0.024, 0.022), (0.054, 0.022), (0.062, 0.010)), 10, ("bronze",), (None, "bronze"))


def pulleys(cast, level):
    for (x, z, radius), full in ((DRIVE, 20), (DRIVEN, 16)):
        half = 0.035
        rim = ((0.0, radius - 0.012), (0.004, radius), (half, radius + 0.002), (2 * half - 0.004, radius), (2 * half, radius - 0.012))
        if level < NEAREST:
            rim = ((0.0, radius), (2 * half, radius))
        turned(cast, (x, BELT_Y - half, z), Y, rim, sides(full, level), ("edge", "steel", "steel", "edge"), ("iron", (3, radius)))


def belt(cast, level):
    steps = {NEAREST: 9, NEARER: 5, FAR_ENOUGH: 3}[level]
    drive, driven = np.array(DRIVE[:2]), np.array(DRIVEN[:2])
    away = unit(driven - drive)
    lean = math.atan2(away[1], away[0])
    path = []
    for middle, radius, first in ((driven, DRIVEN[2], lean - math.pi / 2), (drive, DRIVE[2], lean + math.pi / 2)):
        for step in range(steps):
            turn = first + math.pi * step / (steps - 1)
            out = np.array((math.cos(turn), math.sin(turn)))
            path.append((middle + out * (radius + 0.007), out))
        if level == NEAREST:
            strand = path[-1][0]
            other = drive if middle is driven else driven
            reach = DRIVE[2] if middle is driven else DRIVEN[2]
            landing = other + path[-1][1] * (reach + 0.007)
            path.append(((strand + landing) / 2 - (0.0, 0.010), path[-1][1]))
    path.append(path[0])
    rings = []
    for middle, out in path:
        ring = []
        for y, rise in ((-BELT_HALF, 0.004), (BELT_HALF, 0.004), (BELT_HALF, -0.004), (-BELT_HALF, -0.004)):
            x, z = middle + out * rise
            ring.append((x, BELT_Y + y, z))
        rings.append(ring)
    top, low = strip(cast.sheet, "belt")
    lengths = np.concatenate(([0.0], np.cumsum([np.linalg.norm(b[0] - a[0]) for a, b in zip(path, path[1:])])))
    cast.grid(rings, lengths / METRES_ROUND, (top, low, low, top, top), True)


def dynamo(cast, level):
    x, z = DYNAMO
    body = ((0.0, 0.070), (0.012, 0.110), (0.032, 0.132), (0.050, 0.150), (0.055, 0.165), (0.300, 0.165), (0.305, 0.152), (0.332, 0.138), (0.342, 0.120))
    if level < NEAREST:
        body = ((0.0, 0.100), (0.050, 0.165), (0.300, 0.165), (0.342, 0.120))
    names = ("cast", "cast", "cast", "edge", "cast", "edge", "cast", "edge") if level == NEAREST else ("cast",)
    turned(cast, (x, -0.20, z), Y, body, sides(20, level), names, ("cast", (1, 0.122)))
    block(cast, (x, -0.02, 0.080), (0.30, 0.30), 0.070, 0.010, level)
    if level == FAR_ENOUGH:
        return
    turned(cast, (x, 0.140, z), Y, ((0.0, 0.020), (0.075, 0.020)), sides(10, level), ("steel",))
    block(cast, (x, -0.03, 0.440), (0.13, 0.12), 0.062, 0.010, level)
    bolts(cast, [(x + side * 0.045, -0.03, 0.501) for side in (-1, 1)], Z, 0.009, level)
    cast.tube("hose", fewer([(-0.43, 0.225, 0.85), (-0.445, 0.262, 0.72), (-0.44, 0.235, 0.61), (-0.385, 0.09, 0.565), (-0.335, -0.02, 0.50)], level), HOSE_M, 6, ends=False)


def drum(cast, iron, level):
    x, z = DRUM
    turned(cast, (x, 0.1575, z), Y, ((0.0, 0.205), (0.004, 0.215), (0.021, 0.215), (0.025, 0.207)) if level == NEAREST else ((0.0, 0.215), (0.025, 0.215)), sides(20, level), ("edge", "cast", "edge"), ("cast", "cast"))
    turned(cast, (x, -0.1425, z), Y, ((0.0, 0.215), (0.025, 0.215)), 12 if level == NEAREST else 8, ("cast",), ("cast", "cast"))
    coils = ((-0.118, 0.158), (0.158, 0.158))
    if level == NEAREST:
        pitch = 0.276 / 5
        coils = [(-0.118 + pitch * (turn + part), out) for turn in range(5) for part, out in ((0.0, 0.148), (0.5, 0.168))] + [(0.158, 0.148)]
    turned(iron, (x, 0.0, z), Y, coils, 12 if level == NEAREST else 6, ("rope",))
    for y in (-0.185, 0.225):
        block(cast, (x, y, 0.080), (0.19, 0.030), 0.30, 0.007, level, taper=(0.36, 1.0))
    cable = [(-0.93, 0.10, 0.46), (-0.995, 0.12, 0.37), (-1.015, 0.17, 0.22), (-0.995, 0.26, 0.11), (-0.94, 0.34, 0.05), (-0.80, 0.41, 0.022), (-0.62, 0.436, 0.020), (-0.40, 0.448, 0.020)]
    iron.tube("rope", fewer(cable, level), 0.018, sides(8, level) if level == NEAREST else 4)
    if level < NEAREST:
        return
    turned(cast, (x, 0.182, z), Y, ((0.0, 0.060), (0.018, 0.056), (0.026, 0.030)), 12, ("cast", "edge"), (None, "iron"))
    turned(cast, (x, -0.21, z), Y, ((0.0, 0.020), (0.46, 0.020)), 10, ("steel",), ("iron", "iron"))
    cast.tube("hose", [(-0.21, -0.12, 0.96), (-0.115, -0.07, 0.90), (-0.08, 0.02, 0.74), (-0.115, 0.10, 0.59), (-0.075, 0.12, 0.49), (0.0, 0.10, 0.45)], HOSE_M, 6, ends=False)


def tank(cast, iron, level):
    at = (-0.86, -0.13, 1.03)
    shell = ((0.0, 0.080), (0.012, 0.130), (0.034, 0.163), (0.054, 0.175), (0.606, 0.175), (0.626, 0.163), (0.648, 0.130), (0.660, 0.080))
    if level < NEAREST:
        shell = ((0.0, 0.100), (0.044, 0.175), (0.616, 0.175), (0.660, 0.100))
    turned(cast, at, X, shell, sides(20, level), ("cast",), ("cast", "cast"))
    for x in (-0.74, -0.34):
        for y in (-0.22, -0.04):
            leg = corner(0.040, 0.006) if level == NEAREST else flat(0.036, 0.020)
            iron.beam("plate_a", (x, y, 0.080), (x, y, 0.900), leg, X, ends=False)
        if level == FAR_ENOUGH:
            continue
        turned(iron, (x - 0.018, *at[1:]), X, ((0.0, 0.180), (0.036, 0.180)), sides(20, level), ("plate_a",))
        block(cast, (x, at[1], 0.800), (0.06, 0.24), 0.080, 0.008, level)
        iron.beam("plate_a", (x, -0.03, 0.865), (x, 0.25, 0.865), flat(0.035, 0.010), Z)
    foot = 1.195
    up = FILLER[2] - foot
    funnel = ((0.0, 0.036), (0.030, 0.036), (0.036, 0.031), (0.048, 0.034), (up - 0.006, 0.061), (up, 0.0625), (up, 0.0595), (0.054, 0.031), (0.030, 0.028))
    if level < NEAREST:
        funnel = ((0.0, 0.034), (0.045, 0.034), (up, 0.0625), (0.050, 0.029))
    turned(iron, (*FILLER[:2], foot), Z, funnel, sides(20, level), ("bronze",), (None, "bar_b"))
    if level == NEAREST:
        turned(iron, (FILLER[0], -0.225, 1.262), (0.0, -0.94, 0.34), ((0.0, 0.050), (0.008, 0.052), (0.016, 0.044)), 14, ("bronze",), ("bronze", "bronze"))
        iron.beam("bronze", (FILLER[0], -0.170, 1.218), (FILLER[0], -0.236, 1.222), flat(0.022, 0.006), X)


def panel(cast, iron, level):
    block(cast, (-0.45, 0.240, 0.98), (0.60, 0.32), 0.044, 0.012, level, Y)
    gx, gy, gz = GAUGE
    dial = sides(24, level)
    turned(cast, (gx, 0.280, gz), Y, ((0.0, 0.128), (0.022, 0.128)), dial, ("iron",), (None, (0, DIAL_HALF)))
    for x in (-0.72, -0.18):
        iron.beam("plate_a", (x, 0.262, 0.080), (x, 0.262, 0.83), corner(0.040, 0.006) if level == NEAREST else flat(0.040, 0.020), X, ends=False)
    if level == FAR_ENOUGH:
        return
    bezel = ((0.0, 0.151), (0.018, 0.150), (0.029, 0.142), (0.029, 0.133), (0.019, 0.1275))
    turned(iron, (gx, 0.283, gz), Y, fewer(bezel, level), dial, ("bronze",))
    if level < NEAREST:
        return
    lx, ly, lz = STATUS_LAMP
    turned(iron, (lx, 0.283, lz), Y, ((0.0, 0.043), (0.010, 0.043), (0.017, 0.036), (0.013, 0.027)), 16, ("bronze",), (None, "bar_b"))
    bolts(cast, [(x, 0.283, z) for x in (-0.725, -0.175) for z in (0.845, 1.115)], Y, 0.011, level, "steel")
    block(cast, (-0.688, 0.283, 0.98), (0.052, 0.090), 0.018, 0.006, level, Y, name="iron")
    cast.tube("steel", [(-0.688, 0.298, 0.976), (-0.688, 0.338, 1.002)], (0.008, 0.006), 8)


def body(level=NEAREST):
    cast, iron = Work("near_engine"), Work("near_iron")
    base(cast, iron, level)
    crankcase(cast, iron, level)
    cylinder(cast, iron, level)
    exhaust(cast, iron, level)
    pedestal(cast, iron, level)
    pulleys(cast, level)
    belt(cast, level)
    dynamo(cast, level)
    drum(cast, iron, level)
    tank(cast, iron, level)
    panel(cast, iron, level)
    return cast, iron


def flywheel(level=NEAREST):
    cast, iron = Work("near_engine"), Work("near_iron")
    out = WHEEL_RADIUS
    if level == NEAREST:
        rim = ((-0.036, out), (-0.048, out - 0.020), (-0.048, 0.316), (-0.036, 0.304), (0.036, 0.304), (0.048, 0.316), (0.048, out - 0.020), (0.036, out), (-0.036, out))
        names = ("steel", "cast", "edge", "cast", "edge", "cast", "steel", "steel")
    else:
        rim = ((-0.048, out), (-0.048, 0.306), (0.048, 0.306), (0.048, out), (-0.048, out))
        names = ("cast", "cast", "cast", "steel")
    turned(cast, (0.0, 0.0, 0.0), Y, rim, 36 if level == NEAREST else 16, names)
    for index in range(5):
        turn = 2 * math.pi * index / 5
        path = []
        for reach, swing in ((0.055, 0.0), (0.120, 0.11), (0.190, 0.15), (0.255, 0.10), (0.314, 0.0)):
            path.append((reach * math.sin(turn + swing), 0.0, reach * math.cos(turn + swing)))
        if level == NEAREST:
            cast.tube("cast", path, (0.030, 0.024, 0.021, 0.021, 0.027), 6, ends=False)
        else:
            cast.tube("cast", path[::2], 0.024, 3, ends=False)
    if level < NEAREST:
        turned(cast, (0.0, -0.055, 0.0), Y, ((0.0, 0.070), (0.130, 0.060)), 8, ("cast",), ("cast", "iron"))
        return (cast,)
    turned(cast, (0.0, -0.055, 0.0), Y, ((0.0, 0.062), (0.007, 0.072), (0.103, 0.072), (0.110, 0.062)), 16, ("edge", "cast", "edge"), ("iron", "iron"))
    turned(iron, (0.0, 0.053, 0.0), Y, ((0.0, 0.036), (0.018, 0.036), (0.026, 0.026)), 12, ("bronze",), (None, "bronze"))
    block(cast, (0.0, -0.040, 0.292), (0.17, 0.044), 0.080, 0.009, level, Y)
    return cast, iron


def needle():
    work = Work("near_engine")
    outline = [(-0.007, -0.034), (0.007, -0.034), (0.006, 0.0), (0.0018, 0.104), (-0.0018, 0.104), (-0.006, 0.0)]
    solid(work, [[(x, y, z) for x, z in outline] for y in (0.012, 0.016)], ("belt",), ("belt", "belt"))
    turned(work, (0.0, 0.012, 0.0), Y, ((0.0, 0.017), (0.009, 0.017), (0.014, 0.011)), 14, ("steel",), (None, "steel"))
    return work


def softened(item):
    bpy.context.view_layer.objects.active = item
    modifier = item.modifiers.new("soft", "WEIGHTED_NORMAL")
    modifier.keep_sharp = True
    bpy.ops.object.modifier_apply(modifier=modifier.name)
    return item


def items(works, sharp=50.0):
    return [softened(work.item(work.sheet, sharp)) for work in works]
