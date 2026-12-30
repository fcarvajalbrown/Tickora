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
JACKET_LINING = (0.13, 0.115, 0.1)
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
CANVAS_FINER = 1.8
BAG_WEBBING = (0.27, 0.225, 0.155)
BUCKLE = (0.36, 0.3, 0.25)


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


def facing(corners, towards):
    turned = np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3])
    return corners if (turned @ np.asarray(towards, dtype=float)).sum() > 0.0 else corners[:, ::-1]


def woven(grid_cm, shade, towards, crease=65.0):
    grid = np.concatenate([np.asarray(grid_cm, dtype=float) / shapes.METRE, np.asarray(shade, dtype=float)[..., None]], axis=-1)
    p, q, r, s = grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]
    faces = facing(np.concatenate([np.stack(three, axis=2).reshape(-1, 3, 4) for three in ((p, q, r), (p, r, s))]), towards)
    points = faces[..., :3]
    return shapes.skinned(points, shapes.box_uv(points, 1.0), crease), faces[..., 3]


def dressed_in(rng, made, color, dirt=0.4, dust=0.3, finer=WOOL_FINER):
    corners, shade = made
    return left.skin(rng, corners, "cloth", np.array(color) * shade[..., None], DULL, dirt, dust, None, fine_grain(corners, "cloth", finer))


def jacket_drop(down, side):
    return 1.5 + JACKET_LONG_CM * down + (1.6 if side < 0 else -0.6) * down**3


def jacket_front(side, down, across, folded):
    wide = grown(((0.0, 1.8), (0.05, 6.4), (0.12, 11.4), (0.2, 14.8), (0.32, 15.8), (0.62, 16.6), (1.0, 19.6)), down)
    deep = grown(((0.0, 2.6), (0.08, 5.6), (0.2, 8.6), (0.5, 8.4), (0.8, 9.6), (1.0, 11.6)), down)
    open_cm = grown(((0.0, 0.5), (0.1, 1.5), (0.26, 3.4), (0.5, 3.0), (0.75, 3.8), (1.0, 7.0 if side > 0 else 4.4)), down)
    across = np.asarray(across, dtype=float)
    way = across * math.pi
    along = np.minimum(1.28 * np.sin(way / 2.0), 1.0) - 0.08 * walls.eased(across, 0.7, 1.0)
    out = 0.7 + deep * (0.5 + 0.5 * np.cos(way))
    leans = across * 2.0
    strength = 2.5 * walls.eased(np.float64(down), 0.02, 0.45) * (1.0 + 0.25 * math.sin(3.2 * down))
    x = np.maximum(out + strength * folded * np.cos(leans), 0.6)
    z = side * (open_cm + (wide - open_cm) * along + 0.75 * strength * folded * np.sin(leans)) + 1.6 * down
    y = -jacket_drop(down, side) - 0.35 * folded * down**2 - 1.1 * np.sin(4.0 * across + side) * down**4 + 0.0 * across
    return np.stack([x, y, z], axis=-1)


JACKET_FOLDS = {
    1.0: ((0.0, 0.0), (0.1, -0.28), (0.25, 0.8), (0.37, -0.95), (0.51, 0.9), (0.64, -0.8), (0.8, 0.5), (1.0, 0.0)),
    -1.0: ((0.0, 0.25), (0.13, -0.75), (0.24, -0.35), (0.37, 1.0), (0.48, -0.9), (0.66, 0.65), (0.82, -0.5), (1.0, 0.0)),
}


def jacket_panel(side, level):
    downs = (0.0, 0.045, 0.11, 0.19, 0.3, 0.44, 0.58, 0.74, 0.88, 1.0) if level == NEAR else (0.0, 0.11, 0.24, 0.6, 1.0)
    folds = np.array(JACKET_FOLDS[side]) if level == NEAR else np.array([(0.0, 0.0), (0.3, 0.2), (0.62, 0.0), (1.0, 0.0)])
    inner = 1.0 - np.abs(2.0 * folds[:, 0] - 1.0)
    rows, shade = [], []
    for down in downs:
        across = folds[:, 0] + inner * 0.05 * math.sin(5.0 * down + 1.3 * side) * (level == NEAR)
        rows.append(jacket_front(side, down, across, folds[:, 1]))
        deep = walls.eased(np.float64(down), 0.03, 0.35)
        tone = 1.32 + deep * (0.42 * folds[:, 1] - 0.26 * (folds[:, 1] < 0.0))
        under_the_arm = np.exp(-(((folds[:, 0] - 0.62) / 0.2) ** 2)) * walls.eased(np.float64(down), 0.12, 0.3) * (1.0 - walls.eased(np.float64(down), 0.62, 0.8))
        tone = tone * (1.0 - 0.45 * under_the_arm) * (1.0 - 0.3 * walls.eased(folds[:, 0], 0.75, 1.0))
        shade.append(np.clip(tone, 0.25, 1.9))
    return np.array(downs), np.array(rows), np.array(shade)


