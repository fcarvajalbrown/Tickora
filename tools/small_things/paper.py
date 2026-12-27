import numpy as np
from PIL import Image, ImageDraw, ImageFilter

import baking
import field
import glb

WIDE, TALL = 14.8, 21.0
ACROSS, DOWN = 14, 21
FRONT = 0.705
FOLDS_DOWN = (0.335, 0.665)
FOLD_ACROSS = 0.5
FINE = 4


def ridge(at, fold, width):
    return np.exp(-(np.abs(at - fold) / width))


def away_from_the_wall(across, down):
    bent = 0.16 * sum(ridge(down, fold, 0.05) * sign for fold, sign in zip(FOLDS_DOWN, (1.0, -0.6)))
    bent = bent + 0.12 * ridge(across, FOLD_ACROSS, 0.06)
    curl = 1.5 * np.clip((down - 0.62) / 0.38, 0.0, 1.0) ** 2 * (0.45 + 0.55 * across)
    corner = 1.1 * np.clip((across + down - 1.72) / 0.28, 0.0, 1.0) ** 2
    lifted = 0.5 * np.clip((0.16 - down) / 0.16, 0.0, 1.0) * np.abs(2.0 * across - 1.0) ** 2
    return 0.05 + bent + curl + corner + lifted + 0.05 * np.sin(across * 7.0 + down * 4.0)


def edge_of_the_sheet(across, down):
    torn = 0.10 * np.sin(down * 37.0) * np.sin(down * 11.0)
    side = (across - 0.5) * (WIDE + np.where((across == 0) | (across == 1), torn, 0.0))
    height = (0.5 - down) * TALL
    missing = np.maximum(0.13 - across - down * 1.3, 0.0)
    return side + missing * 6.0, height - missing * 5.0


def sheet():
    across, down = np.meshgrid(np.linspace(0, 1, ACROSS + 1), np.linspace(0, 1, DOWN + 1))
    side, height = edge_of_the_sheet(across, down)
    out = away_from_the_wall(across, down)
    front = np.stack([out, side, height], axis=-1)
    normal = glb.unit(np.cross(np.gradient(front, axis=1), -np.gradient(front, axis=0)))
    back = front - normal * 0.03
    rows = [
        np.concatenate([front, normal, np.stack([down, (1.0 - across) * FRONT + 0.002], axis=-1)], axis=-1),
        np.concatenate([back, -normal, np.stack([down, 0.72 + across * 0.275], axis=-1)], axis=-1),
    ]
    found = []
    for turned, row in zip((False, True), rows):
        a, b, c, d = row[:-1, :-1], row[:-1, 1:], row[1:, 1:], row[1:, :-1]
        pair = [(a, c, b), (a, d, c)] if turned else [(a, b, c), (a, c, d)]
        found += [np.stack(three, axis=2).reshape(-1, 3, 8) for three in pair]
    rims = [[row[0], row[:, -1], row[-1, ::-1], row[::-1, 0]] for row in rows]
    for ahead, behind in zip(*rims):
        a, b, c, d = ahead[:-1], ahead[1:], behind[1:], behind[:-1]
        found += [np.stack([a, c, b], axis=1), np.stack([a, d, c], axis=1)]
    corners = np.concatenate(found)
    flat = np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3])
    agrees = (flat * corners[..., 3:6].mean(axis=1)).sum(axis=-1)
    if (agrees[: 4 * ACROSS * DOWN] > 0).mean() < 0.5:
        corners = corners[:, ::-1]
    return corners


def scrawl(draw, rng, start, line, size, scale, ink, until):
    x = start
    while x < until:
        letters = int(rng.integers(2, 9))
        points = []
        for _ in range(letters):
            tall = size * (2.3 if rng.random() < 0.22 else 1.0) * rng.uniform(0.8, 1.15)
            deep = size * 1.1 if rng.random() < 0.13 else 0.0
            wide = size * rng.uniform(0.55, 1.0)
            turn = np.linspace(0, 2 * np.pi, 9)
            loop = x + wide * (turn / (2 * np.pi)) + 0.33 * wide * np.sin(turn) + 0.35 * tall * (1 - np.cos(turn)) / 2
            high = line - tall * (1 - np.cos(turn)) / 2 + deep * np.maximum(np.sin(turn * 0.5 + 1.8), 0.0) * (turn > 4.5)
            points += list(zip(loop, high))
            x += wide
        weight = max(1, round(scale * rng.uniform(0.75, 1.2)))
        draw.line(points, fill=int(ink * rng.uniform(0.7, 1.0)), width=weight, joint="curve")
        x += size * rng.uniform(0.9, 1.6)


