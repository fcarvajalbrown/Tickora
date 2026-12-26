import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, zoom
from scipy.spatial import cKDTree

from flat import HEAD_ISLAND, flattened, raster, read_base

COAL = np.array((0.006, 0.006, 0.007))
DUST = np.array((0.05, 0.05, 0.055))
EYE_SIZE = 512
WOOL_SIZE = 1024


def decoded(values):
    return np.where(values <= 0.04045, values / 12.92, ((values + 0.055) / 1.055) ** 2.4)


def encoded(values):
    values = np.clip(values, 0, 1)
    return np.where(values <= 0.0031308, values * 12.92, 1.055 * values ** (1 / 2.4) - 0.055)


def save(path, values):
    Image.fromarray((np.clip(values, 0, 1) * 255 + 0.5).astype(np.uint8)).save(path)


def smooth(low, high, value):
    along = np.clip((value - low) / (high - low), 0.0, 1.0)
    return along * along * (3.0 - 2.0 * along)


def lattice(cells, seed):
    mixed = (cells[..., 0] * 73856093) ^ (cells[..., 1] * 19349663) ^ (cells[..., 2] * 83492791) ^ (seed * 2654435761)
    mixed = (mixed ^ (mixed >> 13)) * 1274126177
    return (((mixed ^ (mixed >> 16)) & 0xFFFF) / 65535.0).astype(np.float32)


def noise(points, scale, seed):
    scaled = points * np.asarray(scale, float)
    base = np.floor(scaled).astype(np.int64)
    part = (scaled - base).astype(np.float32)
    part = part * part * (3.0 - 2.0 * part)
    total = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                weight = (part[:, 0] if dx else 1 - part[:, 0]) * (part[:, 1] if dy else 1 - part[:, 1]) * (part[:, 2] if dz else 1 - part[:, 2])
                total = total + weight * lattice(base + np.array((dx, dy, dz)), seed)
    return total


def cloudy(points, scale, seed, octaves=4):
    total, reach = 0.0, 0.0
    for octave in range(octaves):
        share = 0.5**octave
        total = total + share * noise(points, np.asarray(scale, float) * 2.0**octave, seed + octave * 17)
        reach += share
    return total / reach


def near(points, place, low, high, stretch=(1, 1, 1)):
    return 1 - smooth(low, high, np.linalg.norm((points - place) * np.asarray(stretch), axis=1))


def crop(path, size):
    picture = Image.open(path).convert("RGB")
    width, height = picture.size
    left, right, low, high = HEAD_ISLAND
    box = (left * width, (1 - high) * height, right * width, (1 - low) * height)
    return np.asarray(picture.resize((size, size), Image.Resampling.BICUBIC, box=box), np.float32) / 255


def filled_out(values, filled, rounds=24):
    values, filled = values.copy(), filled.copy()
    for _ in range(rounds):
        total, count = np.zeros_like(values), np.zeros(filled.shape, np.float32)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            total += np.roll(np.where(filled[..., None], values, 0), step, axis)
            count += np.roll(filled, step, axis)
        found = ~filled & (count > 0)
        values[found] = total[found] / count[found][:, None]
        filled |= found
    return values


