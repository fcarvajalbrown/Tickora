import math
import sys
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter, gaussian_filter1d

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import debris
import forms
import glb
import grime
import shapes
import walls

TILE = walls.TILE_CM
HALF = TILE / 2.0
SEED = 307
BLOTCHES_CM = (24.0, 37.0, 52.0, 81.0, 120.0, 170.0)
CALM_COLUMNS = 0.8
FOOT_WANDER_CM = 11.0
MIDDLE_WOBBLE = 0.3
WARP_CM = 9.0
BREAK_CM = 7.0
BREAK_SLANT = 1.1
PLATE_TILT = 0.09
SMALL_PLATES = 60
HANGS_AT_THE_EDGE_CM = ((0.0, 25.0, 60.0, 90.0), (1.0, 2.0, 7.0, 40.0))
HANGS_ON = 0.2
EDGE_CALM_CM = 9.0
SMALL_TILT = 0.1
SMALL_LONG = 1.6
RAGGED_CM = 4.0
RAGGED_SIZES_CM = (23.0, 31.0, 47.0)
JITTER = 0.3
CAP_SLANT_CM = 22.0
CREASE_DEG = (35.0, 50.0, 90.0)
EDGE_CM = 5.0
SPOT_CM = (22.0, 46.0)
LAMP_RELIEF = 0.4
BOARD_CM = 18.5
STEP_GRID = ((30, 6), (12, 3), (3, 2))
HANGING_CM = (2.0, 9.0)
HANGING_FROM_EDGE_CM = (35.0, 90.0)
HANGING_DARK = 0.6
STEP_SHADE = 0.22
STEP_TONE = (0.5, 0.45)
STEP_AS_ROOF = np.array([0.15, 0.62, 0.0, 0.42])
STEP_AS_ROOF_CM = (-26.0, 6.0)
STEP_WAVES_CM = (31.0, 53.0, 89.0)
STEP_FORMS_CM = (37.0, 61.0, 97.0)
STEP_BEHIND_CM = (2.0, 12.0)
STEP_UNDER_CM = (-28.0, 4.0, -3.0)
STEP_LOW_CM = (-3.0, 1.0)
BEARER_CM = (18.0, 22.0)
BEARER_LONG_CM = 320.0
BEARER_OUT_CM = 13.0
BEARER_UP_CM = 1.5
BEARER_YAW_DEG = 0.8
BEARER_SIDES = (10, 6, 4)
BEARER_ROWS = (6, 2, 1)
CAP_HIGH_CM = 205.0
EDGE_SWELL_CM = 3.0
HEAP_CM = (62.0, 64.0, 230.0)
MOUNDS = 3
MOUND_FROM_WALL_CM = (0.62, 1.0)
MOUND_WIDE_CM = (80.0, 130.0)
MOUND_TALL = (0.55, 1.0)
MOUND_SIDE_CM = 40.0
MOUND_RAGGED = 0.14
HEAP_BLUNT = 0.6
HEAP_FOOT_CM = (48.0, 60.0)
HEAP_REACH_CM = 67.0
SLABS = ((5, 3, 0), (6, 4, 0))
SLABS_CM = (((20.0, 34.0), (13.0, 20.0), (15.0, 26.0)), ((44.0, 76.0), (11.0, 18.0), (28.0, 46.0)))
SLAB_CORNERS = (22, 12, 8)
SLAB_SUNK = 0.08
SLAB_UNEVEN = 0.14
SLAB_TONE = (0.5, 0.42, 0.05)
SLAB_SHADE = (0.34, 0.52)
STONE_GROUPS = (6, 8)
STONES_IN_A_GROUP = 5
STONES_SPREAD_CM = 16.0
STONE_TONE = (0.0, 0.85, 0.1)
STONE_SHADE = (0.45, 0.75)
FALL_CM = 140.0
JOINT_WAYS = ("line", "in", "out")
JOINT_STONES = (6, 2, 0)
JOINT_STONES_CM = (3.0, 27.0)
JOINT_POST_CM = (15.0, 21.0)
JOINT_POST_TALL_CM = 254.0
JOINT_POST_SUNK_CM = 12.0
JOINT_POST_LEAN_DEG = 1.6
JOINT_POST_SIDES = (9, 6, 4)
JOINT_POST_ROWS = (3, 1, 1)
EDGE_FROM_TO_CM = (-6.0, 250.0)
EDGE_ACROSS_CM = ((-25.0, -14.0, -6.5, -2.0, 2.0, 6.5, 14.0, 25.0), (-25.0, -8.0, 0.0, 8.0, 25.0), (-25.0, 0.0, 25.0))
EDGE_ROWS = (18, 7, 2)
EDGE_BEHIND_CM = (0.0, 0.0, 3.0)
EDGE_UNEVEN_CM = 5.0
EDGE_PROUD_CM = 8.5
EDGE_SUNK_CM = -10.0
EDGE_FLAT_CM = 6.0
EDGE_ROUGH_CM = 2.4
EDGE_BITES = 26
EDGE_BITE_CM = (3.0, 34.0)
EDGE_BITE_DEEP = (0.3, 0.8)
EDGE_BITE_TURN = 0.75
EDGE_BITE_STEEP = (0.7, 2.4)
EDGE_DEEPEST_CM = 9.5
EDGE_CREASE_DEG = 24.0
EDGE_HOLLOW = 0.42
SIDE_NAMES = ("north", "east", "south", "west")
SEAM_OPEN_CM = 5.0
SEAM_PIECES_CM = (16.0, 46.0)
SEAM_STEP_CM = 2.0
SEAM_BACK_CM = (2.5, 4.5)
SEAM_EDGE_CM = (0.5, 2.5)
WALL_CREASE_DEG = (60.0, 180.0, 180.0)
BED_PAINTS = ("seam", "lime", "fault")
BED_DUST = 0.55
BED_SHADOW = 0.5
BED_DUST_LAYER = {"seam": 0, "lime": 2, "fault": 2}
COAL_ON_LEDGES = 0.55
FOOT_DUST_CM = (8.0, 52.0)
FOOT_DUST_ROUGH_CM = 9.0
LIME_SOOT_FROM_CM = (118.0, 196.0)
LIME_SOOT = 0.72
PLASTER_SOOT_FROM_CM = (118.0, 205.0)
LOSS_SEED = 223
LOSS_FOOT_CM = 26.0
LOSS_FOOT_ROUGH_CM = 9.0
LOSS_ROUGH_CM = 13.0
LOSS_RAGGED_CM = 44.0
LOSS_AT_CM = (-100.0, 0.0, 100.0)
LOSS_SHIFT_CM = 14.0
LOSS_COUNTS = (1, 2, 2)
LOSS_HALF_CM = (34.0, 66.0)
LOSS_TALL_CM = (62.0, 158.0)
LOSS_LEAN = 0.25
LOSS_SECOND = 0.65
LOSS_KEPT_FROM_THE_ENDS_CM = 60.0
LOSS_WORN_SIZE_CM = 70.0
LOSS_WORN_FROM = (-0.5, 0.7)
LOSS_WORN_CM = 9.0
LOSS_DIRTY_CM = 12.0
LOSS_DIRT = 0.45
LOSS_DIRTY = 0.35
LOSS_UNDER_CM = 7.0
LOSS_UNDER = 0.35
LOSS_THICK_CM = 1.3
LOSS_SHADOW_BEHIND_CM = 0.8
LOSS_FINER_CM = 4.0
LOSS_LIP = (0.6, 0.3, 0.3, 0.4)
LEAST_FACE_M2 = 1e-9
CRACKS = 2
CRACK_STEPS = (9, 20)
CRACK_STEP_CM = 4.5
CRACK_TURN = 0.35
CRACK_FORK = 0.8
CRACK_HALF_CM = (0.34, 0.05)
CRACK_LIFT_CM = 0.2
CRACK_PAINT = (0.0, 0.45, 0.5, 0.1)
CRACK_WITHIN_CM = 138.0
CRACK_BELOW_THE_TOP_CM = 35.0
PLASTER_FOOT = {"aside": (28.0, 88.0), "up": (0.0, 6.0), "half": (36.0, 60.0), "tall": (66.0, 122.0), "turn": (-0.35, 0.35)}
PLASTER_STRIP = {"aside": (18.0, 84.0), "up": (112.0, 146.0), "half": (11.0, 17.0), "tall": (34.0, 52.0), "turn": (-0.7, 0.7)}
PLASTER_CHIP = {"aside": (0.0, 40.0), "up": (92.0, 168.0), "half": (18.0, 27.0), "tall": (10.0, 15.0), "turn": (-0.5, 0.5)}
PLASTER_KEPT_CM = 60.0
PLASTER_WHOLE_ABOVE_CM = (188.0, 222.0)
PLASTER_BEVEL = (0.35, 1.0)
PLASTER_BEVEL_CM = 9.0
PLASTER_LIFT_CM = 1.1
PLASTER_LIFT_WITHIN_CM = 4.5
PLASTER_LIFT_FROM = (-0.4, 0.8)
PLASTER_LIFT_LONG_CM = 34.0
PLASTER_FINER_CM = 3.0
STEEP_FROM = 0.75
PLASTER_CRACKS = (2, 4)
PLASTER_CRUMBS = ((9, 4), (3, 0), (0, 0))
PLASTER_CRUMB_CM = ((5.0, 14.0), (2.5, 6.0), (4.0, 10.0))
PLASTER_CRUMB_OUT_CM = (7.0, 27.0)
PLASTER_CRUMB_CORNERS = (9, 6, 0)
PLASTER_CRUMB_TONES = ((0.85, 0.05, 0.05, 0.6), (0.85, 0.05, 0.2, 0.45), (0.05, 0.85, 0.1, 0.55))
FLOOR_AT_WALL_CM = ((0.0, 20.0, 45.0), (10.0, 5.0, 0.5))
PLASTER_RAGGED_CM = 7.0
PLASTER_RAGGED_SIZE_CM = 26.0
PLASTER_LOST_WITHIN_CM = 3.0
PLASTER_DIRTY_CM = 6.0
PLASTER_DIRTY = 0.12
PLASTER_UNDER_CM = 3.5
PLASTER_UNDER = 0.3
PLASTER_SHADED_CM = (4.0, 9.0)
PLASTER_SHADED = 0.62
PLASTER_BLOTS = 0.07
WALL_FOOT_CM = (13.0, 46.0)
WALL_FOOT_DARK = 0.5
WALL_FOOT_DIRT = 0.48
PLASTER_RIM_LIGHT = (0.45, 1.0)
PLASTER_THICK_CM = 4.0
PLASTER_SHADOW_BEHIND_CM = 2.6
PLASTER_LIP = (0.95, 0.0, 0.0, 1.0)
PLASTERED = ("look_brick", "look_brick_damp")
SOOT_EDGE = (0.8, 1.0)
WET_RUNS_CM = (11.0, 19.0, 37.0)
WET_FROM = (0.7, 1.15)
WET_SHADE = 0.15
BANK_ALONG_CM = (35.0, 60.0, 110.0)
BANK_LUMPS_CM = (18.0, 27.0, 40.0)
UNLIKE_CM = (70.0, 115.0)
ALCOVE_HALF_CM = 108.0
ALCOVE_TOP_CM = 87.0
ALCOVE_TOP_ROUGH_CM = 3.5
ALCOVE_DEEP_CM = 100.0
ALCOVE_RISES_CM = 26.0
ALCOVE_DARK = 0.5
STRAIGHT = "0101"
LIVED_SEED = 319
DAMP_LINE_CM = 40.0
DAMP_LINE_FROM_TO = (0.5, 1.2)
DAMP_EDGE_CM = 7.0
DAMP_SHADE = 0.4
TIDE_CM = 9.0
RUNS = (0, 1, 1, 1, 2)
RUN_WIDE_CM = (9.0, 27.0)
RUN_FOOT_CM = (0.0, 110.0)
RUN_SHADE = 0.35
SMOKED_FROM_CM = (158.0, 222.0)
SMOKED = 0.4
OCHRE_CM = 62.0
OCHRE_FROM = (0.95, 1.5)
FRESH_CM = 44.0
FRESH_FROM = (1.25, 1.45)
FRESH_LIGHT = 0.7
UNEVEN = 0.16
DENSE_OCHRE = (1.18, 0.9, 0.56)
DENSE_FRESH = (0.98, 1.02, 1.08)
DENSE_WET = (0.92, 1.0, 1.05)


