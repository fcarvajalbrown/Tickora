import math
import sys
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import grime
import shapes
import walls
import wood

SEED = 947
HALF = 150.0
TILE = 300.0
IRON = "rail_iron"
KINDS = ("curve", "swerve", "wreck")
LEVELS = 3
HEAD = ((-3.2, 0.0), (-3.2, 0.7), (-1.0, 1.5), (-0.6, 2.1), (-0.6, 4.5), (-1.8, 5.1), (-1.85, 6.3), (-1.4, 6.95), (-0.6, 7.0), (0.6, 7.0), (1.4, 6.95), (1.85, 6.3), (1.8, 5.1), (0.6, 4.5), (0.6, 2.1), (1.0, 1.5), (3.2, 0.7), (3.2, 0.0))
BLOCK = ((-1.4, 0.0), (-1.8, 7.0), (-0.6, 7.0), (0.6, 7.0), (1.8, 7.0), (1.4, 0.0))
TOP_CM = 0.1
WORN_WHOLE_CM = 0.8
WORN_EDGE = 0.6
WORN_UNEVEN = 0.45
WORN_BLOTS_CM = (37.0, 61.0, 97.0)
WORN_FACE_UP = 0.3
IRON_TILE_M = 0.4
RUST = np.array([0.13, 0.075, 0.05])
RUST_DEEP = np.array([0.085, 0.05, 0.036])
WORN = np.array([0.2, 0.182, 0.158])
DIRT_OVER_CM = (120.0, 190.0, 260.0)
RUST_CM = (180.0, 300.0, 480.0)
TORN_FROM = 0.62
SPILL_AT_CM = (6.0, -12.0)
SPILL_WIDE_CM = (26.0, 21.0)
SPILL_LUMPS = (130, 34, 0)
SPILL_CM = (1.2, 2.6)
DUSTY = np.array([0.064, 0.063, 0.066])
CLEAR_OF_A_RAIL_CM = 16.0
WRECK_BRIGHT = 0.35
WRECK_SHADE = 0.6
WRECK_LOWER_CM = 1.3
SPIKE_CM = (1.5, 1.3, 1.6)
CHAIR_CM = (8.5, 0.5, 9.6)
BURIED_PART = 0.3
BURIED_CM = 14.0
TORN_ENDS = ((0.14, 0.45), (0.66, 0.92))
TORN_LUMPS = (42, 14, 0)
BURIED_SLEEPER_CM = 3.0
BARE_IRON = (0.3, 0.65)
UP = np.array([0.0, 1.0, 0.0])
SPILL_PAINT = np.array([0.03, 0.95, 0.0, 0.52])
LUMP_LIT_FROM_ABOVE = 0.85
STATES = ("whole", "broken", "short", "gone")


def eased(values, low, high):
    return walls.eased(np.asarray(values, dtype=float), low, high)


class Way:
    def __init__(self, kind, told):
        self.kind = kind
        self.aside = told["swerve_aside_cm"]
        self.side = told["east"]
        self.long = {"curve": math.pi * HALF / 2.0, "wreck": told["wreck"]["long_cm"]}.get(kind, TILE)
        if kind == "swerve":
            steps = self.middle(np.linspace(0.0, 1.0, 400))
            self.long = float(np.linalg.norm(np.diff(steps, axis=0), axis=1).sum())

    def middle(self, part):
        part = np.asarray(part, dtype=float)
        if self.kind == "curve":
            angle = (part - 1.0) * math.pi / 2.0
            return np.stack([-HALF + HALF * np.cos(angle), self.side * (HALF + HALF * np.sin(angle))], axis=-1)
        along = -HALF + self.long * part if self.kind == "wreck" else -HALF + TILE * part
        if self.kind == "swerve":
            return np.stack([along, self.side * self.aside * (1.0 - part * part * (3.0 - 2.0 * part))], axis=-1)
        return np.stack([along, np.zeros_like(along)], axis=-1)

    def frame(self, part):
        part = np.asarray(part, dtype=float)
        ahead = self.middle(np.clip(part + 1e-3, 0.0, 1.0)) - self.middle(np.clip(part - 1e-3, 0.0, 1.0))
        ahead = ahead / np.linalg.norm(ahead, axis=-1, keepdims=True)
        across = np.stack([-ahead[..., 1], ahead[..., 0]], axis=-1)
        return self.middle(part), ahead, across

    def at(self, part, across_cm, up_cm):
        middle, _, across = self.frame(part)
        flat = middle + across * np.asarray(across_cm, dtype=float)[..., None]
        return np.stack([flat[..., 0], np.broadcast_to(np.asarray(up_cm, dtype=float), flat[..., 0].shape), flat[..., 1]], axis=-1)

    def placed(self, corners, part):
        middle, ahead, across = (value / shapes.METRE if index == 0 else value for index, value in enumerate(self.frame(part)))
        made = corners.copy()
        for start in (0, 3):
            along, over = corners[..., start], corners[..., start + 2]
            made[..., start] = along * ahead[0] + over * across[0]
            made[..., start + 2] = along * ahead[1] + over * across[1]
        made[..., 0] += middle[0]
        made[..., 2] += middle[1]
        return made


