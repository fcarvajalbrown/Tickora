import numpy as np

from rig import Skeleton
from detail import hollows, threads
from sdf import Noise, outward, smoothstep, spline, taper, to_path, unit, vertex_normals

NAME = "hide"
STEP = 0.006
TRIANGLES = 12500
FAR = 2400
MAP = 2048
PORES = ((0.014, 0.0007), (0.006, 0.0003))
CAGE = 0.018
SHADE = 0.8
BUMP = 0.0012
TEXTURE = "leather_white"
TEXTURE_SIZE = 0.5
TEXTURE_MIX = 0.85
MATERIALS = ["skin", "belly", "wet"]
POSE_VIEW = ((0.1, 0, 1.05), 5.0)
CLAY_VIEWS = [
    ("top", (0, 0, 0), 5.2, 30),
    ("under", (0, 0, 0), 5.2, 30),
]
STRAY = 0.020
CLOSE_VIEWS = {
    "upper": [
        ("mouth", "stand", "core", (0, 0, 0), 1.10, 0, 0.0),
        ("mouth_open", "attack", "core", (0, 0, 0), 1.00, 10, 0.05),
        ("throat", "attack", "core", (0, 0, 0), 0.60, 5, 0.0),
        ("belly", "search", "core", (0, 0, 0), 1.80, 20, 0.10),
        ("back", "stand", "core", (0, 0, 0), 1.80, 190, 0.10),
        ("spine", "attack", "core", (0, 0, 0), 1.00, 200, 0.10),
        ("back_from_above", "walk", "core", (0, 0, 0), 1.60, 160, 1.20),
        ("under", "walk", "core", (0, 0, 0), 1.60, 20, -1.00),
    ],
    "lower": [
        ("claws", "attack", "fl_3", (0, 0, 0), 0.90, 20, 0.05),
        ("claws_back", "attack", "fl_3", (0, 0, 0), 0.90, 170, 0.10),
        ("wing", "search", "fl_2", (0, 0, 0), 1.00, 40, 0.0),
        ("lower_claws", "stand", "bl_3", (0, 0, 0), 0.90, 20, 0.05),
        ("rim", "stand", "l_3", (0, 0, 0), 0.80, 60, 0.05),
        ("fold", "shy", "l_2", (0, 0, 0), 1.10, 60, 0.0),
        ("tail", "walk", "b_2", (0, 0, 0), 1.00, 150, 0.30),
        ("head_flap", "attack", "f_2", (0, 0, 0), 0.90, 30, 0.0),
    ],
}
PAIR_VIEWS = [
    ("whole_front", "stand", "core", (0, 0, 0), 4.20, 20, 0.10),
    ("whole_crawl", "walk", "core", (0, 0, 0), 4.20, 50, 0.60),
    ("whole_attack", "attack", "core", (0, 0, 0), 4.20, 35, 0.10),
    ("mouth", "attack", "core", (0, 0, 0), 1.20, 15, 0.05),
    ("claws", "attack", "fl_3", (0, 0, 0), 1.00, 20, 0.05),
    ("back", "stand", "core", (0, 0, 0), 2.00, 190, 0.10),
]
COLUMNS = 72
FINE_COLUMNS = 680
CHAINS = {"f": 0, "fl": 47, "l": 90, "bl": 134, "b": 180, "br": -134, "r": -90, "fr": -47}
SPLITS = (0.10, 0.40, 0.70, 1.0)
PETALS = 5
MOUTH = np.array((0.06, 0.0))
RING = 0.155


def reach(turn):
    turn = np.arctan2(np.sin(turn), np.cos(turn))
    out = 0.70 + 0.03 * np.sin(5 * turn + 0.6) + 0.022 * np.sin(11 * turn)
    for at, grow, wide in ((0, 0.24, 15), (47, 0.50, 12), (-47, 0.47, 12.5), (134, 0.47, 12), (-134, 0.50, 11.5), (180, 0.22, 11), (90, 0.05, 20), (-90, 0.07, 20)):
        off = np.degrees(turn) - at
        off = (off + 180) % 360 - 180
        out = out + grow * np.exp(-((off / wide) ** 2))
    return out