def clouds(key, along, up, size_cm, finer=3):
    total, weight = np.zeros_like(along), 0.0
    for octave in range(finer):
        cell = size_cm / 2.0**octave
        rng = np.random.default_rng([LIVED_SEED, *key, octave])
        side = int(700.0 / cell) + 3
        lattice = rng.normal(size=(side, side))
        across, high = (along + 320.0) / cell, (up + 60.0) / cell
        left, low = np.floor(across).astype(int), np.floor(high).astype(int)
        part, rise = walls.eased(across - left, 0.0, 1.0), walls.eased(high - low, 0.0, 1.0)
        near = lattice[left, low] * (1.0 - part) + lattice[left + 1, low] * part
        far = lattice[left, low + 1] * (1.0 - part) + lattice[left + 1, low + 1] * part
        total += 0.55**octave * (near * (1.0 - rise) + far * rise)
        weight += 0.55 ** (2 * octave)
    return total / math.sqrt(0.55 * weight)


class Lived:
    def __init__(self, key, points, inside):
        up, along = points[..., 1], points[..., 2]
        level = np.zeros_like(up)
        rng = np.random.default_rng([LIVED_SEED, 97, *key])
        ragged = clouds([*key, 91], along, up, 30.0) * inside
        slow = clouds([*key, 92], along, level, 130.0, 2) * inside
        own = 1.0 + (rng.uniform(*DAMP_LINE_FROM_TO) - 1.0) * inside
        line = DAMP_LINE_CM * own * np.clip(1.0 + 0.45 * slow, 0.2, 2.2) + 6.0 * ragged
        self.damp = 1.0 - walls.eased(up, line - DAMP_EDGE_CM, line + DAMP_EDGE_CM)
        tide = np.exp(-(((up - line - TIDE_CM) / TIDE_CM) ** 2)) * walls.eased(slow + 0.5 * ragged, -0.2, 0.8)
        self.run, beside = np.zeros_like(up), np.zeros_like(up)
        for order in range(int(rng.choice(RUNS))):
            middle = rng.uniform(-105.0, 105.0) + 5.0 * clouds([*key, 96, order], level, up, 55.0)
            foot = rng.uniform(*RUN_FOOT_CM)
            wide = rng.uniform(*RUN_WIDE_CM) * (1.0 + 0.35 * clouds([*key, 98, order], level, up, 40.0)) * (0.65 + 0.35 * walls.eased(up, foot, 240.0)) + 4.0 * ragged
            away = np.abs(along - middle)
            falls = walls.eased(up, foot - 6.0, foot + 34.0) * inside
            self.run = np.maximum(self.run, (1.0 - walls.eased(away, wide - 5.0, wide + 5.0)) * falls)
            beside = np.maximum(beside, np.exp(-(((away - wide - 7.0) / 8.0) ** 2)) * falls * walls.eased(ragged, -0.7, 0.8))
        self.soot = SMOKED * walls.eased(up + 24.0 * slow + 9.0 * ragged, *SMOKED_FROM_CM)
        spots = walls.eased(clouds([*key, 93], along, up, OCHRE_CM), *OCHRE_FROM) * inside
        self.ochre = np.clip(spots + 0.7 * tide * inside + 0.8 * beside, 0.0, 1.0) * (1.0 - 0.8 * self.soot) * (1.0 - self.run)
        torn = walls.eased(clouds([*key, 94], along, up, FRESH_CM, 2), *FRESH_FROM) * inside
        self.fresh = torn * (1.0 - self.damp) * (1.0 - self.run) * (1.0 - self.soot)
        self.ochre = self.ochre * (1.0 - self.fresh)
        uneven = np.clip(1.0 + UNEVEN * clouds([*key, 95], along, up, 110.0, 2) * inside, 0.4, 1.6)
        self.shade = uneven * (1.0 - DAMP_SHADE * self.damp) * (1.0 - RUN_SHADE * self.run) * (1.0 - self.soot) * (1.0 + FRESH_LIGHT * self.fresh)


def noise(key, points, sizes_cm=BLOTCHES_CM):
    return np.clip(grime.blotches(np.random.default_rng([SEED, *key]), points, sizes_cm), -1.6, 1.6)


def woven(points, normals, uv, paint, up):
    grid = np.concatenate([points / shapes.METRE, normals, uv, paint], axis=-1)
    a, b, c, d = grid[:-1, :-1], grid[1:, :-1], grid[1:, 1:], grid[:-1, 1:]
    shorter = np.linalg.norm(a[..., :3] - c[..., :3], axis=-1) <= np.linalg.norm(b[..., :3] - d[..., :3], axis=-1)
    first = np.where(shorter[..., None, None], np.stack([a, b, c], axis=-2), np.stack([a, b, d], axis=-2))
    second = np.where(shorter[..., None, None], np.stack([a, c, d], axis=-2), np.stack([b, c, d], axis=-2))
    made = np.concatenate([first.reshape(-1, 3, grid.shape[-1]), second.reshape(-1, 3, grid.shape[-1])])
    return made if up else made[:, ::-1]


def normals_of(points):
    return glb.unit(np.cross(np.gradient(points, axis=0), np.gradient(points, axis=1)))


def outward(normals):
    return np.where(normals[..., :1] < 0.0, -normals, normals)


def behind(points, nearer):
    points = points.copy()
    out, up, along = np.moveaxis(points, -1, 0)
    least = out.copy()
    for other in nearer:
        there, height, place = np.moveaxis(other, -1, 0)
        tall = np.diff(up, axis=0).max() + np.diff(height, axis=0).max()
        wide = np.diff(along, axis=1).max() + np.diff(place, axis=1).max()
        near = (np.abs(up[..., None] - height.ravel()) <= tall) & (np.abs(along[..., None] - place.ravel()) <= wide)
        least = np.minimum(least, np.where(near, there.ravel(), np.inf).min(axis=-1))
    points[..., 0] = np.where(np.abs(along) < HALF - 0.01, least, out)
    return points


def hollowed(key, points):
    up, along = points[..., 1], points[..., 2]
    at = np.stack([np.zeros_like(up), up, along], axis=-1) / shapes.METRE
    side, top, rough = (noise([*key, part], at, RAGGED_SIZES_CM) for part in range(41, 44))
    wide = walls.eased(ALCOVE_HALF_CM + 7.0 * side - np.abs(along), 0.0, 14.0)
    under = walls.eased(ALCOVE_TOP_CM + ALCOVE_TOP_ROUGH_CM * top - up, 0.0, 12.0)
    ground = np.clip(up / ALCOVE_RISES_CM, 0.0, 1.0)
    return ALCOVE_DEEP_CM * wide * under * ground * (1.0 + 0.07 * rough)


def weights(first, second, third, shade):
    return np.clip(np.stack(np.broadcast_arrays(first, second, third, shade), axis=-1), 0.0, 1.0)


def seam_line(base, along, inside, key):
    rng = np.random.default_rng([SEED, 39, *key])
    ends = np.cumsum(rng.uniform(*SEAM_PIECES_CM, 20)) - HALF
    steps = SEAM_STEP_CM * rng.uniform(-1.0, 1.0, len(ends) + 1)
    return base + steps[np.searchsorted(ends, along)] * inside


def level_lines(kind, line):
    bases = np.cumsum([kind[name] for name in walls.LINES])
    return np.asarray(line) + (bases - bases[0])[:, None]


def cut_back(points, line, inside, key):
    points = points.copy()
    up = points[..., 1]
    row = int(np.clip(np.abs(up.mean(axis=1) - line.mean()).argmin(), 1, len(up) - 3))
    foot, top, old = up[0].copy(), up[-1].copy(), up[row].copy()
    under = foot + (up - foot) * (line - foot) / (old - foot)
    over = top - (top - up) * (top - line) / (top - old)
    rows = np.arange(len(up))[:, None]
    up[:] = np.where(rows <= row, under, over)
    up[row + 1] = line + np.minimum(SEAM_OPEN_CM, 0.7 * (up[row + 2] - line))
    points[..., 0] -= np.random.default_rng([SEED, 39, *key]).uniform(*SEAM_BACK_CM) * (rows <= row) * inside
    return points


def break_paint(paint, normals, dust):
    paint = paint.copy()
    ledge, roofed = walls.eased(normals[..., 1], 0.2, 0.5), walls.eased(-normals[..., 1], 0.2, 0.5)
    paint[..., dust] = np.clip(paint[..., dust] + 0.5 * BED_DUST * ledge, 0.0, 1.0)
    paint[..., 3] *= 1.0 - BED_SHADOW * roofed
    return paint


def seam_paint(kind, key, points, normals, lines, inside):
    up, depth = points[..., 1], points[..., 0]
    at = points / shapes.METRE
    one, three = (noise([*key, part], at) * inside for part in (0, 2))
    lived = Lived(key, points, inside)
    low, high = SEAM_EDGE_CM
    coal = 1.0 - walls.eased(up, lines[0] + low, lines[0] + high)
    shale_part = walls.eased(up, lines[1] - 3.0, lines[2] + 3.0)
    band = (1.0 - coal) * (1.0 - shale_part)
    ledge = walls.eased(normals[..., 1], 0.12, 0.45)
    hollow = 1.0 - walls.eased(depth, -5.0, -1.5)
    shade = 0.84 * (1.0 - 0.35 * hollow) * (1.0 + 0.15 * one) * lived.shade
    shade = shade * (1.0 + 0.25 * kind.get("shine", 0.0) * coal)
    runs = noise([*key, 7], at * np.array([1.0, 0.1, 1.0]), WET_RUNS_CM) * inside
    wet = walls.eased(runs + 0.4 * one, *WET_FROM) * (1.0 - walls.eased(up, 150.0, 205.0))
    shade = shade * (1.0 - WET_SHADE * wet)
    ochre = lived.ochre * (1.0 - 0.75 * coal)
    shade = shade * (1.0 - kind.get("foot_dust", 0.0) * (1.0 - walls.eased(up + FOOT_DUST_ROUGH_CM * (one + 0.5 * three), *FOOT_DUST_CM)))
    dusted = COAL_ON_LEDGES * ledge * (1.0 - coal)
    return weights(0.62 * coal + dusted, 0.62 * shale_part * (1.0 - 0.8 * ochre), band * (0.6 + 0.3 * walls.eased(one + 0.6 * three, -0.9, 0.5)) + 0.75 * ochre, shade)


def loss_spots(key):
    rng = np.random.default_rng([SEED, LOSS_SEED, *key])
    found = []
    for order, spot in enumerate(rng.permutation(LOSS_AT_CM)[: int(rng.choice(LOSS_COUNTS))]):
        share = LOSS_SECOND if order else 1.0
        middle, half, tall = spot + rng.uniform(-LOSS_SHIFT_CM, LOSS_SHIFT_CM), share * rng.uniform(*LOSS_HALF_CM), share * rng.uniform(*LOSS_TALL_CM)
        found.append((middle, half, tall, rng.uniform(-LOSS_LEAN, LOSS_LEAN)))
    return found