def facing(points, wanted):
    points = np.asarray(points, dtype=float).copy()
    found = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
    back = (found * wanted).sum(axis=-1) < 0.0
    points[back] = points[back][:, ::-1]
    found[back] = -found[back]
    return points, glb.unit(found)


def quads(first, second, third, fourth, wanted):
    points = np.concatenate([np.stack([first, second, third], axis=1), np.stack([first, third, fourth], axis=1)])
    return facing(points, np.concatenate([wanted, wanted]))


def box(middle, size):
    half = np.asarray(size, dtype=float) / 2.0
    corner = lambda x, y, z: np.asarray(middle, dtype=float) + half * np.array([x, y, z])
    sides = []
    for axis in range(3):
        for sign in (-1.0, 1.0):
            if axis == 1 and sign < 0.0:
                continue
            one, two = [other for other in range(3) if other != axis]
            ring = []
            for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                place = [0.0, 0.0, 0.0]
                place[axis], place[one], place[two] = sign, a, b
                ring.append(corner(*place))
            wanted = np.zeros(3)
            wanted[axis] = sign
            sides.append((ring, wanted))
    rings = np.array([ring for ring, _ in sides])
    wanted = np.array([wanted for _, wanted in sides])
    return quads(rings[:, 0], rings[:, 1], rings[:, 2], rings[:, 3], wanted)


def lump(rng, middle, size):
    turn = shapes.turn("y", rng.uniform(0.0, 360.0)) @ shapes.turn("x", rng.uniform(-30.0, 30.0))
    reach = np.array([size * rng.uniform(0.8, 1.5), size * rng.uniform(0.45, 0.8), size * rng.uniform(0.7, 1.2)])
    tips = (np.concatenate([np.eye(3), -np.eye(3)]) * reach * rng.uniform(0.7, 1.15, (6, 1))) @ turn.T
    found = []
    for x in (0, 3):
        for y in (1, 4):
            for z in (2, 5):
                found.append([tips[x], tips[y], tips[z]])
    found = np.array(found)
    points, normals = facing(found, found.mean(axis=1))
    return points + np.asarray(middle, dtype=float), glb.unit(normals + LUMP_LIT_FROM_ABOVE * UP)


def painted(points, normals, uv, paint):
    return np.concatenate([points / shapes.METRE, normals[:, None, :].repeat(3, axis=1), uv, paint], axis=-1)


def banked(told, across_cm):
    return told["bank_cm"] * np.exp(-(((np.abs(across_cm) - told["gauge_cm"] / 2.0) / told["bank_wide_cm"]) ** 2))


