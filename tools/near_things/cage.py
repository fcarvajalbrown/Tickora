import math
import random

import numpy as np

from forge import Work, channel, corner, flat
from strips import strip

FRONT, BACK, SIDE = 1.20, -1.28, 1.31
MIDDLE = (FRONT + BACK) / 2
HALF = 0.045
SHEET = "near_iron"
GATE_BENT = {1: 0.012, 4: -0.034, 7: 0.022, 9: -0.01}
SNAPPED, FLAT_ONE, COLLAR_LOST = 8, 2, (6, 1.12)
BENT = {("side", 1, 5): 0.02, ("side", -1, 2): -0.016, ("back", 0, 4): 0.018, ("back", 0, 7): -0.012}


def bar(work, start, end, radius, fine, bent=0.0, along=(1.0, 0.0, 0.0), name="bar_a", ends=False):
    start, end = np.asarray(start, float), np.asarray(end, float)
    path = [start, end]
    if bent and fine:
        path = [start + (end - start) * share + np.asarray(along) * bent * math.sin(math.pi * share) for share in (0.0, 0.25, 0.5, 0.75, 1.0)]
    work.tube(name, path, radius, 10 if fine else 5, ends=ends)


def cage(fine=True):
    work = Work(SHEET)
    corners = [(x, y) for x in (BACK, FRONT) for y in (-SIDE, SIDE)]
    for x, y in corners:
        inward = np.array((1.0 if x < 0 else -1.0, 1.0 if y < 0 else -1.0))
        at = np.array((x, y)) - inward * HALF
        name = "painted_a" if (x < 0) == (y < 0) else "painted_b"
        first = (inward[0], 0.0, 0.0)
        profile = corner(0.09, 0.01)
        if inward[0] * inward[1] < 0:
            profile = {"points": [(a, -b) for a, b in profile["points"]], "faces": profile["faces"]}
        work.beam(name, (*at, 0.03), (*at, 2.13), profile, first)
        work.beam("plate_a", (x, y, 0.026), (x, y, 0.040), flat(0.15, 0.15, 0.012 if fine else 0.0), (1, 0, 0))
        if fine:
            work.rivets("bar_b", [(x - inward[0] * a, y - inward[1] * b, 0.040) for a, b in ((0.058, -0.04), (-0.04, 0.058))], (0, 0, 1), 0.012, 0.012)
            for axis in (0, 1):
                out = np.zeros(3)
                out[axis] = -inward[axis]
                along = np.zeros(3)
                along[1 - axis] = inward[1 - axis]
                base = np.array((*at, 0.0))
                work.rivets("plate_a", [base + along * 0.045 + (0, 0, z) for z in (0.20, 1.05, 1.99, 2.07)], out, 0.011)
                plate = [base + out * 0.001 + along * u + (0, 0, z) for u, z in ((0.0, 2.05), (0.0, 1.86), (0.05, 1.86), (0.24, 2.05))]
                gusset(work, plate, out)
                work.rivets("plate_a", [base + out * 0.007 + along * u + (0, 0, z) for u, z in ((0.045, 1.90), (0.18, 2.03))], out, 0.011)
    for y in (-SIDE, SIDE):
        out = np.sign(y)
        rails(work, (BACK + HALF, y, 0.0), (FRONT - HALF, y, 0.0), out * np.array((0.0, 1.0, 0.0)), fine, 0.07)
        for i in range(1, 9):
            x = BACK + (FRONT - BACK) * i / 9
            bar(work, (x, y, 0.21), (x, y, 2.06), 0.014, fine, BENT.get(("side", out, i), 0.0), name="bar_a" if i % 2 else "bar_b")
    rails(work, (BACK, -SIDE + HALF, 0.0), (BACK, SIDE - HALF, 0.0), np.array((-1.0, 0.0, 0.0)), fine, 0.07)
    for i in range(1, 10):
        y = -SIDE + 2 * SIDE * i / 10
        bar(work, (BACK, y, 0.21), (BACK, y, 2.04), 0.014, fine, BENT.get(("back", 0, i), 0.0), (0.0, 1.0, 0.0), "bar_a" if i % 2 else "bar_b")
    beam_over(work, (FRONT, -SIDE + HALF, 2.075), (FRONT, SIDE - HALF, 2.075), (1.0, 0.0, 0.0), 0.11, 0.07, fine)
    crown(work, fine)
    shutters(work, fine)
    return work


