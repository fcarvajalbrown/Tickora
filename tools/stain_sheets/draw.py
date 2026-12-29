import math

import numpy as np
from PIL import Image, ImageDraw

from cut import ramp, soft

FINER = 3
DIGITS = {
    "0": [[(0.5, 0.0), (0.1, 0.3), (0.1, 0.75), (0.5, 1.0), (0.9, 0.7), (0.88, 0.25), (0.5, 0.0)]],
    "1": [[(0.35, 0.2), (0.55, 0.0), (0.55, 1.0)]],
    "2": [[(0.1, 0.2), (0.4, 0.0), (0.8, 0.15), (0.75, 0.45), (0.1, 1.0), (0.9, 0.97)]],
    "3": [[(0.1, 0.1), (0.6, 0.0), (0.8, 0.22), (0.4, 0.47), (0.85, 0.7), (0.6, 0.98), (0.08, 0.9)]],
    "4": [[(0.6, 0.0), (0.05, 0.65), (0.95, 0.62)], [(0.66, 0.35), (0.62, 1.0)]],
    "5": [[(0.85, 0.0), (0.2, 0.04), (0.15, 0.45), (0.6, 0.4), (0.9, 0.65), (0.65, 0.97), (0.08, 0.95)]],
    "6": [[(0.75, 0.0), (0.25, 0.4), (0.12, 0.75), (0.4, 1.0), (0.85, 0.85), (0.75, 0.55), (0.18, 0.6)]],
    "7": [[(0.08, 0.05), (0.88, 0.0), (0.4, 1.0)], [(0.3, 0.52), (0.8, 0.48)]],
    "8": [[(0.82, 0.15), (0.45, 0.0), (0.18, 0.25), (0.8, 0.72), (0.5, 1.0), (0.15, 0.78), (0.82, 0.15)]],
    "9": [[(0.85, 0.25), (0.45, 0.0), (0.12, 0.28), (0.45, 0.5), (0.85, 0.25), (0.7, 1.0)]],
}
WAYS = {"right": lambda x, y: (x, y), "left": lambda x, y: (1.0 - x, y), "ahead": lambda x, y: (y, 1.0 - x)}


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
    away = np.hypot(x * long, y) + (noise(shape, rng, 3, 5) - 0.5) * 0.6
    inside = 1.0 - ramp(0.68, 0.98, np.maximum(np.abs(x), np.abs(y)) + (noise(shape, rng, 5, 3) - 0.5) * 0.12)
<<<<<<< HEAD
    return {"alpha": (1.0 - ramp(0.1, 1.05, away)) ** 1.2 * (0.7 + 0.3 * noise(shape, rng, 24, 3)) * inside}
=======
    return {"alpha": (1.0 - ramp(0.1, 1.05, away)) ** 1.2 * (0.35 + 0.65 * ramp(0.25, 0.75, noise(shape, rng, 8, 5))) * (0.75 + 0.25 * noise(shape, rng, 40, 3)) * inside}
>>>>>>> origin/overnight/mine-next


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
<<<<<<< HEAD
        middle = np.clip(0.5 + rng.normal(0.0, 0.15), 0.14, 0.86) + np.interp(down, np.linspace(0, 1, 13), np.cumsum(rng.normal(0.0, 0.008, 13)))
        length = rng.uniform(0.3, 0.95) ** 1.2
        thick = np.interp(down, [0.0, 0.08, length * 0.6, length], [0.03, rng.uniform(0.012, 0.04), rng.uniform(0.008, 0.022), 0.003])
        body = np.exp(-np.abs((across[None, :] - middle[:, None]) / thick[:, None]) ** 3)
        alpha = np.maximum(alpha, rng.uniform(0.35, 1.0) * body * (1.0 - ramp(length * 0.5, length, down))[:, None])
    crust = ramp(0.25, 0.7, 0.5 * noise(shape, rng, 40, 3) + 0.6 * noise(shape, rng, 7, 4))
    alpha *= crust * ramp(0.0, 0.1, down)[:, None]
