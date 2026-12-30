import math
import random

import numpy as np

from forge import Work, flat, unit
from strips import strip

SHEET = "near_wagon"
LONG, WIDE, LOW, HIGH = 0.75, 0.40, 0.27, 0.80
WHEEL, FLANGE = 0.105, 0.128
TILT = (math.radians(-7), math.radians(-13))
DROP = np.array((0.0, 0.0, -0.03))
GREATEST = (0, 1, 3)
NARROW = 0.08


def leaning(points):
    a, b = TILT
    about_x = np.array(((1, 0, 0), (0, math.cos(a), -math.sin(a)), (0, math.sin(a), math.cos(a))))
    about_y = np.array(((math.cos(b), 0, math.sin(b)), (0, 1, 0), (-math.sin(b), 0, math.cos(b))))
    return np.asarray(points, float) @ (about_x @ about_y).T + DROP


def torn(rng, lanes, high, fine):
    deep = rng.uniform(0.11, 0.17) if high > NARROW else rng.uniform(0.035, 0.06)
    deep *= 1.0 if fine else FAR_TORN
    return [deep] * (lanes + 1), [0.0] * (lanes + 1)


def worn_away(rng, lanes, fine):
    ends = [rng.uniform(0.0, 0.003) for _ in range(lanes + 1)]
    if fine and lanes > 2:
        ends[0] += rng.uniform(0.002, 0.011)
        ends[-1] += rng.uniform(0.002, 0.011)
    return ends, [rng.uniform(-0.002, 0.002) if fine else 0.0 for _ in range(lanes + 1)]


def tapering(work, rings, reach, ends_flat, place_of, base):
    sides = len(rings[0])
    raw_top, raw_low = strip(SHEET, "raw")
    points = np.concatenate(rings)
    faces, places = [], []
    for row, (near, far) in enumerate(zip(reach, reach[1:])):
        for side in range(sides):
            after = (side + 1) % sides
            quad = (row * sides + side, row * sides + after, (row + 1) * sides + after, (row + 1) * sides + side)
            faces.append(quad)
            if place_of and side in (0, 2):
                places.append(tuple(place_of(points[at], side == 2) for at in quad))
            else:
                left = base + 0.045 * side
                down = [raw_top + (raw_low - raw_top) * at / reach[-1] for at in (near, far)]
                places.append(((left, down[0]), (left + 0.045, down[0]), (left + 0.045, down[1]), (left, down[1])))
    if ends_flat:
        faces.append(tuple(range(len(points) - sides, len(points))))
        places.append(tuple((base + 0.02 * (corner in (1, 2)), raw_top if corner < 2 else raw_low) for corner in range(sides)))
    work.add(points, faces, places)


UNEVEN = 2.4
STUB_OR_SPEAR = (0.22, 0.3, 0.45, 1.0, 1.3)
FAR_TORN = 0.6


def splintered(work, rng, root, along, up, out, high, thick, deep, place_of):
    teeth = 5 if high > NARROW else 2
    own = random.Random(round(float(np.abs(root) @ (1e5, 1e3, 1e1))))
    cuts = np.cumsum([0.0] + [rng.uniform(0.5, 1.6) ** UNEVEN for _ in range(teeth)])
    cuts = (cuts / cuts[-1] - 0.5) * high
    longest = rng.randrange(teeth)
    for tooth, (low, top) in enumerate(zip(cuts, cuts[1:])):
        long = deep * (rng.uniform(0.85, 1.0) if tooth == longest else min(rng.uniform(0.16, 0.7) * own.choice(STUB_OR_SPEAR), 0.92))
        kept = 0.98 if tooth == longest else own.uniform(0.45, 0.98)
        wide, middle = (top - low) * kept, (low + top) / 2 + (top - low) * (1.0 - kept) * own.uniform(-0.5, 0.5)
        aside, lean = rng.uniform(-0.3, 0.3) * wide * own.uniform(1.0, 2.2), rng.uniform(-0.28, 0.28) * thick * own.uniform(1.0, 2.6)
        slim, flat_tip = rng.uniform(0.04, 0.16) * own.uniform(0.3, 1.0), rng.uniform(0.05, 0.2)
        shares = (0.0, rng.uniform(0.45, 0.65), 1.0) if tooth == longest else (0.0, 1.0)
        rings = []
        for share in shares:
            half_wide = wide / 2 * (1.0 - (1.0 - slim) * share**0.85)
            half_thick = 0.96 * thick / 2 * (1.0 - (1.0 - flat_tip) * share)
            centre = root + along * long * share + up * (middle + aside * share) + out * lean * share
            rings.append(np.array([centre + up * a * half_wide + out * b * half_thick for a, b in ((-1, 1), (1, 1), (1, -1), (-1, -1))]))
        tapering(work, rings, [long * share for share in shares], True, place_of, work.shift())
    for _ in range(4 if high > NARROW else 1):
        long, round_m = deep * rng.uniform(0.4, 0.95) * own.uniform(0.9, 1.7), rng.uniform(0.0022, 0.0055) * own.uniform(0.45, 0.9)
        start = root + up * rng.uniform(-0.45, 0.45) * high + out * rng.uniform(-0.4, 0.4) * thick
        bent = up * rng.uniform(-0.12, 0.12) * long + out * rng.uniform(-0.16, 0.16) * long
        turn = rng.uniform(0.0, 2.0 * math.pi)
        rings = []
        for share, size in ((0.0, 1.0), (0.55, 0.75), (1.0, 0.12)):
            centre = start + along * long * share + bent * share**2
            rings.append(np.array([centre + round_m * size * (math.cos(turn + t) * up + math.sin(turn + t) * out) for t in (0.0, 2.1, 4.2)]))
        tapering(work, rings, [0.0, long * 0.55, long], False, None, work.shift())