def gusset(work, plate, out):
    top, low = strip(SHEET, "plate_b")
    lifted = [point + out * 0.006 for point in plate]
    middle = np.mean(plate, axis=0)
    side = np.cross(out, (0.0, 0.0, 1.0))
    place = lambda point: (0.3 + (point - middle) @ side, (top + low) / 2 + (point[2] - middle[2]) * 0.9)
    places = [tuple(place(point) for point in lifted)]
    faces = [tuple(range(4, 8))]
    for index in range(4):
        after = (index + 1) % 4
        faces.append((index, after, after + 4, index + 4))
        places.append(((0.1, top), (0.2, top), (0.2, top - 0.008), (0.1, top - 0.008)))
    work.add(plate + lifted, faces, places)


def beam_over(work, start, end, out, high, deep, fine):
    start, end, out = (np.asarray(v, float) for v in (start, end, out))
    if fine:
        work.beam("painted_b", start + out * deep / 2, end + out * deep / 2, turned(channel(high, deep, 0.011), start, end, out), (0.0, 0.0, 1.0))
        for share in (0.03, 0.97, 0.36, 0.66):
            middle = start + (end - start) * share + out * deep / 2
            work.rivets("plate_a", [middle + (0, 0, 0.028), middle - (0, 0, 0.028)], out, 0.012)
    else:
        work.beam("painted_b", start, end, flat(high, deep), (0.0, 0.0, 1.0))


def turned(profile, start, end, out):
    along = (end - start) / np.linalg.norm(end - start)
    other = np.cross(along, (0.0, 0.0, 1.0))
    sign = -1.0 if other @ out > 0 else 1.0
    return {"points": [(a, b * sign) for a, b in profile["points"]], "faces": profile["faces"]}


def rails(work, start, end, out, fine, deep):
    start, end = np.asarray(start, float), np.asarray(end, float)
    up = np.array((0.0, 0.0, 1.0))
    cut = 0.003 if fine else 0.0
    beam_over(work, start + up * 2.085, end + up * 2.085, out, 0.1, deep, fine)
    work.beam("plate_a", start + up * 1.05, end + up * 1.05, flat(0.06, 0.032, cut), up)
    work.beam("plate_b", start + up * 0.14, end + up * 0.14, flat(0.22, 0.02, cut), up)
    if fine:
        for share in (0.02, 0.26, 0.5, 0.74, 0.98):
            middle = start + (end - start) * share + out * 0.01
            work.rivets("plate_a", [middle + up * 0.22, middle + up * 0.06], out, 0.011)
        work.beam("plate_a", start + up * 0.245 + out * 0.006, end + up * 0.245 + out * 0.006, flat(0.03, 0.03, cut), up)


