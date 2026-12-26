import math

import numpy as np

import glb
import grime
import scan_import
import shapes
import walls

REACH_CM = 115.0
FREE_CM = 193.2
FOOT_CM = -3.0
SINK_CM = 6.0
LONGEST_CM = 24.0
FOOT_OUT_CM = 137.0
HEAD_OUT_CM = 136.0
PROP_FOOT_CM = 19.0
PROP_HEAD_CM = (9.0, 123.0)
FAR_SIDES = 6
FAR_LEVEL = 2
FAR_BENDS = 4
FAR_ROWS = 2
CLEAN_STRIP = (0.03, 0.62, 0.24, 0.42)
FRESH = "cutwood"
IRON = "iron"
LINKS = ((0.066, 0.042, 0.0065, 8, 5), (0.11, 0.06, 0.008, 6, 3), None)
LIDS = (34, 22, 0)
PACKS = (4, 2, 0)
WEDGE_TRIANGLES = 12
PACKING_SEED = 31
TORN_CM = 17.0
TORN_SEED = 37
TORN_LIDS = (60, 30, 0)
NAILS = (4, 0, 0)
NAIL_TRIANGLES = 24
NAIL_SEED = 41
NAIL_CM = (0.8, 2.6)
NAIL_FROM_CM = 121.5
NAIL_UP_CM = (50.0, 186.0)
POST_THICK_CM = (18.0, 23.0)
PROP_THICK_CM = (10.5, 13.0)
UPRIGHT_DEG = 2.2
NATURAL_BOW_CM = (-2.5, 2.5)
HOLLOW_BOW_CM = (0.0, 2.5)
POLES = 3
POLES_A_PIECE = 5
PIECES_A_KIND = 3
STRIP_LONG_CM = 330.0
STRIP_ROUND_CM = 33.0
END_SCALE = 0.12


def split_long(corners, longest):
    rows = np.asarray(corners)
    following = np.roll(rows, -1, axis=1)
    cut = np.linalg.norm(rows[..., :3] - following[..., :3], axis=-1) > longest
    middle = (rows + following) / 2.0
    middle[..., 3:6] = glb.unit(middle[..., 3:6])
    count = cut.sum(axis=1)
    made = [rows[count == 0]]
    for first in range(3):
        a, b, c = (first, (first + 1) % 3, (first + 2) % 3)
        one = (count == 1) & cut[:, a]
        made += [np.stack([rows[one, a], middle[one, a], rows[one, c]], axis=1), np.stack([middle[one, a], rows[one, b], rows[one, c]], axis=1)]
        two = (count == 2) & ~cut[:, c]
        made += [np.stack([rows[two, a], middle[two, a], rows[two, c]], axis=1), np.stack([middle[two, a], middle[two, b], rows[two, c]], axis=1), np.stack([middle[two, a], rows[two, b], middle[two, b]], axis=1)]
    three = count == 3
    made += [np.stack([rows[three, at], middle[three, at], middle[three, at - 1]], axis=1) for at in range(3)] + [middle[three]]
    return np.concatenate(made)


def subdivided(corners, longest_cm=LONGEST_CM):
    while True:
        finer = split_long(corners, longest_cm / shapes.METRE)
        if len(finer) == len(corners):
            return corners
        corners = finer


def bent(corners, shift):
    corners = corners.copy()
    corners[..., [0, 2]] += shift(corners[..., 1] * shapes.METRE) / shapes.METRE
    return corners


def halved(corners, degrees):
    twist = shapes.turn("y", degrees)
    level = shapes.moved(corners, twist.T)
    return [shapes.moved(scan_import.clipped(level, 0, 0.0, above), twist) for above in (True, False)]


def fresh_lids(corners, count, grain):
    lids = corners[count:]
    if not len(lids):
        return lids
    uv = shapes.grain_uv(lids[..., :3], grain, shapes.WOOD_TILE)
    return np.concatenate([lids[..., :6], uv], axis=-1)


