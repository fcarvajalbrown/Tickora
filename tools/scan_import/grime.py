import math

import numpy as np

import glb
import scan_import
import walls

TONES = np.array([
    [0.33, 0.29, 0.25],
    [0.36, 0.25, 0.17],
    [0.27, 0.23, 0.20],
    [0.40, 0.27, 0.19],
    [0.20, 0.17, 0.15],
    [0.38, 0.36, 0.33],
    [0.29, 0.21, 0.15],
])
WORN = np.array([0.66, 0.54, 0.41])
DAMP = np.array([0.10, 0.09, 0.08])
DUST = np.array([0.30, 0.28, 0.26])
SAWN_END = np.array([0.27, 0.22, 0.17])
TORN = np.array([0.58, 0.45, 0.32])
SPLIT_OPEN = 0.6
WEDGE = np.array([0.34, 0.26, 0.19])
BOARD = 0.75
IRON = np.array([0.55, 0.43, 0.34])
LIGHTEST = 0.85
DARKEST = 0.03
TALL_M = 0.6
WIDE_M = 1.0
THIN_M2 = 0.0155
SPLINTER_TRIANGLES = 4
BLOTCHES_CM = (13.0, 17.0, 24.0, 31.0, 44.0, 70.0)
SEED = 211


def blotches(rng, points):
    ways = glb.unit(rng.normal(size=(len(BLOTCHES_CM), 3)))
    starts = rng.uniform(0.0, 2.0 * math.pi, len(BLOTCHES_CM))
    turns = points @ ways.T * 100.0 / np.array(BLOTCHES_CM) * 2.0 * math.pi + starts
    return np.sin(turns).sum(axis=-1) / math.sqrt(len(BLOTCHES_CM) / 2.0)


def tone(rng):
    first, second = rng.choice(len(TONES), 2, replace=False)
    part = rng.uniform(0.0, 0.4)
    return (TONES[first] * (1.0 - part) + TONES[second] * part) * rng.uniform(0.85, 1.2)


def toward(color, wanted, part):
    return color + (np.asarray(wanted) - color) * part[..., None]


def post_paint(rng, points, normals, side):
    up = points[..., 1] * 100.0
    first, second, third, fourth = (blotches(rng, points) for _ in range(4))
    color = tone(rng) * np.clip(1.0 + 0.2 * first, 0.55, 1.5)[..., None]
    start, deep = rng.uniform(80.0, 150.0), rng.uniform(0.5, 0.8)
    high, strength = rng.uniform(95.0, 150.0), rng.uniform(0.0, 1.0)
    toward_way = np.maximum(-normals[..., 2] * side, 0.6 * np.abs(normals[..., 0]))
    worn = np.exp(-(((up - high) / rng.uniform(16.0, 30.0)) ** 2)) * walls.eased(toward_way, 0.1, 0.8) * walls.eased(fourth, -0.8, 1.0) * strength
    color = toward(color, WORN, 0.75 * worn)
    color = color * (1.0 - deep * walls.eased(up + 13.0 * second, start, 215.0))[..., None]
    color = toward(color, DAMP, 0.85 * (1.0 - walls.eased(up + 7.0 * third, 2.0, rng.uniform(22.0, 62.0))))
    return toward(color, DUST, 0.6 * walls.eased(normals[..., 1], 0.3, 0.9))


def cap_paint(rng, points, normals):
    first, second = blotches(rng, points), blotches(rng, points)
    color = tone(rng) * np.clip(0.85 + 0.2 * first, 0.45, 1.3)[..., None]
    middle = np.exp(-((points[..., 2] / rng.uniform(0.6, 1.0)) ** 2))
    smoke = walls.eased(-normals[..., 1] + 0.25 * second, -0.5, 0.9) * (0.45 + 0.35 * middle)
    color = color * (1.0 - smoke)[..., None]
    return toward(color, DUST, 0.7 * walls.eased(normals[..., 1] + 0.15 * second, 0.45, 0.95))


def area_across(points):
    low, high = points.reshape(-1, 3).min(axis=0), points.reshape(-1, 3).max(axis=0)
    volume = float((points[:, 0] * np.cross(points[:, 1], points[:, 2])).sum() / 6.0)
    return volume / max(float((high - low).max()), 1e-6)


def small_paint(rng, points, fresh, splinter):
    if splinter:
        base = TORN * rng.uniform(0.7, 1.05)
    elif fresh:
        base = WEDGE * rng.uniform(0.6, 1.1)
    else:
        base = tone(rng) * BOARD
    return base * np.clip(1.0 + 0.2 * blotches(rng, points), 0.5, 1.5)[..., None]


def island_paint(key, corners, fresh, iron, thin_props):
    points, normals = corners[..., :3], corners[..., 3:6]
    low, high = points.reshape(-1, 3).min(axis=0), points.reshape(-1, 3).max(axis=0)
    size, middle = high - low, (low + high) / 2.0
    if iron.all():
        rng = np.random.default_rng([SEED, *key, 4])
        return IRON * np.clip(1.0 + 0.25 * blotches(rng, points), 0.5, 1.5)[..., None]
    if size[2] > WIDE_M:
        color = cap_paint(np.random.default_rng([SEED, *key, 2]), points, normals)
    elif size[1] > TALL_M:
        side = 1.0 if middle[2] > 0.0 else -1.0
        thin = thin_props and area_across(points) < THIN_M2
        color = post_paint(np.random.default_rng([SEED, *key, 1, int(side > 0.0), int(thin)]), points, normals, side)
    else:
        place = (np.round(middle * 20.0) + 1000.0).astype(int).tolist()
        return small_paint(np.random.default_rng([SEED, *key, 3, *place]), points, fresh.any(), len(corners) == SPLINTER_TRIANGLES)
    across = walls.eased(np.abs(normals[..., 2 if size[2] > WIDE_M else 1]), 0.3, 0.7)
    lids = toward(np.broadcast_to(TORN * SPLIT_OPEN, points.shape), SAWN_END, across) * np.clip(1.0 + 0.3 * blotches(np.random.default_rng([SEED, *key, 5]), points), 0.4, 1.4)[..., None]
    return np.where(fresh[:, None, None], lids, color)


def painted(made, key, fresh, iron, thin_props=False):
    names = sorted(made)
    whole = np.concatenate([made[name] for name in names])
    of_name = np.concatenate([np.full(len(made[name]), index) for index, name in enumerate(names)])
    is_fresh, is_iron = (np.array([name == wanted for name in names])[of_name] for wanted in (fresh, iron))
    labels = scan_import.labelled(whole)
    colors = np.empty((len(whole), 3, 3))
    for label in np.unique(labels):
        at = np.flatnonzero(labels == label)
        colors[at] = island_paint(key, whole[at], is_fresh[at], is_iron[at], thin_props)
    whole = np.concatenate([whole, np.clip(colors, DARKEST, LIGHTEST)], axis=-1)
    return {name: whole[of_name == index] for index, name in enumerate(names)}
