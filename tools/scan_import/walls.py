import math
import sys
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates, uniform_filter

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import surface_bake

TILE_CM = 300.0
WALL_CM = 250.0
FLOOR_CM = 8.0
ROOF_CM = (205.0, 214.0)
STRAIGHTEN_CM = 40.0
FADE_CM = 30.0
CUT_FROM_COLUMN = 2
CUT_TO_CM = 22.0
CREVICE_CM = 0.6
CREVICE_WISH = 0.3
WANDER = {1: 2.2, 2: 1.4, 3: 1.0, 5: 0.7, 11: 0.5, 17: 0.4, 23: 0.35, 31: 0.3}
MEET_CM = 3.0
STRIPS = 3
STRIP_CM = TILE_CM / STRIPS
POSES = STRIPS * 4
SHALE_STEP, SHALE_START = 7, 2
GOLDEN = 0.6180339887
FIELD_SIZE = 512
SPREAD = (2.0, 98.0)
ROCKS = ("coal", "shale")
LINES = ("coal_top_cm", "pale_cm", "ochre_cm")
LAYERS = ("wall_coal", "wall_pale", "wall_ochre", "wall_shale")


def eased(values, low, high):
    part = np.clip((values - low) / (high - low), 0.0, 1.0)
    return part * part * (3.0 - 2.0 * part)


def relief(height):
    low, high = np.percentile(height, SPREAD)
    return np.clip((height - low) / max(high - low, 1e-6), 0.0, 1.0)


def fine_only(bumps, sigma):
    vectors = bumps * 2.0 - 1.0
    slopes = vectors[..., :2] / np.maximum(vectors[..., 2:], 0.05)
    slopes -= np.stack([gaussian_filter(slopes[..., axis], sigma, mode="wrap") for axis in (0, 1)], axis=-1)
    raised = np.concatenate([slopes, np.ones_like(slopes[..., :1])], axis=-1)
    return glb.unit(raised) * 0.5 + 0.5


def finest_cm(spec):
    return TILE_CM / spec["grid"][0][0]


def skin(spec, root, sources, rock, size):
    folder = sources / spec[rock]
    wanted = surface_bake.mean_light(root / spec[f"{rock}_like"]).mean(axis=(0, 1))
    return {
        "color": surface_bake.as_bright_as(surface_bake.picture(folder, "Color", "RGB", size), wanted),
        "surface": surface_bake.surface(surface_bake.picture(folder, "Roughness", "L", size)),
        "bumps": fine_only(surface_bake.picture(folder, "NormalGL", "RGB", size), finest_cm(spec) / 2.0 / TILE_CM * size),
    }


def heights(spec, sources):
    return {rock: relief(surface_bake.picture(sources / spec[rock], "Displacement", "L", FIELD_SIZE)) for rock in ROCKS}


def depth_field(spec, height, spacing):
    smooth = gaussian_filter(height, spacing / 2.0 / TILE_CM * len(height), mode="wrap")
    middle = float(np.median(smooth))
    signed = np.where(smooth >= middle, (smooth - middle) / max(1.0 - middle, 1e-6), (smooth - middle) / max(middle, 1e-6))
    return np.where(signed >= 0.0, signed * (spec["out_cm"] - spec["form_cm"]), signed * (spec["in_cm"] - spec["form_cm"]))


def depth_fields(spec, height):
    return [{rock: depth_field(spec, height[rock], TILE_CM / columns) for rock in ROCKS} for columns, _ in spec["grid"]]


def sampled(field, x, y):
    size = len(field)
    return map_coordinates(field, [(1.0 - y / TILE_CM) * size - 0.5, x / TILE_CM * size - 0.5], order=1, mode="grid-wrap")


def border_place(field, low, high, steepness=1.0):
    size = len(field)
    step = TILE_CM / size
    tall = max(1, round((high - low) / step))
    slope = (np.roll(field, -1, axis=1) - np.roll(field, 1, axis=1)) / (2.0 * step)
    uneven = np.sqrt(uniform_filter(field ** 2, (tall, 1), mode="wrap")) / max(float(field.std()), 1e-6)
    steep = np.sqrt(uniform_filter(slope ** 2, (tall, max(1, round(CUT_TO_CM / step))), mode="wrap")) / max(float(slope.std()), 1e-6)
    turn = np.roll(field, -1, axis=1) - 2.0 * field + np.roll(field, 1, axis=1)
    bent = np.sqrt(uniform_filter(turn ** 2, (tall, 1), mode="wrap")) / max(float(turn.std()), 1e-6)
    row, column = np.unravel_index(np.argmin(uneven + bent - steepness * steep), field.shape)
    return (column + 0.5) * step, TILE_CM - (row + 0.5) * step - (low + high) / 2.0