class Store:
    def __init__(self, poles, picture, shrink=scan_import.reduced):
        self.poles, self.picture, self.shrink = poles, picture, shrink

    def pole(self, index, long_cm, thick_cm, level, twist=0.0, bends=False, rows=1):
        if level == FAR_LEVEL:
            return simple_pole(long_cm, thick_cm, FAR_BENDS if bends else rows)
        whole = self.poles[index % len(self.poles)]
        low, high = scan_import.box(whole)
        spare = (high[1] - low[1]) * shapes.METRE - long_cm
        if spare < 0.0:
            raise ValueError(f"pole {index} is {-spare:.0f} cm too short")
        whole = shapes.moved(whole, shapes.turn("x", 180.0)) if index // POLES % 2 else whole
        start = spare * (0.25 + 0.5 * (index * walls.GOLDEN % 1.0))
        made = scan_import.placed(whole, {"stand": True, "keep_cm": [start, start + long_cm], "thick_cm": thick_cm})
        return subdivided(shapes.moved(made, shapes.turn("y", twist)))

    def shut(self, corners, count, level, grain=(0.0, 1.0, 0.0)):
        if level == FAR_LEVEL:
            return {self.picture: corners}
        small = self.shrink(corners, count - LIDS[level])
        whole = scan_import.closed(small)
        lids = fresh_lids(whole, len(small), grain)
        return {self.picture: small, **({FRESH: lids} if len(lids) else {})}


def simple_pole(long_cm, thick_cm, rows):
    tall, out = long_cm / shapes.METRE, thick_cm / 2.0 / shapes.METRE
    made = shapes.lathe([(out, tall * row / rows) for row in range(rows + 1)], FAR_SIDES, 1.0, 80.0)
    around = (np.arctan2(made[..., 0], made[..., 2]) / (2.0 * math.pi)) % 1.0
    around = np.where(np.ptp(around, axis=1, keepdims=True) > 0.5, np.where(around < 0.5, around + 1.0, around), around)
    left, right, top, bottom = CLEAN_STRIP
    made[..., 6] = left + (right - left) * made[..., 1] / max(tall, 1e-6) * min(1.0, long_cm / STRIP_LONG_CM)
    made[..., 7] = top + (bottom - top) * around / 2.0
    return made


def first_pole(piece):
    return POLES_A_PIECE * (PIECES_A_KIND * list(KINDS).index(piece["kind"]) + piece["index"])


def joined(*parts):
    names = sorted({name for part in parts for name in part})
    return {name: np.concatenate([part[name] for part in parts if name in part]) for name in names}


def carried(part, matrix=None, offset_cm=(0.0, 0.0, 0.0)):
    return {name: shapes.moved(corners, matrix, np.array(offset_cm, dtype=float) / shapes.METRE) for name, corners in part.items()}


def lowest_between(part, near_cm, far_cm):
    corners = np.concatenate(list(part.values()))
    kept = scan_import.clipped(scan_import.clipped(corners, 2, near_cm / shapes.METRE, True), 2, far_cm / shapes.METRE, False)
    return float(kept[..., 1].min()) * shapes.METRE


def lowest_over_the_way(part):
    return lowest_between(part, -REACH_CM - 1.0, REACH_CM + 1.0)


def lifted(part):
    return carried(part, None, (0.0, FREE_CM - lowest_over_the_way(part), 0.0))


def laid(part, tilt=0.0, twist=0.0):
    return carried(carried(part, shapes.turn("x", 90.0) @ shapes.turn("y", twist)), shapes.turn("x", tilt))


def underside(part, out_cm):
    return lowest_between(part, out_cm - 10.0, out_cm + 10.0)


def simple_wedges(rng, part, sides, level):
    if level == FAR_LEVEL:
        return {}
    made = []
    for side in sides:
        out = side * (HEAD_OUT_CM + rng.uniform(-7.0, 7.0))
        size = (rng.uniform(15.0, 20.0), rng.uniform(4.0, 5.5), rng.uniform(7.0, 10.0))
        one = shapes.moved(shapes.wedge(size), shapes.turn("y", rng.choice((0.0, 180.0)) + rng.uniform(-9.0, 9.0)))
        made.append(shapes.moved(one, None, np.array([part["x"], underside(part["cap"], out) + 0.8, out]) / shapes.METRE))
    return {FRESH: np.concatenate(made)}


def highest_near(part, out_cm):
    corners = np.concatenate(list(part.values()))
    kept = scan_import.clipped(scan_import.clipped(corners, 2, (out_cm - 8.0) / shapes.METRE, True), 2, (out_cm + 8.0) / shapes.METRE, False)
    at = kept[..., 1].argmax()
    return kept[..., :3].reshape(-1, 3)[at] * shapes.METRE


