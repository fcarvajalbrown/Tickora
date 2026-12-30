import math
import sys
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import forms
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
NOTICE = "road_notice"
SCAN = "scan_"
BOARD_FACE_CM = 138.5
PLAIN = {GLOSS: {"color": [1.0, 1.0, 1.0], "rough": 0.16}, DULL: {"color": [1.0, 1.0, 1.0], "rough": 0.95}}
NOTICE_CM = (34.0, 24.0)
NOTICE_PIXELS_A_CM = 15
NOTICE_WORDS = ("PELIGRO", "PROHIBIDO FUMAR")
NOTICE_RED = (96, 38, 30)
NOTICE_WHITE = (172, 165, 144)
NOTICE_INK = (52, 22, 18)
NOTICE_RUST = (112, 74, 50)
NOTICE_MEMBERS = {"color": [1.0, 1.0, 1.0], "color_picture": f"textures/{NOTICE}.jpg", "rough": 0.6}
STROKES = {
    "A": (((0, 6), (0, 1), (1, 0), (3, 0), (4, 1), (4, 6)), ((0, 3), (4, 3))),
    "B": (((0, 3), (3, 3), (4, 2), (4, 1), (3, 0), (0, 0), (0, 6), (3, 6), (4, 5), (4, 4), (3, 3)),),
    "D": (((0, 0), (3, 0), (4, 1), (4, 5), (3, 6), (0, 6), (0, 0)),),
    "E": (((4, 0), (0, 0), (0, 6), (4, 6)), ((0, 3), (3, 3))),
    "F": (((4, 0), (0, 0), (0, 6)), ((0, 3), (3, 3))),
    "G": (((4, 1), (3, 0), (1, 0), (0, 1), (0, 5), (1, 6), (3, 6), (4, 5), (4, 3), (2, 3)),),
    "H": (((0, 0), (0, 6)), ((4, 0), (4, 6)), ((0, 3), (4, 3))),
    "I": (((2, 0), (2, 6)),),
    "L": (((0, 0), (0, 6), (4, 6)),),
    "M": (((0, 6), (0, 0), (2, 3), (4, 0), (4, 6)),),
    "O": (((1, 0), (3, 0), (4, 1), (4, 5), (3, 6), (1, 6), (0, 5), (0, 1), (1, 0)),),
    "P": (((0, 6), (0, 0), (3, 0), (4, 1), (4, 2), (3, 3), (0, 3)),),
    "R": (((0, 6), (0, 0), (3, 0), (4, 1), (4, 2), (3, 3), (0, 3)), ((2, 3), (4, 6))),
    "U": (((0, 0), (0, 5), (1, 6), (3, 6), (4, 5), (4, 0)),),
}
HALF = 150.0
BOARD_STYLES = (("sawn", 0.17), ("old", 0.52), ("tarred", 0.26), ("new", 0.05))
BOARD_SHADE = 0.8
BOARD_TONE_SPREAD = 0.3
BOARD_DARK = 0.45
BOARD_COAL_TO_CM = (8.0, 115.0)
BOARD_COAL = 0.5
SLEEPER_SHADE = 0.8
SLEEPER_SUNK_CM = 7.0
SPLIT_END_CM = 9.0
RAIL_ENDS_CM = (1.0, 3.5)
RAIL_SPLIT_CM = (4.0, 5.0)
FALLEN_SPLIT_CM = (5.0, 3.5)
RAIL_ROWS = 2
LAGGING_STYLES = (("old", 0.55), ("tarred", 0.3), ("sawn", 0.15))
WIDTHS_CM = ((8.0, 13.0, 0.28), (14.0, 22.0, 0.47), (23.0, 31.0, 0.25))
LOST = 0.1
BROKEN = 0.1
ROTTEN = 0.09
BACK_CM = (-7.0, -24.0)
BACK_BEDS_CM = (31.0, 58.0, 93.0, 127.0, 156.0, 188.0)
BACK_DEPTHS_CM = (0.0, 4.5, 1.5, 7.0, 2.0, 5.5, 0.0)
BACK_LIP_CM = 1.6
BACK_PICTURE_CM = 150.0
PORCELAIN = (0.3, 0.29, 0.26)
HOOK_IRON = (0.06, 0.05, 0.045)
LINE_OUT_CM = 6.5
LINE_BOX_CM = (7.6, 7.2)
LINE_BOX_BEYOND_CM = 4.2
LINE_BOX_BACK_CM = -0.8
LINE_BOX_LIP_CM = 1.1
LINE_LID_CM = 1.0
LINE_PANEL_CM = (1.5, 0.7)
LINE_SCREW_CM = (0.55, 0.45, 1.1)
LINE_GLAND_CM = ((1.35, 0.0), (1.35, 1.1), (0.95, 1.5), (0.9, 2.8), (0.5, 3.1))
LINE_IN_THE_BOX_CM = 4.2
BOX_PAINT = (0.028, 0.03, 0.028)
BOX_LID_PAINT = (0.05, 0.055, 0.05)
BOX_PANEL_PAINT = (0.11, 0.118, 0.105)
BOX_WORN_PAINT = (0.24, 0.23, 0.2)
BOX_WORN_CM = 0.35
SCREW_PAINT = (0.05, 0.043, 0.038)
RUSTY = "rail_iron"
RUSTY_TILE_M = 0.4
LINE_ENDS_CM = HALF - 4.0
LINE_BEFORE_A_JOINT_CM = 121.0
LAGGING_OVER_CM = 9.0
LEAST_BOARD_CM = 0.8
SMALL_FROM_LEVEL = 2
SECTIONS = (12, 8, 5)
ENAMEL_RED = (0.14, 0.01, 0.008)
ENAMEL_WHITE = (0.32, 0.31, 0.26)
ENAMEL_DARK = (0.03, 0.05, 0.04)
ROPE = (0.13, 0.1, 0.065)
GLASS = (0.012, 0.03, 0.015)
RUST = (0.3, 0.17, 0.1)
CABLE = (0.035, 0.032, 0.03)
HEAP_OUT_CM = 34.0
FINES_SHADE = 0.1
COAL_LUMPS = (30, 5, 0)
COAL_SHADE = (0.1, 0.26)
GROUND_FAR_CM = (0.0, 20.0, 45.0, 150.0)
GROUND_HIGH_CM = (10.0, 5.0, 0.6, 0.0)
SPLINTER_STYLES = ("old", "sawn", "old", "tarred", "new")
RAIL_SHADE = 0.85
HANDLED_SHADE = 0.75
HANDLE_GREY = (0.7, 0.12)
HANDLE_SHADE = 0.32
WOODEN_BELOW_M = {"sledge": 0.14, "pick": 0.6}
HANDLED_COAL = (0.25, 0.8)
HANDLED_COAL_SHADE = 0.5
HANDLED_BLOTS_CM = (14.0, 27.0, 46.0)
HANDLED_ROWS = (4, 1, 1)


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
    heights = np.linspace(-4.0, 252.0, (9, 4, 3)[level])
    lips = [] if level else [bed for bed in BACK_BEDS_CM]
    heights = np.array(sorted([*heights, *lips, *[bed + BACK_LIP_CM for bed in lips]]))
    z, y = grid_of(np.linspace(-HALF, HALF, (17, 5, 3)[level]), heights)
    points = np.stack([np.zeros_like(z), y, z], axis=-1)
    lumps = blots(rng, points / shapes.METRE, (18.0, 31.0, 55.0, 90.0))
    points[..., 0] = BACK_CM[0] + (BACK_CM[1] - BACK_CM[0]) * walls.eased(lumps, -1.0, 1.2)
    shale = walls.eased(blots(rng, points / shapes.METRE, (40.0, 70.0)), 0.1, 1.0)
    shade = 0.55 * (1.0 - 0.5 * walls.eased(lumps, -0.2, 1.2))
    dust = np.zeros_like(shade)
    if lips:
        band = np.searchsorted(np.array(lips) + BACK_LIP_CM / 2.0, y)
        deep = np.array(BACK_DEPTHS_CM)[band] * (1.0 + 0.4 * np.sin(z / 47.0 + 1.7 * band))
        points[..., 0] -= deep
        proud = np.array(BACK_DEPTHS_CM)[band] < 3.0
        shale = np.where(proud, np.maximum(shale, 0.75), 0.35 * shale)
        for bed in lips:
            under = np.isclose(y, bed)
            over = np.isclose(y, bed + BACK_LIP_CM)
            step = np.where(over, deep, 0.0).sum(axis=1, keepdims=True) - np.where(under, deep, 0.0).sum(axis=1, keepdims=True)
            dust = np.where(under, np.clip(step / 4.0, 0.0, 1.0) * 0.6, dust)
            shade = np.where(over, shade * (1.0 - 0.5 * np.clip(step / 4.0, 0.0, 1.0)), shade)
            shade = np.where(under, shade * (1.0 - 0.5 * np.clip(-step / 4.0, 0.0, 1.0)), shade)
    paint = np.stack([0.75 * (1.0 - shale), 0.7 * shale, dust, shade], axis=-1)
    tile = 300.0 if level else BACK_PICTURE_CM
    made = forms.relaid(sheet(points, np.stack([z, -y], axis=-1) / tile, paint, (1.0, 0.0, 0.0)), 0, tile)
    if lips:
        made[..., 3:6] = glb.unit(made[..., 3:6] * 0.35 + shapes.flat_normals(made[..., :3])[:, None, :] * 0.65)
    return made


