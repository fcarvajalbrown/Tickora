import math
import random

ONE = 65536
SUITES = {"distance": 1, "cast": 2, "toi": 3, "hull": 4, "manifold": 5, "triangle": 6, "level": 7}
WORLD = 8
SPHERE, CAPSULE, BOX, CLOUD, CYLINDER, CONE, ROCK, SCALED_BOX, TRANSFORMED = range(9)
GRID_MESH, WAVE_MESH, BOX_MESH, MESH, HEIGHT_FIELD = range(9, 14)
JOINTS = ("distance", "motor", "parallel", "prismatic", "revolute", "spherical", "weld", "filter")
STATIC, KINEMATIC, DYNAMIC = range(3)
FINE_CELL = ONE // 8
TICK = 1092
NO_TRACE = -1
UPRIGHT = [0, 0, 0, ONE]
CAPSULE_RADIUS = 0.2
FLOOR_HALF = 20.0
CAPSULE_HALF_LENGTH = 0.25


def raw(value):
    return math.floor(value * ONE + 0.5)


def raws(values):
    return [raw(value) for value in values]


class Dice(random.Random):
    def __init__(self, seed, suite, index):
        super().__init__(f"{seed}:{suite}:{index}")

    def chance(self, share):
        return self.random() < share

    def flag(self, share=0.5):
        return int(self.chance(share))

    def direction(self):
        while True:
            parts = [self.uniform(-1.0, 1.0) for _ in range(3)]
            length = math.hypot(*parts)
            if 0.1 < length <= 1.0:
                return [part / length for part in parts]

    def vector(self, reach):
        return [self.uniform(-reach, reach) for _ in range(3)]

    def size(self, low, high):
        value = self.uniform(low, high)
        return max(0.125, round(value * 8) / 8) if self.chance(0.4) else value

    def turn(self):
        choice = self.random()
        if choice < 0.25:
            return UPRIGHT
        if choice < 0.35:
            axis = [0.0, 0.0, 0.0]
            axis[self.randrange(3)] = self.choice((-1.0, 1.0))
            return turn_about(axis, math.pi / 2)
        if choice < 0.55:
            return turn_about(self.direction(), self.uniform(0.0, 0.05))
        return turn_about(self.direction(), self.uniform(-math.pi, math.pi))


def turn_about(axis, angle):
    half = 0.5 * angle
    return raws([part * math.sin(half) for part in axis] + [math.cos(half)])


def ball(dice, low=0.1, high=0.6):
    return [SPHERE, 0, 0, 0, raw(dice.size(low, high))]


def pill(dice, low=0.1, high=0.5):
    half = [part * dice.size(0.1, 0.6) for part in dice.direction()]
    if dice.chance(0.4):
        half = [0.0, dice.size(0.1, 0.6), 0.0]
    return [CAPSULE, *raws(-part for part in half), *raws(half), raw(dice.size(low, high))]


def box(dice, low=0.15, high=0.8):
    half = [dice.size(low, high) for _ in range(3)]
    if dice.chance(0.2):
        half = [half[0]] * 3
    return [BOX, *raws(half), 0, 0, 0, *UPRIGHT]


def cloud_points(dice, count, reach):
    shape = dice.choice(("ball", "grid", "slab", "shell"))
    if shape == "grid":
        return [[dice.randrange(-2, 3) * reach / 2 for _ in range(3)] for _ in range(count)]
    if shape == "slab":
        return [[dice.uniform(-reach, reach), dice.uniform(-reach, reach) / 8, dice.uniform(-reach, reach)] for _ in range(count)]
    if shape == "shell":
        return [[part * reach for part in dice.direction()] for _ in range(count)]
    return [dice.vector(reach) for _ in range(count)]


def cloud(dice, reach=0.7):
    count = dice.randint(6, 24)
    points = cloud_points(dice, count, reach)
    return [CLOUD, count, dice.choice((8, 16, 32)), *(value for point in points for value in raws(point))]


