import argparse
import json
import shutil
from pathlib import Path

import numpy as np
from PIL import Image

import handle
import tin
import sleeve as cloth

COAL = np.array((0.012, 0.012, 0.013))
COAL_MOST = 0.68
WARM = np.array((1.28, 0.95, 0.88))
SALLOW = np.array((1.04, 1.02, 0.8))
PALE = np.array((1.12, 1.16, 1.2))
VEIN = np.array((0.74, 0.86, 0.98))
SKIN = np.array((0.085, 0.053, 0.0385))
DULL = {
    "near_can": {"color": [0.5, 0.6, 0.64], "shine": 0.15},
    "near_wagon": {"color": [0.74, 0.78, 0.82], "shine": 0.12, "bumps": 1.7},
    "near_iron": {"color": [0.4, 0.46, 0.5], "shine": 0.14},
    "near_engine": {"color": [1.0, 1.0, 1.0], "shine": 0.16},
    "near_shade": {"shine": 0.15},
    "hand_flesh": {"shine": 0.06}, "hand_sleeve": {"shine": 0.05}, "hand_grip": {"shine": 0.2}}
GRIP_WOOD = np.array((0.15, 0.082, 0.04))
GRIP_GREASE = np.array((0.03, 0.02, 0.013))
NAIL = np.array((0.115, 0.075, 0.055))
SCAR = np.array((0.125, 0.1, 0.084))
SCARS = (
    ("metacarpal2", 0.62, 0.004, 0.021, 38.0),
    ("metacarpal1", 0.45, -0.006, 0.013, -64.0),
    ("metacarpal4", 0.7, 0.003, 0.016, 15.0),
    ("finger2-1", 0.55, 0.001, 0.009, 72.0),
    ("finger3-2", 0.4, -0.002, 0.007, 50.0),
    ("finger1-2", 0.5, 0.002, 0.011, -40.0),
)
VEINS = (
    (0.0016, 1.0, ((0.93, 0.33), (0.74, 0.3), (0.55, 0.2), (0.4, 0.22), (0.3, 0.13))),
    (0.0014, 0.9, ((0.93, 0.0), (0.78, 0.02), (0.64, 0.1), (0.55, 0.2))),
    (0.0015, 0.95, ((0.9, -0.3), (0.72, -0.26), (0.5, -0.12), (0.34, -0.17), (0.2, -0.1))),
    (0.0011, 0.7, ((0.72, -0.26), (0.66, -0.12), (0.64, 0.1))),
    (0.0015, 0.9, ((0.6, 0.6), (0.42, 0.5), (0.24, 0.42), (0.05, 0.4))),
)
THUMB_CREASES = 0.5
CREASES = {
    1: ((-0.0035, 0.0005, 0.35), (0.002, 0.0005, 0.4), (0.0065, 0.0005, 0.3)),
    2: ((-0.0052, 0.00035, 0.55), (-0.0029, 0.0004, 0.8), (-0.0006, 0.00045, 1.0), (0.0016, 0.0004, 0.9), (0.004, 0.00035, 0.6), (0.0062, 0.0003, 0.35)),
    3: ((-0.0026, 0.0003, 0.6), (-0.0008, 0.0004, 1.0), (0.0012, 0.00035, 0.75), (0.003, 0.0003, 0.4)),
}
TIN = np.array((0.085, 0.079, 0.07))
TIN_BARE = np.array((0.27, 0.255, 0.23))
TIN_RUSTY = np.array((0.06, 0.03, 0.016))
TIN_MUD = np.array((0.05, 0.036, 0.024))
TIN_RUST = "rust_coarse_01"
TIN_SCRATCHES = (
    (0.05, 0.03, 0.5, 0.03, 0.9),
    (0.095, 0.07, -0.35, 0.042, 0.7),
    (0.13, 0.015, 1.1, 0.026, 0.8),
    (0.16, 0.09, -0.7, 0.03, 1.0),
    (0.12, 0.062, 0.15, 0.05, 0.5),
    (0.2, 0.04, 2.0, 0.024, 0.7),
)
LINEN = np.array((0.03, 0.027, 0.023))
SWEAT = np.array((0.09, 0.07, 0.04))
THREAD_M = 0.0007
WEAVE_M = 0.000021
SOFT_FOLD_M = 0.0011
WORN = np.array((0.075, 0.066, 0.052))


def smooth(low, high, value):
    along = np.clip((value - low) / (high - low), 0.0, 1.0)
    return along * along * (3.0 - 2.0 * along)


def lattice(cells, seed):
    mixed = (cells[..., 0] * 73856093) ^ (cells[..., 1] * 19349663) ^ (cells[..., 2] * 83492791) ^ (seed * 2654435761)
    mixed = (mixed ^ (mixed >> 13)) * 1274126177
    return ((mixed ^ (mixed >> 16)) & 0xFFFF) / 65535.0


def noise(points, scale, seed):
    scaled = np.asarray(points, np.float64) * np.asarray(scale, np.float64)
    base = np.floor(scaled).astype(np.int64)
    part = scaled - base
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
        total = total + share * noise(points, np.asarray(scale, np.float64) * 2.0**octave, seed + octave * 17)
        reach += share
    return total / reach


