import math
import random

import numpy as np

import meshkit as mk
import objects
from gallery import STAIR_FALL, VAULT_LEFT, VAULT_RIGHT, lump, sheet

ROOF = 2.2
HALF = 1.5


def tilted_box(mesh, material, size, at, yaw=0.0, pitch=0.0, roll=0.0):
    turn = mk.rotation_z(math.radians(yaw)) @ mk.rotation_y(math.radians(pitch)) @ mk.rotation_x(math.radians(roll))
    return mesh.add(material, mk.box_triangles(size) @ turn.T + np.array(at, dtype=float))


def rubble(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    left, right = (VAULT_LEFT, VAULT_RIGHT) if p.get("vault") else (-HALF, HALF)
    rise = STAIR_FALL if p.get("vault") else 0.0
    peak = float(p.get("peak", 2.32))
    columns, rows = 8, 6

    def ground(x):
        return (HALF - x) * rise

    def height(x):
        away = abs(x) / HALF
        return peak * max(0.0, 1.0 - max(0.0, away - 0.18) / 0.82) ** 0.9

    lines = []
    for i in range(columns + 1):
        x = -HALF + 2 * HALF * i / columns
        line = []
        for j in range(rows + 1):
            y = left + (right - left) * j / rows
            inside = 0 < i < columns
            jog = rng.uniform(-0.12, 0.12) if inside else 0.0
            lift = rng.uniform(-0.42, 0.14) if inside else rng.uniform(0.02, 0.12)
            top = height(x + jog) + lift
            line.append((x + jog, y + (rng.uniform(-0.12, 0.12) if 0 < j < rows else 0.0), ground(x + jog) + max(top, 0.02)))
        lines.append(line)
    sheet(mesh, lines, lambda i, j: "rock" if 2 <= i < columns - 2 else "coal", (0.0, 0.0, -0.4))
    for side in (-1, 1):
        for index in range(4):
            x = side * rng.uniform(0.35, 1.05)
            y = left + 0.35 + (right - left - 0.7) * (index + rng.uniform(0.2, 0.8)) / 4
            size = (rng.uniform(0.4, 0.8), rng.uniform(0.35, 0.65), rng.uniform(0.22, 0.4))
            tilted_box(mesh, "slate" if index % 2 else "rock", size, (x, y, ground(x) + height(x) * 0.96), rng.uniform(0, 180), side * rng.uniform(-10, 40), rng.uniform(-35, 35))
        tilted_box(mesh, "timber", (2.1, 0.18, 0.16), (side * 0.8, left + (right - left) * (0.3 if side > 0 else 0.72), ground(side * 0.8) + 1.5), side * rng.uniform(14, 34), side * rng.uniform(36, 46))
        tilted_box(mesh, "timber", (0.16, 1.9, 0.17), (side * 0.95, left + (right - left) * (0.62 if side > 0 else 0.4), ground(side * 0.95) + 1.05), side * 14, 0, side * rng.uniform(12, 24))
        for _ in range(3):
            lump(mesh, "rock", rng, (side * rng.uniform(1.1, 1.4), rng.uniform(left + 0.3, right - 0.3), ground(side * 1.25) + 0.25), rng.uniform(0.18, 0.32))
    return mesh


def slab(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    tilted_box(mesh, "rock", (0.8, 0.62, 0.2), (0.0, 0.0, 0.0), 14)
    tilted_box(mesh, "coal", (0.45, 0.5, 0.26), (0.22, 0.2, 0.07), 50, 12)
    for _ in range(3):
        lump(mesh, "rock", rng, (rng.uniform(-0.6, 0.6), rng.uniform(-0.6, 0.6), rng.uniform(-0.1, 0.3)), 0.16)
    return mesh


def weak_roof(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    lines = []
    count = 6
    for i in range(count + 1):
        x = -1.15 + 2.3 * i / count
        line = []
        for j in range(count + 1):
            y = -1.1 + 2.2 * j / count
            edge = i in (0, count) or j in (0, count)
            fall = max(0.0, 1.0 - math.hypot(x / 1.15, y / 1.1))
            z = ROOF + 0.03 if edge else ROOF - 0.03 - 0.17 * fall ** 0.8 + rng.uniform(-0.04, 0.03)
            line.append((x, y, z))
        lines.append(line[::-1])
    sheet(mesh, lines, lambda i, j: "coal" if i + j in (5, 6) else "rock", (0.0, 0.0, ROOF + 0.3))
    tilted_box(mesh, "timber", (0.2, 2.75, 0.17), (0.0, 0.0, 2.06), 4, 0, 2)
    tilted_box(mesh, "timber", (0.17, 0.17, 1.96), (0.02, -1.24, 0.96), 8, 5, 3)
    tilted_box(mesh, "timber", (0.17, 0.17, 1.02), (0.05, 1.27, 0.5), 5, -4, 4)
    tilted_box(mesh, "timber", (0.16, 0.16, 1.2), (0.1, 1.16, 1.46), 9, 13, 15)
    tilted_box(mesh, "timber", (0.13, 0.13, 1.9), (0.5, 1.08, 0.95), 0, -8, -6)
    tilted_box(mesh, "slate", (0.7, 0.5, 0.1), (-0.6, 1.0, 2.07), 20, 13, -9)
    for index in range(11):
        lump(mesh, "rock" if index % 3 else "coal", rng, (rng.uniform(-0.8, 0.9), rng.choice((-1, 1)) * rng.uniform(0.9, 1.3), 0.06), rng.uniform(0.12, 0.27))
    return mesh


def boulder(mesh, material, rng, at, half):
    turn = rng.uniform(-0.25, 0.25)
    corners = [(math.cos(a), math.sin(a), rng.uniform(0.86, 1.12)) for a in (turn + math.pi * (2 * k + 1) / 7 for k in range(7))]
    squared = [(c * r / max(abs(c), abs(s)) ** 0.6, s * r / max(abs(c), abs(s)) ** 0.6) for c, s, r in corners]
    lean = rng.uniform(-0.05, 0.05)
    ring = lambda x, grow: [(at[0] + x + lean * v, at[1] + half[1] * grow * u, at[2] + half[2] * grow * v) for u, v in squared]
    return objects.loft(mesh, material, [ring(-half[0], 1.0), ring(half[0] * 0.55, 1.0), ring(half[0], 0.62)])


def weak_wall(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    for side in (-1, 1):
        tilted_box(mesh, "timber", (0.17, 0.18, 1.98), (0.07, side * 1.37, 0.97), side * 4, 0, side * 1.5)
    tilted_box(mesh, "timber", (0.2, 2.94, 0.18), (0.08, 0.0, 2.04), 1, 0, 1.2)
    if p.get("open"):
        for side in (-1, 1):
            for index, z in enumerate((0.12, 0.36, 0.55)):
                size = 0.17 - 0.03 * index
                boulder(mesh, "rock" if index % 2 else "slate", rng, (0.02 + 0.05 * index, side * (1.16 + 0.06 * index), z), (0.17, size, 0.14))
        for _ in range(9):
            lump(mesh, rng.choice(("rock", "slate", "coal")), rng, (rng.uniform(-0.3, 0.5), rng.uniform(-1.1, 1.1), 0.03), rng.uniform(0.06, 0.13))
        return mesh
    mesh.box("coal", (0.05, 3.06, 2.62), (-0.06, 0.0, 1.27))
    z = 0.0
    for row in range(6):
        tall = (0.4, 0.36, 0.34, 0.31, 0.29, 0.27)[row]
        count = 5 if row % 2 else 4
        wide = 2.5 / count
        for index in range(count):
            y = -1.25 + wide * (index + 0.5) + rng.uniform(-0.03, 0.03)
            bulge = 0.17 + 0.05 * math.sin(row * 1.1) + rng.uniform(-0.05, 0.05)
            boulder(mesh, "coal" if rng.random() < 0.12 else "slate" if rng.random() < 0.4 else "rock", rng, (0.02, y, z + tall / 2), (bulge, wide * rng.uniform(0.52, 0.62), tall * rng.uniform(0.54, 0.64)))
        z += tall * 0.97
    tilted_box(mesh, "timber", (0.05, 2.3, 0.16), (0.3, 0.05, 1.18), 0, 0, 13)
    for _ in range(7):
        lump(mesh, rng.choice(("rock", "slate")), rng, (rng.uniform(0.25, 0.5), rng.uniform(-1.1, 1.1), 0.04), rng.uniform(0.08, 0.15))
    return mesh


def coal_lump(p):
    mesh = mk.Mesh()
    boulder(mesh, "coal", random.Random(int(p["seed"])), (0.0, 0.0, 0.0), (0.055, 0.06, 0.05))
    return mesh


def coal_pile(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    for count, radius, height, size in ((9, 0.42, 0.05, 0.12), (6, 0.24, 0.16, 0.115), (2, 0.07, 0.27, 0.11)):
        for index in range(count):
            angle = math.tau * index / count + rng.uniform(-0.2, 0.2)
            reach = radius * rng.uniform(0.8, 1.1)
            lump(mesh, "coal", rng, (reach * math.cos(angle), reach * math.sin(angle), height), size * rng.uniform(0.85, 1.2))
    return mesh


KINDS = {"coal_lump": coal_lump, "coal_pile": coal_pile, "weak_wall": weak_wall, "rubble": rubble, "slab": slab, "weak_roof": weak_roof}


def build(part):
    return KINDS[part["kind"]](part)
