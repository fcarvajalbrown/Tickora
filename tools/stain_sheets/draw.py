import math

import numpy as np
from PIL import Image, ImageDraw

from cut import ramp, soft

FINER = 3
DIGITS = {
    "1": [[(0.35, 0.2), (0.55, 0.0), (0.55, 1.0)]],
    "2": [[(0.1, 0.2), (0.4, 0.0), (0.8, 0.15), (0.75, 0.45), (0.1, 1.0), (0.9, 0.97)]],
    "3": [[(0.1, 0.1), (0.6, 0.0), (0.8, 0.22), (0.4, 0.47), (0.85, 0.7), (0.6, 0.98), (0.08, 0.9)]],
    "4": [[(0.6, 0.0), (0.05, 0.65), (0.95, 0.62)], [(0.66, 0.35), (0.62, 1.0)]],
    "7": [[(0.08, 0.05), (0.88, 0.0), (0.4, 1.0)], [(0.3, 0.52), (0.8, 0.48)]],
}


def noise(shape, rng, across, octaves=4):
    high, wide = shape
    total, weight = np.zeros(shape), 1.0
    for octave in range(octaves):
        columns = max(2, int(across * 2 ** octave))
        grid = rng.random((max(2, round(columns * high / wide)) + 1, columns + 1)).astype(np.float32)
        total += weight * np.asarray(Image.fromarray(grid).resize((wide, high), Image.Resampling.BICUBIC), dtype=np.float64)
        weight *= 0.55
    return (total - total.min()) / max(np.ptp(total), 1e-9)


def places(shape):
    high, wide = shape
    return np.meshgrid((np.arange(wide) + 0.5) / wide * 2.0 - 1.0, (np.arange(high) + 0.5) / high * 2.0 - 1.0)


class Board:
    def __init__(self, shape):
        self.shape = shape
        self.picture = Image.new("L", (shape[1] * FINER, shape[0] * FINER))
        self.pen = ImageDraw.Draw(self.picture)

    def at(self, point):
        return point[0] * self.picture.width, point[1] * self.picture.height

    def stroke(self, points, width, strength=1.0):
        thick = max(1.0, width * self.picture.width)
        fill = round(255 * strength)
        spots = [self.at(point) for point in points]
        self.pen.line(spots, fill=fill, width=round(thick), joint="curve")
        for x, y in spots:
            self.pen.ellipse((x - thick / 2, y - thick / 2, x + thick / 2, y + thick / 2), fill=fill)

    def oval(self, centre, across, down, turn=0.0, strength=1.0):
        round_ = np.linspace(0.0, 2.0 * math.pi, 40)
        x, y = across * np.cos(round_), down * np.sin(round_)
        self.outline([(centre[0] + px * math.cos(turn) - py * math.sin(turn), centre[1] + px * math.sin(turn) + py * math.cos(turn)) for px, py in zip(x, y)], strength)

    def outline(self, points, strength=1.0):
        self.pen.polygon([self.at(point) for point in points], fill=round(255 * strength))

    def values(self):
        return np.asarray(self.picture.resize((self.shape[1], self.shape[0]), Image.Resampling.BOX), dtype=np.float64) / 255.0


def wobbly(start, end, rng, shake, parts=7):
    share = np.linspace(0.0, 1.0, parts)
    bend = np.cumsum(rng.normal(0.0, shake, (parts, 2)), axis=0)
    bend -= share[:, None] * bend[-1]
    return [(start[0] + (end[0] - start[0]) * at + dx, start[1] + (end[1] - start[1]) * at + dy) for at, (dx, dy) in zip(share, bend)]


def soot(shape, rng, long=1.0):
    x, y = places(shape)
    cloud = noise(shape, rng, 3, 5)
    away = np.hypot(x * long, y) + (cloud - 0.5) * 0.7
    return {"alpha": (1.0 - ramp(0.05, 0.85, away)) ** 1.4 * (0.75 + 0.25 * noise(shape, rng, 24, 3))}


def pool(shape, rng):
    x, y = places(shape)
    away = np.hypot(x, y) + (noise(shape, rng, 3, 4) - 0.5) * 0.9
    return {"alpha": 1.0 - ramp(0.5, 0.56, away)}


def water_edge(shape, rng):
    x, y = places(shape)
    away = np.hypot(x, y) + (noise(shape, rng, 3, 5) - 0.5) * 0.5
    rings = sum(strength * np.exp(-(((away - at) / wide) ** 2)) for at, wide, strength in ((0.62, 0.035, 0.75), (0.71, 0.02, 0.45), (0.8, 0.015, 0.3)))
    return {"alpha": np.clip((rings + 0.35 * (1.0 - ramp(0.3, 0.64, away))) * (0.6 + 0.4 * noise(shape, rng, 20, 3)), 0.0, 1.0)}


