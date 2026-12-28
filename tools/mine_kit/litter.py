import numpy as np

import glb
import grime
import scan_import
import shale
import shapes
import walls

SEED = 907
STONE = "look_shale"
PIPE = "pipe_rust"
WEAK = "assets/gen/mine/meshes/weak_roof.glb"
LOOSE = ("coal", "rock", "slate")
POSTS_CM = (-100.0, 0.0, 100.0)
CLEAR_OF_A_POST_CM = 17.0
ROCK_TILE_CM = 300.0
PIPE_TILE_CM = 60.0
PIPE_BLOTS_CM = (7.0, 13.0, 26.0, 60.0)
PIPE_AT_CM = (23.5, 29.0)
FLANGE_CM = 10.4
COAL_TONE = (0.9, 0.06, 0.04)
SHALE_TONE = (0.12, 0.8, 0.12)
WEAK_GRID = ((4, 2), (3, 1), (2, 1))
STONE_GRID = ((5, 2), (3, 1), (2, 1))
CHIP_CORNERS = (14, 8, 0)


def toned(rng, corners, shade):
    tone = np.array(COAL_TONE if rng.uniform() < 0.4 else SHALE_TONE)
    points = corners[..., :3]
    blots = np.clip(grime.blotches(rng, points, (5.0, 9.0, 17.0)), -1.0, 1.0)
    dusty = 0.75 + 0.25 * walls.eased(corners[..., 4], -0.3, 0.8)
    light = np.clip(shade * (1.0 + 0.25 * blots) * dusty, 0.05, 1.0)
    turned = np.abs(corners[..., 3:6]).argmax(axis=-1)
    one = np.where(turned == 0, points[..., 2], points[..., 0])
    two = np.where(turned == 1, points[..., 2], points[..., 1])
    uv = np.stack([one, two], axis=-1) * shapes.METRE / ROCK_TILE_CM + rng.uniform(0.0, 1.0, 2)
    paint = np.concatenate([np.broadcast_to(tone, (*points.shape[:2], 3)), light[..., None]], axis=-1)
    return np.concatenate([points, corners[..., 3:6], uv, paint], axis=-1)


def chip(rng, size_cm, corners):
    from scipy.spatial import ConvexHull

    points = glb.unit(rng.normal(size=(corners, 3))) * rng.uniform(0.75, 1.0, (corners, 1)) * np.asarray(size_cm) / 2.0 / shapes.METRE
    faces = ConvexHull(points).simplices
    corners_of = points[faces]
    normals = np.cross(corners_of[:, 1] - corners_of[:, 0], corners_of[:, 2] - corners_of[:, 0])
    inward = (normals * corners_of.mean(axis=1)).sum(axis=1) < 0.0
    corners_of[inward] = corners_of[inward][:, ::-1]
    flat = glb.unit(np.cross(corners_of[:, 1] - corners_of[:, 0], corners_of[:, 2] - corners_of[:, 0]))
    return np.concatenate([corners_of, np.broadcast_to(flat[:, None], corners_of.shape), np.zeros((*corners_of.shape[:2], 2))], axis=-1)


def slab(rng, field, size_cm, grid):
    return shapes.plate(rng, size_cm, field, 1.4, *grid)


def between_posts(rng, middle_cm, spread_cm):
    along = float(np.clip(middle_cm + rng.normal() * spread_cm, -138.0, 138.0))
    near = min(POSTS_CM, key=lambda post: abs(post - along))
    aside = along - near
    if abs(aside) < CLEAR_OF_A_POST_CM + 14.0:
        along = near + (CLEAR_OF_A_POST_CM + 14.0 + rng.uniform(0.0, 9.0)) * (1.0 if aside >= 0.0 else -1.0)
    return float(np.clip(along, -138.0, 138.0))


def ground_cm(out):
    return float(np.interp(out, [0.0, 20.0, 45.0], [10.0, 5.0, 0.5]))


def stones(rock, told, index, level):
    rng = np.random.default_rng([SEED, 1, index])
    field = shale.field(rock.heights["shale"])
    middle = rng.uniform(-90.0, 90.0)
    made = []
    for order in range(int(rng.integers(*told["slabs"]))):
        size = (rng.uniform(17.0, 30.0), rng.uniform(12.0, 20.0), rng.uniform(4.0, 9.0))
        out, along = rng.uniform(13.0, 19.0), between_posts(rng, middle, 40.0)
        turn = shapes.turn("y", rng.uniform(60.0, 120.0)) @ shapes.turn("z", rng.uniform(-24.0, 24.0)) @ shapes.turn("x", rng.uniform(-14.0, 14.0))
        own = np.random.default_rng([SEED, 2, index, order])
        one = shapes.moved(slab(own, field, size, STONE_GRID[level]), turn, np.array([out, ground_cm(out) + size[2] * 0.35, along]) / shapes.METRE)
        made.append(toned(own, one, own.uniform(0.38, 0.62)))
    for order in range(told["chips"] if CHIP_CORNERS[level] else 0):
        size = rng.uniform(4.0, 11.0) * rng.uniform(0.55, 1.0, 3)
        out, along = rng.uniform(9.0, 32.0), float(np.clip(middle + rng.normal() * 55.0, -140.0, 140.0))
        own = np.random.default_rng([SEED, 3, index, order])
        one = shapes.moved(chip(own, size, CHIP_CORNERS[level]), None, np.array([out, ground_cm(out) + size[1] * 0.2, along]) / shapes.METRE)
        made.append(toned(own, one, own.uniform(0.34, 0.66)))
    return {STONE: np.concatenate(made)}