def crown(work, fine):
    sides = 16 if fine else 8
    for x in (BACK + 0.03, FRONT - 0.03):
        for y in (-SIDE + 0.03, SIDE - 0.03):
            sign = np.array((np.sign(x), np.sign(y), 0.0))
            work.tube("bar_b", [(x, y, 2.12), sign * 0.05 + (0, 0, 1.99)], 0.02, 8 if fine else 5, ends=False)
            if fine:
                there = np.array((x, y, 2.12)) * 0.12 + (sign * 0.05 + (0, 0, 1.99)) * 0.88
                here = np.array((x, y, 2.12)) * 0.3 + (sign * 0.05 + (0, 0, 1.99)) * 0.7
                work.tube("plate_a", [here, there], 0.031, 6)
    work.lathe("plate_a", (0.0, 0.0, 1.93), (0, 0, 1), ((0.0, 0.001), (0.0, 0.10), (0.008, 0.11), (0.062, 0.11), (0.07, 0.10), (0.08, 0.05), (0.08, 0.001)), sides)
    if fine:
        ring = [(0.08 * math.cos(t), 0.08 * math.sin(t), 1.93) for t in 2 * np.pi * np.arange(6) / 6]
        work.rivets("bar_b", ring, (0, 0, -1), 0.013, 0.014)
    work.ring("bar_b", (0.0, 0.0, 2.10), (1, 0, 0), 0.12, 0.027, 20 if fine else 10, 8 if fine else 5)
    work.lathe("plate_a", (0.0, 0.0, 2.205), (0, 0, 1), ((0.0, 0.001), (0.0, 0.055), (0.006, 0.062), (0.04, 0.058), (0.10, 0.042), (0.10, 0.001)), sides)
    work.tube("rope", [(0.0, 0.0, 2.28), (0.0, 0.0, 2.60)], 0.034, 12 if fine else 6)
    if fine:
        for z in (2.36, 2.44):
            work.ring("bar_a", (0.0, 0.0, z), (0, 0, 1), 0.036, 0.007, 12, 5)


def gate_bars(work, x, side, fine):
    rng = random.Random(11)
    for index in range(11):
        y = -side + 0.05 + (2 * side - 0.1) * index / 10
        name = ("bar_b", "bar_a", "bar_b", "bar_b", "bar_a")[index % 5]
        foot, top = 0.06 + rng.uniform(0.0, 0.025), 1.26 - rng.uniform(0.0, 0.05)
        leans, round_m = rng.uniform(-0.012, 0.012), 0.013 * rng.uniform(0.86, 1.12)
        low, high = np.array((x + 0.04, y - leans, foot)), np.array((x + 0.04, y + leans, top))
        if index == SNAPPED:
            stub, hangs = low + (high - low) * 0.36 + (0.012, -0.03, 0.0), low + (high - low) * 0.62 + (0.02, 0.022, 0.0)
            bar(work, low, stub, round_m, fine, 0.01, (0.0, -1.0, 0.0), name, ends=fine)
            bar(work, high, hangs, round_m, fine, 0.008, (0.0, 1.0, 0.0), name, ends=fine)
        elif index == FLAT_ONE:
            work.beam("plate_a", low, high, flat(0.034, 0.009), (0.0, 1.0, 0.0))
        else:
            bar(work, low, high, round_m, fine, GATE_BENT.get(index, 0.0), (0.0, 1.0, 0.0), name, ends=fine)
        if fine:
            for z in (0.16, 1.12):
                work.rivets("plate_a", [(x - 0.026, y, z)], (-1, 0, 0), 0.011, sides=5)
                if (index, z) != COLLAR_LOST:
                    work.ring("plate_a", (x + 0.04, y, z), (0, 0, 1), 0.015, 0.005, 7, 3)


def shutters(work, fine):
    for index in range(5):
        x = FRONT + 0.085 + 0.032 * index
        y = -(SIDE - 0.02 - 0.03 * (index % 2))
        work.beam("bar_b", (x, y, 0.10), (x, y, 1.45), flat(0.026, 0.012, 0.002 if fine else 0.0), (0.0, 1.0, 0.0))
    for z0, z1 in ((0.2, 0.75), (0.75, 1.3)):
        for shift, low, high in ((0.02, z0, z1), (0.052, z1, z0)):
            start, end = np.array((FRONT + 0.075, shift - SIDE, low)), np.array((FRONT + 0.22, shift + 0.03 - SIDE, high))
            work.beam("plate_a", start, end, flat(0.022, 0.006), (1.0, 0.0, 0.0))
            if fine:
                work.rivets("bar_a", [start + (end - start) * share + (0, 0.004, 0) for share in (0.04, 0.5, 0.96)], (0, 1, 0), 0.009)


