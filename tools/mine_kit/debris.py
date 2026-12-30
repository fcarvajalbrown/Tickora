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
COLLAR_TONE = (0.35, 0.6, 0.05)
COLLAR_SIDES = (13, 6)
COLLAR_ROWS = (((0.75, 0.0, 4.2), (1.0, 2.5, 3.4), (1.0, 8.0, 1.2), (1.0, 17.0, -6.0)), ((0.75, 0.0, 4.2), (1.0, 15.0, -5.0)))
COLLAR_UNEVEN_CM = 1.3
COLLAR_WIDE = (0.55, 1.35)
COLLAR_AT_THE_POST = 0.6
COLLAR_SHADE = (0.26, 0.4)
COLLAR_STONES = (6, 0)
COLLAR_STONE_CM = (3.0, 8.5)
COLLAR_STONE_OUT_CM = (0.0, 9.0)
COLLAR_BED_CM = ((0.0, 20.0, 45.0), (8.5, 4.2, 0.0))
KEPT_CLEAR_CM = 115.5
FOOT_GRID = ((26, 4), (10, 2))
FOOT_HALF_CM = 149.9
FOOT_BEHIND_CM = -3.0
FOOT_TOP_CM = 14.8
FOOT_REACH_CM = 29.0
FOOT_REACH_MOST_CM = 33.5
FOOT_ENDS_AT_CM = -4.0
FOOT_MOST_HIGH_CM = 17.5
FOOT_ROUGH_CM = 1.3
FOOT_WAVES = ((0.9, 97.0), (0.7, 41.0), (0.5, 19.0))
FOOT_CALM_AT_THE_ENDS_CM = 25.0
FOOT_IN_THE_JOINT = 0.5
FOOT_GROUND_CM = ((0.0, 8.0, 18.0, 27.0, 35.0), (14.5, 11.0, 6.0, 1.5, 0.0))
FOOT_BRICKS = (3, 6)
FOOT_STONES = (26, 0)
FOOT_STONES_IN_THE_JOINT = 0.6
FOOT_STONE_CM = (3.0, 9.5)
BRICK_CM = (22.0, 6.0, 10.5)
BRICK_TONE = (0.0, 0.9, 0.0)
BRICK_SHADE = (0.35, 0.7)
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
    wide = rng.uniform(*COLLAR_WIDE, sides)
    rings = []
    for share, out, high in COLLAR_ROWS[level]:
        away = share * reach + out * wide
        along = clear(middle[1] + away * np.sin(turn))
        up = ground(along) + high + COLLAR_UNEVEN_CM * rng.uniform(-1.0, 1.0, sides)
        rings.append(np.stack([middle[0] + away * np.cos(turn), up, along], axis=-1) / shapes.METRE)
    points = np.concatenate([shapes.quads(inner, outer) for inner, outer in zip(rings, rings[1:])])
    down = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])[:, 1] < 0.0
    points = np.where(down[:, None, None], points[:, ::-1], points)
    mound = painted(rng, np.concatenate([points, shapes.smooth_normals(points, 75.0)], axis=-1), COLLAR_TONE, rng.uniform(*COLLAR_SHADE))
    away = np.hypot(points[..., 0] * shapes.METRE - middle[0], points[..., 2] * shapes.METRE - middle[1])
    mound[..., 11] *= COLLAR_AT_THE_POST + (1.0 - COLLAR_AT_THE_POST) * walls.eased(away, reach, reach + 9.0)
    made = [mound]
    for _ in range(COLLAR_STONES[level]):
        long, angle = rng.uniform(*COLLAR_STONE_CM), rng.uniform(0.0, 2.0 * np.pi)
        size, away = (long, long * rng.uniform(0.5, 0.8), long * rng.uniform(0.6, 0.95)), reach + 0.4 * long + rng.uniform(*COLLAR_STONE_OUT_CM)
        along = float(clear(middle[1] + away * np.sin(angle), long / 2.0))
        at = np.array([middle[0] + away * np.cos(angle), float(ground(np.asarray(along))) + float(np.interp(away - reach, (0.0, 8.0, 15.0), (3.4, 1.4, -0.5))) + 0.15 * long, along])
        made.append(painted(rng, shapes.moved(forms.lump(rng, size, SMALL_CORNERS), None, at / shapes.METRE), FLOOR_TONE, rng.uniform(*COLLAR_SHADE)))
    return np.concatenate(made)


def collars(key, level, feet, in_the_open=False):
    if level >= len(COLLAR_SIDES):
        return NOTHING
    rng = np.random.default_rng([SEED, 5, *key])
    return together([collar(np.random.default_rng(rng.integers(2**32)), level, middle, reach, in_the_open) for middle, reach in feet])


def foot_line(key, along):
    rng = np.random.default_rng([SEED, 7, *key])
    waves = sum(share * np.sin(along * 2.0 * np.pi / long + rng.uniform(0.0, 2.0 * np.pi)) for share, long in FOOT_WAVES)
    return waves * walls.eased(HALF - np.abs(along), 0.0, FOOT_CALM_AT_THE_ENDS_CM)