def old_wood(corners, part):
    left, right, top, bottom = CLEAN_STRIP
    corners = corners.copy()
    for axis, low, high, whole_cm in ((7, left, right, STRIP_LONG_CM), (6, top, bottom, STRIP_ROUND_CM)):
        away = (corners[..., axis] - corners[..., axis].min()) * shapes.WOOD_TILE * shapes.METRE
        share = away * min(1.0 / whole_cm, 1.0 / max(float(away.max()), 1e-6))
        corners[..., axis] = low + (high - low) * (share + part * (1.0 - share.max()))
    corners[..., 6:8] = corners[..., [7, 6]]
    ends = np.abs(shapes.flat_normals(corners[..., :3])[:, 0]) > shapes.END_GRAIN
    middle = corners[ends, :, 6:8].mean(axis=(0, 1))
    corners[ends, :, 6:8] = middle + (corners[ends, :, 6:8] - middle) * END_SCALE
    return corners


def packing(seed, over, level, picture):
    made = []
    rng = np.random.default_rng([PACKING_SEED, seed])
    count = min(PACKS[level], int(rng.integers(2, 5)))
    for place in range(count):
        out = (place + 0.5 + rng.uniform(-0.3, 0.3)) / count * 230.0 - 115.0
        size = (rng.uniform(22.0, 36.0), rng.uniform(5.0, 7.0), rng.uniform(8.0, 20.0))
        one = shapes.moved(old_wood(shapes.wedge(size, 0.55), (seed * walls.GOLDEN + place * 0.27) % 1.0), shapes.turn("y", rng.choice((0.0, 180.0)) + rng.uniform(-14.0, 14.0)))
        middle, top, _ = highest_near(over, out)
        made.append(shapes.moved(one, None, np.array([middle, top + size[1] / 2.0 - 1.2, out]) / shapes.METRE))
    return {picture: np.concatenate(made)} if made else {}


def standing(store, rng, pole, side, head_cm, thick, count, level, lean_cm=0.0, bow_cm=(0.0, 0.0), out_cm=FOOT_OUT_CM, head_out_cm=HEAD_OUT_CM):
    long = head_cm + SINK_CM - FOOT_CM
    made = store.pole(pole, long, thick, level, rng.uniform(0.0, 360.0), any(bow_cm), FAR_ROWS)

    def shift(up):
        part = np.clip(up / long, 0.0, 1.0)
        arch = np.sin(math.pi * part)
        along = lean_cm * part + bow_cm[0] * arch
        across = side * (out_cm + (head_out_cm - out_cm) * part - bow_cm[1] * arch)
        return np.stack([along, across], axis=-1)

    return carried(store.shut(bent(made, shift), count, level), None, (0.0, FOOT_CM, 0.0))


def cap(store, rng, index, count, level, bow_cm=0.0, tilt=0.0, thick=19.0):
    long = rng.uniform(297.0, 309.0)
    made = store.pole(index, long, thick, level, bends=bow_cm > 0.0)

    def shift(up):
        middle = 2.0 * up / long - 1.0
        return np.stack([np.zeros_like(up), bow_cm * (1.0 - middle ** 2)], axis=-1)

    whole = laid(carried(store.shut(bent(made, shift), count, level), None, (0.0, -long / 2.0, 0.0)), tilt)
    return lifted(whole)


def shares(count, *weights):
    return [int(count * weight / sum(weights)) for weight in weights]


def frame(store, rng, piece, count, level, tilt=0.0, bow=0.0, lean_deg=None, spare=0):
    index = first_pole(piece)
    left, right, over = shares(count - spare, 1.0, 1.0, 1.15)
    made = cap(store, rng, index + 2, over, level, bow, tilt)
    lean = (lean_deg, lean_deg * rng.uniform(0.85, 1.1)) if lean_deg is not None else rng.uniform(-UPRIGHT_DEG, UPRIGHT_DEG, 2)
    parts = []
    tops = [math.tan(math.radians(value)) * FREE_CM for value in lean]
    middle = float(np.mean(tops))
    made = carried(made, shapes.turn("y", math.degrees(math.atan2(tops[1] - tops[0], 2.0 * HEAD_OUT_CM))), (middle, 0.0, 0.0))
    for side, pole, part, top in ((-1.0, index, left, tops[0]), (1.0, index + 1, right, tops[1])):
        foot = FOOT_OUT_CM + (rng.uniform(1.5, 3.0) if lean_deg is not None else rng.uniform(-0.5, 1.0))
        thick = rng.uniform(*POST_THICK_CM)
        bow = (rng.uniform(*NATURAL_BOW_CM), rng.uniform(*HOLLOW_BOW_CM))
        named = {"lean_cm": top, "out_cm": foot, "bow_cm": (0.0, 0.0) if level == FAR_LEVEL else bow}
        parts.append((standing, (store, rng, pole, side, underside(made, side * HEAD_OUT_CM), thick, part, level), named))
    return made, parts