def gate(fine=True):
    work = Work(SHEET)
    x, side = 1.34, 1.18
    cut = 0.004 if fine else 0.0
    for z, name in ((0.16, "painted_a"), (1.12, "painted_b")):
        work.beam(name, (x, -side, z), (x, side, z), flat(0.09, 0.05, cut), (0.0, 0.0, 1.0))
    gate_bars(work, x, side, fine)
    work.beam("plate_a", (x, 0.1 - side, 0.22), (x, side - 0.1, 1.06), flat(0.045, 0.01, 0.002 if fine else 0.0), (0.0, 0.0, 1.0))
    return work


def bell(fine=True):
    work = Work(SHEET)
    post = (FRONT + 0.07, SIDE - 0.005)
    hook = (post[0] + 0.22, post[1] - 0.08)
    round_sides = 32 if fine else 12
    foot = 1.84
    outside = ((0.0, 0.106), (-0.002, 0.113), (0.008, 0.116), (0.02, 0.112), (0.035, 0.101), (0.06, 0.089), (0.095, 0.079), (0.135, 0.071), (0.158, 0.064), (0.176, 0.052), (0.188, 0.036), (0.194, 0.018), (0.196, 0.001))
    inside = ((0.0, 0.106), (0.03, 0.094), (0.09, 0.072), (0.15, 0.058), (0.18, 0.03), (0.184, 0.001))
    if not fine:
        outside, inside = outside[::2], inside[::2]
    work.lathe("bronze", (*hook, foot), (0, 0, 1), outside, round_sides)
    work.lathe("bar_b", (*hook, foot), (0, 0, 1), inside, round_sides)
    if fine:
        for high, out in ((0.047, 0.0955), (0.054, 0.092), (0.15, 0.0675)):
            work.ring("bronze", (*hook, foot + high), (0, 0, 1), out, 0.0028, 32, 4)
        work.ring("bronze", (*hook, foot + 0.21), (0, 1, 0), 0.017, 0.0065, 12, 6)
        work.rivets("bar_b", [(*hook, foot + 0.194)], (0, 0, 1), 0.02, 0.012, 6)
    arm = [(post[0] + 0.052, post[1], 2.03), (post[0] + 0.075, post[1] - 0.004, 2.06), (post[0] + 0.12, post[1] - 0.025, 2.085), (post[0] + 0.17, post[1] - 0.055, 2.10), (hook[0] - 0.01, hook[1] + 0.003, 2.098), (hook[0] + 0.018, hook[1] - 0.004, 2.078), (hook[0] + 0.012, hook[1] - 0.002, 2.056), (hook[0] - 0.004, hook[1], 2.052)]
    work.tube("bar_a", arm if fine else arm[::2] + [arm[-1]], 0.011, 8 if fine else 5)
    work.beam("plate_a", (post[0] + 0.055, post[1], 1.93), (post[0] + 0.055, post[1], 2.12), flat(0.05, 0.01, 0.002 if fine else 0.0), (0.0, 1.0, 0.0))
    if fine:
        work.rivets("bar_b", [(post[0] + 0.06, post[1], z) for z in (1.955, 2.095)], (1, 0, 0), 0.012, 0.01)
        work.tube("bar_a", [(*hook, foot + 0.18), (*hook, foot - 0.01)], 0.006, 6)
    work.lathe("bar_a", (*hook, foot - 0.04), (0, 0, 1), ((0.0, 0.001), (0.004, 0.014), (0.016, 0.023), (0.028, 0.02), (0.04, 0.007), (0.041, 0.001)), 12 if fine else 6)
    start, end = np.array((*hook, foot - 0.036)), np.array((post[0] + 0.075, post[1] - 0.02, 1.14))
    shares = np.linspace(0.0, 1.0, 13 if fine else 4)
    sway = np.array((-0.03, 0.012, 0.0))
    cord = [start + (end - start) * np.array((share**1.8, share**1.8, share)) + sway * math.sin(math.pi * share) for share in shares]
    work.tube("rope", cord, 0.0085, 8 if fine else 4)
    if fine:
        work.lathe("rope", end - (0, 0, 0.012), (0, 0, 1), ((0.0, 0.004), (0.008, 0.017), (0.022, 0.019), (0.036, 0.012), (0.042, 0.006)), 8)
        work.tube("rope", [end - (0, 0, 0.012), end - (0.004, 0.0, 0.05), end - (-0.004, 0.006, 0.085)], (0.0085, 0.011, 0.014), 7)
    for y in (-0.42, 0.42):
        work.tube("bar_b", [(-1.36, y, 0.0), (-1.36, y, 2.47)], 0.03, 12 if fine else 5, ends=False)
        if fine:
            for z in (0.45, 1.25, 2.05):
                work.beam("plate_a", (-1.36, y, z - 0.03), (-1.36, y, z + 0.03), flat(0.09, 0.07, 0.01), (0.0, 1.0, 0.0))
    return work