def hull(dice):
    choice = dice.random()
    if choice < 0.5:
        return box(dice)
    if choice < 0.8:
        return cloud(dice)
    if choice < 0.9:
        return [CYLINDER, raw(dice.size(0.3, 1.2)), raw(dice.size(0.2, 0.6)), 0, dice.randint(3, 16)]
    return [ROCK, raw(dice.size(0.3, 0.8))]


def solid(dice):
    return dice.choice((ball, pill, hull))(dice)


def proxy(dice):
    kind = dice.randrange(5)
    reach = dice.choice((0.02, 0.5, 1.0, 1.0, 3.0, 40.0))
    if kind == 0:
        points = [dice.vector(reach) if dice.chance(0.5) else [0.0, 0.0, 0.0]]
    elif kind == 1:
        half = dice.vector(reach)
        points = [[-part for part in half], half]
    elif kind == 2:
        points = [dice.vector(reach) for _ in range(3)]
    elif kind == 3:
        half = [dice.size(0.1, reach + 0.1) for _ in range(3)]
        points = [[x * half[0], y * half[1], z * half[2]] for x in (-1, 1) for y in (-1, 1) for z in (-1, 1)]
    else:
        points = cloud_points(dice, dice.randint(4, 24), reach)
    radius = dice.size(0.05, 0.5) if dice.chance(0.4) else 0.0
    return [len(points), raw(radius), *(value for point in points for value in raws(point))], reach


def distance(dice, _):
    first, reach_a = proxy(dice)
    second, reach_b = proxy(dice)
    place = dice.vector(1.3 * (reach_a + reach_b))
    if dice.chance(0.2):
        place = [round(part) for part in place]
    turn = dice.turn()
    moved = [part + dice.uniform(-0.02, 0.02) for part in place]
    next_turn = turn if dice.chance(0.5) else dice.turn()
    return [*first, *second, dice.flag(), *raws(place), *turn, *raws(moved), *next_turn]


def cast(dice, _):
    first, reach_a = proxy(dice)
    second, reach_b = proxy(dice)
    reach = reach_a + reach_b
    side = dice.direction()
    start = [part * reach * dice.uniform(0.2, 3.0) for part in side]
    aim = dice.vector(0.7 * reach)
    path = [(to - begin) * dice.uniform(0.3, 2.0) for begin, to in zip(start, aim)]
    if dice.chance(0.05):
        path = [0.0, 0.0, 0.0]
    fraction = ONE if dice.chance(0.8) else raw(dice.uniform(0.1, 1.0))
    return [*first, *second, *raws(start), *dice.turn(), *raws(path), fraction, dice.flag()]