def loose(rock, root, level):
    source = glb.Source(root / WEAK)
    named = [material["name"] for material in source.document["materials"]]
    found = []
    for name in LOOSE:
        for part in source.document["meshes"][0]["primitives"]:
            if named[part["material"]] == name:
                points = source.values(part["attributes"]["POSITION"])[source.values(part["indices"]).astype(int)].reshape(-1, 3, 3)
                found += scan_import.islands(np.concatenate([points, np.zeros((len(points), 3, 5))], axis=-1))
    field = shale.field(rock.heights["shale"])
    made = []
    for order, island in enumerate(found):
        rng = np.random.default_rng([SEED, 5, order])
        points = island[..., :3].reshape(-1, 3)
        low, high = points.min(axis=0), points.max(axis=0)
        middle, size = (low + high) / 2.0, (high - low) * shapes.METRE
        thin = int(size.argmin())
        long, wide = (size[at] for at in range(3) if at != thin)
        turn = {0: shapes.turn("z", 90.0), 1: np.eye(3), 2: shapes.turn("x", 90.0)}[thin]
        one = shapes.moved(slab(rng, field, (long * 0.94, wide * 0.94, max(size[thin] * 0.7, 3.0)), WEAK_GRID[level]), turn, middle)
        made.append(toned(rng, one, rng.uniform(0.36, 0.6)))
    return {STONE: np.concatenate(made)}


def rusty(corners, key):
    points = corners[..., :3]
    blots = np.clip(grime.blotches(np.random.default_rng([SEED, 7, *key]), points, PIPE_BLOTS_CM), -1.5, 1.5)
    dust = walls.eased(corners[..., 4], 0.2, 0.95)
    light = np.clip(0.62 + 0.24 * blots, 0.2, 1.0) * (1.0 - 0.55 * dust)
    warm = np.array([1.0, 0.92, 0.86]) + np.array([0.0, 0.08, 0.14]) * dust[..., None]
    return np.concatenate([corners[..., :6], corners[..., 6:8] * 30.0 / PIPE_TILE_CM, light[..., None] * warm, np.full((*points.shape[:2], 1), 0.6)], axis=-1)


def run(path_cm, thick_cm, sides):
    return shapes.tube(np.asarray(path_cm, dtype=float) / shapes.METRE, thick_cm / shapes.METRE, sides, 0.3)


def flange(at_cm, sides, bolts):
    out, up, along = at_cm
    made = [run([(out, up, along - 2.6), (out, up, along - 0.2)], FLANGE_CM, sides), run([(out, up, along + 0.2), (out, up, along + 2.6)], FLANGE_CM, sides)]
    for turn in np.arange(bolts) / max(bolts, 1) * 2.0 * np.pi:
        x, y = out + 8.4 * np.cos(turn), up + 8.4 * np.sin(turn)
        made.append(run([(x, y, along - 4.2), (x, y, along + 4.2)], 1.0, 5))
    return made


def pipe(told, name, level):
    entry = told[name]
    sides = (12, 7, 4)[level]
    start, end = entry["span_cm"]
    out, up = PIPE_AT_CM
    rows = (7, 4, 2)[level]
    part = np.linspace(0.0, 1.0, rows)
    sunk = entry.get("fall_cm", 0.0) * part**1.5 + 0.8 * np.sin(np.pi * 2.0 * part) * (level == 0)
    path = np.stack([np.full(rows, out), up - sunk, start + (end - start) * part], axis=-1)
    made = [run(path, 6.2, sides)]
    for along in entry["joints_cm"]:
        high = float(np.interp(along, path[:, 2], path[:, 1]))
        made += flange((out, high, along), sides, (6, 0, 0)[level])
    if entry.get("broken"):
        made.append(run([(out - 1.0, 16.5, end + 5.0), (out + 1.5, 14.0, end + 23.0)], 6.2, sides))
    return {PIPE: rusty(np.concatenate(made), [list(told).index(name)])}


def piece(spec, rock, root, name, level):
    told = spec["litter"]
    kind = name.removeprefix("look_litter_")
    if kind.startswith("stones_"):
        return stones(rock, told["stones"], ord(kind[-1]) - ord("a"), level)
    if kind == "weak":
        return loose(rock, root, level)
    return pipe(told["pipes"], kind, level)
