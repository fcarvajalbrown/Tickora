import numpy as np

import debris
import forms
import glb
import grime
import scan_import
import shapes
import walls
import wood

SEED = 907
STONE = "look_shale"
PIPE = "pipe_rust"
WEAK = "assets/gen/mine/meshes/weak_roof.glb"
LOOSE = ("coal", "rock", "slate")
ALCOVE_MOUTH_CM = 85.0
WOOD_ROWS = (7, 1, 1)
MOUTH_HIGH_CM = 91.0
MOUTH_SUNK_CM = 12.0
MOUTH_PROP_CM = (13.0, 16.5)
MOUTH_OUT_CM = 4.0
MOUTH_AT_CM = (104.0, 109.0)
MOUTH_LINTEL_CM = (244.0, 262.0)
MOUTH_SIDES = (12, 7, 4)
MOUTH_ROWS = (3, 2, 1)
POSTS_CM = (-100.0, 0.0, 100.0)
CLEAR_OF_A_POST_CM = 17.0
ROCK_TILE_CM = 300.0
PIPE_TILE_CM = 60.0
PIPE_BLOTS_CM = (7.0, 13.0, 26.0, 60.0)
PIPE_AT_CM = (23.5, 29.0)
FLANGE_CM = 10.4
BARE_IRON = np.array([0.55, 0.95, 1.0])
BARE_FROM = (-0.2, 0.6)
BARE_PART = 0.8
COAL_TONE = (0.9, 0.06, 0.04)
SHALE_TONE = (0.12, 0.8, 0.12)
WEAK_CORNERS = (30, 16, 8)
WEAK_FACE_CM = 17.0
WEAK_CREASE_DEG = 38.0
WEAK_BITE = 0.2
WEAK_BITES_CM = (9.0, 16.0, 29.0)
WEAK_BITE_FROM = (-0.4, 1.1)
FAILING_SET = (
    ((-1.0, 208.0, -142.0), (2.0, 203.0, -20.0), 19.0, 17.0, (0.0, 9.0), (1.0, 208.0, 142.0)),
    ((3.0, 203.0, -32.0), (1.0, 208.0, 142.0), 19.0, 17.0, (9.0, 0.0), None),
    ((0.0, -12.0, 129.0), (0.5, 200.0, 128.0), 17.0, 16.0, (0.0, 0.0), (0.5, 200.0, 128.0)),
    ((3.0, -12.0, -130.0), (4.0, 101.0, -128.0), 17.0, 16.0, (0.0, 11.0), (4.0, 101.0, -128.0)),
    ((-6.0, 88.0, -124.0), (0.0, 200.0, -129.0), 16.0, 15.0, (11.0, 0.0), (0.0, 200.0, -129.0)),
    ((47.0, -8.0, -121.0), (4.0, 198.0, -108.0), 15.0, 9.0, (0.0, 0.0), (4.0, 198.0, -108.0)),
)
FAILING_WEDGES = ((12.0, 197.0, 128.0, 180.0), (-9.0, 196.5, -108.0, 0.0))
FAILING_BLOCKS_CM = (-78.0, 66.0)
ROOF_BLOCKS_CM = (216.0, 262.0, 11.5)
SLABS_CM = (
    (-66.0, -52.0, 216.0, 74.0, 58.0),
    (58.0, 44.0, 210.0, 66.0, 70.0),
    (-48.0, 72.0, 222.0, 52.0, 44.0),
    (62.0, -66.0, 224.0, 58.0, 46.0),
    (-92.0, 14.0, 226.0, 40.0, 52.0),
    (24.0, -14.0, 228.0, 44.0, 38.0),
)
SLABS_FAR = 3
SLAB_TOP_CM = 264.0
SLAB_LEAN = 0.12
SLAB_CORNERS = (9, 8, 3)
FALLEN_BELOW_CM = 100.0
STONE_CORNERS = (22, 12, 8)
CHIP_CORNERS = (14, 8, 0)


