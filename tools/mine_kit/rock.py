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
HEAP_REACH_CM = 67.0
SLABS = ((5, 3, 0), (6, 4, 0))
SLABS_CM = (((26.0, 42.0), (8.0, 13.0), (18.0, 30.0)), ((44.0, 76.0), (11.0, 18.0), (28.0, 46.0)))
SLAB_CORNERS = (22, 12, 8)
SLAB_SUNK = 0.08
SLAB_UNEVEN = 0.14
SLAB_TONE = (0.3, 0.6, 0.1)
SLAB_SHADE = (0.34, 0.52)
STONE_GROUPS = (6, 8)
STONES_IN_A_GROUP = 5
STONES_SPREAD_CM = 16.0
STONE_TONE = (0.0, 0.85, 0.1)
STONE_SHADE = (0.45, 0.75)
JOINT_GRID = ((8, 22), (5, 11), (3, 5))
JOINT_UP_CM = (-4.0, 252.0)
JOINT_BLOCKS_CM = (26.0, 60.0)
JOINT_STEP_CM = 3.0
JOINT_IN_CM = 20.0
JOINT_OUT_CM = 6.0
JOINT_FOOT_CM = 6.0
JOINT_BEHIND_CM = 3.0
JOINT_TURN_DEG = 53.0
JOINT_EDGE = 0.45
FALL_CM = 140.0
SIDE_NAMES = ("north", "east", "south", "west")
BREAKS_CM = (52.0, 112.0, 172.0)
BREAKS_ASIDE_CM = 8.0
BREAKS_APART_CM = 22.0
BREAKS_LEAN = (0.07, 0.12)
BREAKS_RAGGED_CM = 4.0
BREAKS_RAGGED_SIZES_CM = (17.0, 27.0, 43.0)
CHIPPED_CM = 2.5
CHIPPED_SIZES_CM = (15.0, 22.0, 37.0)
BREAKS_WIDE_CM = 5.0
SEAM_RAGGED_CM = 3.0
SEAM_BACK_CM = (2.5, 4.5)
SEAM_EDGE_CM = (0.5, 2.5)
PROUD_CM = (0.0, 1.5)
DEEP_CM = (4.5, 7.5)
CROSSED = 0.65
WALL_CREASE_DEG = (60.0, 180.0, 180.0)
BED_PAINTS = ("seam", "lime", "fault")
BED_DUST = 0.55
BED_SHADOW = 0.5
BED_DUST_LAYER = {"seam": 0, "lime": 2, "fault": 2}
COAL_ON_LEDGES = 0.55
LIME_SOOT_FROM_CM = (118.0, 196.0)
LIME_SOOT = 0.72
PLASTER_SOOT_FROM_CM = (118.0, 205.0)
WET_RUNS_CM = (11.0, 19.0, 37.0)
WET_FROM = (0.7, 1.15)
WET_COAL = 0.7
WET_SHADE = 0.3
BANK_ALONG_CM = (35.0, 60.0, 110.0)
BANK_LUMPS_CM = (18.0, 27.0, 40.0)
UNLIKE_CM = (70.0, 115.0)
ALCOVE_HALF_CM = 108.0
ALCOVE_TOP_CM = 97.0
ALCOVE_DEEP_CM = 100.0
ALCOVE_RISES_CM = 26.0
ALCOVE_DARK = 0.5
STRAIGHT = "0101"
LIVED_SEED = 319
DAMP_LINE_CM = 40.0
DAMP_LINE_FROM_TO = (0.5, 2.2)
DAMP_EDGE_CM = 7.0
DAMP_SHADE = 0.8
TIDE_CM = 9.0
POSTS_ALONG_CM = (-100.0, 0.0, 100.0)
RUNS = (0, 1, 1, 1, 2)
RUN_WIDE_CM = (9.0, 27.0)
RUN_FOOT_CM = (0.0, 110.0)
RUN_SHADE = 0.86
RESTS = (1, 2, 2, 3)
RESTED_HIGH_CM = (138.0, 168.0)
RESTED_WIDE_CM = (17.0, 30.0)
RESTED_TALL_CM = (42.0, 72.0)
RESTED_SOOT = 0.97
SMOKED_FROM_CM = (158.0, 222.0)
SMOKED = 0.8
OCHRE_CM = 62.0
OCHRE_FROM = (0.95, 1.5)
FRESH_CM = 44.0
FRESH_FROM = (1.25, 1.45)
FRESH_LIGHT = 0.7
UNEVEN = 0.32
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
        rested = np.zeros_like(up)
        for post in rng.choice(POSTS_ALONG_CM, int(rng.choice(RESTS)), replace=False):
            middle = post + rng.choice((-1.0, 1.0)) * rng.uniform(23.0, 37.0)
            wide, tall, high = (rng.uniform(*span) for span in (RESTED_WIDE_CM, RESTED_TALL_CM, RESTED_HIGH_CM))
            over = np.maximum(up - high, 0.0) / tall
            under = np.maximum(high - up, 0.0) / (0.3 * tall)
            aside = (along - middle + 6.0 * ragged) / (wide * (1.0 + 0.8 * over))
            rested = np.maximum(rested, np.exp(-(aside**2) - over**2 - under**2) * rng.uniform(0.6, 1.0))
        smoked = SMOKED * walls.eased(up + 24.0 * slow + 9.0 * ragged, *SMOKED_FROM_CM)
        self.soot = np.maximum(RESTED_SOOT * rested * inside, smoked)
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
    under = walls.eased(ALCOVE_TOP_CM + 6.0 * top - up, 0.0, 12.0)
    ground = np.clip(up / ALCOVE_RISES_CM, 0.0, 1.0)
    return ALCOVE_DEEP_CM * wide * under * ground * (1.0 + 0.07 * rough)


