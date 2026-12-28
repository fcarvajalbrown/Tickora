import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "hand"))

from paint import COAL, cloudy, decoded, encoded, material, relief, smooth, write
from strips import METRES_ROUND, SHEETS, SIDE

RUST = np.array((0.078, 0.036, 0.018))
RUST_DARK = np.array((0.03, 0.016, 0.01))
YELLOW = np.array((0.2, 0.125, 0.03))
STEEL = np.array((0.105, 0.096, 0.088))
BRONZE = np.array((0.125, 0.082, 0.038))
VERDIGRIS = np.array((0.07, 0.105, 0.08))
MUD = np.array((0.05, 0.036, 0.024))


class Photo:
    def __init__(self, folder, asset, turned=False):
        path = Path(folder) / asset
        self.turned = turned
        self.colour = decoded(self.read(path, asset, "Color"))
        self.rough = self.read(path, asset, "Roughness")[..., 0]
        self.shade = self.read(path, asset, "AmbientOcclusion")[..., 0]
        self.high = self.read(path, asset, "Displacement")[..., 0]

    def read(self, path, asset, kind):
        with Image.open(path / f"{asset}_1k_{kind}.jpg") as picture:
            values = np.asarray(picture.convert("RGB").resize((SIDE, SIDE)), np.float64) / 255.0
        return values.transpose(1, 0, 2) if self.turned else values

    def cut(self, name, top, rows):
        return np.take(getattr(self, name), np.arange(top, top + rows), axis=0, mode="wrap")


def mixed(under, over, share):
    return under * (1 - share[..., None]) + over * share[..., None]


def field(rows, scale, seed, octaves=4):
    down, across = np.meshgrid(np.arange(rows), np.arange(SIDE), indexing="ij")
    turn = 2 * np.pi * across / SIDE
    round_the_strip = METRES_ROUND / (2 * np.pi)
    points = np.stack([np.cos(turn).ravel() * round_the_strip * scale[0], np.sin(turn).ravel() * round_the_strip * scale[0], down.ravel() * METRES_ROUND / SIDE * scale[1]], axis=1)
    return cloudy(points, (1, 1, 1), seed, octaves).reshape(rows, SIDE)


def rusted(photos, rows, seed):
    photo = photos["rust"]
    top = seed * 97
    tone = photo.cut("colour", top, rows)
    tone = tone / tone.mean(axis=(0, 1)) * RUST
    blotch, fine = field(rows, (9, 14), seed), field(rows, (70, 90), seed + 3)
    colour = mixed(tone, RUST_DARK * (0.6 + 0.8 * fine[..., None]), 0.75 * smooth(0.45, 0.7, blotch))
    high = 0.0012 * photo.cut("high", top, rows) + 0.0005 * fine
    return colour, np.clip(0.72 + 0.35 * (fine - 0.5), 0, 1), np.zeros((rows, SIDE)), high


def bared(rows, seed):
    fine, scratched = field(rows, (150, 150), seed, 2), field(rows, (16, 260), seed + 1, 3)
    return STEEL * (0.45 + 0.55 * fine + 0.65 * scratched)[..., None]


def edges_of(rows, wide):
    down = (np.arange(rows) + 0.5) / rows
    near = np.minimum(down, 1 - down) * rows
    return np.repeat((1 - smooth(0.0, wide, near))[:, None], SIDE, axis=1)


def bar(photos, rows, seed):
    colour, rough, metal, high = rusted(photos, rows, seed)
    rubbed = smooth(0.5, 0.68, field(rows, (5, 20), seed + 7)) * smooth(0.4, 0.6, field(rows, (60, 60), seed + 9))
    return mixed(colour, bared(rows, seed + 40) * 0.8, 0.6 * rubbed), rough * (1 - rubbed) + 0.45 * rubbed, 0.75 * rubbed, high


def plate(photos, rows, seed):
    colour, rough, metal, high = bar(photos, rows, seed)
    worn = edges_of(rows, 7) * smooth(0.3, 0.55, field(rows, (30, 30), seed + 11))
    return mixed(colour, bared(rows, seed + 41), 0.75 * worn), rough * (1 - worn) + 0.4 * worn, np.maximum(metal, 0.8 * worn), high


