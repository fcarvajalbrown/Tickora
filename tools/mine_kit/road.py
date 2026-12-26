import math
import sys
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import grime
import shapes
import timber
import walls
import wood

SEED = 977
TIMBER = wood.TIMBER
SEAM = "look_seam"
FLOOR = "look_floor"
IRON = "iron"
GLOSS = "road_gloss"
DULL = "road_dull"
PLAIN = {GLOSS: {"color": [1.0, 1.0, 1.0], "rough": 0.16}, DULL: {"color": [1.0, 1.0, 1.0], "rough": 0.95}}
HALF = 150.0
BOARD_STYLES = (("sawn", 0.17), ("old", 0.52), ("tarred", 0.26), ("new", 0.05))
BOARD_SHADE = 0.8
SLEEPER_SHADE = 0.4
LAGGING_STYLES = (("old", 0.55), ("tarred", 0.3), ("sawn", 0.15))
WIDTHS_CM = ((8.0, 13.0, 0.28), (14.0, 22.0, 0.47), (23.0, 31.0, 0.25))
LOST = 0.1
BROKEN = 0.1
ROTTEN = 0.09
BACK_CM = (-7.0, -24.0)
LAGGING_OVER_CM = 9.0
SMALL_FROM_LEVEL = 2
SECTIONS = (12, 8, 5)
ENAMEL_RED = (0.14, 0.01, 0.008)
ENAMEL_WHITE = (0.32, 0.31, 0.26)
ENAMEL_DARK = (0.03, 0.05, 0.04)
CLOTH = (0.06, 0.048, 0.034)
ROPE = (0.13, 0.1, 0.065)
GLASS = (0.012, 0.03, 0.015)
RUST = (0.3, 0.17, 0.1)
STEEL = (0.3, 0.29, 0.27)
CABLE = (0.035, 0.032, 0.03)


def pick(rng, choices):
    roll = rng.uniform()
    for value, share in choices:
        roll -= share
        if roll < 0.0:
            return value
    return choices[0][0]


def width(rng):
    low, high = pick(rng, [((low, high), share) for low, high, share in WIDTHS_CM])
    return rng.uniform(low, high)


def facing(corners, towards):
    corners = corners.copy()
    flat = shapes.flat_normals(corners[..., :3])
    wrong = np.einsum("ij,ij->i", flat, np.broadcast_to(np.asarray(towards, dtype=float), flat.shape)) < 0.0
    corners[wrong] = corners[wrong][:, ::-1]
    return corners


def sheet(points_cm, uv, paint, towards):
    points = np.asarray(points_cm, dtype=float) / shapes.METRE
    normals = glb.unit(np.cross(np.gradient(points, axis=0), np.gradient(points, axis=1)))
    normals = np.where((normals @ np.asarray(towards, dtype=float))[..., None] < 0.0, -normals, normals)
    grid = np.concatenate([points, normals, uv, paint], axis=-1)
    a, b, c, d = grid[:-1, :-1], grid[1:, :-1], grid[1:, 1:], grid[:-1, 1:]
    made = np.concatenate([np.stack([a, b, c], axis=-2).reshape(-1, 3, grid.shape[-1]), np.stack([a, c, d], axis=-2).reshape(-1, 3, grid.shape[-1])])
    return facing(made, towards)


def grid_of(first, second):
    return np.meshgrid(first, second, indexing="ij")


def blots(rng, points, sizes=(3.0, 5.0, 8.0, 13.0)):
    return np.clip(grime.blotches(rng, points, sizes), -1.6, 1.6)


def tinted(corners, color, shine=0.4, rng=None, rust=0.0, dirt=0.25):
    corners = np.asarray(corners)[..., :8]
    color = np.broadcast_to(np.asarray(color, dtype=float), (*corners.shape[:2], 3)).copy()
    gloss = np.full(corners.shape[:2], float(shine))
    if rng is not None:
        spots = blots(rng, corners[..., :3])
        if rust:
            part = walls.eased(spots + 2.0 * rust - 1.0, 0.0, 1.0)
            color = color + (np.asarray(RUST) - color) * part[..., None]
            gloss = gloss * (1.0 - 0.8 * part)
        color = color * (1.0 - dirt * walls.eased(spots, -0.4, 1.2))[..., None]
    return np.concatenate([corners, np.clip(color, 0.02, 1.0), np.clip(gloss, 0.05, 1.0)[..., None]], axis=-1)