def round_grid(columns):
    axis = np.linspace(-1, 1, columns + 1)
    u, v = np.meshgrid(axis, axis, indexing="ij")
    x, y = u * np.sqrt(1 - v * v / 2), v * np.sqrt(1 - u * u / 2)
    radius, turn = np.hypot(x, y).clip(0, 1), np.arctan2(y, x)
    radius[(0, -1), :] = 1
    radius[:, (0, -1)] = 1
    return radius, turn


def even_rim(first, last, count):
    turn = np.radians(np.linspace(first, last, 400))
    at = np.stack([np.cos(turn), np.sin(turn)], 1) * reach(turn)[:, None]
    length = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(at, axis=0), axis=1))])
    return np.interp(np.linspace(0, length[-1], count + 1), length, turn)


def even_grid(columns):
    radius, turn = round_grid(columns)
    turn[-1, :] = even_rim(-47, 47, columns)
    turn[:, -1] = even_rim(134, 47, columns)
    turn[0, :] = even_rim(226, 134, columns)
    turn[:, 0] = even_rim(-134, -47, columns)
    at = np.stack([np.cos(turn), np.sin(turn)], 2) * (radius * reach(turn))[..., None]
    for _ in range(7000):
        at[1:-1, 1:-1] = (at[:-2, 1:-1] + at[2:, 1:-1] + at[1:-1, :-2] + at[1:-1, 2:]) / 4
    return at


def polar_of(at):
    turn = np.arctan2(at[..., 1], at[..., 0])
    return (np.hypot(at[..., 0], at[..., 1]) / reach(turn)).clip(0, 1), turn


def gathered(at):
    off = at - MOUTH
    far = np.linalg.norm(off, axis=-1, keepdims=True)
    return MOUTH + off * (0.55 + 0.45 * smoothstep(0.0, 0.42, far))


def sheet(columns, fine):
    if fine:
        radius, turn = round_grid(columns)
        above, below = (radius**1.05, turn), (radius**1.45, turn)
    else:
        at = even_grid(columns)
        above, below = polar_of(at), polar_of(gathered(at))
    rim = np.ones((columns + 1, columns + 1), bool)
    rim[1:-1, 1:-1] = False
    inmost = 1 - 0.5 / columns if fine else 0.975
    for radius, _ in (above, below):
        radius[~rim] = np.minimum(radius[~rim], inmost)
        radius[rim] = 1
    rim = rim.ravel()
    index = np.arange(len(rim)).reshape(columns + 1, columns + 1)
    lower = np.where(rim, index.ravel(), 0)
    lower[~rim] = len(rim) + np.arange((~rim).sum())
    top = shape(above[0].ravel(), above[1].ravel(), 1, fine)
    bottom = shape(below[0].ravel(), below[1].ravel(), -1, fine)[~rim]
    a, b, c, d = index[:-1, :-1].ravel(), index[1:, :-1].ravel(), index[1:, 1:].ravel(), index[:-1, 1:].ravel()
    faces = np.vstack([np.stack([a, b, c, d], 1), np.stack([lower[d], lower[c], lower[b], lower[a]], 1)])
    return outward(np.vstack([top, bottom]), faces)


def shape(radius, turn, side, fine):
    far = reach(turn)
    x, y = radius * far * np.cos(turn), radius * far * np.sin(turn)
    thick = 0.018 + 0.085 * (1 - smoothstep(0.0, 0.62, radius)) + 0.016 * (1 - radius)
    thick = thick * np.sqrt(np.clip((1 - radius) * 18, 0, 1))
    z = side * thick * (1.0 if side > 0 else 0.75)
    z = z + (0.030 * np.sin(8 * turn + 0.4) + 0.018 * np.sin(15 * turn + 2)) * smoothstep(0.55, 1.0, radius)
    flat = np.stack([x, y, np.zeros_like(x)], 1)
    for angle in CHAINS.values():
        way = np.radians(angle)
        tip = reach(np.array(way)) * np.array((np.cos(way), np.sin(way), 0))
        line = to_path(flat, [tip * 0.12, tip * 0.93])
        along = np.clip((flat @ tip) / (tip @ tip), 0, 1)
        width = (0.030 if fine else 0.042) * (1 - 0.55 * along)
        joints = 1 + 0.35 * np.cos(along * 6 * np.pi) ** 8 if fine else 1.0
        z = z + side * 0.026 * (1 - 0.5 * along) * joints * np.exp(-((line / width) ** 2)) * smoothstep(1.0, 0.94, radius)
    if side > 0:
        ridge = np.exp(-((y / (0.028 if fine else 0.040)) ** 2)) * smoothstep(-0.62, -0.45, x) * (1 - smoothstep(0.62, 0.82, x))
        z = z + ridge * (0.030 + 0.016 * np.cos(x * 2 * np.pi / 0.075) * fine)
    else:
        gap = np.hypot(x - MOUTH[0], y - MOUTH[1])
        around = np.arctan2(y - MOUTH[1], x - MOUTH[0])
        lip = 0.105 * (1 + 0.10 * np.cos(PETALS * around))
        z = z - 0.034 * np.exp(-(((gap - lip) / 0.034) ** 2))
        z = z + 0.105 * (1 - smoothstep(0.02, 0.095, gap))
        if fine:
            z = z + 0.006 * np.cos(26 * around) * np.exp(-(((gap - 0.115) / 0.055) ** 2))
    points = np.stack([x, y, z], 1)
    points = points + detail(points, radius, turn, side, fine)
    return points