def relief(height, reach_u, reach_v, strength=1.0):
    across = -np.gradient(height, axis=1) / reach_u * strength
    along = np.gradient(height, axis=0) / reach_v * strength
    normal = np.dstack([across, along, np.ones_like(height)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    return normal * 0.5 + 0.5


def reach_of(places, filled):
    across = np.linalg.norm(np.gradient(places, axis=1), axis=2)
    down = np.linalg.norm(np.gradient(places, axis=0), axis=2)
    limit = lambda values: np.clip(values, 0.00008, 0.0012)
    return limit(gaussian_filter(np.where(filled, across, 0.0002), 2)), limit(gaussian_filter(np.where(filled, down, 0.0004), 2))


def brow_cover(points, maps, picture):
    rng = np.random.default_rng(3)
    corners, uvs = maps["brow_corners"], maps["brow_uvs"]
    areas = np.linalg.norm(np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), axis=1)
    chosen = rng.choice(len(corners), 400000, p=areas / areas.sum())
    first, second = np.sort(rng.random((2, len(chosen))), axis=0)
    share = np.stack([first, second - first, 1 - second], axis=1)
    where = np.einsum("nk,nkd->nd", share, corners[chosen])
    flat = np.einsum("nk,nkd->nd", share, uvs[chosen])
    alpha = np.asarray(Image.open(picture).convert("RGBA"), np.float32)[..., 3] / 255
    rows = np.clip(((1 - flat[:, 1]) * alpha.shape[0]).astype(int), 0, alpha.shape[0] - 1)
    columns = np.clip((flat[:, 0] * alpha.shape[1]).astype(int), 0, alpha.shape[1] - 1)
    apart, index = cKDTree(where).query(points, k=3, distance_upper_bound=0.006, workers=4)
    values = np.append(alpha[rows, columns], 0.0)
    return values[index].mean(axis=1) * (apart[:, 0] < 0.006)


def lip_masks(base_folder, size):
    folder = Path(base_folder) / "textures"
    return {name: crop(folder / f"mpfb_{name}.jpg", size)[..., 0] for name in ("lips", "eyelids", "ears")}


def head(person, look, args, base):
    size = args.size
    maps = np.load(Path(args.work) / f"{person['name']}_{look}_maps.npz")
    corners, uvs = base["head_corners"], flattened(base["head_uvs"])
    order = [(0, 1, 2), (0, 2, 3)]
    flat = np.concatenate([uvs[:, list(pick)] for pick in order])
    held = np.concatenate([np.dstack([maps["rest"][corners[:, list(pick)]], maps["normals"][corners[:, list(pick)]]]) for pick in order])
    whole, filled = raster(flat, held, size)
    points, normals = whole[filled][:, :3].astype(np.float64), whole[filled][:, 3:]
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-6)
    mark = {key[5:]: maps[key] for key in maps.files if key.startswith("mark_")}
    seed = sum(ord(letter) for letter in person["name"]) % 50
    dirt, skin = person["dirt"], person["skin"]
    folder = Path(args.packs) / "skins" / skin["from"]
    painted = crop(next(file for file in sorted(folder.glob("*.png")) if not any(w in file.name.lower() for w in ("nrm", "spec"))), size)
    colour_all = decoded(painted)
    grey = colour_all.mean(axis=2)
    fine_lines = grey - gaussian_filter(grey, 14)
    broad_lines = gaussian_filter(grey, 5) - gaussian_filter(grey, 34)
    colour = colour_all[filled].astype(np.float64)
    masks = {name: values[filled] for name, values in lip_masks(args.base_data, size).items()}
    lips, lids, ears = masks["lips"], masks["eyelids"], masks["ears"]
    x, y, z = points.T
    eyes = [mark["eye_l"], mark["eye_r"]]
    face_front = smooth(-0.1, 0.35, -normals[:, 1])
    mouth = (mark["upper"] + mark["lower"]) / 2
    nose = mark["nose"]
    brow_z = eyes[0][2] + 0.022

    level = colour.mean(axis=1, keepdims=True)
    colour = level + (colour - level) * 0.86
    colour = (colour / 0.42) ** 1.25 * 0.42 * np.array(skin["tint"]) * args.skin_level
    broad = cloudy(points, (28, 28, 28), seed)
    middle = cloudy(points, (95, 95, 95), seed + 4, 3)
    grain = cloudy(points, (420, 420, 420), seed + 8, 2)
    red = np.maximum.reduce([near(points, nose + (0, 0.004, 0), 0.006, 0.028), 0.8 * near(points, eyes[0] + (0.012, -0.01, -0.035), 0.008, 0.032), 0.7 * near(points, eyes[1] + (-0.012, -0.01, -0.035), 0.008, 0.032), 0.9 * ears, 0.4 * near(points, mouth + (0, 0, -0.03), 0.004, 0.02)])
    red = red * (0.35 + 0.9 * broad) * skin["blotch"]
    colour *= 1 - red[:, None] * np.array((0.02, 0.3, 0.34))
    colour *= (0.72 + 0.56 * broad)[:, None] ** (0.6 * skin["blotch"])
    colour *= (0.86 + 0.28 * middle)[:, None]
    sallow = smooth(0.5, 0.75, cloudy(points, (40, 40, 40), seed + 13)) * 0.25 * skin["blotch"]
    colour *= 1 - sallow[:, None] * np.array((0.15, 0.2, 0.5))
    freckle = smooth(0.77, 0.86, noise(points, (230, 230, 230), seed + 15)) * smooth(0.45, 0.6, broad)
    colour *= 1 - 0.35 * freckle[:, None] * np.array((0.6, 0.85, 1.0))

    tired = np.zeros(len(points))
    for eye, side in zip(eyes, (1, -1)):
        under = near(points, eye + (0, -0.012, -0.0125), 0.003, 0.0135, (0.72, 0.5, 1.25))
        inner = near(points, eye + (-0.014 * side, -0.01, 0.001), 0.002, 0.011)
        over = 0.6 * near(points, eye + (0, -0.012, 0.012), 0.002, 0.012, (0.7, 0.5, 1.1))
        tired = np.maximum(tired, np.maximum.reduce([under, 0.8 * inner, over]))
    tired *= dirt["tired"]
    colour *= 1 - tired[:, None] * np.array((0.42, 0.55, 0.5))

    height = np.zeros(filled.shape, np.float32)
    lines = np.zeros(len(points))
    wrinkles = skin["wrinkles"]
    warp = cloudy(points, (30, 30, 30), seed + 21, 3)
    if wrinkles:
        forehead = smooth(brow_z + 0.004, brow_z + 0.014, z) * (1 - smooth(brow_z + 0.045, brow_z + 0.06, z)) * face_front
        wave = z * 1.0 + 0.012 * (warp - 0.5) - 0.12 * x * x / 0.05
        crease = np.abs(np.mod(wave / 0.0115 + 0.9 * (cloudy(points, (45, 45, 60), seed + 23, 2) - 0.5), 1.0) - 0.5) * 2
        lines += forehead * smooth(0.72, 1.0, crease) * smooth(0.34, 0.6, cloudy(points, (34, 34, 90), seed + 22, 2)) * 0.7
        for eye, side in zip(eyes, (1, -1)):
            corner = eye + (0.02 * side, -0.002, -0.001)
            away = points - corner
            spread = np.arctan2(away[:, 2], np.abs(away[:, 1]) + away[:, 0] * side + 1e-6)
            far = np.linalg.norm(away, axis=1)
            crow = smooth(0.003, 0.008, far) * (1 - smooth(0.018, 0.034, far)) * (away[:, 0] * side > -0.002)
            lines += crow * smooth(0.55, 1.0, np.cos(spread * 11 + 3 * warp)) * 0.75
        between = near(points, (eyes[0] + eyes[1]) / 2 + (0, -0.02, 0.012), 0.006, 0.02)
        for shift in (-0.0055, 0.0065):
            lines += between * (1 - smooth(0.0004, 0.0018, np.abs(x - shift - 0.004 * (warp - 0.5)))) * 0.9
        around = near(points, mouth, 0.006, 0.024, (0.8, 0.5, 1.0)) * (1 - smooth(0.2, 0.6, lips))
        lines += around * smooth(0.6, 1.0, np.sin(x * 2100 + 6 * warp)) * 0.45
        lines *= wrinkles
    folds = [mark["corner_l"], mark["corner_r"]]
    for corner, side in zip(folds, (1, -1)):
        start = np.array((nose[0] + 0.017 * side, corner[1] - 0.004, nose[2] + 0.004))
        end = corner + (0.007 * side, 0.002, -0.004)
        line = end - start
        part = np.clip((points - start) @ line / (line @ line), 0, 1)
        away = np.linalg.norm((points - (start + part[:, None] * line)) * (1, 0.35, 1), axis=1)
        lines += (1 - smooth(0.0006, 0.0032, away)) * (0.25 + 0.55 * wrinkles) * (1 - 0.5 * part)
    colour *= 1 - np.clip(lines, 0, 1)[:, None] * np.array((0.38, 0.48, 0.5))

    chaps = smooth(0.45, 1.0, np.sin((x + 0.0011 * np.sin(z * 900)) * 3300 + 9 * noise(points, (260, 260, 120), seed + 30))) * smooth(0.35, 0.7, noise(points, (240, 240, 90), seed + 31))
    lip_colour = np.array((0.155, 0.07, 0.058)) * args.skin_level * (0.7 + 0.5 * middle)[:, None] * np.array(skin["tint"]) / np.array(skin["tint"]).max()
    colour = colour * (1 - 0.72 * lips[:, None]) + lip_colour * 0.72 * lips[:, None]
    flakes = lips * smooth(0.62, 0.8, noise(points, (520, 520, 380), seed + 33)) * dirt["lips"]
    colour = colour * (1 - 0.5 * flakes[:, None]) + np.array((0.3, 0.24, 0.2)) * args.skin_level * 0.5 * flakes[:, None]
    colour *= 1 - (lips * chaps * dirt["lips"] * 0.7)[:, None]
    parting = (1 - smooth(0.0004, 0.0022, np.abs(z - mouth[2]))) * near(points, mouth, 0.02, 0.034) * lips
    colour *= 1 - 0.65 * parting[:, None]

    brow = brow_cover(points, maps, Path(args.packs) / "eyebrows" / person["brows"]["from"] / f"{person['brows']['from']}.png")
    colour = colour * (1 - 0.88 * brow[:, None]) + np.array(person["brows"]["colour"]) * 0.88 * brow[:, None]

    scalp = np.zeros(len(points))
    crop_share = person["hair"].get("crop", 0.0)
    if crop_share:
        line = brow_z + 0.062 + 0.012 * (warp - 0.5)
        sides = smooth(0.0, 0.02, y - (eyes[0][1] + 0.048) + 0.012 * (warp - 0.5)) * smooth(mouth[2] + 0.012, mouth[2] + 0.03, z)
        top = smooth(-0.006, 0.02, z - line)
        bald = near(points, mark["top"] + (0, -0.01, 0), 0.05, 0.085) * person["hair"].get("bald", 0.0)
        scalp = np.maximum(sides, top) * (1 - bald) * (1 - ears) * crop_share
        strands = smooth(0.35, 0.7, noise(points, (900, 420, 420), seed + 40))
        colour = colour * (1 - (scalp * (0.55 + 0.4 * strands))[:, None]) + np.array(person["hair"]["tint"]) * (scalp * (0.55 + 0.4 * strands))[:, None]

    jaw = np.zeros(len(points))
    if dirt["stubble"]:
        low = 1 - smooth(nose[2] - 0.01, nose[2] + 0.012, z - 0.35 * np.maximum(0, y - (mouth[1] + 0.02)))
        neck = smooth(mark["neck"][2] + 0.01, mark["neck"][2] + 0.05, z)
        cheek = 1 - 0.75 * near(points, eyes[0] + (0.02, -0.0, -0.05), 0.008, 0.026) - 0.75 * near(points, eyes[1] + (-0.02, -0.0, -0.05), 0.008, 0.026)
        jaw = low * neck * np.clip(cheek, 0, 1) * (1 - smooth(0.1, 0.4, lips)) * smooth(-0.09, -0.02, -(y - mouth[1]) + 0.02)
        jaw *= 0.55 + 0.6 * broad
        dots = smooth(0.6, 0.74, noise(points, (1150, 1150, 1150), seed + 41))
        beard = np.clip(jaw * dirt["stubble"], 0, 1)
        colour *= 1 - beard[:, None] * np.array((0.42, 0.38, 0.32))
        colour = colour * (1 - 0.8 * (beard * dots)[:, None]) + np.array((0.02, 0.018, 0.017)) * 0.8 * (beard * dots)[:, None]

    strong = dirt["coal"]
    hollow = np.clip(-broad_lines[filled] * 26, 0, 1)
    clouds = smooth(0.3, 0.8, cloudy(points, (38, 38, 30), seed + 50, 6))
    smears = smooth(0.42, 0.8, cloudy(points, (30, 30, 90), seed + 51, 5)) * smooth(0.35, 0.7, broad)
    rims = np.maximum(near(points, eyes[0] + (0, -0.012, 0), 0.013, 0.021, (0.75, 0.4, 1.35)), near(points, eyes[1] + (0, -0.012, 0), 0.013, 0.021, (0.75, 0.4, 1.35)))
    nostrils = np.maximum(near(points, nose + (0.008, 0.012, -0.007), 0.002, 0.008), near(points, nose + (-0.008, 0.012, -0.007), 0.002, 0.008))
    edge = smooth(brow_z + 0.03, brow_z + 0.055, z) + smooth(0.0, 0.05, y - eyes[0][1] - 0.02) + 0.8 * (1 - smooth(mark["neck"][2] + 0.02, mark["neck"][2] + 0.07, z))
    coal = 0.24 + 0.6 * clouds + 0.6 * smears + 0.5 * hollow + 0.35 * np.clip(edge, 0, 1) + 0.7 * nostrils + 0.45 * np.clip(lines, 0, 1) + 0.3 * rims
    coal *= (0.6 + 0.5 * grain) * (0.65 + 0.7 * middle)
    coal *= 1 - 0.55 * lips
    runs = np.zeros(len(points))
    if dirt["sweat"]:
        column = cloudy(points, (150, 90, 7), seed + 60, 2)
        runs = smooth(0.52, 0.72, column) * face_front * dirt["sweat"] * smooth(0.35, 0.6, noise(points, (60, 60, 24), seed + 61))
        coal *= 1 - 0.7 * runs
    coal = np.clip(coal * strong, 0, 0.93)
    colour = colour * (1 - coal[:, None]) + COAL * coal[:, None]
    dust = 0.1 * strong * smooth(0.4, 0.8, middle)
    colour = colour * (1 - dust[:, None]) + DUST * dust[:, None]

    shade_name = "shade_skin"
    shade = zoom(maps[shade_name].astype(np.float32), size / maps[shade_name].shape[0], order=1)[filled]
    shade = np.clip(shade, 0, 1)
    colour *= (0.42 + 0.58 * shade)[:, None]

    height_here = 0.0
    bumps = np.zeros(len(points))
    pore_zone = np.clip(face_front * (1 - lips) * (0.4 + 0.8 * near(points, nose + (0, 0.01, 0.01), 0.012, 0.05)), 0, 1)
    bumps -= smooth(0.62, 0.85, noise(points, (780, 780, 780), seed + 70)) * 0.00012 * (0.4 + pore_zone)
    bumps += (grain - 0.5) * 0.00012
    bumps += (middle - 0.5) * 0.0007 * (0.5 + 0.5 * skin["blotch"])
    bumps -= np.clip(lines, 0, 1.2) * 0.0009
    bumps -= lips * chaps * dirt["lips"] * 0.0005
    bumps += flakes * 0.00018
    bumps += brow * 0.0009
    if dirt["stubble"]:
        bumps += beard * dots * 0.00025
    if crop_share:
        bumps += scalp * strands * 0.0006
    height[filled] = bumps + height_here
    height += (np.clip(fine_lines, -0.08, 0.05) * 0.009 + np.clip(broad_lines, -0.08, 0.05) * 0.012) * (0.4 + 0.45 * wrinkles)
    height = np.where(filled, height, 0)
    height = filled_out(height[..., None], filled)[..., 0]
    height = gaussian_filter(height, 0.8)
    reach_u, reach_v = reach_of(whole[..., :3], filled)
    normal = relief(height, reach_u, reach_v)

    oil = np.maximum.reduce([near(points, nose + (0, 0.008, 0.012), 0.01, 0.03), 0.8 * smooth(brow_z, brow_z + 0.02, z) * face_front, 0.6 * near(points, mouth + (0, 0, -0.028), 0.005, 0.018), 0.5 * tired])
    rough = 0.62 - 0.17 * oil * (0.6 + 0.6 * middle) + 0.3 * coal - 0.24 * runs - 0.2 * lids - 0.14 * lips * (1 - chaps) + 0.1 * (grain - 0.5) + 0.12 * beard_of(dirt, jaw) + 0.15 * scalp
    wet = np.zeros(len(points))
    for eye, side in (("l", eyes[0]), ("r", eyes[1])):
        wet = np.maximum(wet, near(points, side, 0.0132, 0.0152) * smooth(0.2, 0.7, lids))
    rough = np.clip(rough * (1 - wet) + 0.16 * wet, 0.12, 0.95)
    colour = colour * (1 - 0.35 * wet[:, None]) + np.array((0.09, 0.03, 0.025)) * 0.35 * wet[:, None]
    picture = np.zeros((*filled.shape, 3), np.float32)
    picture[filled] = colour
    surface = np.zeros((*filled.shape, 3), np.float32)
    surface[filled] = np.stack([shade, rough, np.zeros_like(rough)], axis=1)
    stem = Path(args.out) / f"{person['name']}_{look}"
    save(f"{stem}_skin.png", encoded(filled_out(picture, filled)))
    save(f"{stem}_skin_normal.png", filled_out(normal, filled))
    save(f"{stem}_skin_surface.png", filled_out(surface, filled))
    for side in ("l", "r"):
        paint_eye(person, maps[f"shade_eye_{side}"], stem, side, seed)