def losses(key, up, along, inside):
    ragged = clouds([*key, 211], along, up, LOSS_RAGGED_CM, 4) * inside
    found = LOSS_FOOT_CM + LOSS_FOOT_ROUGH_CM * ragged - up
    for middle, half, tall, lean in loss_spots(key):
        away = np.hypot((along - middle - lean * up) / half, np.maximum(up, 0.0) / tall)
        found = np.maximum(found, (1.0 - away) * min(half, tall) + LOSS_ROUGH_CM * ragged - LOSS_KEPT_FROM_THE_ENDS_CM * (1.0 - inside))
    return found


def sharpness(key, up, along, inside):
    return (1.0 - walls.eased(clouds([*key, 213], along, up, LOSS_WORN_SIZE_CM, 2), *LOSS_WORN_FROM)) * inside


def lime_paint(kind, key, points, normals, lines, inside, bare=None):
    up, along = points[..., 1], points[..., 2]
    at = points / shapes.METRE
    one, two, three = (noise([*key, part], at) * inside for part in range(3))
    top = kind["lime_to_cm"]
    loss, sharp = losses(key, up, along, inside), sharpness(key, up, along, inside)
    soft = 0.5 * (1.0 - sharp) * np.exp(-((loss / LOSS_WORN_CM) ** 2))
    gone = np.where(loss > 0.0 if bare is None else bare, 1.0 - soft, soft)
    dirty = np.exp(-((loss / LOSS_DIRTY_CM) ** 2)) * (1.0 - gone)
    under = np.exp(-((loss / LOSS_UNDER_CM) ** 2)) * gone * sharp
    lime = (1.0 - walls.eased(up + 12.0 * two, top - 25.0, top)) * (1.0 - gone)
    ledge = walls.eased(normals[..., 1], 0.12, 0.45)
    lived = Lived(key, points, inside)
    foot = 1.0 - walls.eased(up + 14.0 * one, 14.0, 44.0)
    smoke = walls.eased(up + 16.0 * three, *LIME_SOOT_FROM_CM)
    shade = (0.56 + 0.3 * lime) * (1.0 - 0.6 * smoke) * (1.0 + 0.1 * two) * lived.shade * (1.0 - LOSS_DIRTY * dirty) * (1.0 - LOSS_UNDER * under)
    return weights(0.9 * lime * (1.0 - 0.7 * smoke), 0.62 * (1.0 - lime), 0.9 * foot + 0.7 * ledge + 0.8 * smoke * lime + 0.5 * lived.ochre * lime + LOSS_DIRT * dirty, shade)


def quartered(corners):
    a, b, c = corners[:, 0], corners[:, 1], corners[:, 2]
    ab, bc, ca = (a + b) / 2.0, (b + c) / 2.0, (c + a) / 2.0
    return np.concatenate([np.stack(three, axis=1) for three in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca))])


def with_area(corners):
    points = corners[..., :3]
    return corners[np.linalg.norm(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]), axis=1) / 2.0 > LEAST_FACE_M2]


def parted(corners, value):
    over = value > 0.0
    count = over.sum(axis=1)
    mixed = (count == 1) | (count == 2)
    lone_over = count[mixed] == 1
    lone = np.where(lone_over, over[mixed].argmax(axis=1), (~over[mixed]).argmax(axis=1))
    order = (lone[:, None] + np.arange(3)) % 3
    turned, level = np.take_along_axis(corners[mixed], order[..., None], axis=1), np.take_along_axis(value[mixed], order, axis=1)
    tip, near, far = turned[:, 0], turned[:, 1], turned[:, 2]
    first = tip + (near - tip) * (level[:, 0] / (level[:, 0] - level[:, 1]))[:, None]
    second = tip + (far - tip) * (level[:, 0] / (level[:, 0] - level[:, 2]))[:, None]
    tips = np.stack([tip, first, second], axis=1)
    rests = np.stack([np.stack([first, near, far], axis=1), np.stack([first, far, second], axis=1)], axis=1)
    below = np.concatenate([corners[count == 0], tips[~lone_over], rests[lone_over].reshape(-1, 3, corners.shape[-1])])
    above = np.concatenate([corners[count == 3], tips[lone_over], rests[~lone_over].reshape(-1, 3, corners.shape[-1])])
    towards = np.where(lone_over[:, None], tip[:, :3], (near[:, :3] + far[:, :3]) / 2.0)
    return with_area(below), with_area(above), first, second, towards


def inside_of(points_cm):
    return walls.eased(HALF - np.abs(points_cm[..., 2]), 0.0, 40.0)


def is_plastered(kind):
    return kind["material"] in PLASTERED


def is_cut(kind):
    return kind["paint"] == "lime" or is_plastered(kind)


def plaster_spots(key):
    rng = np.random.default_rng([SEED, LOSS_SEED, 11, *key])
    side = rng.choice((-1.0, 1.0))
    others = [(-side, PLASTER_STRIP), (rng.choice((-1.0, 1.0)), PLASTER_CHIP)]
    kept = others if key[-1] % 3 == 0 else others[key[-1] % 2 :][:1]
    return [(way * rng.uniform(*form["aside"]), *(rng.uniform(*form[part]) for part in ("up", "half", "tall", "turn"))) for way, form in [(side, PLASTER_FOOT), *kept]]


def plaster_losses(key, points_cm, inside):
    up, along = points_cm[..., 1], points_cm[..., 2]
    found = np.full_like(up, -PLASTER_KEPT_CM)
    for middle, high, half, tall, turn in plaster_spots(key):
        aside, rise = along - middle, up - high
        across, over = aside * math.cos(turn) + rise * math.sin(turn), rise * math.cos(turn) - aside * math.sin(turn)
        found = np.maximum(found, (1.0 - np.hypot(across / half, over / tall)) * min(half, tall))
    ragged = PLASTER_RAGGED_CM * clouds([*key, 211], along, up, PLASTER_RAGGED_SIZE_CM, 4) * inside
    return np.maximum(found, -PLASTER_KEPT_CM) + ragged - PLASTER_KEPT_CM * (1.0 - inside + walls.eased(up, *PLASTER_WHOLE_ABOVE_CM))


def under_the_rim(key, points_cm, inside):
    shade = np.zeros_like(points_cm[..., 1])
    for high in PLASTER_SHADED_CM:
        above = plaster_losses(key, points_cm + np.array([0.0, high, 0.0]), inside)
        shade += (1.0 - walls.eased(above, -1.0, 1.0)) / len(PLASTER_SHADED_CM)
    return shade


def plaster_lift(key, points_cm):
    inside = inside_of(points_cm)
    near = np.exp(-((plaster_losses(key, points_cm, inside) / PLASTER_LIFT_WITHIN_CM) ** 2))
    return PLASTER_LIFT_CM * near * walls.eased(clouds([*key, 217], points_cm[..., 2], points_cm[..., 1], PLASTER_LIFT_LONG_CM, 2), *PLASTER_LIFT_FROM) * inside


def plaster_cracks(key):
    rng = np.random.default_rng([SEED, LOSS_SEED, 13, *key])
    found = []
    for middle, high, half, tall, _ in plaster_spots(key):
        first = rng.uniform(0.35, 1.3)
        for order in range(int(rng.integers(*PLASTER_CRACKS))):
            turned = first + order * rng.uniform(0.9, 1.7)
            reach = np.arange(0.0, 1.8 * max(half, tall), 1.5)
            ray = np.stack([middle + reach * math.cos(turned), high + reach * math.sin(turned)], axis=1)
            points = np.stack([np.zeros(len(ray)), ray[:, 1], ray[:, 0]], axis=1)
            lost = plaster_losses(key, points, inside_of(points)) > 0.0
            start = ray[int(np.flatnonzero(lost).max(initial=0))]
            line, headings = crack_line(rng, start, turned, int(rng.integers(*CRACK_STEPS)))
            found.append(line)
            if order == 0:
                fork = len(headings) // 2
                found.append(crack_line(rng, line[fork], headings[fork] + rng.choice((-1.0, 1.0)) * CRACK_FORK, max(3, fork))[0])
    return found


def plaster_crumbs(kind, key, level):
    rng = np.random.default_rng([SEED, LOSS_SEED, 17, *key])
    made = [np.zeros((0, 3, 12))]
    for order, (middle, _, half, _, _) in enumerate(plaster_spots(key)):
        for _ in range(PLASTER_CRUMBS[level][min(order, 1)]):
            size = np.array([rng.uniform(*span) for span in PLASTER_CRUMB_CM])
            out, along = rng.uniform(*PLASTER_CRUMB_OUT_CM), float(np.clip(middle + rng.normal() * 0.6 * half, -132.0, 132.0))
            turn = shapes.turn("y", rng.uniform(0.0, 360.0)) @ shapes.turn("x", rng.uniform(-22.0, 22.0))
            at = np.array([out, np.interp(out, *FLOOR_AT_WALL_CM) + 0.3 * size[1], along])
            one = shapes.moved(forms.lump(rng, size, PLASTER_CRUMB_CORNERS[level]), turn, at / shapes.METRE)
            uv = forms.wrapped(one[..., :3], TILE / shapes.METRE) + rng.uniform(0.0, 1.0, 2)
            tone = np.array(PLASTER_CRUMB_TONES[int(rng.integers(len(PLASTER_CRUMB_TONES)))]) * np.array([1.0, 1.0, 1.0, rng.uniform(0.75, 1.1)])
            made.append(np.concatenate([one[..., :6], uv, np.broadcast_to(tone, (*uv.shape[:2], 4))], axis=-1))
    return np.concatenate(made)


def losses_on(kind, key, points_cm):
    inside = inside_of(points_cm)
    if is_plastered(kind):
        return plaster_losses(key, points_cm, inside)
    return losses(key, points_cm[..., 1], points_cm[..., 2], inside)


def lost_depth(kind, key, points_cm):
    if is_plastered(kind):
        return PLASTER_THICK_CM * inside_of(points_cm)
    return LOSS_THICK_CM * sharpness(key, points_cm[..., 1], points_cm[..., 2], inside_of(points_cm))


def limed(kind, key, corners, bare):
    points, normals = corners[..., :3] * shapes.METRE, glb.unit(corners[..., 3:6])
    paint = WALL_PAINT[kind["paint"]](kind, key, points, normals, None, inside_of(points), bare)
    if kind["paint"] in BED_PAINTS:
        paint = break_paint(paint, normals, BED_DUST_LAYER[kind["paint"]])
    paint[..., 3] *= corners[..., 11]
    if bare:
        points[..., 0] -= lost_depth(kind, key, points)
    elif is_plastered(kind):
        points[..., 0] += plaster_lift(key, points)
    uv = corners[..., 6:8]
    if is_plastered(kind):
        before, after = (np.abs(shapes.flat_normals(at)[:, 0]) > STEEP_FROM for at in (corners[..., :3], points / shapes.METRE))
        uv = np.where((before & ~after)[:, None, None], forms.wrapped(points / shapes.METRE, TILE / shapes.METRE), uv)
    return np.concatenate([points / shapes.METRE, normals, uv, paint], axis=-1)