def jacket_edges(rng, side, downs, rows, level):
    edge = rows[:, 0]
    turned_in = edge + np.array([-1.0, 0.0, 0.15 * side])
    faced = edge + np.stack([np.full(len(edge), -2.2), np.zeros(len(edge)), side * (2.0 + 3.0 * downs)], axis=-1)
    faced[:, 0] = np.maximum(faced[:, 0], 0.9)
    hem = rows[-1]
    middle = np.array([hem[:, 0].mean(), 0.0, hem[:, 2].mean()])
    inward = hem - middle
    inward[:, 1] = 0.0
    tucked = hem - 1.0 * glb.unit(inward)
    tucked[:, 0] = np.maximum(tucked[:, 0], 0.6)
    parts = [
        dressed_in(rng, woven(np.stack([edge, turned_in], axis=1), np.full((len(edge), 2), 1.3), (0.2, 0.0, -side), 40.0), JACKET, 0.3, 0.0),
        dressed_in(rng, woven(np.stack([hem, tucked]), np.full((2, len(hem)), 1.1), (0.0, -1.0, 0.0), 40.0), JACKET, 0.5, 0.0),
    ]
    if level == NEAR:
        parts.append(dressed_in(rng, woven(np.stack([turned_in, faced], axis=1), np.tile([0.9, 0.35], (len(edge), 1)), (-1.0, 0.0, -side), 40.0), JACKET_LINING, 0.3, 0.0))
    return parts, tucked


def jacket_inside(rng, tucked, level):
    ring = np.concatenate([tucked[1.0], tucked[-1.0][::-1]])
    middle = ring.mean(axis=0) + np.array([0.0, 5.0, 0.0])
    under = facing(shapes.fan(ring, middle) / shapes.METRE, (0.0, -1.0, 0.0))
    parts = [left.skin(rng, shapes.skinned(under, shapes.box_uv(under, 1.0), 30.0), "cloth", np.array(JACKET_LINING) * 0.3, 0.05, 0.3, 0.0)]
    downs, across = ((0.02, 0.2, 0.5, 0.96), (-1.0, -0.3, 0.35, 1.0)) if level == NEAR else ((0.04, 0.96), (-1.0, 1.0))
    grid = [[[1.3 + 0.7 * math.cos(5.0 * a) * down, -1.0 - jacket_drop(down, 1.0) * (1.0 if down > 0.1 else 0.4), a * grown(((0.0, 1.6), (0.2, 11.0), (1.0, 14.0)), down) + 1.6 * down] for a in across] for down in downs]
    shade = [[(0.62 + 0.3 * down) * (1.0 - 0.45 * abs(a)) for a in across] for down in downs]
    return parts + [dressed_in(rng, woven(grid, shade, (1.0, 0.0, 0.0)), JACKET_LINING, 0.4, 0.0)]


SLEEVE_ROWS = (0.0, 0.1, 0.22, 0.36, 0.45, 0.52, 0.6, 0.74, 0.91, 0.915, 1.0)
SLEEVE_CREASES = {0.22: 0.03, 0.36: -0.07, 0.45: 0.13, 0.52: -0.17, 0.6: 0.12, 0.74: -0.05}