def lime_run(shape, rng, runs=5):
    high, wide = shape
    down = (np.arange(high) + 0.5) / high
    across = (np.arange(wide) + 0.5) / wide
    alpha = np.zeros(shape)
    for run in range(runs):
        middle = 0.5 + rng.normal(0.0, 0.11) + np.interp(down, np.linspace(0, 1, 9), np.cumsum(rng.normal(0.0, 0.012, 9)))
        length = rng.uniform(0.45, 0.95)
        thick = np.interp(down, [0.0, 0.1, length * 0.7, length], [0.02, rng.uniform(0.03, 0.07), 0.03, 0.004])
        body = np.exp(-(((across[None, :] - middle[:, None]) / thick[:, None]) ** 2))
        alpha = np.maximum(alpha, body * (1.0 - ramp(length - 0.12, length, down))[:, None])
    alpha *= ramp(0.15, 0.6, noise(shape, rng, 10, 4) + 0.35) * ramp(0.0, 0.14, down)[:, None]
    return {"alpha": alpha, "height": alpha * (0.6 + 0.4 * noise(shape, rng, 30, 3))}


def scrape(shape, rng, grooves=6):
    board = Board(shape)
    lean = rng.uniform(-0.12, 0.12)
    for groove in range(grooves):
        height = rng.uniform(0.2, 0.8)
        start, length = rng.uniform(0.05, 0.4), rng.uniform(0.25, 0.55)
        tilt = lean + rng.normal(0.0, 0.03)
        board.stroke(wobbly((start, height), (min(0.95, start + length), height + tilt), rng, 0.004), rng.uniform(0.002, 0.008) * rng.choice([1.0, 1.0, 2.5]), rng.uniform(0.5, 1.0))
    cut = board.values()
    torn = cut * ramp(0.2, 0.55, noise(shape, rng, 40, 3) + 0.2)
    return {"alpha": np.clip(torn + 0.25 * soft(cut, shape[0] / 40.0), 0.0, 1.0), "height": -torn}


def grained(values, shape, rng, worn):
    return values * ramp(worn, worn + 0.35, noise(shape, rng, 70, 3) * 0.7 + noise(shape, rng, 5, 3) * 0.5)