=======
        drift = np.interp(down, np.linspace(0, 1, 9), np.cumsum(rng.normal(0.0, 0.022, 9)))
        wobble = np.interp(down, np.linspace(0, 1, 41), rng.normal(0.0, 0.006, 41))
        middle = np.clip(0.5 + rng.normal(0.0, 0.15), 0.18, 0.82) + drift + wobble
        length = rng.uniform(0.3, 0.95) ** 1.2
        thick = np.interp(down, [0.0, 0.08, length * 0.6, length], [0.04, rng.uniform(0.016, 0.05), rng.uniform(0.01, 0.03), 0.004])
        thick = thick * (0.7 + 0.6 * np.interp(down, np.linspace(0, 1, 17), rng.random(17)))
        away = np.abs(across[None, :] - middle[:, None]) / thick[:, None]
        body = 0.75 * np.exp(-(away ** 1.5)) + 0.25 * np.exp(-((away / 3.5) ** 1.2))
        strength = rng.uniform(0.3, 0.85) * (0.55 + 0.45 * np.interp(down, np.linspace(0, 1, 11), rng.random(11)))
        alpha = np.maximum(alpha, strength[:, None] * body * (1.0 - ramp(length * 0.35, length, down))[:, None])
    crust = ramp(0.2, 0.85, 0.45 * noise(shape, rng, 30, 3) + 0.65 * noise(shape, rng, 6, 5))
    alpha *= crust * ramp(0.0, 0.12, down)[:, None]
    edge = ramp(0.0, 0.1, across) * ramp(0.0, 0.1, 1.0 - across)
    alpha = soft(alpha * edge[None, :], max(shape) / 300.0)
>>>>>>> origin/overnight/mine-next
    return {"alpha": alpha, "height": alpha * (0.6 + 0.4 * noise(shape, rng, 30, 3))}


