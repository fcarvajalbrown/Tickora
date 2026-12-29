import hashlib
import time
from pathlib import Path

import numpy as np

from sdf import Noise, smoothstep, vertex_normals


def key_of(*parts):
    found = hashlib.sha256()
    for part in parts:
        if isinstance(part, Path):
            found.update(part.read_bytes().replace(b"\r\n", b"\n"))
        elif isinstance(part, np.ndarray):
            found.update(np.ascontiguousarray(part).tobytes())
        else:
            found.update(repr(part).encode())
    return found.hexdigest()


def kept(folder, name, key, make):
    path = folder / f"{name}.npz"
    if path.exists():
        with np.load(path) as data:
            if str(data["key"]) == key:
                print("kept", name)
                return {field: data[field] for field in data.files if field != "key"}
    made = make()
    folder.mkdir(parents=True, exist_ok=True)
    unfinished = folder / f"{name}.part.npz"
    np.savez(unfinished, key=key, **made)
    unfinished.replace(path)
    print("made", name, "after", round(time.perf_counter()), "s")
    return made


def divided(points, quads):
    count, quads = len(points), np.asarray(quads, np.int64)
    edges = np.stack([quads, np.roll(quads, -1, axis=1)], axis=2).reshape(-1, 2)
    low, high = edges.min(axis=1), edges.max(axis=1)
    codes, places = np.unique(low * count + high, return_inverse=True)
    ends = np.stack([codes // count, codes % count], axis=1)
    middles = points[ends].mean(axis=1)
    centres = points[quads].mean(axis=1)
    middle = count + places.reshape(-1, 4)
    centre = np.repeat(count + len(middles) + np.arange(len(quads))[:, None], 4, axis=1)
    faces = np.stack([quads, middle, centre, np.roll(middle, 1, axis=1)], axis=2).reshape(-1, 4)
    return np.vstack([points, middles, centres]), faces


def smoothed(values, quads, rounds):
    for _ in range(rounds):
        total, times = values.copy(), np.ones(len(values))
        for side in range(4):
            other = quads[:, (side + 1) % 4]
            np.add.at(total, quads[:, side], values[other])
            np.add.at(times, quads[:, side], 1)
            np.add.at(total, other, values[quads[:, side]])
            np.add.at(times, other, 1)
        values = total / times[:, None] if values.ndim > 1 else total / times
    return values


def fine(points, quads, relief, rounds):
    for _ in range(rounds):
        points, quads = divided(points, quads)
        points = smoothed(points, quads, 1)
    return points + vertex_normals(points, quads) * relief(points)[:, None], quads


def hollows(points, quads, rounds, depth):
    normals = vertex_normals(points, quads)
    offset = ((smoothed(points, quads, rounds) - points) * normals).sum(axis=1)
    return np.clip(offset / depth, -1, 1)


def warped(points, seed, size, amount):
    return points + np.stack([Noise(seed + i).layers(points, size, 2) for i in range(3)], axis=1) * amount


def threads(points, seed, size, width, sway=0.35):
    bent = warped(points, seed + 40, size * 0.6, size * sway)
    return 1 - smoothstep(0.0, width, np.abs(Noise(seed).at(bent, size)))


def folds(points, along, seed, spacing, long):
    place = along + Noise(seed + 40).layers(points, long, 2) * spacing * 0.9
    cells = np.stack([place / spacing, points[:, 0] / long, (points[:, 1] + points[:, 2]) / long], axis=1)
    return 1 - np.abs(Noise(seed).at(cells, 1.0)) * 2


def pucker(points, centre, forward, seed, count, inner, outer):
    forward = np.asarray(forward, float) / np.linalg.norm(forward)
    side = np.cross((0, 0, 1), forward)
    side /= np.linalg.norm(side)
    away = points - np.asarray(centre, float)
    right, over = away @ side, away @ np.cross(forward, side)
    far = np.hypot(right, over)
    turn = np.arctan2(over, right)
    ring = np.stack([np.cos(turn) * count / 6, np.sin(turn) * count / 6, far / 0.05], axis=1)
    crease = np.clip(1 - np.abs(Noise(seed).at(ring, 1.0)) * 2.4, -0.5, 1)
    near = np.linalg.norm(away, axis=1)
    return crease * smoothstep(inner * 0.5, inner, far) * (1 - smoothstep(outer * 0.55, outer, near))