def chalk(shape, rng, mark="tally", count=5, digits="4"):
    board = Board(shape)
    thick = 0.022
    if mark == "tally":
        fives = math.ceil(count / 5)
        rows = 1 if fives <= 2 else math.ceil(fives / 2)
        columns = math.ceil(fives / rows)
        across, down = 0.86 / columns, 0.86 / max(rows, 2)
        top = 0.5 - rows * down / 2.0
        for five in range(fives):
            left, over = 0.07 + across * (five % columns), top + down * (five // columns)
            strokes = min(5, count - five * 5)
            for one in range(min(4, strokes)):
                x = left + across * (0.14 + 0.2 * one) + rng.normal(0.0, 0.006)
                board.stroke(wobbly((x, over + down * rng.uniform(0.08, 0.16)), (x + rng.normal(0.0, 0.012), over + down * rng.uniform(0.82, 0.9)), rng, 0.003), thick)
            if strokes == 5:
                board.stroke(wobbly((left + across * 0.04, over + down * 0.72), (left + across * 0.86, over + down * 0.3), rng, 0.004), thick)
    elif mark == "cross":
        board.stroke(wobbly((0.2, 0.2), (0.8, 0.82), rng, 0.008), thick * 1.3)
        board.stroke(wobbly((0.79, 0.18), (0.22, 0.8), rng, 0.008), thick * 1.3)
    elif mark == "arrow":
        tip = (0.86, 0.5)
        board.stroke(wobbly((0.12, 0.52), tip, rng, 0.007), thick * 1.3)
        for end in ((0.64, 0.3), (0.62, 0.71)):
            board.stroke(wobbly(tip, end, rng, 0.006), thick * 1.3)
    elif mark == "ring":
        turns = np.linspace(-0.3, 2.0 * math.pi + 0.1, 26)
        board.stroke([(0.5 + 0.33 * math.cos(turn) + rng.normal(0.0, 0.004), 0.5 + 0.35 * math.sin(turn)) for turn in turns], thick * 1.2)
    elif mark == "digits":
        across = min(0.42, 0.84 / len(digits))
        left = 0.5 - across * len(digits) / 2.0
        for place, digit in enumerate(digits):
            for line in DIGITS[digit]:
                board.stroke([(left + across * (place + 0.1 + 0.8 * x) + rng.normal(0.0, 0.006), 0.2 + 0.6 * y + rng.normal(0.0, 0.006)) for x, y in line], thick * 1.2)
    elif mark == "wiped":
        for stroke in range(5):
            y = 0.3 + 0.1 * stroke
            board.stroke(wobbly((0.12, y), (0.86, y + rng.uniform(-0.04, 0.04)), rng, 0.01), 0.09, rng.uniform(0.2, 0.45))
        return {"alpha": grained(soft(board.values(), shape[0] / 60.0), shape, rng, 0.35)}
    else:
        raise ValueError(f"no chalk mark is called {mark}")
    return {"alpha": grained(board.values(), shape, rng, 0.2)}


def hand(shape, rng, long=1.0, press=0.8, drag=0.0, fingers=5, left=False):
    board = Board(shape)
    base = 0.8
    board.oval((0.4, base - 0.1), 0.1, 0.15, 0.25)
    board.oval((0.6, base - 0.12), 0.1, 0.16, -0.15)
    board.oval((0.5, base - 0.25), 0.19, 0.075, 0.05)
    board.oval((0.5, base - 0.13), 0.15, 0.12, 0.0)
    board.oval((0.5, base - 0.02), 0.11, 0.055, 0.0)
    spread = ((0.33, 0.2, -0.26), (0.45, 0.25, -0.08), (0.56, 0.235, 0.07), (0.67, 0.18, 0.24))
    for root, length, lean in spread[:max(0, fingers - 1)]:
        lean += rng.normal(0.0, 0.05)
        reach = length * long * 1.45 / 3.0
        at = (root, base - 0.31)
        for joint, thick in enumerate((0.04, 0.037, 0.034)):
            middle = (at[0] + math.sin(lean) * reach / 2.0, at[1] - math.cos(lean) * reach / 2.0)
            board.oval(middle, thick, reach * 0.44, lean, 1.0 if joint == 2 else rng.uniform(0.6, 1.0))
            at = (at[0] + math.sin(lean) * reach, at[1] - math.cos(lean) * reach)
    if fingers >= 5:
        board.oval((0.24, base - 0.24), 0.042, 0.075, -0.75)
        board.oval((0.15, base - 0.34), 0.038, 0.06, -0.6)
    values = board.values()
    if drag:
        rows = max(1, int(drag * shape[0]))
        smear = np.maximum.reduce([np.pad(values, ((step, 0), (0, 0)))[:shape[0]] * (1.0 - step / rows) * 0.7 for step in range(0, rows, max(1, shape[0] // 64))])
        streaks = np.repeat(noise((1, shape[1]), rng, 40, 2), shape[0], axis=0)
        values = np.maximum(values, soft(smear, 1.0) * (0.45 + 0.55 * streaks))
    if left:
        values = values[:, ::-1]
    pressed = grained(soft(values, shape[0] / 220.0), shape, rng, 0.6 - 0.5 * press)
    return {"alpha": pressed * (0.55 + 0.45 * press)}


def boot(shape, rng, press=0.8, nails=True, left=False, wrapped=False):
    board = Board(shape)
    sole = [(0.5, 0.04), (0.68, 0.08), (0.79, 0.2), (0.78, 0.36), (0.68, 0.52), (0.64, 0.62), (0.36, 0.62), (0.31, 0.48), (0.25, 0.32), (0.27, 0.16), (0.37, 0.07)]
    turns = np.linspace(0.0, len(sole), 80, endpoint=False)
    ring = np.array(sole + [sole[0]])
    smooth = np.stack([soft(np.tile(np.interp(turns, np.arange(len(sole) + 1), ring[:, axis]), 3), 2.0)[80:160] for axis in (0, 1)], axis=-1)
    board.outline([tuple(point) for point in smooth])
    if wrapped:
        board.oval((0.49, 0.78), 0.17, 0.2)
        fold = Board(shape)
        for line in range(7):
            y = 0.12 + 0.13 * line
            fold.stroke(wobbly((0.15, y + rng.uniform(-0.05, 0.05)), (0.85, y + rng.uniform(-0.05, 0.05)), rng, 0.012), 0.02)
        return {"alpha": grained(np.clip(board.values() - 0.7 * fold.values(), 0.0, 1.0), shape, rng, 0.6 - 0.5 * press)}
    board.outline([(0.34, 0.72), (0.66, 0.72), (0.67, 0.88), (0.6, 0.95), (0.4, 0.95), (0.33, 0.88)])
    values = board.values()
    if nails:
        studs = Board(shape)
        for row in range(6):
            for column in range(4):
                studs.oval((0.36 + 0.095 * column + rng.normal(0.0, 0.004), 0.14 + 0.075 * row), 0.026, 0.012)
        for column in range(3):
            studs.oval((0.41 + 0.09 * column, 0.8), 0.026, 0.012)
            studs.oval((0.41 + 0.09 * column, 0.88), 0.026, 0.012)
        values = values * 0.6 + np.minimum(values, studs.values()) * 0.4
    if left:
        values = values[:, ::-1]
    return {"alpha": grained(soft(values, shape[0] / 300.0), shape, rng, 0.6 - 0.5 * press)}


KINDS = {"soot": soot, "pool": pool, "water_edge": water_edge, "lime_run": lime_run, "scrape": scrape, "chalk": chalk, "hand": hand, "boot": boot}
