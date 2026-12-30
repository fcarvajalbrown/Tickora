import math

import numpy as np

from folds import CUFF_AT, FOREARM_M, SLEEVE_END

ROUND, ALONG = 24, 60
LONG_M = (SLEEVE_END - CUFF_AT) * FOREARM_M
ROUND_M = 0.22
FINE_ROUND, FINE_ALONG = 240, 960
BAND_M = 0.03
HEM_M = 0.004
LINING_M, LINING_IS_PAINTED = 0.02, (0.01, 0.0112)
CUFF_WIDER_M, WIDENS_M = 0.003, 0.012
CUFF_HANGS_M, CLOTH_HANGS_M = 0.0095, 0.004
STEADY_PART = 0.125
SOFT_FROM, SOFT_TO = 0.4, 0.47
CRISP_BLUR_M, SOFT_BLUR_M = (0.007, 0.0017), (0.007, 0.0095)
ROWS_FROM_M = ((0.0, 0.0038), (0.085, 0.0038), (0.1, 0.0075), (0.14, 0.0075), (0.155, 0.0042), (0.262, 0.0042), (0.27, 0.007), (LONG_M, 0.007))
PLEATS = 9
FOLDS = (
    (0.044, 0.2, 0.0085, 0.0055, 0.07, 9.0, 1.0, 55.0),
    (0.056, 0.72, 0.0075, 0.005, 0.06, -7.0, -1.0, -40.0),
    (0.068, 0.42, 0.0095, 0.006, 0.075, -5.0, 1.0, -60.0),
    (0.083, 0.95, 0.008, 0.0055, 0.065, 11.0, 1.0, 35.0),
    (0.094, 0.58, 0.008, 0.006, 0.07, 6.0, -1.0, 70.0),
    (0.118, 0.3, 0.0035, 0.007, 0.05, 48.0, 1.0, 110.0),
    (0.142, 0.78, 0.003, 0.008, 0.055, -52.0, -1.0, -90.0),
    (0.178, 0.3, 0.0081, 0.011, 0.05, -22.0, 1.0, -120.0),
    (0.19, 0.6, 0.0112, 0.012, 0.045, 16.0, -1.0, 150.0),
    (0.207, 0.36, 0.0119, 0.012, 0.055, -9.0, 1.0, -90.0),
    (0.221, 0.64, 0.01, 0.011, 0.04, 24.0, 1.0, 130.0),
    (0.238, 0.44, 0.0106, 0.012, 0.05, -15.0, -1.0, -70.0),
    (0.2, 0.97, 0.0075, 0.011, 0.04, 20.0, 1.0, 100.0),
    (0.23, 0.08, 0.0081, 0.011, 0.04, -18.0, -1.0, -110.0),
    (0.254, 0.75, 0.0063, 0.012, 0.045, 12.0, 1.0, 60.0),
)
CREASES, CREASE_SEED = 70, 23


def smooth(low, high, value):
    along = np.clip((value - low) / (high - low), 0.0, 1.0)
    return along * along * (3.0 - 2.0 * along)


def round_the_arm(u, at):
    return (((u - at + 0.5) % 1.0) - 0.5) * ROUND_M


def folded(u, along_m):
    height = np.zeros(np.broadcast(u, along_m).shape)
    for at, where, deep, wide, long, slant, leans, bows in FOLDS:
        turn = math.radians(slant)
        across, away = round_the_arm(u, where), along_m - at
        run = across * math.cos(turn) + away * math.sin(turn)
        dies = np.clip(1.0 - (run / long) ** 2, 0.0, 1.0)
        off = (away * math.cos(turn) - across * math.sin(turn) - bows * run**2 * wide) / (wide * (0.45 + 0.55 * dies)) * leans
        hill = np.where(off < 0.0, np.exp(-(off**2)), np.exp(-((off / 0.6) ** 2)))
        crease = -0.3 * np.clip(1.0 - np.abs(off - 1.05) / 0.6, 0.0, 1.0) ** 1.5
        height += deep * dies**1.3 * (hill + crease)
    return height