def at(corners, offset_cm, matrix=None):
    return shapes.moved(corners, matrix, np.asarray(offset_cm, dtype=float) / shapes.METRE)


def spun(profile_cm, sections, crease=40.0):
    return shapes.lathe([(out / shapes.METRE, up / shapes.METRE) for out, up in profile_cm], sections, 0.3, crease)


def rod(path_cm, thick_cm, sections, shut=False):
    return shapes.tube(np.asarray(path_cm, dtype=float) / shapes.METRE, thick_cm / shapes.METRE, sections, 0.3, shut)


def join(found, name, corners):
    if len(corners):
        found.setdefault(name, []).append(corners)


def joined(found):
    return {name: np.concatenate(parts) for name, parts in found.items() if parts}


def wooden(groups, key):
    made = [wood.toned(np.concatenate(boards), [*key, order], style) for order, (style, boards) in enumerate(sorted(groups.items())) if boards]
    return np.concatenate(made) if made else np.zeros((0, 3, 12))


def rock_back(rng, level):
    cells = (15, 9, 3)[level]
    z, y = grid_of(np.linspace(-HALF, HALF, cells), np.linspace(-4.0, 252.0, cells))
    points = np.stack([np.zeros_like(z), y, z], axis=-1)
    lumps = blots(rng, points / shapes.METRE, (18.0, 31.0, 55.0, 90.0))
    points[..., 0] = BACK_CM[0] + (BACK_CM[1] - BACK_CM[0]) * walls.eased(lumps, -1.0, 1.2)
    shale = walls.eased(blots(rng, points / shapes.METRE, (40.0, 70.0)), 0.1, 1.0)
    shade = 0.55 * (1.0 - 0.5 * walls.eased(lumps, -0.2, 1.2))
    paint = np.stack([0.75 * (1.0 - shale), 0.7 * shale, np.zeros_like(shale), shade], axis=-1)
    return sheet(points, np.stack([z, y], axis=-1) / 300.0, paint, (1.0, 0.0, 0.0))


