import argparse
import math
import sys
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("scan_import", "surface_bake", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import left
import shapes
import things_sheet
import walls

SHEET = left.SHEET
NEAR, FAR = 0, 1
MOST_TRIANGLES = 900
JACKET = (0.1, 0.112, 0.135)
JACKET_LINING = (0.05, 0.05, 0.055)
JACKET_LONG_CM = 82.0
SLEEVE_LONG_CM = 57.0
CAP_LEATHER = (0.3, 0.22, 0.16)
LAMP_TIN = (0.4, 0.36, 0.31)
WICK = (0.05, 0.045, 0.04)
DINNER_TIN = (0.5, 0.48, 0.44)
CHECKED = (0.5, 0.45, 0.4)
CRUST = (1.0, 0.68, 0.38)
DULL = 0.15
WOOL_FINER = 3.0
HORN = (0.42, 0.36, 0.28)


def grown(parts, at):
    steps = [step for step, _ in parts]
    return float(np.interp(at, steps, [value for _, value in parts]))


def ring_quads(rings):
    return np.concatenate([shapes.quads(near, far) for near, far in zip(rings, rings[1:])])


def smooth_tube(rings_cm, crease=70.0, ends=(True, True)):
    rings = [np.asarray(ring, dtype=float) / shapes.METRE for ring in rings_cm]
    points = [ring_quads(rings)]
    if ends[0]:
        points.append(shapes.fan(rings[0], rings[0].mean(axis=0))[:, ::-1])
    if ends[1]:
        points.append(shapes.fan(rings[-1], rings[-1].mean(axis=0)))
    points = np.concatenate(points)
    return left.solid(shapes.skinned(points, shapes.box_uv(points, 1.0), crease))


def fine_grain(corners, cell, finer):
    return things_sheet.folded(shapes.box_uv(corners[..., :3], 1.0) * shapes.METRE * finer + 11.0, cell)


def shaded(corners, color, shade_of):
    return np.array(color) * shade_of(corners[..., :3] * shapes.METRE)[..., None]


def jacket_ring(down, sides, drop):
    turns = np.arange(sides) / sides * 2.0 * math.pi
    wide = grown(((0.0, 2.4), (0.05, 6.5), (0.12, 12.5), (0.22, 17.0), (0.45, 18.0), (1.0, 21.5)), down)
    deep = grown(((0.0, 1.6), (0.08, 4.0), (0.25, 5.6), (0.6, 5.2), (1.0, 6.8)), down)
    folded = grown(((0.0, 0.1), (0.15, 0.36), (0.5, 0.52), (1.0, 0.74)), down)
    fold = np.sin(4.0 * turns + 0.9 + 1.5 * down) + 0.75 * np.sin(7.0 * turns + 2.3 - 2.2 * down)
    out = np.sin(turns)
    front = np.clip(out, 0.0, 1.0)
    reach = 1.0 + folded * fold * (0.25 + 0.75 * front)
    lap = 0.9 * walls.eased(turns, 1.3, 1.42) * (1.0 - walls.eased(turns, 1.75, 2.6)) * walls.eased(np.full(sides, down), 0.05, 0.2)
    x = 1.0 + deep + deep * out * reach + lap
    z = wide * np.cos(turns) * (1.0 + 0.3 * folded * fold * (1.0 - front)) + 1.8 * down
    y = -drop + 3.2 * np.sin(turns * 2.0 + 0.6) * down * down
    return np.stack([np.maximum(x, 0.4), y, z], axis=-1), fold


def sleeve(side, sides, rows):
    rings = []
    for row in range(rows):
        part = row / (rows - 1)
        turns = np.arange(sides) / sides * 2.0 * math.pi
        middle = np.array([6.4 + 3.6 * math.sin(2.2 * part) + (1.8 if side > 0 else 0.0) * part, -6.5 - SLEEVE_LONG_CM * part, side * (5.5 + 15.6 * math.sin(min(part * 2.6, 1.0) * math.pi / 2.0) - 1.5 * part) + 1.8 * part])
        thick = grown(((0.0, 1.6), (0.14, 4.4), (0.3, 5.6), (0.6, 5.0), (0.9, 4.2), (1.0, 4.7)), part)
        crumple = 1.0 + 0.2 * np.sin(3.0 * turns + 9.0 * part + side) + 0.1 * math.sin(17.0 * part + side)
        rings.append(middle + np.stack([thick * 0.72 * np.sin(turns) * crumple, 1.6 * np.cos(turns) * side * (1.0 - part), thick * np.cos(turns) * crumple], axis=-1))
    for ring in rings:
        ring[:, 0] = np.maximum(ring[:, 0], 0.5)
    return smooth_tube(rings, 75.0, (True, True))


def coat(rng, level):
    sides, rows = ((22, 10), (9, 5))[level]
    downs = np.linspace(0.0, 1.0, rows) ** 1.25
    rings = [jacket_ring(down, sides, 1.5 + down * JACKET_LONG_CM)[0] for down in downs]
    body = smooth_tube(rings, 65.0, (True, False))

    def folds(points):
        return np.clip(0.04 + 0.125 * (points[..., 0] - 1.0), 0.14, 1.25)

    parts = [left.skin(rng, body, "cloth", shaded(body, JACKET, folds), DULL, 0.5, 0.5, None, fine_grain(body, "cloth", WOOL_FINER))]
    low = rings[-1] + np.array([0.0, 1.2, 0.0])
    hollow = shapes.fan(low / shapes.METRE, low.mean(axis=0) / shapes.METRE)
    hollow = shapes.skinned(hollow, shapes.box_uv(hollow, 1.0), 30.0)
    hollow = hollow if hollow[0, 0, 4] < 0.0 else left.flipped(hollow)
    parts.append(left.skin(rng, hollow, "cloth", JACKET_LINING, 0.05, 0.3, 0.0))
    for side in (-1.0, 1.0):
        arm = sleeve(side, *((8, 8), (4, 4))[level])
        parts.append(left.skin(rng, arm, "cloth", shaded(arm, JACKET, lambda points: np.clip(0.1 + 0.11 * points[..., 0], 0.2, 1.2)), DULL, 0.55, 0.5, None, fine_grain(arm, "cloth", WOOL_FINER)))
    if level == NEAR:
        collar = [[2.0 + 1.0 * abs(z) ** 0.5 + 0.35 * (5.5 - abs(z)), -2.2 - 0.12 * z * z, z] for z in np.linspace(-6.5, 6.5, 8)]
        parts.append(left.skin(rng, left.strap(collar, 6.2, 1.2, (0.55, 0.83, 0.0)), "cloth", np.array(JACKET) * 1.15, DULL, 0.6, 0.4))
        for down in (0.3, 0.47, 0.64):
            ring, _ = jacket_ring(down, 60, 1.5 + down * JACKET_LONG_CM)
            spot = ring[15] + np.array([0.15, 0.0, 0.0])
            button = left.tube([spot, spot + np.array([0.5, 0.0, 0.0])], 1.15, 5)
            parts.append(left.skin(rng, button, "metal", HORN, 0.15, 0.3, 0.1))
        pocket = [jacket_ring(down, 60, 1.5 + down * JACKET_LONG_CM)[0][5:11] + np.array([0.9, 0.0, 0.0]) for down in (0.63, 0.7, 0.8)]
        flat = np.concatenate([np.stack([a[:-1], a[1:], b[1:]], axis=1) for a, b in zip(pocket, pocket[1:])] + [np.stack([a[:-1], b[1:], b[:-1]], axis=1) for a, b in zip(pocket, pocket[1:])]) / shapes.METRE
        flat = flat if shapes.flat_normals(flat)[:, 0].mean() > 0.0 else flat[:, ::-1]
        parts.append(left.skin(rng, shapes.skinned(flat, shapes.box_uv(flat, 1.0), 60.0), "cloth", np.array(JACKET) * 0.86, DULL, 0.6, 0.3))
    parts.append(left.skin(rng, left.tube([[-2.0, -1.2, 0.0], [2.0, -0.6, 0.0], [5.4, 0.4, 0.0]], 0.42, (5, 3)[level]), "metal", left.OLD_IRON, 0.3, 0.3, 0.1))
    return np.concatenate(parts)


def cap(rng, level):
    sides = (18, 9)[level]
    turns = np.arange(sides) / sides * 2.0 * math.pi
    rows = ((9.4, 0.2, 0.0), (9.8, 2.6, 0.0), (9.5, 3.4, 0.0), (11.0, 5.6, 0.2), (10.2, 8.2, 0.5), (6.4, 9.7, 0.8), (2.2, 9.9, 1.0))
    rows = rows if level == NEAR else (rows[0], rows[3], rows[4])
    rings = []
    for reach, high, slack in rows:
        wrinkle = 1.0 + slack * 0.05 * np.sin(5.0 * turns + high) + 0.03 * np.sin(3.0 * turns + 1.0)
        slump = -0.34 * slack * (1.0 + np.cos(turns - 2.5)) * high * 0.22
        rings.append(np.stack([1.12 * reach * wrinkle * np.cos(turns) - 2.0, high + slump, reach * wrinkle * np.sin(turns)], axis=-1))
    crown = smooth_tube(rings, 55.0, (False, True))
    crown = crown if crown[..., 4].mean() > 0.0 else left.flipped(crown)
    crease = lambda points: np.clip(0.62 + 0.05 * points[..., 1], 0.5, 1.1)
    parts = [left.skin(rng, crown, "leather", shaded(crown, CAP_LEATHER, crease), 0.22, 0.5, 0.5, None, fine_grain(crown, "leather", 2.2))]
    angles = np.linspace(-1.05, 1.05, (11, 5)[level])
    inner = np.stack([1.1 * 9.5 * np.cos(angles) - 2.2, np.full(len(angles), 2.0), 9.5 * np.sin(angles)], axis=-1)
    longer = 5.8 * np.cos(angles * 1.42).clip(0.0, 1.0) ** 0.7
    outer = inner + np.stack([longer, -0.24 * longer - 0.02 * inner[:, 2] ** 2 * 0.5, np.zeros(len(angles))], axis=-1)
    thick = np.array([0.0, 0.34, 0.0])
    section = [np.stack(four) for four in zip(inner - thick, outer - thick, outer + thick, inner + thick)]
    peak = smooth_tube(section, 40.0)
    parts.append(left.skin(rng, peak, "leather", np.array(CAP_LEATHER) * 0.8, 0.22, 0.4, 0.4, None, fine_grain(peak, "leather", 2.2)))
    parts += [left.moved(part, [11.0, 2.0, 0.0], left.turned(z=-9.0)) for part in oil_lamp(rng, level)]
    return np.concatenate(parts)


def oil_lamp(rng, level):
    sides = (12, 5)[level]
    profile = [(2.5, 0.0), (2.6, 0.5), (2.35, 0.7), (1.95, 4.6), (2.05, 4.9), (1.7, 5.3), (0.7, 5.8), (0.6, 6.2)]
    profile = profile if level == NEAR else [profile[0], profile[4], profile[7]]
    pot = shapes.lathe([(out / shapes.METRE, up / shapes.METRE) for out, up in profile], sides, 1.0, 40.0)
    soot = lambda points: np.clip(1.05 - 0.09 * points[..., 1], 0.35, 1.0)
    parts = [left.skin(rng, pot, "metal", shaded(pot, LAMP_TIN, soot), 0.2, 0.6, 0.3)]
    path = np.array([[1.6, 2.2, 0.0], [3.2, 3.6, 0.0], [4.6, 6.2, 0.0], [5.3, 8.0, 0.0]])
    spout = left.swept(path if level == NEAR else path[[0, 3]], lambda part: left.round_ring(1.05 - 0.42 * part, 1.05 - 0.42 * part, (8, 3)[level]), 60.0, False, (0.0, 0.0, 1.0))
    parts.append(left.skin(rng, spout, "metal", shaded(spout, LAMP_TIN, lambda points: np.clip(1.25 - 0.13 * points[..., 1], 0.12, 1.0)), 0.18, 0.5, 0.2))
    if level == NEAR:
        parts.append(left.skin(rng, left.tube([[5.2, 7.8, 0.0], [5.5, 8.5, 0.05], [5.5, 9.0, 0.3]], 0.42, 5), "cloth", WICK, 0.05, 0.3, 0.0))
        parts.append(left.skin(rng, left.tube([[-1.9, 4.4, 0.0], [-3.3, 4.7, 0.0], [-3.7, 2.8, 0.0], [-3.3, 0.6, 0.0]], 0.22, 4), "metal", left.OLD_IRON, 0.3, 0.3, 0.1))
        parts.append(left.skin(rng, left.tube([[0.1, 6.1, 0.0], [-0.9, 7.2, 0.0], [-1.9, 6.4, 0.0], [-2.0, 5.0, 0.0]], 0.13, 3), "metal", left.OLD_IRON, 0.3, 0.3, 0.1))
    return parts


def rounded(long_cm, wide_cm, sides):
    turns = (np.arange(sides) + 0.5) / sides * 2.0 * math.pi
    squared = lambda values: np.sign(values) * np.abs(values) ** 0.62
    return np.stack([wide_cm / 2.0 * squared(np.cos(turns)), long_cm / 2.0 * squared(np.sin(turns))], axis=-1)


def tray(rows, long_cm, wide_cm, sides):
    rings = []
    for share, up in rows:
        ring = rounded(long_cm, wide_cm, sides) + np.sign(rounded(long_cm, wide_cm, sides)) * share
        rings.append(np.stack([ring[:, 0], np.full(sides, up), ring[:, 1]], axis=-1))
    return smooth_tube(rings, 45.0)


def cloth_high(x, z):
    away = np.hypot(x / 6.0, z / 7.0)
    mound = 1.1 * np.exp(-((away - 1.25) / 0.28) ** 2)
    ripple = 0.55 * np.sin(0.9 * x + 0.35 * z) * np.sin(0.42 * z - 0.2 * x + 1.0)
    return 0.45 + mound + np.maximum(ripple, -0.3) * walls.eased(away, 0.5, 1.6)


def dinner(rng, level):
    sides = (16, 8)[level]
    deep = [(-0.3, 0.0), (0.0, 0.5), (0.05, 5.9), (0.35, 6.1), (0.35, 6.5), (0.0, 6.6), (-0.15, 6.2), (-0.3, 1.3)]
    deep = deep if level == NEAR else [deep[1], deep[4], deep[5]]
    tin = left.moved(tray(deep, 17.0, 11.5, sides), [0.0, 0.0, 0.0], left.turned(y=6.0))
    inside = lambda points: np.where((points[..., 1] < 6.05) & (np.abs(points[..., 0]) < 5.7) & (np.abs(points[..., 2]) < 8.4) & (points[..., 1] > 1.0), 0.45, 0.95)
    parts = [left.skin(rng, tin, "metal", shaded(tin, DINNER_TIN, inside), 0.25, 0.6, 0.35)]
    lid = [(0.45, 0.0), (0.45, 1.3), (0.2, 1.5), (-1.2, 1.55), (-1.6, 1.9)] if level == NEAR else [(0.45, 0.0), (0.2, 1.5)]
    leaning = left.moved(tray(lid, 17.0, 11.5, sides), [8.4, 3.3, -3.0], left.turned(z=-57.0) @ left.turned(y=-9.0))
    leaning[..., 1] -= leaning[..., 1].min()
    parts.append(left.skin(rng, leaning, "metal", np.array(DINNER_TIN) * 0.9, 0.25, 0.6, 0.35))
    count = (10, 3)[level]
    line = np.linspace(-1.0, 1.0, count + 1)
    a, b = np.meshgrid(line, line, indexing="ij")
    x, z = 9.8 * a + 1.3 * b + 0.5 * np.sin(4.0 * b), 9.6 * b - 1.0 * a + 0.5 * np.sin(5.0 * a)
    high = cloth_high(x, z) * (1.0 - 0.75 * np.maximum(np.abs(a), np.abs(b)) ** 6)
    grid = np.stack([x + 0.5, high, z + 18.0], axis=-1) / shapes.METRE
    p, q, r, s = grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]
    points = np.concatenate([np.stack([p, q, r], axis=2).reshape(-1, 3, 3), np.stack([p, r, s], axis=2).reshape(-1, 3, 3)])
    points = points if shapes.flat_normals(points)[:, 1].mean() > 0.0 else points[:, ::-1]
    spread = shapes.skinned(points, points[..., [0, 2]], 80.0)
    checked = lambda points: np.clip(0.45 + 0.35 * points[..., 1], 0.45, 1.05)
    parts.append(left.skin(rng, spread, "cloth", shaded(spread, CHECKED, checked), 0.05, 0.4, 0.15))
    around, over = ((12, 6), (6, 3))[level]
    rings = []
    for row in range(over):
        lift = math.pi * (row + 0.4) / (over - 0.2) - math.pi / 2.0
        turns = np.arange(around) / around * 2.0 * math.pi
        lumpy = 1.0 + 0.05 * np.sin(3.0 * turns + 1.0 + row)
        slash = 1.0 - 0.1 * np.exp(-((np.cos(turns)) / 0.25) ** 2) * (lift > 0.3)
        rings.append(np.stack([5.0 * math.cos(lift) * np.cos(turns) * lumpy, 3.9 + 3.1 * math.sin(lift) * slash, 6.4 * math.cos(lift) * np.sin(turns) * lumpy], axis=-1))
    bread = left.moved(smooth_tube(rings, 75.0), [0.5, 0.0, 18.0], left.turned(y=24.0))
    parts.append(left.skin(rng, bread, "leather", shaded(bread, CRUST, lambda points: np.clip(1.15 - 0.09 * points[..., 1], 0.5, 1.0)), 0.12, 0.35, 0.25, None, fine_grain(bread, "leather", 1.6)))
    return np.concatenate(parts)


THINGS = {"near_coat": coat, "near_cap": cap, "near_dinner": dinner}
SEEDS = {"near_coat": 61, "near_cap": 62, "near_dinner": 63}


def made(name, level):
    corners = THINGS[name](np.random.default_rng([left.SEED, SEEDS[name]]), level)
    area = np.linalg.norm(np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3]), axis=1)
    return corners[area > 1e-9]


def main():
    parser = argparse.ArgumentParser(description="Make what the miners left behind: a work jacket on a nail, a leather cap with an oil lamp on its peak, and a dinner tin beside bread in a cloth, each near and far, in the material of the mine kit's things.")
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    for name in THINGS:
        for level, end in ((NEAR, ""), (FAR, "_far")):
            corners = made(name, level)
            (args.out / f"{name}{end}.glb").write_bytes(glb.written(f"{name}{end}", {SHEET: corners}))
            ends = corners[..., :3].reshape(-1, 3) * shapes.METRE
            print(f"{name}{end}", len(corners), "triangles, out, up and along from", ends.min(axis=0).round(1), "to", ends.max(axis=0).round(1))


if __name__ == "__main__":
    main()