def painted(photos, rows, seed):
    under, rough_under, metal_under, high = plate(photos, rows, seed)
    photo = photos["paint"]
    grey = photo.cut("colour", seed * 131, rows).mean(axis=2)
    blotch, fine, grain = field(rows, (8, 12), seed + 1), field(rows, (45, 45), seed + 2), field(rows, (190, 190), seed + 3, 2)
    runs = field(rows, (40, 4), seed + 5, 3)
    wear = 0.62 * edges_of(rows, 15) + 0.75 * (blotch - 0.5) + 0.7 * (fine - 0.5) + 0.3 * (grain - 0.5) + 0.2
    gone = smooth(0.36, 0.4, wear)
    rim = smooth(0.27, 0.36, wear) * (1 - gone)
    tone = YELLOW * (0.55 + 0.45 * grey / grey.mean())[..., None] * (0.7 + 0.6 * blotch)[..., None]
    tone = mixed(tone, MUD, 0.55 * smooth(0.45, 0.7, runs))
    tone = mixed(tone, RUST_DARK * 1.4, 0.7 * rim)
    colour = mixed(tone, under, gone)
    return colour, (0.58 + 0.25 * (fine - 0.5)) * (1 - gone) + rough_under * gone, metal_under * gone, high * gone + 0.0011 * (1 - gone) + 0.00015 * fine


def bronze(photos, rows, seed):
    blotch, fine = field(rows, (7, 10), seed), field(rows, (60, 60), seed + 1)
    high = 0.0004 * fine
    green = smooth(0.52, 0.7, blotch) * smooth(0.35, 0.6, fine)
    dark = smooth(0.35, 0.65, field(rows, (14, 6), seed + 4))
    colour = mixed(np.broadcast_to(BRONZE, (rows, SIDE, 3)), np.array((0.05, 0.033, 0.018)), 0.72 * dark)
    colour = mixed(colour, VERDIGRIS, 0.5 * green)
    rubbed = edges_of(rows, 8)
    colour = mixed(colour, BRONZE * 1.5, 0.5 * rubbed)
    return colour, np.clip(0.52 + 0.2 * dark + 0.35 * green - 0.12 * rubbed + 0.2 * (fine - 0.5), 0, 1), np.clip(0.8 - 0.7 * green - 0.4 * dark, 0, 1), high


def rope(photos, rows, seed):
    down, across = np.meshgrid(np.arange(rows) / rows, np.arange(SIDE) / SIDE, indexing="ij")
    strand = (across * 48 + down * 3) % 1.0
    round_strand = np.sqrt(np.clip(1 - (2 * strand - 1) ** 2, 0, 1))
    fine = field(rows, (120, 120), seed)
    colour = np.array((0.05, 0.042, 0.034)) * (0.35 + 0.9 * round_strand * (0.6 + 0.7 * fine))[..., None]
    return colour, np.full((rows, SIDE), 0.7), 0.35 * round_strand, 0.004 * round_strand


def wood(photos, rows, seed):
    photo = photos["wood"]
    top = seed * 173
    tone = photo.cut("colour", top, rows)
    luma = tone.mean(axis=2, keepdims=True)
    calm = luma.mean() * (luma / luma.mean()) ** 0.8
    tone = (tone / np.maximum(luma, 1e-4) * calm) * np.array((0.6, 0.53, 0.45)) * (0.85 + 0.12 * (seed % 3))
    blotch, fine = field(rows, (6, 12), seed), field(rows, (30, 90), seed + 1)
    coal = np.clip(0.35 + 0.8 * (blotch - 0.4) + 0.5 * edges_of(rows, 16) * smooth(0.3, 0.6, fine), 0, 0.85)
    colour = mixed(tone, COAL * 1.3, coal)
    broken = edges_of(rows, 6) * smooth(0.45, 0.6, field(rows, (24, 24), seed + 5))
    colour = mixed(colour, tone * 1.25, 0.6 * broken)
    return colour, np.clip(photo.cut("rough", top, rows) * 0.25 + 0.7, 0, 1), np.zeros((rows, SIDE)), 0.004 * photo.cut("high", top, rows) - 0.002 * edges_of(rows, 5)


def banded_wood(photos, rows, seed):
    colour, rough, metal, high = wood(photos, rows, seed)
    down = (np.arange(rows) + 0.5)[:, None]
    for bolt in range(8):
        middle = (bolt + 0.5) * SIDE / 8
        across = np.arange(SIDE)[None, :]
        beside = np.abs(across - middle)
        weep = np.exp(-((beside / 26) ** 2)) * smooth(0.35, 0.6, field(rows, (50, 5), seed + 20 + bolt))
        colour = mixed(colour, RUST * 0.7, 0.42 * weep)
    return colour, rough, metal, high