def boards_wall(spec, index, level):
    rng = np.random.default_rng([SEED, 17, index])
    groups, along = {}, -HALF
    rows = (3, 2, 1)[level]
    while along < HALF:
        wide = min(width(rng), HALF - along)
        gap = rng.uniform(0.3, 3.4)
        roll, style = rng.uniform(), pick(rng, BOARD_STYLES)
        inside = -125.0 < along < 112.0 and level != timber.FAR_LEVEL
        if wide > 2.0 and not (inside and roll < LOST):
            foot, long = 0.0, 252.0 - (rng.uniform(0.0, 26.0) if rng.uniform() < 0.3 else 0.0)
            if inside and roll < LOST + BROKEN:
                long = rng.uniform(70.0, 185.0)
            elif inside and roll < LOST + BROKEN + ROTTEN:
                foot = rng.uniform(14.0, 62.0)
                long -= foot
            one = wood.board(rng, long, wood.BOARD_THICK_CM * rng.uniform(0.8, 1.6), wide - gap, rows)
            lean = shapes.turn("x", rng.uniform(-2.4, 2.4)) @ shapes.turn("z", rng.uniform(-1.0, 0.4))
            groups.setdefault(style, []).append(at(one, [2.5 + rng.uniform(-0.8, 1.8), foot - 2.0, along + wide / 2.0], lean))
        along += wide
    for up in (rng.uniform(44.0, 72.0), rng.uniform(146.0, 180.0)):
        whole = rng.uniform() < 0.7 or level == timber.FAR_LEVEL
        long = 301.0 if whole else rng.uniform(120.0, 230.0)
        rail = wood.board(rng, long, 4.0, rng.uniform(8.0, 14.0), 1)
        start = -150.5 if whole or rng.uniform() < 0.5 else 150.5 - long
        groups.setdefault(pick(rng, BOARD_STYLES), []).append(at(rail, [5.8, up, start], shapes.turn("x", 90.0 + rng.uniform(-2.2, 2.2))))
    if level != timber.FAR_LEVEL and rng.uniform() < 0.6:
        slipped = wood.board(rng, rng.uniform(90.0, 150.0), 2.6, rng.uniform(11.0, 18.0), 1)
        groups.setdefault("old", []).append(at(slipped, [7.4, rng.uniform(4.0, 40.0), rng.uniform(-90.0, 60.0)], shapes.turn("x", rng.uniform(8.0, 24.0) * rng.choice([-1.0, 1.0]))))
    boards = wooden(groups, [17, index])
    boards[..., 11] *= BOARD_SHADE
    found = {TIMBER: [boards]}
    if level == timber.FAR_LEVEL:
        back = np.array([[-7.0, -4.0, -HALF], [-7.0, 252.0, -HALF], [-7.0, 252.0, HALF], [-7.0, -4.0, HALF]]) / shapes.METRE
        dark = np.concatenate([back[[[0, 1, 2], [0, 2, 3]]], np.broadcast_to([1.0, 0.0, 0.0], (2, 3, 3)), np.zeros((2, 3, 2)), np.broadcast_to([0.03, 0.03, 1.0, 0.03], (2, 3, 4))], axis=-1)
        found[TIMBER].append(dark)
        return joined(found)
    packing = []
    for _ in range(4):
        pole = wood.log(rng, rng.uniform(140.0, 300.0), rng.uniform(7.0, 11.0), (7, 5)[level])
        packing.append(wood.lying(pole, "z", [-4.0 + rng.uniform(-1.5, 1.0), rng.uniform(20.0, 235.0), rng.uniform(-60.0, 60.0)], rng.uniform(-3.0, 3.0), 0.0))
    found[TIMBER].append(wood.toned(np.concatenate(packing), [18, index], "bark"))
    found[SEAM] = [rock_back(rng, level)]
    return joined(found)


def lagging(spec, seed, level, top_cm=0.0):
    rng = np.random.default_rng([SEED, 29, *seed])
    groups, across = {}, -HALF
    spans = ((-150.0, -96.0), (-104.0, 4.0), (-4.0, 104.0), (96.0, 150.0))
    while across < HALF:
        wide = min(width(rng), HALF - across)
        gap = rng.uniform(0.4, 4.2)
        style = pick(rng, LAGGING_STYLES)
        round_one = rng.uniform() < 0.28
        runs = spans if rng.uniform() < 0.5 else ((-150.0, 4.0), (-4.0, 150.0))
        for start, end in runs if level != timber.FAR_LEVEL else ((-150.0, 150.0),):
            if level != timber.FAR_LEVEL and rng.uniform() < 0.06 and -120.0 < across < 100.0:
                continue
            long = end - start
            if round_one:
                one = wood.log(rng, long, min(wide - gap, 11.0), (7, 5, 4)[level])
            else:
                one = wood.board(rng, long, wide - gap, rng.uniform(2.4, 5.2), (2, 1, 1)[level])
            sag = rng.uniform(0.0, 4.5) if long > 60.0 else 0.0
            part = one[..., 1] / (long / shapes.METRE)
            one[..., 2] -= sag / shapes.METRE * np.sin(math.pi * part)
            lift = top_cm + rng.uniform(-1.6, 2.6) + (5.0 if round_one else 0.0)
            groups.setdefault(style, []).append(at(wood.lying(one, "x", [0.0, 0.0, 0.0], rng.uniform(-2.0, 2.0), 0.0), [start, lift, across + wide / 2.0]))
        across += wide
    found = {TIMBER: [wooden(groups, [29, *seed])]}
    x, z = grid_of(np.linspace(-HALF, HALF, (9, 5, 2)[level]), np.linspace(-HALF, HALF, (9, 5, 2)[level]))
    points = np.stack([x, np.zeros_like(x), z], axis=-1)
    lumps = blots(rng, points / shapes.METRE, (30.0, 55.0, 90.0))
    points[..., 1] = top_cm + LAGGING_OVER_CM + 5.0 * lumps
    paint = np.stack([np.full_like(x, 0.8), 0.3 * walls.eased(lumps, 0.0, 1.0), np.zeros_like(x), np.full_like(x, 0.3)], axis=-1)
    found[SEAM] = [sheet(points, np.stack([x, z], axis=-1) / 300.0, paint, (0.0, -1.0, 0.0))]
    return joined(found)


