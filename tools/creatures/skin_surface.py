import numpy as np

OFF_THE_SKIN = 0.0003
SAMPLES = 4000
AT_ONCE = 32
BLACK = 12
SEEN_STEP = 40
CORNERS = np.array(((1, 1, 1), (4, 1, 1), (1, 4, 1), (1, 1, 4)), float)
CORNERS = CORNERS / CORNERS.sum(axis=1, keepdims=True)


def welded(points, faces):
    _, index = np.unique(points.round(6), axis=0, return_inverse=True)
    return index.ravel()[faces]


def joined(count, pairs):
    names = np.arange(count)
    while len(pairs):
        low = np.minimum(names[pairs[:, 0]], names[pairs[:, 1]])
        before = names.copy()
        np.minimum.at(names, pairs[:, 0], low)
        np.minimum.at(names, pairs[:, 1], low)
        names = names[names]
        if np.array_equal(names, before):
            break
    return names


def pieces(faces):
    names = joined(faces.max() + 1, np.vstack([faces[:, [0, 1]], faces[:, [1, 2]]]))
    return names[faces[:, 0]]


def cross_and_area(points, faces):
    a, b, c = (points[faces[:, i]] for i in range(3))
    normal = np.cross(b - a, c - a)
    long = np.linalg.norm(normal, axis=1)
    return normal / np.maximum(long, 1e-15)[:, None], long / 2


def winding(places, corners):
    corners = corners.astype(np.float32)
    out = np.zeros(len(places))
    for start in range(0, len(places), AT_ONCE):
        rays = corners[None] - places[start:start + AT_ONCE, None, None].astype(np.float32)
        a, b, c = rays[:, :, 0], rays[:, :, 1], rays[:, :, 2]
        la, lb, lc = (np.linalg.norm(side, axis=2) for side in (a, b, c))
        volume = (a * np.cross(b, c)).sum(axis=2)
        below = la * lb * lc + (a * b).sum(axis=2) * lc + (b * c).sum(axis=2) * la + (c * a).sum(axis=2) * lb
        out[start:start + AT_ONCE] = np.arctan2(volume, below).sum(axis=1) / (2 * np.pi)
    return out