def beard_of(dirt, jaw):
    return jaw * dirt["stubble"]


def paint_eye(person, shade, stem, side, seed):
    size = EYE_SIZE
    rows, columns = np.mgrid[0:size, 0:size]
    across, up = (columns + 0.5) / size - 0.5, 0.5 - (rows + 0.5) / size
    angle = np.degrees(np.hypot(across, up) * 2 * np.radians(100))
    around = np.arctan2(up, across)
    ring = np.stack([np.cos(around) * 4, np.sin(around) * 4, angle * 0.06], axis=-1).reshape(-1, 3) + 20
    iris_edge = 24.0
    inside = angle / iris_edge
    fibres = cloudy(ring * (6, 6, 0.8), (1, 1, 1), seed + 80 + (side == "l"), 3).reshape(size, size)
    iris = np.array(person["eyes"]["iris"])[None, None] * (0.2 + 0.75 * fibres[..., None])
    iris = iris * (1.35 - 0.75 * np.clip(-up * -9, -0.6, 0.8))[..., None]
    collar = smooth(0.36, 0.42, inside) * (1 - smooth(0.46, 0.66, inside))
    iris = iris * (1 + 0.45 * collar[..., None] * np.array((1.0, 0.8, 0.5)))
    iris *= (1 - 0.82 * smooth(0.74, 1.0, inside))[..., None]
    iris = iris * smooth(0.33, 0.4, inside)[..., None] + 0.0012
    white = np.array((0.25, 0.2, 0.16))[None, None] * (0.8 + 0.3 * cloudy(ring, (2, 2, 2), seed + 90).reshape(size, size))[..., None]
    sideways = smooth(0.1, 0.42, np.abs(across))
    red = person["eyes"]["red"]
    veins = np.abs(cloudy(np.stack([up * 60, angle * 0.09, across * 14], axis=-1).reshape(-1, 3) + 40, (1, 1, 1), seed + 95, 3).reshape(size, size) - 0.5)
    veins = (1 - smooth(0.004, 0.03, veins)) * sideways * red
    white *= 1 - (0.5 * sideways * red)[..., None] * np.array((0.1, 0.42, 0.45))
    white *= 1 - 0.6 * veins[..., None] * np.array((0.25, 0.8, 0.8))
    white *= (1 - 0.25 * smooth(0.0, 0.2, np.abs(up)))[..., None]
    blend = smooth(0.94, 1.09, inside)[..., None]
    colour = iris * (1 - blend) + white * blend
    lidded = np.clip(zoom(shade.astype(np.float32), size / shade.shape[0], order=1), 0, 1)
    colour *= (0.06 + 0.94 * smooth(0.12, 0.85, lidded))[..., None]
    rough = 0.1 + 0.16 * blend[..., 0]
    save(f"{stem}_eye_{side}.png", encoded(colour))
    save(f"{stem}_eye_{side}_surface.png", np.dstack([lidded, rough, np.zeros_like(rough)]))