def weights(first, second, third, shade):
    return np.clip(np.stack(np.broadcast_arrays(first, second, third, shade), axis=-1), 0.0, 1.0)


def break_lines(along, key):
    rng = np.random.default_rng([SEED, 33, *key])
    at = np.stack([along, np.zeros_like(along), np.zeros_like(along)], axis=-1) / shapes.METRE
    lines = []
    for order, middle in enumerate(BREAKS_CM):
        lean = rng.choice((-1.0, 1.0)) * rng.uniform(*BREAKS_LEAN)
        line = middle + rng.uniform(-BREAKS_ASIDE_CM, BREAKS_ASIDE_CM) + lean * along + BREAKS_RAGGED_CM * noise([*key, 31, order], at, BREAKS_RAGGED_SIZES_CM)
        lines.append(np.maximum(line, lines[-1] + BREAKS_APART_CM) if lines else line)
    return lines


def broken(points, inside, key):
    points = points.copy()
    up, along = points[..., 1], points[..., 2]
    column, rows = np.arange(up.shape[1]), np.arange(len(up))[:, None]
    flat = np.stack([along[0], np.zeros_like(along[0]), np.zeros_like(along[0])], axis=-1) / shapes.METRE
    chipped = np.zeros_like(up)
    over = []
    for order, line in enumerate(break_lines(along[0], key)):
        row = np.clip(np.abs(up - line).argmin(axis=0), 1, len(up) - 3)
        up[row, column] = line
        up[row + 1, column] = line + np.minimum(BREAKS_WIDE_CM, 0.7 * (up[row + 2, column] - line))
        chipped[row, column] = chipped[row + 1, column] = CHIPPED_CM * np.clip(noise([*key, 37, order], flat, CHIPPED_SIZES_CM), 0.0, 1.0)
        over.append(rows > row)
    rng = np.random.default_rng([SEED, 34, *key])
    first = int(rng.integers(2))
    deep = np.zeros_like(up)
    for band in range(len(over) + 1):
        is_deep = (band + first) % 2 == 1
        left = rng.uniform(*(DEEP_CM if is_deep else PROUD_CM))
        right = rng.uniform(*(DEEP_CM if is_deep != (rng.uniform() < CROSSED) else PROUD_CM))
        crossing = rng.uniform(-70.0, 70.0) + rng.uniform(-0.6, 0.6) * (up - 125.0)
        wide = max(BREAK_CM, BREAK_SLANT * abs(left - right))
        own = left + (right - left) * np.clip((along - crossing) / wide + 0.5, 0.0, 1.0)
        deep = np.where(over[band - 1], own, deep) if band else own
    points[..., 0] -= (deep + chipped) * inside
    return points