def detail(points, radius, turn, side, fine):
    way = np.stack([np.cos(turn) * radius * 6, np.sin(turn) * radius * 6, radius * 0.7], 1)
    seed = 40 if side > 0 else 60
    fold = Noise(seed).layers(way, (0.10, 0.10, 0.5), 3) * 0.007 * smoothstep(0.10, 0.45, radius)
    if not fine:
        return np.stack([np.zeros(len(points))] * 2 + [side * fold * smoothstep(1.0, 0.93, radius)], 1)
    flat = points * (1, 1, 0)
    vein = threads(flat, seed + 1, 0.17, 0.06) * 0.0045 + threads(flat, seed + 5, 0.07, 0.08) * 0.0018
    vein = vein + (1 - np.abs(Noise(seed + 7).layers(way, (0.035, 0.035, 0.4), 2)) * 2) * 0.0016 * smoothstep(0.10, 0.45, radius)
    vein = vein + Noise(seed + 9).layers(flat, 0.022, 2) * 0.0012
    lump = Noise(seed + 2).layers(points * (1, 1, 0), 0.07, 3) * 0.003
    return np.stack([np.zeros(len(points))] * 2 + [side * (fold + vein + lump) * smoothstep(1.0, 0.93, radius)], 1)


def build_joints():
    j = {"core": (0, 0, 0), "core_end": (0.08, 0, 0)}
    for name, angle in CHAINS.items():
        way = np.radians(angle)
        far = reach(np.array(way)) * np.array((np.cos(way), np.sin(way), 0))
        for i, split in enumerate(SPLITS):
            j[f"{name}{i}"] = far * split
    for i in range(PETALS):
        way = 2 * np.pi * (i + 0.5) / PETALS
        out = np.array((np.cos(way), np.sin(way), 0))
        j[f"p{i}a"] = (*MOUTH, -0.05) + out * RING
        j[f"p{i}b"] = (*MOUTH, -0.07) + out * 0.05
    return j


def build_bones():
    b = [("core", None, "core", "core_end")]
    for name in CHAINS:
        for i in range(3):
            b.append((f"{name}_{i + 1}", f"{name}_{i}" if i else "core", f"{name}{i}", f"{name}{i + 1}"))
    for i in range(PETALS):
        b.append((f"petal{i}", "core", f"p{i}a", f"p{i}b"))
    return b


J = {name: np.array(at, float) for name, at in build_joints().items()}
SKELETON = Skeleton(J, build_bones())


def sculpt(step):
    return sheet(FINE_COLUMNS, True)


def low():
    points, quads = sheet(COLUMNS, False)
    half = len(quads) // 2
    above, below = quads[:half], quads[half:]
    on_rim = np.zeros(len(points), bool)
    on_rim[np.intersect1d(above, below)] = True
    faces = []
    for top, bottom in zip(above, below):
        first = 0 if np.linalg.norm(points[top[0]] - points[top[2]]) < np.linalg.norm(points[top[1]] - points[top[3]]) else 1
        if on_rim[top].sum() == 3:
            first = int(np.flatnonzero(~on_rim[top])[0]) % 2
        for face, start in ((top, first), (bottom, first + 1)):
            a, b, c, d = np.roll(face, -start)
            faces += [(a, b, c), (a, c, d)]
    return points, faces