def jacket_sleeve(rng, side, level):
    parts = SLEEVE_ROWS if level == NEAR else (0.0, 0.2, 0.52, 1.0)
    sides = (7, 4)[level]
    turns = (np.arange(sides + 1) + (0.0 if level == NEAR else 0.5)) / sides * 2.0 * math.pi
    bend, hangs = (4.2, 1.0) if side < 0 else (1.6, 0.94)
    rings, shade = [], []
    for part in parts:
        elbow = math.exp(-(((part - 0.5) / 0.13) ** 2))
        middle = np.array([
            grown(((0.0, 4.2), (0.2, 7.0), (0.5, 7.6), (1.0, 7.8 + bend)), part),
            -8.4 - hangs * SLEEVE_LONG_CM * part,
            side * grown(((0.0, 7.4), (0.12, 13.4), (0.3, 17.8), (0.5, 19.8), (1.0, 19.0 if side > 0 else 17.4)), part) + 1.4 * part,
        ])
        thick = grown(((0.0, 3.0), (0.12, 5.0), (0.3, 5.6), (0.5, 5.3), (0.75, 4.7), (0.91, 4.4), (0.915, 5.2), (1.0, 5.4)), part)
        crease = SLEEVE_CREASES.get(part, 0.0) if level == NEAR else 0.0
        slack = 1.0 + crease * (1.0 + 0.7 * np.sin(turns - 0.6 * side)) + 0.07 * np.sin(3.0 * turns + 6.0 * part + side) * (level == NEAR)
        flat = 0.8 if part < 0.9 else 0.88
        ring = middle + np.stack([thick * flat * np.sin(turns) * slack, 2.4 * crease * np.cos(turns) * side * 4.0 - 4.6 * np.cos(turns) * side * (1.0 - part) ** 4, thick * np.cos(turns) * slack], axis=-1)
        ring[:, 0] = np.maximum(ring[:, 0], 0.6)
        rings.append(ring)
        worn = elbow * np.clip(np.sin(turns), 0.0, 1.0) * np.clip(np.cos(turns) * side + 0.75, 0.0, 1.0)
        tone = (0.92 + 0.16 * np.sin(turns) + 2.0 * crease + worn) * (1.0 - 0.38 * np.clip(-np.cos(turns) * side, 0.0, 1.0))
        shade.append(np.clip(1.26 * tone * (0.6 if part == 0.91 and level == NEAR else 1.0), 0.25, 2.0))
    rings, shade = np.array(rings), np.array(shade)
    grid = np.concatenate([rings / shapes.METRE, shade[..., None]], axis=-1)
    p, q, r, s = grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]
    faces = np.concatenate([np.stack(three, axis=2).reshape(-1, 3, 4) for three in ((p, q, r), (p, r, s))])
    centre = rings[:, :-1].mean(axis=1) / shapes.METRE
    away = faces[..., :3].mean(axis=1) - np.stack([np.interp(-faces[..., 1].mean(axis=1), -centre[:, 1], centre[:, axis]) for axis in range(3)], axis=-1)
    if (np.cross(faces[:, 1, :3] - faces[:, 0, :3], faces[:, 2, :3] - faces[:, 0, :3]) * away).sum() < 0.0:
        faces = faces[:, ::-1]
    points = faces[..., :3]
    made = [dressed_in(rng, (shapes.skinned(points, shapes.box_uv(points, 1.0), 65.0), faces[..., 3]), JACKET)]
    last = rings[-1][:-1]
    lip = last.mean(axis=0) + (last - last.mean(axis=0)) * 0.84
    around = lambda ring: np.concatenate([ring, ring[:1]])
    if level == NEAR:
        made.append(dressed_in(rng, woven(np.stack([around(last), around(lip)]), np.full((2, sides + 1), 1.25), (0.0, -1.0, 0.0), 40.0), JACKET, 0.3, 0.0))
    hollow = facing(shapes.fan(lip if level == NEAR else last, last.mean(axis=0) + np.array([0.0, 4.0, 0.0])) / shapes.METRE, (0.0, -1.0, 0.0))
    made.append(left.skin(rng, shapes.skinned(hollow, shapes.box_uv(hollow, 1.0), 30.0), "cloth", np.array(JACKET_LINING) * 0.25, 0.05, 0.3, 0.0))
    return made


def on_the_jacket(side, down, across, off):
    folds = np.array(JACKET_FOLDS[side])
    return jacket_front(side, down, across, np.interp(across, folds[:, 0], folds[:, 1])) + np.array([off, 0.0, 0.0])


def jacket_lapel(rng, side):
    inner, outer = [], []
    for down, reach, off in ((0.34, 0.03, 0.5), (0.2, 0.22, 1.3), (0.115, 0.36, 1.5), (0.105, 0.24, 1.5), (0.05, 0.42, 1.7)):
        inner.append(on_the_jacket(side, down, 0.0, 0.5))
        outer.append(on_the_jacket(side, down + (0.012 if reach > 0.3 else 0.0), reach, off))
    inner.append(np.array([4.4, 0.3, 0.3 * side]))
    outer.append(np.array([5.0, -4.6, 2.6 * side]))
    grid = np.stack([np.array(inner), np.array(outer)], axis=1)
    under = np.stack([grid[:, 1], grid[:, 1] + np.array([-1.2, -0.1, 0.0])], axis=1)
    return [
        dressed_in(rng, woven(grid, np.tile([0.85, 1.3], (len(inner), 1)), (1.0, 0.0, 0.0), 40.0), JACKET, 0.35, 0.4),
        dressed_in(rng, woven(under, np.tile([1.35, 0.3], (len(inner), 1)), (0.0, -1.0, side), 30.0), JACKET, 0.3, 0.0),
    ]