def lip(kind, key, first, second, towards):
    a, b = first[:, :3] * shapes.METRE, second[:, :3] * shapes.METRE
    long = np.linalg.norm(b - a, axis=1)
    deep = np.stack([lost_depth(kind, key, a), lost_depth(kind, key, b)], axis=1)
    kept = (long > 0.05) & (deep.min(axis=1) > 0.1)
    a, b, long, deep, towards, start = a[kept], b[kept], long[kept], deep[kept], towards[kept] * shapes.METRE, first[kept][:, 6:8]
    back = np.array([1.0, 0.0, 0.0])
    normals = glb.unit(np.cross(b - a, back))
    normals = np.where(((towards - (a + b) / 2.0) * normals).sum(axis=1, keepdims=True) < 0.0, -normals, normals)
    under = [at - deep[:, side:side + 1] * back for side, at in enumerate((a, b))]
    if is_plastered(kind):
        bevels = [PLASTER_BEVEL[0] + (PLASTER_BEVEL[1] - PLASTER_BEVEL[0]) * walls.eased(clouds([*key, 219], at[:, 2], at[:, 1], PLASTER_BEVEL_CM, 2), -1.0, 1.0) for at in (a, b)]
        under = [low + (bevel * deep[:, side])[:, None] * normals for side, (low, bevel) in enumerate(zip(under, bevels))]
        a, b = (at + plaster_lift(key, at)[:, None] * back for at in (a, b))
    ring = np.stack([a, b, under[1], under[0]], axis=1)
    normals = glb.unit(np.cross(ring[:, 1] - ring[:, 0], ring[:, 3] - ring[:, 0])) * np.where((np.cross(ring[:, 1] - ring[:, 0], ring[:, 3] - ring[:, 0]) * normals).sum(axis=1, keepdims=True) < 0.0, -1.0, 1.0)
    wide, none = np.linalg.norm((b - a)[:, 1:], axis=1), np.zeros_like(long)
    uv = start[:, None] + np.stack([np.stack([none, wide, wide, none], axis=1), ring[:, :1, 0] - ring[..., 0]], axis=-1) / TILE
    whole = np.concatenate([ring / shapes.METRE, np.broadcast_to(normals[:, None], ring.shape), uv, np.broadcast_to(PLASTER_LIP if is_plastered(kind) else LOSS_LIP, (*ring.shape[:2], 4))], axis=-1)
    made = np.concatenate([whole[:, [0, 1, 2]], whole[:, [0, 2, 3]]])
    if is_plastered(kind):
        made[..., 6:8] = forms.wrapped(made[..., :3], TILE / shapes.METRE)
        dark, pale = PLASTER_RIM_LIGHT
        made[..., 11] *= dark + (pale - dark) * walls.eased(made[..., 4], -0.8, 0.5)
    return facing_as_lit(made)


def facing_as_lit(corners):
    points = corners[..., :3]
    faces = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
    away = (faces * corners[..., 3:6].mean(axis=1)).sum(axis=1) < 0.0
    return np.where(away[:, None, None], corners[:, ::-1], corners)


def depth_at(corners, places):
    points = corners[..., :3] * shapes.METRE
    flat = points[..., [2, 1]]
    a, one, two = flat[:, 0], flat[:, 1] - flat[:, 0], flat[:, 2] - flat[:, 0]
    whole = one[:, 0] * two[:, 1] - one[:, 1] * two[:, 0]
    seen = np.abs(whole) > 1e-6
    points, a, one, two, whole = points[seen], a[seen], one[seen], two[seen], whole[seen]
    away = places[:, None] - a[None]
    first = (away[..., 0] * two[:, 1] - away[..., 1] * two[:, 0]) / whole
    second = (one[:, 0] * away[..., 1] - one[:, 1] * away[..., 0]) / whole
    over = (first >= -1e-6) & (second >= -1e-6) & (first + second <= 1.0 + 1e-6)
    out = points[:, 0, 0] + first * (points[:, 1, 0] - points[:, 0, 0]) + second * (points[:, 2, 0] - points[:, 0, 0])
    return np.where(over, out, -np.inf).max(axis=1)


def crack_line(rng, start, heading, steps):
    headings = heading + np.cumsum(rng.normal(size=steps) * CRACK_TURN)
    headings = heading + np.clip(headings - heading, -0.9, 0.9)
    moves = CRACK_STEP_CM * np.stack([np.cos(headings), np.sin(headings)], axis=-1)
    return np.concatenate([[start], start + np.cumsum(moves, axis=0)]), headings


def crack_lines(key):
    rng = np.random.default_rng([SEED, LOSS_SEED, 7, *key])
    found = []
    for middle, half, tall, lean in loss_spots(key):
        for order in range(CRACKS):
            turned = rng.uniform(0.35, 1.45) if order else rng.uniform(1.7, 2.8)
            up = 0.8 * tall * math.sin(turned)
            start = np.array([middle + lean * up + 0.8 * half * math.cos(turned), up])
            line, headings = crack_line(rng, start, turned, int(rng.integers(*CRACK_STEPS)))
            found.append(line)
            fork = len(headings) // 2
            found.append(crack_line(rng, line[fork], headings[fork] + rng.choice((-1.0, 1.0)) * CRACK_FORK, max(3, fork))[0])
    return found


def cracks(kind, key, lime):
    made = [np.zeros((0, 3, 12))]
    for line in plaster_cracks(key) if is_plastered(kind) else crack_lines(key):
        at = np.stack([np.zeros(len(line)), line[:, 1], line[:, 0]], axis=-1)
        depth = depth_at(lime, line)
        kept = np.isfinite(depth) & (np.abs(line[:, 0]) < CRACK_WITHIN_CM) & (line[:, 1] < kind.get("lime_to_cm", walls.WALL_CM) - CRACK_BELOW_THE_TOP_CM)
        ahead = glb.unit(np.gradient(line, axis=0))
        aside = np.stack([np.zeros(len(line)), ahead[:, 0], -ahead[:, 1]], axis=-1) * np.linspace(*CRACK_HALF_CM, len(line))[:, None]
        at[:, 0] = np.where(kept, depth, 0.0) + CRACK_LIFT_CM
        steps = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
        sides = []
        for way in (-1.0, 1.0):
            uv = np.stack([steps, way * np.linspace(*CRACK_HALF_CM, len(line))], axis=-1) / TILE
            sides.append(np.concatenate([(at + way * aside) / shapes.METRE, np.broadcast_to([1.0, 0.0, 0.0], at.shape), uv, np.broadcast_to(CRACK_PAINT, (len(line), 4))], axis=-1))
        left, right = sides
        whole = kept[:-1] & kept[1:]
        made.append(np.stack([left[:-1], left[1:], right[1:]], axis=1)[whole])
        made.append(np.stack([left[:-1], right[1:], right[:-1]], axis=1)[whole])
    return facing_as_lit(np.concatenate(made))


def fault_paint(kind, key, points, normals, lines, inside):
    up = points[..., 1]
    at = points / shapes.METRE
    one, two = (noise([*key, part], at) * inside for part in range(2))
    streak = noise([*key, 7], at * np.array([1.0, 0.12, 1.0]), (9.0, 14.0, 23.0, 41.0)) * inside
    rust = walls.eased(streak + 0.3 * one, 0.35, 0.9) * walls.eased(up, 20.0, 90.0)
    ledge = walls.eased(normals[..., 1], 0.12, 0.45)
    lived = Lived(key, points, inside)
    rust = np.maximum(rust, 0.8 * lived.ochre) * (1.0 - lived.fresh)
    foot = 1.0 - walls.eased(up + 14.0 * one, 14.0, 40.0)
    shade = 0.88 * (1.0 + 0.12 * two) * lived.shade
    return weights(0.62 * (1.0 - rust), 0.9 * rust, 0.7 * foot + 0.8 * ledge, shade)


def brick_paint(kind, key, points, normals, lines, inside, bare=None):
    up = points[..., 1]
    at = points / shapes.METRE
    one, two, three = (noise([*key, part], at) * inside for part in range(3))
    loss = plaster_losses(key, points, inside)
    lost = walls.eased(loss, -PLASTER_LOST_WITHIN_CM, PLASTER_LOST_WITHIN_CM) if bare is None else np.full_like(up, float(bare))
    dirty = PLASTER_DIRTY * np.exp(-((loss / PLASTER_DIRTY_CM) ** 2)) * (1.0 - lost) + PLASTER_UNDER * np.exp(-((loss / PLASTER_UNDER_CM) ** 2)) * lost
    if is_plastered(kind):
        dirty = 1.0 - (1.0 - dirty) * (1.0 - PLASTER_SHADED * lost * under_the_rim(key, points, inside))
    high, rested = walls.eased(up + 22.0 * three, *PLASTER_SOOT_FROM_CM), three + 0.5 * two
    if "soot" in kind:
        soot = kind["soot"] * np.maximum(high, walls.eased(rested, *SOOT_EDGE))
    else:
        soot = np.maximum(high, 0.75 * walls.eased(rested, 0.25, 1.1))
    foot = 1.0 - walls.eased(up + 11.0 * one + 6.0 * two, *WALL_FOOT_CM)
    soot = np.maximum(soot, WALL_FOOT_DIRT * foot)
    wet = kind.get("wet", 0.0)
    runs = noise([*key, 7], at * np.array([1.0, 0.1, 1.0]), (11.0, 19.0, 37.0)) * inside
    damp = wet * walls.eased(runs + 0.4 * one, -0.2, 0.8)
    shade = 0.82 * (1.0 - 0.45 * soot) * (1.0 - kind.get("damp_shade", 0.5) * damp) * (1.0 - WALL_FOOT_DARK * foot) * (1.0 + (PLASTER_BLOTS if is_plastered(kind) else 0.2) * one) * (1.0 - dirty)
    return weights(0.62 * (1.0 - lost), 0.9 * lost, 0.9 * soot + 0.5 * walls.eased(normals[..., 1], 0.12, 0.45), shade)


WALL_PAINT = {"seam": seam_paint, "lime": lime_paint, "fault": fault_paint, "brick": brick_paint}


def wall_entry(spec, kind_name):
    entry, kind = spec["walls"], spec["walls"]["kinds"][kind_name]
    lines = {line: kind[line] for line in walls.LINES}
    return {"seed": entry["seed"], "out_cm": kind["out_cm"], "in_cm": kind["in_cm"], "form_cm": kind["form_cm"], "most_cm": kind["most_cm"], "kinds": {kind_name: lines}, "grid": entry["grid"][spec["walls_by"]]}, lines


