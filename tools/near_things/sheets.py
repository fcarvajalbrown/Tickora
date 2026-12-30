import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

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
ENAMEL = np.array((0.021, 0.026, 0.02))
ASH = np.array((0.04, 0.034, 0.027))
RUBBER = np.array((0.013, 0.012, 0.0115))
SOOT = np.array((0.006, 0.0055, 0.005))
SCALE = np.array((0.022, 0.019, 0.018))
RAW_WOOD = np.array((0.125, 0.09, 0.056))
OIL = np.array((0.011, 0.009, 0.007))
LEATHER = np.array((0.052, 0.031, 0.018))
COPPER = np.array((0.15, 0.07, 0.036))
CREAM = np.array((0.27, 0.215, 0.125))
DIAL_INK = np.array((0.012, 0.011, 0.01))
DIAL_RED = np.array((0.17, 0.022, 0.014))
DIAL_ENDS = (-60.0, 60.0)
DIAL_LOW = -26.7
JOINTS_A_METRE = 5
FACE = 256
FINER = 4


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


def black_bar(photos, rows, seed):
    colour, rough, _, high = rusted(photos, rows, seed)
    fine, flaked = field(rows, (55, 70), seed + 7), field(rows, (7, 16), seed + 9)
    kept = smooth(0.4, 0.5, 0.65 * flaked + 0.35 * fine)
    rubbed = kept * smooth(0.62, 0.72, field(rows, (12, 120), seed + 12))
    colour = mixed(colour * 0.8, SCALE * (0.6 + 0.8 * fine)[..., None], 0.92 * kept)
    colour = mixed(colour, bared(rows, seed + 47) * 0.7, 0.5 * rubbed)
    return colour, rough * (1 - kept) + 0.55 * kept, 0.5 * rubbed, high + 0.0006 * kept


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


def jointed(photos, rows, seed):
    colour, rough, metal, high = painted(photos, rows, seed)
    under, rough_under, metal_under, high_under = plate(photos, rows, seed + 2)
    down, across = np.meshgrid((np.arange(rows) + 0.5) / rows - 0.5, (np.arange(SIDE) + 0.5) / SIDE, indexing="ij")
    aside = (across * JOINTS_A_METRE + 0.5) % 1.0 - 0.5
    joint = np.floor(across * JOINTS_A_METRE + 0.5) % JOINTS_A_METRE
    strong = 0.72 + 0.28 * np.sin(2.4 * joint + 0.7)
    fine, grain, runs = field(rows, (45, 45), seed + 31), field(rows, (190, 190), seed + 32, 2), field(rows, (44, 3), seed + 33, 3)
    ragged = 0.7 * (fine - 0.5) + 0.35 * (grain - 0.5)
    away = np.hypot(aside / 0.2, down / 0.5) / strong + 1.3 * ragged
    bare = 1 - smooth(0.68, 0.78, away)
    stained = 1 - smooth(0.75, 1.75, away)
    below = smooth(-0.05, 0.3, down) * (1 - smooth(0.12, 0.3, np.abs(aside))) * smooth(0.36, 0.58, runs)
    colour = mixed(colour, COAL * 1.4, 0.5 * smooth(0.36, 0.7, 0.6 * field(rows, (9, 9), seed + 34) + 0.4 * fine))
    colour = mixed(colour, RUST * 0.8, np.clip(0.62 * stained + 0.55 * below * strong, 0, 0.85))
    colour = mixed(colour, under * (0.65 + 0.5 * grain)[..., None], bare)
    return colour, rough * (1 - bare) + np.maximum(rough_under, 0.6) * bare, metal * (1 - bare) + 0.5 * metal_under * bare, high * (1 - bare) + high_under * bare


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
    settled = edges_of(rows, 0.3 * rows) * smooth(0.34, 0.62, 0.55 * field(rows, (5, 16), seed + 6) + 0.45 * fine)
    rubbed_in = smooth(0.52, 0.74, 0.6 * field(rows, (4, 9), seed + 7) + 0.4 * field(rows, (26, 110), seed + 8))
    colour = mixed(colour, COAL, np.clip(0.95 * settled + 0.75 * rubbed_in, 0, 0.9))
    broken = edges_of(rows, 9) * smooth(0.5, 0.58, 0.7 * field(rows, (18, 24), seed + 5) + 0.3 * fine)
    colour = mixed(colour, tone * 1.7, 0.8 * broken)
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
    rings = 0.5 + 0.5 * np.sin(away * 210 + 34 * field(rows, (9, 9), seed + 1))
    sawn = field(rows, (260, 20), seed + 5, 2)
    around = np.arctan2(down * rows / 256, across)
    split = smooth(0.8, 0.95, np.sin(around * 7 + 9 * field(rows, (7, 7), seed + 3))) * smooth(0.05, 0.16, away)
    colour = np.array((0.052, 0.041, 0.031)) * (0.5 + 0.12 * rings + 0.4 * fine + 0.4 * sawn)[..., None]
    colour = mixed(colour, COAL, np.clip(0.4 + 0.35 * smooth(0.4, 0.65, field(rows, (16, 16), seed + 7)) + 0.55 * split, 0, 0.95))
    return colour, np.full((rows, SIDE), 0.94), np.zeros((rows, SIDE)), 0.0003 * rings + 0.0008 * sawn - 0.003 * split


