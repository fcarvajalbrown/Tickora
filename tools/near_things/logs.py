import math
import random

import numpy as np

from forge import Work, unit
from strips import strip
from wagon import plank

SHEET = "near_wagon"
FULL_FACE = 0.168
TIMBERS = (
    ((0.262, -1.30, 0.082), (0.248, 0.75, 0.080), 0.074, "plank_a", (False, True)),
    ((0.255, -1.05, 0.222), (0.235, 0.95, 0.214), 0.064, "plank_b", (True, False)),
    ((0.212, -0.70, 0.342), (0.240, 1.20, 0.334), 0.055, "plank_c", (False, True)),
    ((0.272, 0.35, 0.030), (0.140, 0.72, 1.45), 0.060, "plank_b", (False, True)),
    ((0.281, 0.80, 0.022), (0.147, 1.12, 1.60), 0.054, "plank_a", (False, False)),
)
SLATS = (
    ((0.318, -1.42, 0.17), (0.300, -0.50, 0.40), 0.052, "plank_c"),
    ((0.322, 0.10, 0.055), (0.318, 1.34, 0.110), 0.056, "plank_b"),
)
DOGS = (((0.332, 0.15, 0.12), (0.318, 0.21, 0.20)), ((0.318, -0.62, 0.25), (0.288, -0.56, 0.33)))


def mirrored(point):
    return np.array((point[0], -point[1], point[2]))


def timber(work, rng, start, end, half, face, broken, fine):
    along = unit(end - start)
    out = unit(np.array((1.0, 0.0, 0.0)) - along * along[0])
    side = np.cross(along, out)
    length = np.linalg.norm(end - start)
    stations = 5 if fine else 1
    corners = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    slips = [[rng.uniform(0.0, 0.11) if is_broken else rng.uniform(0.0, 0.006) for _ in range(8)] for is_broken in broken]
    rings, reaches = [], []
    for step in range(stations + 1):
        share = step / stations
        ring, reach = [], []
        for index, (u, v) in enumerate(corners):
            wane = rng.uniform(0.008, 0.020)
            points = ((u, v - v * wane / half), (u - u * wane / half, v)) if index % 2 == 0 else ((u - u * wane / half, v), (u, v - v * wane / half))
            for which, (a, b) in enumerate(points if fine else ((u, v),)):
                slip = 0.0
                if fine and step == 0:
                    slip = slips[0][index * 2 + which]
                if fine and step == stations:
                    slip = -slips[1][index * 2 + which]
                at = share * length + slip
                ring.append(start + along * at + out * a * half + side * b * half)
                reach.append(at)
        rings.append(ring)
        reaches.append(reach)
    count = len(rings[0])
    base = work.shift()
    faces, places = [], []
    for column in range(count):
        after = (column + 1) % count
        wide = np.linalg.norm(np.subtract(rings[0][after], rings[0][column])) if not fine else 2 * half
        name = "edge" if fine and column % 2 == 0 else face
        top, low = strip(SHEET, name)
        if name == face:
            low = top - (top - low) * min(1.0, wide / FULL_FACE)
        u = base + column * 0.23
        for step in range(stations):
            faces.append((step * count + column, step * count + after, (step + 1) * count + after, (step + 1) * count + column))
            places.append(((u + reaches[step][column], top), (u + reaches[step][after], low), (u + reaches[step + 1][after], low), (u + reaches[step + 1][column], top)))
    work.add([point for ring in rings for point in ring], faces, places)
    work.cap("end", rings[0][::-1], base)
    work.cap("end", rings[-1], base)


def stack(fine=True):
    rng = random.Random(6)
    work = Work(SHEET)
    for start, end, half, face, broken in TIMBERS:
        timber(work, rng, mirrored(start), mirrored(end), half, face, broken, fine)
    for start, end, wide, face in SLATS:
        plank(work, rng, mirrored(start), mirrored(end), wide, 0.022, (0.0, 0.0, 1.0), face, fine=fine)
    if fine:
        for low, high in DOGS:
            low, high = mirrored(low), mirrored(high)
            into = np.array((-0.035, 0.0, 0.0))
            work.tube("band", [low + into, low, high, high + into], 0.006, 5, ends=False)
    return work