def fibres(shape, rng, across=16):
    high, wide = shape
    long = noise((high, max(4, wide // across)), rng, 6, 5)
    return soft(np.repeat(long, across + 1, axis=1)[:, :wide], 1.0)


def scrape(shape, rng, grooves=6):
    board = Board(shape)
    lean = rng.uniform(-0.12, 0.12)
    middle = rng.uniform(0.35, 0.65)
    for groove in range(grooves):
        height = np.clip(middle + rng.normal(0.0, 0.13), 0.15, 0.85)
        start, length = rng.uniform(0.05, 0.4), rng.uniform(0.2, 0.55)
        tilt = lean + rng.normal(0.0, 0.04)
        path = wobbly((start, height), (min(0.95, start + length), np.clip(height + tilt, 0.1, 0.9)), rng, 0.003, 24)
        wide, deep = rng.uniform(0.002, 0.006) * rng.choice([1.0, 1.0, 2.2]), rng.uniform(0.35, 1.0)
        for at, (here, there) in enumerate(zip(path, path[1:])):
            bite = math.sin(math.pi * (at + 0.7) / 24.0) ** 0.7
            board.stroke([here, there], wide * bite * rng.uniform(0.6, 1.2), deep * bite)
    cut = board.values()
    torn = cut * ramp(0.32, 0.6, 0.7 * fibres(shape, rng) + 0.4 * noise(shape, rng, 40, 3))
    return {"alpha": np.clip(torn + 0.3 * soft(cut, shape[0] / 50.0), 0.0, 1.0), "height": -torn}


def axe(shape, rng, cuts=3):
    x, y = places(shape)
    lean = rng.uniform(-0.35, 0.35)
    middle, side = rng.uniform(-0.25, 0.25), rng.uniform(-0.2, 0.2)
    alpha, height = np.zeros(shape), np.zeros(shape)
    for cut in range(cuts):
        turn = lean + rng.normal(0.0, 0.12)
        across, down = x - side - rng.normal(0.0, 0.16), y - middle - (cut - (cuts - 1) / 2.0) * 0.26 - rng.normal(0.0, 0.06)
        along, over = across * math.cos(turn) + down * math.sin(turn), down * math.cos(turn) - across * math.sin(turn)
        long, thick = rng.uniform(0.35, 0.75), rng.uniform(0.09, 0.2)
        inside = 1.0 - np.abs(along / long) ** 3 - np.where(over > 0.0, over / (0.4 * thick), -over / thick) + 0.6 * (noise(shape, rng, 9, 4) - 0.5)
        bite = ramp(0.0, 0.7, inside + 0.5 * (fibres(shape, rng, 6) - 0.5))
        alpha = np.maximum(alpha, bite * rng.uniform(0.6, 1.0) * np.clip(1.0 + 0.7 * over / thick, 0.25, 1.0))
        height = np.minimum(height, -bite * np.clip(1.0 + over / thick, 0.15, 1.0))
<<<<<<< HEAD
    return {"alpha": alpha * (0.7 + 0.3 * noise(shape, rng, 40, 3)) * (1.0 - ramp(0.8, 0.97, np.maximum(np.abs(x), np.abs(y)))), "height": height}
=======
    tone = np.clip(1.25 + 0.95 * height, 0.35, 1.2) * (0.75 + 0.5 * fibres(shape, rng, 8))
    return {"alpha": alpha * (0.7 + 0.3 * noise(shape, rng, 40, 3)) * (1.0 - ramp(0.8, 0.97, np.maximum(np.abs(x), np.abs(y)))), "height": height, "tone": tone}


def gouge(shape, rng, grooves=3):
    high, wide = shape
    x = (np.arange(wide) + 0.5) / wide
    y = (np.arange(high) + 0.5) / high
    lean = rng.uniform(-0.35, 0.35)
    alpha, height, tone = np.zeros(shape), np.zeros(shape), np.ones(shape)
    first = 0.5 - 0.11 * (grooves - 1) / 2.0
    for groove in range(grooves):
        start = rng.uniform(0.08, 0.25)
        end = min(0.92, start + rng.uniform(0.4, 0.7))
        knots = np.linspace(0.0, 1.0, 9)
        middle = first + 0.11 * groove + rng.normal(0.0, 0.02) + lean * (x - 0.5) + np.interp(x, knots, np.cumsum(rng.normal(0.0, 0.004, 9)))
        along = np.clip((x - start) / (end - start), 0.0, 1.0)
        thick = rng.uniform(0.022, 0.05) * np.sin(np.pi * along ** 0.6) ** 0.6 * np.interp(x, np.linspace(0.0, 1.0, 15), rng.uniform(0.25, 1.4, 15))
        over = (y[:, None] - middle[None, :]) / np.maximum(thick[None, :], 1e-4)
        ragged = 1.8 * (noise(shape, rng, 22, 4) - 0.5) + 1.1 * (fibres(shape, rng, 10) - 0.5)
        bite = ramp(0.0, 0.6, 1.0 - np.abs(over) + ragged) * (thick[None, :] > 0.002)
        lip = np.clip(-over, 0.0, 1.0)
        tone = np.where(bite > alpha, 1.0 - 0.75 * lip ** 1.5, tone)
        alpha = np.maximum(alpha, bite * rng.uniform(0.75, 1.0))
        height = np.minimum(height, -bite * (1.0 - np.clip(np.abs(over), 0.0, 1.0) ** 2))
    return {"alpha": alpha, "height": height, "tone": tone * (0.7 + 0.5 * fibres(shape, rng, 14))}


def grease(shape, rng, strokes=5):
    x, y = places(shape)
    smear = np.zeros(shape)
    for _ in range(strokes):
        across, down = rng.uniform(-0.35, 0.35), rng.uniform(-0.4, 0.4)
        turn, long, thick = rng.normal(0.0, 0.35), rng.uniform(0.25, 0.5), rng.uniform(0.1, 0.24)
        along = (y - down) * math.cos(turn) + (x - across) * math.sin(turn)
        over = (x - across) * math.cos(turn) - (y - down) * math.sin(turn)
        body = 1.0 - ramp(0.35, 1.15, np.hypot(along / long, over / thick) + 0.5 * (noise(shape, rng, 5, 4) - 0.5))
        smear = 1.0 - (1.0 - smear) * (1.0 - body * rng.uniform(0.5, 0.95))
    worn = 0.45 + 0.55 * ramp(0.25, 0.7, 0.6 * noise(shape, rng, 9, 4) + 0.4 * fibres(shape, rng, 6).T[: shape[0], : shape[1]] if shape[0] == shape[1] else noise(shape, rng, 9, 4))
    return {"alpha": smear * worn * (1.0 - ramp(0.8, 0.97, np.maximum(np.abs(x), np.abs(y))))}
>>>>>>> origin/overnight/mine-next


def split(shape, rng, forks=2):
    board = Board(shape)
    for line in range(forks + 1):
        long = rng.uniform(0.62, 0.86) if line == 0 else rng.uniform(0.15, 0.4)
        start = rng.uniform(0.06, 0.92 - long)
        across = np.clip(0.5 + (0.0 if line == 0 else rng.normal(0.0, 0.16)), 0.2, 0.8)
        path = wobbly((across, start), (across + rng.uniform(-0.12, 0.12), start + long), rng, 0.012, 32)
        wide = rng.uniform(0.09, 0.2) if line == 0 else rng.uniform(0.03, 0.08)
        for at, (here, there) in enumerate(zip(path, path[1:])):
            open_ = math.sin(math.pi * (at + 0.6) / 32.0) ** 0.8
            board.stroke([here, there], wide * open_ * rng.uniform(0.6, 1.3), min(1.0, 0.45 + 0.7 * open_))
    gap = board.values()
    return {"alpha": np.clip(gap + 0.35 * soft(gap, shape[1] / 24.0), 0.0, 1.0)}


<<<<<<< HEAD
=======
def nail(shape, rng, run=1.0, heads=1):
    high, wide = shape
    x, y = places(shape)
    alpha = np.zeros(shape)
    for head in range(heads):
        across = rng.uniform(-0.2, 0.2) + (head - (heads - 1) / 2.0) * 0.55
        top = -0.82 + rng.uniform(0.0, 0.08)
        size = rng.uniform(0.11, 0.16)
        away = np.hypot((x - across) * wide / high, y - top) * high / wide
        disc = 1.0 - ramp(size * 0.75, size, away + (noise(shape, rng, 9, 2) - 0.5) * 0.05)
        halo = 0.45 * np.exp(-((away / (size * 2.2)) ** 2))
        down = np.clip((y - top) / max(1.82 * run, 1e-6), 0.0, 1.0)
        drift = np.interp(down, np.linspace(0, 1, 9), np.cumsum(rng.normal(0.0, 0.03, 9)))
        thick = np.interp(down, [0.0, 0.1, 0.6, 1.0], [size * 0.9, size * rng.uniform(1.0, 1.7), size * rng.uniform(0.5, 1.2), size * 0.2])
        beside = np.abs(x - across - drift) / thick
        streak = (0.8 * np.exp(-(beside ** 1.6)) + 0.2 * np.exp(-((beside / 3.0) ** 1.2))) * (1.0 - down) ** 0.8 * (y > top)
        streak = streak * ramp(0.15, 0.8, 0.5 * fibres(shape, rng, 6) + 0.6 * noise(shape, rng, 10, 4)) * rng.uniform(0.6, 1.0)
        alpha = np.maximum(alpha, np.maximum(disc, np.maximum(halo, streak)))
    edge = 1.0 - ramp(0.86, 0.98, np.maximum(np.abs(x), np.abs(y)))
    return {"alpha": np.clip(alpha, 0.0, 1.0) * edge}


>>>>>>> origin/overnight/mine-next
def grain_of(shape, rng):
    return 0.45 * noise(shape, rng, 140, 2) + 0.3 * noise(shape, rng, 28, 3) + 0.45 * noise(shape, rng, 5, 3)


def grained(values, shape, rng, worn):
    return values * ramp(worn, worn + 0.35, grain_of(shape, rng))


def rubbed(values, shape, rng):
    grain = 0.35 + 0.65 * ramp(0.3, 0.6, fibres(shape, rng))
    sleeve = 0.5 + 0.5 * ramp(0.25, 0.6, noise(shape, rng, 2, 2))
    return values * grain * sleeve


def chalk(shape, rng, mark="tally", count=5, digits="4", way="right", thicker=1.0, worn=False):
    board = Board(shape)
    thick = 0.022 * thicker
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
        turned = WAYS[way]
        tip = turned(0.86, 0.5)
        board.stroke(wobbly(turned(0.12, 0.52), tip, rng, 0.007), thick * 1.3)
        for end in ((0.64, 0.3), (0.62, 0.71)):
            board.stroke(wobbly(tip, turned(*end), rng, 0.006), thick * 1.3)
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
<<<<<<< HEAD
    return {"alpha": grained(soft(board.values(), 1.0), shape, rng, 0.38)}
=======
    drawn = grained(soft(board.values(), 1.0), shape, rng, 0.38)
    return {"alpha": rubbed(drawn, shape, rng) if worn else drawn}
>>>>>>> origin/overnight/mine-next


FINGERS = (((0.385, 0.49), 0.29, -0.14), ((0.475, 0.465), 0.325, -0.03), ((0.565, 0.48), 0.30, 0.08), ((0.65, 0.525), 0.235, 0.22))
PALM = (((0.40, 0.82), (0.365, 0.66), 0.088, 0.07), ((0.62, 0.85), (0.645, 0.62), 0.072, 0.07), ((0.385, 0.54), (0.635, 0.56), 0.058, 0.052), ((0.50, 0.80), (0.50, 0.60), 0.09, 0.09))
THUMB = (((0.325, 0.71), (0.235, 0.61), 0.05, 0.041), ((0.215, 0.585), (0.165, 0.505), 0.041, 0.033))
CREASES = (((0.33, 0.60), (0.43, 0.63), (0.47, 0.74), (0.46, 0.88)), ((0.33, 0.605), (0.47, 0.64), (0.62, 0.72)), ((0.71, 0.60), (0.58, 0.585), (0.47, 0.53)))
HAND_FOOT = 0.93


def capsule(x, y, start, end, first, last):
    along, down = end[0] - start[0], end[1] - start[1]
    share = np.clip(((x - start[0]) * along + (y - start[1]) * down) / max(along * along + down * down, 1e-9), 0.0, 1.0)
    return np.hypot(x - start[0] - share * along, y - start[1] - share * down) - (first + (last - first) * share)


def merged(distances, round_):
    return -round_ * np.logaddexp.reduce([-one / round_ for one in distances], axis=0)


def finger(root, length, lean, rng):
    lean += rng.normal(0.0, 0.05)
    bend = rng.normal(0.0, 0.05)
    at, parts = root, []
    for share, thick in ((0.40, 0.034), (0.31, 0.032), (0.29, 0.030)):
        end = (at[0] + math.sin(lean) * length * share, at[1] - math.cos(lean) * length * share)
        near, far = 0.2, 0.86
        parts.append((tuple(a + (b - a) * near for a, b in zip(at, end)), tuple(a + (b - a) * far for a, b in zip(at, end)), thick, thick * 0.93))
        at, lean = end, lean + bend
    return parts


def hand(shape, rng, long=1.0, press=0.8, drag=0.0, fingers=5, left=False):
    size = (1.0 - 0.6 * drag) / (1.0 + 0.4 * (long - 1.0))
    foot = 0.95 - 0.6 * drag
    x, y = places(shape)
    x, y = (x / 2.0) / size + 0.5, ((y + 1.0) / 2.0 - foot) / size + HAND_FOOT
    sway = 0.02 * (noise(shape, rng, 3, 2) - 0.5)
    x, y = x + sway, y + sway[::-1]
    parts = [*PALM, *THUMB]
    for root, length, lean in FINGERS[:max(0, fingers - 1)] if fingers < 5 else FINGERS:
        parts += finger(root, length * long, lean, rng)
    away = merged([capsule(x, y, *part) for part in parts], 0.007) + 0.016 * (noise(shape, rng, 30, 3) - 0.5)
    solid = 1.0 - ramp(-0.012, 0.004, away)
    hollow = np.exp(-(((x - 0.51) / 0.075) ** 2 + ((y - 0.70) / 0.10) ** 2))
    lines = Board(shape)
    for crease in CREASES:
        lines.stroke([((px - 0.5) * size + 0.5, (py - HAND_FOOT) * size + foot) for px, py in crease], 0.006 * size, 0.8)
    solid *= 1.0 - soft(lines.values(), shape[0] / 400.0)
    worn = 0.6 - 0.45 * press + 0.4 * hollow + 0.12 * ramp(-0.02, 0.0, away)
    values = solid * ramp(worn, worn + 0.3, grain_of(shape, rng)) * (0.75 + 0.25 * ramp(0.0, 0.05, -away))
    if drag:
        rows = max(1, int(drag * shape[0]))
        smear = np.maximum.reduce([np.pad(solid, ((step, 0), (0, 0)))[:shape[0]] * (1.0 - step / rows) ** 1.5 for step in range(0, rows, max(1, shape[0] // 128))])
        streaks = np.repeat(noise((1, shape[1]), rng, 60, 3), shape[0], axis=0)
        values = np.maximum(values, 0.75 * soft(smear, shape[0] / 200.0) * ramp(0.25, 0.8, streaks) * (0.5 + 0.5 * noise(shape, rng, 40, 3)))
    if left:
        values = values[:, ::-1]
    return {"alpha": np.clip(values * (0.55 + 0.45 * press), 0.0, 1.0)}


def rounded(values, pixels):
    return ramp(0.35, 0.65, soft(values, pixels))


def boot(shape, rng, press=0.8, nails=True, left=False, wrapped=False):
    board = Board(shape)
    sole = [(0.47, 0.04), (0.64, 0.07), (0.77, 0.18), (0.79, 0.33), (0.71, 0.48), (0.66, 0.6), (0.65, 0.68), (0.35, 0.68), (0.33, 0.56), (0.27, 0.42), (0.23, 0.27), (0.27, 0.12), (0.36, 0.06)]
    turns = np.linspace(0.0, len(sole), 80, endpoint=False)
    ring = np.array(sole + [sole[0]])
    smooth = np.stack([soft(np.tile(np.interp(turns, np.arange(len(sole) + 1), ring[:, axis]), 3), 1.6)[80:160] for axis in (0, 1)], axis=-1)
    board.outline([tuple(point) for point in smooth])
    wear = 0.62 - 0.45 * press
    uneven = 0.2 * (noise(shape, rng, 3, 3) - 0.5)
    if wrapped:
        board.oval((0.49, 0.79), 0.18, 0.17)
        fold = Board(shape)
        for line in range(9):
            y = 0.1 + 0.1 * line
            fold.stroke(wobbly((0.12, y + rng.uniform(-0.07, 0.07)), (0.88, y + rng.uniform(-0.07, 0.07)), rng, 0.012), rng.uniform(0.012, 0.035), rng.uniform(0.4, 1.0))
        cloth = rounded(board.values() + uneven * board.values(), shape[1] / 24.0)
        return {"alpha": np.clip(grained(np.clip(cloth - 0.7 * soft(fold.values(), shape[0] / 300.0), 0.0, 1.0), shape, rng, wear), 0.0, 1.0)}
    board.outline([(0.33, 0.73), (0.67, 0.73), (0.68, 0.86), (0.62, 0.95), (0.5, 0.97), (0.38, 0.95), (0.32, 0.86)])
    flat = rounded(board.values() * (1.0 + uneven), shape[1] / 40.0)
    rim = np.clip(flat - soft(flat, shape[1] / 24.0), 0.0, 0.5) * 2.0
    values = flat * (0.62 + 0.38 * rim)
    if nails:
        studs = Board(shape)
        for row in range(7):
            for column in range(4):
                if rng.random() > 0.12:
                    studs.oval((0.355 + 0.095 * column + rng.normal(0.0, 0.007), 0.13 + 0.075 * row + rng.normal(0.0, 0.004)), 0.024, 0.012)
        for turn in np.linspace(-0.3, math.pi + 0.3, 7):
            studs.oval((0.5 + 0.12 * math.cos(turn), 0.84 + 0.08 * math.sin(turn)), 0.024, 0.012)
        values = np.maximum(values * 0.75, flat * studs.values())
    if left:
        values = values[:, ::-1]
    return {"alpha": np.clip(grained(soft(values, shape[0] / 500.0), shape, rng, wear), 0.0, 1.0)}


<<<<<<< HEAD
KINDS = {"soot": soot, "pool": pool, "water_edge": water_edge, "lime_run": lime_run, "scrape": scrape, "axe": axe, "split": split, "chalk": chalk, "hand": hand, "boot": boot}
=======
KINDS = {"soot": soot, "pool": pool, "water_edge": water_edge, "lime_run": lime_run, "scrape": scrape, "axe": axe, "gouge": gouge, "grease": grease, "split": split, "nail": nail, "chalk": chalk, "hand": hand, "boot": boot}
>>>>>>> origin/overnight/mine-next