def sleepers(rng, found, key, places):
    made = []
    for along in places:
        long = rng.uniform(100.0, 122.0) * (0.55 if rng.uniform() < 0.25 else 1.0)
        one = wood.board(rng, long, rng.uniform(11.0, 15.0), 8.0, 2)
        one = wood.lying(one, "z", [0.0, 0.0, 0.0], rng.uniform(-9.0, 9.0), long)
        made.append(at(one, [along + rng.uniform(-9.0, 9.0), rng.uniform(-3.6, -2.2), rng.uniform(-12.0, 12.0)], shapes.turn("x", rng.uniform(-1.5, 1.5))))
    toned = wood.toned(np.concatenate(made), [*key, 1], "tarred")
    toned[..., 11] *= SLEEPER_SHADE
    join(found, TIMBER, toned)


def spill(rng, found, start, end, side, level):
    cells = (22, 12, 5)[level]
    x, out = grid_of(np.linspace(start, end, cells), np.linspace(0.0, 34.0, (7, 5, 3)[level]))
    points = np.stack([x, np.zeros_like(x), side * (147.0 - out)], axis=-1)
    lumps = blots(rng, points / shapes.METRE, (9.0, 17.0, 33.0))
    ends = np.sin(math.pi * (x - start) / (end - start)) ** 0.6
    points[..., 1] = np.maximum(-1.0, 7.0 * ends + 30.0 * (1.0 - out / 34.0) ** 1.3 * ends * (1.0 + 0.35 * lumps) - 1.0)
    paint = np.stack([np.full_like(x, 0.9), 0.25 * walls.eased(lumps, 0.4, 1.3), np.zeros_like(x), 0.85 + 0.15 * lumps], axis=-1)
    join(found, SEAM, sheet(points, np.stack([x, out], axis=-1) / 60.0, np.clip(paint, 0.0, 1.0), (0.0, 1.0, 0.0)))
    if level >= SMALL_FROM_LEVEL:
        return
    for _ in range(9):
        size = rng.uniform(3.5, 8.0)
        lump = spun([(size * 0.6, 0.0), (size, size * 0.45), (size * 0.75, size * 0.95), (size * 0.2, size * 1.15)], 5, 20.0)
        lump = at(lump, [rng.uniform(start, end), 2.0, side * rng.uniform(108.0, 136.0)], shapes.turn("y", rng.uniform(0.0, 360.0)) @ shapes.turn("x", rng.uniform(-25.0, 25.0)))
        join(found, SEAM, np.concatenate([lump, np.broadcast_to([0.9, 0.1, 0.0, rng.uniform(0.7, 1.0)], (*lump.shape[:2], 4))], axis=-1))


def spade(rng, found, foot, side, level):
    sections = SECTIONS[level]
    lean = math.degrees(math.atan2(26.0, 104.0))
    shaft = spun([(1.9, 0.0), (1.8, 60.0), (1.9, 84.0)], sections)
    grip = wood.lying(spun([(1.7, 0.0), (1.7, 13.0)], sections), "x", [-6.5, 85.0, 0.0])
    blade_x, blade_y = grid_of(np.linspace(-10.0, 10.0, 5), np.linspace(-27.0, 1.0, 5))
    curve = 2.2 * (blade_x / 10.0) ** 2
    taper = 1.0 - 0.25 * np.clip(-blade_y - 16.0, 0.0, 12.0) / 12.0
    blade = np.stack([blade_x * taper, blade_y, curve], axis=-1)
    plate = np.concatenate([sheet(blade, np.stack([blade_x, blade_y], axis=-1) / 30.0, np.zeros((*blade_x.shape, 0)), towards) for towards in ((0.0, 0.0, 1.0), (0.0, 0.0, -1.0))])
    socket = spun([(2.3, -4.0), (2.1, 9.0)], sections)
    turn = shapes.turn("x", -side * lean) @ shapes.turn("y", rng.uniform(-25.0, 25.0))
    place = [foot[0], 27.0, foot[1]]
    join(found, TIMBER, wood.toned(at(np.concatenate([shaft, grip]), place, turn), [61, int(foot[0]) + 1000], "old"))
    join(found, IRON, tinted(at(np.concatenate([plate, socket]), place, turn), STEEL, 0.6, rng, 0.45, 0.4))