def seam_line(line, along, inside, key):
    at = np.stack([along, np.zeros_like(along), np.zeros_like(along)], axis=-1) / shapes.METRE
    return line + SEAM_RAGGED_CM * noise([*key, 39], at, BREAKS_RAGGED_SIZES_CM) * inside


def cut_back(points, line, inside, key):
    points = points.copy()
    up = points[..., 1]
    column, rows = np.arange(up.shape[1]), np.arange(len(up))[:, None]
    row = np.clip(np.abs(up - line).argmin(axis=0), 1, len(up) - 3)
    up[row, column] = line
    up[row + 1, column] = line + np.minimum(BREAKS_WIDE_CM, 0.7 * (up[row + 2, column] - line))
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
    one, two, three = (noise([*key, part], at) * inside for part in range(3))
    lived = Lived(key, points, inside)
    low, high = SEAM_EDGE_CM if "calm_cm" in kind else (-4.0, 4.0)
    coal = 1.0 - walls.eased(up, lines[0] + low, lines[0] + high)
    shale_part = walls.eased(up, lines[1] - 3.0, lines[2] + 3.0)
    band = (1.0 - coal) * (1.0 - shale_part)
    ledge = walls.eased(normals[..., 1], 0.12, 0.45)
    parting = walls.eased(two, 0.6, 1.1)
    hollow = 1.0 - walls.eased(depth, -5.0, -1.5)
    shade = 0.84 * (1.0 - 0.35 * hollow) * (1.0 + 0.15 * one) * lived.shade
    shade = shade * (1.0 + 0.25 * kind.get("shine", 0.0) * coal)
    runs = noise([*key, 7], at * np.array([1.0, 0.1, 1.0]), WET_RUNS_CM) * inside
    wet = walls.eased(runs + 0.4 * one, *WET_FROM) * (1.0 - walls.eased(up, 150.0, 205.0))
    shade = shade * (1.0 - WET_SHADE * wet)
    ochre = lived.ochre * (1.0 - 0.75 * coal)
    dusted = COAL_ON_LEDGES * ledge * (1.0 - coal)
    sooted = walls.eased(lived.soot, 0.35, 0.95)
    return weights(0.62 * coal + dusted + 0.8 * sooted * (1.0 - coal) + 0.3 * shale_part * walls.eased(-two, 0.7, 1.2) * (1.0 - lived.fresh) + WET_COAL * wet, (0.62 * shale_part + 0.4 * coal * parting) * (1.0 - 0.6 * wet) * (1.0 - 0.8 * ochre) * (1.0 - 0.7 * sooted), 0.9 * band * walls.eased(one + 0.6 * three, -0.9, 0.5) + 0.75 * ochre, shade)


def lime_paint(kind, key, points, normals, lines, inside):
    up, depth = points[..., 1], points[..., 0]
    at = points / shapes.METRE
    one, two, three = (noise([*key, part], at) * inside for part in range(3))
    top = kind["lime_to_cm"]
    lime = walls.eased(up + 15.0 * one, 25.0, 60.0) * (1.0 - walls.eased(up + 12.0 * two, top - 25.0, top)) * (1.0 - 0.9 * walls.eased(-depth, 2.0, 5.0)) * (1.0 - 0.85 * walls.eased(three, 0.45, 0.95))
    ledge = walls.eased(normals[..., 1], 0.12, 0.45)
    lived = Lived(key, points, inside)
    lime = lime * (1.0 - 0.85 * lived.fresh)
    foot = 1.0 - walls.eased(up + 14.0 * one, 14.0, 44.0)
    smoke = walls.eased(up + 16.0 * three, *LIME_SOOT_FROM_CM)
    shade = (0.56 + 0.3 * lime) * (1.0 - 0.6 * smoke) * (1.0 + 0.1 * two) * lived.shade
    return weights(0.9 * lime * (1.0 - 0.7 * smoke), 0.62 * (1.0 - lime), 0.9 * foot + 0.7 * ledge + 0.8 * smoke * lime + 0.5 * lived.ochre * lime, shade)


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


