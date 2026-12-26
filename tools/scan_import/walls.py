import math
import sys
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import surface_bake

TILE_CM = 300.0
WALL_CM = 250.0
SIDE_CM = 22.0
FLOOR_CM = 8.0
ROOF_CM = (205.0, 214.0)
WANDER_CM = 5.0
SOFT_CM = 1.2
HEIGHT_CM = 6.0
SPREAD = (2.0, 98.0)


def eased(values, low, high):
    part = np.clip((values - low) / (high - low), 0.0, 1.0)
    return part * part * (3.0 - 2.0 * part)


def relief(height):
    low, high = np.percentile(height, SPREAD)
    return np.clip((height - low) / max(high - low, 1e-6), 0.0, 1.0)


def heights_cm(size):
    return TILE_CM * (1.0 - (np.arange(size) + 0.5) / size)


def wander(size, seed):
    rng = np.random.default_rng(seed)
    along = (np.arange(size) + 0.5) / size * 2.0 * math.pi
    line = np.zeros(size)
    for turns in (1, 2, 3, 5):
        line += np.cos(turns * along + rng.uniform(0.0, 2.0 * math.pi)) / turns
    return line / np.abs(line).max() * WANDER_CM


def shares(spec, coal, shale):
    size = len(coal)
    up = heights_cm(size)[:, None] - wander(size, spec["seed"])[None, :] + (coal - 0.5) * HEIGHT_CM
    first = spec["coal_top_cm"]
    second = first + spec["pale_cm"]
    third = second + spec["ochre_cm"]
    above = [eased(up, edge - SOFT_CM, edge + SOFT_CM) for edge in (first, second, third)]
    return np.stack([1.0 - above[0], above[0] - above[1], above[1] - above[2], above[2]], axis=-1).astype(np.float32)


def fine_only(bumps, sigma):
    vectors = bumps * 2.0 - 1.0
    slopes = vectors[..., :2] / np.maximum(vectors[..., 2:], 0.05)
    slopes -= np.stack([gaussian_filter(slopes[..., axis], sigma, mode="wrap") for axis in (0, 1)], axis=-1)
    raised = np.concatenate([slopes, np.ones_like(slopes[..., :1])], axis=-1)
    return glb.unit(raised) * 0.5 + 0.5


def blended(spec, root, sources, size):
    folders = {rock: sources / spec[rock] for rock in ("coal", "shale")}
    height = {rock: relief(surface_bake.picture(folder, "Displacement", "L", size)) for rock, folder in folders.items()}
    share = shares(spec, height["coal"], height["shale"])
    colour = np.zeros((size, size, 3), dtype=np.float32)
    for index, (rock, like) in enumerate((("coal", "coal_like"), ("shale", "pale_like"), ("shale", "ochre_like"), ("shale", "shale_like"))):
        bright = surface_bake.mean_light(root / spec[like]).mean(axis=(0, 1))
        rgb = surface_bake.as_bright_as(surface_bake.picture(folders[rock], "Color", "RGB", size), bright)
        colour += rgb * share[..., index:index + 1]
    coal = share[..., 0]

    def joined(role, mode):
        one, other = (surface_bake.picture(folders[rock], role, mode, size) for rock in ("coal", "shale"))
        part = coal[..., None] if mode == "RGB" else coal
        return one * part + other * (1.0 - part)

    spacing = TILE_CM / spec["grid"][0][0]
    bumps = fine_only(joined("NormalGL", "RGB"), spacing / 2.0 / TILE_CM * size)
    return {"color": colour, "surface": surface_bake.surface(joined("Roughness", "L")), "bumps": bumps, "height": height["coal"] * coal + height["shale"] * (1.0 - coal)}


def form(seed, along, up):
    rng = np.random.default_rng(seed)
    field = np.zeros_like(along)
    for turns in (1.0, 1.7, 2.6):
        across, rise = rng.uniform(0.4, 1.0, 2) * turns
        field += np.cos(2.0 * math.pi * (across * along / TILE_CM + rise * up / WALL_CM) + rng.uniform(0.0, 2.0 * math.pi)) / turns
    return field / np.abs(field).max()


def depths(spec, height, seed, along, up):
    size = len(height)
    spacing = along[0, 1] - along[0, 0]
    smooth = gaussian_filter(height, spacing / 2.0 / TILE_CM * size, mode="wrap")
    column = (along / TILE_CM + 0.5) * size - 0.5
    row = (1.0 - up / TILE_CM) * size - 0.5
    level = map_coordinates(smooth, [row, column], order=1, mode="grid-wrap")
    middle = float(np.median(level))
    signed = np.where(level >= middle, (level - middle) / max(1.0 - middle, 1e-6), (level - middle) / max(middle, 1e-6))
    most = spec["out_cm"] - spec["form_cm"]
    least = spec["in_cm"] - spec["form_cm"]
    depth = np.where(signed >= 0.0, signed * most, signed * least) + spec["form_cm"] * form(seed, along, up)
    side = eased(TILE_CM / 2.0 - np.abs(along), 0.0, SIDE_CM)
    ends = eased(up, 0.0, FLOOR_CM) * (1.0 - eased(up, *ROOF_CM))
    return np.where(depth < 0.0, depth * ends, depth) * side


def wall(spec, height, seed, columns, rows):
    along, up = np.meshgrid(np.linspace(-TILE_CM / 2.0, TILE_CM / 2.0, columns + 1), np.linspace(0.0, WALL_CM, rows + 1))
    depth = depths(spec, height, seed, along, up)
    rise, run = np.gradient(depth, up[1, 0] - up[0, 0], along[0, 1] - along[0, 0])
    run[:, [0, -1]] = 0.0
    rise[:, [0, -1]] = 0.0
    normals = glb.unit(np.stack([np.ones_like(depth), -rise, -run], axis=-1))
    points = np.stack([depth, up, along], axis=-1) / 100.0
    uv = np.stack([along / TILE_CM + 0.5, 1.0 - up / TILE_CM], axis=-1)
    grid = np.concatenate([points, normals, uv], axis=-1)
    low, left = np.indices((rows, columns)).reshape(2, -1)
    a, b, c, d = grid[low, left], grid[low + 1, left], grid[low + 1, left + 1], grid[low, left + 1]
    across = np.abs(a[:, 0] - c[:, 0]) <= np.abs(b[:, 0] - d[:, 0])
    first = np.where(across[:, None, None], np.stack([a, b, c], axis=1), np.stack([a, b, d], axis=1))
    second = np.where(across[:, None, None], np.stack([a, c, d], axis=1), np.stack([b, c, d], axis=1))
    return np.stack([first, second], axis=1).reshape(-1, 3, 8)