def raw_wood(photos, rows, seed):
    fibre, coarse, dirt = field(rows, (300, 14), seed, 2), field(rows, (90, 8), seed + 1, 2), field(rows, (12, 30), seed + 2)
    threads = 0.55 * fibre + 0.45 * coarse
    colour = RAW_WOOD * (0.3 + 1.1 * threads)[..., None]
    colour = mixed(colour, COAL * 1.2, np.clip(0.7 * smooth(0.5, 0.3, threads) + 0.5 * smooth(0.45, 0.7, dirt), 0, 0.9))
    return colour, np.full((rows, SIDE), 0.95), np.zeros((rows, SIDE)), 0.003 * threads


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


def cast(photos, rows, seed):
    under, rough_under, _, high = rusted(photos, rows, seed)
    grey = photos["paint"].cut("colour", seed * 131, rows).mean(axis=2)
    blotch, fine, grain = field(rows, (7, 7), seed + 1), field(rows, (42, 42), seed + 2), field(rows, (210, 210), seed + 3, 2)
    runs, soaked, dusty = field(rows, (34, 4), seed + 5, 3), field(rows, (6, 5), seed + 6), field(rows, (11, 11), seed + 7)
    wear = 0.75 * (blotch - 0.5) + 0.7 * (fine - 0.5) + 0.35 * (grain - 0.5) + 0.2
    gone = smooth(0.42, 0.46, wear)
    rim = smooth(0.34, 0.42, wear) * (1 - gone)
    tone = ENAMEL * (0.55 + 0.45 * grey / grey.mean())[..., None] * (0.7 + 0.6 * blotch)[..., None]
    tone = mixed(tone, RUST * 0.8, 0.4 * smooth(0.56, 0.74, runs))
    tone = mixed(tone, RUST_DARK * 1.4, 0.6 * rim)
    colour = mixed(tone, under, gone)
    down = np.repeat(((np.arange(rows) + 0.5) / rows)[:, None], SIDE, axis=1)
    low, settled = (smooth(0.62, 0.85, down), 1 - smooth(0.12, 0.34, down)) if rows > 256 else (np.zeros_like(down), np.zeros_like(down))
    soot = np.clip(0.75 * smooth(0.38, 0.68, 0.7 * dusty + 0.3 * fine), 0, 1) * (1 - settled)
    colour = mixed(colour, SOOT, soot)
    streak = smooth(0.5, 0.6, runs) * smooth(0.36, 0.6, soaked)
    oil = np.clip(np.maximum(smooth(0.54, 0.7, 0.75 * soaked + 0.25 * runs), 0.9 * streak) + low * smooth(0.28, 0.5, 0.6 * soaked + 0.4 * fine), 0, 1) * (1 - 0.8 * settled)
    colour = mixed(colour, OIL, 0.85 * oil)
    stuck = 0.45 * oil * smooth(0.5, 0.72, 0.5 * grain + 0.5 * fine)
    ash = np.clip(settled * (0.35 + 0.6 * smooth(0.3, 0.6, 0.6 * blotch + 0.4 * fine)) + stuck, 0, 0.9)
    colour = mixed(colour, ASH * (0.7 + 0.6 * grain)[..., None], ash)
    rough = (0.62 + 0.3 * (fine - 0.5)) * (1 - gone) + rough_under * gone
    rough = rough * (1 - soot) + 0.92 * soot
    rough = rough * (1 - oil) + 0.34 * oil
    return colour, np.clip(rough * (1 - ash) + 0.95 * ash, 0, 1), np.zeros((rows, SIDE)), high * gone + 0.0010 * (1 - gone) + 0.0003 * grain + 0.0005 * ash