def crank(fine=True):
    work = Work(SHEET)
    post, axle = 1.325, np.array((1.47, 1.22, 0.94))
    cut = 0.004 if fine else 0.0
    up, ahead, side = np.eye(3)[[2, 0, 1]]
    foot, head = axle[2] - 0.16, axle[2] + 0.16
    work.beam("plate_b", (post + 0.006, 1.285, axle[2] - 0.23), (post + 0.006, 1.285, axle[2] + 0.23), flat(0.19, 0.012, cut), side)
    middle = np.array((post + 0.072, axle[1], 0.0))
    work.beam("plate_b", middle + up * foot, middle + up * head, flat(0.15, 0.10, 0.008 if fine else 0.0), side)
    for high in (foot + 0.002, head - 0.002):
        work.beam("plate_a", middle + up * (high - 0.006), middle + up * (high + 0.006), flat(0.17, 0.12, cut), side)
    lid = post + 0.126
    work.beam("plate_b", (lid, axle[1], foot + 0.03), (lid, axle[1], head - 0.03), flat(0.13, 0.009, 0.002 if fine else 0.0), side)
    work.lathe("plate_a", (lid, axle[1], axle[2]), ahead, ((0.0, 0.058), (0.006, 0.058), (0.012, 0.05), (0.014, 0.034), (0.024, 0.032), (0.026, 0.021), (0.026, 0.001)), 20 if fine else 8)
    pawl = [(axle[0] + 0.012, axle[1] + 0.04, axle[2] + 0.155), (axle[0] + 0.012, axle[1] + 0.062, axle[2] + 0.115), (axle[0] + 0.012, axle[1] + 0.075, axle[2] + 0.07)]
    work.tube("bar_b", pawl if fine else pawl[::2], (0.009, 0.012, 0.007) if fine else 0.01, 8 if fine else 4)
    work.tube("bar_a", [(post + 0.075, 1.36, axle[2] + 0.02), (post + 0.075, 1.285, axle[2] + 0.02)], 0.028, 12 if fine else 5)
    pipe = [(post + 0.075, 1.36, axle[2]), (post + 0.075, 1.366, axle[2] + 0.1), (post + 0.075, 1.37, 1.30), (post + 0.075, 1.37, 2.42)]
    work.tube("bar_a", pipe, 0.012, 10 if fine else 4)
    if fine:
        work.rivets("bar_b", [(post + 0.012, 1.285 + y, axle[2] + z) for y in (-0.075, 0.075) for z in (-0.205, 0.205)], ahead, 0.012, 0.01)
        work.rivets("bar_b", [(lid + 0.0045, axle[1] + y, axle[2] + z) for y in (-0.052, 0.052) for z in (-0.118, 0.118)], ahead, 0.009, 0.008)
        work.rivets("bar_b", [(lid + 0.006, axle[1] + 0.046 * math.cos(t), axle[2] + 0.046 * math.sin(t)) for t in 2 * np.pi * (np.arange(6) + 0.5) / 6], ahead, 0.006, 0.006)
        for high in (1.45, 1.95):
            work.ring("plate_a", (post + 0.075, 1.37, high), up, 0.015, 0.006, 10, 5)
    return work