def tinted(source, target, tint, grey=0.0, lift=1.0):
    picture = np.asarray(Image.open(source).convert("RGBA"), np.float32) / 255
    colour = decoded(picture[..., :3])
    level = colour.mean(axis=2, keepdims=True)
    colour = colour * (1 - grey) + level * grey
    held = colour[picture[..., 3] > 0.5]
    colour = colour / max(float(held.mean()), 1e-4) * np.array(tint) * lift
    alpha = np.clip(picture[..., 3:] * 1.25, 0, 1)
    save(target, np.dstack([encoded(colour), alpha]))


def cloth(person, stem, textures):
    folder = Path(textures) / "rough_linen"
    weave = np.asarray(Image.open(folder / "rough_linen_1k_Displacement.jpg").convert("L").resize((WOOL_SIZE, WOOL_SIZE)), np.float32) / 255
    rows, columns = np.mgrid[0:WOOL_SIZE, 0:WOOL_SIZE] / WOOL_SIZE
    ring = np.stack([np.cos(rows * 2 * np.pi), np.sin(rows * 2 * np.pi), np.cos(columns * 2 * np.pi) + 2 * np.sin(columns * 2 * np.pi)], axis=-1).reshape(-1, 3) + 9
    worn = cloudy(ring, (2, 2, 2), 5).reshape(WOOL_SIZE, WOOL_SIZE)
    colour = np.array(person["clothes"].get("cap", (0.02, 0.02, 0.02)))[None, None] * (0.5 + 1.0 * weave)[..., None] * (0.55 + 0.9 * worn)[..., None]
    save(f"{stem}_wool.png", encoded(colour))
    save(f"{stem}_wool_normal.png", relief(weave * 0.0011, 0.00025, 0.00025))