def creased(u, along_m):
    height = np.zeros(np.broadcast(u, along_m).shape)
    dice = np.random.default_rng(CREASE_SEED)
    for _ in range(CREASES):
        at = BAND_M + (LONG_M - BAND_M) * float(dice.choice((dice.uniform(0.0, 0.3), dice.uniform(0.5, 0.95), dice.uniform(0.0, 1.0))))
        where, deep, wide = dice.uniform(0.0, 1.0), dice.uniform(0.0004, 0.0011), dice.uniform(0.0012, 0.0022)
        long, turn, bows = dice.uniform(0.006, 0.02), math.radians(dice.uniform(-40.0, 40.0)), dice.uniform(-900.0, 900.0)
        across, away = round_the_arm(u, where), along_m - at
        run = across * math.cos(turn) + away * math.sin(turn)
        off = np.abs(away * math.cos(turn) - across * math.sin(turn) - bows * run**2 * wide) / wide
        height -= deep * np.clip(1.0 - (run / long) ** 2, 0.0, 1.0) * np.clip(1.0 - off, 0.0, 1.0) ** 1.3
    return height


def gathered(u, along_m):
    turn = 2.0 * math.pi * u
    pleat = 0.5 + 0.5 * np.sin(PLEATS * turn + 1.1 * np.sin(2.0 * turn + 0.7) + 0.6 * np.sin(5.0 * turn + 2.1))
    deep = 0.0045 * (0.55 + 0.45 * np.sin(3.0 * turn + 0.4) ** 2)
    past = along_m - BAND_M
    dies = np.where(past > 0.0, smooth(0.0, 0.003, past) * np.exp(-np.maximum(past, 0.0) / 0.024), 0.0)
    return deep * pleat**2.2 * dies


def banded(u, along_m):
    turn = 2.0 * math.pi * u
    band = 0.0011 * (1.0 - smooth(BAND_M - 0.0012, BAND_M + 0.0004, along_m))
    hem = 0.0007 * (1.0 - smooth(HEM_M - 0.0008, HEM_M + 0.0004, along_m))
    buckled = 0.0012 * np.sin(4.0 * turn + 0.9) * np.sin(7.0 * turn + 2.0) * (1.0 - smooth(0.0, BAND_M, along_m))
    return band + hem + buckled


def cloth(u, along_m):
    ends = smooth(0.0, 0.012, LONG_M - along_m)
    body = smooth(BAND_M - 0.002, BAND_M + 0.012, along_m)
    return banded(u, along_m) + gathered(u, along_m) + (folded(u, along_m) + creased(u, along_m)) * body * ends


def blurred(height, round_m, along_m):
    steps = (ROUND_M / height.shape[1], LONG_M / (height.shape[0] - 1))
    padded = np.concatenate([height[:0:-1], height, height[-2::-1]])
    waves_along = np.fft.fftfreq(len(padded), steps[1])[:, None]
    waves_round = np.fft.fftfreq(height.shape[1], steps[0])[None, :]
    kept = np.exp(-2.0 * (math.pi**2) * ((waves_along * along_m) ** 2 + (waves_round * round_m) ** 2))
    back = np.fft.ifft2(np.fft.fft2(padded) * kept).real
    return back[len(height) - 1 : 2 * len(height) - 1]


def fine_field():
    u = np.arange(FINE_ROUND) / FINE_ROUND
    along = np.linspace(0.0, LONG_M, FINE_ALONG + 1)
    whole = cloth(u[None, :], along[:, None])
    soft = smooth(SOFT_FROM, SOFT_TO, along / LONG_M)[:, None]
    modelled = blurred(whole, *CRISP_BLUR_M) * (1.0 - soft) + blurred(whole, *SOFT_BLUR_M) * soft
    return whole, modelled


def rows():
    at, found = 0.0, [0.0]
    places, steps = zip(*ROWS_FROM_M)
    while at < LONG_M:
        at += float(np.interp(at, places, steps))
        found.append(at)
    found = np.interp(np.linspace(0.0, 1.0, ALONG + 1), np.linspace(0.0, 1.0, len(found)), found)
    found *= LONG_M / found[-1]
    return np.round(found / LONG_M * FINE_ALONG).astype(int)


