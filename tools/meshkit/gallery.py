import math
import random

import numpy as np

import meshkit as mk
from fill import back, behind, cap, open_rim

HALF = 1.5
WALL_COLUMNS = 8
WALL_ROWS = (0.0, 0.62, 1.24, 1.3, 1.55, 1.63, 2.04, 2.5)
WALL_EDGE = (0.0,) * len(WALL_ROWS)
WALL_RELIEF = ((0.0, 0.0), (0.0, 0.09), (0.0, 0.05), (0.07, 0.1), (0.04, 0.09), (0.0, 0.03), (0.0, 0.1), (0.0, 0.0))
BAND_ROWS = (2, 3, 4)
VAULT_LEFT = -2.3
VAULT_RIGHT = 1.45
VAULT_SPRING = 1.3
VAULT_CROWN = 2.35
VAULT_SEGMENTS = 8
VAULT_END_CLEAR = 2.17
STAIR_FALL = 5.0 / 9.0


def sheet(mesh, grid, material_of, axis, level, hidden=None):
    columns, rows = len(grid) - 1, len(grid[0]) - 1
    used = {}
    faces_of = []
    edges = {}
    for i in range(columns):
        for j in range(rows):
            quad = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
            faces = [(quad[0], quad[1], quad[2]), (quad[0], quad[2], quad[3])]
            if (i + j) % 2:
                faces = [(quad[0], quad[1], quad[3]), (quad[1], quad[2], quad[3])]
            chosen = material_of(i, j)
            for index, face in enumerate(faces):
                material = chosen[index] if isinstance(chosen, tuple) else chosen
                used.setdefault(material, []).append([grid[a][b] for a, b in face])
                faces_of.append(face)
                for k in range(3):
                    a, b = (grid[i][j] for i, j in (face[k], face[(k + 1) % 3]))
                    edges[(b, a)] = material
    rim = [grid[a][b] for a, b in open_rim(faces_of)]
    common = max(sorted(used), key=lambda name: len(used[name]))
    for face in back(rim, behind(rim, axis, level, hidden)):
        beside = [edges[edge] for edge in zip(face, (face[1], face[2], face[0])) if edge in edges]
        used[beside[0] if beside else common].append(list(face))
    for material, triangles in used.items():
        mesh.add(material, np.array(triangles, dtype=float))
    return mesh


def prism(mesh, material, stations):
    count = len(stations[0])
    triangles = []
    for near, far in zip(stations, stations[1:]):
        for k in range(count):
            m = (k + 1) % count
            triangles += [(near[k], near[m], far[m]), (near[k], far[m], far[k])]
    first, last = stations[0], stations[-1]
    if count > 4:
        triangles += cap(last) + cap(first[::-1])
    else:
        for k in range(1, count - 1):
            triangles.append((first[0], first[k + 1], first[k]))
            triangles.append((last[0], last[k], last[k + 1]))
    return mesh.add(material, np.array(triangles, dtype=float))


def lump(mesh, material, rng, at, size):
    corners = np.array([[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]], dtype=float)
    corners *= np.array([rng.uniform(0.5, 1.0) * size for _ in range(3)])
    corners = corners @ mk.rotation_z(rng.uniform(0, 2 * math.pi)).T + np.array(at)
    triangles = np.array([[corners[i] for i in face] for face in ((0, 1, 2), (0, 3, 1), (0, 2, 3), (1, 3, 2))])
    return mesh.add(material, mk.orient_away(triangles, np.tile(corners.mean(axis=0), (4, 1))))


def band_thickness(rng, columns, pinches):
    centres = [rng.uniform(1.5, columns - 1.5) for _ in range(pinches)]
    thickness = []
    for i in range(columns + 1):
        closeness = max((math.exp(-((i - centre) / 1.8) ** 2) for centre in centres), default=0.0)
        thickness.append(1.0 - 0.66 * closeness)
    return thickness


def eased(values, passes=2):
    for _ in range(passes):
        inner = [(before + 2 * here + after) / 4 for before, here, after in zip(values, values[1:], values[2:])]
        values = [values[0], *inner, values[-1]]
    return values