def quiet(boards):
    shade = boards[..., 11]
    middle = float(np.median(shade))
    coal = BOARD_COAL * (1.0 - walls.eased(boards[..., 1] * shapes.METRE, *BOARD_COAL_TO_CM))
    boards[..., 11] = np.clip((middle + (shade - middle) * BOARD_TONE_SPREAD) * BOARD_DARK * (1.0 - coal), 0.03, 1.0)
    for picture in (8, 9):
        share = float(np.median(boards[..., picture]))
        boards[..., picture] = np.clip(share + (boards[..., picture] - share) * BOARD_TONE_SPREAD, 0.03, 1.0)
    boards[..., 10] = np.clip(np.maximum(boards[..., 10], coal), 0.03, 1.0)
    return boards


def rail_board(rng, ends, long_cm, wide_cm, thick_cm, level, split_cm=(0.0, 0.0)):
    if level:
        return wood.board(rng, long_cm, wide_cm, thick_cm, 1)
    wide_cm = wide_cm * rng.uniform(0.9, 1.1)
    edge = [ends.uniform(*wood.EDGE_WEAR) * min(wide_cm, thick_cm) ** 0.6 for _ in range(4)]
    made = wood.worn(ends, long_cm, wide_cm, thick_cm, RAIL_ROWS, edge, ends.uniform(*RAIL_ENDS_CM), ends.uniform(-2.0, 2.0), split_cm)
    part = made[..., 1] / (long_cm / shapes.METRE)
    made[..., 2] += rng.uniform(-0.012, 0.012) * np.sin(math.pi * part)
    made[..., 0] += rng.uniform(-0.01, 0.01) * part
    return made