def ground(way, told, seed, rows, columns, sleepers, low):
    part = np.linspace(0.0, 1.0, rows)
    across = np.asarray(columns, dtype=float)
    s, w = np.meshgrid(part, across, indexing="ij")
    flat = way.at(s, w, 0.0)
    at = flat / shapes.METRE
    one, two, three = (np.clip(grime.blotches(np.random.default_rng([SEED, *seed, index]), at, sizes), -1.6, 1.6) for index, sizes in enumerate(((9.0, 17.0, 31.0), (5.0, 8.0, 13.0), (40.0, 70.0, 110.0))))
    ends = eased(np.minimum(s, 1.0 - s) * way.long, 0.0, told["meet_cm"])
    reach = told["half_cm"]
    ragged = 3.0 * two * ends
    inside = 1.0 - eased(np.abs(w) + ragged, reach - told["fade_cm"], reach)
    high = told["high_cm"] + ends * (told["rough_cm"] * one + 0.5 * told["rough_cm"] * two)
    for at_part, state, _ in sleepers:
        if state == "gone":
            near = np.exp(-(((s - at_part) * way.long / 9.0) ** 2)) * (1.0 - eased(np.abs(w), 40.0, 58.0))
            high = high - told["hollow_cm"] * near
    high = np.full_like(high, told["far_cm"]) if low else np.clip(high, 0.3, told["most_cm"])
    if not low:
        high = high + banked(told, w) * (1.0 + 0.1 * one * ends)
    height = inside * high - (1.0 - inside) * told["skirt_cm"]
    points = flat.copy()
    points[..., 1] = height
    between = 1.0 - eased(np.abs(w), 12.0, 27.0)
    trodden = np.clip(0.5 + 0.4 * between * eased(three + 0.5 * one, -0.8, 0.6) + 0.15 * one, 0.0, 1.0)
    coal = np.clip(told["coal"] * eased(two + 0.6 * three, -0.4, 0.9) * (1.0 - 0.5 * trodden), 0.0, 1.0)
    damp = told["damp"] * eased(three - 0.4 * two, 0.5, 1.3)
    shade = told["shade"] * (1.0 + 0.2 * one) * (1.0 - 0.35 * damp) * (0.8 + 0.2 * inside)
    paint = np.clip(np.stack([0.7 * trodden, 0.85 * coal, 0.9 * damp, shade], axis=-1), 0.0, 1.0)
    uv = np.stack([flat[..., 0] / TILE, flat[..., 2] / TILE], axis=-1)
    smooth = np.cross(np.gradient(points, axis=0), np.gradient(points, axis=1))
    smooth = glb.unit(np.where(smooth[..., 1:2] < 0.0, -smooth, smooth))
    grid = np.concatenate([points, smooth, uv, paint], axis=-1)
    a, b, c, d = grid[:-1, :-1], grid[1:, :-1], grid[1:, 1:], grid[:-1, 1:]
    made = np.concatenate([np.stack([a, b, c], axis=-2).reshape(-1, 3, 12), np.stack([a, c, d], axis=-2).reshape(-1, 3, 12)])
    corners, _ = facing(made[..., :3], np.broadcast_to(UP, (len(made), 3)))
    back = np.abs(corners - made[..., :3]).sum(axis=(1, 2)) > 0.0
    made[back] = made[back][:, ::-1]
    made[..., :3] /= shapes.METRE

    def level(part_at, across_at):
        row = np.clip(part_at * (rows - 1), 0, rows - 1.001)
        column = np.clip(np.interp(across_at, across, np.arange(len(across))), 0, len(across) - 1.001)
        r, c = int(row), int(column)
        fr, fc = row - r, column - c
        return float((1 - fr) * ((1 - fc) * height[r, c] + fc * height[r, c + 1]) + fr * ((1 - fc) * height[r + 1, c] + fc * height[r + 1, c + 1]))

    return made, level


def loose(rng, way, part, across, size, sunk, level_at):
    middle = way.at(part, across, max(0.0, level_at(part, across)) + sunk * size)
    points, normals = lump(rng, middle, size)
    uv = np.stack([points[..., 0] / 40.0, points[..., 2] / 40.0], axis=-1)
    paint = np.broadcast_to(np.array([0.04, 0.92, 0.0, rng.uniform(0.4, 0.62)]), (*points.shape[:2], 4))
    return painted(points, normals, uv, paint)