def worn_edge(photos, rows, seed):
    colour, rough, metal, high = cast(photos, rows, seed)
    rubbed = smooth(0.44, 0.58, 0.6 * field(rows, (14, 30), seed + 21) + 0.4 * field(rows, (80, 80), seed + 22))
    return mixed(colour, bared(rows, seed + 44) * 0.55, 0.75 * rubbed), rough * (1 - rubbed) + 0.4 * rubbed, 0.4 * rubbed, high * (1 - 0.6 * rubbed)


def oily(photos, rows, seed):
    fine, soaked = field(rows, (60, 60), seed), field(rows, (8, 12), seed + 1)
    rust = smooth(0.52, 0.68, field(rows, (18, 18), seed + 2))
    oil = smooth(0.4, 0.65, soaked)
    colour = mixed(bared(rows, seed + 45) * 0.6, RUST * 0.8, 0.7 * rust)
    colour = mixed(colour, OIL, 0.65 * oil)
    return colour, np.clip(0.55 + 0.25 * (fine - 0.5) + 0.2 * rust - 0.2 * oil, 0, 1), np.clip(0.7 - 0.6 * rust - 0.3 * oil, 0, 1), 0.0004 * fine


def bright(photos, rows, seed):
    fine = field(rows, (30, 200), seed)
    rust = smooth(0.56, 0.7, field(rows, (20, 40), seed + 1))
    colour = mixed(bared(rows, seed + 46) * 1.7, RUST, 0.7 * rust)
    return colour, np.clip(0.34 + 0.2 * (fine - 0.5) + 0.35 * rust, 0, 1), np.clip(0.4 - 0.4 * rust, 0, 1), 0.0002 * fine


def rubber(photos, rows, seed):
    down, across = np.meshgrid(np.arange(rows) / rows, np.arange(SIDE) / SIDE, indexing="ij")
    fine, blotch = field(rows, (80, 80), seed), field(rows, (12, 12), seed + 1)
    wound = 0.5 + 0.5 * np.cos(2 * np.pi * (across * 90 + down * 2))
    dust = np.clip((1 - np.abs(2 * down - 1)) * smooth(0.35, 0.65, 0.6 * blotch + 0.4 * fine), 0, 1)
    colour = mixed(RUBBER * (0.5 + 0.6 * wound + 0.5 * fine)[..., None], ASH, 0.55 * dust)
    return colour, np.clip(0.7 - 0.15 * wound + 0.2 * dust, 0, 1), np.zeros((rows, SIDE)), 0.0012 * wound