def lantern(rng, found, place, level):
    sections = SECTIONS[level]
    body = spun([(6.2, 0.0), (6.4, 0.6), (6.2, 4.6), (4.6, 5.4), (4.6, 6.0)], sections)
    cap = spun([(5.0, 18.0), (5.2, 18.6), (3.2, 21.5), (1.8, 23.0), (1.2, 24.2)], sections)
    glass = spun([(3.6, 6.0), (4.4, 9.0), (4.4, 15.0), (3.4, 18.0)], sections)
    bars = [rod([[4.8 * math.cos(angle), 5.6, 4.8 * math.sin(angle)], [4.8 * math.cos(angle), 18.4, 4.8 * math.sin(angle)]], 0.25, 4) for angle in np.arange(4) * math.pi / 2.0 + 0.4]
    bail = rod([[5.4 * math.cos(angle), 19.0 + 9.0 * math.sin(angle), 0.0] for angle in np.linspace(0.0, math.pi, 9)], 0.22, 4)
    turn = shapes.turn("y", rng.uniform(0.0, 360.0))
    join(found, IRON, tinted(at(np.concatenate([body, cap, bail, *bars]), place, turn), (0.2, 0.19, 0.18), 0.5, rng, 0.55, 0.4))
    join(found, GLOSS, tinted(at(glass, place, turn), (0.06, 0.05, 0.035), 1.0, rng, 0.0, 0.5))


def tin(rng, found, place, level):
    sections = SECTIONS[level]
    side = spun([(5.6, 0.0), (5.6, 9.5), (5.9, 9.8), (5.3, 9.8), (5.2, 1.0), (0.1, 1.0)], sections, 30.0)
    join(found, IRON, tinted(at(side, place), (0.34, 0.32, 0.29), 0.7, rng, 0.5, 0.3))


def bottle(rng, found, place, yaw, level):
    made = spun([(3.4, 0.0), (3.7, 1.0), (3.7, 13.0), (2.6, 16.5), (1.4, 19.0), (1.3, 24.0), (1.7, 24.4), (1.7, 25.4)], SECTIONS[level])
    made = at(made, place, shapes.turn("y", yaw) @ shapes.turn("x", 90.0))
    join(found, GLOSS, tinted(made, GLASS, 1.0, rng, 0.0, 0.35))


def helmet(rng, found, place, side, level):
    sections = SECTIONS[level]
    rows = [(10.6 * math.cos(angle), 12.5 * math.sin(angle)) for angle in np.linspace(0.0, math.pi / 2.0 - 0.08, 5)]
    made = spun([(13.6, -0.6), (14.0, 0.0), *rows, (0.2, 12.6)], sections)
    made = at(made, place, shapes.turn("x", side * 62.0) @ shapes.turn("z", rng.uniform(-12.0, 12.0)))
    join(found, DULL, tinted(made, (0.07, 0.055, 0.04), 0.3, rng, 0.0, 0.5))


def sacking(rng, found, along, side, top, long, wide, level):
    cells = (11, 6, 3)[level]
    x, y = grid_of(np.linspace(-wide / 2.0, wide / 2.0, cells), np.linspace(0.0, -long, cells))
    folds = 4.2 * np.sin(x / wide * rng.uniform(9.0, 14.0) + rng.uniform(0.0, 6.0)) * np.clip(-y / 25.0, 0.0, 1.0)
    hang = y * (1.0 + 0.08 * np.sin(x / wide * 5.0 + rng.uniform(0.0, 6.0)))
    out = 12.5 + folds + 3.0 * np.clip(-y / long, 0.0, 1.0)
    points = np.stack([along + x, top + hang, side * (150.0 - out)], axis=-1)
    made = sheet(points, np.stack([x, y], axis=-1) / 40.0, np.zeros((*x.shape, 0)), (0.0, 0.0, -side))
    made = tinted(made, CLOTH, 0.1, rng, 0.0, 0.55)
    made[..., 8:11] *= (0.75 + 0.25 * np.cos(made[..., 0:1] * shapes.METRE / wide * 11.0))
    join(found, DULL, made)