def brick_paint(kind, key, points, normals, lines, inside):
    up, depth = points[..., 1], points[..., 0]
    at = points / shapes.METRE
    one, two, three = (noise([*key, part], at) * inside for part in range(3))
    lost = np.maximum(walls.eased(-depth, 0.6, 2.2), np.maximum((1.0 - walls.eased(up + 20.0 * one, 20.0, 85.0)) * walls.eased(two, -0.4, 0.5), walls.eased(one - 0.4 * three, 0.3, 0.95)))
    soot = np.maximum(walls.eased(up + 22.0 * three, *PLASTER_SOOT_FROM_CM), 0.75 * walls.eased(three + 0.5 * two, 0.25, 1.1))
    wet = kind.get("wet", 0.0)
    runs = noise([*key, 7], at * np.array([1.0, 0.1, 1.0]), (11.0, 19.0, 37.0)) * inside
    damp = wet * walls.eased(runs + 0.4 * one, -0.2, 0.8)
    shade = 0.82 * (1.0 - 0.45 * soot) * (1.0 - 0.5 * damp) * (1.0 - 0.3 * (1.0 - walls.eased(up, 0.0, 40.0))) * (1.0 + 0.2 * one)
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
        if "calm_cm" in kind:
            line = seam_line(lines[0], points[0, :, 2], inside[0], key)
            return kind, cut_back(points, line, inside, key), lines + (line - lines[0]), inside
        if kind["paint"] in BED_PAINTS:
            points = broken(points, inside, key)
        return kind, points, lines, inside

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
        return self.skinned(kind, self.wall_key(kind_name, index), self.shown_wall(kind_name, index, level, points), points, lines, inside, level)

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
        kind, _, lines, _ = self.wall_surface(kind_name, index, level)
        key = [10, list(self.spec["walls"]["kinds"]).index(kind_name), index, int(way == "in")]
        points, across = joint_points(key, way == "in", *JOINT_GRID[level], JOINT_BEHIND_CM * self.is_farthest(level))
        normals = normals_of(points)
        flush = np.stack([np.zeros_like(across), np.clip(points[..., 1], 0.0, walls.WALL_CM), 10.0 * across], axis=-1)
        paint = WALL_PAINT[kind["paint"]](kind, key, flush, normals, np.asarray(lines)[:, :1], np.zeros_like(across))
        if kind["paint"] in BED_PAINTS:
            paint = break_paint(paint, normals, BED_DUST_LAYER[kind["paint"]])
        blots = noise([*key, 63], points / shapes.METRE, RAGGED_SIZES_CM)
        paint[..., 3] = np.clip(paint[..., 3] * (1.0 + 0.2 * blots) * (1.0 - JOINT_EDGE * walls.eased(np.abs(across), 0.6, 1.0)), 0.0, 1.0)
        steps = np.linalg.norm(np.diff(points[..., [0, 2]], axis=1), axis=-1)
        along = np.concatenate([np.zeros((len(steps), 1)), np.cumsum(steps, axis=1)], axis=1)
        along = along - along[:, -1:] / 2.0
        uv = np.stack([along / TILE, 1.0 - points[..., 1] / TILE], axis=-1)
        return {kind["material"]: creased(woven(points, normals, uv, paint, True), CREASE_DEG[level])}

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
        hollow, around = np.maximum(hollow, lying), np.maximum(around, walls.eased(lying, 0.0, 0.5))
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
    height = rise + relief + ruts["deep_cm"] * (ruts["lip"] * lip - rut) - ruts["hollow_cm"] * hollow - ditch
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
    shore = soaked * ruts["shore"] * np.maximum(around, rut_water * walls.eased(rut, 0.0, 0.3))
    film = soaked * ruts["film"] * (1.0 - walls.eased(path, low * 0.5, high)) * walls.eased(one, -0.7, 0.5)
    mud = np.maximum(np.maximum(np.maximum(ruts["damp"] * mud, film), stands), shore)
    ragged = path + 26.0 * one + 14.0 * two
    trodden = np.maximum(1.0 - walls.eased(ragged, low * 0.25, high + 22.0), rut) * kind.get("trodden", 1.0)
    rubble = np.maximum(np.maximum(walls.eased(ragged, low * 0.5, high + 40.0), heaped), kind.get("strewn", 0.0) * walls.eased(one - two, 0.2, 0.9))
    shade = (0.6 + 0.12 * rubble) * (1.0 - 0.6 * (1.0 - walls.eased(far + 10.0 * two, 0.0, 42.0))) * (1.0 - kind.get("wet_shade", ruts["wet_shade"]) * mud) * (1.0 + 0.25 * two) * kind.get("shade", 1.0) * (1.0 - kind.get("bank_shade", 0.0) * heaped)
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
    return (own * kept + other * (1.0 - kept)) * fade, second - first


