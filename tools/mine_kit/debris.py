import numpy as np

import forms
import grime
import shapes
import walls

SEED = 971
HALF = walls.TILE_CM / 2.0
CORNERS = ((1, 1), (-1, 1), (-1, -1), (1, -1))
SMALL_CM = 10.0
SMALL_CORNERS = 7
LIP_CORNERS = 14
BLOTS_CM = (5.0, 9.0, 17.0)
NOTHING = np.zeros((0, 3, 12))
LIP_LARGE_CM = (20.0, 27.0)
LIP_SMALL_CM = (7.0, 11.0)
LIP_LARGE_EVERY = 3
LIP_MOST = 9
LIP_LOWEST_CM = -13.0
LIP_OUT_CM = (2.0, 8.0)
LIP_BARE = 0.7
LIP_BARE_CM = (18.0, 48.0)
LIP_SEEN_FAR_CM = 13.0
LIP_TONE = (0.5, 0.45, 0.05)
LIP_SHADE = (0.16, 0.26)
REACH_CM = 33.0
FIRST_CM = (13.0, 22.0)
CRUMB_CM = (4.0, 15.0)
HEAPS = (1, 3)
STONES = (4, 8)
STONES_IN_A_CORNER = (3, 6)
SPREAD_CM = 18.0
FLOOR_TONE = (0.0, 0.85, 0.0)
FLOOR_SHADE = (0.72, 1.0)
MOUTH_TONE = (0.4, 0.55, 0.1)
MOUTH_SHADE = (0.4, 0.66)


def painted(rng, corners, tone, shade):
    points = corners[..., :3]
    blots = np.clip(grime.blotches(rng, points, BLOTS_CM), -1.0, 1.0)
    dusty = 0.8 + 0.2 * walls.eased(corners[..., 4], -0.3, 0.8)
    light = np.clip(shade * (1.0 + 0.2 * blots) * dusty, 0.05, 1.0)
    uv = forms.wrapped(points, walls.TILE_CM / shapes.METRE) + rng.uniform(0.0, 1.0, 2)
    return np.concatenate([points, corners[..., 3:6], uv, np.broadcast_to(tone, (*points.shape[:2], 3)), light[..., None]], axis=-1)


def corners_of(long_cm, level):
    return 10 if level == 0 and long_cm >= SMALL_CM else SMALL_CORNERS


def together(made):
    return np.concatenate(made) if made else NOTHING


def lip(seed, level):
    rng = np.random.default_rng([SEED, 1, *seed])
    along, made = -HALF + rng.uniform(0.0, 12.0), []
    for order in range(LIP_MOST):
        long = rng.uniform(*(LIP_SMALL_CM if order % LIP_LARGE_EVERY else LIP_LARGE_CM))
        size = (long * rng.uniform(0.85, 1.1), long * rng.uniform(0.6, 0.85), long)
        lean, twist = rng.uniform(-12.0, 12.0, 2)
        out, up, shade = rng.uniform(*LIP_OUT_CM), rng.uniform(-2.0, 1.0), rng.uniform(*LIP_SHADE)
        own = np.random.default_rng(rng.integers(2**32))
        middle = min(along + long / 2.0, HALF - long / 2.0)
        if level == 0 or level == 1 and long >= LIP_SEEN_FAR_CM:
            stone = shapes.moved(forms.lump(own, size, LIP_CORNERS if level == 0 else SMALL_CORNERS), shapes.turn("x", lean) @ shapes.turn("y", twist), np.array([out, up, middle]) / shapes.METRE)
            stone[..., 1] += max(0.0, LIP_LOWEST_CM / shapes.METRE - float(stone[..., 1].min()))
            made.append(painted(own, stone, LIP_TONE, shade))
        bare = rng.uniform(*LIP_BARE_CM) * (rng.uniform() < LIP_BARE)
        if along + long >= HALF:
            break
        along += long * rng.uniform(0.6, 0.95) + bare
    return together(made)


def heaped(rng, level, count, place, tone, shades):
    made = []
    for order in range(count):
        long = rng.uniform(*FIRST_CM) if order == 0 else CRUMB_CM[0] + (CRUMB_CM[1] - CRUMB_CM[0]) * rng.uniform() ** 2
        size = (long, long * rng.uniform(0.45, 0.75), long * rng.uniform(0.6, 0.95))
        turn, shade = rng.uniform(0.0, 360.0), rng.uniform(*shades)
        out, up, along = place(rng, long)
        own = np.random.default_rng(rng.integers(2**32))
        if level == 0 or level == 1 and order == 0:
            stone = shapes.moved(forms.lump(own, size, corners_of(long, level)), shapes.turn("y", turn), np.array([out, up + 0.2 * size[1], along]) / shapes.METRE)
            made.append(painted(own, stone, tone, shade))
    return made


def from_wall(rng, long):
    return rng.uniform(long / 2.0 + 1.0, REACH_CM - long / 2.0)


def feet(seed, level, sides, corners, bare, ground):
    made = []
    for side, rock in enumerate(sides):
        if not rock or side in bare:
            continue
        rng = np.random.default_rng([SEED, 2, *seed, side])
        for _ in range(int(rng.integers(*HEAPS))):
            middle = rng.uniform(-110.0, 110.0)

            def beside(rng, long):
                away = HALF - from_wall(rng, long)
                along = float(np.clip(middle + SPREAD_CM * rng.normal(), long / 2.0 + 2.0 - HALF, HALF - 2.0 - long / 2.0))
                x, z = ((away, along), (along, away), (-away, along), (along, -away))[side]
                return x, ground(x, z), z

            made += heaped(rng, level, int(rng.integers(*STONES)), beside, FLOOR_TONE, FLOOR_SHADE)
    for index, (row, column) in enumerate(CORNERS):
        beside_it = (index, (index + 1) % 4)
        between = all(sides[side] and side not in bare for side in beside_it)
        if not corners[index] and not between:
            continue
        rng = np.random.default_rng([SEED, 3, *seed, index])

        def in_the_corner(rng, long):
            x, z = row * (HALF - from_wall(rng, long)), column * (HALF - from_wall(rng, long))
            return x, ground(x, z), z

        made += heaped(rng, level, int(rng.integers(*STONES_IN_A_CORNER)), in_the_corner, FLOOR_TONE, FLOOR_SHADE)
    return together(made)


def mouth(seed, level, half_cm, ground):
    rng = np.random.default_rng([SEED, 4, *seed])
    made = []
    for _ in range(3):
        middle = rng.uniform(-half_cm, half_cm)

        def before(rng, long):
            out = from_wall(rng, long)
            return out, ground(out), middle + SPREAD_CM * rng.normal()

        made += heaped(rng, level, int(rng.integers(*STONES)), before, MOUTH_TONE, MOUTH_SHADE)
    return together(made)
