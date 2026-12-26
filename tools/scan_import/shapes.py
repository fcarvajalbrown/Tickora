import math

import numpy as np

import glb
import walls

METRE = 100.0
METAL_TILE = 2.0
WOOD_TILE = 0.5
ROCK_TILE = walls.TILE_CM / METRE
SAME_POINT = 5
MOST_SHELVES = 3
END_GRAIN = 0.9


def turn(axis, degrees):
    angle = math.radians(degrees)
    c, s = math.cos(angle), math.sin(angle)
    return {
        "x": np.array([[1, 0, 0], [0, c, -s], [0, s, c]]),
        "y": np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]]),
        "z": np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]]),
    }[axis]


def moved(corners, matrix=None, offset=(0.0, 0.0, 0.0)):
    corners = corners.copy()
    if matrix is not None:
        corners[..., :3] = corners[..., :3] @ matrix.T
        corners[..., 3:6] = corners[..., 3:6] @ matrix.T
    corners[..., :3] += np.array(offset, dtype=float)
    return corners


def flat_normals(points):
    return glb.unit(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]))


def smooth_normals(points, crease):
    face = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
    flat = glb.unit(face)
    _, at = np.unique(np.round(points.reshape(-1, 3), SAME_POINT), axis=0, return_inverse=True)
    at = at.reshape(-1)
    order = np.argsort(at, kind="stable")
    normals = np.empty((len(at), 3))
    least = math.cos(math.radians(crease))
    for group in np.split(order, np.flatnonzero(np.diff(at[order])) + 1):
        faces = group // 3
        near = flat[faces] @ flat[faces].T >= least
        normals[group] = near @ face[faces]
    return glb.unit(normals).reshape(-1, 3, 3)


def skinned(points, uv, crease):
    points = np.asarray(points, dtype=float)
    return np.concatenate([points, smooth_normals(points, crease), uv], axis=-1)


def box_uv(points, tile):
    axis = np.abs(flat_normals(points)).argmax(axis=1)
    pairs = np.array([[2, 1], [0, 2], [0, 1]])[axis]
    return np.take_along_axis(points, pairs[:, None, :].repeat(3, axis=1), axis=2) / tile


def grain_uv(points, grain, tile):
    grain = np.asarray(grain, dtype=float) / np.linalg.norm(grain)
    flat = flat_normals(points)
    first = glb.unit(np.cross(grain, np.eye(3)[np.abs(grain).argmin()]))
    cut_across = np.abs(flat @ grain)[:, None] > END_GRAIN
    side = np.where(cut_across, first, glb.unit(np.cross(flat, grain)))
    along = np.where(cut_across, np.cross(grain, first), grain)
    return np.stack([np.einsum("ijk,ik->ij", points, axis) for axis in (side, along)], axis=-1) / tile


def quads(ring_a, ring_b):
    after_a, after_b = np.roll(ring_a, -1, axis=0), np.roll(ring_b, -1, axis=0)
    return np.concatenate([np.stack([ring_a, after_a, after_b], axis=1), np.stack([ring_a, after_b, ring_b], axis=1)])


def fan(ring, middle):
    return np.stack([np.broadcast_to(middle, ring.shape), ring, np.roll(ring, -1, axis=0)], axis=1)


def outline(rng):
    sides = int(rng.integers(5, 8))
    angles = (np.arange(sides) + rng.uniform(-0.3, 0.3, sides)) / sides * 2.0 * math.pi
    reach = rng.uniform(0.72, 1.0, sides)
    waves = rng.uniform(0.0, 2.0 * math.pi, 3)

    def radius(angle):
        towards = np.cos(np.subtract.outer(angle, angles))
        straight = np.min(np.where(towards > 0.05, reach / np.maximum(towards, 0.05), np.inf), axis=-1)
        jag = sum(0.018 * np.sin(turns * angle + wave) for turns, wave in zip((7.0, 11.0, 17.0), waves))
        return np.minimum(straight, 1.15) + jag

    return radius


def disc(count):
    line = np.linspace(-1.0, 1.0, count + 1)
    a, b = np.meshgrid(line, line, indexing="ij")
    reach = np.maximum(np.abs(a), np.abs(b))
    return reach, np.arctan2(b, a)


def rim_of(count):
    last = count
    return [(i, 0) for i in range(last)] + [(last, j) for j in range(last)] + [(i, last) for i in range(last, 0, -1)] + [(0, j) for j in range(last, 0, -1)]