def roof_paint(kind, seed, points, normals, part, crack, caps):
    at = points / shapes.METRE
    one, two = (noise([*seed, at_part], at) * part for at_part in range(2))
    near_cap = sum(np.exp(-(((points[..., 0] - cap) / 15.0) ** 2)) for cap in caps)
    edge = 1.0 - walls.eased(crack, 0.0, 9.0)
    shade = 0.5 * (1.0 - 0.5 * np.clip(near_cap, 0.0, 1.0)) * (1.0 + 0.35 * one)
    if kind["paint"] == "shale":
        return weights(0.3 + 0.4 * walls.eased(two, 0.0, 1.2), 0.62, 0.45 * edge * part, shade)
    if kind["paint"] == "coal":
        return weights(0.62, 0.55 * walls.eased(two, 0.3, 1.0), 0.4 * edge * part, shade * 1.25)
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
    made = woven(points, normals, np.stack([along / TILE, 1.0 - tall / TILE], axis=-1), paint, True)
    return {kind["material"]: creased(forms.relaid(made, 0, TILE), CREASE_DEG[level]), **bearer(seed, level)}


def mounds(rng, x, z, out, wide):
    shape = np.zeros_like(x)
    middles = np.linspace(-wide / 2.0, wide / 2.0, 2 * MOUNDS + 1)[1::2] + rng.uniform(-16.0, 16.0, MOUNDS)
    for order, middle in enumerate(middles):
        reach, half = out * rng.uniform(*MOUND_FROM_WALL_CM), rng.uniform(*MOUND_WIDE_CM) / 2.0 + wide / (4.0 * MOUNDS)
        tall = 1.0 if order == int(len(middles) // 2) else rng.uniform(*MOUND_TALL)
        shape = np.maximum(shape, tall * np.clip(1.0 - x / reach, 0.0, 1.0) * np.clip(1.0 - ((z - middle) / half) ** 2, 0.0, 1.0) ** 1.5)
    return shape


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
    for _ in range(STONE_GROUPS[whole]):
        far = rng.uniform(24.0, FALL_CM - 12.0) * rng.choice((-1.0, 1.0)) if whole else rng.uniform(16.0, 58.0)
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
        shape = mounds(rng, x, z, out, wide)
        tall = tall * rng.uniform(0.8, 1.0)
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


def joint_points(key, inner, columns, rows, slimmer):
    rng = np.random.default_rng([SEED, 35, *key])
    up, t = np.meshgrid(np.linspace(*JOINT_UP_CM, rows + 1), np.linspace(-1.0, 1.0, columns + 1), indexing="ij")
    tops = np.cumsum(rng.uniform(*JOINT_BLOCKS_CM, 10))
    sizes = rng.uniform(-JOINT_STEP_CM, JOINT_STEP_CM, len(tops) + 1)
    lean = rng.uniform(-9.0, 9.0)
    at = np.stack([20.0 * t, up, np.zeros_like(up)], axis=-1) / shapes.METRE
    ragged, rough = noise([*key, 61], at, RAGGED_SIZES_CM), noise([*key, 62], at, RAGGED_SIZES_CM)
    size = sizes[np.searchsorted(tops, up + lean * t + 3.0 * ragged)]
    foot = JOINT_FOOT_CM * (1.0 - walls.eased(up, 0.0, 45.0))
    beside = np.abs(t)
    if inner:
        turn = np.radians(45.0 + JOINT_TURN_DEG * t)
        reach = (JOINT_IN_CM + size + foot + 1.8 * ragged - slimmer) * (0.68 + 0.32 * beside**1.5)
        return np.stack([reach * np.cos(turn), up, reach * np.sin(turn)], axis=-1), t
    wide = JOINT_IN_CM + size + foot + 2.5 * ragged
    out = (JOINT_OUT_CM + 0.6 * size + 0.3 * foot + 1.3 * rough - slimmer) * (1.0 - beside**2.5) - JOINT_BEHIND_CM * beside**4
    return np.stack([out, up, t * wide], axis=-1), t


LETTERS = "abcdefghijklmnopqrstuvwxyz"