class Rock:
    def __init__(self, spec, heights):
        self.spec, self.heights = spec, heights
        self.known = {}

    def once(self, key, make):
        if key not in self.known:
            self.known[key] = make()
        return self.known[key]

    def calmed(self, calm_cm):
        rocks = {rock: self.heights[rock] for rock in walls.ROCKS}
        if not calm_cm:
            return rocks
        return {rock: gaussian_filter(height, calm_cm / TILE * len(height), mode="wrap") for rock, height in rocks.items()}

    def wall_fields(self, kind_name):
        entry, _ = wall_entry(self.spec, kind_name)
        calm = self.spec["walls"]["kinds"][kind_name].get("calm_cm", 0.0)
        key = (entry["out_cm"], entry["in_cm"], entry["form_cm"], self.spec["walls_by"], calm)
        fields = self.once(("wall", *key), lambda: walls.depth_fields(entry, self.calmed(calm)))
        places = self.once(("places", kind_name), lambda: walls.borders(entry, fields[0]))
        return entry, fields, places

    def wall_surface(self, kind_name, index, level):
        entry, fields, places = self.wall_fields(kind_name)
        kind = self.spec["walls"]["kinds"][kind_name]
        columns, rows = entry["grid"][level]
        made = walls.surface(entry, entry["kinds"][kind_name], fields[level], places, index, columns, rows)
        points = made["points"].copy()
        along, up = points[..., 2], points[..., 1]
        inside = walls.eased(HALF - np.abs(along), 0.0, 40.0)
        if "lean_cm" in kind:
            points[..., 0] += kind["lean_cm"] * walls.eased(up, 120.0, 215.0) * inside * (0.6 + 0.4 * walls.form(entry["seed"] + 60 + index, along, up))
            points[..., 0] = np.minimum(points[..., 0], entry["most_cm"])
        if "back_cm" in kind:
            points[..., 0] -= kind["back_cm"] * inside
        spacing = TILE / columns
        window = walls.eased(np.abs(HALF - np.abs(along[0])), walls.CUT_FROM_COLUMN * spacing, walls.CUT_FROM_COLUMN * spacing + walls.FADE_CM)
        lines = walls.layer_lines(entry["kinds"][kind_name], (entry["seed"], entry["seed"] + 1 + index), along[0], window)
        return kind, points, lines, inside

    def wall_points(self, kind_name, index, level):
        kind, points, lines, inside = self.wall_surface(kind_name, index, level)
        key = self.wall_key(kind_name, index)
        if "calm_cm" not in kind:
            return kind, points, lines, inside
        line = seam_line(kind["coal_top_cm"], points[0, :, 2], inside[0], key)
        return kind, cut_back(points, line, inside, key), level_lines(kind, line), inside

    def wall_key(self, kind_name, index):
        return [1, list(self.spec["walls"]["kinds"]).index(kind_name), index]

    def is_farthest(self, level):
        return level == len(self.spec["levels"]) - 1

    def behind_nearer(self, make, name, points, level):
        if not self.is_farthest(level):
            return points
        return behind(points, [self.once((name, nearer), lambda: make(nearer)) for nearer in range(level)])

    def shown_wall(self, kind_name, index, level, points):
        return self.behind_nearer(lambda nearer: self.wall_points(kind_name, index, nearer)[1], ("wall points", kind_name, index), points, level)

    def wall(self, kind_name, index, level):
        kind, points, lines, inside = self.wall_points(kind_name, index, level)
        key, shown = self.wall_key(kind_name, index), self.shown_wall(kind_name, index, level, points)
        foot = {kind["foot"]["material"]: debris.foot_of_wall(kind["foot"], key, level)} if "foot" in kind and not self.is_farthest(level) else {}
        if is_cut(kind) and not self.is_farthest(level):
            return {kind["material"]: self.flaked(kind, key, points, level), **foot}
        if is_cut(kind):
            behind_cm = PLASTER_THICK_CM + PLASTER_SHADOW_BEHIND_CM if is_plastered(kind) else LOSS_THICK_CM + LOSS_SHADOW_BEHIND_CM
            shown = shown - behind_cm * inside[..., None] * np.array([1.0, 0.0, 0.0])
        return {**self.skinned(kind, key, shown, points, lines, inside, level), **foot}

    def flaked(self, kind, key, points, level):
        uv = np.stack([points[..., 2] / TILE, 1.0 - points[..., 1] / TILE], axis=-1)
        made = forms.relaid(woven(points, outward(normals_of(points)), uv, np.ones((*points.shape[:2], 4)), True), 0, TILE)

        def loss_at(corners):
            return losses_on(kind, key, corners[..., :3] * shapes.METRE)

        if level == 0:
            loss = loss_at(made)
            near = (np.abs(loss).min(axis=1) < (PLASTER_FINER_CM if is_plastered(kind) else LOSS_FINER_CM)) | ((loss.min(axis=1) <= 0.0) & (loss.max(axis=1) > 0.0))
            made = np.concatenate([made[~near], quartered(made[near])])
        lime, stone, first, second, towards = parted(made, loss_at(made))
        faces = np.concatenate([limed(kind, key, lime, False), limed(kind, key, stone, True)])
        parts = [broken_flat(faces, WALL_CREASE_DEG[level]) if kind["paint"] in BED_PAINTS else faces, lip(kind, key, first, second, towards)]
        if is_plastered(kind):
            parts.append(plaster_crumbs(kind, key, level))
        return np.concatenate([*parts, cracks(kind, key, lime)] if level == 0 else parts)

    def skinned(self, kind, key, points, painted_as, lines, inside, level, darker=1.0):
        beds = kind["paint"] in BED_PAINTS
        normals = outward(normals_of(painted_as))
        uv = np.stack([points[..., 2] / TILE, 1.0 - points[..., 1] / TILE], axis=-1)
        paint = WALL_PAINT[kind["paint"]](kind, key, painted_as, normals, lines, inside)
        if beds:
            paint = break_paint(paint, normals, BED_DUST_LAYER[kind["paint"]])
        paint[..., 3] *= darker
        made = forms.relaid(woven(points, normals, uv, paint, True), 0, TILE)
        return {kind["material"]: broken_flat(made, WALL_CREASE_DEG[level]) if beds else made}

    def alcove(self, kind_name, index, level):
        kind, points, lines, inside = self.wall_points(kind_name, index, level)
        key = [9, *self.wall_key(kind_name, index)]
        deep = hollowed(key, points)
        shown = self.shown_wall(kind_name, index, level, points).copy()
        painted_as = points.copy()
        shown[..., 0] -= deep
        painted_as[..., 0] -= deep
        made = self.skinned(kind, key, shown, painted_as, lines, inside, level, 1.0 - ALCOVE_DARK * walls.eased(deep, 8.0, 80.0))
        return {material: creased(corners, CREASE_DEG[level]) for material, corners in made.items()}

    def joint(self, way, kind_name, index, level):
        kind = self.spec["walls"]["kinds"][kind_name]
        key = [10, list(self.spec["walls"]["kinds"]).index(kind_name), index, JOINT_WAYS.index(way)]
        made = {kind["material"]: self.broken_edge(kind, key, level)} if way == "out" else {}
        stones = debris.heaped(np.random.default_rng([SEED, 42, *key]), level, JOINT_STONES[level], lambda rng, long: beside_the_joint(way, rng, long), debris.MOUTH_TONE, debris.MOUTH_SHADE)
        if stones:
            made[kind["material"]] = np.concatenate([*made.values(), *stones])
        if way == "line" or way == "in" and index == 0:
            made |= standing_post(way, key, level)
        return made or {kind["material"]: self.broken_edge(kind, key, level, EDGE_DEEPEST_CM)}

    def broken_edge(self, kind, key, level, sunk_cm=0.0):
        across, up = edge_grid(key, level)
        low, high = EDGE_FROM_TO_CM
        up = np.where(np.abs(up - kind["coal_top_cm"]) == np.abs(up - kind["coal_top_cm"]).min(axis=0), kind["coal_top_cm"], up) if level == 0 and low < kind["coal_top_cm"] < high else up
        points, lost = bitten(key, across, up)
        points[..., [0, 2]] -= EDGE_BEHIND_CM[level] + sunk_cm
        flush = np.stack([np.zeros_like(up), np.clip(up, 0.0, walls.WALL_CM), np.zeros_like(up)], axis=-1)
        normals = outward_from_the_edge(points)
        paint = WALL_PAINT[kind["paint"]](kind, key, flush, normals, level_lines(kind, [kind["coal_top_cm"]]), np.zeros_like(up))
        paint[..., 3] = np.clip(paint[..., 3] * (1.0 - EDGE_HOLLOW * walls.eased(lost, 1.0, EDGE_DEEPEST_CM)), 0.0, 1.0)
        corners = in_quads(np.concatenate([points / shapes.METRE, normals, np.zeros((*up.shape, 2)), paint], axis=-1))
        corners[..., 6:8] = forms.wrapped(corners[..., :3], TILE / shapes.METRE)
        return creased(corners, EDGE_CREASE_DEG)

    def top_points(self, kind_name, index, level):
        kind, points, lines, inside = self.wall_surface(kind_name, index + 5, level)
        upper = self.spec["walls"]["upper"]
        rows = points[..., 1][:, 0]
        kept = rows >= walls.WALL_CM - upper["tall_cm"]
        points = points[kept].copy()
        points[..., 1] = (points[..., 1] - points[0, 0, 1]) * upper["tall_cm"] / (walls.WALL_CM - points[0, 0, 1])
        return kind, points, lines, inside[kept]

    def wall_top(self, kind_name, index, level):
        kind, points, lines, inside = self.top_points(kind_name, index, level)
        upper = self.spec["walls"]["upper"]
        normals = outward(normals_of(points))
        uv = np.stack([points[..., 2] / TILE, 1.0 - (points[..., 1] + upper["from_cm"]) / TILE], axis=-1)
        far = np.full_like(lines, -1000.0)
        tall = points.copy()
        tall[..., 1] += upper["from_cm"]
        paint = WALL_PAINT[kind["paint"]](kind, [2, list(self.spec["walls"]["kinds"]).index(kind_name), index], tall, normals, far if kind["paint"] != "lime" else lines, inside)
        shown = self.behind_nearer(lambda nearer: self.top_points(kind_name, index, nearer)[1], ("top points", kind_name, index), points, level)
        return {kind["material"]: forms.relaid(woven(shown, normals, uv, paint, True), 0, TILE)}

    def dense(self, kind_name, index, level):
        entry, _ = wall_entry({**self.spec, "walls_by": "dense"}, kind_name)
        fields = self.once(("dense", kind_name), lambda: walls.depth_fields(entry, {rock: self.heights[rock] for rock in walls.ROCKS}))
        places = self.once(("dense places", kind_name), lambda: walls.borders(entry, fields[0]))
        made = grime.dusty_rock("wall", index, walls.wall(entry, entry["kinds"][kind_name], fields[level], places, index, *entry["grid"][level]))
        for old, (new, repeats) in self.spec["special"].get("stone", {}).get(kind_name, {}).items():
            if old in made:
                made[new] = made.pop(old).copy()
                made[new][..., 6:8] *= repeats
        return {name: lived_in(corners, [3, index]) for name, corners in made.items()}

    def ground_field(self, entry, level):
        return self.once(("ground", entry["seed"], level), lambda: walls.depth_field(entry, self.heights["floor"], TILE / entry["cells"][level]))

    def shared(self, entry, level, across):
        field = self.ground_field(entry, level)
        calm = self.once(("calm", entry["seed"], level), lambda: gaussian_filter1d(field, CALM_COLUMNS * len(field) / entry["cells"][level], axis=1, mode="wrap"))
        place = self.once(("ground place", entry["seed"]), lambda: walls.border_place(self.ground_field(entry, 0), 0.0, TILE, 0.0))
        return walls.sampled(calm, np.full_like(across, place[0]), np.abs(across) + place[1])


def lived_in(corners, key):
    points = corners[..., :3] * shapes.METRE
    lived = Lived(key, points, walls.eased(HALF - np.abs(points[..., 2]), 0.0, 40.0))
    tint = lived.shade[..., None]
    for part, colour in ((lived.ochre, DENSE_OCHRE), (lived.fresh, DENSE_FRESH), (lived.damp, DENSE_WET)):
        tint = tint * (1.0 + part[..., None] * (np.array(colour) - 1.0))
    corners = corners.copy()
    corners[..., 8:11] = np.clip(corners[..., 8:11] * tint, 0.02, 1.0)
    return corners


def lattice(sides, cells, under):
    north, east, south, west = sides
    inside = np.linspace(-HALF, HALF, cells - 1)
    x = np.concatenate([[-HALF - under] * south, inside, [HALF + under] * north])
    z = np.concatenate([[-HALF - under] * west, inside, [HALF + under] * east])
    return np.meshgrid(x, z, indexing="ij")


def to_rock(sides, corners, x, z):
    far = np.full_like(x, 1e6)
    for rock, away in zip(sides, (HALF - x, HALF - z, HALF + x, HALF + z)):
        far = np.minimum(far, away) if rock else far
    for rock, (row, column) in zip(corners, ((1, 1), (-1, 1), (-1, -1), (1, -1))):
        far = np.minimum(far, np.hypot(x - row * HALF, z - column * HALF)) if rock else far
    return far


