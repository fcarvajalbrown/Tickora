import math

import numpy as np

MATERIAL = "hand_grip"
SIDES = 12
UNDER_THE_WIRE_M = 0.0135
ROUND_M = 0.0085
CAP_AT, CAP_WIDE = (0.5, 0.035), (0.09, 0.022)
PROFILE_M = (
    (-0.047, 0.0),
    (-0.047, 0.0078),
    (-0.0455, 0.0094),
    (-0.0400, 0.0095),
    (-0.0395, 0.0079),
    (-0.0200, 0.0083),
    (0.0040, 0.0087),
    (0.0260, 0.0083),
    (0.0445, 0.0079),
    (0.0450, 0.0095),
    (0.0505, 0.0094),
    (0.0520, 0.0078),
    (0.0520, 0.0),
)
IRON_BEYOND_M = (-0.0397, 0.0448)
LONG_M = PROFILE_M[-1][0] - PROFILE_M[0][0]


def cap_spot(out, turn):
    return CAP_AT[0] + CAP_WIDE[0] * out * math.cos(turn), CAP_AT[1] + CAP_WIDE[1] * out * math.sin(turn)


def shape(at, turned):
    turn = math.radians(turned)
    along = np.array((math.sin(turn), -math.cos(turn), 0.0))
    up = np.array((0.0, 0.0, 1.0))
    beside = np.cross(up, along)
    middle = np.array(at) - up * UNDER_THE_WIRE_M
    turns = 2.0 * math.pi * np.arange(SIDES) / SIDES
    points = [middle + along * far + (beside * math.cos(t) + up * math.sin(t)) * max(out, 1e-5) for far, out in PROFILE_M for t in turns]
    faces, places = [], []
    for row, ((far, out), (next_far, next_out)) in enumerate(zip(PROFILE_M, PROFILE_M[1:])):
        low = (far - PROFILE_M[0][0]) / LONG_M
        high = (next_far - PROFILE_M[0][0]) / LONG_M
        for step in range(SIDES):
            after = (step + 1) % SIDES
            corners = [row * SIDES + step, row * SIDES + after, (row + 1) * SIDES + after, (row + 1) * SIDES + step]
            spots = [(step / SIDES, low), ((step + 1) / SIDES, low), ((step + 1) / SIDES, high), (step / SIDES, high)]
            if far == next_far:
                reach = max(out, next_out)
                spots = [cap_spot(ring / reach, turn) for ring, turn in ((out, turns[step]), (out, turns[after]), (next_out, turns[after]), (next_out, turns[step]))]
            if out == 0.0:
                corners, spots = corners[1:], spots[1:]
            elif next_out == 0.0:
                corners, spots = corners[:3], spots[:3]
            faces.append(tuple(corners))
            places.append(tuple(spots))
    return points, faces, places