def leather(photos, rows, seed):
    fine, crossed, blotch = field(rows, (90, 90), seed), field(rows, (150, 8), seed + 1, 3), field(rows, (6, 10), seed + 2)
    cracks = smooth(0.62, 0.72, crossed)
    colour = LEATHER * (0.6 + 0.8 * blotch)[..., None] * (0.8 + 0.4 * fine)[..., None]
    colour = mixed(colour, COAL, np.clip(0.55 * cracks + 0.4 * edges_of(rows, 6), 0, 0.9))
    return colour, np.clip(0.62 + 0.2 * (fine - 0.5), 0, 1), np.zeros((rows, SIDE)), 0.0004 * fine - 0.0007 * cracks


def copper(photos, rows, seed):
    fine, blotch = field(rows, (50, 50), seed), field(rows, (12, 9), seed + 1)
    green = smooth(0.56, 0.72, blotch)
    colour = mixed(COPPER * (0.35 + 0.7 * fine)[..., None], VERDIGRIS * 0.7, 0.5 * green)
    return colour, np.clip(0.46 + 0.35 * green, 0, 1), np.clip(0.8 - 0.7 * green, 0, 1), 0.0002 * fine


def dial_marks():
    size = FACE * FINER
    half = size / 2
    ink, red = Image.new("L", (size, size), 0), Image.new("L", (size, size), 0)
    pen, brush = ImageDraw.Draw(ink), ImageDraw.Draw(red)

    def at(degrees, reach):
        turn = np.radians(degrees)
        return half + half * reach * np.sin(turn), half - half * reach * np.cos(turn)

    for step in range(25):
        degrees = DIAL_ENDS[0] + (DIAL_ENDS[1] - DIAL_ENDS[0]) * step / 24
        inner, wide = (0.62, 15) if step % 12 == 0 else (0.67, 10) if step % 4 == 0 else (0.75, 5)
        pen.line([at(degrees, inner), at(degrees, 0.83)], fill=255, width=wide)
    ring = [half * (1 - 0.86), half * (1 - 0.86), half * (1 + 0.86), half * (1 + 0.86)]
    pen.arc(ring, DIAL_ENDS[0] - 90, DIAL_ENDS[1] - 90, fill=255, width=8)
    brush.arc(ring, DIAL_ENDS[0] - 90, DIAL_LOW - 90, fill=255, width=34)
    letters = ImageFont.load_default(size=92)
    for degrees, text in ((DIAL_ENDS[0], "0"), (0.0, "1/2"), (DIAL_ENDS[1], "1")):
        pen.text(at(degrees, 0.46), text, font=letters, fill=255, anchor="mm")
    return [np.asarray(mark.resize((FACE, FACE), Image.Resampling.LANCZOS), np.float64) / 255.0 for mark in (ink, red)]


def dial(away, down, fine, blotch):
    ink, red = dial_marks()
    aged = np.clip(0.75 * smooth(0.55, 1.0, away) + 0.6 * smooth(0.5, 0.75, blotch), 0, 0.85)
    colour = mixed(CREAM * (0.8 + 0.35 * fine)[..., None], CREAM * np.array((0.42, 0.33, 0.22)), aged)
    colour = mixed(colour, DIAL_RED, 0.85 * red)
    colour = mixed(colour, DIAL_INK, 0.92 * ink)
    dust = smooth(0.35, 0.9, down) * smooth(0.35, 0.6, fine)
    colour = mixed(colour, COAL * 2, 0.4 * dust)
    return colour, 0.13 + 0.45 * dust, np.zeros_like(away), np.zeros_like(away)


def dynamo_end(away, around, colour, rough, high):
    part = np.abs((around * 8) % 1.0 - 0.5)
    slot = (1 - smooth(0.24, 0.28, part)) * smooth(0.42, 0.46, away) * (1 - smooth(0.8, 0.84, away))
    lip = (1 - smooth(0.31, 0.35, part)) * smooth(0.37, 0.41, away) * (1 - smooth(0.85, 0.89, away)) * (1 - slot)
    colour = mixed(mixed(colour, STEEL * 0.6, 0.45 * lip), COAL * 0.3, 0.97 * slot)
    return colour, np.clip(rough + 0.4 * slot, 0, 1), np.zeros_like(away), high + 0.0012 * lip - 0.003 * slot