def open_edges(sides, x, z):
    return [(away, across) for rock, away, across in zip(sides, (HALF - x, HALF - z, HALF + x, HALF + z), (z, x, z, x)) if not rock]


def to_path(sides, x, z):
    far = np.hypot(x, z)
    for rock, (row, column) in zip(sides, ((1, 0), (0, 1), (-1, 0), (0, -1))):
        if rock:
            continue
        part = np.clip(x * row + z * column, 0.0, HALF)
        far = np.minimum(far, np.hypot(x - part * row, z - part * column))
    return far


def own_part(edges, fade):
    part = np.ones_like(edges[0][0]) if edges else 1.0
    for away, _ in edges:
        part = part * walls.eased(away, 0.0, fade)
    return part


def swell(across):
    away = np.abs(across)
    return EDGE_SWELL_CM * (1.0 + 0.6 * np.sin(away / 31.0 + 1.0) + 0.4 * np.sin(away / 14.3 + 2.2))


def with_borders(rock, entry, level, relief, edges, fade, raised=None):
    if not edges:
        return relief
    parts = [walls.eased(away, 0.0, fade) for away, _ in edges]
    whole = np.prod(parts, axis=0)
    total, mixed = whole + 1e-9, relief * whole
    for at, (_, across) in enumerate(edges):
        others = np.prod([part for index, part in enumerate(parts) if index != at], axis=0) if len(parts) > 1 else 1.0
        weight = (1.0 - parts[at]) * (others + 1e-6)
        own = rock.shared(entry, level, across) - (raised(across) if raised else 0.0)
        total, mixed = total + weight, mixed + own * weight
    return mixed / total


def met_at_edges(sides, x, z, height, coarse_x, coarse_z, coarse_height):
    height = height.copy()
    for rock_there, along_x, at in zip(sides, (False, True, False, True), (HALF, HALF, -HALF, -HALF)):
        if rock_there:
            continue
        if along_x:
            column, coarse = int(np.argmin(np.abs(z[0] - at))), int(np.argmin(np.abs(coarse_z[0] - at)))
            height[:, column] = np.interp(x[:, column], coarse_x[:, coarse], coarse_height[:, coarse])
        else:
            row, coarse = int(np.argmin(np.abs(x[:, 0] - at))), int(np.argmin(np.abs(coarse_x[:, 0] - at)))
            height[row] = np.interp(z[row], coarse_z[coarse], coarse_height[coarse])
    return height


def parse(key):
    sides, corners = key.split("_")
    return tuple(value == "1" for value in sides), tuple(value == "1" for value in corners)


def floor(rock, kind_name, key, index, level, heights_alone=False, bare=()):
    entry = rock.spec["floors"]
    sides, corners = parse(key)
    x, z = lattice(sides, entry["cells"][level], entry["under_wall_cm"])
    seed = [3, list(entry["kinds"]).index(kind_name), int(key.replace("_", ""), 2), index]
    edges = open_edges(sides, x, z)
    part = own_part(edges, entry["edge_fade_cm"])
    field = rock.ground_field(entry, level)
    own = walls.sampled(field, *walls.posed(walls.pose(index + int(key[:4], 2), 0.0, TILE), x, z + HALF))
    own = own + entry["form_cm"] * walls.form(entry["seed"] + index, x, z + HALF)
    relief = with_borders(rock, entry, level, own, edges, entry["edge_fade_cm"])
    far, path = to_rock(sides, corners, x, z), to_path(sides, x, z)
    wander = FOOT_WANDER_CM * walls.form(entry["seed"] + 50 + index, x * 2.0, z * 0.5) * part
    kind = entry["kinds"][kind_name]
    ground = np.stack([x, np.zeros_like(x), z], axis=-1) / shapes.METRE
    bank = kind.get("bank")
    if bank:
        tall = 1.0 + (np.interp(noise([*seed, 21], ground, BANK_ALONG_CM), [-1.2, 1.2], bank["tall"]) - 1.0) * part
        wide = 1.0 + (np.interp(noise([*seed, 22], ground, BANK_ALONG_CM), [-1.2, 1.2], bank["wide"]) - 1.0) * part
        rise = np.interp((far - wander) / wide, entry["reach_cm"], entry["rise_cm"]) * tall
        rise = rise + bank["lumps_cm"] * noise([*seed, 23], ground, BANK_LUMPS_CM) * walls.eased(rise, 0.5, 4.0) * part
        heaped = walls.eased(rise, 0.3, 2.5)
    else:
        rise = np.interp(far - wander, entry["reach_cm"], entry["rise_cm"])
        heaped = 0.0
    low, high = entry["trodden_to_cm"]
    rough = entry["trodden"] + (1.0 - entry["trodden"]) * walls.eased(path, low, high)
    relief = relief * rough
    relief = np.where(path < high, np.minimum(relief, entry["most_in_middle_cm"]), relief)
    ruts = entry["ruts"]
    flat = np.stack([x, np.zeros_like(x), z], axis=-1) / shapes.METRE
    held = part * walls.eased(noise([*seed, 7], flat), -0.9, 0.1) * kind.get("ruts", 1.0)
    step = TILE / (entry["cells"][0] - 2)
    gauge = (round(ruts["half_gauge_cm"] / step - 0.5) + 0.5) * step
    beside = path - gauge - ruts["wander_cm"] * walls.form(entry["seed"] + 70 + index, x, z + HALF) * part
    rut = np.exp(-((beside / ruts["wide_cm"]) ** 2)) * held
    lip = np.exp(-(((np.abs(beside) - 1.7 * ruts["wide_cm"]) / ruts["wide_cm"]) ** 2)) * held
    low = noise([*seed, 8], flat, ruts["hollows_cm"])
    hollow = walls.eased(low, 0.55, 1.2) * np.exp(-((beside / (ruts["pool_wide"] * ruts["wide_cm"])) ** 2)) * part
    around = walls.eased(low, 0.1, 0.8) * np.exp(-((beside / (ruts["shore_wide"] * ruts["pool_wide"] * ruts["wide_cm"])) ** 2)) * part
    wobble = noise([*seed, 9], flat)
    ditch, channel = 0.0, 0.0
    if "unlike" in kind:
        one_side = walls.eased(noise([*seed, 12], flat, UNLIKE_CM), *kind["unlike"])
        hollow, around = hollow * one_side, around * one_side
        rut_water = walls.eased(noise([*seed, 14], flat, UNLIKE_CM), *kind["unlike"])
    else:
        rut_water = 1.0
    if "patches" in kind:
        told = kind["patches"]
        lying = walls.eased(noise([*seed, 13], flat, told["sizes_cm"]) + 0.5 * wobble, *told["from"]) * part * (1.0 - walls.eased(path, told["to_cm"], told["to_cm"] + 30.0))
        nearly = walls.eased(noise([*seed, 13], flat, told["sizes_cm"]) + 0.5 * wobble, told["from"][0] - told.get("halo", 0.0), told["from"][1]) * part * (1.0 - walls.eased(path, told["to_cm"], told["to_cm"] + 30.0))
        hollow, around = np.maximum(hollow, lying), np.maximum(around, nearly if "halo" in told else walls.eased(lying, 0.0, 0.5))
    if "drain" in kind and key.startswith(STRAIGHT):
        told = kind["drain"]
        beside_wall = z - told["at_cm"] - told["wander_cm"] * walls.form(entry["seed"] + 90 + index, x, z + HALF) * part
        channel = np.exp(-((beside_wall / told["wide_cm"]) ** 2))
        around = np.maximum(around, np.exp(-((beside_wall / (2.2 * told["wide_cm"])) ** 2)))
        ditch = told["deep_cm"] * channel * part
    for along, across, long, wide in ruts["middle"].get(key.split("_")[0], [[]] * (index + 1))[index] if kind.get("middle", True) else []:
        out = np.hypot((x - along) / long, (z - across) / wide) + MIDDLE_WOBBLE * wobble
        hollow = np.maximum(hollow, (1.0 - walls.eased(out, 0.4, 1.0)) * part)
        around = np.maximum(around, (1.0 - walls.eased(out, 0.8, 0.8 + 0.5 * ruts["shore_wide"])) * part)
    height = rise + relief + ruts["deep_cm"] * (ruts["lip"] * lip - rut) - kind.get("hollow_cm", ruts["hollow_cm"]) * hollow - ditch
    hollow = np.maximum(hollow, channel)
    height = np.where(far < entry["reach_cm"][1], np.maximum(height, 0.0), height)
    if heights_alone:
        return x, z, height
    coarsest = len(entry["cells"]) - 1
    if level < coarsest:
        height = met_at_edges(sides, x, z, height, *floor(rock, kind_name, key, index, coarsest, True))
    points = np.stack([x, height, z], axis=-1)
    normals = glb.unit(np.cross(np.gradient(points, axis=1), np.gradient(points, axis=0)))
    at = points / shapes.METRE
    one, two = (noise([*seed, at_part], at) * part for at_part in range(2))
    wet = kind["wet"]
    mud = wet * walls.eased(-relief / max(entry["in_cm"], 1e-6) + 0.6 * two + 1.2 * wet, 0.1, 1.6) * walls.eased(far, 10.0, 45.0)
    soaked = min(1.0, ruts["soak"] * wet)
    stands = ruts["water"] * kind.get("stands", 1.0) * soaked * np.maximum(walls.eased(hollow, 0.25, 0.9), kind.get("line", ruts["line"]) * rut_water * walls.eased(rut, 0.2, 0.6))
    shore = soaked * kind.get("shore", ruts["shore"]) * np.maximum(around, rut_water * walls.eased(rut, 0.0, 0.3))
    film = soaked * ruts["film"] * (1.0 - walls.eased(path, low * 0.5, high)) * walls.eased(one, -0.7, 0.5)
    mud = np.maximum(np.maximum(np.maximum(ruts["damp"] * mud, film), stands), shore)
    ragged = path + 26.0 * one + 14.0 * two
    trodden = np.maximum(1.0 - walls.eased(ragged, low * 0.25, high + 22.0), rut) * kind.get("trodden", 1.0)
    rubble = np.maximum(np.maximum(walls.eased(ragged, low * 0.5, high + 40.0), heaped), kind.get("strewn", 0.0) * walls.eased(one - two, 0.2, 0.9))
    shade = (0.6 + 0.12 * rubble) * (1.0 - 0.6 * (1.0 - walls.eased(far + 10.0 * two, 0.0, 42.0))) * (1.0 - kind.get("wet_shade", ruts["wet_shade"]) * mud) * (1.0 + 0.25 * two) * kind.get("shade", 1.0) * (1.0 - kind.get("bank_shade", 0.0) * heaped) * (1.0 - kind.get("wet_edge", 0.0) * around)
    paint = weights(0.7 * trodden, 0.8 * rubble, 0.95 * mud, shade)
    made = woven(points, normals, np.stack([x / TILE, z / TILE], axis=-1), paint, False)

    def ground_at(at_x, at_z):
        return float(height[np.abs(x[:, 0] - at_x).argmin(), np.abs(z[0] - at_z).argmin()])

    return {kind.get("material", entry["material"]): np.concatenate([made, debris.feet(seed, level, sides, corners, bare, ground_at)])}


def jittered(x, z, seed, cells):
    rng = np.random.default_rng([SEED, 15, *seed])
    room = walls.eased(np.minimum(HALF - np.abs(x), HALF - np.abs(z)), 0.0, 34.0) * JITTER * TILE / (cells - 2)
    return x + room * rng.uniform(-1.0, 1.0, x.shape), z + room * rng.uniform(-1.0, 1.0, x.shape)