def wall(p):
    rng = random.Random(int(p["seed"]))
    columns = WALL_COLUMNS
    thickness = band_thickness(rng, columns, int(p.get("thin", 1)))
    band = "olive" if p.get("olive") else "pale"
    lines = []
    ledges = []
    for i in range(columns + 1):
        edge = i in (0, columns)
        y = -HALF + 2 * HALF * i / columns
        heights = list(WALL_ROWS)
        depths = list(WALL_EDGE)
        if not edge:
            y += rng.uniform(-0.11, 0.11)
            depths = [rng.uniform(low, high) for low, high in WALL_RELIEF]
            heights[1] += rng.uniform(-0.25, 0.25)
            heights[2] += rng.uniform(-0.05, 0.04)
            heights[3] = heights[2] + rng.uniform(0.04, 0.07)
            heights[4] = heights[3] + (WALL_ROWS[4] - WALL_ROWS[3]) * thickness[i] + rng.uniform(-0.015, 0.02)
            depths[3] = 0.03 + (depths[3] - 0.03) * thickness[i]
            depths[4] = 0.02 + (depths[4] - 0.02) * thickness[i]
            ledges.append(rng.uniform(0.05, 0.12))
            heights[6] += rng.uniform(-0.15, 0.15)
        lines.append((y, depths, heights))
    for row in BAND_ROWS:
        for part in (1, 2):
            for line, value in zip(lines, eased([line[part][row] for line in lines])):
                line[part][row] = value
    for (_, _, heights), ledge in zip(lines[1:-1], ledges):
        heights[5] = heights[4] + ledge
    grid = [[(round(x, 3), round(y, 3), round(z, 3)) for x, z in zip(depths, heights)] for y, depths, heights in lines]

    kept = range(len(WALL_ROWS))
    if p.get("far"):
        kept = (0, 2, 3, 4, 5, 7)
        grid = grid[::2]
    grid = [[line[j] for j in kept] for line in grid]

    def material(i, j):
        return ("coal", "coal", "slate", band, "ochre", "rock", "rock")[kept[j]]

    return sheet(mk.Mesh(), grid, material, 0, -0.5, None if p.get("far") else 6)


def roof(p):
    rng = random.Random(int(p["seed"]))
    across = [-1.5, -1.05, -1.0, -0.45, -0.39, 0.35, 0.41, 0.95, 1.01, 1.5]
    along = [-1.5, -0.5, 0.55, 1.5]
    levels = [0.0, 0.01, 0.07, 0.065, 0.02, 0.025, 0.06, 0.055, 0.01, 0.0]
    rng.shuffle(levels)
    sag = p.get("sag", False)
    grid = []
    for i, y in enumerate(across):
        line = []
        for j, x in enumerate(along):
            inner = 0 < i < len(across) - 1 and 0 < j < len(along) - 1
            depth = min(max(levels[i] + rng.uniform(-0.015, 0.015), 0.0), 0.07) if inner else 0.0
            if sag and inner and y > 0.8:
                depth = rng.uniform(0.17, 0.24) if j > 1 else rng.uniform(0.08, 0.12)
            shift = rng.uniform(-0.2, 0.2) if 0 < j < len(along) - 1 else 0.0
            line.append((round(x + shift, 3), round(y, 3), round(-depth, 3)))
        grid.append(line)
    if p.get("far"):
        grid = [[line[0], line[2], line[3]] for line in grid]

    def material(i, j):
        if i in (1, 3, 5, 7):
            return "coal"
        return "slate" if (i + j + int(p["seed"])) % 5 == 0 else "rock"

    return sheet(mk.Mesh(), grid, material, 2, 0.4)


def floor(p):
    rng = random.Random(int(p["seed"]))
    if p.get("far"):
        corners = [[(-1.5, -1.5, 0.0), (-1.5, 1.5, 0.0)], [(1.5, -1.5, 0.0), (1.5, 1.5, 0.0)]]
        return sheet(mk.Mesh(), corners, lambda i, j: "gravel", 2, -0.2)
    left = float(p.get("left", -HALF))
    across = [left, -1.5, -0.5, 0.5, 1.5] if left < -HALF else [-1.5, -0.5, 0.5, 1.5]
    along = [-1.5, -0.5, 0.5, 1.5]
    grid = []
    for i, x in enumerate(along):
        line = []
        for j, y in enumerate(across):
            inner = 0 < i < len(along) - 1 and 0 < j < len(across) - 1
            line.append((x, round(y + (rng.uniform(-0.2, 0.2) if inner else 0.0), 3), round(rng.uniform(0.0, 0.018), 3) if inner else 0.0))
        grid.append(line)

    def material(i, j):
        return "coal" if left < -HALF and j == 0 else "gravel"

    mesh = sheet(mk.Mesh(), grid, material, 2, -0.2)
    for _ in range(int(p.get("pebbles", 3))):
        side = rng.choice((-1.0, 1.0))
        lump(mesh, rng.choice(("rock", "gravel", "gravel")), rng, (rng.uniform(-1.3, 1.3), side * rng.uniform(0.7, 1.1), 0.008), rng.uniform(0.02, 0.045))
    return mesh


