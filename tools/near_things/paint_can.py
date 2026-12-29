import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "hand"))

from paint import COAL, blurred, cloudy, decoded, encoded, material, smooth, spread, write

NAME = "near_can"
RUST = np.array((0.105, 0.042, 0.017))
RUST_DARK = np.array((0.034, 0.016, 0.009))
STEEL = np.array((0.2, 0.19, 0.175))
MUD = np.array((0.05, 0.036, 0.024))
FADED = np.array((0.17, 0.05, 0.032))
DULL = np.array((0.07, 0.029, 0.021))


def picture(path, size):
    return np.asarray(Image.open(path).convert("RGB").resize((size, size), Image.LANCZOS), np.float64) / 255.0


def laid(under, over, share):
    return under * (1 - share[:, None]) + over * share[:, None]


def can(made, model, out, quality):
    place = np.load(made / "can_position.npy").astype(np.float64)
    facing = np.load(made / "can_normal.npy").astype(np.float64)
    size = place.shape[0]
    empty = np.abs(place).sum(axis=2) == 0.0
    inside = ~empty
    points, normals = place[inside], facing[inside]
    folder = Path(model) / "textures"
    photo = decoded(picture(next(folder.glob("*_diff_*.jpg")), size))
    crisp = np.clip(photo + 0.9 * (photo - blurred(photo, 2)), 0.0, 1.0)[inside]
    kind = picture(next(folder.glob("*_arm_*.jpg")), size)[inside]
    bumps = picture(next(folder.glob("*_nor_gl_*.jpg")), size)
    x, y, z = points.T
    red = np.clip((crisp[:, 0] - 2.2 * crisp[:, 2]) / 0.2, 0.0, 1.0)
    light = crisp.mean(axis=1) / crisp.mean()
    blotch = cloudy(points, (22, 22, 22), 3)
    fine = cloudy(points, (170, 170, 170), 5)
    grain = cloudy(points, (620, 620, 620), 11, 2)
    runs = cloudy(points, (110, 110, 9), 9, 3)
    edge = smooth(0.12, 0.34, 1.0 - np.abs(normals).max(axis=1))
    handle = smooth(0.415, 0.432, z) * smooth(-0.11, -0.09, x) * (1 - smooth(0.12, 0.14, x))
    held = handle * (1 - smooth(0.02, 0.028, np.abs(y + 0.003))) * smooth(-0.2, 0.5, normals[:, 2])
    foot = 1 - smooth(0.0, 0.075, z + 0.05 * (blotch - 0.5))
    low = 1 - smooth(0.05, 0.27, z + 0.14 * (blotch - 0.5))
    paint = crisp * 0.54
    paint = laid(paint, FADED * np.clip(light, 0.4, 1.8)[:, None], 0.35 + 0.35 * smooth(0.45, 0.7, blotch))
    paint = laid(paint, DULL * np.clip(light, 0.4, 1.6)[:, None], 0.7 * low)
    wear = np.clip(edge * 0.55 + held * 0.75 + foot * 0.3 + 0.55 * (fine - 0.5) + 0.35 * (blotch - 0.5) + 0.25 * (grain - 0.5), 0.0, 1.0)
    chipped = smooth(0.36, 0.41, wear)
    rim = smooth(0.29, 0.36, wear) * (1 - chipped)
    bare = smooth(0.5, 0.62, wear) * np.clip(edge * 0.6 + held, 0.0, 1.0)
    rusty = np.clip(1 - red, 0.0, 1.0) * 0.6
    under = laid(np.broadcast_to(RUST_DARK, paint.shape), RUST, smooth(0.35, 0.7, 0.6 * fine + 0.4 * grain))
    colour = laid(paint, under, np.clip(rusty * smooth(0.4, 0.6, fine), 0.0, 1.0))
    colour = laid(colour, RUST_DARK, 0.6 * rim)
    colour = laid(colour, under, chipped)
    colour = laid(colour, STEEL * (0.7 + 0.6 * grain)[:, None], bare * 0.85)
    weep = smooth(0.52, 0.72, runs) * smooth(0.02, 0.2, z) * (1 - smooth(0.33, 0.4, z)) * (np.abs(normals[:, 2]) < 0.5) * 0.5
    colour = laid(colour, RUST_DARK * 1.6, weep)
    grime = np.clip(foot * 0.85 + low * (0.12 + 0.4 * smooth(0.45, 0.65, fine)) + handle * (1 - bare) * 0.55 * smooth(0.35, 0.65, blotch) + 0.5 * smooth(0.3, 0.9, normals[:, 2]) * smooth(0.35, 0.7, blotch) * (1 - bare) + (1 - kind[:, 0]) * 0.8, 0.0, 0.92)
    colour = laid(colour, laid(np.broadcast_to(MUD, paint.shape), COAL, smooth(0.35, 0.65, blotch)), grime)
    rough = np.clip(0.52 + 0.3 * (fine - 0.5) + 0.35 * chipped + 0.25 * weep, 0.0, 1.0)
    rough = np.where(bare > 0, rough * (1 - bare) + 0.38 * bare, rough) * (1 - grime) + 0.93 * grime
    metal = np.clip(bare * 0.9 * (1 - grime), 0.0, 1.0)
    shown, surface = np.zeros((size, size, 3)), np.zeros((size, size, 3))
    shown[inside] = encoded(colour)
    surface[inside] = np.stack([kind[:, 0], rough, metal], axis=1)
    height = np.zeros((size, size))
    height[inside] = 0.35 * (grain - 0.5) + 0.8 * (fine - 0.5) * chipped - 1.1 * chipped
    slope = np.stack([np.roll(height, 1, 1) - np.roll(height, -1, 1), np.roll(height, -1, 0) - np.roll(height, 1, 0)], axis=-1) * 0.16
    slope[empty | np.roll(empty, 1, 0) | np.roll(empty, -1, 0) | np.roll(empty, 1, 1) | np.roll(empty, -1, 1)] = 0.0
    told = bumps * 2.0 - 1.0
    told[..., :2] += slope
    told /= np.linalg.norm(told, axis=-1, keepdims=True)
    write(out / "textures" / f"{NAME}.jpg", spread(shown, empty), quality)
    write(out / "textures" / f"{NAME}_surface.jpg", spread(surface, empty), quality)
    write(out / "normals" / f"{NAME}.jpg", told * 0.5 + 0.5, quality)
    material(out / "materials" / f"{NAME}.material.json", NAME)
    print("can: colour", np.round(colour.mean(axis=0), 4), "chipped", round(float(chipped.mean()), 3), "bare", round(float(bare.mean()), 3), "grime", round(float(grime.mean()), 3))


def main():
    parser = argparse.ArgumentParser(description="Paint the fuel can over Poly Haven's pictures: faded red worn to rust and steel where hands and edges rub, mud at the foot, coal where it settles.")
    parser.add_argument("made")
    parser.add_argument("out")
    parser.add_argument("--model", required=True)
    parser.add_argument("--quality", type=int, default=90)
    args = parser.parse_args()
    can(Path(args.made), args.model, Path(args.out), args.quality)


if __name__ == "__main__":
    main()