def polar(points):
    turn = np.arctan2(points[:, 1], points[:, 0])
    return np.hypot(points[:, 0], points[:, 1]) / reach(turn), turn


def from_mouth(points):
    off = points[:, :2] - MOUTH
    return np.hypot(off[:, 0], off[:, 1]), np.arctan2(off[:, 1], off[:, 0])


def weigh(points, table, order):
    radius, turn = polar(points)
    table = np.zeros((len(points), len(order)))
    names = sorted(CHAINS, key=lambda name: CHAINS[name])
    angles = np.array([CHAINS[name] for name in names], float)
    degrees = np.degrees(turn)
    spread = np.zeros((len(points), len(names)))
    for i in range(len(names)):
        start, stop = angles[i], angles[(i + 1) % len(names)]
        gap = (stop - start) % 360
        along = (degrees - start) % 360 / gap
        inside = along < 1
        share = smoothstep(0, 1, along)
        spread[inside, i] = 1 - share[inside]
        spread[inside, (i + 1) % len(names)] = share[inside]
    core = 1 - smoothstep(0.06, 0.30, radius)
    first = 1 - smoothstep(SPLITS[1] - 0.10, SPLITS[1] + 0.10, radius)
    last = smoothstep(SPLITS[2] - 0.10, SPLITS[2] + 0.10, radius)
    for i, name in enumerate(names):
        for segment, share in ((1, first), (2, 1 - first - last), (3, last)):
            table[:, order[f"{name}_{segment}"]] = spread[:, i] * share * (1 - core)
    table[:, order["core"]] = core
    gap, around = from_mouth(points)
    petal = (1 - smoothstep(0.085, RING + 0.03, gap)) * smoothstep(0.012, 0.075, gap) * (points[:, 2] < -0.008)
    slot = (around / (2 * np.pi) * PETALS - 0.5) % PETALS
    base = np.floor(slot).astype(int)
    share = smoothstep(0, 1, slot - base)
    table *= (1 - petal)[:, None]
    for i in range(PETALS):
        table[:, order[f"petal{i}"]] += petal * ((base == i) * (1 - share) + ((base + 1) % PETALS == i) * share)
    return table


SMOOTH_WEIGHTS = 3


def paint(points, faces):
    normals = vertex_normals(points, faces)
    radius, turn = polar(points)
    under = smoothstep(0.1, -0.1, normals[:, 2])
    dark = np.array((0.050, 0.030, 0.022))
    scar = np.array((0.17, 0.115, 0.090))
    belly = np.array((0.205, 0.135, 0.105))
    blood = np.array((0.11, 0.014, 0.012))
    ink = np.array((0.055, 0.028, 0.040))
    flat = points * (1, 1, 0)
    patch = smoothstep(0.12, 0.5, Noise(3).layers(flat, 0.36, 4))[:, None]
    top = dark * (1 - patch) + scar * patch
    top = top * (0.75 + 0.45 * Noise(7).layers(flat, 0.03, 2)[:, None])
    vein = np.clip(1 - np.abs(Noise(61).layers(flat, 0.17, 3)) * 5, 0, 1)[:, None]
    low_side = belly * (0.85 + 0.35 * Noise(8).layers(flat, 0.2, 3)[:, None])
    low_side = low_side * (1 - 0.6 * vein) + ink * 0.6 * vein
    rim = (smoothstep(0.52, 0.95, radius + 0.16 * Noise(10).layers(flat, 0.09, 3)))[:, None] * 0.88
    low_side = low_side * (1 - rim) + dark * 0.8 * rim
    gap, _ = from_mouth(points)
    sore = (1 - smoothstep(0.10, 0.25, gap + 0.03 * Noise(11).layers(flat, 0.05, 2)))[:, None] * 0.9
    low_side = low_side * (1 - sore) + blood * sore
    throat = (1 - smoothstep(0.045, 0.092, gap))[:, None]
    low_side = low_side * (1 - throat) + np.array((0.018, 0.003, 0.003)) * throat
    cavity = hollows(points, faces, 6, 0.0014)
    tone = top * (1 - under[:, None]) + low_side * under[:, None]
    tone = tone * (1 - 0.55 * np.clip(cavity, 0, 1)[:, None]) * (1 + 0.40 * np.clip(-cavity, 0, 1)[:, None])
    return np.clip(tone, 0.003, 1)