def boards_wall(spec, index, level):
    rng = np.random.default_rng([SEED, 17, index])
    ends = np.random.default_rng([SEED, 23, index])
    groups, rails, along = {}, {}, -HALF
    rows = (3, 1, 1)[level]
    while along < HALF:
        wide = min(width(rng), HALF - along)
        gap = rng.uniform(0.3, 3.4)
        roll, style = rng.uniform(), pick(rng, BOARD_STYLES)
        inside = -125.0 < along < 112.0 and level != timber.FAR_LEVEL
        if wide - gap > 1.0 and not (inside and roll < LOST):
            foot, long = 0.0, 252.0 - (rng.uniform(0.0, 26.0) if rng.uniform() < 0.3 else 0.0)
            if inside and roll < LOST + BROKEN:
                long = rng.uniform(70.0, 185.0)
            elif inside and roll < LOST + BROKEN + ROTTEN:
                foot = rng.uniform(14.0, 62.0)
                long -= foot
            is_broken = inside and LOST <= roll < LOST + BROKEN
            is_rotten = inside and LOST + BROKEN <= roll < LOST + BROKEN + ROTTEN
            split = (SPLIT_END_CM * is_rotten, SPLIT_END_CM * is_broken) if level == 0 else (0.0, 0.0)
            one = wood.board(rng, long, wood.BOARD_THICK_CM * rng.uniform(0.8, 1.6), wide - gap, rows - any(split), split)
            lean = shapes.turn("x", rng.uniform(-2.4, 2.4)) @ shapes.turn("z", rng.uniform(-1.0, 0.4))
            groups.setdefault(style, []).append(at(one, [2.5 + rng.uniform(-0.8, 1.8), foot - 2.0, along + wide / 2.0], lean))
        along += wide
    for up in (rng.uniform(44.0, 72.0), rng.uniform(146.0, 180.0)):
        whole = rng.uniform() < 0.7 or level == timber.FAR_LEVEL
        long = 301.0 if whole else rng.uniform(120.0, 230.0)
        start = -150.5 if whole or rng.uniform() < 0.5 else 150.5 - long
        split = (RAIL_SPLIT_CM[0] * (start > -150.0), RAIL_SPLIT_CM[1] * (start + long < 150.0))
        rail = rail_board(rng, ends, long, 4.0, rng.uniform(8.0, 14.0), level, split)
        rails.setdefault(pick(rng, BOARD_STYLES), []).append(at(rail, [5.8, up, start], shapes.turn("x", 90.0 + rng.uniform(-2.2, 2.2))))
    if level != timber.FAR_LEVEL and rng.uniform() < 0.6:
        slipped = rail_board(rng, ends, rng.uniform(90.0, 150.0), 2.6, rng.uniform(11.0, 18.0), level, RAIL_SPLIT_CM)
        rails.setdefault("old", []).append(at(slipped, [7.4, rng.uniform(4.0, 40.0), rng.uniform(-90.0, 60.0)], shapes.turn("x", rng.uniform(8.0, 24.0) * rng.choice([-1.0, 1.0]))))
    boards = wooden(groups, [17, index])
    first_rail = len(boards)
    boards = np.concatenate([boards, wooden(rails, [19, index])])
    boards[..., 11] *= BOARD_SHADE
    boards = quiet(boards)
    boards[first_rail:] = handled(boards[first_rail:], [19, index])
    boards[..., 0] = np.minimum(boards[..., 0], spec["rules"]["wall_reach_cm"] / shapes.METRE)
    found = {TIMBER: [boards]}
    if level == timber.FAR_LEVEL:
        back = np.array([[-7.0, -4.0, -HALF], [-7.0, 252.0, -HALF], [-7.0, 252.0, HALF], [-7.0, -4.0, HALF]]) / shapes.METRE
        dark = np.concatenate([back[[[0, 1, 2], [0, 2, 3]]], np.broadcast_to([1.0, 0.0, 0.0], (2, 3, 3)), np.zeros((2, 3, 2)), np.broadcast_to([0.03, 0.03, 1.0, 0.03], (2, 3, 4))], axis=-1)
        found[TIMBER].append(dark)
        return joined(found)
    packing = []
    for _ in range((3, 2)[level]):
        pole = wood.log(rng, rng.uniform(140.0, 300.0), rng.uniform(7.0, 11.0), (5, 4)[level])
        packing.append(wood.lying(pole, "z", [-4.0 + rng.uniform(-1.5, 1.0), rng.uniform(20.0, 235.0), rng.uniform(-60.0, 60.0)], rng.uniform(-3.0, 3.0), 0.0))
    behind = wood.toned(np.concatenate(packing), [18, index], "bark")
    behind[..., 0] = np.minimum(behind[..., 0], 0.0)
    found[TIMBER].append(behind)
    found[SEAM] = [rock_back(rng, level)]
    return joined(found)