def buried_or_inside_out(points, faces):
    solid = welded(points, faces)
    owner = pieces(solid)
    normal, area = cross_and_area(points, faces)
    centres = points[faces].mean(axis=1)
    wrong = np.zeros(len(faces))
    for piece in np.unique(owner):
        mine = np.flatnonzero((owner == piece) & (area > 1e-12))
        if not len(mine):
            continue
        every = max(len(mine) // SAMPLES, 1)
        chosen = mine[::every]
        shell = points[faces[owner == piece]]
        outside = winding(centres[chosen] + normal[chosen] * OFF_THE_SKIN, shell)
        inside = winding(centres[chosen] - normal[chosen] * OFF_THE_SKIN, shell)
        wrong[chosen] = ((np.abs(outside) > 0.5) | (inside < 0.5)) * area[chosen] * every
    return wrong, area.sum()


def turned_by_a_pose(points, faces, posed, moves):
    normal, area = cross_and_area(points, faces)
    now, _ = cross_and_area(posed, faces)
    expected = np.einsum("fij,fj->fi", moves[faces].mean(axis=1), normal)
    expected /= np.maximum(np.linalg.norm(expected, axis=1, keepdims=True), 1e-12)
    return ((expected * now).sum(axis=1) < -0.2) * area


def texels(picture, places):
    size = np.array(picture.shape[1::-1])
    column, row = np.moveaxis(np.clip((places * size).astype(int), 0, size - 1), -1, 0)
    return picture[row, column].astype(float)


def black_patches(points, faces, uvs, picture):
    places = np.einsum("sk,fkd->fsd", CORNERS, uvs[faces])
    tone = texels(picture, places).max(axis=2).mean(axis=1)
    dark = np.flatnonzero(tone < BLACK)
    found = np.zeros(len(faces))
    if not len(dark):
        return found
    solid = welded(points, faces)[dark]
    names = joined(solid.max() + 1, np.vstack([solid[:, [0, 1]], solid[:, [1, 2]]]))[solid[:, 0]]
    _, area = cross_and_area(points, faces)
    sizes = np.bincount(names, area[dark])
    found[dark] = sizes[names]
    return found


def edges_with_two_sides(points, faces):
    solid = welded(points, faces)
    sides = np.vstack([np.stack([np.arange(len(faces)), np.full(len(faces), i)], axis=1) for i in range(3)])
    ends = np.stack([solid[sides[:, 0], sides[:, 1]], solid[sides[:, 0], (sides[:, 1] + 1) % 3]], axis=1)
    order = np.lexsort(np.sort(ends, axis=1).T)
    sides, ends = sides[order], np.sort(ends, axis=1)[order]
    same = (ends[1:] == ends[:-1]).all(axis=1)
    alone = same & ~np.append(False, same[:-1]) & ~np.append(same[1:], False)
    first = np.flatnonzero(alone)
    return sides[first], sides[first + 1]


def colour_steps(points, faces, uvs, picture):
    colours, places = [], []
    first, second = edges_with_two_sides(points, faces)
    for sides, backward in ((first, False), (second, True)):
        a, b, c = (faces[sides[:, 0], (sides[:, 1] + i) % 3] for i in range(3))
        if backward:
            a, b = b, a
        places.append(np.stack([uvs[a], uvs[b]], axis=1))
        along = [(uvs[a] * (1 - t) + uvs[b] * t) * 0.85 + uvs[c] * 0.15 for t in (0.2, 0.4, 0.6, 0.8)]
        colours.append(np.mean([texels(picture, at) for at in along], axis=0))
        ends = points[a], points[b]
    step = np.abs(colours[0] - colours[1]).max(axis=1)
    seam = np.abs(places[0] - places[1]).max(axis=(1, 2)) > 1e-4
    long = np.linalg.norm(ends[0] - ends[1], axis=1)
    loud = step > SEEN_STEP

    def share(chosen):
        return float((long * loud)[chosen].sum() / max(long[chosen].sum(), 1e-12))

    return share(seam), share(~seam), first[seam & loud, 0]


def narrowest_texels(points, faces, uvs):
    a, b, c = (points[faces[:, i]] for i in range(3))
    first, second = b - a, c - a
    long = np.maximum(np.linalg.norm(first, axis=1), 1e-12)
    along = (first * second).sum(axis=1) / long
    high = np.maximum(np.sqrt(np.maximum((second**2).sum(axis=1) - along**2, 0)), 1e-12)
    one = (uvs[faces[:, 1]] - uvs[faces[:, 0]]) / long[:, None]
    two = (uvs[faces[:, 2]] - uvs[faces[:, 0]] - one * along[:, None]) / high[:, None]
    total = (one**2).sum(axis=1) + (two**2).sum(axis=1)
    flat = np.abs(one[:, 0] * two[:, 1] - one[:, 1] * two[:, 0])
    return np.sqrt(np.maximum((total - np.sqrt(np.maximum(total**2 - 4 * flat**2, 0))) / 2, 0))


def blurred(points, faces, uvs, less_than):
    texels_each = narrowest_texels(points, faces, uvs)
    _, area = cross_and_area(points, faces)
    order = np.argsort(texels_each)
    middle = texels_each[order][np.searchsorted(np.cumsum(area[order]), area.sum() / 2)]
    return (texels_each < middle * less_than) * area


def tunnels(points, faces):
    solid = welded(points, faces)
    owner = pieces(solid)
    names, sizes = np.unique(owner, return_counts=True)
    body = solid[owner == names[sizes.argmax()]]
    edges = np.unique(np.sort(np.vstack([body[:, [0, 1]], body[:, [1, 2]], body[:, [2, 0]]]), axis=1), axis=0)
    return 1 - (len(np.unique(body)) - len(edges) + len(body)) // 2