def toned(rng, corners, shade, tone=None):
    tone = np.array(tone or (COAL_TONE if rng.uniform() < 0.4 else SHALE_TONE))
    points = corners[..., :3]
    blots = np.clip(grime.blotches(rng, points, (5.0, 9.0, 17.0)), -1.0, 1.0)
    dusty = 0.75 + 0.25 * walls.eased(corners[..., 4], -0.3, 0.8)
    light = np.clip(shade * (1.0 + 0.25 * blots) * dusty, 0.05, 1.0)
    uv = forms.wrapped(points, ROCK_TILE_CM / shapes.METRE) + rng.uniform(0.0, 1.0, 2)
    paint = np.concatenate([np.broadcast_to(tone, (*points.shape[:2], 3)), light[..., None]], axis=-1)
    return np.concatenate([points, corners[..., 3:6], uv, paint], axis=-1)


def between_posts(rng, middle_cm, spread_cm):
    along = float(np.clip(middle_cm + rng.normal() * spread_cm, -138.0, 138.0))
    near = min(POSTS_CM, key=lambda post: abs(post - along))
    aside = along - near
    if abs(aside) < CLEAR_OF_A_POST_CM + 14.0:
        along = near + (CLEAR_OF_A_POST_CM + 14.0 + rng.uniform(0.0, 9.0)) * (1.0 if aside >= 0.0 else -1.0)
    return float(np.clip(along, -138.0, 138.0))


def ground_cm(out):
    return float(np.interp(out, [0.0, 20.0, 45.0], [10.0, 5.0, 0.5]))


def stones(told, index, level):
    rng = np.random.default_rng([SEED, 1, index])
    middle = rng.uniform(-90.0, 90.0)
    made = []
    for order in range(int(rng.integers(*told["slabs"]))):
        size = (rng.uniform(17.0, 30.0), rng.uniform(7.0, 14.0), rng.uniform(12.0, 20.0))
        out, along = rng.uniform(13.0, 19.0), between_posts(rng, middle, 40.0)
        turn = shapes.turn("y", rng.uniform(60.0, 120.0)) @ shapes.turn("z", rng.uniform(-24.0, 24.0)) @ shapes.turn("x", rng.uniform(-14.0, 14.0))
        own = np.random.default_rng([SEED, 2, index, order])
        one = shapes.moved(forms.lump(own, size, STONE_CORNERS[level]), turn, np.array([out, ground_cm(out) + size[1] * 0.25, along]) / shapes.METRE)
        made.append(toned(own, one, own.uniform(0.38, 0.62)))
    for order in range(told["chips"] if CHIP_CORNERS[level] else 0):
        size = rng.uniform(4.0, 11.0) * rng.uniform(0.55, 1.0, 3)
        out, along = rng.uniform(9.0, 32.0), float(np.clip(middle + rng.normal() * 55.0, -140.0, 140.0))
        own = np.random.default_rng([SEED, 3, index, order])
        one = shapes.moved(forms.lump(own, size, CHIP_CORNERS[level]), None, np.array([out, ground_cm(out) + size[1] * 0.2, along]) / shapes.METRE)
        made.append(toned(own, one, own.uniform(0.34, 0.66)))
    return {STONE: np.concatenate(made)}


def old_islands(root, names):
    source = glb.Source(root / WEAK)
    named = [material["name"] for material in source.document["materials"]]
    found = []
    for name in names:
        for part in source.document["meshes"][0]["primitives"]:
            if named[part["material"]] == name:
                points = source.values(part["attributes"]["POSITION"])[source.values(part["indices"]).astype(int)].reshape(-1, 3, 3)
                found += scan_import.islands(np.concatenate([points, np.zeros((len(points), 3, 5))], axis=-1))
    return found


def strut(rng, start_cm, end_cm, wide_cm, thick_cm, level, split_cm=(0.0, 0.0)):
    start, way = np.array(start_cm), np.array(end_cm) - np.array(start_cm)
    long = float(np.linalg.norm(way))
    up = way / long
    deep = glb.unit(np.cross(np.eye(3)[int(np.abs(up).argmin())], up))
    one = wood.board(rng, long, wide_cm, thick_cm, WOOD_ROWS[level], split_cm if level == 0 else (0.0, 0.0))
    return shapes.moved(one, np.stack([np.cross(up, deep), up, deep], axis=1), start / shapes.METRE)