def plank(work, rng, start, end, high, thick, up, face="plank_a", broken=(False, False), fine=True):
    start, end = np.asarray(start, float), np.asarray(end, float)
    along = unit(end - start)
    up = unit(np.asarray(up, float) - along * (np.asarray(up, float) @ along))
    out = np.cross(along, up)
    length = np.linalg.norm(end - start)
    lanes = (3 if any(broken) else 5) if fine and high > NARROW else 2
    stations = 3 if fine else 1
    bow = rng.uniform(-0.006, 0.006)
    cuts = [torn(rng, lanes, high, fine) if is_broken else worn_away(rng, lanes, fine) for is_broken in broken]
    top, low = strip(SHEET, face)
    side_top, side_low = strip(SHEET, "edge")
    base = work.shift()
    chip = 0.004 if fine else 0.0
    front, back = [], []
    for step in range(stations + 1):
        share = step / stations
        for lane in range(lanes + 1):
            begin, finish = cuts[0][0][lane], length - cuts[1][0][lane]
            at = begin + (finish - begin) * share
            behind = at + (cuts[0][1][lane] if step == 0 else -cuts[1][1][lane] if step == stations else 0.0)
            across = (lane / lanes - 0.5) * high
            edge = lane in (0, lanes)
            wave = bow * math.sin(math.pi * at / length) + (rng.uniform(-0.0015, 0.0015) if fine else 0.0)
            inset = chip if edge else 0.0
            wane = rng.uniform(0.0, 0.004) * (1 if lane == 0 else -1) if edge and fine else 0.0
            point = start + along * at + up * (across + wane)
            front.append((point + out * (thick / 2 + wave - inset), at, lane))
            back.append((point + along * (behind - at) + out * (-thick / 2 + wave + inset), behind, lane))
    index = lambda step, lane: step * (lanes + 1) + lane
    count = len(front)
    points = [point for point, _, _ in front + back]
    faces, places = [], []
    place = lambda entry: (base + entry[1], low + (top - low) * entry[2] / lanes)
    for step in range(stations):
        for lane in range(lanes):
            quad = (index(step, lane), index(step + 1, lane), index(step + 1, lane + 1), index(step, lane + 1))
            faces.append(quad)
            places.append(tuple(place(front[at]) for at in quad))
            faces.append(tuple(at + count for at in quad[::-1]))
            places.append(tuple((place(back[at])[0] + 0.37, place(back[at])[1]) for at in quad[::-1]))
        for lane in (0, lanes):
            quad = (index(step, lane), index(step + 1, lane), index(step + 1, lane) + count, index(step, lane) + count)
            faces.append(quad)
            places.append(((base + front[quad[0]][1], side_top), (base + front[quad[1]][1], side_top), (base + front[quad[1]][1], side_low), (base + front[quad[0]][1], side_low)))
    for step, is_broken in zip((0, stations), broken):
        end_top, end_low = strip(SHEET, "raw" if is_broken else "end")
        end_low = max(end_low, end_top - thick)
        for lane in range(lanes):
            quad = (index(step, lane), index(step, lane + 1), index(step, lane + 1) + count, index(step, lane) + count)
            faces.append(quad)
            left, right = lane / lanes * high + base, (lane + 1) / lanes * high + base
            places.append(((left, end_top), (right, end_top), (right, end_low), (left, end_low)))
    work.add(points, faces, places)
    if not fine:
        return
    for at_end, (deep, is_broken) in enumerate(zip((cuts[0][0][0], cuts[1][0][0]), broken)):
        if is_broken:
            way = along if at_end else -along
            root = (end if at_end else start) - way * deep

            def place_of(point, behind):
                at, across = (point - start) @ along, (point - start) @ up / high + 0.5
                return base + at + (0.37 if behind else 0.0), low + (top - low) * across

            splintered(work, rng, root, way, up, out, high, thick, deep, place_of)


