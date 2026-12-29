import numpy as np

import scan_import
import shapes

STEEP = 0.6
STEEPEST = 0.5
LEAST_FACES = 6
KNEE = 0.5
TURNED = {(0, 1): (1, 1.0), (0, 2): (0, -1.0), (1, 0): (0, -1.0), (1, 2): (1, -1.0)}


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


def relaid(corners, plain, tile_cm):
    flat = shapes.flat_normals(corners[..., :3])
    others = np.abs(flat)
    others[:, plain] = -1.0
    axis = np.where(aside(corners, np.abs(flat[:, plain])), others.argmax(axis=1), plain)
    facing = 1.0 if flat[:, plain].sum() >= 0.0 else -1.0
    made = corners.copy()
    for lost in range(3):
        at = np.flatnonzero(axis == lost)
        if lost == plain or not len(at):
            continue
        column, way = TURNED[plain, lost]
        turn = way * facing * np.where(flat[at, lost] >= 0.0, 1.0, -1.0)
        made[at, :, 6 + column] = turn[:, None] * corners[at, :, plain] * shapes.METRE / tile_cm
    return made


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