def failing_set(level):
    made = []
    for order, (start, end, wide, thick, split, far) in enumerate(FAILING_SET):
        if level < 2 or far is not None:
            made.append(strut(np.random.default_rng([SEED, 11, order]), start, far or end, wide, thick, level, split))
    if level < 2:
        for order, (across, up, along, yaw) in enumerate(FAILING_WEDGES):
            size = np.random.default_rng([SEED, 12, order]).uniform((14.0, 4.0, 9.0), (18.0, 5.5, 12.0))
            made.append(shapes.moved(shapes.wedge(size), shapes.turn("y", yaw), np.array([across, up, along]) / shapes.METRE))
        rng = np.random.default_rng([SEED, 13])
        for along in FAILING_BLOCKS_CM:
            for layer, up in enumerate(np.arange(ROOF_BLOCKS_CM[0], ROOF_BLOCKS_CM[1], ROOF_BLOCKS_CM[2])):
                long, wide = rng.uniform(34.0, 52.0), rng.uniform(13.0, 18.0)
                one = shapes.moved(wood.prism(long, wide, ROOF_BLOCKS_CM[2] + 0.8), None, (0.0, -long / 2.0 / shapes.METRE, 0.0))
                turn = shapes.turn("y", rng.uniform(-9.0, 9.0) + 90.0 * (layer % 2)) @ shapes.turn("x", 90.0)
                made.append(shapes.moved(one, turn, np.array([rng.uniform(-3.0, 3.0), up + ROOF_BLOCKS_CM[2] / 2.0, along]) / shapes.METRE))
    return wood.toned(np.concatenate(made), [89], "old")


def finer(points, most_cm):
    after = np.roll(points, -1, axis=1)
    cuts, middles = np.linalg.norm(after - points, axis=-1) * shapes.METRE > most_cm, (points + after) / 2.0
    made = []
    for triangle, cut, middle in zip(points, cuts, middles):
        a, b, c = triangle
        ab, bc, ca = middle
        if cut.all():
            made += [(a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)]
            continue
        ring = [corner for side in range(3) for corner in ((triangle[side], middle[side]) if cut[side] else (triangle[side],))]
        start = int(cut.argmax()) + 1 if cut.any() else 0
        ring = ring[start:] + ring[:start]
        made += [(ring[0], ring[at], ring[at + 1]) for at in range(1, len(ring) - 1)]
    return np.array(made)


def chipped(rng, corners):
    points = finer(finer(corners[..., :3], WEAK_FACE_CM), WEAK_FACE_CM)
    middle = corners[..., :3].reshape(-1, 3).mean(axis=0)
    bite = WEAK_BITE * walls.eased(grime.blotches(rng, points, WEAK_BITES_CM), *WEAK_BITE_FROM)
    points = middle + (points - middle) * (1.0 - bite)[..., None]
    return np.concatenate([points, shapes.smooth_normals(points, WEAK_CREASE_DEG), np.zeros((*points.shape[:2], 2))], axis=-1)


def hanging_slab(rng, low_cm, wide_cm, corners):
    turns = (np.arange(corners) + rng.uniform(-0.35, 0.35, corners)) / corners * 2.0 * np.pi
    ring = np.stack([np.cos(turns), np.sin(turns)], axis=1) * rng.uniform(0.75, 1.0, (corners, 1)) * np.array(wide_cm) / 2.0
    leans = rng.uniform(-SLAB_LEAN, SLAB_LEAN, 2)
    lower = np.stack([ring[:, 0], low_cm + ring @ leans + rng.uniform(0.0, 5.0, corners), ring[:, 1]], axis=1)
    upper = np.stack([ring[:, 0] * 1.12, np.full(corners, SLAB_TOP_CM), ring[:, 1] * 1.12], axis=1)
    return forms.hull(np.concatenate([lower, upper]) / shapes.METRE)


def loose(root, level):
    made = []
    for order, (across, along, low, *wide) in enumerate(SLABS_CM[: SLABS_FAR if level == 2 else None]):
        rng = np.random.default_rng([SEED, 6, order])
        one = shapes.moved(hanging_slab(rng, low, wide, SLAB_CORNERS[level]), shapes.turn("y", rng.uniform(-30.0, 30.0)), np.array([across, 0.0, along]) / shapes.METRE)
        made.append(toned(rng, chipped(rng, one) if level == 0 else one, rng.uniform(0.42, 0.6), SHALE_TONE))
    for order, island in enumerate(old_islands(root, LOOSE)):
        rng = np.random.default_rng([SEED, 5, order])
        points = island[..., :3].reshape(-1, 3)
        low, high = points.min(axis=0), points.max(axis=0)
        if low[1] * shapes.METRE > FALLEN_BELOW_CM:
            continue
        middle, size = (low + high) / 2.0, (high - low) * shapes.METRE
        thin = int(size.argmin())
        long, wide = (size[at] for at in range(3) if at != thin)
        turn = {0: shapes.turn("z", 90.0), 1: np.eye(3), 2: shapes.turn("x", 90.0)}[thin]
        one = shapes.moved(forms.lump(rng, (long * 1.1, max(size[thin], 6.0), wide * 1.1), WEAK_CORNERS[level]), turn, middle)
        made.append(toned(rng, one, rng.uniform(0.36, 0.6)))
    return {STONE: np.concatenate(made), wood.TIMBER: failing_set(level)}