def plates(entry, kind, seed, x, z, fade):
    rng = np.random.default_rng([SEED, 5, *seed])
    columns, rows = kind["plates"]
    grid = np.stack(np.meshgrid((np.arange(columns) + 0.5) / columns * 2.0 - 1.0, (np.arange(rows) + 0.5) / rows * 2.0 - 1.0), axis=-1).reshape(-1, 2)
    sites = (grid + rng.uniform(-0.6, 0.6, grid.shape) / np.array([columns, rows])) * HALF
    steps = np.resize(np.array(kind["steps_cm"], dtype=float), len(sites))
    rng.shuffle(steps)
    tilts = rng.uniform(-PLATE_TILT, PLATE_TILT, sites.shape)
    number = int(rng.integers(0, 1000))
    at = np.stack([x, np.zeros_like(x), z], axis=-1) / shapes.METRE
    warped = [value + WARP_CM * walls.form(number + axis, x * 3.0, z * 3.0) + RAGGED_CM * noise([*seed, 51 + axis], at, RAGGED_SIZES_CM) for axis, value in enumerate((x, z))]
    away = np.sqrt(((np.stack(warped, axis=-1)[..., None, :] - sites) ** 2).sum(axis=-1))
    order = np.argsort(away, axis=-1)[..., :2]
    first, second = np.moveaxis(np.take_along_axis(away, order, axis=-1), -1, 0)
    lying = steps + ((np.stack([x, z], axis=-1)[..., None, :] - sites) * tilts).sum(axis=-1)
    own, other = np.moveaxis(np.take_along_axis(lying, order, axis=-1), -1, 0)
    wide = np.maximum(BREAK_CM, BREAK_SLANT * np.abs(own - other))
    kept = 0.5 + 0.5 * np.clip((second - first) / wide, 0.0, 1.0)
    return (own * kept + other * (1.0 - kept)) * fade + broken_small(kind, seed, x, z) * fade, second - first


def drawn_up(height, from_edge, broken):
    most, kept = np.interp(from_edge, *HANGS_AT_THE_EDGE_CM), walls.eased(from_edge, 0.0, EDGE_CALM_CM)
    less = np.where(height < -most, -most + HANGS_ON * (height + most), height)
    beside = 1.0 - walls.eased(from_edge, 24.0, 60.0)
    return height + kept * (less - height + 0.7 * beside * np.where(height < 0.0, np.abs(broken), broken))


def broken_small(kind, seed, x, z):
    if "small_cm" not in kind:
        return np.zeros_like(x)
    rng = np.random.default_rng([SEED, 6, *seed])
    sites = rng.uniform(-HALF, HALF, (SMALL_PLATES, 2))
    steps, tilts = rng.uniform(-kind["small_cm"], kind["small_cm"], SMALL_PLATES), rng.uniform(-SMALL_TILT, SMALL_TILT, (SMALL_PLATES, 2))
    away = np.stack([x, z], axis=-1)[..., None, :] - sites
    nearest = np.hypot(away[..., 0], SMALL_LONG * away[..., 1]).argmin(axis=-1)
    along = np.take_along_axis(away, nearest[..., None, None], axis=-2)[..., 0, :]
    return steps[nearest] + (along * tilts[nearest]).sum(axis=-1)


def roof_paint(kind, seed, points, normals, part, crack, caps):
    at = points / shapes.METRE
    one, two = (noise([*seed, at_part], at) * part for at_part in range(2))
    near_cap = sum(np.exp(-(((points[..., 0] - cap) / 15.0) ** 2)) for cap in caps)
    edge = 1.0 - walls.eased(crack, 0.0, 9.0)
    shade = 0.5 * (1.0 - 0.5 * np.clip(near_cap, 0.0, 1.0)) * (1.0 + 0.35 * one)
    if kind["paint"] == "shale":
        return weights(0.15, 0.62, 0.45 * edge * part, shade)
    if kind["paint"] == "coal":
        return weights(0.62, 0.25 * walls.eased(two, 0.3, 1.0), 0.4 * edge * part, shade * 1.25)
    if kind["paint"] == "brick":
        return weights(0.62 * (1.0 - walls.eased(one, 0.5, 1.1)), 0.7 * walls.eased(one, 0.5, 1.1), 0.75 + 0.2 * two, shade * 1.1)
    return None