def lagging(spec, seed, level, top_cm=0.0):
    rng = np.random.default_rng([SEED, 29, *seed])
    groups, across = {}, -HALF
    spans = ((-150.0, -96.0), (-104.0, 4.0), (-4.0, 104.0), (96.0, 150.0))
    while across < HALF:
        wide = min(width(rng), HALF - across)
        gap = min(rng.uniform(0.4, 4.2), wide - LEAST_BOARD_CM)
        style = pick(rng, LAGGING_STYLES)
        round_one = rng.uniform() < 0.28
        runs = spans if rng.uniform() < 0.5 else ((-150.0, 4.0), (-4.0, 150.0))
        for start, end in runs if level != timber.FAR_LEVEL else ((-150.0, 150.0),):
            if level != timber.FAR_LEVEL and rng.uniform() < 0.06 and -120.0 < across < 100.0:
                continue
            long = end - start
            if round_one:
                one = wood.log(rng, long, min(wide - gap, 11.0), (12, 5, 4)[level], 1, (wood.LOG_WORN_CM, 0.0, 0.0)[level])
            else:
                one = wood.board(rng, long, wide - gap, rng.uniform(2.4, 5.2), (2, 1, 1)[level])
            sag = rng.uniform(0.0, 4.5) if long > 60.0 else 0.0
            part = one[..., 1] / (long / shapes.METRE)
            one[..., 2] -= sag / shapes.METRE * np.sin(math.pi * part)
            lift = top_cm + rng.uniform(-1.6, 2.6) + (5.0 if round_one else 0.0)
            groups.setdefault(style, []).append(at(wood.lying(one, "x", [0.0, 0.0, 0.0], rng.uniform(-2.0, 2.0), 0.0), [start, lift, across + wide / 2.0]))
        across += wide
    found = {TIMBER: [wooden(groups, [29, *seed])]}
    x, z = grid_of(np.linspace(-HALF, HALF, (5, 3, 2)[level]), np.linspace(-HALF, HALF, (5, 3, 2)[level]))
    points = np.stack([x, np.zeros_like(x), z], axis=-1)
    lumps = blots(rng, points / shapes.METRE, (30.0, 55.0, 90.0))
    lumps = lumps * walls.eased(np.minimum(HALF - np.abs(x), HALF - np.abs(z)), 0.0, 60.0)
    points[..., 1] = top_cm + LAGGING_OVER_CM + 5.0 * lumps
    paint = np.stack([np.full_like(x, 0.8), 0.3 * walls.eased(lumps, 0.0, 1.0), np.zeros_like(x), np.full_like(x, 0.3)], axis=-1)
    found[SEAM] = [sheet(points, np.stack([x, z], axis=-1) / 300.0, paint, (0.0, -1.0, 0.0))]
    return joined(found)


def sleepers(rng, found, key, places, level):
    made = []
    for along in places:
        long = rng.uniform(100.0, 122.0) * (0.55 if rng.uniform() < 0.25 else 1.0)
        one = wood.board(rng, long, rng.uniform(11.0, 15.0), 8.0, (2, 1, 1)[level])
        one = wood.lying(one, "z", [0.0, 0.0, 0.0], rng.uniform(-9.0, 9.0), long)
        made.append(at(one, [along + rng.uniform(-9.0, 9.0), rng.uniform(-6.6, -6.0) - SLEEPER_SUNK_CM, rng.uniform(-12.0, 12.0)], shapes.turn("x", rng.uniform(-1.5, 1.5))))
    toned = wood.toned(np.concatenate(made), [*key, 1], "old")
    toned[..., 11] *= SLEEPER_SHADE
    join(found, TIMBER, toned)


def spill(rng, found, start, end, side, level):
    cells = (22, 12, 5)[level]
    x, out = grid_of(np.linspace(start, end, cells), np.linspace(0.0, HEAP_OUT_CM, (7, 5, 3)[level]))
    points = np.stack([x, np.zeros_like(x), side * (147.0 - out)], axis=-1)
    lumps = blots(rng, points / shapes.METRE, (9.0, 17.0, 33.0))

    def high(along, away, rough=0.0):
        ends = np.sin(math.pi * np.clip((along - start) / (end - start), 0.0, 1.0)) ** 0.6
        return np.maximum(-1.0, 7.0 * ends + 30.0 * (1.0 - away / HEAP_OUT_CM) ** 1.3 * ends * (1.0 + 0.35 * rough) - 1.0)

    points[..., 1] = high(x, out, lumps)
    paint = np.stack([np.full_like(x, 0.12), np.full_like(x, 0.88), np.zeros_like(x), FINES_SHADE * (1.0 + 0.3 * lumps)], axis=-1)
    join(found, SEAM, sheet(points, np.stack([x, out], axis=-1) / 60.0, np.clip(paint, 0.0, 1.0), (0.0, 1.0, 0.0)))
    for _ in range(round(COAL_LUMPS[level] * (end - start) / 100.0)):
        size = rng.uniform(2.2, 6.5) * (1.9 if rng.uniform() < 0.12 else 1.0)
        along, away = rng.uniform(start + 4.0, end - 4.0), HEAP_OUT_CM * rng.uniform(0.0, 1.0) ** 0.7
        sections = (5, 4, 3)[level]
        rough = lambda far, up, angles: far * rng.uniform(0.6, 1.3, len(angles))
        lump = shapes.lathe([(size * 0.7 / shapes.METRE, 0.0), (size / shapes.METRE, size * 0.5 / shapes.METRE), (size * 0.45 / shapes.METRE, size * 1.05 / shapes.METRE)], sections, 0.3, 12.0, rough)
        lump = at(lump, [along, float(high(along, away)) - size * 0.25, side * (147.0 - away)], shapes.turn("y", rng.uniform(0.0, 360.0)) @ shapes.turn("x", rng.uniform(-35.0, 35.0)) @ shapes.turn("z", rng.uniform(-35.0, 35.0)))
        flat = shapes.flat_normals(lump[..., :3])
        lump[..., 3:6] = flat[:, None, :]
        join(found, SEAM, np.concatenate([lump, np.broadcast_to([1.0, 0.0, 0.0, rng.uniform(*COAL_SHADE)], (*lump.shape[:2], 4))], axis=-1))


