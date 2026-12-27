import numpy as np

CORNERS = np.array([[x, y, z] for x in (0, 1) for y in (0, 1) for z in (0, 1)])
EDGES = [(a, b) for a in range(8) for b in range(a + 1, 8) if np.abs(CORNERS[a] - CORNERS[b]).sum() == 1]


def smooth_union(a, b, width):
    share = np.clip(0.5 + 0.5 * (b - a) / width, 0.0, 1.0)
    return b + (a - b) * share - width * share * (1.0 - share)


def carved(a, b, width):
    return -smooth_union(-a, b, width)


def rounded_box(points, centre, half, radius):
    away = np.abs(points - np.asarray(centre)) - (np.asarray(half) - radius)
    return np.linalg.norm(np.maximum(away, 0.0), axis=-1) + np.minimum(away.max(axis=-1), 0.0) - radius


def rod(points, start, end, thick_start, thick_end):
    along = np.clip((points[..., 0] - start) / (end - start), 0.0, 1.0)
    thick = thick_start + (thick_end - thick_start) * along
    beyond = np.maximum(np.maximum(start - points[..., 0], points[..., 0] - end), 0.0)
    return np.hypot(np.linalg.norm(points[..., 1:], axis=-1), beyond) - thick


def ring(points, centre, radii, thick, flat):
    x, y = points[..., 0] - centre[0], points[..., 1] - centre[1]
    around = np.arctan2(y / radii[1], x / radii[0])
    from_line = np.hypot(x - radii[0] * np.cos(around), y - radii[1] * np.sin(around))
    worn = thick * (1.0 - 0.2 * np.exp(-((np.abs(around) - np.pi) / 0.6) ** 2))
    return (np.sqrt(from_line ** 2 + (points[..., 2] / flat) ** 2) - worn) * flat


def lattice_noise(points, cell, seed):
    at = points / cell + 1000.0
    base = np.floor(at).astype(np.int64)
    part = at - base
    part = part * part * (3.0 - 2.0 * part)
    total = np.zeros(points.shape[:-1])
    for corner in CORNERS:
        place = base + corner
        mixed = (place[..., 0] * 73856093) ^ (place[..., 1] * 19349663) ^ (place[..., 2] * 83492791) ^ (seed * 2654435761)
        mixed = (mixed ^ (mixed >> 13)) * 1274126177 & 0x7FFFFFFF
        value = ((mixed ^ (mixed >> 16)) & 0xFFFF) / 65535.0
        total += value * np.prod(np.where(corner == 1, part, 1.0 - part), axis=-1)
    return total


def cloud(points, cell, seed, octaves=4):
    total, weight, share = 0.0, 0.0, 1.0
    for octave in range(octaves):
        total = total + share * lattice_noise(points, cell / 2 ** octave, seed + octave)
        weight += share
        share *= 0.5
    return total / weight


def slope(distance, points, step):
    found = np.stack([distance(points + step * axis) - distance(points - step * axis) for axis in np.eye(3)], axis=-1)
    return found / np.maximum(np.linalg.norm(found, axis=-1, keepdims=True), 1e-9)


def surface(distance, low, high, cell):
    axes = [np.arange(low[i], high[i] + cell, cell) for i in range(3)]
    values = distance(np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1))
    inside = values < 0.0
    shape = np.array(values.shape) - 1
    corners = [inside[tuple(slice(o, o + s) for o, s in zip(corner, shape))] for corner in CORNERS]
    full = np.sum(corners, axis=0)
    cells = np.argwhere((full > 0) & (full < 8))
    number = np.full(shape, -1)
    number[tuple(cells.T)] = np.arange(len(cells))
    total, count = np.zeros((len(cells), 3)), np.zeros((len(cells), 1))
    for a, b in EDGES:
        va, vb = (values[tuple((cells + CORNERS[c]).T)] for c in (a, b))
        crosses = (va < 0.0) != (vb < 0.0)
        part = np.where(crosses, va / np.where(crosses, va - vb, 1.0), 0.0)[:, None]
        total += np.where(crosses[:, None], CORNERS[a] + (CORNERS[b] - CORNERS[a]) * part, 0.0)
        count += crosses[:, None]
    points = (cells + total / count) * cell + np.asarray(low)
    faces = []
    for axis in range(3):
        one, two = np.eye(3, dtype=int)[(axis + 1) % 3], np.eye(3, dtype=int)[(axis + 2) % 3]
        ahead = np.eye(3, dtype=int)[axis]
        here = inside[tuple(slice(0, n - d) for n, d in zip(values.shape, ahead))]
        there = inside[tuple(slice(d, None) for d in ahead)]
        for starts, flip in ((here & ~there, False), (~here & there, True)):
            at = np.argwhere(starts)
            at = at[((at - one - two) >= 0).all(axis=1)]
            quad = [number[tuple((at - shift).T)] for shift in (0 * one, one, one + two, two)]
            quad = quad[::-1] if flip else quad
            faces += [np.stack([quad[0], quad[1], quad[2]], axis=1), np.stack([quad[0], quad[2], quad[3]], axis=1)]
    return points, np.concatenate(faces)