def lumps(rng, way, told, count, level_at):
    found = []
    for _ in range(count):
        part, across = rng.uniform(0.04, 0.96), rng.uniform(-told["half_cm"] + 8.0, told["half_cm"] - 8.0)
        if abs(abs(across) - told["gauge_cm"] / 2.0) < CLEAR_OF_A_RAIL_CM:
            continue
        size = rng.uniform(1.1, 2.6) * (1.6 if rng.uniform() < 0.15 else 1.0)
        found.append(loose(rng, way, part, across, size, 0.25, level_at))
    return found


def scattered(way, told, count, level_at):
    rng, half = np.random.default_rng([SEED, 21]), told["gauge_cm"] / 2.0
    found = []
    for order in range(count):
        if order % 3 == 2:
            part, across = rng.uniform(0.3, 0.8), rng.choice((-1.0, 1.0)) * rng.uniform(half + CLEAR_OF_A_RAIL_CM, 62.0)
        else:
            part, across = rng.uniform(*TORN_ENDS[order % 3]), rng.uniform(-60.0, 60.0)
        if abs(abs(across) - half) < CLEAR_OF_A_RAIL_CM:
            across = math.copysign(half + CLEAR_OF_A_RAIL_CM + rng.uniform(0.0, 14.0), across)
        found.append(loose(rng, way, part, across, rng.uniform(1.3, 4.0), 0.15, level_at))
    return found


def spilled(way, count, level_at):
    rng = np.random.default_rng([SEED, 23])
    found = []
    for _ in range(count):
        along, across = np.array(SPILL_AT_CM) + np.clip(rng.normal(size=2), -2.0, 2.0) * np.array(SPILL_WIDE_CM)
        on_track = min(along, way.long - HALF - 5.0)
        one = loose(rng, way, (on_track + HALF) / way.long, across, rng.uniform(*SPILL_CM), 0.1, level_at)
        one[..., 0] += (along - on_track) / shapes.METRE
        one[..., 8:12] = SPILL_PAINT * np.array([1.0, 1.0, 1.0, rng.uniform(0.6, 1.0)])
        found.append(one)
    return found


def laid_out(rng, way, told, wreck):
    count = max(2, round(way.long / told["sleepers_cm"][0]))
    shares = told["wreck"]["states"] if wreck else told["states"]
    found, before = [], "whole"
    for index in range(count):
        state = STATES[int(rng.choice(len(STATES), p=np.array(shares) / sum(shares)))]
        if state == "gone" and before == "gone":
            state = "broken"
        before = state
        part = (index + 0.5 + rng.uniform(-0.09, 0.09)) / count
        found.append((part, state, np.random.default_rng([SEED, 5, int(rng.integers(1 << 30))])))
    return found