def leaned(scans, found, name, level, along, side, lean=0.0, yaw=0.0, upside_down=False, size=1.0, out_cm=None):
    turn = shapes.turn("x", -side * lean) @ shapes.turn("y", yaw) @ (shapes.turn("z", 180.0) if upside_down else np.eye(3))
    whole = scans(name, level)
    if whole is None:
        return
    made = shapes.moved(whole, turn * size)
    made[..., 3:6] = glb.unit(made[..., 3:6])
    made[..., 1] -= made[..., 1].min() + 0.006
    reach = BOARD_FACE_CM if out_cm is None else out_cm
    made[..., 2] += side * reach / shapes.METRE - (made[..., 2].max() if side > 0 else made[..., 2].min())
    made[..., 0] += along / shapes.METRE - (made[..., 0].max() + made[..., 0].min()) / 2.0
    if name in WOODEN_BELOW_M:
        handle = (whole[..., 1] < WOODEN_BELOW_M[name]).all(axis=1)
        join(found, TIMBER, handle_of_wood(made[handle], [73, int(along) + 1000]))
        made = made[~handle]
    join(found, SCAN + name, made)


def handle_of_wood(corners, key):
    toned = wood.toned(corners, key, "old")
    blots = grime.blotches(np.random.default_rng([SEED, 74, *key]), toned[..., :3], HANDLED_BLOTS_CM)
    toned[..., 8:10] = HANDLE_GREY
    toned[..., 10] = 0.1 + 0.3 * walls.eased(blots, -0.8, 1.0)
    toned[..., 11] = HANDLE_SHADE * (1.0 - 0.35 * walls.eased(blots, -0.8, 1.0))
    return toned


def bottle(rng, found, place, yaw, level):
    made = spun([(3.4, 0.0), (3.7, 1.0), (3.7, 13.0), (2.6, 16.5), (1.4, 19.0), (1.3, 24.0), (1.7, 24.4), (1.7, 25.4)], SECTIONS[level])
    made = at(made, place, shapes.turn("y", yaw) @ shapes.turn("x", 90.0))
    join(found, GLOSS, tinted(made, GLASS, 1.0, rng, 0.0, 0.35))


def lettered(draw, words, left, top, wide, high, ink, thick):
    step = wide / (len(words) * 6.0 - 2.0)
    for place, letter in enumerate(words):
        for stroke in STROKES.get(letter, ()):
            points = [(left + (place * 6.0 + x) * step, top + y * high / 6.0) for x, y in stroke]
            draw.line(points, fill=ink, width=thick, joint="curve")
            for x, y in (points[0], points[-1]):
                draw.ellipse((x - thick / 2.0, y - thick / 2.0, x + thick / 2.0, y + thick / 2.0), fill=ink)


