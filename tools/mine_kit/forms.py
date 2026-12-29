import math

import numpy as np
from scipy.spatial import ConvexHull

import glb
import scan_import
import shapes

STEEP = 0.8
STEEPEST = 0.7
LEAST_FACES = 6
KNEE = 0.5
INSIDE_OUT_M3 = 1e-6
SEAM_SHADE = 0.6
SHADE_AT = 11
ASLANT = math.sqrt(0.5)
TURNED = {(0, 1): (1, 1.0), (0, 2): (0, -1.0), (1, 0): (0, -1.0), (1, 2): (1, -1.0)}
WAYS = glb.unit(np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [1, 1, 0], [1, -1, 0], [1, 0, 1], [1, 0, -1], [0, 1, 1], [0, 1, -1]], dtype=float))
ACROSS = glb.unit(np.cross(np.where(np.abs(WAYS[:, 1:2]) > 0.9, [[1.0, 0.0, 0.0]], [[0.0, 1.0, 0.0]]), WAYS))
RISING = np.cross(WAYS, ACROSS)


def wrapped(points, tile):
    best = np.abs(shapes.flat_normals(points) @ WAYS.T).argmax(axis=1)
    return np.stack([np.einsum("ijk,ik->ij", points, axes[best]) for axes in (ACROSS, RISING)], axis=-1) / tile


def lump(rng, size_cm, count):
    return hull(glb.unit(rng.normal(size=(count, 3))) * rng.uniform(0.75, 1.0, (count, 1)) * np.asarray(size_cm) / 2.0 / shapes.METRE)


def hull(points):
    corners_of = points[ConvexHull(points).simplices]
    normals = np.cross(corners_of[:, 1] - corners_of[:, 0], corners_of[:, 2] - corners_of[:, 0])
    inward = (normals * (corners_of.mean(axis=1) - points.mean(axis=0))).sum(axis=1) < 0.0
    corners_of[inward] = corners_of[inward][:, ::-1]
    flat = shapes.flat_normals(corners_of)
    return np.concatenate([corners_of, np.broadcast_to(flat[:, None], corners_of.shape), np.zeros((*corners_of.shape[:2], 2))], axis=-1)


def faced_out(corners):
    if not len(corners):
        return corners
    made, labels = corners.copy(), scan_import.labelled(corners)
    for label in np.unique(labels):
        at = np.flatnonzero(labels == label)
        island = made[at]
        if shapes.volume(island) < -INSIDE_OUT_M3 and not shapes.open_edges(island):
            island = island[:, ::-1].copy()
            island[..., 3:6] *= -1.0
            made[at] = island
    points = made[..., :3]
    faces = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
    away = (faces * made[..., 3:6].mean(axis=1)).sum(axis=1) < 0.0
    return np.where(away[:, None, None], made[:, ::-1], made)


def settled(height, low, high):
    lower, upper = KNEE * low, KNEE * high
    under, over = np.maximum((height - lower) / (low - lower), 0.0), np.maximum((height - upper) / (high - upper), 0.0)
    below, above = lower + (low - lower) * under / (1.0 + under), upper + (high - upper) * over / (1.0 + over)
    return np.where(height < lower, below, np.where(height > upper, above, height))


def aside(corners, towards):
    turned = towards < STEEP
    steep = np.flatnonzero(turned)
    if len(steep):
        labels = scan_import.labelled(corners[steep])
        lone = np.bincount(labels)[labels] < LEAST_FACES
        turned[steep[lone & (towards[steep] >= STEEPEST)]] = False
    return turned


def cracked(corners, axis):
    if corners.shape[-1] <= SHADE_AT:
        return corners
    _, at = np.unique(np.round(corners[..., :3].reshape(-1, 3), shapes.SAME_POINT), axis=0, return_inverse=True)
    at, of = at.reshape(-1), np.repeat(axis, 3)
    least, most = np.full(int(at.max()) + 1, 3), np.full(int(at.max()) + 1, -1)
    np.minimum.at(least, at, of)
    np.maximum.at(most, at, of)
    corners[..., SHADE_AT] *= np.where((least != most)[at].reshape(-1, 3), SEAM_SHADE, 1.0)
    return corners


def relaid(corners, plain, tile_cm):
    flat = shapes.flat_normals(corners[..., :3])
    others = np.abs(flat)
    others[:, plain] = -1.0
    towards = np.abs(flat[:, plain])
    axis = np.where(aside(corners, towards), others.argmax(axis=1), plain)
    aslant = ASLANT * (towards + others.max(axis=1)) > others.max(axis=1)
    facing = 1.0 if flat[:, plain].sum() >= 0.0 else -1.0
    own = np.where(aslant, np.where(flat[:, plain] >= 0.0, 1.0, -1.0), facing)
    made = corners.copy()
    for lost in range(3):
        at = np.flatnonzero(axis == lost)
        if lost == plain or not len(at):
            continue
        column, way = TURNED[plain, lost]
        turn = way * own[at] * np.where(flat[at, lost] >= 0.0, 1.0, -1.0)
        side = turn[:, None] * corners[at, :, plain] * shapes.METRE / tile_cm
        made[at, :, 6 + column] = np.where(aslant[at][:, None], ASLANT * (corners[at, :, 6 + column] + side), side)
    return cracked(made, axis)


def stretch(corners, tile_cm):
    points = corners[..., :3] * shapes.METRE
    one, two = points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]
    whole = np.linalg.norm(np.cross(one, two), axis=1) > 0.05
    one, two, uv = one[whole], two[whole], corners[whole][..., 6:8] * tile_cm
    long = np.linalg.norm(one, axis=1)
    along = (one * two).sum(axis=1) / long
    high = np.linalg.norm(np.cross(one, two), axis=1) / long
    first = (uv[:, 1] - uv[:, 0]) / long[:, None]
    second = (uv[:, 2] - uv[:, 0] - first * along[:, None]) / high[:, None]
    least = np.linalg.svd(np.stack([first, second], axis=-1), compute_uv=False)[:, -1]
    return 1.0 / np.maximum(least, 1e-6)


def straight_run(line_cm, within_cm):
    line = np.asarray(line_cm, dtype=float)
    longest = 0.0
    for start in range(len(line) - 1):
        for end in range(start + 1, len(line)):
            span = line[end] - line[start]
            long = float(np.hypot(*span))
            away = np.abs((line[start:end + 1] - line[start]) @ np.array([-span[1], span[0]])) / max(long, 1e-9)
            if away.max() > within_cm:
                break
            longest = max(longest, long)
    return longest