def encoded(linear):
    linear = np.clip(linear, 0.0, 1.0)
    return np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)


def decoded(stored):
    return np.where(stored <= 0.04045, stored / 12.92, ((stored + 0.055) / 1.055) ** 2.4)


def spread(values, empty, rounds=24):
    values = values.copy()
    for _ in range(rounds):
        if not empty.any():
            break
        total = np.zeros_like(values)
        count = np.zeros(empty.shape, np.float32)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            total += np.roll(np.where(empty[..., None], 0.0, values), step, axis)
            count += np.roll(~empty, step, axis)
        found = empty & (count > 0)
        values[found] = total[found] / count[found][:, None]
        empty = empty & ~found
    return values


def blurred(values, rounds):
    for _ in range(rounds):
        values = (values + np.roll(values, 1, 0) + np.roll(values, -1, 0) + np.roll(values, 1, 1) + np.roll(values, -1, 1)) / 5.0
    return values


def relief(height, across_m, down_m, empty=None):
    right = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2.0 * across_m)
    up = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / (2.0 * down_m)
    if empty is not None:
        edge = empty | np.roll(empty, 1, 0) | np.roll(empty, -1, 0) | np.roll(empty, 1, 1) | np.roll(empty, -1, 1)
        right, up = np.where(edge, 0.0, right), np.where(edge, 0.0, up)
    normal = np.stack([-right, -up, np.ones_like(right)], axis=-1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return normal * 0.5 + 0.5


def write(path, values, quality):
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((np.clip(values, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)).save(path, quality=quality, subsampling=0)


def material(path, name, told=None):
    told = told or {"color": [1.0, 1.0, 1.0], "color_picture": f"textures/{name}.jpg", "metal": 1.0, "rough": 1.0, "surface_picture": f"textures/{name}_surface.jpg", "bumps_picture": f"normals/{name}.jpg"}
    told = {"format": "tickora-material", "version": 0, **told, **DULL.get(name, {})}
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(told, indent=2) + "\n", encoding="utf-8", newline="\n")


def line_fields(points, head, tail):
    axis = tail - head
    length = np.linalg.norm(axis)
    axis = axis / length
    along = (points - head) @ axis
    off = points - head - along[:, None] * axis
    return along, np.linalg.norm(off, axis=1), length


def scarred(points, bones, palm, back, wobble):
    seen = np.zeros(len(points))
    for name, share, aside, long, slant in SCARS:
        head, tail = bones[name]
        axis = (tail - head) / np.linalg.norm(tail - head)
        side = np.cross(axis, palm)
        side /= np.linalg.norm(side)
        turn = np.radians(slant)
        run = axis * np.cos(turn) + side * np.sin(turn)
        over = side * np.cos(turn) - axis * np.sin(turn)
        off = points - (head + (tail - head) * share + side * aside)
        along, across = off @ run, off @ over + 0.0012 * (wobble - 0.5)
        line = np.exp(-((across / 0.00055) ** 2)) * (1 - smooth(0.35 * long, 0.5 * long, np.abs(along)))
        near = 1 - smooth(0.016, 0.022, np.abs(off @ palm))
        seen = np.maximum(seen, line * near * smooth(0.3, 0.6, back))
    return seen


def crossed(points, bones, palm):
    wrist = bones["wrist"][1]
    heads = [bones[f"finger{finger}-1"][0] for finger in (2, 3, 4, 5)]
    ahead = (heads[1] + heads[2]) / 2.0 - wrist
    long = np.linalg.norm(ahead)
    ahead = ahead / long
    across = heads[0] - heads[3]
    across = across - ahead * (across @ ahead) - palm * (across @ palm)
    wide = np.linalg.norm(across)
    across = across / wide
    middle = (heads[0] + heads[3]) / 2.0
    share = lambda at: np.stack([(at - wrist) @ ahead / long, (at - middle) @ across / wide], axis=-1)
    return share(points), np.array((long, wide)), share(np.array(heads))


def veined(points, bones, palm, back):
    at, sizes, _ = crossed(points, bones, palm)
    drift = np.stack([noise(points, (34, 34, 34), 101) - 0.5, noise(points, (34, 34, 34), 103) - 0.5], axis=1)
    at = at * sizes + 0.0065 * drift
    seen = np.zeros(len(points))
    for wide, strength, line in VEINS:
        stops = np.array(line) * sizes
        near = np.full(len(points), 9.0)
        for start, end in zip(stops, stops[1:]):
            along = end - start
            part = np.clip((at - start) @ along / (along @ along), 0.0, 1.0)
            near = np.minimum(near, np.linalg.norm(at - start - part[:, None] * along, axis=1))
        seen = np.maximum(seen, strength * np.exp(-((near / wide) ** 2)))
    return seen * smooth(0.55, 0.9, back) * (0.65 + 0.35 * noise(points, (60, 60, 60), 107))


def creases(along, wobble, joint, finger):
    seen = np.zeros(len(along))
    for at, wide, strength in CREASES[joint]:
        at = at + 0.0007 * (lattice(np.array((finger, joint, int(at * 1e5))), 5) - 0.5)
        seen = np.maximum(seen, strength * np.exp(-(((along - at + 0.0022 * (wobble - 0.5)) / wide) ** 2)))
    return seen


def cells(points, size, seed):
    scaled = points / size
    base = np.floor(scaled).astype(np.int64)
    first, second = np.full(len(points), 9.0), np.full(len(points), 9.0)
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dz in (-1, 0, 1):
                cell = base + np.array((dx, dy, dz))
                spot = cell + np.stack([lattice(cell, seed + axis) for axis in range(3)], axis=1)
                away = np.linalg.norm(scaled - spot, axis=1)
                closer = away < first
                second = np.where(closer, first, np.minimum(second, away))
                first = np.where(closer, away, first)
    return 1.0 - smooth(0.0, 0.16, second - first)


def skin(made, out, quality):
    facts = json.loads((made / "arm.json").read_text(encoding="utf-8"))
    place = np.load(made / "skin_position.npy")
    facing = np.load(made / "skin_normal.npy")
    photo = decoded(np.load(made / "skin_photo.npy"))
    nail = np.load(made / "skin_nail.npy")[..., 0]
    shade = np.load(made / "skin_shade.npy")[..., 0]
    size = place.shape[0]
    empty = np.abs(place).sum(axis=2) == 0.0
    inside = ~empty
    points = place[inside].astype(np.float64)
    normals = facing[inside].astype(np.float64)
    bones = {name: (np.array(head), np.array(tail)) for name, (head, tail) in facts["bones"].items()}
    back = np.clip(normals @ (-np.array(facts["palm"])) * 1.6 + 0.35, 0.0, 1.0)
    height = np.zeros(len(points))
    creased = np.zeros(len(points))
    on_finger = np.zeros(len(points))
    between = np.zeros(len(points))
    knuckles = np.zeros(len(points))
    palm = np.array(facts["palm"])
    wobble = cloudy(points, (260, 260, 260), 3, 2)
    slow = cloudy(points, (140, 140, 140), 109, 2)
    broken = smooth(0.3, 0.62, cloudy(points, (210, 210, 210), 83, 2))
    for finger in range(1, 6):
        for joint in (1, 2, 3):
            head, tail = bones[f"finger{finger}-{joint}"]
            along, off, length = line_fields(points, head, tail)
            here = (1 - smooth(0.009, 0.016, off)) * smooth(-0.01, 0.002, along) * (1 - smooth(length - 0.001, length + 0.009, along))
            on_finger = np.maximum(on_finger, here)
            side = np.cross((tail - head) / length, palm)
            side /= np.linalg.norm(side)
            if finger > 1:
                between = np.maximum(between, here * smooth(0.45, 0.85, np.abs(normals @ side)))
            if finger == 1 and joint == 1:
                continue
            deep = (0.00012, 0.0005, 0.00038)[joint - 1]
            fold = creases(along, slow, joint, finger) * (1 - smooth(0.011, 0.017, off)) * (0.25 + 0.75 * back) * (0.45 + 0.55 * broken) * (THUMB_CREASES if finger == 1 else 1.0)
            knuckles = np.maximum(knuckles, np.exp(-((along / 0.0085) ** 2)) * (1 - smooth(0.012, 0.02, off)) * back)
            height -= deep * fold
            creased = np.maximum(creased, fold * (0.35 if joint == 1 else 1.0))
            if joint == 1:
                height += 0.0009 * np.exp(-((along / 0.006) ** 2)) * np.exp(-((off / 0.012) ** 2)) * back
    at, sizes, tops = crossed(points, bones, palm)
    for top in tops:
        line = top[1] * (0.3 + 0.7 * np.clip(at[:, 0], 0.0, 1.0))
        beside = (at[:, 1] - line) * sizes[1]
        within = smooth(0.12, 0.45, at[:, 0]) * (1 - smooth(0.93, 1.02, at[:, 0]))
        height += 0.0011 * np.exp(-((beside / 0.0026) ** 2)) * within * back
    gaps = np.max([np.exp(-(((at[:, 1] - (one[1] + two[1]) / 2.0) * sizes[1] / 0.0042) ** 2) - (((at[:, 0] - 0.98) * sizes[0] / 0.011) ** 2)) for one, two in zip(tops, tops[1:])], axis=0) * back
    height -= 0.0012 * gaps
    veins = veined(points, bones, palm, back)
    height += 0.00055 * veins
    head, tail = bones["wrist"]
    along, off, _ = line_fields(points, head, tail)
    for at in (-0.004, 0.001, 0.006):
        fold = np.exp(-(((along - at + 0.004 * (wobble - 0.5)) / 0.0005) ** 2)) * (1 - smooth(0.03, 0.045, off)) * smooth(0.35, 0.6, cloudy(points, (90, 90, 90), 29 + int(at * 1000), 2))
        height -= 0.0002 * fold
        creased = np.maximum(creased, 0.3 * fold)
    web = cloudy(points, (700, 700, 700), 11, 3)
    net = np.abs(cloudy(points, (330, 330, 330), 5, 2) - 0.5) * 2.0
    plates = cells(points + 0.0006 * (wobble - 0.5)[:, None], 0.0017, 127)
    height += 0.00008 * (web - 0.5) - 0.00005 * (1 - smooth(0.0, 0.12, net)) * back - 0.00006 * plates * (0.3 + 0.7 * back)
    nails = nail[inside]
    rim = np.clip(nails * (1.0 - nails) * 4.0, 0.0, 1.0)
    height += 0.00034 * smooth(0.4, 0.9, nails) - 0.0006 * rim
    scars = scarred(points, bones, palm, back, wobble)
    height += 0.0001 * scars
    blotch = cloudy(points, (38, 38, 38), 7)
    fine = cloudy(points, (420, 420, 420), 13, 3)
    pores = smooth(0.62, 0.78, noise(points, (950, 950, 950), 89))
    smudge = smooth(0.47, 0.68, 0.7 * cloudy(points, (75, 75, 75), 97, 3) + 0.3 * fine)
    nail_rims = smooth(0.02, 0.3, nails) * (1 - smooth(0.6, 0.95, nails))
    hidden = smooth(0.2, 0.75, 1.0 - shade[inside])
    worn = np.clip(knuckles + 0.5 * veins, 0.0, 1.0)
    coal = 0.13 + 0.5 * smooth(0.36, 0.74, blotch) + 0.42 * smudge + 0.95 * creased + 0.4 * hidden + 0.05 * on_finger + 0.14 * between + 0.6 * gaps + 0.95 * np.maximum(rim, nail_rims) + 0.25 * pores + 0.16 * plates + 0.35 * (fine - 0.5) - 0.12 * worn
    coal = coal * (1 - 0.7 * scars)
    under_the_nail = smooth(0.35, 0.6, cloudy(points, (520, 520, 520), 61, 2)) * smooth(0.3, 0.9, nails)
    coal = np.clip(coal * (1.0 - 0.3 * smooth(0.5, 0.95, nails)) + 0.3 * under_the_nail, 0.0, 1.0)
    tone = photo[inside]
    tone = (tone / tone.mean(axis=0)) ** 1.5 * SKIN
    red = np.clip(0.7 * knuckles + 0.3 * smooth(0.5, 0.75, cloudy(points, (55, 55, 55), 67, 3)), 0.0, 1.0)[:, None]
    sallow = smooth(0.45, 0.7, cloudy(points, (30, 30, 30), 71, 3))[:, None]
    pale = 0.7 * smooth(0.5, 0.72, cloudy(points, (85, 85, 85), 73, 3))[:, None]
    tone = tone * (1 + (WARM - 1) * red) * (1 + (SALLOW - 1) * sallow) * (1 + (PALE - 1) * pale)
    tone = tone * (1 + (VEIN - 1) * (0.7 * veins)[:, None])
    tone = tone * (1 - 0.75 * smooth(0.3, 0.9, nails)[:, None]) + NAIL * 0.75 * smooth(0.3, 0.9, nails)[:, None]
    tone = tone * (1 - 0.9 * coal[:, None]) + COAL * 0.9 * coal[:, None]
    tone = tone * (1 - 0.55 * scars[:, None]) + SCAR * 0.55 * scars[:, None]
    tone = tone * ((0.5 + 0.5 * shade[inside]) * (1 - 0.12 * between))[:, None]
    rough = 0.97 - 0.03 * smooth(0.4, 0.7, cloudy(points, (60, 60, 60), 23, 2)) + 0.03 * coal - 0.3 * smooth(0.5, 0.9, nails) * (1 - coal)
    colour = np.zeros((size, size, 3))
    colour[inside] = encoded(tone)
    surface = np.zeros((size, size, 3))
    surface[inside] = np.stack([shade[inside] ** 0.7, np.clip(rough, 0.2, 1.0), np.zeros(len(points))], axis=1)
    high = np.zeros((size, size))
    high[inside] = height
    across = np.linalg.norm(np.roll(place, -1, 1) - np.roll(place, 1, 1), axis=2) / 2.0
    down = np.linalg.norm(np.roll(place, 1, 0) - np.roll(place, -1, 0), axis=2) / 2.0
    edge = empty | np.roll(empty, 1, 0) | np.roll(empty, -1, 0) | np.roll(empty, 1, 1) | np.roll(empty, -1, 1)
    usual = float(np.median(across[~edge]))
    across = np.where(edge, usual, np.clip(across, usual * 0.3, usual * 3.0))
    down = np.where(edge, usual, np.clip(down, usual * 0.3, usual * 3.0))
    bumps = relief(high, across, down, empty)
    print("skin: metres a texel", round(usual, 6), "coal mean", round(float(coal.mean()), 3), "colour mean", np.round(tone.mean(axis=0), 4))
    write(out / "textures" / "hand_flesh.jpg", spread(colour, empty), quality)
    write(out / "textures" / "hand_flesh_surface.jpg", spread(surface, empty), quality)
    write(out / "normals" / "hand_flesh.jpg", spread(bumps, empty), quality)
    material(out / "materials" / "hand_flesh.material.json", "hand_flesh")


def sleeve(out, size, quality):
    rows, columns = np.meshgrid(np.arange(size), np.arange(size), indexing="ij")
    u = (columns + 0.5) / size
    along = cloth.LONG_M * (rows + 0.5) / size
    round_m = u * cloth.ROUND_M
    turn, girth = 2.0 * np.pi * u, cloth.ROUND_M / (2.0 * np.pi)
    tube = np.stack([(girth * np.cos(turn)).ravel(), (girth * np.sin(turn)).ravel(), along.ravel()], axis=1)
    flat = np.stack([round_m.ravel(), along.ravel(), np.zeros(size * size)], axis=1)
    field = lambda scale, seed, octaves=4: cloudy(tube, scale, seed, octaves).reshape(size, size)
    whole = cloth.cloth(u, along)
    _, modelled = cloth.fine_field()
    at_row = (rows[:, 0] + 0.5) / size * cloth.FINE_ALONG
    at_column = (columns[0] + 0.5) / size * cloth.FINE_ROUND
    low_row, low_column = np.clip(at_row.astype(int), 0, cloth.FINE_ALONG - 1), at_column.astype(int) % cloth.FINE_ROUND
    part_row, part_column = (at_row - low_row)[:, None], (at_column - at_column.astype(int))[None, :]
    next_column = (low_column + 1) % cloth.FINE_ROUND
    in_the_mesh = (modelled[low_row][:, low_column] * (1 - part_column) + modelled[low_row][:, next_column] * part_column) * (1 - part_row) + (modelled[low_row + 1][:, low_column] * (1 - part_column) + modelled[low_row + 1][:, next_column] * part_column) * part_row
    warp, weft = np.floor(round_m / THREAD_M), np.floor(along / THREAD_M)
    over = ((warp + weft) % 2.0) * 2.0 - 1.0
    thick_warp = lattice(np.stack([warp, warp * 0, warp * 0], axis=-1).astype(np.int64), 3)
    thick_weft = lattice(np.stack([weft, weft * 0, weft * 0], axis=-1).astype(np.int64), 5)
    weave = WEAVE_M * over * np.sin(np.pi * (round_m / THREAD_M % 1.0)) * np.sin(np.pi * (along / THREAD_M % 1.0))
    uneven = lattice(np.stack([warp, weft, warp * 0], axis=-1).astype(np.int64), 29)
    weave *= (0.7 + 0.6 * np.where(over > 0, thick_warp, thick_weft)) * 2.0 * uneven
    rumpled = SOFT_FOLD_M * (field((38, 38, 55), 9, 3) - 0.5) * smooth(cloth.BAND_M, cloth.BAND_M + 0.01, along)
    band_seam = np.exp(-(((along - cloth.BAND_M + 0.0025) / 0.0007) ** 2))
    hem_seam = np.exp(-(((along - cloth.HEM_M - 0.0012) / 0.0006) ** 2))
    thread_ends = 0.0006 + 0.003 * lattice(np.stack([np.floor(warp / 2.0), warp * 0, warp * 0], axis=-1).astype(np.int64), 53) ** 2
    frayed = along < thread_ends
    loose = frayed & (np.floor(warp / 2.0) % 2.0 == 0.0)
    fine = whole - in_the_mesh + weave + rumpled - 0.00025 * (band_seam + hem_seam) - 0.0004 * (frayed & ~loose)
    crease = np.clip((cloth.blurred(whole, 0.0016, 0.0016) - whole) / 0.0007, 0.0, 1.0)
    valley = np.clip((cloth.blurred(whole, 0.008, 0.008) - whole) / 0.0035, 0.0, 1.0)
    ridge = np.clip((whole - cloth.blurred(whole, 0.006, 0.006)) / 0.0025, 0.0, 1.0)
    blotch = field((16, 16, 16), 7)
    smear = field((40, 40, 14), 17, 3)
    slub = 0.5 * cloudy(flat, (500, 14, 1), 59, 2).reshape(size, size) + 0.5 * cloudy(flat, (14, 500, 1), 61, 2).reshape(size, size)
    thread = 0.92 + 0.16 * np.where(over > 0, thick_warp, thick_weft) + 0.05 * weave / WEAVE_M + 0.8 * (slub - 0.5)
    faded = smooth(0.4, 0.75, field((20, 20, 14), 47, 3))
    worn_edge = (1 - smooth(0.0, 0.006, along)) * smooth(0.4, 0.6, field((70, 70, 40), 89, 3))
    threadbare = np.clip(0.9 * worn_edge + 0.75 * ridge + 0.5 * smooth(0.45, 0.7, field((30, 30, 30), 71, 3)) * smooth(0.5, 0.62, along / cloth.LONG_M), 0.0, 1.0)
    tone = LINEN[None, None, :] * (thread * (0.85 + 0.45 * faded))[..., None]
    tone = tone * (1 - 0.55 * threadbare[..., None]) + WORN * (thread * 0.55 * threadbare)[..., None]
    stain = smooth(0.52, 0.78, field((9, 9, 9), 41))
    tone = tone * (1 - 0.6 * stain[..., None]) + SWEAT * 0.6 * stain[..., None]
    band = 1 - smooth(cloth.BAND_M - 0.004, cloth.BAND_M + 0.03, along)
    edge = 1 - smooth(0.0, 0.009, along)
    grimed = smooth(0.35, 0.7, field((55, 55, 30), 83, 3))
    coal = 0.12 + band * (0.44 + 0.42 * grimed) + 0.3 * edge * (1 - worn_edge) + 0.3 * smooth(0.4, 0.75, blotch) + 0.45 * smooth(0.5, 0.8, smear) + 0.24 * crease + 0.16 * valley + 0.25 * (band_seam + hem_seam) - 0.3 * ridge
    coal = np.clip(coal, 0.0, COAL_MOST + 0.12)
    tone = tone * (1 - 0.86 * coal[..., None]) + COAL * 0.86 * coal[..., None]
    tone = np.where(loose[..., None], tone * 1.6, np.where(frayed[..., None], COAL * 0.6, tone))
    shade = 1.0 - 0.2 * crease - 0.1 * valley * (1.0 - crease)
    tone = tone * (0.55 + 0.45 * shade)[..., None]
    surface = np.stack([shade, np.clip(0.92 - 0.1 * coal, 0.0, 1.0), np.zeros_like(shade)], axis=-1)
    print("sleeve: colour mean", np.round(tone.mean(axis=(0, 1)), 4), "coal mean", round(float(coal.mean()), 3), "steepest relief", round(float(np.abs(np.gradient(fine, cloth.LONG_M / size, axis=0)).max()), 2))
    write(out / "textures" / "hand_sleeve.jpg", encoded(tone)[::-1], quality)
    write(out / "textures" / "hand_sleeve_surface.jpg", surface[::-1], quality)
    write(out / "normals" / "hand_sleeve.jpg", relief(fine[::-1], cloth.ROUND_M / size, cloth.LONG_M / size), quality)
    material(out / "materials" / "hand_sleeve.material.json", "hand_sleeve")


def picture(path, size):
    return np.asarray(Image.open(path).convert("RGB").resize((size, size), Image.LANCZOS), np.float64) / 255.0


def lantern(made, out, model, quality):
    place = np.load(made / "lantern_position.npy").astype(np.float64)
    facing = np.load(made / "lantern_normal.npy").astype(np.float64)
    size = place.shape[0]
    empty = np.abs(place).sum(axis=2) == 0.0
    inside = ~empty
    points, normals = place[inside], facing[inside]
    folder = Path(model) / "textures"
    tone = decoded(picture(next(folder.glob("*_diff_*.jpg")), size))
    kind = picture(next(folder.glob("*_arm_*.jpg")), size)
    relief_picture = picture(next(folder.glob("*_nor_gl_*.jpg")), size)
    high = points[:, 2]
    blotch = cloudy(points, (60, 60, 60), 3)
    streak = cloudy(points, (150, 150, 14), 9, 3)
    soot = np.clip(smooth(0.165, 0.215, high) * (0.55 + 0.6 * blotch) + 0.35 * smooth(0.5, 0.8, streak) * smooth(0.12, 0.2, high), 0.0, 1.0)
    dust = 0.55 * smooth(0.3, 0.9, normals[:, 2]) * (0.5 + 0.5 * blotch) + 0.25 * smooth(0.45, 0.75, cloudy(points, (25, 25, 25), 21))
    dark = np.clip(soot + dust * (1 - soot), 0.0, 1.0)
    colour = tone[inside] * 0.8
    colour = colour * (1 - 0.88 * dark[:, None]) + COAL * 0.88 * dark[:, None]
    shown = np.zeros((size, size, 3))
    shown[inside] = encoded(colour)
    surface = np.zeros((size, size, 3))
    surface[inside] = np.stack([kind[inside][:, 0], np.clip(kind[inside][:, 1] * (1 - dark) + 0.92 * dark, 0.0, 1.0), kind[inside][:, 2] * (1 - 0.8 * dark)], axis=1)
    print("lantern: colour mean", np.round(colour.mean(axis=0), 4), "soot mean", round(float(soot.mean()), 3))
    write(out / "textures" / "hand_lantern.jpg", spread(shown, empty), quality)
    write(out / "textures" / "hand_lantern_surface.jpg", spread(surface, empty), quality)
    write(out / "normals" / "hand_lantern.jpg", relief_picture, quality)
    material(out / "materials" / "hand_lantern.material.json", "hand_lantern")


def shutter(out, textures, size, quality):
    folder = Path(textures) / TIN_RUST
    tone = decoded(picture(folder / f"{TIN_RUST}_1k_Color.jpg", size))
    grain = picture(folder / f"{TIN_RUST}_1k_Displacement.jpg", size)[..., 0]
    rows, columns = np.meshgrid(np.arange(size), np.arange(size), indexing="ij")
    along, high = (columns + 0.5) / size * tin.ROUND_M, (1.0 - (rows + 0.5) / size) * tin.HIGH_M
    flat = np.stack([along.ravel(), high.ravel(), np.zeros(size * size)], axis=1)
    field = lambda scale, seed, octaves=4: cloudy(flat, scale, seed, octaves).reshape(size, size)
    fine, blotch = field((420, 420, 1), 5, 3), field((38, 38, 1), 7)
    runs = field((190, 14, 1), 9, 3)
    rim = np.minimum(high, tin.HIGH_M - high)
    rib = np.abs(high - tin.RIB_M)
    dents = tin.pushed_in(along, high)
    lip = np.hypot(*np.gradient(dents, tin.HIGH_M / size, tin.ROUND_M / size))
    rubbed = np.exp(-((np.minimum(np.abs(rim - 0.003), rib) / 0.0013) ** 2)) + 0.45 * smooth(0.16, 0.3, lip)
    bare = smooth(0.62, 0.8, rubbed * (0.75 + 0.9 * (fine - 0.5)) + 0.35 * blotch)
    scratches = np.zeros((size, size))
    for start, up, slant, long, deep in TIN_SCRATCHES:
        run = (along - start) * np.cos(slant) + (high - up) * np.sin(slant)
        off = (high - up) * np.cos(slant) - (along - start) * np.sin(slant)
        scratches = np.maximum(scratches, deep * np.exp(-((off / 0.00035) ** 2)) * ((run > 0.0) & (run < long)))
    crease = np.exp(-(((rib - 0.0045) / 0.002) ** 2)) + np.exp(-(((rim - 0.007) / 0.002) ** 2))
    rust = np.clip(smooth(0.48, 0.64, 0.6 * blotch + 0.4 * fine) + 0.5 * crease * smooth(0.35, 0.6, fine), 0.0, 1.0)
    soot = 0.75 * smooth(0.055, tin.HIGH_M, high + 0.03 * (blotch - 0.5))
    mud = smooth(0.4, 0.55, 0.5 * runs + 0.5 * blotch) * (1.0 - smooth(0.01, 0.06, high)) + 0.35 * smooth(0.52, 0.7, runs)
    dirt = np.clip(soot + 0.7 * mud + 0.35 * crease + 45.0 * dents * smooth(0.4, 0.7, blotch), 0.0, 0.9) * (1.0 - 0.8 * bare)
    colour = TIN * (0.75 + 0.5 * fine)[..., None]
    red = tone / tone.mean(axis=(0, 1)) * TIN_RUSTY
    colour = colour * (1 - 0.85 * rust[..., None]) + red * 0.85 * rust[..., None]
    colour = colour * (1 - dirt[..., None]) + (COAL * 1.3 + TIN_MUD * mud[..., None]) * dirt[..., None]
    shown = np.clip(bare + 0.6 * scratches, 0.0, 1.0)
    colour = colour * (1 - shown[..., None]) + TIN_BARE * shown[..., None]
    rough = np.clip(0.55 + 0.35 * rust + 0.35 * dirt - 0.2 * shown, 0.3, 1.0)
    metal = np.clip(0.75 * (1 - rust) * (1 - dirt) + 0.2 * shown, 0.0, 1.0)
    height = 0.0004 * rust * (grain - 0.5) + 0.00012 * (fine - 0.5) - 0.00015 * scratches - 0.0006 * dents / 0.0045 * smooth(0.45, 0.6, blotch)
    print("tin: colour mean", np.round(colour.mean(axis=(0, 1)), 4), "bare", round(float(bare.mean()), 3), "rust", round(float(rust.mean()), 3), "dirt", round(float(dirt.mean()), 3), "lip", round(float(lip.max()), 3))
    write(out / "textures" / "hand_shutter.jpg", encoded(colour), quality)
    write(out / "textures" / "hand_shutter_surface.jpg", np.stack([1.0 - 0.35 * np.clip(crease, 0.0, 1.0), rough, metal], axis=-1), quality)
    write(out / "normals" / "hand_shutter.jpg", relief(height, tin.ROUND_M / size, tin.HIGH_M / size), quality)
    material(out / "materials" / "hand_shutter.material.json", "hand_shutter")


def glass(out, size):
    rows, columns = np.meshgrid(np.arange(size), np.arange(size), indexing="ij")
    u, v = (columns + 0.5) / size, 1.0 - (rows + 0.5) / size
    ring = np.stack([np.cos(2 * np.pi * u).ravel(), np.sin(2 * np.pi * u).ravel(), v.ravel() * 2.0], axis=1)
    cloud = cloudy(ring, (3, 3, 3), 7).reshape(size, size)
    runs = cloudy(ring, (9, 9, 1.2), 13, 3).reshape(size, size)
    speck = cloudy(ring, (40, 40, 40), 19, 2).reshape(size, size)
    smoked = v + 0.22 * (cloud - 0.5) + 0.1 * (runs - 0.5) > 0.74
    foot = v - 0.05 * (cloud - 0.5) < 0.07
    smudge = (cloud * 0.6 + runs * 0.4 > 0.63) & (v > 0.3)
    there = smoked | foot | smudge | (speck > 0.8)
    tone = 0.035 + 0.05 * runs
    values = np.stack([tone * 1.05, tone * 0.95, tone * 0.8, there.astype(np.float64)], axis=-1)
    path = out / "textures" / "hand_glass.png"
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray((np.clip(values, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8), "RGBA").save(path, optimize=True)
    material(out / "materials" / "hand_glass.material.json", "hand_glass", {"color": [1.0, 1.0, 1.0], "color_picture": "textures/hand_glass.png", "metal": 0.0, "rough": 0.2, "drawn": "cut_out", "cut_at": 0.5})
    print("glass: shown share", round(float(there.mean()), 3))


def grip(out, size, quality):
    down, across = np.meshgrid((np.arange(size) + 0.5) / size, (np.arange(size) + 0.5) / size, indexing="ij")
    far, turn = (1.0 - down) * handle.LONG_M, 2.0 * np.pi * across
    points = np.stack([handle.ROUND_M * np.cos(turn), handle.ROUND_M * np.sin(turn), far], axis=-1).reshape(-1, 3)
    field = lambda scale, seed, octaves=4: cloudy(points, scale, seed, octaves).reshape(size, size)
    grain, fine = field((900, 900, 45), 3), field((700, 700, 700), 5, 3)
    blotch, nicks = field((90, 90, 70), 7), field((260, 260, 1500), 9, 2)
    cracks = smooth(0.66, 0.72, field((520, 520, 22), 11, 2))
    along = far + handle.PROFILE_M[0][0]
    iron = np.maximum(1 - smooth(-0.0003, 0.0003, along - handle.IRON_BEYOND_M[0]), smooth(-0.0003, 0.0003, along - handle.IRON_BEYOND_M[1]))
    held = 1 - smooth(0.018, 0.036, np.abs(along - 0.002))
    colour = GRIP_WOOD * (0.45 + 1.0 * grain)[..., None]
    dark = np.clip(0.55 * smooth(0.4, 0.7, blotch) + 0.35 * held + 0.8 * cracks + 0.5 * smooth(0.66, 0.74, nicks), 0.0, 0.92)[..., None]
    colour = colour * (1 - dark) + GRIP_GREASE * dark
    rusty = smooth(0.4, 0.62, 0.6 * blotch + 0.4 * fine)[..., None]
    metal = TIN * 0.6 * (0.6 + 0.8 * fine)[..., None] * (1 - rusty) + TIN_RUSTY * rusty
    colour = colour * (1 - iron[..., None]) + metal * iron[..., None]
    rough = (0.78 - 0.26 * held + 0.15 * (fine - 0.5)) * (1 - iron) + (0.5 + 0.35 * rusty[..., 0]) * iron
    height = 0.0003 * grain - 0.0006 * cracks - 0.0003 * smooth(0.66, 0.74, nicks) * (1 - iron) + 0.0002 * fine * iron
    surface = np.stack([np.ones_like(rough), np.clip(rough, 0.05, 1.0), 0.6 * iron * (1 - rusty[..., 0])], axis=-1)
    write(out / "textures" / "hand_grip.jpg", encoded(colour), quality)
    write(out / "textures" / "hand_grip_surface.jpg", surface, quality)
    write(out / "normals" / "hand_grip.jpg", relief(height, 2.0 * np.pi * handle.ROUND_M / size, handle.LONG_M / size), quality)
    material(out / "materials" / "hand_grip.material.json", handle.MATERIAL)
    print("grip: colour", np.round(colour.mean(axis=(0, 1)), 3))


def copy_meshes(made, out):
    (out / "meshes").mkdir(parents=True, exist_ok=True)
    for name in ("hand_lamp", "hand_can", "hand_reach", "hand_lantern", "hand_lamp_shutter", "hand_lamp_flame"):
        shutil.copyfile(made / f"{name}.glb", out / "meshes" / f"{name}.glb")


def main():
    parser = argparse.ArgumentParser(description="Paint the pictures of the player's skin and sleeve: colour, relief and surface, from what arm.py baked in the rest pose.")
    parser.add_argument("made")
    parser.add_argument("out")
    parser.add_argument("--only", choices=("skin", "sleeve", "lantern", "tin", "grip"))
    parser.add_argument("--model", default="C:/Projects/Tickora/work/hand/models/Lantern_01")
    parser.add_argument("--textures", default="C:/Projects/Tickora/work/cc0")
    parser.add_argument("--sleeve-size", type=int, default=2048)
    parser.add_argument("--quality", type=int, default=86)
    args = parser.parse_args()
    made, out = Path(args.made), Path(args.out)
    if args.only in (None, "skin"):
        skin(made, out, args.quality)
    if args.only in (None, "sleeve"):
        sleeve(out, args.sleeve_size, args.quality)
    if args.only in (None, "lantern"):
        lantern(made, out, args.model, args.quality)
        glass(out, 512)
    if args.only in (None, "tin"):
        shutter(out, args.textures, 512, args.quality)
    if args.only in (None, "grip"):
        grip(out, 256, args.quality)
    if args.only is None:
        copy_meshes(made, out)


if __name__ == "__main__":
    main()
