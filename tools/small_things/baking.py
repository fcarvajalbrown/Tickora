import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, map_coordinates

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("scan_import", "surface_bake", "cc0_textures"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import material_file
import psx_bake
import surface_bake

COLOUR_QUALITY, BUMP_QUALITY = 88, 92


def picture(path, mode="RGB", size=None):
    with Image.open(path) as opened:
        found = opened.convert(mode)
        if size:
            found = found.resize(size if isinstance(size, tuple) else (size, size), Image.Resampling.BOX)
        return np.asarray(found, dtype=np.float32) / 255.0


def part_of(folder, role, mode="RGB"):
    return picture(surface_bake.needed(folder, role), mode)


def texels(corners, size):
    columns = np.zeros((size, size, 9), dtype=np.float64)
    known = np.zeros((size, size), dtype=bool)
    for corner in corners:
        at = corner[:, 6:8] * size - 0.5
        low = np.maximum(np.floor(at.min(axis=0)).astype(int) - 1, 0)
        high = np.minimum(np.ceil(at.max(axis=0)).astype(int) + 2, size)
        side = np.array([at[1] - at[0], at[2] - at[0]]).T
        area = np.linalg.det(side)
        if abs(area) < 1e-9 or (high <= low).any():
            continue
        across, down = np.meshgrid(np.arange(low[0], high[0]), np.arange(low[1], high[1]))
        shares = np.stack([across - at[0, 0], down - at[0, 1]], axis=-1) @ np.linalg.inv(side).T
        weights = np.concatenate([1.0 - shares.sum(axis=-1, keepdims=True), shares], axis=-1)
        hit = (weights >= -1e-6).all(axis=-1)
        ahead = np.linalg.inv(side).T @ np.array([corner[1, :3] - corner[0, :3], corner[2, :3] - corner[0, :3]])
        rows, places = down[hit], across[hit]
        columns[rows, places, :6] = weights[hit] @ corner[:, :6]
        columns[rows, places, 6:9] = ahead[0]
        known[rows, places] = True
    return columns, known


def spread(values, known):
    nearest = distance_transform_edt(~known, return_distances=False, return_indices=True)
    return values[tuple(nearest)]


def tangent_space(normal, columns):
    up = glb.unit(columns[..., 3:6])
    along = columns[..., 6:9]
    along = glb.unit(along - up * (along * up).sum(axis=-1, keepdims=True))
    across = np.cross(along, up)
    return glb.unit(np.stack([(normal * axis).sum(axis=-1) for axis in (along, across, up)], axis=-1))


def tiled(image, across, down):
    height, width = image.shape[:2]
    places = [np.mod(down, 1.0) * height, np.mod(across, 1.0) * width]
    if image.ndim == 2:
        return map_coordinates(image, places, order=1, mode="grid-wrap")
    return np.stack([map_coordinates(image[..., i], places, order=1, mode="grid-wrap") for i in range(image.shape[2])], axis=-1)


def from_three_sides(image, points, normals, tile):
    share = np.abs(normals) ** 4
    share = share / np.maximum(share.sum(axis=-1, keepdims=True), 1e-9)
    total = 0.0
    for axis, (one, two) in enumerate(((1, 2), (0, 2), (0, 1))):
        found = tiled(image, points[..., one] / tile + 0.37 * axis, points[..., two] / tile + 0.21 * axis)
        total = total + found * (share[..., axis] if image.ndim == 2 else share[..., axis:axis + 1])
    return total


def bumps_of(height, strength):
    down, across = np.gradient(height)
    return glb.unit(np.stack([-across * strength, down * strength, np.ones_like(height)], axis=-1))


def joined(under, over):
    return glb.unit(np.stack([under[..., 0] + over[..., 0], under[..., 1] + over[..., 1], under[..., 2] * over[..., 2]], axis=-1))


def mixed(one, two, share):
    share = np.asarray(share)
    return one + (two - one) * (share[..., None] if np.ndim(one) == 3 or np.ndim(two) == 3 else share)


def put(out, name, color, corners, rough, metal, bumps, members, glow=None):
    surface_bake.saved(color, out / "textures" / f"{name}.jpg", COLOUR_QUALITY)
    surface_bake.saved(np.stack([corners, rough, metal], axis=-1), out / "textures" / f"{name}_surface.jpg", COLOUR_QUALITY)
    surface_bake.saved(bumps * 0.5 + 0.5, out / "normals" / f"{name}.jpg", BUMP_QUALITY)
    found = {
        "color_picture": f"textures/{name}.jpg", "metal": 1.0, "rough": 1.0, "surface_picture": f"textures/{name}_surface.jpg",
        "bumps_picture": f"normals/{name}.jpg", **members,
    }
    if glow is not None:
        surface_bake.saved(glow, out / "textures" / f"{name}_glow.jpg", COLOUR_QUALITY)
        found["glow_picture"] = f"textures/{name}_glow.jpg"
    material_file.write(out, name, found)


def put_mesh(out, name, material, corners):
    path = out / "meshes" / "things" / f"{name}.glb"
    path.parent.mkdir(parents=True, exist_ok=True)
    data = glb.written(name, {material: corners})
    path.write_bytes(data)
    print(f"{name}: {len(corners)} triangles, {len(data)} bytes", flush=True)