def sweep(dice, start, end, spin):
    turn = dice.turn()
    axis = dice.direction()
    half = 0.5 * dice.uniform(-spin, spin)
    ax, ay, az, aw = (*(part * math.sin(half) for part in axis), math.cos(half))
    bx, by, bz, bw = (value / ONE for value in turn)
    after = [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
    length = math.hypot(*after)
    center = dice.vector(0.1) if dice.chance(0.3) else [0.0, 0.0, 0.0]
    return [*raws(center), *raws(start), *raws(end), *turn, *raws(part / length for part in after)]


def toi(dice, _):
    first, reach_a = proxy(dice)
    second, reach_b = proxy(dice)
    reach = reach_a + reach_b
    start = [part * reach * dice.uniform(0.6, 3.0) for part in dice.direction()]
    aim = dice.vector(0.7 * reach)
    end = [begin + (to - begin) * dice.uniform(0.3, 2.0) for begin, to in zip(start, aim)]
    still = [0.0, 0.0, 0.0]
    shift = dice.vector(0.3 * reach) if dice.chance(0.3) else still
    spin = dice.choice((0.0, 0.1, 1.0, 3.0))
    return [*first, *second, *sweep(dice, still, shift, spin), *sweep(dice, start, end, spin), ONE]


def hulls(dice, _):
    kind = dice.choice((BOX, CLOUD, CLOUD, CLOUD, CYLINDER, CONE, ROCK, SCALED_BOX, TRANSFORMED))
    reach = dice.choice((0.05, 0.5, 1.0, 5.0, 50.0))
    place = [*raws(dice.vector(reach)), *dice.turn()]
    scale = raws(dice.choice((-1, 1)) * dice.uniform(0.3, 2.0) for _ in range(3))
    count = dice.randint(3, 48)
    points = [value for point in cloud_points(dice, count, reach) for value in raws(point)]
    most = dice.choice((4, 6, 8, 16, 32, 64, 128))
    half = raws(dice.size(0.1, 1.0) * reach for _ in range(3))
    if kind == BOX:
        return [kind, *half, *place]
    if kind == CLOUD:
        return [kind, count, most, *points]
    if kind == CYLINDER:
        return [kind, half[0], half[1], raw(dice.uniform(-1, 1)), dice.randint(3, 32)]
    if kind == CONE:
        return [kind, *half, dice.randint(4, 32)]
    if kind == ROCK:
        return [kind, half[0]]
    if kind == SCALED_BOX:
        return [kind, *half, *place, *scale]
    return [kind, count, most, *points, *place, *scale]


def reach_of(shape, axis):
    if shape[0] == SPHERE:
        return shape[4] / ONE
    if shape[0] == CAPSULE:
        return abs(shape[4 + axis]) / ONE + shape[7] / ONE
    if shape[0] == BOX:
        return shape[1 + axis] / ONE
    return 0.6


def contact_place(dice, first, second):
    if dice.chance(0.6):
        axis = dice.randrange(3)
        place = dice.vector(0.4)
        gap = dice.choice((0.0, dice.uniform(-0.08, 0.03)))
        place[axis] = dice.choice((-1, 1)) * (reach_of(first, axis) + reach_of(second, axis) + gap)
        turn = UPRIGHT if dice.chance(0.5) else turn_about(dice.direction(), dice.uniform(0.0, 0.05))
        return place, turn
    away = sum(reach_of(shape, axis) for shape in (first, second) for axis in range(3)) / 3
    return [part * away * dice.uniform(0.5, 1.4) for part in dice.direction()], dice.turn()


def manifold(dice, _):
    pairs = ((ball, ball), (pill, ball), (pill, pill), (hull, ball), (hull, pill), (hull, hull), (box, box), (box, box))
    make_first, make_second = dice.choice(pairs)
    first = make_first(dice)
    second = make_second(dice)
    place, turn = contact_place(dice, first, second)
    moved = [part + dice.uniform(-0.01, 0.01) for part in place]
    return [*first, *second, *raws(place), *turn, *raws(moved), *turn]


def triangle(dice, _):
    shape = solid(dice)
    axis = dice.randrange(3)
    middle = dice.vector(0.5)
    side = dice.choice((-1, 1))
    middle[axis] = side * (reach_of(shape, axis) + dice.uniform(-0.08, 0.03))
    if dice.chance(0.2):
        middle[axis] = side * dice.uniform(0.0, dice.choice((0.003, 0.1)))
    tilt = dice.choice((0.0, 0.1, 1.0))
    size = dice.choice((0.5, 1.5, 5.0))
    corners = []
    for corner in range(3):
        angle = corner * 2 * math.pi / 3 + dice.uniform(-0.6, 0.6)
        spot = [0.0, 0.0, 0.0]
        spot[(axis + 1) % 3] = size * math.cos(angle)
        spot[(axis + 2) % 3] = size * math.sin(angle)
        spot[axis] = dice.uniform(-tilt, tilt)
        corners.append([part + shift for part, shift in zip(spot, middle)])
    if (side > 0) != dice.chance(0.1):
        corners.reverse()
    moved = [[part + dice.uniform(-0.01, 0.01) for part in corner] for corner in corners]
    flags = dice.choice((0, 0x77, dice.randrange(128) & 0x77))
    return [*shape, flags, *(value for corner in corners + moved for value in raws(corner))]


def triangle_floor(dice, side=9, cell=1.0):
    points = []
    for x in range(side):
        for z in range(side):
            spot = [(x - side // 2) * cell, 0.0, (z - side // 2) * cell]
            points.append([spot[0] + dice.uniform(-0.2, 0.2) * cell, dice.uniform(-0.15, 0.15), spot[2] + dice.uniform(-0.2, 0.2) * cell])
    indices = []
    for x in range(side - 1):
        for z in range(side - 1):
            a, b, c, d = (x * side + z, x * side + z + 1, (x + 1) * side + z + 1, (x + 1) * side + z)
            indices += (a, b, c, a, c, d) if dice.chance(0.5) else (a, b, d, b, c, d)
    head = [MESH, len(points), len(indices) // 3, dice.flag(), raw(0.01), dice.flag(), dice.flag(0.8)]
    return [*head, *(value for point in points for value in raws(point)), *indices]


def height_field(dice):
    across, along = dice.randint(6, 14), dice.randint(6, 14)
    heights = [raw(dice.uniform(-0.2, 0.2)) for _ in range(across * along)]
    cells = [255 if dice.chance(0.03) else 0 for _ in range((across - 1) * (along - 1))]
    limits = [raw(-1.0), raw(1.0)]
    return [HEIGHT_FIELD, across, along, *raws([dice.size(0.5, 1.5), 1.0, dice.size(0.5, 1.5)]), *limits, dice.flag(0.1), *heights, *cells]


def level(dice, _):
    kind = dice.choice((GRID_MESH, WAVE_MESH, BOX_MESH, MESH, MESH, HEIGHT_FIELD, HEIGHT_FIELD))
    if kind == GRID_MESH:
        return [kind, dice.randint(1, 12), dice.randint(1, 12), raw(dice.size(0.3, 2.0)), dice.flag()]
    if kind == WAVE_MESH:
        return [kind, dice.randint(2, 12), dice.randint(2, 12), *raws(dice.uniform(0.1, 1.0) for _ in range(4))]
    if kind == BOX_MESH:
        return [kind, *raws(dice.vector(2.0)), *raws(dice.size(0.2, 3.0) for _ in range(3)), dice.flag()]
    if kind == MESH:
        return triangle_floor(dice, dice.randint(2, 10))
    return height_field(dice)


def body(kind, place, turn, speed=(0, 0, 0), spin=(0, 0, 0), damping=(0, 0), bullet=0):
    return [kind, *place, *turn, *speed, *spin, *damping, bullet]


def skin(owner, shape, friction=0.6, bounce=0.0, rolling=0.0, density=1000.0, belt=(0.0, 0.0, 0.0)):
    return [owner, *raws((density, friction, bounce, rolling)), *raws(belt), *shape]


def world(bodies, skins, joints, ticks, settings=(1, 1, 0, 1), sub_steps=4, gravity=-10.0):
    counts = [len(bodies), len(skins), len(joints)]
    parts = [part for group in (bodies, skins, joints) for part in group]
    head = [NO_TRACE, 0, raw(gravity), 0, *settings, TICK, sub_steps, ticks, *counts]
    return [*head, *(value for part in parts for value in part)]


def floor(dice, kind):
    if kind == "grid":
        return [0, 0, 0], [GRID_MESH, 10, 10, ONE, 1]
    if kind == "fine":
        return [0, 0, 0], [GRID_MESH, 40, 40, FINE_CELL, 1]
    if kind == "wave":
        return [0, 0, 0], [WAVE_MESH, 10, 10, ONE, *raws([0.3, 0.1, 0.13])]
    if kind == "crate":
        return [0, raw(-1.0), 0], [BOX_MESH, 0, 0, 0, *raws([6.0, 1.0, 6.0]), 1]
    if kind == "triangles":
        return [0, 0, 0], triangle_floor(dice)
    if kind == "field":
        field = height_field(dice)
        return [-(field[1] - 1) * field[3] // 2, 0, -(field[2] - 1) * field[5] // 2], field
    return [0, raw(-1.0), 0], [BOX, *raws([FLOOR_HALF, 1.0, FLOOR_HALF]), 0, 0, 0, *UPRIGHT]


def random_skin(dice, owner, shape):
    bounce = dice.uniform(0.0, 0.8) if dice.chance(0.2) else 0.0
    rolling = dice.uniform(0.0, 0.2) if dice.chance(0.3) else 0.0
    return skin(owner, shape, dice.uniform(0.0, 1.0), bounce, rolling, dice.choice((100.0, 1000.0, 1000.0, 4000.0)))


def pile(make, floors):
    def build(dice, _):
        kind = dice.choice(floors)
        place, ground = floor(dice, kind)
        bodies = [body(STATIC, place, UPRIGHT)]
        skins = [random_skin(dice, 0, ground)]
        straight = dice.chance(0.25)
        height = 0.5
        for owner in range(1, dice.randint(2, 24)):
            shape = make(dice)
            height += dice.uniform(0.4, 1.0)
            spot = [0.0, height, 0.0] if straight else [dice.uniform(-1.2, 1.2), height, dice.uniform(-1.2, 1.2)]
            speed = raws(dice.vector(4.0)) if dice.chance(0.3) else (0, 0, 0)
            spin = raws(dice.vector(6.0)) if dice.chance(0.3) else (0, 0, 0)
            if dice.chance(0.05):
                speed = [0, raw(-60.0), 0]
            if kind == "fine" and owner == 1:
                shape = [SPHERE, 0, 0, 0, raw(dice.size(0.5, 1.0))]
                spot = [dice.randrange(-8, 9) / 8, dice.uniform(0.1, 0.5), dice.randrange(-8, 9) / 8]
            damping = raws((dice.uniform(0, 0.5), dice.uniform(0, 0.5))) if dice.chance(0.2) else (0, 0)
            bodies.append(body(DYNAMIC, raws(spot), UPRIGHT if straight else dice.turn(), speed, spin, damping, dice.flag(0.1)))
            skins.append(random_skin(dice, owner, shape))
        settings = (1, dice.flag(0.9), dice.flag(0.2), dice.flag(0.95))
        return world(bodies, skins, [], dice.choice((60, 120, 240)), settings, dice.choice((1, 2, 4, 4, 4, 8)))

    return build


def joint_values(dice, kind):
    def spring():
        return [raw(dice.uniform(0.5, 10.0)), raw(dice.uniform(0.0, 2.0))]

    def limits(low, high):
        return raws([dice.uniform(low, 0.0), dice.uniform(0.0, high)])

    strength = raw(10.0 ** dice.uniform(1.0, 5.0))
    if kind == "distance":
        length = dice.uniform(0.3, 1.5)
        bounds = raws([length * dice.uniform(0.5, 1.0), length * dice.uniform(1.0, 1.5)])
        return [raw(length), dice.flag(), -strength, strength, *spring(), dice.flag(), *bounds, dice.flag(), strength, raw(dice.uniform(-1, 1))]
    if kind == "motor":
        return [*raws(dice.vector(1.0)), strength, *raws(dice.vector(1.0)), strength, *spring(), strength, *spring(), strength]
    if kind == "parallel":
        return [*spring(), strength]
    if kind == "prismatic":
        return [dice.flag(), *spring(), raw(dice.uniform(-0.5, 0.5)), dice.flag(), *limits(-1.0, 1.0), dice.flag(), strength, raw(dice.uniform(-2, 2))]
    if kind == "revolute":
        return [raw(dice.uniform(-1, 1)), dice.flag(), *spring(), dice.flag(), *limits(-1.5, 1.5), dice.flag(), strength, raw(dice.uniform(-4, 4))]
    if kind == "spherical":
        cone = [dice.flag(), raw(dice.uniform(0.1, 1.2)), dice.flag(), *limits(-1.0, 1.0)]
        return [dice.flag(), *spring(), *dice.turn(), *cone, dice.flag(), strength, *raws(dice.vector(2.0))]
    if kind == "weld":
        return raws([dice.choice((0.0, 5.0)), dice.choice((0.0, 5.0)), 1.0, 1.0])
    return []


def joints(dice, index):
    place, ground = floor(dice, "box")
    links = dice.randint(2, 9)
    only = JOINTS[index % len(JOINTS)] if dice.chance(0.5) else None
    bodies = [body(STATIC, place, UPRIGHT), body(STATIC, raws([0.0, 4.0, 0.0]), UPRIGHT)]
    skins = [skin(0, ground)]
    ties = []
    for link in range(links):
        owner = link + 2
        shape = dice.choice((box, box, pill, ball))(dice, 0.1, 0.3)
        spin = raws(dice.vector(3.0)) if dice.chance(0.3) else (0, 0, 0)
        spot = [0.7 * (link + 1), 4.0, 0.0] if dice.chance(0.9) else [0.7 * (link + 1), 4.2, 0.1]
        bodies.append(body(DYNAMIC, raws(spot), UPRIGHT, (0, 0, 0), spin))
        skins.append(random_skin(dice, owner, shape))
        kind = only or dice.choice(JOINTS)
        turn = dice.turn()
        frames = [*raws([0.35, 0.0, 0.0]), *turn, *raws([-0.35, 0.0, 0.0]), *turn]
        ties.append([JOINTS.index(kind), owner - 1, owner, *frames, dice.flag(0.3), *joint_values(dice, kind)])
    if dice.chance(0.3):
        kind = dice.choice(JOINTS)
        ties.append([JOINTS.index(kind), 0, links + 1, *raws([0.7 * links, 5.0, 0.0]), *UPRIGHT, 0, 0, 0, *UPRIGHT, 1, *joint_values(dice, kind)])
    settings = (1, 1, 0, dice.flag(0.9))
    return world(bodies, skins, ties, dice.choice((60, 120, 240)), settings, dice.choice((1, 4, 4, 8)))


def capsule_pile(dice, _):
    place, ground = floor(dice, "box")
    bodies = [body(STATIC, place, UPRIGHT)]
    skins = [skin(0, ground)]
    ends = [0.0, -CAPSULE_HALF_LENGTH, 0.0, 0.0, CAPSULE_HALF_LENGTH, 0.0]
    for owner in range(1, 31):
        spot = [dice.uniform(-1.0, 1.0), 1.5 * owner, dice.uniform(-1.0, 1.0)]
        turn = turn_about(dice.direction(), dice.uniform(-math.pi, math.pi))
        bodies.append(body(DYNAMIC, raws(spot), turn))
        skins.append(skin(owner, [CAPSULE, *raws(ends), raw(CAPSULE_RADIUS)]))
    return world(bodies, skins, [], 600)


EVEN = ("box",)
MESHES = ("grid", "fine", "wave", "crate", "triangles")
WORLDS = {
    "world-boxes": pile(box, EVEN),
    "world-balls": pile(ball, EVEN),
    "world-capsules": pile(pill, EVEN),
    "world-mixed": pile(solid, EVEN),
    "world-joints": joints,
    "world-mesh": pile(solid, MESHES),
    "world-field": pile(solid, ("field",)),
    "capsule-piles": capsule_pile,
}
MAKERS = {
    "distance": distance,
    "cast": cast,
    "toi": toi,
    "hull": hulls,
    "manifold": manifold,
    "triangle": triangle,
    "level": level,
    **WORLDS,
}


def make(seed, suite, index):
    return [SUITES.get(suite, WORLD), *MAKERS[suite](Dice(seed, suite, index), index)]


def with_trace(case, tick):
    return [case[0], tick, *case[2:]]