def sleepers(way, told, key, laid, level):
    _, wide, thick, high = told["sleepers_cm"]
    wood_made = []
    for index, (part, state, rng) in enumerate(laid):
        if state == "gone" or (level == LEVELS - 1 and index % 2 and len(laid) > 3):
            continue
        whole = wide * rng.uniform(0.92, 1.06)
        if state == "broken":
            cut = rng.uniform(0.3, 0.7)
            gap = rng.uniform(2.0, 6.0)
            lengths = [(whole * cut - gap / 2.0, -whole / 2.0, 0.0, 0.0), (whole * (1.0 - cut) - gap / 2.0, -whole / 2.0 + whole * cut + gap / 2.0, rng.uniform(-9.0, 9.0), -rng.uniform(0.5, 1.6))]
        elif state == "short":
            kept = whole * rng.uniform(0.6, 0.78)
            lengths = [(kept, -whole / 2.0 if rng.uniform() < 0.5 else whole / 2.0 - kept, rng.uniform(-3.0, 3.0), -rng.uniform(0.0, 0.8))]
        else:
            lengths = [(whole, -whole / 2.0, 0.0, 0.0)]
        rows = (3, 1, 1)[level]
        for long, start, slew, sunk in lengths:
            torn = way.kind == "wreck"
            top = told["top_cm"] + rng.uniform(*(told["wreck"] if torn else told)["sunk_cm"]) + sunk - BURIED_SLEEPER_CM * (torn and part < BURIED_PART)
            deep, turned, shift = thick * rng.uniform(0.9, 1.15), rng.uniform(-4.0, 4.0) + slew, rng.uniform(-3.0, 3.0, 2)
            one = wood.board(np.random.default_rng([SEED, 9, int(rng.integers(1 << 30))]), long, deep, high, rows)
            pivot = np.array([0.0, 0.0, start + long / 2.0]) / shapes.METRE
            one = shapes.moved(one, shapes.turn("x", 90.0), np.array([0.0, top - high / 2.0, start]) / shapes.METRE)
            one[..., :3] -= pivot
            if torn:
                one = shapes.moved(one, shapes.turn("x", rng.choice((-1.0, 1.0)) * rng.uniform(*told["wreck"]["tilt_deg"])))
            one = shapes.moved(one, shapes.turn("y", turned), pivot + np.array([shift[0], 0.0, shift[1]]) / shapes.METRE)
            wood_made.append(way.placed(one, part))
    if not wood_made:
        return np.zeros((0, 3, 12))
    made = wood.toned(np.concatenate(wood_made), [SEED, *key], told["wood"])
    lying = eased(made[..., 4], 0.3, 0.9)
    dust = np.clip(told["dust"] * (0.55 + 0.45 * lying) * (1.0 + 0.25 * np.clip(grime.blotches(np.random.default_rng([SEED, 7, *key]), made[..., :3], (6.0, 11.0, 23.0)), -1.6, 1.6)), 0.0, 1.0)
    made[..., 10] = np.clip(np.maximum(made[..., 10], dust), 0.03, 1.0)
    made[..., 11] = np.clip(made[..., 11] * (1.0 - 0.55 * dust), 0.03, 1.0)
    return made


def rail_colours(points, normals, foot_cm, key, line, tall_cm=7.0):
    def spread(part, sizes):
        return np.clip(grime.blotches(np.random.default_rng([SEED, part, *key]), points / shapes.METRE, sizes), -1.6, 1.6)

    blots = spread(11, RUST_CM)
    dirt = eased(spread(13, DIRT_OVER_CM), 0.9, 1.5) * eased(normals[..., 1], 0.75, 0.97)[:, None]
    uneven = np.where(line < 1.0, 1.0 + WORN_UNEVEN * spread(17, WORN_BLOTS_CM), 1.0)
    worn_part = np.clip(line * uneven, 0.0, 1.0) * (1.0 - dirt)
    up = (points[..., 1] - foot_cm) * 7.0 / tall_cm
    low = np.maximum(1.0 - eased(up + 0.3 * blots, 0.6, 3.6), dirt)
    rust = RUST + (RUST_DEEP - RUST) * eased(blots, -0.9, 0.9)[..., None]
    side = rust + (DUSTY - rust) * (0.85 * low)[..., None]
    color = side + (WORN - side) * worn_part[..., None]
    return np.concatenate([np.clip(color, 0.03, 1.0), 0.1 + 0.6 * worn_part[..., None]], axis=-1)