def plate(rng, size_cm, field, relief_cm, count, rows):
    long, wide, thick = (value / METRE / 2.0 for value in size_cm)
    radius = outline(rng)
    at = rng.uniform(0.0, walls.TILE_CM, 2)
    shelves = rng.uniform(-0.06, 0.02, (MOST_SHELVES, 3))
    reach, angle = disc(count)
    out = reach * radius(angle)
    a, b = out * np.cos(angle) * long, out * np.sin(angle) * wide
    inner = 1.0 - walls.eased(reach, 0.75, 1.0)
    faces = []
    for side in (1.0, -1.0):
        bump = walls.sampled(field, a * METRE + at[0], side * b * METRE + at[1]) * relief_cm / METRE * inner
        points = np.stack([a, side * (thick + bump), b], axis=-1)
        uv = np.stack([(a * METRE + at[0]) / walls.TILE_CM, 1.0 - (side * b * METRE + at[1]) / walls.TILE_CM], axis=-1)
        grid = np.concatenate([points, uv], axis=-1)
        p, q, r, s = grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]
        pairs = [np.stack([p, q, r], axis=2), np.stack([p, r, s], axis=2)]
        both = np.concatenate([pair.reshape(-1, 3, 5) for pair in pairs])
        faces.append(both if side > 0 else both[:, ::-1])
        rim = np.array([points[place] for place in rim_of(count)])
        if side > 0:
            top = rim
        else:
            bottom = rim
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.roll(top, -1, axis=0) - top, axis=1))]) / ROCK_TILE
    layers = [top]
    for row in range(1, rows):
        part = row / rows
        rung = top * (1.0 - part) + bottom * part
        turns = np.arctan2(rung[:, 2] / wide, rung[:, 0] / long)
        grown = 1.0 + shelves[row - 1] @ np.stack([np.ones_like(turns), np.sin(3.0 * turns), np.cos(5.0 * turns)])
        rung[:, [0, 2]] *= grown[:, None]
        layers.append(rung)
    layers.append(bottom)
    for row, (upper, lower) in enumerate(zip(layers, layers[1:])):
        down = [-2.0 * thick * (row + step) / rows / ROCK_TILE for step in (0, 1)]
        next_upper, next_lower = np.roll(upper, -1, axis=0), np.roll(lower, -1, axis=0)
        uv = [np.stack([along[ends], np.full(len(upper), depth)], axis=-1) for ends, depth in ((slice(0, -1), down[0]), (slice(1, None), down[0]), (slice(1, None), down[1]), (slice(0, -1), down[1]))]
        p, q, r, s = (np.concatenate([points, at_uv], axis=-1) for points, at_uv in zip((upper, next_upper, next_lower, lower), uv))
        faces += [np.stack([p, q, r], axis=1), np.stack([p, r, s], axis=1)]
    whole = np.concatenate(faces)
    return skinned(whole[..., :3], whole[..., 3:], 40.0)


def plate_count(count, rows):
    return 4 * count * count + 8 * count * rows


def lathe(profile, sections, tile, crease=35.0, radius=None):
    angles = np.arange(sections) / sections * 2.0 * math.pi
    rings = []
    for out, up in profile:
        far = np.full(sections, float(out)) if radius is None else radius(out, up, angles)
        rings.append(np.stack([far * np.sin(angles), np.full(sections, float(up)), far * np.cos(angles)], axis=-1))
    low, high = (np.array([0.0, profile[at][1], 0.0]) for at in (0, -1))
    points = np.concatenate([quads(lower, upper) for lower, upper in zip(rings, rings[1:])] + [fan(rings[0], low)[:, ::-1], fan(rings[-1], high)])
    return skinned(points, box_uv(points, tile), crease)


def tube(path, thick, sections, tile, shut=False):
    path = np.asarray(path, dtype=float)
    ahead = np.roll(path, -1, axis=0) - np.roll(path, 1, axis=0) if shut else np.gradient(path, axis=0)
    ahead = glb.unit(ahead)
    helper = np.eye(3)[np.abs(ahead).max(axis=0).argmin()]
    side = glb.unit(np.cross(ahead, helper))
    lift = np.cross(ahead, side)
    angles = np.arange(sections) / sections * 2.0 * math.pi
    rings = path[:, None] + thick * (np.cos(angles)[None, :, None] * side[:, None] + np.sin(angles)[None, :, None] * lift[:, None])
    pairs = list(zip(rings, np.roll(rings, -1, axis=0) if shut else rings[1:]))
    points = [quads(near, far) for near, far in pairs]
    if not shut:
        points += [fan(rings[0], path[0])[:, ::-1], fan(rings[-1], path[-1])]
    points = np.concatenate(points)
    return skinned(points, box_uv(points, tile), 60.0)