def jacket_pocket(rng, side):
    across = (0.13, 0.3, 0.46)
    top = np.array([on_the_jacket(side, 0.6 + 0.01 * at, at, 0.5) for at in across])
    low = np.array([on_the_jacket(side, 0.675 + 0.012 * index, at, 1.7 + 0.5 * (index == 2)) for index, at in enumerate(across)])
    behind = low + np.array([-1.5, 0.3, 0.0])
    return [
        dressed_in(rng, woven(np.stack([top, low]), [[0.55] * 3, [1.4] * 3], (1.0, 0.0, 0.0)), JACKET, 0.3, 0.2),
        dressed_in(rng, woven(np.stack([low, behind]), [[1.1] * 3, [0.2] * 3], (0.2, -1.0, 0.0)), JACKET, 0.3, 0.0),
    ]


def coat(rng, level):
    parts, tucked = [], {}
    for side in (1.0, -1.0):
        downs, rows, shade = jacket_panel(side, level)
        coaled = 1.0 - 0.5 * walls.eased(downs, 0.78, 1.0)[:, None]
        parts.append(dressed_in(rng, woven(rows, shade * coaled, (1.0, 0.0, side)), JACKET))
        edges, tucked[side] = jacket_edges(rng, side, downs, rows, level)
        parts += edges + jacket_sleeve(rng, side, level)
        if level == NEAR:
            parts += jacket_lapel(rng, side) + jacket_pocket(rng, side)
    parts += jacket_inside(rng, tucked, level)
    if level == NEAR:
        for down in (0.38, 0.53, 0.7):
            spot = on_the_jacket(1.0, down, 0.09, 0.1)
            button = left.tube([spot, spot + np.array([0.6, 0.0, 0.1])], 1.1, 5)
            button = button[button[..., 3].mean(axis=1) > -0.5]
            parts.append(left.skin(rng, button, "metal", HORN, 0.15, 0.3, 0.1))
    parts.append(left.skin(rng, left.tube([[-2.0, -1.2, 0.0], [2.0, -0.6, 0.0], [6.4, 0.4, 0.0]], 0.42, (5, 3)[level]), "metal", left.OLD_IRON, 0.3, 0.3, 0.1))
    return np.concatenate(parts)


BAG_TOP_CM, BAG_LONG_CM, BAG_WIDE_CM = 25.0, 37.0, 16.0
BAG_STAIN = (-6.0, -54.0, 7.5)


def bag_skin(part, turns, level):
    part, turns = np.broadcast_arrays(np.asarray(part, dtype=float), np.asarray(turns, dtype=float))
    across, front = np.cos(turns), np.sin(turns)
    wide = BAG_WIDE_CM * np.interp(part, (0.0, 0.12, 0.45, 0.75, 0.92, 1.0), (0.9, 0.86, 0.95, 1.05, 0.93, 0.6))
    deep = np.interp(part, (0.0, 0.1, 0.35, 0.7, 0.9, 1.0), (2.6, 3.6, 6.2, 9.6, 8.6, 3.6))
    z = wide * np.sign(across) * np.abs(across) ** 0.8
    bottle = 2.1 * np.exp(-(((z - 6.5) / 3.6) ** 2)) * walls.eased(part, 0.3, 0.6) * (1.0 - walls.eased(part, 0.9, 1.0))
    tin = 1.5 * np.exp(-(((z + 5.5) / 5.0) ** 4)) * walls.eased(part, 0.52, 0.62) * (1.0 - walls.eased(part, 0.88, 1.0))
    pulled = np.sin(0.75 * np.abs(z) + 9.0 * part + 0.6 * np.sign(z)) * (1.0 - walls.eased(part, 0.35, 0.75))
    slack = np.sin(1.05 * z - 5.0 * part + 0.8) * walls.eased(part, 0.7, 0.92)
    shaped = (0.95 * pulled + 0.7 * slack) * (level == NEAR)
    full = np.sign(front) * np.abs(front) ** 0.7
    x = 1.0 + 0.42 * deep + np.where(front > 0.0, (0.58 * deep + bottle + tin) * full, 0.42 * deep * full) + shaped * np.clip(front, 0.0, 1.0)
    sags = 2.6 * (1.0 - np.abs(across) ** 1.5) * (1.0 - part) ** 2 + 3.4 * part**3 * (1.0 - ((z + 4.0) / 19.0) ** 2)
    y = -BAG_TOP_CM - BAG_LONG_CM * part - sags
    return np.stack([np.maximum(x, 0.6), y, z + 0.8 * part], axis=-1), shaped