def cloud(rng, size, cells):
    from PIL import Image

    small = Image.fromarray(rng.integers(0, 256, (cells * size[1] // size[0] + 2, cells + 2), dtype=np.uint8))
    return np.asarray(small.resize(size, Image.BICUBIC), dtype=np.float64) / 255.0


def notice_picture():
    from PIL import Image, ImageDraw, ImageFilter

    wide, high = (round(value * NOTICE_PIXELS_A_CM) for value in NOTICE_CM)
    rng = np.random.default_rng([SEED, 97])
    image = Image.new("RGB", (wide, high), NOTICE_RED)
    draw = ImageDraw.Draw(image)
    edge = round(0.9 * NOTICE_PIXELS_A_CM)
    draw.rectangle((edge, edge, wide - edge, high - edge), outline=NOTICE_WHITE, width=round(0.25 * NOTICE_PIXELS_A_CM))
    lettered(draw, NOTICE_WORDS[0], wide * 0.2, high * 0.14, wide * 0.6, high * 0.25, NOTICE_WHITE, round(0.62 * NOTICE_PIXELS_A_CM))
    draw.rectangle((wide * 0.08, high * 0.5, wide * 0.92, high * 0.84), fill=NOTICE_WHITE)
    lettered(draw, NOTICE_WORDS[1], wide * 0.115, high * 0.58, wide * 0.77, high * 0.18, NOTICE_INK, round(0.36 * NOTICE_PIXELS_A_CM))
    paint = np.asarray(image.filter(ImageFilter.GaussianBlur(0.8)), dtype=np.float64) / 255.0
    x, y = np.meshgrid(np.linspace(-1.0, 1.0, wide), np.linspace(-1.0, 1.0, high))
    rim = np.maximum(np.abs(x), np.abs(y)) ** 6
    worn = cloud(rng, (wide, high), 9) * 0.6 + cloud(rng, (wide, high), 31) * 0.4
    chipped = np.clip((worn + 0.45 * rim - 0.8) / 0.05, 0.0, 1.0)
    rust = np.asarray(NOTICE_RUST) / 255.0 * (0.55 + 0.6 * cloud(rng, (wide, high), 60))[..., None]
    paint = paint + (rust - paint) * chipped[..., None]
    for at in ((0.07, 0.1), (0.93, 0.1)):
        away = np.hypot((x + 1.0) / 2.0 - at[0], ((y + 1.0) / 2.0 - at[1]) * high / wide)
        run = np.exp(-(((x + 1.0) / 2.0 - at[0]) / 0.012) ** 2) * np.clip(((y + 1.0) / 2.0 - at[1]) * 3.0, 0.0, 1.0) * np.clip(1.6 - ((y + 1.0) / 2.0 - at[1]) * 2.2, 0.0, 1.0)
        paint = paint + (rust - paint) * np.clip(0.7 * run, 0.0, 1.0)[..., None]
        paint = paint * (1.0 - 0.85 * (away < 0.012))[..., None]
    dust = 0.52 + 0.3 * cloud(rng, (wide, high), 5) - 0.16 * np.clip(y, 0.0, 1.0) - 0.1 * cloud(rng, (wide, high), 80)
    streaks = 1.0 - 0.25 * cloud(rng, (wide, 8), 70).mean(axis=0, keepdims=True) * np.clip(y + 0.6, 0.0, 1.0)
    return np.clip(paint * dust[..., None] * streaks[..., None], 0.0, 1.0)


def notice(rng, found, along, side, up, level):
    out = 150.0 - 11.4
    half = (NOTICE_CM[0] / 2.0, NOTICE_CM[1] / 2.0)
    x, y = grid_of(np.linspace(-half[0], half[0], (5, 3, 2)[level]), np.linspace(-half[1], half[1], (4, 3, 2)[level]))
    bent = 0.5 * np.sin(x * 0.21 + 1.0) * np.cos(y * 0.17)
    lean = shapes.turn("z", 2.6)[:2, :2]
    turned = np.stack([x, y], axis=-1) @ lean.T
    points = np.stack([along + turned[..., 0], up + turned[..., 1], side * (out + bent)], axis=-1)
    uv = np.stack([0.5 - side * x / NOTICE_CM[0], 0.5 - y / NOTICE_CM[1]], axis=-1)
    made = sheet(points, uv, np.zeros((*x.shape, 0)), (0.0, 0.0, -side))
    join(found, NOTICE, tinted(made, (1.0, 1.0, 1.0), 0.45))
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


def ground(across):
    return float(np.interp(150.0 - abs(across), GROUND_FAR_CM, GROUND_HIGH_CM))


def flat(rng, long, wide, thick, place, yaw, style, seed, split_cm=(0.0, 0.0)):
    one = wood.board(rng, long, wide, thick, 2, split_cm) if any(split_cm) else wood.prism(long, wide, thick)
    one[..., 1] -= long / 2.0 / shapes.METRE
    tilt = shapes.turn("y", yaw) @ shapes.turn("z", rng.uniform(-2.0, 2.0)) @ shapes.turn("x", 90.0)
    return wood.toned(at(one, [place[0], ground(place[1]) + thick / 2.0, place[1]], tilt), seed, style)


def splinters(rng, found, along, side, level, count, reach=(8.0, 70.0)):
    if level:
        return
    made = []
    for order in range(count):
        out = 138.0 - rng.uniform(*reach) * rng.uniform(0.3, 1.0)
        place = [along + rng.normal(0.0, 24.0), side * out]
        style = SPLINTER_STYLES[order % len(SPLINTER_STYLES)]
        made.append(flat(rng, rng.uniform(9.0, 44.0), rng.uniform(1.6, 6.5), rng.uniform(0.8, 2.2), place, rng.uniform(0.0, 180.0), style, [67, int(along) + 1000, order]))
    join(found, TIMBER, np.concatenate(made))


def handled(toned, key):
    blots = grime.blotches(np.random.default_rng([SEED, 71, *key]), toned[..., :3], HANDLED_BLOTS_CM)
    coal = HANDLED_COAL[0] + (HANDLED_COAL[1] - HANDLED_COAL[0]) * walls.eased(blots, -1.0, 1.0)
    toned[..., 11] = np.clip(toned[..., 11] * HANDLED_SHADE * (1.0 - HANDLED_COAL_SHADE * coal), 0.03, 1.0)
    toned[..., 10] = np.clip(np.maximum(toned[..., 10], coal), 0.03, 1.0)
    return toned


def fallen(rng, found, along, side, out, yaw, long, level, style="old"):
    join(found, TIMBER, handled(flat(rng, long, rng.uniform(11.0, 17.0), 2.4, [along, side * (138.0 - out)], yaw, style, [68, int(along) + 1000], (0.0, 0.0) if level else FALLEN_SPLIT_CM), [68, int(along) + 1000]))


def rail_on(rng, found, along, side, up, long, level, style):
    one = wood.board(rng, long, rng.uniform(11.0, 13.5), 3.6, HANDLED_ROWS[level])
    one[..., 1] -= long / 2.0 / shapes.METRE
    toned = wood.toned(at(one, [along, up, side * (BOARD_FACE_CM - 4.4)], shapes.turn("x", rng.uniform(-2.0, 2.0)) @ shapes.turn("z", 90.0 + rng.uniform(-1.6, 1.6))), [69, int(along) + 1000], style)
    toned[..., 11] *= RAIL_SHADE
    join(found, TIMBER, handled(toned, [69, int(along) + 1000]))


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
    profile = [(2.4, top - 1.0), (3.0, top - 6.0), (7.5, top - 11.5), (16.5, top - 18.0), (17.5, top - 18.8)]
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


def things(spec, index, level, scans):
    rng = np.random.default_rng([SEED, 79, index])
    found = {}
    small = level < SMALL_FROM_LEVEL
    if index == 0:
        sleepers(rng, found, [79, index], (-104.0, -22.0, 92.0), level)
        offcuts(rng, found, 72.0, -1.0, level)
        spill(rng, found, 60.0, 150.0, -1.0, level)
        if small:
            rope(rng, found, 118.0, -1.0, 172.0, level)
            leaned(scans, found, "sledge", level, -58.0, 1.0, 13.0, 70.0, True)
            leaned(scans, found, "bucket", level, -96.0, 1.0, 0.0, 40.0, False, 0.72, 132.0)
            if level == 0:
                bottle(rng, found, [-124.0, ground(118.0) + 3.7, 118.0], 62.0, level)
                bottle(rng, found, [-112.0, ground(101.0) + 3.7, 101.0], 151.0, level)
            leaned(scans, found, "can", level, -74.0, 1.0, 86.0, 215.0, False, 1.0, 112.0)
            splinters(rng, found, -84.0, 1.0, level, 7)
    elif index == 1:
        sleepers(rng, found, [79, index], (-10.0, 62.0, 128.0), level)
        spill(rng, found, 72.0, 150.0, 1.0, level)
        spill(rng, found, -150.0, -96.0, -1.0, level)
        if small:
            leaned(scans, found, "spade", level, -22.0, 1.0, 15.0, 12.0)
            leaned(scans, found, "lantern", level, 8.0, 1.0, 0.0, 250.0, False, 1.0, 132.0)
            leaned(scans, found, "can", level, 34.0, 1.0, 0.0, 30.0, False, 1.0, 134.0)
            bottle(rng, found, [58.0, 4.2, 126.0], 24.0, level)
            notice(rng, found, -52.0, -1.0, 148.0, level)
            leaned(scans, found, "pick", level, 96.0, -1.0, 17.0, 82.0, True)
            leaned(scans, found, "can", level, 52.0, 1.0, 88.0, 305.0, False, 1.0, 104.0)
            if level == 0:
                bottle(rng, found, [18.0, ground(109.0) + 3.7, 109.0], 96.0, level)
            fallen(rng, found, 2.0, 1.0, 46.0, 63.0, 128.0, level)
            splinters(rng, found, 26.0, 1.0, level, 9, (10.0, 95.0))
            fallen(rng, found, 70.0, -1.0, 30.0, 104.0, 92.0, level, "sawn")
            splinters(rng, found, 82.0, -1.0, level, 6)
            rail_on(rng, found, -4.0, 1.0, 147.0, 236.0, level, "old")
    else:
        sleepers(rng, found, [79, index], (-36.0, 30.0, 118.0), level)
        spill(rng, found, -150.0, -30.0, 1.0, level)
        if small:
            bottle(rng, found, [70.0, 4.2, 128.0], 140.0, level)
            leaned(scans, found, "can", level, 96.0, 1.0, 84.0, 140.0, False, 1.0, 126.0)
            leaned(scans, found, "bucket", level, 24.0, -1.0, 0.0, 200.0, False, 0.72, 132.0)
    return joined(found)


def rusty(corners, color, rng, rust, shine=0.12):
    made = tinted(corners, color, shine, rng, rust, 0.5)
    made[..., 6:8] = shapes.box_uv(made[..., :3], RUSTY_TILE_M)
    return made


def block(low, high):
    low, high = np.asarray(low, dtype=float), np.asarray(high, dtype=float)
    size = high - low
    return at(wood.prism(size[1], size[0], size[2]), [(low[0] + high[0]) / 2.0, low[1], (low[2] + high[2]) / 2.0])


def cable_box(rng, middle, inward, lines, level):
    wide, deep = LINE_BOX_CM
    foot, top = min(lines) - LINE_BOX_BEYOND_CM, max(lines) + LINE_BOX_BEYOND_CM
    face, near, far = LINE_BOX_BACK_CM + wide, middle + inward * deep / 2.0, middle - inward * deep / 2.0
    wall = near - inward * LINE_BOX_LIP_CM
    body = block([LINE_BOX_BACK_CM, foot + LINE_BOX_LIP_CM, min(wall, far)], [face, top - LINE_BOX_LIP_CM, max(wall, far)])
    lid = block([face, foot, min(near, far)], [face + LINE_LID_CM, top, max(near, far)])
    made = [rusty(body, BOX_PAINT, rng, 0.62), rusty(lid, BOX_LID_PAINT, rng, 0.5)]
    if level:
        return made
    rim, proud = LINE_PANEL_CM
    front, inner = face + LINE_LID_CM, near - inward * rim
    made.append(rusty(block([front, foot + rim, min(inner, far)], [front + proud, top - rim, max(inner, far)]), BOX_PANEL_PAINT, rng, 0.42))
    edge = front + 0.08
    for low, high_up in ((foot, foot + BOX_WORN_CM), (top - BOX_WORN_CM, top)):
        made.append(rusty(block([edge - 0.3, low, min(near, far)], [edge, high_up, max(near, far)]), BOX_WORN_PAINT, rng, 0.5))
    made.append(rusty(block([edge - 0.3, foot, min(near, near - inward * BOX_WORN_CM)], [edge, top, max(near, near - inward * BOX_WORN_CM)]), BOX_WORN_PAINT, rng, 0.5))
    out, high, in_from_edge = LINE_SCREW_CM
    lying = shapes.turn("z", -90.0)
    for up in (foot + in_from_edge, top - in_from_edge):
        screw = spun([(out, 0.0), (0.8 * out, high)], 6)
        made.append(rusty(at(screw, [front, up, near - inward * in_from_edge], lying), SCREW_PAINT, rng, 0.7))
    for up in lines:
        gland = spun(LINE_GLAND_CM, 7)
        made.append(rusty(at(gland, [LINE_IN_THE_BOX_CM, up, wall], shapes.turn("x", 90.0 * inward)), SCREW_PAINT, rng, 0.55))
    return made


def wall_line(spec, index, level, ends=""):
    told = spec["line"]
    rng = np.random.default_rng([SEED, 79, index])
    high = told["high_cm"]
    start, stop = (LINE_BEFORE_A_JOINT_CM if named in ends else LINE_ENDS_CM for named in ("start", "stop"))
    inside = lambda along: float(np.clip(along, 9.0 - start, stop - 9.0))
    stops = [-start, inside(-100.0 + rng.uniform(-12.0, 12.0)), rng.uniform(-14.0, 14.0), inside(100.0 + rng.uniform(-12.0, 12.0)), stop]
    path = []
    for near, far in zip(stops, stops[1:]):
        sag = rng.uniform(*told["sag_cm"]) * (far - near) / 100.0
        for part in np.linspace(0.0, 1.0, (6, 4, 2)[level])[:-1]:
            path.append([LINE_OUT_CM, high - sag * math.sin(math.pi * part), near + (far - near) * part])
    path.append([LINE_OUT_CM, high, stop])
    path[0][0] = path[-1][0] = LINE_IN_THE_BOX_CM
    found = {}
    join(found, RUSTY, rusty(rod(path, told["thick_cm"], (7, 4, 3)[level]), CABLE, rng, 0.0))
    two = index % 3 == 1
    if two and level < SMALL_FROM_LEVEL:
        second = [[out - 1.0 * (out == LINE_OUT_CM), up - told["second_cm"] - 2.0 * math.sin(along / 31.0) * (out == LINE_OUT_CM), along] for out, up, along in path]
        join(found, RUSTY, rusty(rod(second, told["thick_cm"] * 0.6, (5, 3)[level]), CABLE, rng, 0.0))
    if level < SMALL_FROM_LEVEL:
        for along in stops[1:-1]:
            pin = rod([[-2.0, high + 1.0, along], [LINE_OUT_CM - 1.5, high + 1.0, along]], 0.5, 4)
            knob = at(spun([(0.0, 0.0), (1.9, 0.3), (2.3, 1.6), (1.4, 2.4), (2.1, 3.3), (1.6, 4.4), (0.0, 4.6)], (6, 4)[level]), [LINE_OUT_CM, high - 1.6, along])
            join(found, RUSTY, rusty(pin, HOOK_IRON, rng, 0.5))
            join(found, GLOSS, tinted(knob, PORCELAIN, 0.9, rng, 0.0, 0.45))
        deep = LINE_BOX_CM[1]
        for inward, middle in ((1.0, deep / 2.0 - HALF if start == LINE_ENDS_CM else -start), (-1.0, HALF - deep / 2.0 if stop == LINE_ENDS_CM else stop)):
            for part in cable_box(rng, middle, inward, (high, high - told["second_cm"]), level):
                join(found, RUSTY, part)
    if index % 4 == 2 and level == 0:
        drop = rng.uniform(-60.0, 60.0)
        loose = [[LINE_OUT_CM - 8.0 * part**3, high - 3.0 - part * rng.uniform(40.0, 90.0) + 6.0 * math.sin(3.0 * part), drop + 9.0 * part * part] for part in np.linspace(0.0, 1.0, 7)]
        join(found, RUSTY, rusty(rod(loose, told["thick_cm"] * 0.7, 5), CABLE, rng, 0.0))
    made = joined(found)
    for corners in made.values():
        corners[..., 0] = np.minimum(corners[..., 0], spec["rules"]["wall_reach_cm"] / shapes.METRE)
    return made


def piece(spec, name, level, scans):
    parts = name.split("_")[1:]
    index = ord(parts[-1]) - ord("a")
    if parts[0] == "line":
        return wall_line(spec, index, level, "".join(parts[1:-1]))
    if parts[:2] == ["road", "things"]:
        return things(spec, index, level, scans)
    if parts[:2] == ["hung", "lamp"]:
        return lamp(spec, index, level)
    if parts[:2] == ["hung", "cable"]:
        return cable(spec, index, level)
    raise ValueError(f"no piece is called {name}")