def extras():
    out = []
    rng = np.random.default_rng(3)
    horn = (0.11, 0.080, 0.050)
    for name, angle in CHAINS.items():
        if name in ("f", "l", "r", "b"):
            continue
        for spread in (-1, 0, 1):
            way = np.radians(angle + spread * 5.5)
            far = reach(np.array(way))
            z = 0.030 * np.sin(8 * way + 0.4) + 0.018 * np.sin(15 * way + 2)
            aim = np.radians(angle + spread * 20)
            forward = np.array((np.cos(aim), np.sin(aim), 0))
            start = np.array((np.cos(way) * far, np.sin(way) * far, z)) - forward * 0.035
            path = [start, start + forward * 0.065 + (0, 0, 0.012), start + forward * 0.125 + (0, 0, -0.012), start + forward * 0.150 + (0, 0, -0.070)]
            verts, faces = taper(spline(path, 13), np.interp(np.linspace(0, 1, 12), [0, 0.35, 0.7, 1], [0.018, 0.0168, 0.0115, 0.0022]), 8)
            out.append({"verts": verts, "faces": faces, "colour": horn, "bones": {f"{name}_3": 1.0}, "material": "wet"})
    order = {name: i for i, name in enumerate(SKELETON.names)}
    for i in range(24):
        angle = i * 15 + rng.uniform(-3, 3)
        if min(abs((angle - a + 180) % 360 - 180) for a in (47, -47, 134, -134)) < 12:
            continue
        way = np.radians(angle)
        far = reach(np.array(way))
        z = 0.030 * np.sin(8 * way + 0.4) + 0.018 * np.sin(15 * way + 2)
        forward = np.array((np.cos(way), np.sin(way), 0))
        start = np.array((*(forward[:2] * far), z)) - forward * 0.025
        size = rng.uniform(0.7, 1.15)
        path = [start, start + forward * 0.045 * size, start + forward * 0.075 * size + (0, 0, -0.040 * size)]
        verts, faces = taper(spline(path, 9), np.linspace(0.0125, 0.0022, 8), 6)
        share = weigh(np.array([forward * far * 0.985]), None, order)[0]
        bones = {name: float(share[k]) for name, k in order.items() if share[k] > 0.01}
        out.append({"verts": verts, "faces": faces, "colour": horn, "bones": bones, "material": "wet"})
    for i in range(15):
        way = 2 * np.pi * (i + 0.5) / 15
        out_way = np.array((np.cos(way), np.sin(way), 0))
        start = np.array((*MOUTH, -0.082)) + out_way * 0.092
        long = 0.066 if i % 3 == 1 else 0.044
        path = [start + (0, 0, 0.014), start - out_way * long * 0.45 + (0, 0, -0.012), start - out_way * long + (0, 0, -0.002)]
        verts, faces = taper(spline(path, 9), np.linspace(0.0095, 0.0018, 8), 6)
        bone = int((way / (2 * np.pi) * PETALS)) % PETALS
        out.append({"verts": verts, "faces": faces, "colour": (0.42, 0.33, 0.18), "bones": {f"petal{bone}": 1.0}, "material": "wet"})
    return out


def shell_of(centres, normals):
    return (normals[:, 2] > 0).astype(int)


def material_of(centres):
    radius, _ = polar(centres)
    gap, _ = from_mouth(centres)
    under = centres[:, 2] < 0.0
    return np.where(under & (gap < 0.17), 2, np.where(under, 1, 0))


def chain(pose, name, *ways):
    for i, way in enumerate(ways):
        pose.point(f"{name}_{i + 1}", way)
    return pose


def gape(pose, degrees):
    for i in range(PETALS):
        way = 2 * np.pi * (i + 0.5) / PETALS
        pose.spin(f"petal{i}", (-np.sin(way), np.cos(way), 0), -degrees)
    return pose