def borders(spec, finest):
    kinds = spec["kinds"].values()
    lowest = min(kind["coal_top_cm"] for kind in kinds)
    highest = max(kind["coal_top_cm"] for kind in kinds)
    reach = {"coal": (0.0, highest), "shale": (lowest, WALL_CM)}
    return {rock: border_place(finest[rock], *reach[rock]) for rock in ROCKS}


def pose(index, low, high):
    strip, turned, mirrored = index % STRIPS, index // STRIPS % 2, index // STRIPS // 2 % 2
    return {"x": TILE_CM * (index * GOLDEN % 1.0), "y": STRIP_CM * strip, "low": low, "high": high, "turned": turned, "mirrored": mirrored}


def posed(place, along, up):
    x = (-along if place["mirrored"] else along) + place["x"]
    y = (place["high"] - up if place["turned"] else up - place["low"]) + place["y"]
    return x, y


def poses(kind, index):
    coal, shale = index % POSES, (index * SHALE_STEP + SHALE_START) % POSES
    return {"coal": pose(coal, 0.0, kind["coal_top_cm"]), "shale": pose(shale, kind["coal_top_cm"], WALL_CM)}


def form(seed, along, up):
    rng = np.random.default_rng(seed)
    field = np.zeros_like(along)
    for turns in (1.0, 1.7, 2.6):
        across, rise = rng.uniform(0.4, 1.0, 2) * turns
        field += np.cos(2.0 * math.pi * (across * along / TILE_CM + rise * up / WALL_CM) + rng.uniform(0.0, 2.0 * math.pi)) / turns
    return field / np.abs(field).max()


def wander(seed, along):
    rng = np.random.default_rng(seed)
    return sum(size * np.cos(2.0 * math.pi * turns * along / TILE_CM + rng.uniform(0.0, 2.0 * math.pi)) for turns, size in WANDER.items())


def layer_lines(kind, seeds, along, window):
    bases = np.cumsum([kind[line] for line in LINES])
    shared, own = (wander(seed, along) for seed in seeds)
    return bases[:, None] + shared * (1.0 - window) + own * window


def layer_rows(kind, rows):
    marks = []
    for base in np.cumsum([kind[line] for line in LINES]):
        marks.append(max(round(base / WALL_CM * rows), marks[-1] + 1 if marks else 1))
    return marks


def row_heights(lines, marks, rows):
    known = np.concatenate([np.zeros_like(lines[:1]), lines, np.full_like(lines[:1], WALL_CM)])
    return np.stack([np.interp(np.arange(rows + 1), [0, *marks, rows], column) for column in known.T], axis=1)


def least_seen_cut(shared, own, first, last):
    cost = np.abs(shared - own) + CREVICE_WISH * (shared + own) / 2.0
    cost = cost[:, first:last + 1]
    total, came = cost.copy(), np.zeros(cost.shape, dtype=int)
    for row in range(1, len(cost)):
        padded = np.pad(total[row - 1], 1, constant_values=np.inf)
        before = np.stack([padded[:-2], padded[1:-1], padded[2:]])
        came[row] = before.argmin(axis=0) - 1
        total[row] += before.min(axis=0)
    path = [int(total[-1].argmin())]
    for row in range(len(cost) - 1, 0, -1):
        path.append(path[-1] + int(came[row][path[-1]]))
    return np.array(path[::-1]) + first


def cuts(shared, own, spacing):
    columns = shared.shape[1] - 1
    last = max(CUT_FROM_COLUMN, int(CUT_TO_CM / spacing))
    left = least_seen_cut(shared, own, CUT_FROM_COLUMN, last)
    right = columns - least_seen_cut(shared[:, ::-1], own[:, ::-1], CUT_FROM_COLUMN, last)
    return left, right