def plate_face(across, down, fine, seed):
    colour = BRONZE * (0.45 + 0.6 * fine)[..., None]
    border = (np.abs(np.abs(across) - 0.93) < 0.018) & (np.abs(down) < 0.55) | (np.abs(np.abs(down) - 0.53) < 0.018) & (np.abs(across) < 0.95)
    worn = smooth(0.42, 0.55, field(FACE, (260, 40), seed + 31, 2)[:, :FACE])
    rows = sum(((np.abs(down - row) < tall) & (np.abs(across) < wide)).astype(float) for row, tall, wide in ((-0.32, 0.075, 0.7), (-0.06, 0.035, 0.78), (0.1, 0.035, 0.78), (0.28, 0.05, 0.5)))
    raised = np.clip(border + rows * worn, 0, 1)
    colour = mixed(mixed(colour, OIL, 0.6 * (1 - raised)), BRONZE * 1.3, 0.6 * raised)
    return colour, 0.5 - 0.1 * raised, np.full_like(across, 0.7), 0.0006 * raised


def pulley_face(away, fine, blotch, seed):
    rings = 0.5 + 0.5 * np.sin(away * 95)
    rust = smooth(0.48, 0.66, blotch)
    hub = 1 - smooth(0.32, 0.35, away)
    colour = mixed(STEEL * (0.45 + 0.35 * rings + 0.4 * fine)[..., None], RUST * 0.8, 0.7 * rust)
    colour = mixed(colour, OIL, 0.6 * hub + 0.35 * smooth(0.85, 1.0, away))
    return colour, 0.45 + 0.3 * rust - 0.1 * hub, 0.75 - 0.6 * rust, 0.0002 * rings + 0.002 * hub


def faces(photos, rows, seed):
    colour, rough, metal, high = cast(photos, rows, seed)
    down, across = np.meshgrid((np.arange(FACE) + 0.5) / FACE * 2 - 1, (np.arange(FACE) + 0.5) / FACE * 2 - 1, indexing="ij")
    away, around = np.hypot(down, across), np.arctan2(across, -down) / (2 * np.pi)
    fine, blotch = field(rows, (90, 90), seed + 11), field(rows, (14, 14), seed + 12)
    cells = [slice(FACE * cell, FACE * (cell + 1)) for cell in range(4)]
    parts = (
        dial(away, down, fine[:, cells[0]], blotch[:, cells[0]]),
        dynamo_end(away, around, colour[:, cells[1]], rough[:, cells[1]], high[:, cells[1]]),
        plate_face(across, down, fine[:, cells[2]], seed),
        pulley_face(away, fine[:, cells[3]], blotch[:, cells[3]], seed),
    )
    for cell, part in zip(cells, parts):
        colour[:, cell], rough[:, cell], metal[:, cell], high[:, cell] = part
    return colour, rough, metal, high


KINDS = {"bar": bar, "black_bar": black_bar, "raw_wood": raw_wood, "plate": plate, "painted": painted, "jointed": jointed, "bronze": bronze, "rope": rope, "wood": wood, "banded_wood": banded_wood, "end_grain": end_grain, "wheel_face": wheel_face, "tread": tread, "cast": cast, "worn_edge": worn_edge, "oily": oily, "bright": bright, "leather": leather, "rubber": rubber, "copper": copper, "faces": faces}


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
    parser = argparse.ArgumentParser(description="Paint the sheets of strips that the cage, the bell, the wagon and the generator are dressed with: each row one kind of iron, bronze, rope, wood, enamel or leather, worn at its edges, and one row with the dial, the end of the dynamo, a plate and a pulley.")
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