def wheel(work, middle, axis, fine=True):
    middle, axis = np.asarray(middle, float), unit(axis)
    helper = np.array((0.0, 0.0, 1.0)) if abs(axis[2]) < 0.9 else np.array((1.0, 0.0, 0.0))
    side = unit(np.cross(helper, axis))
    other = np.cross(axis, side)
    sides = 24 if fine else 12
    round_at = lambda out, high: [middle + axis * high + out * (math.cos(t) * side + math.sin(t) * other) for t in 2 * np.pi * np.arange(sides) / sides]
    top, low = strip(SHEET, "wheel")
    centre_v = (top + low) / 2
    centre_u = (0.5 + int(work.shift() * 4)) / 4
    flat_place = lambda out, step: (centre_u + out * 0.92 * math.cos(2 * math.pi * step / sides), centre_v + out * 0.92 * math.sin(2 * math.pi * step / sides))

    def rings(levels, rim=False):
        points = np.concatenate([round_at(out, high) for out, high in levels])
        faces, places = [], []
        tread_top, tread_low = strip(SHEET, "tread")
        for row in range(len(levels) - 1):
            for step in range(sides):
                after = (step + 1) % sides
                faces.append((row * sides + step, row * sides + after, (row + 1) * sides + after, (row + 1) * sides + step))
                if rim:
                    v = [tread_top + (tread_low - tread_top) * at / (len(levels) - 1) for at in (row, row + 1)]
                    around = 2 * math.pi * WHEEL / sides
                    places.append(((step * around, v[0]), ((step + 1) * around, v[0]), ((step + 1) * around, v[1]), (step * around, v[1])))
                else:
                    places.append((flat_place(levels[row][0], step), flat_place(levels[row][0], step + 1), flat_place(levels[row + 1][0], step + 1), flat_place(levels[row + 1][0], step)))
        work.add(points, faces, places)

    half = 0.026
    rings(((WHEEL - 0.004, half), (WHEEL, half - 0.004), (WHEEL + 0.002, -half + 0.014), (FLANGE - 0.003, -half + 0.008), (FLANGE, -half + 0.003), (FLANGE - 0.004, -half)), rim=True)
    for sign, outer in ((1.0, WHEEL - 0.004), (-1.0, FLANGE - 0.004)):
        rings(((outer, sign * half), (WHEEL - 0.02, sign * half), (WHEEL - 0.024, sign * (half - 0.012)), (0.046, sign * 0.007), (0.040, sign * (half + 0.004)), (0.036, sign * (half + 0.009)), (0.021, sign * (half + 0.009)), (0.0005, sign * (half + 0.006)))[: 8 if fine else 5])
        if fine:
            for spoke in range(5):
                turn = 2 * math.pi * spoke / 5 + 0.3
                out = math.cos(turn) * side + math.sin(turn) * other
                inner, outer_end = middle + out * 0.038 + axis * sign * 0.016, middle + out * (WHEEL - 0.02) + axis * sign * 0.017
                work.beam("band", inner, outer_end, flat(0.016, 0.016, 0.004), np.cross(axis, out), ends=False)
            work.rivets("band", [middle + axis * sign * (half + 0.008) + 0.029 * (math.cos(t) * side + math.sin(t) * other) for t in 2 * np.pi * np.arange(4) / 4], axis * sign, 0.005, 0.005, 5)