def notice(rng, found, along, side, up, level):
    out = 150.0 - 11.4
    x, y = grid_of(np.linspace(-17.0, 17.0, (9, 4, 2)[level]), np.linspace(-12.0, 12.0, (7, 3, 2)[level]))
    points = np.stack([along + x, up + y, np.full_like(x, side * out)], axis=-1)
    made = sheet(points, np.stack([x, y], axis=-1) / 40.0, np.zeros((*x.shape, 0)), (0.0, 0.0, -side))
    inside = (np.abs(made[..., 0] * shapes.METRE - along) < 11.5) & (np.abs(made[..., 1] * shapes.METRE - up) < 4.2)
    band = inside.all(axis=1, keepdims=True)
    color = np.where(band[..., None], np.asarray(ENAMEL_WHITE), np.asarray(ENAMEL_RED))
    made = tinted(made, (1.0, 1.0, 1.0), 1.0, rng, 0.42, 0.35)
    made[..., 8:11] = np.where((made[..., 11:12] > 0.75), color, made[..., 8:11] * 0.9 + 0.1 * color)
    join(found, GLOSS, at(made, [0.0, 0.0, 0.0], None))


def rope(rng, found, along, side, up, level):
    count = (40, 18, 8)[level]
    turns = 3.2
    angles = np.linspace(0.0, turns * 2.0 * math.pi, count)
    wide = 11.5 + 1.6 * np.sin(angles * 0.31)
    path = np.stack([along + wide * np.sin(angles), up - 12.0 - wide * np.cos(angles) * 1.25, side * (150.0 - 12.0 - 0.9 * angles / math.pi)], axis=-1)
    join(found, DULL, tinted(rod(path, 1.15, (5, 4, 3)[level]), ROPE, 0.1, rng, 0.0, 0.5))
    peg = wood.lying(spun([(1.6, 0.0), (1.4, 11.0)], 6), "z", [along, up, side * 146.0], 0.0, 0.0)
    peg = at(peg, [0.0, 0.0, -11.0 if side > 0 else 0.0])
    join(found, TIMBER, wood.toned(peg, [63, int(along) + 1000], "old"))


def offcuts(rng, found, along, side, level):
    made = []
    for order in range(3):
        one = wood.log(rng, rng.uniform(45.0, 85.0), rng.uniform(9.0, 14.0), (8, 6, 4)[level])
        made.append(wood.lying(one, "x", [along + rng.uniform(-20.0, 20.0), 5.0 + 9.0 * (order == 2), side * (136.0 - 11.0 * (order == 1))], rng.uniform(-9.0, 9.0), 0.0))
    join(found, TIMBER, wood.toned(np.concatenate(made), [65, int(along) + 1000], "bark"))
    plank = wood.board(rng, 118.0, 2.6, 15.0, 1)
    plank = at(plank, [along + 46.0, -1.0, side * 124.0], shapes.turn("x", -side * 11.0) @ shapes.turn("y", 90.0))
    join(found, TIMBER, wood.toned(plank, [66, int(along) + 1000], "sawn"))


def cable_along(side, start, end, hooks, level):
    path = []
    stops = [start, *hooks, end]
    for near, far in zip(stops, stops[1:]):
        for part in np.linspace(0.0, 1.0, (9, 5, 3)[level])[:-1]:
            sag = 9.0 * math.sin(math.pi * part) * min(1.0, (far - near) / 100.0)
            path.append([near + (far - near) * part, 183.0 - sag, side * 132.5])
    path.append([end, 183.0, side * 132.5])
    return path


def hooks_at(side, hooks):
    return [rod([[along, 184.5, side * 137.0], [along, 184.5, side * 132.0], [along, 181.5, side * 131.5]], 0.35, 4) for along in hooks]