def foot_of_wall(told, key, level):
    rng = np.random.default_rng([SEED, 8, *key])
    columns, rows = FOOT_GRID[level]
    along = np.linspace(-FOOT_HALF_CM, FOOT_HALF_CM, columns + 1)
    along[1:-1] += rng.uniform(-0.3, 0.3, columns - 1) * 2.0 * FOOT_HALF_CM / columns
    share = np.linspace(0.0, 1.0, rows + 1)
    wave, other = foot_line(key, along), foot_line([1, *key], along)
    top, reach = FOOT_TOP_CM + 2.4 * wave, np.minimum(FOOT_REACH_CM + 5.0 * other, FOOT_REACH_MOST_CM)
    grid_share, grid_top = np.meshgrid(share, top, indexing="ij")
    out = grid_share * reach
    rough = np.concatenate([np.zeros((1, columns + 1)), rng.uniform(-1.0, 1.0, (rows - 1, columns + 1)), np.zeros((1, columns + 1))]) * FOOT_ROUGH_CM
    up = grid_top + (FOOT_ENDS_AT_CM - grid_top) * grid_share**0.8 + rough * walls.eased(HALF - np.abs(along), 0.0, 12.0)
    out[0] = FOOT_BEHIND_CM
    points = np.stack([out, np.minimum(up, FOOT_MOST_HIGH_CM), np.broadcast_to(along, out.shape)], axis=-1) / shapes.METRE
    quads = in_quads(points)
    down = np.cross(quads[:, 1] - quads[:, 0], quads[:, 2] - quads[:, 0])[:, 1] < 0.0
    quads = np.where(down[:, None, None], quads[:, ::-1], quads)
    strip = painted(rng, np.concatenate([quads, shapes.smooth_normals(quads, 60.0)], axis=-1), told["tone"], told["shade"])
    strip[..., 11] *= FOOT_IN_THE_JOINT + (1.0 - FOOT_IN_THE_JOINT) * walls.eased(quads[..., 0] * shapes.METRE, 0.0, 9.0)
    return np.concatenate([strip, *fallen_bricks(rng, level), *foot_stones(rng, level, told["tone"])])


def in_quads(points):
    a, b, c, d = points[:-1, :-1], points[1:, :-1], points[1:, 1:], points[:-1, 1:]
    return np.concatenate([np.stack([a, b, c], axis=2).reshape(-1, 3, 3), np.stack([a, c, d], axis=2).reshape(-1, 3, 3)])


def ground_at_wall(out):
    return float(np.interp(out, *FOOT_GROUND_CM))


def broken_brick(rng, long):
    size = np.array([long, BRICK_CM[1], BRICK_CM[2]]) / 2.0 / shapes.METRE
    ways = np.array([[x, y, z] for x in (-1.0, 1.0) for y in (-1.0, 1.0) for z in (-1.0, 1.0)])
    worn = ways * (1.0 - rng.uniform(0.0, 0.12, ways.shape))
    lost = ways[int(rng.integers(8))]
    chips = [lost * np.where(np.arange(3) == axis, 1.0 - rng.uniform(0.25, 0.7), 1.0) for axis in range(3)]
    kept = [corner for corner, way in zip(worn, ways) if (way != lost).any()]
    return forms.hull(np.array([*kept, *chips]) * size)


def fallen_bricks(rng, level):
    made = []
    for middle in rng.uniform(-110.0, 110.0, int(rng.integers(*FOOT_BRICKS))):
        for _ in range(int(rng.integers(1, 4))):
            own = np.random.default_rng(rng.integers(2**32))
            whole = own.uniform() < 0.45
            long = BRICK_CM[0] if whole else own.uniform(7.0, 14.0)
            out, along = own.uniform(12.0, 20.0), float(np.clip(middle + own.normal() * 15.0, -128.0, 128.0))
            turn = shapes.turn("y", own.uniform(0.0, 360.0)) @ shapes.turn("x", own.uniform(-24.0, 24.0)) @ shapes.turn("z", own.uniform(-12.0, 12.0))
            brick = shapes.moved(broken_brick(own, long), turn, np.array([out, ground_at_wall(out) + own.uniform(1.6, 3.0), along]) / shapes.METRE)
            if level == 0:
                made.append(painted(own, brick, BRICK_TONE, own.uniform(*BRICK_SHADE)))
    return made


def foot_stones(rng, level, tone):
    made = []
    for _ in range(FOOT_STONES[level]):
        long = FOOT_STONE_CM[0] + (FOOT_STONE_CM[1] - FOOT_STONE_CM[0]) * rng.uniform() ** 2
        out, along = (rng.uniform(1.0, 6.0) if rng.uniform() < FOOT_STONES_IN_THE_JOINT else rng.uniform(6.0, 31.0 - long / 2.0)), rng.uniform(-142.0, 142.0)
        at = np.array([out, ground_at_wall(out) + 0.15 * long, along])
        stone = shapes.moved(forms.lump(rng, (long, 0.65 * long, 0.8 * long), 6), None, at / shapes.METRE)
        made.append(painted(rng, stone, BRICK_TONE if rng.uniform() < 0.6 else tone, rng.uniform(*BRICK_SHADE)))
    return made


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