def strap(work, points, wide, side, fine=True):
    for start, end in zip(points, points[1:]):
        work.beam("band", start, end, flat(wide, 0.007, 0.0015 if fine else 0.0), side)


def wreck(fine=True):
    rng = random.Random(5)
    work = Work(SHEET)
    boards = Work(SHEET)
    lean = lambda *points: [leaning(point) for point in points]
    upright = leaning((0, 0, 1)) - leaning((0, 0, 0))
    level = leaning((0, 1, 0)) - leaning((0, 0, 0))
    ahead = leaning((1, 0, 0)) - leaning((0, 0, 0))
    faces = ("plank_a", "plank_b", "plank_c")
    floor_wide = 2 * (WIDE - 0.02)
    for lane in range(5):
        y = -WIDE + 0.02 + floor_wide * (lane + 0.5) / 5
        plank(boards, rng, *lean((-LONG + 0.02, y, LOW + 0.02), (LONG - 0.02, y, LOW + 0.02)), floor_wide / 5 - 0.005, 0.035, level, faces[lane % 3], (lane in (1, 3), False), fine)
    for index, z in enumerate((0.36, 0.535, 0.71)):
        plank(boards, rng, *lean((LONG - 0.04, -WIDE + 0.02, z), (LONG - 0.04, WIDE - 0.02, z)), 0.168, 0.035, upright, faces[index], fine=fine)
        end = LONG - 0.05 if index < 2 else -0.05
        plank(boards, rng, *lean((-LONG, -WIDE + 0.02, z), (end, -WIDE + 0.02, z)), 0.168, 0.035, upright, faces[(index + 1) % 3], (False, index == 2), fine)
    plank(boards, rng, *lean((-LONG, WIDE - 0.02, 0.36), (LONG - 0.05, WIDE - 0.02, 0.36)), 0.168, 0.035, upright, "plank_b", (True, False), fine)
    plank(boards, rng, *lean((0.0, WIDE - 0.02, 0.535), (LONG - 0.02, WIDE - 0.02, 0.535)), 0.168, 0.035, upright, "plank_c", (True, False), fine)
    plank(boards, rng, *lean((-LONG + 0.04, -WIDE + 0.02, 0.36), (-LONG + 0.04, 0.12, 0.35)), 0.168, 0.035, upright, "plank_a", (False, True), fine)
    for e in (-0.2, 0.2):
        plank(boards, rng, *lean((-LONG + 0.03, e, LOW - 0.032), (LONG - 0.03, e, LOW - 0.032)), 0.062, 0.09, upright, "plank_b", fine=fine)
    for x, e, top in ((LONG - 0.08, -WIDE, HIGH + 0.02), (-LONG + 0.08, -WIDE, HIGH - 0.08), (LONG - 0.08, WIDE, HIGH), (-LONG + 0.08, WIDE, 0.5), (0.0, -WIDE, HIGH - 0.10), (0.02, WIDE, 0.63)):
        out = np.sign(e)
        y = e + out * 0.003
        start, end = lean((x, y, LOW - 0.03), (x, y, top - 0.01))
        work.beam("band", start, end, flat(0.055, 0.008, 0.002 if fine else 0.0), ahead)
        turn = lean((x, y, LOW - 0.03), (x, e - out * 0.16, LOW - 0.034))
        work.beam("band", *turn, flat(0.055, 0.008, 0.002 if fine else 0.0), ahead)
        if fine:
            heads = [leaning((x + s, y + out * 0.004, z)) for z in (0.33, 0.39, 0.50, 0.57, 0.68, 0.74) for s in (-0.012,) if z < top - 0.03]
            work.rivets("band", heads, level * out, 0.0105, 0.008)
    for z in (0.45, 0.80 - 0.012):
        run = lean((LONG - 0.018, -WIDE + 0.0, z), (LONG - 0.018, WIDE, z))
        work.beam("band", *run, flat(0.05, 0.007, 0.0015 if fine else 0.0), upright)
        for e in (-WIDE, WIDE) if z < 0.6 else (-WIDE,):
            out = np.sign(e)
            back = lean((LONG - 0.018, e + out * 0.002, z), (LONG - 0.30, e + out * 0.002, z))
            work.beam("band", *back, flat(0.05, 0.007, 0.0015 if fine else 0.0), upright)
            if fine:
                work.rivets("band", [leaning((LONG - at, e + out * 0.005, z)) for at in (0.14, 0.27)], level * out, 0.0105, 0.008)
        if fine:
            work.rivets("band", [leaning((LONG - 0.0145, y, z)) for y in (-0.3, -0.1, 0.1, 0.3)], ahead, 0.0105, 0.008)
    work.ring("band", leaning((LONG + 0.03, 0.0, LOW - 0.03)), level, 0.042, 0.010, 16 if fine else 8, 8 if fine else 4)
    work.tube("band", lean((LONG - 0.12, 0.0, LOW - 0.03), (LONG - 0.02, 0.0, LOW - 0.03)), 0.014, 8 if fine else 5)
    axle = lean((0.4, -0.365, 0.215), (0.4, 0.365, 0.215))
    work.tube("band", axle, 0.022, 12 if fine else 6)
    for e in (-0.2, 0.2):
        work.beam("band", *lean((0.33, e, 0.225), (0.47, e, 0.225)), flat(0.06, 0.05, 0.01 if fine else 0.0), upright)
    for e in (-0.3, 0.3):
        wheel(work, leaning((0.4, e, 0.215)), level * np.sign(e), fine)
    wheel(work, (-1.0, 0.5, 0.118), (0.25, 1.0, 0.45), fine)
    wheel(work, (-0.55, -0.72, 0.045), (0.1, 0.12, 1.0), fine)
    work.tube("band", [(-0.98, 0.48, 0.1), (-0.62, 0.78, 0.04)], 0.022, 12 if fine else 6)
    plank(boards, rng, (-0.7, 0.62, 0.045), (0.45, 0.98, 0.03), 0.168, 0.035, (-0.3, 0.95, 0.03), "plank_c", (True, True), fine)
    plank(boards, rng, (-0.95, -0.1, 0.035), (-1.19, 0.86, 0.06), 0.16, 0.035, (0.95, 0.3, 0.1), "plank_a", (True, False), fine)
    if fine:
        for x, y, turn in ((-0.5, -0.45, 0.4), (-1.15, -0.4, 2.0), (0.1, 0.75, 1.1)):
            way = np.array((math.cos(turn), math.sin(turn), 0.03))
            plank(boards, rng, np.array((x, y, 0.018)), np.array((x, y, 0.018)) + way * rng.uniform(0.18, 0.32), 0.05, 0.02, np.cross((0, 0, 1), way), "plank_b", (True, True), fine)
    return work, boards, coal(rng, fine), dust(rng, fine)