def roof(rock, kind_name, fit_name, sides_key, variant, level):
    entry = rock.spec["roofs"]
    kind, fit = entry["kinds"][kind_name], entry["fits"][fit_name]
    sides = tuple(value == "1" for value in sides_key)
    lamp = variant == "lamp"
    index = 9 if lamp else LETTERS.index(variant)
    seed = [list(entry["kinds"]).index(kind_name), list(entry["fits"]).index(fit_name), int(sides_key, 2), index]
    x, z = jittered(*lattice(sides, entry["cells"][level], 10.0), seed, entry["cells"][level])
    edges = open_edges(sides, x, z)
    low, high = entry["edge_fade_cm"]
    part = own_part(edges, high)
    border = own_part(edges, low + (high - low) * 0.5) if edges else 1.0
    field = rock.ground_field({**entry, "cells": entry["cells"]}, level)
    own = walls.sampled(field, *walls.posed(walls.pose(index + 4, 0.0, TILE), x, z + HALF)) + entry["form_cm"] * walls.form(entry["seed"] + index, x, z + HALF)
    relief = with_borders(rock, entry, level, own, edges, high, swell)
    levels, crack = plates(entry, kind, seed, x, z, border)
    height = -levels - relief
    if "arch_cm" in kind:
        height = height - kind["arch_cm"] * (np.minimum(to_path(sides, x, z), HALF) / HALF) ** 2
    caps = entry["caps_cm"] if fit_name != "open" else []
    if kind["paint"] == "boards":
        board = np.floor((z + HALF) / BOARD_CM)
        sag = 5.0 * np.cos(math.pi * (x - np.round(x / 100.0) * 100.0) / 100.0) ** 2 - 5.0
        own_board = np.random.default_rng([SEED, 6]).uniform(-1.6, 1.6, 64)[board.astype(int) % 64]
        height = (own_board - sag * (0.4 + 0.6 * np.abs(np.sin(board * 2.4)))) * (1.0 if fit_name != "open" else 0.5)
    for cap in caps:
        if cap == 0 and lamp:
            continue
        near, far = entry["cap_half_cm"]
        half = near + (far - near) * (walls.form(entry["seed"] + 400 + 10 * index + int(cap // 100), z * 3.0, x) + 1.0) / 2.0
        over = 1.0 - walls.eased(np.abs(x - cap), half - EDGE_CM, half + CAP_SLANT_CM)
        height = height + (np.clip(-levels, *fit["over_caps_cm"]) - relief * 0.5 - height) * over
    if lamp:
        away = walls.eased(np.hypot(x, z), *SPOT_CM)
        height = height * away - LAMP_RELIEF * relief * (1.0 - away)
    height = forms.settled(height, fit["lowest_cm"], fit["highest_cm"])
    if edges and "small_cm" in kind:
        height = drawn_up(height, np.min([away for away, _ in edges], axis=0), broken_small(kind, seed, x, z))
    points = np.stack([x, height, z], axis=-1)
    normals = glb.unit(np.cross(np.gradient(points, axis=0), np.gradient(points, axis=1)))
    uv = np.stack([x / TILE, z / TILE], axis=-1)
    if kind["paint"] == "boards":
        return {kind["material"]: wooden(woven(points, normals, uv, np.zeros((*x.shape, 0)), True), seed, "sawn", (1.0, 0.0, 0.0))}
    paint = roof_paint(kind, seed, points, normals, part, crack, caps)
    if edges and kind["paint"] != "brick":
        nearest = np.min([away for away, _ in edges], axis=0)
        paint[..., 3] *= 1.0 - HANGING_DARK * walls.eased(-height, *HANGING_CM) * (1.0 - walls.eased(nearest, *HANGING_FROM_EDGE_CM))
    made = forms.relaid(woven(points, normals, uv, paint, True), 1, TILE)
    return {kind["material"]: made if kind["paint"] == "brick" else creased(made, CREASE_DEG[level])}


def creased(corners, degrees):
    corners = corners.copy()
    corners[..., 3:6] = shapes.smooth_normals(corners[..., :3], degrees)
    return corners


def broken_flat(corners, degrees):
    corners, flat = corners.copy(), shapes.flat_normals(corners[..., :3])[:, None, :]
    turned = (corners[..., 3:6] * flat).sum(axis=-1, keepdims=True) < math.cos(math.radians(degrees))
    corners[..., 3:6] = np.where(turned, glb.unit(corners[..., 3:6] + flat), corners[..., 3:6])
    return corners


def wooden(corners, seed, style, grain):
    import wood
    return wood.toned(corners, seed, style, grain)


def bearer(seed, level):
    import wood
    rng = np.random.default_rng([SEED, 40, *seed])
    round_log = wood.log(rng, BEARER_LONG_CM, rng.uniform(*BEARER_CM), BEARER_SIDES[level], BEARER_ROWS[level])
    lying = wood.lying(round_log, "z", (BEARER_OUT_CM, BEARER_UP_CM + CAP_HIGH_CM, 0.0), rng.uniform(-BEARER_YAW_DEG, BEARER_YAW_DEG), BEARER_LONG_CM)
    made = wood.toned(lying, [40, *seed], "old")
    made[..., 1] -= CAP_HIGH_CM / shapes.METRE
    return {wood.TIMBER: made}


def step(rock, height, index, level):
    entry = rock.spec["roofs"]
    columns, rows = STEP_GRID[level]
    seed = [7, int(height), index]
    rng = np.random.default_rng([SEED, 17, *seed])
    row, along = np.meshgrid(np.arange(rows + 2, dtype=float), np.linspace(-HALF - 8.0, HALF + 8.0, columns + 1), indexing="ij")
    along[1:, 1:-1] += rng.uniform(-JITTER, JITTER, along[1:, 1:-1].shape) * (TILE + 16.0) / columns
    line = np.stack([along, np.zeros_like(along), np.zeros_like(along)], axis=-1) / shapes.METRE
    wave = noise(seed, line, STEP_WAVES_CM)
    lowest, highest = STEP_LOW_CM
    low = lowest + (highest - lowest) * walls.eased(wave, -1.3, 1.3)
    up = np.clip((row - 2.0) / (rows - 1.0), 0.0, 1.0)
    tall = low + (height + 10.0 - low) * up
    at = np.stack([along, tall, np.zeros_like(along)], axis=-1) / shapes.METRE
    depth = 5.0 + noise([*seed, 1], at) + 1.8 * noise([*seed, 3], at, STEP_FORMS_CM) + 3.0 * (1.0 - up)
    under, uneven, hangs = STEP_UNDER_CM
    tall[1], depth[1] = hangs + 0.4 * (low[1] - hangs), under + uneven * wave[1]
    tall[0], depth[0] = STEP_BEHIND_CM[1], depth[1] - STEP_BEHIND_CM[0]
    points = np.stack([depth, tall, along], axis=-1)
    normals = normals_of(points)
    kind = entry["kinds"]["shale"]
    shade = STEP_SHADE * (1.0 + 0.3 * wave)
    coal, shale_part = STEP_TONE
    paint = weights(coal + 0.1 * wave, shale_part - 0.1 * wave, 0.1 * walls.eased(-normals[..., 1], 0.3, 0.8), shade)
    below, above = STEP_AS_ROOF_CM
    like_the_roof = walls.eased(tall + 7.0 * wave, max(height + below, 2.0), height + above)[..., None]
    paint = paint + (STEP_AS_ROOF - paint) * like_the_roof
    made = woven(points, normals, np.stack([along / TILE, 1.0 - tall / TILE], axis=-1), paint, True)
    return {kind["material"]: creased(forms.relaid(made, 0, TILE), CREASE_DEG[level]), **bearer(seed, level)}


def mounds(rng, x, z, out, wide, ragged):
    shape = np.zeros_like(x)
    middles = np.linspace(-wide / 2.0, wide / 2.0, 2 * MOUNDS + 1)[1::2] + rng.uniform(-16.0, 16.0, MOUNDS)
    for order, middle in enumerate(middles):
        reach, half = out * rng.uniform(*MOUND_FROM_WALL_CM) * (1.0 - MOUND_RAGGED * (1.0 - ragged)), rng.uniform(*MOUND_WIDE_CM) / 2.0 + wide / (4.0 * MOUNDS)
        tall = 1.0 if order == int(len(middles) // 2) else rng.uniform(*MOUND_TALL)
        shape = np.maximum(shape, tall * np.clip(1.0 - x / reach, 0.0, 1.0) * np.clip(1.0 - ((z - middle) / half) ** 2, 0.0, 1.0) ** 1.5)
    return shape * walls.eased(wide / 2.0 - np.abs(z) - 6.0 * (1.0 + ragged), 0.0, MOUND_SIDE_CM)


def lying_on(normal, turned_deg):
    up = glb.unit(normal)
    ahead = glb.unit(np.cross(up, np.array([math.cos(math.radians(turned_deg)), 0.0, math.sin(math.radians(turned_deg))])))
    return np.stack([ahead, up, np.cross(ahead, up)], axis=-1)


def sunk_slabs(seed, level, whole, points, normals):
    rng = np.random.default_rng([SEED, 36, *seed])
    rows, columns = points.shape[:2]
    made = []
    for _ in range(SLABS[whole][level]):
        size = np.array([rng.uniform(*span) for span in SLABS_CM[whole]])
        part, along, turned = rng.uniform(0.3, 0.7), rng.uniform(0.2, 0.8), rng.uniform(0.0, 360.0)
        lean = rng.normal(size=3) * SLAB_UNEVEN
        own = np.random.default_rng(rng.integers(2**32))
        spot = (int(part * (rows - 1)), int(along * (columns - 1)))
        up = glb.unit(normals[spot] + lean)
        middle = points[spot] - SLAB_SUNK * size[1] * up
        one = shapes.moved(forms.lump(own, size, SLAB_CORNERS[level]), lying_on(up, turned), middle / shapes.METRE)
        if not whole:
            one[..., 0] -= max(0.0, float(one[..., 0].max()) - HEAP_REACH_CM / shapes.METRE)
        made.append(debris.painted(own, one, SLAB_TONE, rng.uniform(*SLAB_SHADE)))
    return made


def strewn(seed, level, whole, points):
    rng = np.random.default_rng([SEED, 37, *seed])
    ground = points.reshape(-1, 3)
    made = []
    for order in range(STONE_GROUPS[whole]):
        far = rng.uniform(24.0, FALL_CM - 12.0) * rng.choice((-1.0, 1.0)) if whole else rng.uniform(*(HEAP_FOOT_CM if order % 2 else (16.0, 48.0)))
        middle = rng.uniform(-105.0, 105.0)

        def on_the_heap(rng, long):
            out, along = far + 0.6 * STONES_SPREAD_CM * rng.normal(), float(np.clip(middle + STONES_SPREAD_CM * rng.normal(), -132.0, 132.0))
            out = float(np.clip(out, -FALL_CM, FALL_CM) if whole else np.clip(out, 12.0, HEAP_REACH_CM - 0.5 * long))
            near = np.hypot(ground[:, 0] - out, ground[:, 2] - along).argmin()
            return out, max(0.0, float(ground[near, 1])), along

        made += debris.heaped(rng, level, STONES_IN_A_GROUP, on_the_heap, STONE_TONE, STONE_SHADE)
    return made


def heap(rock, index, level, whole=False):
    entry = rock.spec["floors"]
    cells = (20, 12, 8)[level] if not whole else (34, 19, 9)[level]
    seed = [8, int(whole), index]
    rng = np.random.default_rng([SEED, *seed])
    if whole:
        x, z = np.meshgrid(np.linspace(-FALL_CM, FALL_CM, cells + 1), np.linspace(-HALF - 6.0, HALF + 6.0, cells + 1), indexing="ij")
        ridge = rng.uniform(-18.0, 18.0)
        shape = np.clip(1.0 - np.abs(x - ridge - 14.0 * walls.form(int(rng.integers(0, 999)), z, x)) / (FALL_CM - 22.0), 0.0, 1.0) ** 0.8
        tall = 236.0
    else:
        out, tall, wide = HEAP_CM
        x, z = np.meshgrid(np.linspace(-4.0, out, cells + 1), np.linspace(-wide / 2.0, wide / 2.0, cells + 1), indexing="ij")
        ragged = np.clip(noise([*seed, 64], np.stack([x * 0.0, x * 0.0, z], axis=-1) / shapes.METRE, RAGGED_SIZES_CM), -1.0, 1.0)
        shape = mounds(rng, x, z, out, wide, ragged)
        tall = tall * rng.uniform(0.8, 1.0)
        shape = HEAP_BLUNT * np.tanh(shape / HEAP_BLUNT)
    at = np.stack([x, x * 0.0, z], axis=-1) / shapes.METRE
    lumps = noise(seed, at, (11.0, 17.0, 26.0, 39.0)) * np.clip(shape * 4.0, 0.0, 1.0)
    height = tall * shape + 7.0 * lumps * np.sqrt(np.clip(shape, 0.0, 1.0)) - 1.5
    points = np.stack([x, height, z], axis=-1)
    normals = glb.unit(np.cross(np.gradient(points, axis=1), np.gradient(points, axis=0)))
    shade = 0.6 * (1.0 + 0.3 * lumps) * (1.0 - 0.3 * walls.eased(height, 150.0, 230.0))
    paint = weights(0.3 * (1.0 - walls.eased(shape, 0.0, 0.15)), np.full_like(x, 0.8), 0.25 * walls.eased(lumps, 0.6, 1.3), shade)
    ground = forms.relaid(woven(points, normals, np.stack([x / TILE, z / TILE], axis=-1), paint, False), 1, TILE)
    made = {entry["material"]: np.concatenate([ground, *strewn(seed, level, whole, points)])}
    slabs = sunk_slabs(seed, level, whole, points, normals)
    if slabs:
        made["look_seam"] = np.concatenate(slabs)
    return made


def edge_grid(key, level):
    rng = np.random.default_rng([SEED, 35, *key])
    low, high = EDGE_FROM_TO_CM
    rows, columns = EDGE_ROWS[level], np.asarray(EDGE_ACROSS_CM[level])
    steps = np.exp(rng.uniform(-0.8, 0.8, rows))
    up = low + (high - low) * np.concatenate([[0.0], np.cumsum(steps) / steps.sum()])
    least = np.minimum(np.diff(up, prepend=low - 9.0), np.diff(up, append=high + 9.0))
    slip = np.clip(EDGE_UNEVEN_CM * rng.normal(size=(rows + 1, len(columns))), -0.42 * least[:, None], 0.42 * least[:, None])
    slip[[0, -1]] = 0.0
    inner = np.pad(rng.uniform(-0.3, 0.3, (rows + 1, len(columns) - 2)), ((0, 0), (1, 1)))
    gaps = np.minimum(np.diff(columns, prepend=columns[0]), np.diff(columns, append=columns[-1]))
    return columns + inner * gaps, up[:, None] + slip


def bitten(key, across, up):
    rng = np.random.default_rng([SEED, 36, *key])
    away = np.abs(across)
    rise = EDGE_PROUD_CM + (EDGE_SUNK_CM - EDGE_PROUD_CM) * np.clip((away - EDGE_FLAT_CM) / (EDGE_ACROSS_CM[0][-1] - EDGE_FLAT_CM), 0.0, 1.0)
    rise = rise + EDGE_ROUGH_CM * rng.normal(size=across.shape) * (away < 20.0)
    points = np.stack([np.where(across > 0.0, -across, rise), up, np.where(across > 0.0, rise, across)], axis=-1)
    whole = points.copy()
    least, most = EDGE_BITE_CM
    for _ in range(EDGE_BITES):
        half = least * (most / least) ** rng.uniform()
        middle, turned = rng.uniform(*EDGE_FROM_TO_CM), math.pi / 4.0 + EDGE_BITE_TURN * rng.uniform(-1.0, 1.0)
        way = np.array([math.sin(turned), rng.uniform(-0.5, 0.5), math.cos(turned)])
        way /= np.linalg.norm(way)
        deep = min(half * rng.uniform(*EDGE_BITE_DEEP), EDGE_DEEPEST_CM)
        reach = EDGE_PROUD_CM * (way[0] + way[2]) - deep + rng.uniform(*EDGE_BITE_STEEP) * np.maximum(np.abs(points[..., 1] - middle) - half, 0.0)
        out = points - np.array([0.0, middle, 0.0])
        points[..., [0, 2]] -= np.maximum(out @ way - reach, 0.0)[..., None] * way[[0, 2]]
    lost = np.linalg.norm(points - whole, axis=-1)
    kept = np.minimum(EDGE_DEEPEST_CM / np.maximum(lost, 1e-6), 1.0)
    return whole + (points - whole) * kept[..., None], np.minimum(lost, EDGE_DEEPEST_CM)


def outward_from_the_edge(points):
    down, along = np.gradient(points, axis=0), np.gradient(points, axis=1)
    normals = glb.unit(np.cross(down, along))
    return normals if normals[..., [0, 2]].sum() > 0.0 else -normals


def in_quads(grid):
    a, b, c, d = grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]
    short = np.linalg.norm(a[..., :3] - c[..., :3], axis=-1) < np.linalg.norm(b[..., :3] - d[..., :3], axis=-1)
    first = np.where(short[..., None, None], np.stack([a, b, c], axis=-2), np.stack([a, b, d], axis=-2))
    second = np.where(short[..., None, None], np.stack([a, c, d], axis=-2), np.stack([b, c, d], axis=-2))
    corners = np.concatenate([first.reshape(-1, 3, grid.shape[-1]), second.reshape(-1, 3, grid.shape[-1])])
    faces = np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3])
    outwards = (faces * corners[..., 3:6].mean(axis=1)).sum() > 0.0
    return corners if outwards else corners[:, ::-1]


def standing_post(way, key, level):
    import wood
    rng = np.random.default_rng([SEED, 37, *key])
    girth = rng.uniform(*JOINT_POST_CM)
    out = girth / 2.0 + 2.0
    leans = rng.uniform(-1.0, 1.0, 2) * JOINT_POST_LEAN_DEG
    post = wood.log(rng, JOINT_POST_TALL_CM, girth, JOINT_POST_SIDES[level], JOINT_POST_ROWS[level])
    post = shapes.moved(post, shapes.turn("x", leans[0]) @ shapes.turn("z", leans[1]) @ shapes.turn("y", rng.uniform(0.0, 360.0)), np.array([out, -JOINT_POST_SUNK_CM, out if way == "in" else 0.0]) / shapes.METRE)
    return {wood.TIMBER: wood.toned(post, key, "old")}


def beside_the_joint(way, rng, long):
    out, along = rng.uniform(*JOINT_STONES_CM, 2)
    if way == "line":
        along *= rng.choice((-1.0, 1.0))
    elif way == "out":
        out, along = (out, -along) if rng.uniform() < 0.5 else (-along, out)
    return out, 9.0 - 0.3 * max(out, along if way == "in" else 0.0), along


LETTERS = "abcdefghijklmnopqrstuvwxyz"