def bank(p):
    rng = random.Random(int(p["seed"]))
    stations = []
    for index in range(4):
        y = -HALF + index * 1.0
        high, middle, toe = 0.22, 0.11, 0.3
        if 0 < index < 3:
            y += rng.uniform(-0.25, 0.25)
            high = rng.uniform(0.16, 0.3)
            middle = high * rng.uniform(0.3, 0.75)
            toe = rng.uniform(0.24, 0.36)
        stations.append([(-0.08, y, -0.03), (-0.08, y, high), (toe * 0.5, y, middle), (toe, y, -0.03)])
    if p.get("far"):
        return prism(mk.Mesh(), "culm", [stations[0], stations[2], stations[3]])
    mesh = prism(mk.Mesh(), "culm", stations)
    for _ in range(3):
        lump(mesh, rng.choice(("culm", "culm", "slate")), rng, (rng.uniform(0.06, 0.3), rng.uniform(-1.35, 1.35), rng.uniform(0.02, 0.09)), rng.uniform(0.04, 0.08))
    return mesh


def frame(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    underside = rng.uniform(1.976, 1.98)
    far = p.get("far", False)
    for side in (-1.0, 1.0):
        foot = side * rng.uniform(1.36, 1.38)
        head = side * rng.uniform(1.34, 1.37)
        lean = rng.uniform(-0.03, 0.03)
        path = [(0.0, foot, -0.03), (rng.uniform(-0.02, 0.02), (foot + head) / 2 + rng.uniform(-0.015, 0.015), underside * rng.uniform(0.4, 0.6)), (lean, head, underside + 0.02)]
        radii = [rng.uniform(0.11, 0.12), rng.uniform(0.1, 0.12), rng.uniform(0.1, 0.11)]
        if far:
            mesh.tube("timber", [path[0], path[2]], [radii[0] * 1.1, radii[2] * 1.1], 3)
        else:
            mesh.tube("timber", path, radii, 5)
    stations = []
    for index, y in enumerate((-1.52, -0.5 + rng.uniform(-0.2, 0.2), 0.55 + rng.uniform(-0.2, 0.2), 1.52)):
        low = underside + (rng.uniform(0.0, 0.004) if index in (1, 2) else 0.0)
        high = low + 0.18 + rng.uniform(-0.012, 0.012)
        near, far = -0.1 + rng.uniform(-0.012, 0.012), 0.1 + rng.uniform(-0.012, 0.012)
        stations.append([(near, y, low), (near, y, high), (far, y, high), (far, y, low)])
    return prism(mesh, "beam", [stations[0], stations[-1]] if far else stations)


def rail(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    length = float(p.get("length", 3.0))
    centre = -HALF + length / 2
    for y in (-0.3, 0.3):
        mesh.box("rust", (length, 0.05, 0.06), (centre, y, 0.06))
        mesh.box("steel", (length, 0.042, 0.018), (centre, y, 0.096))
    x = -HALF + 0.3
    while x < -HALF + length:
        sleeper = mk.Mesh().box("slate", (rng.uniform(0.15, 0.21), rng.uniform(0.92, 1.1), 0.07))
        mesh.include(sleeper, mk.rotation_z(math.radians(rng.uniform(-5, 5))), (x + rng.uniform(-0.07, 0.07), rng.uniform(-0.04, 0.04), 0.012))
        x += 0.6
    return mesh


def swerve(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    aside = float(p["aside"])

    def middle(x):
        part = (x + HALF) / (2 * HALF)
        return aside * (1.0 - part * part * (3.0 - 2.0 * part))

    alongs = [-HALF + 2 * HALF * k / 6 for k in range(7)]
    for side in (-0.3, 0.3):
        for material, width, low, high in (("rust", 0.025, 0.03, 0.09), ("steel", 0.021, 0.087, 0.105)):
            stations = [[(x, middle(x) + side + y, z) for y, z in ((width, low), (width, high), (-width, high), (-width, low))] for x in alongs]
            prism(mesh, material, stations)
    for k in range(5):
        x = -HALF + 0.3 + 0.6 * k
        lean = math.atan2(middle(x + 0.05) - middle(x - 0.05), 0.1)
        sleeper = mk.Mesh().box("slate", (rng.uniform(0.15, 0.21), rng.uniform(0.92, 1.1), 0.07))
        mesh.include(sleeper, mk.rotation_z(lean), (x, middle(x), 0.012))
    return mesh


def curve(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    centre = np.array([-HALF, HALF, 0.0])
    angles = [math.radians(-90.0 + 90.0 * k / 6) for k in range(7)]

    def point(angle, radius, z):
        return centre + np.array([radius * math.cos(angle), radius * math.sin(angle), z])

    for radius in (1.2, 1.8):
        for material, width, low, high in (("rust", 0.025, 0.03, 0.09), ("steel", 0.021, 0.087, 0.105)):
            stations = [[point(a, radius - width, low), point(a, radius - width, high), point(a, radius + width, high), point(a, radius + width, low)] for a in angles]
            prism(mesh, material, stations)
    for k in range(4):
        angle = math.radians(-90.0 + 90.0 * (k + 0.5) / 4 + rng.uniform(-3, 3))
        sleeper = mk.Mesh().box("slate", (rng.uniform(1.0, 1.12), rng.uniform(0.15, 0.2), 0.07))
        mesh.include(sleeper, mk.rotation_z(angle), point(angle, 1.5, 0.012))
    return mesh


def lamp(p):
    mesh = mk.Mesh()
    mesh.frustum("rust", 0.11, 0.16, 0.11, -0.11, 8)
    return mesh


def lamp_glass(p):
    path = [(0.0, 0.0, z) for z in (-0.249, -0.232, -0.2, -0.11)]
    return mk.Mesh().tube("glass", path, [0.035, 0.066, 0.082, 0.07], 8)


def step(p):
    return mk.Mesh().box("rock", (0.06, 3.0, 0.32), (0.0, 0.0, 0.15))


def vault_profile(grow=0.0):
    centre = (VAULT_LEFT + VAULT_RIGHT) / 2
    half = (VAULT_RIGHT - VAULT_LEFT) / 2 + grow
    rise = VAULT_CROWN - VAULT_SPRING + grow
    curve_points = []
    for k in range(VAULT_SEGMENTS + 1):
        angle = math.pi * (1.0 - k / VAULT_SEGMENTS)
        curve_points.append((centre + half * math.cos(angle), VAULT_SPRING + rise * math.sin(angle)))
    return [(centre - half, -0.05)] + curve_points + [(centre + half, -0.05)]


def vault_shell(p):
    ring = vault_profile() + vault_profile(0.3)[::-1]
    return mk.Mesh().extrude("brick", ring, 3.0, "x", (-HALF, 0.0, 0.0))


def vault_end(p):
    near, far = -1.5, VAULT_RIGHT
    ring = vault_profile()[1:-1]
    crossings = [y + (VAULT_END_CLEAR - z) / (above - z) * (beyond - y) for (y, z), (beyond, above) in zip(ring, ring[1:]) if (z - VAULT_END_CLEAR) * (above - VAULT_END_CLEAR) < 0]
    corners = sorted([near, *crossings, *(y for y, z in ring if y > near and z < VAULT_END_CLEAR)])
    heights = np.interp(corners, [y for y, _ in ring], [z for _, z in ring])
    opening = [(near, -0.05)] + [(y, min(z, VAULT_END_CLEAR)) for y, z in zip(corners, heights)] + [(far, -0.05)]
    profile = [(-2.65, -0.05)] + opening + [(1.8, -0.05), (1.8, 2.7), (-2.65, 2.7)]
    return mk.Mesh().extrude("brick", profile, 0.06, "x")


def vault_lintel(p):
    rise = 2 * HALF * STAIR_FALL
    arc = [(y, z + rise) for y, z in vault_profile()[2:-2]]
    top = VAULT_CROWN + rise + 0.6
    profile = [*arc, (arc[-1][0], top), (arc[0][0], top)]
    return mk.Mesh().extrude("brick", profile, 0.2, "x", (-HALF - 0.002, 0.0, 0.0))


def vault_fittings(p):
    mesh = mk.Mesh()
    mesh.tube("yellow", [(-1.5, -1.5, 1.0), (1.5, -1.5, 1.0)], [0.03, 0.03], 6)
    for x in (-0.75, 0.75):
        mesh.tube("yellow", [(x, -1.5, -0.03), (x, -1.5, 1.0)], [0.028, 0.028], 6)
    for height, sag in ((1.17, 0.07), (1.34, 0.045)):
        path = [(-1.5 + 0.75 * k, -2.265, height - sag * math.sin(math.pi * k / 4)) for k in range(5)]
        mesh.tube("iron", path, [0.022] * 5, 4)
    return mesh


KINDS = {
    "wall": wall,
    "roof": roof,
    "floor": floor,
    "bank": bank,
    "frame": frame,
    "rail": rail,
    "curve": curve,
    "swerve": swerve,
    "lamp": lamp,
    "lamp_glass": lamp_glass,
    "step": step,
    "vault_shell": vault_shell,
    "vault_end": vault_end,
    "vault_lintel": vault_lintel,
    "vault_fittings": vault_fittings,
}


def mirrored(mesh):
    flipped = mk.Mesh()
    for material, triangles in mesh.merged().items():
        flipped.add(material, triangles[:, ::-1] * np.array([1.0, -1.0, 1.0]))
    return flipped


def build(p):
    return mirrored(KINDS[p["kind"]](p))