def coal(rng, fine):
    heap = Work("coal")
    great = ((-0.86, 0.12, 0.26), (-0.72, -0.2, 0.3), (-1.05, -0.22, 0.22), (-0.6, 0.18, 0.25), (-0.35, 0.1, 0.24), (-1.18, 0.15, 0.17), (-0.95, -0.55, 0.18))
    small = []
    for _ in range(42 if fine else 12):
        away, turn = rng.uniform(0.0, 1.0) ** 0.7, rng.uniform(-math.pi, math.pi)
        small.append((-0.85 + 0.42 * away * math.cos(turn), -0.03 + 0.62 * away * math.sin(turn), 0.13 * (1.15 - away) * rng.uniform(0.35, 1.0)))
    for _ in range(10 if fine else 5):
        small.append((rng.uniform(-0.62, 0.05), rng.uniform(-0.3, 0.3), rng.uniform(0.05, 0.12)))
    for crumb in range(12 if fine else 0):
        turn = 2 * math.pi * (crumb + rng.uniform(0.0, 0.8)) / 12
        small.append((-0.9 + 0.3 * math.cos(turn), -0.05 + 0.5 * math.sin(turn), rng.uniform(0.025, 0.06)))

    def lies(x, y):
        inside = x > -0.66 and abs(y) < WIDE - 0.05
        return leaning((x, y, LOW + 0.04))[2] if inside else 0.0

    for index, (x, y, size) in enumerate(great):
        heap.lump(rng, (x, y, lies(x, y) + size * 0.22), size, (3 if index in GREATEST else 2) if fine else 1)
    for x, y, size in small:
        heap.lump(rng, (x, y, lies(x, y) + size * 0.22), size)
    return heap


def dust(rng, fine):
    ground = Work("culm")
    ground.spill(rng, (-0.9, -0.05, 0.0), 0.36, 0.6, 0.03, 26 if fine else 7)
    return ground