def ratchet(work, fine):
    teeth = 12
    if not fine:
        work.lathe("plate_b", (-0.012, 0.0, 0.0), (1, 0, 0), ((0.0, 0.001), (0.0, 0.092), (0.02, 0.092), (0.02, 0.001)), 8)
        return
    outline = []
    for tooth in range(teeth):
        for share, out in ((0.0, 0.081), (0.86, 0.099)):
            turn = 2 * math.pi * (tooth + share) / teeth
            outline.append((out * math.cos(turn), out * math.sin(turn)))
    rings = [[(x, a, b) for a, b in outline] for x in (-0.012, 0.008)]
    around = np.arange(len(outline) + 1) * 0.022
    top, low = strip(SHEET, "bar_b")
    faces, places = [], []
    count = len(outline)
    for step in range(count):
        after = (step + 1) % count
        faces.append((step, after, after + count, step + count))
        places.append(((around[step], top), (around[step + 1], top), (around[step + 1], low), (around[step], low)))
    work.add(rings[0] + rings[1], faces, places)
    work.cap("plate_b", rings[0][::-1])
    work.cap("plate_b", rings[1])


def arm(work, fine):
    stations = ((-0.036, 0.028), (-0.022, 0.05), (0.022, 0.05), (0.062, 0.036), (0.2, 0.029), (0.222, 0.038), (0.256, 0.038), (0.27, 0.022))
    if not fine:
        work.beam("plate_a", (0.075, 0.0, -0.036), (0.075, 0.0, 0.27), flat(0.036, 0.016), (0.0, 1.0, 0.0))
        return
    rings = [[(0.075 + out, across, high) for across, out in flat(wide, 0.016, 0.003)["points"]] for high, wide in stations]
    top, low = strip(SHEET, "plate_a")
    sides = len(rings[0])
    work.grid(rings, [high for high, _ in stations], top + (low - top) * np.arange(sides + 1) / sides, True)
    work.cap("plate_a", rings[0][::-1])
    work.cap("plate_a", rings[-1])


def crank_handle(fine=True):
    work, wood = Work(SHEET), Work("timber")
    ahead, reach = (1, 0, 0), 0.24
    ratchet(work, fine)
    arm(work, fine)
    if not fine:
        work.tube("bar_a", [(0.0, 0.0, 0.0), (0.1, 0.0, 0.0)], 0.022, 5)
        wood.lathe("grip", (0.09, 0.0, reach), ahead, ((0.0, 0.017), (0.05, 0.0215), (0.124, 0.014), (0.125, 0.001)), 6, (0.0, 0.17))
        return work, wood
    work.lathe("plate_a", (0.0, 0.0, 0.0), ahead, ((0.006, 0.04), (0.013, 0.04), (0.018, 0.027), (0.068, 0.025)), 16)
    work.lathe("bar_a", (0.082, 0.0, 0.0), ahead, ((0.0, 0.026), (0.004, 0.026), (0.005, 0.02)), 16)
    work.lathe("bar_a", (0.086, 0.0, 0.0), ahead, ((0.0, 0.019), (0.012, 0.019), (0.014, 0.016), (0.014, 0.001)), 6)
    work.lathe("bar_b", (0.1, 0.0, 0.0), ahead, ((-0.001, 0.01), (0.006, 0.01), (0.008, 0.007), (0.008, 0.001)), 10)
    work.lathe("bar_a", (0.082, 0.0, reach), ahead, ((0.0, 0.017), (0.007, 0.017), (0.009, 0.013)), 12)
    work.lathe("plate_a", (0.0, 0.0, reach), ahead, ((0.19, 0.0165), (0.19, 0.0185), (0.203, 0.018), (0.204, 0.009)), 12)
    work.lathe("bar_b", (0.0, 0.0, reach), ahead, ((0.203, 0.01), (0.211, 0.009), (0.215, 0.005), (0.215, 0.0005)), 10)
    wood.lathe("grip", (0.09, 0.0, reach), ahead, ((0.0, 0.008), (0.0, 0.0165), (0.006, 0.0185), (0.03, 0.0205), (0.062, 0.0215), (0.088, 0.02), (0.102, 0.0178)), 14, (0.0, 0.17))
    return work, wood