def frame_of(rings, lip, along, steady_row):
    along = np.asarray(along, float)
    start = rings[0].mean(axis=0)
    first = rings[0, 0] - start
    first -= along * (first @ along)
    first /= np.linalg.norm(first)
    second = np.cross(along, first)
    second *= np.sign((rings[0, rings.shape[1] // 4] - start) @ second)
    steady = rings[steady_row].mean(axis=0)
    middle = steady - along * ((steady - start) @ along)
    slim = float(np.linalg.norm(lip - lip.mean(axis=0), axis=1).mean())
    return {"along": along.tolist(), "start": start.tolist(), "first": first.tolist(), "second": second.tolist(), "middle": middle.tolist(), "slim": slim}


def surface(frame, height, parts, turns):
    along, start, first, second, middle = (np.array(frame[name]) for name in ("along", "start", "first", "second", "middle"))
    spokes = first * np.cos(2.0 * math.pi * turns)[..., None] + second * np.sin(2.0 * math.pi * turns)[..., None]
    reach = frame["slim"] + CUFF_WIDER_M + WIDENS_M * parts + height
    below = np.clip(-spokes[..., 2], 0.0, 1.0)
    reach = reach + below * (CUFF_HANGS_M * np.exp(-((parts / 0.09) ** 2)) + CLOTH_HANGS_M * np.sin(math.pi * np.clip(parts / 0.5, 0.0, 1.0)))
    share = np.clip(parts / STEADY_PART, 0.0, 1.0)[..., None]
    centres = start * (1.0 - share) + middle * share + along * (parts * LONG_M)[..., None]
    return centres + spokes * reach[..., None], spokes


def laid(frame):
    _, modelled = fine_field()
    turns, parts = np.meshgrid(np.arange(FINE_ROUND) / FINE_ROUND, np.linspace(0.0, 1.0, FINE_ALONG + 1))
    fine, spokes = surface(frame, modelled, parts, turns)
    round_about = np.roll(fine, -1, axis=1) - np.roll(fine, 1, axis=1)
    lengthwise = np.gradient(fine, axis=0)
    facing = np.cross(round_about, lengthwise)
    facing /= np.linalg.norm(facing, axis=-1, keepdims=True)
    facing *= np.sign((facing * spokes).sum(axis=-1).mean())
    chosen, columns = rows(), np.arange(ROUND + 1) * (FINE_ROUND // ROUND) % FINE_ROUND
    points, normals = fine[chosen][:, columns], facing[chosen][:, columns]
    frayed = np.random.default_rng(11).uniform(-0.0016, 0.0016, ROUND)
    points[0] += np.array(frame["along"]) * np.append(frayed, frayed[0])[:, None]
    u = np.broadcast_to(np.arange(ROUND + 1) / ROUND, points.shape[:2])
    v = np.broadcast_to((chosen / FINE_ALONG)[:, None], points.shape[:2])
    lip_points = fine[0][columns] - spokes[0][columns] * (CUFF_WIDER_M + modelled[0][columns, None]) + np.array(frame["along"]) * LINING_M
    lip_points -= np.clip(-spokes[0][columns][:, 2:], 0.0, 1.0) * spokes[0][columns] * CUFF_HANGS_M
    quads = []
    corner = lambda place, normal, across, down: np.concatenate([place, normal, [across, 1.0 - down]])
    for row in range(len(chosen) - 1):
        for column in range(ROUND):
            quads.append([corner(points[r, c], normals[r, c], u[r, c], v[r, c]) for r, c in ((row, column), (row, column + 1), (row + 1, column + 1), (row + 1, column))])
    for column in range(ROUND):
        inward = -spokes[0][columns[column]], -spokes[0][columns[column + 1]]
        quads.append([
            corner(lip_points[column], inward[0], u[0, column], LINING_IS_PAINTED[1]),
            corner(lip_points[column + 1], inward[1], u[0, column + 1], LINING_IS_PAINTED[1]),
            corner(points[0, column + 1], inward[1], u[0, column + 1], LINING_IS_PAINTED[0]),
            corner(points[0, column], inward[0], u[0, column], LINING_IS_PAINTED[0]),
        ])
    quads = np.array(quads)
    corners = np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])
    edges = corners[:, 1:, :3] - corners[:, :1, :3]
    out = (np.cross(edges[:, 0], edges[:, 1]) * corners[:, 0, 3:6]).sum(axis=1)
    corners[out < 0.0] = corners[out < 0.0][:, ::-1]
    return corners
