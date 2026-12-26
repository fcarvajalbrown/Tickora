import math

import numpy as np

import shapes

FOOT = ((10.8, 0.0), (11.2, 0.8), (11.0, 2.4), (9.6, 3.2), (8.6, 5.0), (7.4, 9.0), (6.5, 14.0), (5.9, 19.0), (5.7, 22.5), (6.6, 23.2), (6.9, 24.2), (6.8, 26.4), (6.2, 27.2), (3.4, 27.4))
HEAD = ((3.4, 38.0), (5.0, 38.4), (5.4, 39.2), (5.4, 43.0), (5.0, 43.6), (4.2, 43.8), (5.6, 44.2), (5.9, 44.8), (5.8, 45.6))
SCREW_CM = (26.6, 38.6)
SCREW_OUT_CM = 2.9
THREAD_CM = (1.3, 0.42)
BAR_CM = (30.0, 0.95, 41.0)
SIDES = (22, 18, 8)
ROWS_A_TURN = (3, 0, 0)
KEPT = (1, 2, 4)


def thinned(profile, step):
    return [*profile[:-1:step], profile[-1]]


def ring(profile, sides):
    return shapes.lathe([(out / shapes.METRE, up / shapes.METRE) for out, up in profile], sides, shapes.METAL_TILE)


def screw(level):
    low, high = SCREW_CM
    pitch, deep = THREAD_CM
    rows = max(1, round((high - low) / pitch * ROWS_A_TURN[level]))
    profile = [(SCREW_OUT_CM / shapes.METRE, (low + (high - low) * row / rows) / shapes.METRE) for row in range(rows + 1)]

    def radius(out, up, angles):
        wave = np.cos(2.0 * math.pi * up * shapes.METRE / pitch - angles)
        return out + deep / shapes.METRE * np.clip(1.6 * wave, -1.0, 1.0) * (ROWS_A_TURN[level] > 0)

    return shapes.lathe(profile, SIDES[level], shapes.METAL_TILE, 50.0, radius)


def build(level):
    long, thick, up = BAR_CM
    bar = shapes.tube(np.array([[-0.38 * long, up, 0.0], [0.62 * long, up, 0.0]]) / shapes.METRE, thick / shapes.METRE, (10, 6, 4)[level], shapes.METAL_TILE)
    bar = shapes.moved(bar, shapes.turn("y", 24.0))
    body = [ring(thinned(FOOT, KEPT[level]), SIDES[level]), ring(thinned(HEAD, KEPT[level]), SIDES[level])]
    return {"iron": np.concatenate([*body, bar]), "steel": screw(level)}