def built(parts):
    return [make(*given, **named) for make, given, named in parts]


def sound(store, rng, piece, count, level):
    spare = (0 if level == FAR_LEVEL else 24) + PACKS[level] * WEDGE_TRIANGLES
    made, parts = frame(store, rng, piece, count, level, rng.uniform(-0.8, 0.8), spare=spare)
    return joined(made, *built(parts), simple_wedges(rng, {"cap": made, "x": 0.0}, (-1.0, 1.0), level), packing(piece["index"], made, level, store.picture))


def leaning(store, rng, piece, count, level):
    spare = (0 if level == FAR_LEVEL else 12) + PACKS[level] * WEDGE_TRIANGLES
    made, parts = frame(store, rng, piece, count, level, rng.uniform(1.0, 2.2), lean_deg=piece["lean_deg"], spare=spare)
    top = math.tan(math.radians(piece["lean_deg"])) * FREE_CM
    return joined(made, *built(parts), simple_wedges(rng, {"cap": made, "x": top}, (1.0,), level), packing(10 + piece["index"], made, level, store.picture))


def splinters(rng, count, root_cm, spread_cm, towards, long_cm, wide_cm=(0.6, 1.5)):
    rng = rng.spawn(1)[0]
    made = []
    for _ in range(count):
        root = (np.array(root_cm) + rng.uniform(-1.0, 1.0, 3) * np.array(spread_cm)) / shapes.METRE
        aim = np.array(towards) + rng.uniform(-0.12, 0.12, 3)
        made.append(shapes.splinter(rng, root, aim, rng.uniform(*long_cm) / shapes.METRE, rng.uniform(*wide_cm) / shapes.METRE))
    return {FRESH: np.concatenate(made)}