def poses():
    out = {}
    p = SKELETON.pose((-0.10, 0, 1.165)).spin("core", (0, 1, 0), -86)
    chain(p, "f", (0.02, 0, 1), (0.05, 0.05, 1), (0.95, 0.05, 0.05))
    chain(p, "fl", (0.05, 0.72, 0.72), (-0.02, 0.62, 0.82), (0.45, 0.45, 0.62))
    chain(p, "fr", (0.10, -0.80, 0.50), (0.30, -0.85, -0.10), (0.40, -0.35, -0.90))
    chain(p, "l", (0.10, 1, 0.0), (0.10, 0.95, -0.35), (0.45, 0.60, -0.75))
    chain(p, "r", (0.10, -1, -0.15), (0.05, -0.65, -0.80), (0.30, -0.10, -1))
    chain(p, "bl", (0.02, 0.62, -0.80), (0.0, 0.42, -0.95), (0.40, 0.25, -0.72))
    chain(p, "br", (0.02, -0.45, -0.90), (0.05, -0.20, -1), (0.45, 0.15, -0.90))
    chain(p, "b", (0.02, 0, -1), (0.05, 0.05, -1), (0.60, 0.10, -0.75))
    out["stand"] = p

    p = SKELETON.pose((-0.05, 0, 1.60)).spin("core", (0, 1, 0), -4)
    chain(p, "f", (1, 0, -0.10), (1, 0, -0.35), (0.8, 0.05, -0.85))
    chain(p, "fl", (0.75, 0.62, 0.35), (0.85, 0.50, 0.42), (0.95, 0.20, 0.10))
    chain(p, "fr", (0.55, -0.80, 0.35), (0.35, -0.80, 0.42), (0.20, -0.95, 0.12))
    chain(p, "l", (0.10, 1, 0.10), (0.10, 0.95, -0.45), (0.10, 0.45, -1))
    chain(p, "r", (0.0, -1, 0.10), (0.0, -0.90, -0.50), (0.05, -0.35, -1))
    chain(p, "bl", (-0.55, 0.78, 0.35), (-0.45, 0.80, 0.42), (-0.55, 0.75, 0.10))
    chain(p, "br", (-0.78, -0.62, 0.35), (-0.90, -0.40, 0.42), (-0.95, -0.25, 0.05))
    chain(p, "b", (-1, 0, -0.25), (-0.8, 0.05, -0.80), (-0.3, 0.05, -1))
    out["walk"] = p

    p = SKELETON.pose((-0.20, 0, 1.28)).spin("core", (0, 1, 0), -72).spin("core", (1, 0, 0), 9)
    chain(p, "f", (-0.15, 0.10, 1), (-0.05, 0.05, 1), (-0.9, 0.05, 0.05))
    chain(p, "fl", (-0.05, 0.75, 0.70), (-0.1, 0.80, 0.55), (-0.5, 0.75, 0.10))
    chain(p, "fr", (0.05, -0.75, 0.62), (0.05, -0.80, 0.55), (0.35, -0.80, 0.30))
    chain(p, "l", (0.35, 1, -0.10), (0.65, 0.75, -0.25), (1, 0.20, -0.10))
    chain(p, "r", (0.20, -1, -0.15), (0.35, -0.85, -0.55), (0.6, -0.35, -0.85))
    chain(p, "bl", (0.35, 0.65, -0.75), (0.95, 0.35, -0.35), (0.95, 0.10, 0.50))
    chain(p, "br", (0.30, -0.55, -0.85), (0.60, -0.40, -0.80), (0.95, -0.15, -0.30))
    chain(p, "b", (0.35, 0.05, -1), (0.85, 0.12, -0.65), (1, 0.15, 0.15))
    out["search"] = gape(p, 18)

    p = SKELETON.pose((-0.15, 0, 1.40)).spin("core", (0, 1, 0), -90)
    chain(p, "f", (0.12, 0, 1), (1, 0, 0.35), (1, 0, -0.35))
    chain(p, "fl", (0.18, 0.85, 0.55), (0.55, 0.75, 0.38), (1, 0.12, -0.05))
    chain(p, "fr", (0.18, -0.85, 0.55), (0.55, -0.75, 0.38), (1, -0.12, -0.05))
    chain(p, "l", (0.20, 1, 0.0), (0.65, 0.80, 0.0), (1, 0.10, 0.05))
    chain(p, "r", (0.20, -1, 0.0), (0.65, -0.80, 0.0), (1, -0.10, 0.05))
    chain(p, "bl", (0.18, 0.72, -0.75), (0.45, 0.60, -0.75), (1, 0.10, -0.10))
    chain(p, "br", (0.18, -0.72, -0.75), (0.45, -0.60, -0.75), (1, -0.10, -0.10))
    chain(p, "b", (0.15, 0, -1), (0.55, 0, -0.85), (1, 0, 0.10))
    out["attack"] = gape(p, 48)

    p = SKELETON.pose((-0.10, 0, 1.70)).spin("core", (0, 1, 0), 6)
    chain(p, "f", (0.85, 0, -0.65), (0.15, 0, -1), (-0.85, 0, -0.35))
    chain(p, "fl", (0.65, 0.62, 0.10), (0.15, 0.40, -1), (-0.55, -0.35, -0.75))
    chain(p, "fr", (0.65, -0.62, 0.10), (0.15, -0.40, -1), (-0.55, 0.35, -0.80))
    chain(p, "l", (0.05, 0.95, -0.35), (0.0, 0.10, -1), (0.0, -0.75, -0.55))
    chain(p, "r", (0.05, -0.95, -0.35), (0.0, -0.10, -1), (0.0, 0.75, -0.55))
    chain(p, "bl", (-0.68, 0.68, 0.32), (-0.80, 0.55, 0.32), (-0.8, 0.4, 0.05))
    chain(p, "br", (-0.68, -0.68, 0.32), (-0.80, -0.55, 0.32), (-0.8, -0.4, 0.05))
    chain(p, "b", (-0.9, 0, -0.35), (-0.35, 0, -1), (0.35, 0, -0.9))
    out["shy"] = p
    return out