def bag_tone(points, shaped, seam):
    away = np.hypot(points[..., 2] - BAG_STAIN[0], (points[..., 1] - BAG_STAIN[1]) * 0.8)
    away = away + 1.6 * np.sin(1.1 * points[..., 2] + 0.7 * points[..., 1])
    soaked = 1.0 - walls.eased(away, BAG_STAIN[2] - 2.0, BAG_STAIN[2] + 1.5)
    greasy = walls.eased(-points[..., 1], BAG_TOP_CM + 0.62 * BAG_LONG_CM, BAG_TOP_CM + BAG_LONG_CM)
    return np.clip((1.02 + 0.3 * shaped) * (1.0 - 0.68 * soaked) * (1.0 - 0.5 * np.exp(-(((points[..., 1] + BAG_TOP_CM + 20.0) / 2.6) ** 2))) * (1.0 - 0.42 * greasy) + seam, 0.2, 1.4)


def bag_lid(level):
    downs = np.array((0.0, 0.16, 0.42, 0.68, 0.9, 1.0) if level == NEAR else (0.0, 0.3, 1.0))
    across = np.linspace(-1.0, 1.0, (9, 4)[level])
    rows = []
    for down in downs:
        long = 17.5 - 1.6 * across**4 + 0.9 * np.sin(2.6 * across + 0.5)
        fallen = np.maximum(down - 0.16, 0.0) / 0.84 * long
        turns = np.arccos(np.clip(across * 0.96, -1.0, 1.0))
        under, _ = bag_skin(fallen / BAG_LONG_CM, turns, level)
        back, _ = bag_skin(np.zeros_like(across), -turns, level)
        over = walls.eased(np.float64(down), 0.0, 0.16)
        row = back * (1.0 - over) + under * over
        curled = 2.6 * walls.eased(across, 0.55, 1.0) * walls.eased(np.float64(down), 0.6, 1.0)
        row = row + np.stack([0.9 + 0.5 * down + curled, 0.9 * (1.0 - down) + 0.8 * curled, 1.2 * across * down], axis=-1)
        rows.append(row)
    return downs, across, np.array(rows)


def sling(level):
    along = np.linspace(0.0, 1.0, (15, 5)[level])
    lift = 1.0 - np.abs(2.0 * along - 1.0)
    side = np.sign(along - 0.5)
    high = np.array([0.0, 0.9, 0.0])
    path = np.stack([np.interp(lift, (0.0, 0.3, 0.8, 1.0), (3.4, 4.0, 3.6, 3.4)), -BAG_TOP_CM - 5.0 + (BAG_TOP_CM + 5.0) * lift**0.96, side * 13.2 * (1.0 - lift) ** 0.9 + 0.35 * np.sin(9.0 * along)], axis=-1) + high
    flat_on = 1.0 - walls.eased(lift, 0.35, 0.95)
    return path, np.stack([1.0 - 0.75 * flat_on, 0.25 * side * flat_on, 0.95 * flat_on + 0.02], axis=-1)