def cable(spec, index, level):
    rng = np.random.default_rng([SEED, 71, index])
    hooks = (-100.0, 0.0, 100.0)
    made = [rod(cable_along(1.0, -HALF, HALF, hooks, level), 0.85, (6, 4, 3)[level])]
    if level < SMALL_FROM_LEVEL:
        made += hooks_at(1.0, hooks)
    return {IRON: tinted(np.concatenate(made), CABLE, 0.5, rng, 0.0, 0.2)}


def lamp(spec, index, level):
    rng = np.random.default_rng([SEED, 73, index])
    sections = (20, 12, 7)[level]
    top = spec["roofs"]["fits"]["press"]["level_cm"]
    profile = [(2.4, top - 1.0), (3.2, top - 4.0), (8.5, top - 8.5), (18.0, top - 13.0), (19.0, top - 13.6)]
    outside = spun(profile, sections)[:-sections]
    inside = spun([(out * 0.97, up - 0.5) for out, up in profile], sections)[:-sections][:, ::-1]
    inside[..., 3:6] *= -1.0
    found = {}
    join(found, GLOSS, tinted(outside, ENAMEL_DARK, 0.9, rng, 0.2, 0.3))
    join(found, GLOSS, tinted(inside, ENAMEL_WHITE, 0.6, rng, 0.1, 0.4))
    hooks = (-100.0, 100.0)
    over = [[6.0, top - 2.0 - 7.0 * math.sin(math.pi * part), 132.5 * part] for part in np.linspace(0.02, 1.0, (12, 6, 3)[level])]
    down = [[6.0 + 2.0 * part, top - 2.0 - (top - 185.0) * part, 132.5 + 1.5 * math.sin(math.pi * part)] for part in np.linspace(0.15, 1.0, 5)]
    run = cable_along(1.0, -HALF, HALF, (-100.0, 8.0, 100.0), level)
    made = [rod(over + down, 0.85, (6, 4, 3)[level]), rod(run, 0.85, (6, 4, 3)[level])]
    if level < SMALL_FROM_LEVEL:
        made += hooks_at(1.0, hooks)
    join(found, IRON, tinted(np.concatenate(made), CABLE, 0.5, rng, 0.0, 0.2))
    return joined(found)


def things(spec, index, level):
    rng = np.random.default_rng([SEED, 79, index])
    found = {}
    small = level < SMALL_FROM_LEVEL
    if index == 0:
        sleepers(rng, found, [79, index], (-104.0, -22.0, 92.0))
        offcuts(rng, found, 72.0, -1.0, level)
        spill(rng, found, 60.0, 150.0, -1.0, level)
        if small:
            rope(rng, found, 118.0, -1.0, 172.0, level)
    elif index == 1:
        sleepers(rng, found, [79, index], (-10.0, 62.0, 128.0))
        spill(rng, found, 72.0, 150.0, 1.0, level)
        spill(rng, found, -150.0, -96.0, -1.0, level)
        sacking(rng, found, 56.0, -1.0, 171.0, 82.0, 64.0, level)
        if small:
            spade(rng, found, (-22.0, 119.0), 1.0, level)
            lantern(rng, found, [8.0, 0.5, 127.0], level)
            tin(rng, found, [34.0, 0.2, 131.0], level)
            bottle(rng, found, [58.0, 4.2, 126.0], 24.0, level)
            notice(rng, found, -52.0, -1.0, 148.0, level)
            helmet(rng, found, [112.0, 158.0, -137.5], -1.0, level)
    else:
        sleepers(rng, found, [79, index], (-36.0, 30.0, 118.0))
        spill(rng, found, -150.0, -30.0, 1.0, level)
        if small:
            bottle(rng, found, [70.0, 4.2, 128.0], 140.0, level)
            tin(rng, found, [96.0, 0.2, 133.0], level)
    return joined(found)


def piece(spec, name, level):
    parts = name.split("_")[1:]
    index = ord(parts[-1]) - ord("a")
    if parts[:2] == ["road", "things"]:
        return things(spec, index, level)
    if parts[:2] == ["hung", "lamp"]:
        return lamp(spec, index, level)
    if parts[:2] == ["hung", "cable"]:
        return cable(spec, index, level)
    raise ValueError(f"no piece is called {name}")