WINGS = {"fl": 1, "l": 1, "bl": 1, "fr": -1, "r": -1, "br": -1}
HANGS = 1.20
CLINGS = 0.39


def between(a, b, along):
    return np.asarray(a, float) * (1 - along) + np.asarray(b, float) * along


def bundled(phase, tight=0.0, shiver=0.0):
    turn = 2 * np.pi * phase
    breath = 0.10 * np.sin(turn) * (1 - tight)
    shake = shiver * np.sin(6 * turn)
    p = SKELETON.pose((0.02 * np.sin(turn), 0.05 * shake, -HANGS + 0.16 * tight)).spin("core", (0, 1, 0), 90).spin("core", (0, 0, 1), 5 * np.sin(turn) + 9 * shake)
    chain(p, "f", (-0.15, 0, -1), (-0.70 - 0.3 * tight, 0.05, -0.75), (-0.55, 0.05, 0.75))
    chain(p, "b", (0.10, 0, 1), (0.25, 0.10, 0.5), (-0.7, 0.1, -0.5))
    for name, y in WINGS.items():
        if name[0] == "b":
            chain(p, name, (-0.05, 0.42 * y, 1 - 0.3 * tight), (0.05, 0.10 * y - 0.5 * tight * y, 1), (0.05, -0.18 * y, 1))
        elif name[0] == "f":
            chain(p, name, (-0.10, (0.62 + breath) * y, -0.75), (-0.85, (0.16 + breath) * y, -0.50), (-0.35, -0.90 * y, 0.15 + 0.4 * tight))
        else:
            chain(p, name, (-0.10, (0.95 + breath) * y, 0.10), (-0.95, (0.18 + breath) * y, 0.05), (-0.30, -0.95 * y, -0.10))
    return p