def canvas_bag(rng, level):
    front, back = ((13, 6), (4, 3))[level]
    turns = np.concatenate([np.linspace(0.0, math.pi, front, endpoint=False), np.linspace(math.pi, 2.0 * math.pi, back + 1)])
    rows = np.array((0.0, 0.07, 0.17, 0.28, 0.4, 0.52, 0.63, 0.73, 0.82, 0.91, 1.0) if level == NEAR else (0.0, 0.35, 0.74, 1.0))
    points, shaped = bag_skin(rows[:, None], turns[None, :], level)
    seam = -0.4 * (np.abs(np.abs(np.cos(turns)) - 1.0) < 0.01)
    shade = bag_tone(points, shaped, seam)
    front_half, back_half = slice(0, front + 1), slice(front, None)
    canvas = lambda made, dust=0.15: dressed_in(rng, made, left.SACK, 0.4, dust, CANVAS_FINER)
    parts = [canvas(woven(points[:, front_half], shade[:, front_half], (1.0, 0.0, 0.0))), canvas(woven(points[:, back_half], shade[:, back_half], (-1.0, 0.0, 0.0)))]
    for row, way in ((0, 1.0), (-1, -1.0)):
        ring = points[row, :-1]
        end = facing(shapes.fan(ring, ring.mean(axis=0) + np.array([0.0, -1.2, 0.0])) / shapes.METRE, (0.0, way, 0.0))
        parts.append(canvas((shapes.skinned(end, shapes.box_uv(end, 1.0), 65.0), np.full(end.shape[:2], 0.5))))
    downs, across, lid = bag_lid(level)
    tone = np.tile(1.1 + 0.16 * np.sin(5.0 * across + 1.0), (len(downs), 1))
    if level == NEAR:
        tone[-2] *= 0.58
        tone[-1] *= 1.2
        tone[:, [0, -1]] *= 0.8
        tone[1] *= 1.12
    parts.append(canvas(woven(lid, np.clip(tone, 0.2, 1.5), (1.0, 0.3, 0.0))))
    if level == NEAR:
        rim = np.concatenate([lid[1:, 0], lid[-1, 1:], lid[-2:0:-1, -1]])
        inside = rim + np.array([-1.0, 0.1, 0.0])
        parts.append(canvas(woven(np.stack([rim, inside]), np.tile([[1.3], [0.35]], (1, len(rim))), (0.0, -1.0, 0.0), 40.0), 0.0))
    path, flat_on = sling(level)
    band = left.swept(path, lambda part: np.array([[-1.9, -0.28], [1.9, -0.28], [1.9, 0.28], [-1.9, 0.28]]), 35.0, False, flat_on)
    parts.append(left.skin(rng, band, "cloth", BAG_WEBBING, 0.1, 0.5, 0.15, None, fine_grain(band, "cloth", CANVAS_FINER)))
    if level == NEAR:
        parts += bag_buckle(rng, lid)
    parts.append(left.skin(rng, left.tube([[-2.0, -0.6, 0.0], [2.5, 0.0, 0.0], [6.6, 1.1, 0.0]], 0.5, (5, 3)[level]), "metal", left.OLD_IRON, 0.3, 0.3, 0.1))
    return np.concatenate(parts)


def bag_buckle(rng, lid):
    middle = lid.shape[1] // 2
    hem = lid[-1, middle]
    below = [bag_skin(part, math.pi / 2.0, NEAR)[0] * (1.0, 1.0, 0.0) + (1.0, 0.0, hem[2]) for part in (0.55, 0.63, 0.71)]
    path = [lid[2, middle] + (0.5, 0.0, 0.0), lid[3, middle] + (0.5, 0.0, 0.0), hem + (0.6, 0.0, 0.0), below[0], below[1], below[2] + (0.9, 0.0, 0.5)]
    tongue = left.strap(path, 2.9, 0.45, (0.0, 0.0, 1.0))
    made = [left.skin(rng, tongue, "leather", np.array(left.LEATHER) * 1.1, 0.15, 0.45, 0.1, None, fine_grain(tongue, "leather", 1.5))]
    at = (hem + below[0]) / 2.0 + (0.75, 0.4, 0.0)
    frame = left.swept([at + (0.0, up, aside) for up, aside in ((-2.0, -2.4), (-2.0, 2.4), (2.0, 2.4), (2.0, -2.4))], lambda part: left.round_ring(0.42, 0.42, 4), 30.0, True)
    made.append(left.skin(rng, frame, "metal", BUCKLE, 0.15, 0.4, 0.1))
    made.append(left.skin(rng, left.tube([at + (0.5, 2.0, 0.0), at + (0.8, -2.2, 0.2)], 0.3, 3), "metal", BUCKLE, 0.15, 0.4, 0.1))
    return made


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


THINGS = {"near_coat": coat, "near_bag": canvas_bag, "near_cap": cap, "near_dinner": dinner}
SEEDS = {"near_coat": 61, "near_bag": 64, "near_cap": 62, "near_dinner": 63}


def made(name, level):
    corners = THINGS[name](np.random.default_rng([left.SEED, SEEDS[name]]), level)
    area = np.linalg.norm(np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3]), axis=1)
    return corners[area > 1e-9]


def main():
    parser = argparse.ArgumentParser(description="Make what the miners left behind: a work jacket on a nail, a canvas bag on another, a leather cap with an oil lamp on its peak, and a dinner tin beside bread in a cloth, each near and far, in the material of the mine kit's things.")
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