def alcove(spec, rock, told, level):
    made = rock.alcove(told["wall"], told["index"], level)
    material = spec["walls"]["kinds"][told["wall"]]["material"]
    fallen = debris.mouth([told["index"]], level, ALCOVE_MOUTH_CM, ground_cm)
    return {**made, material: np.concatenate([made[material], fallen]), wood.TIMBER: mouth_timber(told["index"], level)}


def mouth_timber(index, level):
    rng = np.random.default_rng([SEED, 13, index])
    sides, rows = MOUTH_SIDES[level], MOUTH_ROWS[level]
    made = []
    for side in (-1.0, 1.0):
        prop = wood.log(rng.spawn(1)[0], MOUTH_HIGH_CM + MOUTH_SUNK_CM, rng.uniform(*MOUTH_PROP_CM), sides, rows)
        made.append(shapes.moved(prop, shapes.turn("x", side * rng.uniform(0.5, 3.5)), np.array([MOUTH_OUT_CM, -MOUTH_SUNK_CM, side * rng.uniform(*MOUTH_AT_CM)]) / shapes.METRE))
    long = rng.uniform(*MOUTH_LINTEL_CM)
    lintel = wood.log(rng.spawn(1)[0], long, rng.uniform(*MOUTH_PROP_CM) + 2.0, sides, rows)
    lintel = wood.lying(lintel, "z", (0.0, 0.0, 0.0), 0.0, long)
    made.append(shapes.moved(lintel, shapes.turn("x", rng.uniform(-1.5, 1.5)), np.array([MOUTH_OUT_CM, MOUTH_HIGH_CM + 6.0, rng.uniform(-5.0, 5.0)]) / shapes.METRE))
    return wood.toned(np.concatenate(made), [97, index], "old")


def rusty(corners, key, bare=0.0):
    points = corners[..., :3]
    blots = np.clip(grime.blotches(np.random.default_rng([SEED, 7, *key]), points, PIPE_BLOTS_CM), -1.5, 1.5)
    dust = walls.eased(corners[..., 4], 0.2, 0.95)
    light = np.clip(0.62 + 0.24 * blots, 0.2, 1.0) * (1.0 - 0.55 * dust)
    warm = np.array([1.0, 0.92, 0.86]) + np.array([0.0, 0.08, 0.14]) * dust[..., None]
    color = light[..., None] * warm
    color = color + (BARE_IRON - color) * (bare * walls.eased(blots, *BARE_FROM) * (1.0 - dust))[..., None]
    return np.concatenate([corners[..., :6], corners[..., 6:8] * 30.0 / PIPE_TILE_CM, color, np.full((*points.shape[:2], 1), 0.6)], axis=-1)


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
    made, joints = [run(path, 6.2, sides)], []
    for along in entry["joints_cm"]:
        high = float(np.interp(along, path[:, 2], path[:, 1]))
        joints += flange((out, high, along), sides, (6, 0, 0)[level])
    if entry.get("broken"):
        made.append(run([(out - 1.0, 16.5, end + 5.0), (out + 1.5, 14.0, end + 23.0)], 6.2, sides))
    key = [list(told).index(name)]
    return {PIPE: np.concatenate([rusty(np.concatenate(made), key), rusty(np.concatenate(joints), [*key, 1], BARE_PART)])}


def piece(spec, rock, root, name, level):
    told = spec["litter"]
    kind = name.removeprefix("look_litter_")
    if kind.startswith("stones_"):
        return stones(told["stones"], ord(kind[-1]) - ord("a"), level)
    if kind.startswith("alcove_"):
        return alcove(spec, rock, told["alcoves"][kind], level)
    if kind == "weak":
        return loose(root, level)
    return pipe(told["pipes"], kind, level)