def crawling(phase):
    turn = 2 * np.pi * phase
    p = SKELETON.pose((0, 0.03 * np.sin(turn), -CLINGS + 0.02 * np.cos(2 * turn))).spin("core", (1, 0, 0), 180).spin("core", (0, 0, 1), 7 * np.sin(turn))
    for name, y in WINGS.items():
        y = -y
        if len(name) == 1:
            sag = 0.12 * np.sin(turn + (0.6 if y > 0 else 2.4))
            chain(p, name, (0.05, y, -0.25 + sag), (-0.15, 0.85 * y, -0.75 - sag), (-0.30, 0.45 * y, -1))
            continue
        front = name[0] == "f"
        step = turn + (0 if front == (y > 0) else np.pi)
        swing = 0.34 * np.sin(step)
        lifted = max(0.0, np.cos(step))
        ahead = (0.72 if front else -0.72) + swing
        chain(p, name, (ahead, 0.75 * y, 0.16 - 0.45 * lifted), (ahead * 1.1, 0.62 * y, 0.30 - 0.50 * lifted), (ahead + 0.15, 0.40 * y, 0.95 - 0.5 * lifted))
    chain(p, "f", (1, 0.10 * np.sin(turn), -0.15), (1, 0.18 * np.sin(turn), -0.40), (0.75, 0.2 * np.sin(turn), -0.70))
    chain(p, "b", (-1, 0, -0.20), (-1, 0.15 * np.sin(turn - 1), -0.45), (-0.8, 0.3 * np.sin(turn - 2), -0.75))
    return p


def flying(phase):
    turn = 2 * np.pi * phase
    beat, late, last = np.sin(turn), np.sin(turn - 0.7), np.sin(turn - 1.4)
    p = SKELETON.pose((0, 0, -0.16 * beat)).spin("core", (0, 1, 0), -14 - 6 * np.cos(turn))
    for name, y in WINGS.items():
        ahead = {"f": 0.62, "b": -0.70}.get(name[0], 0.0) if len(name) == 2 else 0.0
        chain(p, name, (ahead, 0.85 * y, 0.70 * beat), (ahead * 0.8, 0.80 * y, 0.95 * late), (ahead * 0.6 - 0.25, 0.70 * y, 0.95 * last))
    chain(p, "f", (1, 0, 0.20), (1, 0, 0.0), (0.8, 0, -0.45))
    chain(p, "b", (-1, 0, -0.12 * beat), (-1, 0, -0.35 * late), (-1, 0, -0.55 * last))
    return gape(p, 14)


def bursting(phase):
    turn = 2 * np.pi * phase
    shake = np.sin(3 * turn)
    p = SKELETON.pose((0.05 * np.sin(turn), 0.03 * shake, 0.03 * np.sin(2 * turn))).spin("core", (0, 1, 0), -90 + 5 * np.sin(turn))
    chain(p, "f", (0.12, 0, 1), (0.60, 0.08 * shake, 0.80), (1, 0.1 * shake, 0.15))
    chain(p, "b", (0.12, 0, -1), (0.35, -0.08 * shake, -0.95), (0.90, 0, -0.35))
    for name, y in WINGS.items():
        up = {"f": 0.62, "b": -0.72}.get(name[0], 0.0) if len(name) == 2 else 0.0
        flutter = 0.13 * np.sin(2 * turn + y + 2 * up)
        chain(p, name, (0.12, 0.85 * y, up), (0.35 + flutter, 0.85 * y, up), (0.95, (0.30 - flutter) * y, up * 0.35))
    return gape(p, 44 + 7 * shake)


def dropping(phase):
    first, second = bundled(0.0), bursting(0.0)
    fall = smoothstep(0.0, 1.0, phase)
    p = SKELETON.pose(between(first.shift, second.shift, fall)).spin("core", (0, 1, 0), 90 - 180 * fall)
    for name, angle in CHAINS.items():
        way = np.radians(angle)
        flat = np.array((np.cos(way), np.sin(way), 0.0))
        for i in range(3):
            bone = f"{name}_{i + 1}"
            late = np.clip(fall * 1.25 - 0.10 * i, 0, 1)
            loose = flat + (0, 0, 0.45 * (i + 1) * (1 - late))
            start, stop = unit(first.aim[bone]), unit(second.aim[bone])
            p.point(bone, unit(start * (1 - late) ** 2 + loose * 2.2 * late * (1 - late) + stop * late**2))
    return gape(p, 44 * smoothstep(0.35, 0.9, phase))


def clips():
    def loop(make, keys, seconds):
        return seconds, [make(i / keys) for i in range(keys + 1)]

    return {
        "hang": loop(bundled, 12, 3.0),
        "shrink": loop(lambda phase: bundled(phase, 1.0, 1.0), 36, 1.2),
        "crawl": loop(crawling, 16, 0.8),
        "drop": loop(dropping, 16, 0.4),
        "burst": loop(bursting, 24, 0.5),
        "fly": loop(flying, 16, 0.25),
    }
