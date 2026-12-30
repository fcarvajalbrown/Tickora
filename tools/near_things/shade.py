import argparse
import math
import sys
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("scan_import", "hand"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
from paint import COAL, cloudy, encoded, material, relief, smooth, write

NAME = "near_shade"
SIDES = 48
OUTSIDE_CM = ((2.6, -0.8), (3.4, -6.0), (7.9, -11.2), (16.7, -17.5), (17.45, -17.75), (17.95, -18.35), (17.95, -19.0), (17.45, -19.55), (16.8, -19.6), (16.25, -19.2), (16.05, -18.75), (15.3, -18.7))
LINING_CM = ((15.3, -18.7), (13.4, -17.2), (10.2, -14.7), (6.5, -11.6), (4.5, -9.1), (2.3, -6.3), (1.9, -1.6))
LINING_LIGHT = (0.4, 0.55, 0.78, 1.0, 0.86, 0.5, 0.3)
WIDE, HIGH = 1024, 512
HALF = HIGH // 2
MARGIN = 3
GIRTH_M = 2.0 * math.pi * 0.17
WHITE = np.array((0.56, 0.5, 0.4))
GREEN = np.array((0.02, 0.027, 0.022))
GROUND_COAT = np.array((0.02, 0.021, 0.026))
STEEL = np.array((0.05, 0.043, 0.038))
RUST = np.array((0.062, 0.027, 0.013))
SOOT = np.array((0.02, 0.016, 0.012))
DUST = np.array((0.07, 0.06, 0.047))
SEED = 1907


def down_the_profile(profile):
    points = np.array(profile)
    steps = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    return steps / steps[-1], steps[-1] / 100.0


def turned(profile, half, light=None):
    points, (steps, _) = np.array(profile) / 100.0, down_the_profile(profile)
    ahead = np.gradient(points, axis=0)
    ahead[1:-1] = points[2:] - points[:-2]
    facing = glb.unit(np.stack([-ahead[:, 1], ahead[:, 0]], axis=-1))
    around = np.arange(SIDES + 1) / SIDES
    c, s = np.cos(2.0 * math.pi * around), np.sin(2.0 * math.pi * around)
    top, low = (half * HALF + MARGIN) / HIGH, ((half + 1) * HALF - MARGIN) / HIGH
    light = np.ones(len(points)) if light is None else np.array(light)
    rows = []
    for (out, high), (away, up), step, tone in zip(points, facing, steps, light):
        ones = np.ones(SIDES + 1)
        rows.append(np.stack([out * c, high * ones, out * s, away * c, up * ones, away * s, around, (top + (low - top) * step) * ones, tone * ones, tone * ones, tone * ones, ones], axis=-1))
    grid = np.stack(rows)
    p, q, r, t = grid[:-1, :-1], grid[:-1, 1:], grid[1:, 1:], grid[1:, :-1]
    faces = np.concatenate([np.stack([p, q, r], axis=2).reshape(-1, 3, 12), np.stack([p, r, t], axis=2).reshape(-1, 3, 12)])
    winding = np.cross(faces[:, 1, :3] - faces[:, 0, :3], faces[:, 2, :3] - faces[:, 0, :3])
    return faces if (winding * faces[:, 0, 3:6]).sum() > 0.0 else faces[:, ::-1]


def outside():
    points = np.array(OUTSIDE_CM)
    corners = turned(OUTSIDE_CM, 0)
    outwards = corners[np.isclose(corners[:, 0, 1], points[1, 1] / 100.0)]
    return corners if (outwards[:, 0, 3] * outwards[:, 0, 0] + outwards[:, 0, 5] * outwards[:, 0, 2]).mean() > 0.0 else flipped(corners)


def flipped(corners):
    turned_round = corners[:, ::-1].copy()
    turned_round[..., 3:6] *= -1.0
    return turned_round


def lining():
    corners = turned(LINING_CM, 1, LINING_LIGHT)
    inwards = (corners[..., 3] * corners[..., 0] + corners[..., 5] * corners[..., 2]).mean() < 0.0
    return corners if inwards else flipped(corners)


def field(scale, seed, octaves=4, long_m=0.3):
    down, across = np.meshgrid(np.arange(HALF) / HALF * long_m, 2.0 * np.pi * np.arange(WIDE) / WIDE, indexing="ij")
    girth = GIRTH_M / (2.0 * np.pi)
    points = np.stack([np.cos(across).ravel() * girth * scale[0], np.sin(across).ravel() * girth * scale[0], down.ravel() * scale[1]], axis=1)
    return cloudy(points, (1, 1, 1), SEED + seed, octaves).reshape(HALF, WIDE)


def chips(rng, places, seed):
    ragged = field((160, 160), seed, 3)
    down, across = np.meshgrid(np.arange(HALF), np.arange(WIDE), indexing="ij")
    gone, rim, bled = np.zeros((HALF, WIDE)), np.zeros((HALF, WIDE)), np.zeros((HALF, WIDE))
    for column, row, size in places:
        aside = (across - column + WIDE / 2) % WIDE - WIDE / 2
        below = down - row
        lean, long = rng.uniform(-0.6, 0.6), rng.uniform(1.0, 1.9)
        away = np.hypot(aside + lean * below, below * long) / size + 1.1 * (ragged - 0.5)
        gone = np.maximum(gone, 1.0 - smooth(0.88, 1.0, away))
        rim = np.maximum(rim, (1.0 - smooth(1.12, 1.32, away)))
        run = np.exp(-((aside / (0.7 * size + 1.0)) ** 2)) * np.where(below > 0, np.exp(-np.maximum(below, 0) / (4.0 * size)), 0.0)
        bled = np.maximum(bled, np.maximum(run, 1.0 - smooth(1.0, 2.2, away)) * rng.uniform(0.5, 1.0))
    return gone, rim * (1.0 - gone), bled


def laid(under, over, share):
    return under * (1.0 - share[..., None]) + over * share[..., None]


def painted(enamel, rng, places, seed, dirty, shine):
    fine, blotch = field((95, 95), seed, 3), field((13, 13), seed + 1)
    gone, rim, bled = chips(rng, places, seed + 2)
    colour = enamel * (0.82 + 0.2 * blotch + 0.16 * fine)[..., None]
    colour = laid(colour, RUST * 0.9, 0.62 * bled * smooth(0.25, 0.6, fine))
    colour = laid(colour, GROUND_COAT, 0.9 * rim)
    rust = smooth(0.36, 0.56, fine)
    colour = laid(colour, laid(np.broadcast_to(STEEL, colour.shape), RUST * (0.5 + fine)[..., None], rust), gone)
    for tone, share in dirty:
        colour = laid(colour, tone, np.clip(share, 0.0, 0.95))
    covered = np.clip(sum(share for _, share in dirty), 0.0, 1.0)
    rough = shine + (0.88 - shine) * np.maximum(covered, np.maximum(gone, 0.6 * bled))
    high = 0.0007 * (1.0 - gone) - 0.0002 * rim + 0.00025 * fine * gone + 0.00006 * blotch
    return colour, np.clip(rough, 0.05, 1.0), high


def strewn(rng, count, rows, sizes):
    return [(rng.uniform(0, WIDE), rng.uniform(*rows) * HALF, rng.uniform(*sizes)) for _ in range(count)]


def outer_face(rng):
    steps, _ = down_the_profile(OUTSIDE_CM)
    bead = steps[3]
    down = np.repeat((np.arange(HALF) / HALF)[:, None], WIDE, axis=1)
    blotch, fine, runs = field((16, 16), 21), field((70, 70), 22), field((42, 5), 23, 3)
    places = strewn(rng, 26, (bead - 0.02, 0.97), (5.0, 15.0)) + strewn(rng, 14, (0.35, bead - 0.05), (3.0, 12.0))
    dust = (1.0 - smooth(bead - 0.02, bead + 0.06, down)) * (0.35 + 0.55 * smooth(0.35, 0.65, 0.6 * blotch + 0.4 * fine)) * (0.55 + 0.45 * smooth(0.35, 0.6, runs))
    grease = 0.6 * smooth(0.55, 0.72, field((9, 12), 24)) * smooth(0.3, 0.6, fine)
    return painted(GREEN, rng, places, 25, [(SOOT, grease), (DUST * (0.7 + 0.6 * fine)[..., None], dust)], 0.42)


def inner_face(rng):
    down = np.repeat((np.arange(HALF) / HALF)[:, None], WIDE, axis=1)
    blotch, fine, runs = field((14, 14), 41), field((80, 80), 42), field((36, 6), 43, 3)
    places = strewn(rng, 24, (0.0, 0.1), (4.0, 13.0)) + strewn(rng, 13, (0.12, 0.72), (2.5, 8.0))
    neck = smooth(0.6, 0.92, down + 0.16 * (blotch - 0.5))
    lip = (1.0 - smooth(0.02, 0.24, down + 0.12 * (fine - 0.5))) * (0.45 + 0.5 * blotch)
    film = 0.12 + 0.42 * smooth(0.42, 0.7, blotch) * (0.5 + 0.5 * runs) + 0.3 * smooth(0.56, 0.7, runs)
    specks = 0.8 * smooth(0.77, 0.83, field((190, 190), 44, 2))
    return painted(WHITE, rng, places, 45, [(SOOT * 2.2, film), (SOOT, np.maximum(np.maximum(0.85 * neck, 0.75 * lip), specks))], 0.38)


def pictures(out, quality):
    rng = np.random.default_rng(SEED)
    colour, surface, bumps = np.zeros((HIGH, WIDE, 3)), np.zeros((HIGH, WIDE, 3)), np.zeros((HIGH, WIDE, 3))
    for half, (profile, face) in enumerate(((OUTSIDE_CM, outer_face), (LINING_CM, inner_face))):
        tone, rough, high = face(rng)
        part = slice(half * HALF, (half + 1) * HALF)
        long_m = down_the_profile(profile)[1]
        colour[part], surface[part] = encoded(tone), np.stack([np.ones_like(rough), rough, np.zeros_like(rough)], axis=-1)
        bumps[part] = relief(np.pad(high, ((2, 2), (0, 0)), mode="edge"), GIRTH_M / WIDE, long_m / HALF)[2:-2]
        print(NAME, face.__name__, "colour", np.round(tone.mean(axis=(0, 1)), 3), "rough", round(float(rough.mean()), 2))
    write(out / "textures" / f"{NAME}.jpg", colour, quality)
    write(out / "textures" / f"{NAME}_surface.jpg", surface, quality)
    write(out / "normals" / f"{NAME}.jpg", bumps, quality)
    material(out / "materials" / f"{NAME}.material.json", NAME)


def main():
    parser = argparse.ArgumentParser(description="Make the enamelled shade of a hanging lamp: the outside with its rolled rim and the lining, chipped, rusted and sooty, the lining with the light of the bulb painted into its corners.")
    parser.add_argument("out", type=Path, help="folder that holds meshes, textures, normals and materials")
    parser.add_argument("--quality", type=int, default=88)
    args = parser.parse_args()
    (args.out / "meshes").mkdir(parents=True, exist_ok=True)
    for name, corners in ((NAME, outside()), (f"{NAME}_lining", lining())):
        (args.out / "meshes" / f"{name}.glb").write_bytes(glb.written(name, {NAME: corners}))
        print(name, len(corners), "triangles")
    pictures(args.out, args.quality)


if __name__ == "__main__":
    main()