def bent_cap(store, rng, piece, count, level):
    shards = (26, 10, 0)[level]
    thin = shares(count, 1.0, 5.0)[0] if level != FAR_LEVEL else 0
    made, parts = frame(store, rng, piece, count, level, rng.uniform(-1.5, 1.5), piece["bow_cm"], spare=4 * shards + 2 * thin + PACKS[level] * WEDGE_TRIANGLES)
    extra = []
    if thin:
        for side, (_, _, post) in zip((-1.0, 1.0), parts):
            head = underside(made, side * PROP_HEAD_CM[1])
            prop = standing(store, rng, first_pole(piece) + (3 if side < 0.0 else 4), side, head, rng.uniform(*PROP_THICK_CM), thin, level, post["lean_cm"] - side * (PROP_FOOT_CM - PROP_HEAD_CM[0]), out_cm=FOOT_OUT_CM + 1.0, head_out_cm=PROP_HEAD_CM[1])
            extra.append(carried(prop, None, (side * PROP_FOOT_CM, 0.0, 0.0)))
    if shards:
        for way in (-1.0, 1.0):
            extra.append(splinters(rng, shards // 2, (0.0, FREE_CM + 4.6, way * 4.0), (6.0, 1.2, 26.0), (0.0, -0.02, way), (14.0, 34.0)))
    return joined(made, *built(parts), *extra, packing(20 + piece["index"], made, level, store.picture))


def wire(rng, at_cm, out_cm, turns, level):
    rng = rng.spawn(1)[0]
    around, sections = ((12, 4), (8, 3))[level]
    made = []
    for index in range(turns):
        ring = np.arange(around) / around * 2.0 * math.pi
        tilt = rng.uniform(-1.6, 1.6, 2)
        path = np.stack([out_cm[0] * np.cos(ring), index * 1.3 + tilt[0] * np.cos(ring) + tilt[1] * np.sin(ring), out_cm[1] * np.sin(ring)], axis=-1)
        made.append(shapes.moved(shapes.tube(path / shapes.METRE, 0.003, sections, shapes.METAL_TILE, True), None, np.array(at_cm) / shapes.METRE))
    return {IRON: np.concatenate(made)}


def split_post(store, rng, piece, count, level):
    turns = (4, 2, 0)[level]
    shards = (14, 6, 0)[level]
    iron = turns * ((96, 48, 0)[level])
    side = -1.0 if piece["index"] % 2 else 1.0
    made, parts = frame(store, rng, piece, count, level, side * rng.uniform(1.0, 1.8), spare=iron + 4 * shards + PACKS[level] * WEDGE_TRIANGLES)
    split = 0 if side < 0 else 1
    given, named = parts[split][1:]
    head, thick, share = given[4], given[5], given[6]
    long = head + SINK_CM - FOOT_CM
    start = piece["split_from_cm"]
    whole = store.pole(given[2], long, thick, level, rng.uniform(0.0, 360.0))
    twist = rng.uniform(-14.0, 14.0)
    open_deg = 3.8
    tall = long - start
    low_share, half_share = shares(share, start, tall)
    if level == FAR_LEVEL:
        halves = [carried(store.shut(simple_pole(tall + 6.0, thick * 0.62, 1), 0, level), None, (way * thick * 0.2, 0.0, 0.0)) for way in (1.0, -1.0)]
        lower = store.shut(simple_pole(start, thick, 1), 0, level)
    else:
        lower = store.shut(scan_import.clipped(whole, 1, start / shapes.METRE, False), low_share, level)
        upper = shapes.moved(scan_import.clipped(whole, 1, (start - 6.0) / shapes.METRE, True), None, (0.0, -(start - 6.0) / shapes.METRE, 0.0))
        halves = [store.shut(half, half_share // 2, level) for half in halved(scan_import.closed(upper), twist)]
    spread = [carried(half, shapes.turn("z", -way * open_deg), (way * 0.25, start - 6.0, 0.0)) for half, way in zip(halves, (1.0, -1.0))]
    post = joined(lower, *spread)
    if turns:
        gap = math.tan(math.radians(open_deg)) * tall * 0.55
        post = joined(post, wire(rng, (0.0, start + tall * 0.55, 0.0), (thick / 2.0 + gap + 0.6, thick / 2.0 + 0.8), turns, level))
    if shards:
        post = joined(post, splinters(rng, shards, (0.0, start - 4.0, 0.0), (2.0, 5.0, thick * 0.36), (0.0, 1.0, 0.0), (12.0, 28.0)))
    post = carried(post, shapes.turn("y", side * rng.uniform(50.0, 68.0)))
    lean = named["lean_cm"]
    post = carried(post, shapes.turn("z", -math.degrees(math.atan2(lean, long))), (0.0, FOOT_CM, side * HEAD_OUT_CM))
    other = parts[1 - split]
    return joined(made, *built([other]), post, packing(30 + piece["index"], made, level, store.picture))


def sling(level, out, around_cm, top_cm, low_cm):
    bow = np.linspace(0.0, math.pi, 9)
    path = np.concatenate([[[around_cm, top_cm, out]], np.stack([around_cm * np.cos(bow), low_cm - around_cm * np.sin(bow), np.full(9, out)], axis=-1), [[-around_cm, top_cm, out]]]) / shapes.METRE
    if LINKS[level] is None:
        return shapes.tube(path[[0, 1, 5, 9, 10]], 0.012, 3, shapes.METAL_TILE)
    return shapes.chain(path, *LINKS[level])


def torn_end(corners, seed):
    corners = corners.copy()
    up = corners[..., 1] * shapes.METRE
    waves = np.random.default_rng([TORN_SEED, seed]).uniform(0.0, 2.0 * math.pi, 3)
    x, z = corners[..., 0] * shapes.METRE, corners[..., 2] * shapes.METRE
    jag = 4.0 + 4.5 * np.sin(0.5 * x + waves[0]) + 2.5 * np.sin(1.3 * z + waves[1]) + 2.0 * np.sin(1.9 * (x - z) + waves[2])
    corners[..., 1] += jag * np.clip(1.0 - up / TORN_CM, 0.0, 1.0) / shapes.METRE
    return corners


def broken_cap(store, rng, piece, count, level):
    shards = (44, 16, 6)[level]
    top_cm, thick = 236.0, 18.0
    half_long = 151.0
    angle = math.degrees(math.asin(piece["sink_cm"] / half_long))
    outs = (15.0, -13.0)
    around, top = thick / 2.0 + 1.6, top_cm - FREE_CM - thick / 2.0
    rises = [math.tan(math.radians(angle)) * abs(out) for out in outs]
    hung = [{IRON: sling(level, out, around, top, up)} for out, up in zip(outs, rises)]
    iron = sum(len(one[IRON]) for one in hung)
    left, right, first, second = shares(count - iron - 4 * shards - TORN_LIDS[level], 1.0, 1.2, 1.0, 1.0)
    halves = []
    for side, part, short in ((-1.0, first, 2.5), (1.0, second, 3.5)):
        long = half_long - short
        made = store.pole(first_pole(piece) + 2, long, thick, level, 0.0 if side < 0 else 140.0)
        made = made if level == FAR_LEVEL else torn_end(made, int(side > 0))
        lying = carried(store.shut(made, part, level), shapes.turn("x", 90.0) if side > 0 else shapes.turn("x", -90.0), (0.0, 0.0, side * short))
        torn = splinters(rng, shards // 2, (0.0, 0.0, side * (short + 9.0)), (5.5, 5.5, 3.0), (0.0, 0.06, -side), (12.0, 32.0), (0.8, 2.4))
        whole = joined(lying, torn)
        halves.append(carried(whole, shapes.turn("x", -side * angle)))
    made = lifted(joined(*halves, *hung))
    ends = {side: underside(joined(made), side * HEAD_OUT_CM) for side in (-1.0, 1.0)}
    straight = standing(store, rng, first_pole(piece), -1.0, ends[-1.0], 21.0, left, level, lean_cm=3.0)
    bowed = standing(store, rng, first_pole(piece) + 1, 1.0, ends[1.0], 21.0, right, level, bow_cm=(7.0, 8.0), out_cm=FOOT_OUT_CM + 1.0)
    return joined(made, straight, bowed)


KINDS = {"sound": sound, "leaning": leaning, "bent_cap": bent_cap, "split_post": split_post, "broken_cap": broken_cap}


def nails(made, key):
    rng = np.random.default_rng([NAIL_SEED, *key])
    middle, facing = made[..., :3].mean(axis=1) * shapes.METRE, shapes.flat_normals(made[..., :3])
    side = np.sign(middle[:, 2])
    low, high = NAIL_UP_CM
    fit = (np.abs(middle[:, 2]) > NAIL_FROM_CM) & (middle[:, 1] > low) & (middle[:, 1] < high) & (-side * facing[:, 2] > 0.5) & (np.abs(facing[:, 1]) < 0.35)
    size = np.linalg.norm(np.cross(made[:, 1, :3] - made[:, 0, :3], made[:, 2, :3] - made[:, 0, :3]), axis=1) * fit
    if not size.any():
        return {}
    found = []
    for at in rng.choice(len(made), min(NAILS[0], int(rng.integers(2, NAILS[0] + 1)), int(fit.sum())), replace=False, p=size / size.sum()):
        out = glb.unit(facing[at] + rng.uniform(-0.3, 0.3, 3))
        across = glb.unit(np.cross(out, [1.0, 0.0, 0.0]))
        long = rng.uniform(*NAIL_CM) / shapes.METRE
        one = shapes.lathe([(0.003, -0.01), (0.003, long), (0.0085, long), (0.005, long + 0.003)], 3, shapes.METAL_TILE)
        found.append(shapes.moved(one, np.stack([across, out, np.cross(across, out)], axis=1), middle[at] / shapes.METRE))
    return {IRON: np.concatenate(found)}


def build(spec, piece, store, level):
    key = [spec["seed"], list(KINDS).index(piece["kind"]), piece["index"]]
    made = KINDS[piece["kind"]](store, np.random.default_rng(key), piece, piece["triangles"][level] - NAILS[level] * NAIL_TRIANGLES, level)
    if NAILS[level]:
        made = joined(made, nails(made[store.picture], key))
    return grime.painted(made, scan_import.labelled, key, FRESH, IRON, piece["kind"] == "bent_cap")