def link(long, wide, thick, around, sections):
    angles = np.arange(around) / around * 2.0 * math.pi
    straight = (long - wide) / 2.0
    path = np.stack([wide / 2.0 * np.cos(angles), wide / 2.0 * np.sin(angles) + np.sign(np.round(np.sin(angles), 6)) * straight, np.zeros(around)], axis=-1)
    return tube(path, thick, sections, METAL_TILE, True)


def chain(path, long, wide, thick, around, sections):
    path = np.asarray(path, dtype=float)
    steps = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    pitch = long - 2.0 * thick
    count = max(1, round(steps[-1] / pitch))
    ends = np.stack([np.interp(np.arange(count + 1) / count * steps[-1], steps, path[:, axis]) for axis in range(3)], axis=-1)
    one = link(long, wide, thick, around, sections)
    across = np.array([0.0, 0.0, 1.0])
    made = []
    for index, (start, end) in enumerate(zip(ends, ends[1:])):
        up = glb.unit(end - start)
        side = glb.unit(np.cross(up, across))
        frame = np.stack([side, up, np.cross(side, up)], axis=1)
        made.append(moved(one, frame @ turn("y", 45.0 + 90.0 * (index % 2)), (start + end) / 2.0))
    return np.concatenate(made)


def splinter(rng, root, towards, long, wide):
    towards = glb.unit(np.asarray(towards, dtype=float))
    side = glb.unit(np.cross(towards, rng.normal(size=3)))
    lift = np.cross(towards, side)
    base = np.array([root + wide * side, root - wide * 0.5 * side + 0.35 * wide * lift, root - wide * 0.5 * side - 0.35 * wide * lift])
    tip = root + long * towards
    points = np.concatenate([[base[::-1]], np.stack([base, np.roll(base, -1, axis=0), np.broadcast_to(tip, base.shape)], axis=1)])
    if np.einsum("ij,ij->", points[:, 0], np.cross(points[:, 1], points[:, 2])) < 0.0:
        points = points[:, ::-1]
    return np.concatenate([points, flat_normals(points)[:, None].repeat(3, axis=1), grain_uv(points, towards, WOOD_TILE)], axis=-1)


def wedge(size_cm, thin=0.2):
    long, high, wide = (value / METRE for value in size_cm)
    ring = [np.array([[x, -high / 2.0, -wide / 2.0], [x, -high / 2.0, wide / 2.0], [x, -high / 2.0 + tall, wide / 2.0], [x, -high / 2.0 + tall, -wide / 2.0]]) for x, tall in ((-long / 2.0, high * thin), (long / 2.0, high))]
    points = np.concatenate([quads(*ring), ring[0][[[0, 2, 1], [0, 3, 2]]], ring[1][[[0, 1, 2], [0, 2, 3]]]])
    if volume(points) < 0.0:
        points = points[:, ::-1]
    return np.concatenate([points, flat_normals(points)[:, None].repeat(3, axis=1), grain_uv(points, [1.0, 0.0, 0.0], WOOD_TILE)], axis=-1)


def volume(corners):
    points = corners[..., :3]
    return float((points[:, 0] * np.cross(points[:, 1], points[:, 2])).sum() / 6.0)


def open_edges(corners):
    _, at = np.unique(np.round(corners[..., :3].reshape(-1, 3), SAME_POINT), axis=0, return_inverse=True)
    faces = at.reshape(-1, 3)
    faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])]
    many = int(at.max()) + 1
    start, end = (np.concatenate([faces[:, side], faces[:, (side + 1) % 3], faces[:, (side + 2) % 3]]) for side in (0, 1))
    there, back = (np.unique(keys, return_counts=True) for keys in (start * many + end, end * many + start))
    known = dict(zip(*(part.tolist() for part in back)))
    return sum(abs(count - known.get(key, 0)) for key, count in zip(*(part.tolist() for part in there)))