def end_grain(photos, rows, seed):
    down, across = np.meshgrid(np.arange(rows) / rows - 0.4, (np.arange(SIDE) % 256) / 256 - 0.5, indexing="ij")
    away = np.hypot(down * rows / 256, across)
    fine = field(rows, (90, 90), seed)
    rings = 0.5 + 0.5 * np.sin(away * 150 + 26 * field(rows, (9, 9), seed + 1))
    colour = np.array((0.075, 0.055, 0.038)) * (0.55 + 0.2 * rings + 0.55 * fine)[..., None]
    split = smooth(0.62, 0.7, field(rows, (12, 80), seed + 3))
    colour = mixed(colour, COAL, np.clip(0.45 + 0.5 * split, 0, 0.95))
    return colour, np.full((rows, SIDE), 0.93), np.zeros((rows, SIDE)), 0.0008 * rings - 0.003 * split


def wheel_face(photos, rows, seed):
    colour, rough, metal, high = rusted(photos, rows, seed)
    down, across = np.meshgrid((np.arange(rows) + 0.5) / rows * 2 - 1, ((np.arange(SIDE) % rows) + 0.5) / rows * 2 - 1, indexing="ij")
    away = np.hypot(down, across)
    rubbed = smooth(0.8, 0.84, away) * smooth(0.3, 0.55, field(rows, (30, 30), seed + 1))
    greasy = 1 - smooth(0.2, 0.42, away + 0.1 * (field(rows, (20, 20), seed + 2) - 0.5))
    colour = mixed(colour, bared(rows, seed + 42), 0.75 * rubbed)
    colour = mixed(colour, COAL, 0.8 * greasy)
    return colour, np.clip(rough - 0.32 * rubbed - 0.2 * greasy, 0.2, 1), 0.8 * rubbed, high


def tread(photos, rows, seed):
    colour, rough, metal, high = rusted(photos, rows, seed)
    bright = smooth(0.3, 0.6, field(rows, (12, 60), seed + 1)) * (1 - edges_of(rows, 6) * 0.6)
    return mixed(colour, bared(rows, seed + 43) * 1.2, 0.7 * bright), rough - 0.35 * bright, 0.85 * bright, high * 0.5


KINDS = {"bar": bar, "plate": plate, "painted": painted, "bronze": bronze, "rope": rope, "wood": wood, "banded_wood": banded_wood, "end_grain": end_grain, "wheel_face": wheel_face, "tread": tread}


def sheet(name, photos, out, quality):
    colour, surface, high = np.zeros((SIDE, SIDE, 3)), np.zeros((SIDE, SIDE, 3)), np.zeros((SIDE, SIDE))
    normal = np.zeros((SIDE, SIDE, 3))
    top = 0
    step = METRES_ROUND / SIDE
    for index, (_, kind, rows) in enumerate(SHEETS[name]):
        tone, rough, metal, rise = KINDS[kind](photos, rows, index + 3)
        part = slice(top, top + rows)
        colour[part] = encoded(tone)
        surface[part] = np.stack([np.ones_like(rough), np.clip(rough, 0.05, 1), np.clip(metal, 0, 1)], axis=-1)
        padded = np.pad(rise, ((2, 2), (0, 0)), mode="edge")
        normal[part] = relief(padded, step, step)[2:-2]
        high[part] = rise
        print(name, kind, "colour", np.round(tone.mean(axis=(0, 1)), 3))
        top += rows
    write(out / "textures" / f"{name}.jpg", colour, quality)
    write(out / "textures" / f"{name}_surface.jpg", surface, quality)
    write(out / "normals" / f"{name}.jpg", normal, quality)
    material(out / "materials" / f"{name}.material.json", name)


def main():
    parser = argparse.ArgumentParser(description="Paint the two sheets of strips that the cage, the bell and the wagon are dressed with: each row one kind of iron, bronze, rope or wood, worn at its edges.")
    parser.add_argument("out")
    parser.add_argument("--textures", required=True)
    parser.add_argument("--rust", required=True)
    parser.add_argument("--quality", type=int, default=88)
    args = parser.parse_args()
    photos = {"rust": Photo(args.rust, "rust_coarse_01"), "paint": Photo(args.textures, "green_metal_rust"), "wood": Photo(args.textures, "rough_wood", turned=True)}
    for name in SHEETS:
        sheet(name, photos, Path(args.out), args.quality)


if __name__ == "__main__":
    main()
