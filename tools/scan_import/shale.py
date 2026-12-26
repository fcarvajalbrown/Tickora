import numpy as np

import shapes

HANG_FROM_CM = 194.0
OUT_CM = 34.0
BAY_CM = 38.0


def field(height):
    middle = height - np.median(height)
    return middle / max(float(np.abs(middle).max()), 1e-6)


def box(corners):
    points = corners[..., :3].reshape(-1, 3) * shapes.METRE
    return points.min(axis=0), points.max(axis=0)


def pair(rng, spec, size, field, relief, level, turned):
    known = rng.bit_generator.state
    made = []
    for at in (0, level):
        rng.bit_generator.state = known
        made.append(shapes.moved(shapes.plate(rng, size, field, relief, *spec["grid"][at]), turned))
    return made[1], *box(made[0])


def leaning(rng, spec, plates, field, level):
    made = []
    for at in range(plates):
        size = (rng.uniform(46.0, 66.0), rng.uniform(30.0, 38.0), rng.uniform(4.0, 7.0))
        standing = shapes.turn("y", 90.0) @ shapes.turn("x", 90.0)
        lean = shapes.turn("z", -rng.uniform(22.0, 48.0)) @ shapes.turn("y", rng.uniform(-16.0, 16.0)) @ shapes.turn("x", rng.uniform(-9.0, 9.0))
        one, low, high = pair(rng, spec, size, field, spec["relief_cm"], level, lean @ standing)
        offset = np.array([OUT_CM - 2.0 - 7.0 * at - high[0], HANG_FROM_CM + 0.5 + 4.0 * at - low[1], 0.0])
        offset[2] = np.clip(rng.uniform(-16.0, 16.0), -BAY_CM - low[2], BAY_CM - high[2])
        made.append(shapes.moved(one, None, offset / shapes.METRE))
    return np.concatenate(made)


def fallen(rng, spec, plates, field, level):
    made = []
    for at in range(plates):
        size = (rng.uniform(26.0, 46.0), rng.uniform(18.0, 27.0), rng.uniform(3.5, 7.0))
        against = at == plates - 1
        tilt = shapes.turn("z", rng.uniform(48.0, 66.0) if against else rng.uniform(-14.0, 14.0)) @ shapes.turn("y", rng.uniform(70.0, 110.0)) @ shapes.turn("x", rng.uniform(-12.0, 12.0))
        one, low, high = pair(rng, spec, size, field, spec["relief_cm"] * 0.7, level, tilt)
        offset = np.array([OUT_CM - rng.uniform(1.5, 3.0) - high[0], -1.5 + 4.5 * min(at, 2) - low[1], (at - (plates - 1) / 2.0) * 17.0])
        if against:
            offset[:2] = -3.0 - low[0], 3.0 - low[1]
        made.append(shapes.moved(one, None, offset / shapes.METRE))
    return np.concatenate(made)


GROUPS = {"leaning": leaning, "fallen": fallen}


def build(spec, group, index, field, level):
    entry = spec["groups"][group]
    name = list(entry["pieces"])[index]
    rng = np.random.default_rng([spec["seed"], list(spec["groups"]).index(group), index])
    return {spec["picture"]: GROUPS[group](rng, spec, entry["pieces"][name]["plates"], field, level)}