def surface(spec, kind, fields, places, index, columns, rows):
    spacing = TILE_CM / columns
    along = (np.arange(-1, columns + 2) - columns / 2.0) * spacing
    inside = np.abs(TILE_CM / 2.0 - np.abs(along))
    window = eased(inside, CUT_FROM_COLUMN * spacing, CUT_FROM_COLUMN * spacing + FADE_CM)
    lines = layer_lines(kind, (spec["seed"], spec["seed"] + 1 + index), along, window)
    up = row_heights(lines, layer_rows(kind, rows), rows)
    along = np.broadcast_to(along, up.shape)
    shared = {rock: (along + places[rock][0], up + places[rock][1]) for rock in ROCKS}
    own = {rock: posed(place, along, up) for rock, place in poses(kind, index).items()}
    coal = 1.0 - eased(up, lines[0] - MEET_CM, lines[0] + MEET_CM)

    def level(at):
        return sampled(fields["coal"], *at["coal"]) * coal + sampled(fields["shale"], *at["shale"]) * (1.0 - coal)

    near_border, far_from_it = level(shared), level(own)
    left, right = cuts(near_border[:, 1:-1], far_from_it[:, 1:-1], spacing)
    column = np.arange(-1, columns + 2)[None, :]
    beyond = np.minimum(column - left[:, None], right[:, None] - column)
    part = np.clip((1.0 - beyond) / 2.0, 0.0, 1.0)
    depth = near_border * part + far_from_it * (1.0 - part) - CREVICE_CM * (beyond == 0) + spec["form_cm"] * form(spec["seed"] + 1 + index, along, up) * window
    depth -= near_border[:, 1:2] * (1.0 - eased(inside, 0.0, STRAIGHTEN_CM))
    ends = eased(up, 0.0, FLOOR_CM) * (1.0 - eased(up, *ROOF_CM))
    depth = np.minimum(np.where(depth < 0.0, depth * ends, depth), spec["most_cm"])
    points = np.stack([depth, up, along], axis=-1)
    normals = glb.unit(np.cross(np.gradient(points, axis=0), np.gradient(points, axis=1)))
    return {"points": points[:, 1:-1], "normals": normals[:, 1:-1], "beyond": beyond[:, 1:-1], "shared": shared, "own": own, "marks": layer_rows(kind, rows)}


def woven(points, normals, beyond, pictures):
    grid = np.concatenate([points / 100.0, normals], axis=-1)
    rows, columns = beyond.shape[0] - 1, beyond.shape[1] - 1
    low, left = np.indices((rows, columns)).reshape(2, -1)
    ring = [(low, left), (low + 1, left), (low + 1, left + 1), (low, left + 1)]
    a, b, c, d = (grid[at] for at in ring)
    side_a, side_b, side_c, side_d = (np.sign(beyond[at]) for at in ring)
    shorter = np.linalg.norm(a[:, :3] - c[:, :3], axis=1) <= np.linalg.norm(b[:, :3] - d[:, :3], axis=1)
    across = np.where(side_a * side_c < 0, False, np.where(side_b * side_d < 0, True, shorter))[:, None]
    order = np.where(across, [[0, 1, 2, 0, 2, 3]], [[0, 1, 3, 1, 2, 3]]).reshape(-1, 2, 3)
    taken = (np.arange(len(a))[:, None, None], order)
    corners = np.stack([a, b, c, d], axis=1)[taken]
    sides = np.stack([side_a, side_b, side_c, side_d], axis=1)[taken]
    is_own = (sides.sum(axis=-1) > 0)[..., None, None]
    if (np.abs(sides.sum(axis=-1)) != np.abs(sides).sum(axis=-1)).any():
        raise ValueError("a triangle lies across the cut")

    def picked(at):
        uv = {name: np.stack([at[name][0] / TILE_CM, 1.0 - at[name][1] / TILE_CM], axis=-1)[:, 1:-1] for name in ("shared", "own")}
        shared, own = (np.stack([uv[name][at_corner] for at_corner in ring], axis=1)[taken] for name in ("shared", "own"))
        return np.where(is_own, own, shared)

    return corners, [picked(at) for at in pictures], low


def wall(spec, kind, fields, places, index, columns, rows):
    made = surface(spec, kind, fields, places, index, columns, rows)
    pictures = [{name: made[name][rock] for name in ("shared", "own")} for rock in ROCKS]
    corners, (coal, shale), low = woven(made["points"], made["normals"], made["beyond"], pictures)
    layer = np.searchsorted(made["marks"], low, side="right")
    whole = np.concatenate([corners, np.where((layer == 0)[:, None, None, None], coal, shale)], axis=-1)
    return {name: whole[layer == at].reshape(-1, 3, 8) for at, name in enumerate(LAYERS) if (layer == at).any()}


def piece_name(kind, index, ending=""):
    return f"look_wall_{kind}_{chr(ord('a') + index)}{ending}"


def piece_at(order, count, row, column, side):
    return (order["row"] * row + order["column"] * column + order["side"] * side) % count
