import os
from pathlib import Path

import numpy as np

HEAD_ISLAND = (0.638, 0.997, 0.146, 0.821)
INNER_ISLANDS = ((0.755, 0.927, 0.01, 0.138), (0.01, 0.153, 0.545, 0.635))


def base_path():
    return Path(os.environ["PEOPLE_BASE"])


def read_base():
    places, flat, corners, links, group = [], [], [], [], ""
    for line in base_path().read_text(encoding="utf-8").splitlines():
        words = line.split()
        if not words:
            continue
        if words[0] == "v":
            places.append([float(word) for word in words[1:4]])
        elif words[0] == "vt":
            flat.append([float(word) for word in words[1:3]])
        elif words[0] == "g":
            group = words[1]
        elif words[0] == "f" and group == "body":
            pairs = [word.split("/")[:2] for word in words[1:]]
            corners.append([int(pair[0]) - 1 for pair in pairs])
            links.append([int(pair[1]) - 1 for pair in pairs])
    corners, uvs = np.array(corners), np.array(flat)[np.array(links)]
    left, right, low, high = HEAD_ISLAND
    inside = ((uvs[..., 0] > left) & (uvs[..., 0] < right) & (uvs[..., 1] > low) & (uvs[..., 1] < high)).all(axis=1)
    height = np.array(places)[corners][..., 1].min(axis=1)
    inside &= height > 6.0
    hidden = np.zeros(len(corners), bool)
    for low_u, high_u, low_v, high_v in INNER_ISLANDS:
        hidden |= ((uvs[..., 0] > low_u) & (uvs[..., 0] < high_u) & (uvs[..., 1] > low_v) & (uvs[..., 1] < high_v)).all(axis=1)
    return {"head_corners": corners[inside], "head_uvs": uvs[inside], "rest_corners": np.unique(corners[~inside & ~hidden])}


def flattened(uvs):
    left, right, low, high = HEAD_ISLAND
    return (np.asarray(uvs) - (left, low)) / (right - left, high - low)


def raster(uvs, values, size):
    width = values.shape[-1]
    picture = np.zeros((size, size, width), np.float32)
    filled = np.zeros((size, size), bool)
    places = np.asarray(uvs, float) * (size, -size) + (0.0, size) - 0.5
    for flat, held in zip(places, values):
        low = np.maximum(np.floor(flat.min(axis=0)).astype(int), 0)
        high = np.minimum(np.ceil(flat.max(axis=0)).astype(int), size - 1)
        if (high < low).any():
            continue
        x, y = np.meshgrid(np.arange(low[0], high[0] + 1), np.arange(low[1], high[1] + 1))
        a, b, c = flat
        area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
        if abs(area) < 1e-9:
            continue
        second = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area
        third = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area
        first = 1 - second - third
        inside = (first >= -0.01) & (second >= -0.01) & (third >= -0.01)
        rows, columns = y[inside], x[inside]
        picture[rows, columns] = first[inside, None] * held[0] + second[inside, None] * held[1] + third[inside, None] * held[2]
        filled[rows, columns] = True
    return picture, filled
