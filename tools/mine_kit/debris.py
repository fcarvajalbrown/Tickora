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
BLOTS_CM = (5.0, 9.0, 17.0)
NOTHING = np.zeros((0, 3, 12))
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
COLLAR = "look_floor_stone"
COLLAR_TONE = (0.5, 0.45, 0.05)
COLLAR_SIDES = (9, 6)
COLLAR_ROWS = (((0.75, 0.0, 6.0), (1.0, 4.5, 3.2), (1.0, 13.0, -5.0)), ((0.75, 0.0, 6.0), (1.0, 13.0, -5.0)))
COLLAR_UNEVEN_CM = 1.3
COLLAR_SHADE = (0.34, 0.6)
COLLAR_STONES = (3, 0)
COLLAR_STONE_CM = (4.0, 9.0)
COLLAR_BED_CM = ((0.0, 20.0, 45.0), (8.5, 4.2, 0.0))
KEPT_CLEAR_CM = 115.5
COLLAR_IN_THE_OPEN_CM = 2.0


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


def out_of_the_way(along, side, half_cm=0.0):
    return side * np.maximum(side * along, KEPT_CLEAR_CM + half_cm)


def bed(along):
    return np.interp(HALF - np.abs(along), *COLLAR_BED_CM)


def collar(rng, level, middle, reach, in_the_open=False):
    sides = COLLAR_SIDES[level]
    side = 1.0 if middle[1] > 0.0 else -1.0
    clear = (lambda along, half_cm=0.0: along) if in_the_open else (lambda along, half_cm=0.0: out_of_the_way(along, side, half_cm))
    ground = (lambda along: np.full_like(along, COLLAR_IN_THE_OPEN_CM)) if in_the_open else bed
    turn = (np.arange(sides) + rng.uniform(-0.25, 0.25, sides)) / sides * 2.0 * np.pi
    wide = rng.uniform(0.75, 1.3, sides)
    rings = []
    for share, out, high in COLLAR_ROWS[level]:
        away = share * reach + out * wide
        along = clear(middle[1] + away * np.sin(turn))
        up = ground(along) + high + COLLAR_UNEVEN_CM * rng.uniform(-1.0, 1.0, sides)
        rings.append(np.stack([middle[0] + away * np.cos(turn), up, along], axis=-1) / shapes.METRE)
    points = np.concatenate([shapes.quads(inner, outer) for inner, outer in zip(rings, rings[1:])])
    down = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])[:, 1] < 0.0
    points = np.where(down[:, None, None], points[:, ::-1], points)
    made = [painted(rng, np.concatenate([points, shapes.smooth_normals(points, 75.0)], axis=-1), COLLAR_TONE, rng.uniform(*COLLAR_SHADE))]
    for _ in range(COLLAR_STONES[level]):
        long, angle = rng.uniform(*COLLAR_STONE_CM), rng.uniform(0.0, 2.0 * np.pi)
        size, away = (long, long * rng.uniform(0.5, 0.8), long * rng.uniform(0.6, 0.95)), reach + 0.4 * long
        along = float(clear(middle[1] + away * np.sin(angle), long / 2.0))
        at = np.array([middle[0] + away * np.cos(angle), float(ground(np.asarray(along))) + 3.0 + 0.1 * long, along])
        made.append(painted(rng, shapes.moved(forms.lump(rng, size, SMALL_CORNERS), None, at / shapes.METRE), FLOOR_TONE, rng.uniform(*COLLAR_SHADE)))
    return np.concatenate(made)


def collars(key, level, feet, in_the_open=False):
    if level >= len(COLLAR_SIDES):
        return NOTHING
    rng = np.random.default_rng([SEED, 5, *key])
    return together([collar(np.random.default_rng(rng.integers(2**32)), level, middle, reach, in_the_open) for middle, reach in feet])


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