def handwriting(rows, columns, seed):
    rng = np.random.default_rng(seed)
    high, wide = rows * FINE, columns * FINE
    sheet_picture = Image.new("L", (wide, high), 0)
    draw = ImageDraw.Draw(sheet_picture)
    size, scale = wide * 0.0115, wide * 0.0033
    line = high * 0.115
    scrawl(draw, rng, wide * 0.60, line, size, scale, 210, wide * 0.86)
    line += high * 0.075
    for paragraph in (6, 5, 4):
        for index in range(paragraph):
            start = wide * (0.15 if index == 0 else 0.095) + rng.uniform(-1, 1) * size
            until = wide * (rng.uniform(0.35, 0.7) if index == paragraph - 1 else rng.uniform(0.84, 0.9))
            scrawl(draw, rng, start, line, size, scale, 225, until)
            line += high * 0.0385
        line += high * 0.018
    scrawl(draw, rng, wide * 0.55, line + high * 0.03, size * 1.6, scale * 1.2, 235, wide * 0.8)
    small = sheet_picture.filter(ImageFilter.GaussianBlur(FINE * 0.35)).resize((columns, rows), Image.Resampling.BOX)
    return np.asarray(small, dtype=np.float64) / 255.0


def painted(rows, columns, entry, sources, seed, written):
    down, across = np.meshgrid((np.arange(rows) + 0.5) / rows, (np.arange(columns) + 0.5) / columns, indexing="ij")
    points = np.stack([across * WIDE, down * TALL, np.full_like(down, 3.0 * seed)], axis=-1)
    paper = baking.tiled(baking.part_of(sources / entry["paper"], "Color", "L"), across * 0.7 + 0.1, down)
    creased = baking.tiled(baking.part_of(sources / entry["paper"], "Displacement", "L"), across * 0.7 + 0.1, down)
    wide, fine = field.cloud(points, 5.0, seed), field.cloud(points, 0.6, seed + 40)
    rim = np.minimum.reduce([across * WIDE, (1 - across) * WIDE, down * TALL, (1 - down) * TALL])
    folds = sum(ridge(down, fold, 0.006) for fold in FOLDS_DOWN) + ridge(across, FOLD_ACROSS, 0.008)
    soft = sum(ridge(down, fold, 0.03) for fold in FOLDS_DOWN) + ridge(across, FOLD_ACROSS, 0.03)
    light = 0.80 + 0.5 * (paper - paper.mean()) + 0.10 * (fine - 0.5)
    color = light[..., None] * np.array([0.86, 0.755, 0.58])
    brown = np.array([0.40, 0.255, 0.13])
    dirt = np.clip(np.exp(-rim / 0.9) * (0.35 + 0.9 * fine) + np.clip(wide - 0.52, 0, 1) * 1.1 + 0.18 * soft * fine, 0.0, 0.75)
    damp = np.hypot(across - 0.93, (down - 0.80) * 1.3) + 0.16 * (field.cloud(points, 3.0, seed + 90) - 0.5)
    pool = np.clip((0.40 - damp) * 14.0, 0.0, 1.0)
    tide = np.exp(-(((damp - 0.395) / 0.014) ** 2)) + 0.5 * np.exp(-(((damp - 0.30) / 0.02) ** 2))
    color = baking.mixed(color, np.broadcast_to(brown, color.shape), np.clip(dirt + 0.22 * pool + 0.42 * tide, 0.0, 0.85))
    color = color * (1.0 - 0.38 * np.clip(folds, 0, 1) * (0.5 + fine))[..., None]
    specks = np.clip((field.cloud(points, 0.32, seed + 60, 2) - 0.80) * 9.0, 0.0, 1.0)
    color = baking.mixed(color, np.broadcast_to(brown * 0.6, color.shape), specks * 0.8)
    if written:
        ink = handwriting(rows, columns, seed)
        faded = np.clip(1.0 - 0.65 * pool - 0.3 * np.clip(folds, 0, 1), 0.15, 1.0) * (0.72 + 0.4 * fine)
        color = baking.mixed(color, np.broadcast_to(np.array([0.085, 0.075, 0.09]), color.shape), np.clip(ink * faded, 0, 1))
    height = 5.0 * creased + 0.35 * fine - 1.1 * np.clip(folds, 0, 1) + 0.25 * tide
    rough = np.clip(0.82 + 0.12 * (fine - 0.5) - 0.10 * tide, 0.0, 1.0)
    return color, height, rough, 1.0 - 0.35 * np.clip(folds, 0, 1)


def build(entry, sources, out):
    size = entry["size"]
    front_rows, back_start = round(size * (FRONT + 0.004)), round(size * 0.72)
    color, height = np.zeros((size, size, 3)), np.zeros((size, size))
    rough, corners = np.full((size, size), 0.85), np.ones((size, size))
    for rows, seed, written, mirrored in ((slice(0, front_rows), 5, True, True), (slice(back_start, size), 6, False, False)):
        count = rows.stop - rows.start
        made = painted(size, count, entry, sources, seed, written)
        for whole, part in zip((color, height, rough, corners), made):
            turned = np.swapaxes(part, 0, 1)
            whole[rows] = turned[::-1] if mirrored else turned
    baking.put(out, entry["material"], color, corners, rough, np.zeros_like(rough), baking.bumps_of(height, entry["bumps"]), {})
    mesh = sheet()
    mesh[..., :3] /= 100.0
    baking.put_mesh(out, "note", entry["material"], standing(mesh))


def standing(corners):
    turned = corners.copy()
    for start in (0, 3):
        turned[..., start + 1] = corners[..., start + 2]
        turned[..., start + 2] = -corners[..., start + 1]
    return turned