def body(person, args):
    stem = Path(args.out) / person["name"]
    read = lambda kind: np.asarray(Image.open(f"{stem}_body_{kind}.png").convert("RGB"), np.float32) / 255
    clean, coal = decoded(read("skin")), read("coal")[..., :1]
    covered = np.clip(coal * (0.35 + 0.75 * person["dirt"]["coal"]), 0, 1) * 0.97
    save(f"{stem}_body.png", encoded(clean * (1 - covered) + COAL * covered))


def main():
    parser = argparse.ArgumentParser(description="Paint the skin, eyes, hair and cap of people made by people.py, from their text files.")
    parser.add_argument("people", nargs="+")
    parser.add_argument("--out", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--packs", required=True)
    parser.add_argument("--base-data", required=True)
    parser.add_argument("--textures", required=True)
    parser.add_argument("--size", type=int, default=2048)
    parser.add_argument("--skin-level", type=float, default=0.62)
    args = parser.parse_args()
    base = read_base()
    for path in args.people:
        person = json.loads(Path(path).read_text(encoding="utf-8"))
        person["name"] = Path(path).name.split(".")[0]
        body(person, args)
        for look in person["looks"]:
            head(person, look, args, base)
            stem = Path(args.out) / f"{person['name']}_{look}"
            hair = person["hair"]
            if hair["from"]:
                source = next((Path(args.packs) / "hair" / hair["from"]).glob("*diffuse.png"))
                tinted(source, f"{stem}_hair.png", hair["tint"], hair.get("grey", 0.6))
            if person["lashes"]:
                tinted(Path(args.packs) / "eyelashes" / person["lashes"] / f"{person['lashes']}.png", f"{stem}_lash.png", (0.01, 0.009, 0.008), 1.0)
            if hair.get("tufts"):
                shades = np.random.default_rng(2).uniform(0.6, 1.9, (4, 64, 1)) * np.array(hair["tint"])
                save(f"{stem}_tuft.png", encoded(np.repeat(shades, 16, axis=0)))
            if "moustache" in person:
                shades = np.random.default_rng(1).uniform(0.4, 1.7, (4, 64, 1)) * np.array(person["moustache"]["colour"])
                save(f"{stem}_moustache.png", encoded(np.repeat(shades, 16, axis=0)))
            cloth(person, stem, args.textures)
            print(stem.name)


if __name__ == "__main__":
    main()