def rail_run(way, parts, profile, foot_cm, sag, closed):
    profile = np.asarray(profile, dtype=float)
    rings = []
    for part in parts:
        middle, _, across = way.frame(part)
        flat = middle + across * profile[:, :1]
        rings.append(np.stack([flat[:, 0], foot_cm - sag(part) + profile[:, 1], flat[:, 1]], axis=-1))
    rings = np.array(rings)
    edges = np.roll(profile, -1, axis=0) - profile
    outward = np.stack([edges[:, 1], -edges[:, 0]], axis=-1)
    if ((profile[:, 0] * outward[:, 0] + (profile[:, 1] - 3.5) * outward[:, 1]).sum()) < 0.0:
        outward = -outward
    points, normals, line = [], [], []
    top = profile[:, 1].max()
    worn = np.where(profile[:, 1] < top - TOP_CM, 0.0, np.where(np.abs(profile[:, 0]) <= WORN_WHOLE_CM, 1.0, WORN_EDGE))
    for at in range(len(parts) - 1):
        _, _, across = way.frame((parts[at] + parts[at + 1]) / 2.0)
        for edge in range(len(profile) - 1):
            wanted = np.array([across[0] * outward[edge, 0], outward[edge, 1], across[1] * outward[edge, 0]])
            found = quads(rings[at, edge][None], rings[at + 1, edge][None], rings[at + 1, edge + 1][None], rings[at, edge + 1][None], wanted[None])
            points.append(found[0])
            normals.append(found[1])
            lies_up = outward[edge, 1] / np.linalg.norm(outward[edge]) > WORN_FACE_UP
            corners = np.stack([rings[at, edge], rings[at + 1, edge], rings[at + 1, edge + 1], rings[at, edge + 1]])
            nearest = np.linalg.norm(found[0][:, :, None] - corners, axis=-1).argmin(axis=-1)
            line.append(lies_up * worn[[edge, edge, edge + 1, edge + 1]][nearest])
    for at, sign in ((0, -1.0), (len(parts) - 1, 1.0)) if closed else ():
        _, ahead, _ = way.frame(parts[at])
        wanted = sign * np.array([ahead[0], 0.0, ahead[1]])
        last = len(profile) - 1
        rungs = [[edge, edge + 1, last - edge - 1, last - edge] for edge in range(len(profile) // 2 - 1)]
        fan = np.array([rings[at][three] for a, b, c, d in rungs for three in ([a, b, c], [a, c, d])])
        found = facing(fan, np.broadcast_to(wanted, (len(fan), 3)))
        points.append(found[0])
        normals.append(found[1])
        line.append(np.zeros((len(fan), 3)))
    return np.concatenate(points), np.concatenate(normals), np.concatenate(line)


class Bent:
    def __init__(self, way, across_cm, aside_cm):
        self.way, self.across_cm, self.aside_cm = way, across_cm, aside_cm

    def frame(self, part):
        middle, ahead, over = self.way.frame(part)
        return middle + over * (self.across_cm + self.aside_cm * max(0.0, float(part) - TORN_FROM) ** 2), ahead, over


def sagging(told, sway, wreck):
    def sag(part):
        wave = told["sag_cm"] * (0.5 + 0.5 * math.sin(2.0 * math.pi * part + sway))
        if wreck:
            return wave * min(1.0, 8.0 * part) + BURIED_CM * max(0.0, 1.0 - part / BURIED_PART) ** 2 + told["wreck"]["drop_cm"] * max(0.0, part - TORN_FROM) ** 2 * 6.9
        return wave * min(1.0, 8.0 * min(part, 1.0 - part))

    return sag


def small_iron(way, told, laid, joints, level, foot_cm, rails):
    tall_cm = told["rail_cm"]
    if level:
        return []
    found = []
    half = told["gauge_cm"] / 2.0
    for side, (start, end) in zip((-1.0, 1.0), rails):
        for part, state, _ in laid:
            if state == "gone" or not start <= part <= end or way.kind == "wreck" and not BARE_IRON[0] < part < BARE_IRON[1]:
                continue
            found.append((way, part, box([0.0, foot_cm - 0.1, side * half], CHAIR_CM)))
            for out in (-1.0, 1.0):
                found.append((way, part, box([out, foot_cm + 1.1, side * half + out * 3.1], SPIKE_CM)))
        for part in joints:
            if not start + 0.08 <= part <= end - 0.08:
                continue
            for out in (-1.0, 1.0):
                found.append((way, part, box([0.0, foot_cm + 0.45 * tall_cm, side * half + out * 1.0], [38.0, 0.34 * tall_cm, 0.9])))
                for bolt in (-13.0, -5.0, 5.0, 13.0):
                    found.append((way, part, box([bolt, foot_cm + 0.45 * tall_cm, side * half + out * 1.7], [1.4, 1.4, 0.7])))
    made = []
    for way, part, (points, normals) in found:
        corners = np.concatenate([points / shapes.METRE, normals[:, None, :].repeat(3, axis=1)], axis=-1)
        made.append(way.placed(corners, part))
    return made


def on_the_floor(part, across):
    return 0.0


def piece(spec, name, level):
    told = spec["rail"]
    parts = name.split("_")[2:]
    kind = parts[0] if parts[0] in KINDS else "straight"
    index = 0 if kind != "straight" else "abcdefghijklmnopqrstuvwxyz".index(parts[0])
    key = [("straight", *KINDS).index(kind), index]
    rng = np.random.default_rng([SEED, *key])
    wreck = kind == "wreck"
    way = Way(kind, told)
    laid = laid_out(rng, way, told, wreck)
    rows = max(2, round(way.long / told["cell_cm"][level]) + 1)
    columns = told["columns_cm"][level]
    earth, level_at = ([], on_the_floor) if wreck else ground(way, told, key, rows, columns, laid, level == LEVELS - 1)
    made = {told["material"]: [*([] if wreck else [earth]), *lumps(rng, way, told, round(told["lumps"][level] * way.long / TILE), level_at)]}
    if wreck:
        made[told["material"]] += scattered(way, told, TORN_LUMPS[level], level_at) + spilled(way, SPILL_LUMPS[level], level_at)
    timber = sleepers(way, told, key, laid, level)
    foot = told["top_cm"] - 0.2 - WRECK_LOWER_CM * wreck
    stations = max(2, round(way.long / told["rail_step_cm"][level] * (1.0 if kind != "straight" else 0.5)) + 1)
    joint = [rng.uniform(0.25, 0.75)] if kind == "straight" and told["joint"] else []
    ends = [(0.0, 1.0), (0.0, 1.0)]
    if wreck:
        ends = [(0.0, rng.uniform(0.62, 0.74)), (0.0, rng.uniform(0.84, 0.97))]
    sway = rng.uniform(0.0, 2.0 * math.pi, 2)
    tall = told["rail_cm"]
    profile = np.array(HEAD if level == 0 else BLOCK) * np.array([1.0, tall / 7.0])
    iron_points, iron_normals, unsunk, worn = [], [], [], []
    half = told["gauge_cm"] / 2.0
    for rail, (side, (start, end)) in enumerate(zip((-1.0, 1.0), ends)):
        sag = sagging(told, sway[rail], wreck)
        breaks = [start, *[cut for at in joint for cut in (at - 0.001, at + 0.001)], end]
        for run in range(0, len(breaks), 2):
            first, last = breaks[run], breaks[run + 1]
            count = max(2, round(stations * (last - first)) + 1)
            stretch = np.linspace(first, last, count)
            bent = Bent(way, side * half, told["wreck"]["aside_cm"] * side if wreck else 0.0)
            points, normals, line = rail_run(bent, list(stretch), profile, foot, sag, wreck or bool(joint))
            iron_points.append(points)
            iron_normals.append(normals)
            lifted = points.copy()
            if wreck:
                lifted[..., 1] += np.vectorize(sag)((points[..., 0] + HALF) / way.long)
            unsunk.append(lifted)
            worn.append(line)
    points, normals, unsunk = np.concatenate(iron_points), np.concatenate(iron_normals), np.concatenate(unsunk)
    bright = WRECK_BRIGHT if wreck else 1.0
    iron = np.concatenate([points / shapes.METRE, normals[:, None, :].repeat(3, axis=1), shapes.box_uv(points / shapes.METRE, IRON_TILE_M), rail_colours(unsunk, normals, foot, key, bright * np.concatenate(worn), tall)], axis=-1)
    extra = small_iron(way, told, laid, joint, level, foot, ends)
    if extra:
        extra = np.concatenate(extra)
        cm = extra[..., :3] * shapes.METRE
        flat = extra[:, 0, 3:6]
        iron = np.concatenate([iron, np.concatenate([extra, shapes.box_uv(extra[..., :3], IRON_TILE_M), rail_colours(cm, flat, foot - 2.0, [*key, 3], np.zeros(cm.shape[:2]))], axis=-1)])
    if made[told["material"]]:
        made[told["material"]] = np.concatenate(made[told["material"]])
    else:
        del made[told["material"]]
    if wreck:
        iron[..., 8:11] *= WRECK_SHADE
    made[IRON] = iron
    if len(timber):
        made[wood.TIMBER] = timber
    return made


def highest_cm(made):
    return max(float(corners[..., 1].max()) for corners in made.values()) * shapes.METRE
