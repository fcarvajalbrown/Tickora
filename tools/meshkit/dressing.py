import math
import random

import numpy as np

import fill
import gallery
import meshkit as mk
import objects
import surface

HALF = 1.5
REACH = 0.35
CABLE_OUT = 0.3
CABLE_LOW = 1.9
CABLE_HIGH = 2.07
CABLE_RADIUS = 0.015
ALCOVE_HALF = 1.1
ALCOVE_DEPTH = 1.0
ALCOVE_BACK_HALF = 0.9
ALCOVE_BEHIND = [(-1.2, y, z) for y, z in ((-1.05, 0.02), (0.0, 0.02), (1.05, 0.02), (1.05, 1.7), (0.0, 1.7), (-1.05, 1.7))]
STROKE = 0.013
CHALK_HIGH = 0.13
CHALK_WIDE = 0.075
PLAQUE = (0.6, 0.25)

GLYPHS = {
    "0": [[(0.5, 1.0), (0.05, 0.7), (0.1, 0.2), (0.55, 0.0), (0.95, 0.35), (0.9, 0.8), (0.5, 1.0)]],
    "1": [[(0.2, 0.75), (0.55, 1.0), (0.5, 0.0)]],
    "2": [[(0.05, 0.8), (0.5, 1.0), (0.9, 0.7), (0.05, 0.0), (1.0, 0.05)]],
    "3": [[(0.1, 0.95), (0.85, 0.9), (0.4, 0.55), (0.9, 0.3), (0.05, 0.0)]],
    "4": [[(0.6, 1.0), (0.05, 0.35), (0.95, 0.4)], [(0.75, 0.7), (0.65, 0.0)]],
    "5": [[(0.9, 1.0), (0.2, 0.95), (0.15, 0.55), (0.9, 0.4), (0.7, 0.05), (0.05, 0.0)]],
    "6": [[(0.8, 1.0), (0.15, 0.5), (0.3, 0.0), (0.9, 0.15), (0.8, 0.5), (0.15, 0.4)]],
    "7": [[(0.05, 0.95), (0.95, 1.0), (0.4, 0.0)]],
    "8": [[(0.85, 0.85), (0.4, 1.0), (0.2, 0.7), (0.85, 0.25), (0.4, 0.0), (0.1, 0.25), (0.85, 0.85)]],
    "9": [[(0.85, 0.75), (0.4, 1.0), (0.1, 0.7), (0.5, 0.5), (0.85, 0.75), (0.6, 0.0)]],
    "ahead": [[(0.5, 0.0), (0.55, 1.0)], [(0.0, 0.6), (0.55, 1.0), (1.05, 0.55)]],
    "right": [[(-0.3, 0.5), (1.5, 0.52)], [(0.9, 1.0), (1.5, 0.52), (0.95, 0.05)]],
    "left": [[(1.3, 0.5), (-0.5, 0.52)], [(0.1, 1.0), (-0.5, 0.52), (0.05, 0.05)]],
}


def board(kit, rng, material, a, b, width, thick, ragged=0.03, bow=0.0):
    a, b = np.array(surface.turned(a)), np.array(surface.turned(b))
    along = objects.unit(b - a)
    lift = objects.unit(np.cross([1.0, 0.0, 0.0], along))
    out = np.cross(along, lift)
    rings = []
    for point, share, way in ((a, 1.0, -1), ((a + b) / 2, 0.0, 0), (b, 1.0, 1)):
        middle = point + out * bow * (1.0 - share)
        half = width / 2 * rng.uniform(0.82, 1.08)
        ring = []
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            slip = rng.uniform(0.0, ragged) * way
            ring.append(middle + lift * u * half + out * v * thick / 2 + along * slip)
        rings.append(ring)
    objects.loft(kit.mesh, material, rings)


def brace(kit, part):
    rng = random.Random(part["seed"])
    (y0, z0), (y1, z1) = part["ends"]
    board(kit, rng, "beam", (0.305, y0, z0), (0.305, y1, z1), part.get("width", 0.13), 0.035, part.get("ragged", 0.05), 0.012)


def planks(kit, part):
    rng = random.Random(part["seed"])
    for index, (y0, z0, y1, z1) in enumerate(part["boards"]):
        x = 0.13 + 0.012 * (index % 2)
        board(kit, rng, part["m"][index % len(part["m"])], (x, y0, z0), (x, y1, z1), rng.uniform(0.15, 0.21), 0.03, 0.09, 0.01)


def rubble(kit, part):
    rng = random.Random(part["seed"])
    for index in range(part["count"]):
        size = part["size"] * rng.uniform(0.55, 1.1) * (1.0 - 0.45 * index / part["count"])
        x = rng.uniform(0.08, max(0.1, 0.31 - size * 0.5))
        y = part.get("along", 0.0) + rng.uniform(-1.0, 1.0) * part["spread"]
        kit.stone(part["m"][index % len(part["m"])], rng, (x, y, 0.27 - 0.6 * x + size * 0.05), (size * 0.8, size * 1.1, size * rng.uniform(0.2, 0.45)))


def clipped(kit):
    for chunks in kit.mesh.parts.values():
        for chunk in chunks:
            chunk[..., 0] = np.minimum(chunk[..., 0], REACH - 0.005)


def pipe(kit, part):
    y0, y1 = part["span"]
    at, radius = (0.235, 0.29), 0.066
    sag = part.get("fall", 0.0)
    path = [(at[0], y0, at[1]), (at[0], y1, at[1] - sag)]
    kit.rod("rust", path, radius, 6)
    for y in part["joints"]:
        z = at[1] - sag * (y - y0) / (y1 - y0)
        kit.disc("iron", (at[0], y, z), (0, 1, 0), 0.105, 0.05, 6)
    if part.get("broken"):
        z = at[1] - sag
        kit.rod("rust", [(at[0], y1 - 0.02, z), (at[0] - 0.05, y1 + 0.2, z + 0.17)], 0.055, 5)


def log_pile(kit, part):
    rng = random.Random(part["seed"])
    for a, b, radius in part["logs"]:
        trunk = surface.Kit()
        surface.log(trunk, rng, a, b, radius, 6)
        lying = abs(b[1] - a[1]) > abs(b[2] - a[2])
        for material, triangles in trunk.mesh.merged().items():
            kit.mesh.add("beam" if lying and material == "timber" else material, triangles)
    for a, b in part["bark"]:
        board(kit, rng, "beam", a, b, 0.05, 0.012, 0.06, 0.03)


def coal_face(kit, part):
    rng = random.Random(part["seed"])
    columns, heights = 9, (0.0, 0.3, 0.62, 0.92, 1.2)
    grid = []
    for i in range(columns + 1):
        line = []
        for j, z in enumerate(heights):
            y = -HALF + 2 * HALF * i / columns
            edge = i in (0, columns) or j == len(heights) - 1
            depth = 0.0 if edge else rng.uniform(0.06, 0.24) * (1.0 - 0.12 * j)
            if not edge:
                y += rng.uniform(-0.1, 0.1)
                z += rng.uniform(-0.1, 0.1) if j else 0.0
            line.append((round(depth, 3), round(y, 3), round(z, 3)))
        grid.append(line)
    sheet = gallery.sheet(mk.Mesh(), grid, lambda i, j: "coal", 0, -0.4)
    kit.mesh.include(gallery.mirrored(sheet))


def barricade(kit, part):
    rng = random.Random(part["seed"])
    for index, z in enumerate((0.42, 0.62, 0.83, 1.05)):
        slope = rng.uniform(-0.05, 0.05)
        board(kit, rng, ("plank", "beam")[index % 3 == 1], (0.27, -1.38 + 0.1 * (index % 2), z + slope), (0.27, 1.36 - 0.13 * (index % 3 == 0), z - slope), 0.17, 0.035, 0.08, 0.012)
    for y in (-0.98, 1.04):
        kit.beam("timber", (0.17, y, 0.0), (0.17, y + rng.uniform(-0.05, 0.05), 1.22), 0.12, 0.1)
    stations = []
    for index in range(5):
        y = -1.45 + 2.9 * index / 4
        high = 0.2 if index in (0, 4) else rng.uniform(0.3, 0.44)
        stations.append([(-0.05, y, -0.03), (-0.05, y, high), (0.2, y, high * 0.62), (0.34, y, -0.03)])
    kit.mesh.include(gallery.mirrored(gallery.prism(mk.Mesh(), "culm", stations)))


def alcove(kit, part):
    rng = random.Random(part["seed"])
    ys = [-HALF, -ALCOVE_HALF, -0.55, 0.0, 0.55, ALCOVE_HALF, HALF]
    inner = range(1, len(ys) - 1)
    rows = gallery.WALL_ROWS
    lines = []
    for i, y in enumerate(ys):
        heights, depths = list(rows), [0.0] * len(rows)
        if i in inner:
            heights[1] = 1.0 + rng.uniform(-0.1, 0.03)
            heights[2] += rng.uniform(-0.03, 0.03)
            heights[3] = heights[2] + rng.uniform(0.04, 0.07)
            heights[4] = heights[3] + rng.uniform(0.12, 0.25)
            heights[5] = heights[4] + rng.uniform(0.05, 0.12)
            depths = [0.0] + [rng.uniform(low, high) for low, high in gallery.WALL_RELIEF[1:]]
        lines.append([(round(x, 3), y, round(z, 3)) for x, z in zip(depths, heights)])
    faces = []
    names = ("coal", "coal", "slate", part["band"], "ochre", "rock", "rock")

    def quad(material, a, b, c, d):
        faces.append((material, (a, b, c)))
        faces.append((material, (a, c, d)))

    for i in range(len(ys) - 1):
        for j in range(len(rows) - 1):
            hollow = j == 0 and 1 <= i < len(ys) - 2
            if not hollow:
                quad(names[j], lines[i][j], lines[i + 1][j], lines[i + 1][j + 1], lines[i][j + 1])
    cavity = []
    for i in inner:
        end = i in (1, len(ys) - 2)
        y = ys[i]
        back = y * ALCOVE_BACK_HALF / ALCOVE_HALF
        lip = [(0.0, y, 0.0), (-0.06, y, 0.12)] if end else [(rng.uniform(0.24, 0.33), y, -0.03), (rng.uniform(0.02, 0.12), y, rng.uniform(0.1, 0.17))]
        deep = [
            (-0.45, (y + back) / 2, rng.uniform(0.13, 0.21)),
            (-ALCOVE_DEPTH, back, rng.uniform(0.2, 0.3)),
            (-ALCOVE_DEPTH + rng.uniform(0.0, 0.08), back, rng.uniform(0.62, 0.74)),
            (-0.4, (y + back) / 2, rng.uniform(0.84, 0.92)),
        ]
        cavity.append([*lip, *deep, lines[i][1]])
    for here, there in zip(cavity, cavity[1:]):
        for j in range(len(here) - 1):
            quad(("culm", "slate", "slate", "coal", "coal", "coal")[j], here[j], there[j], there[j + 1], here[j + 1])
    for line, flip in ((cavity[0], False), (cavity[-1], True)):
        outline = [(p[0], p[2]) for p in line]
        order = list(range(len(line)))
        if fill.signed_area(outline) < 0:
            order.reverse()
        for face in fill.fill([outline[k] for k in order]):
            corners = tuple(line[order[k]] for k in face)
            faces.append(("coal", corners if flip else corners[::-1]))
    edges = {(face[k], face[(k + 1) % 3]): material for material, face in faces for k in range(3)}
    rim = fill.open_rim([face for _, face in faces])
    for face in fill.back(rim, ALCOVE_BEHIND):
        beside = [edges[edge] for edge in ((face[1], face[0]), (face[2], face[1]), (face[0], face[2])) if edge in edges]
        faces.append((beside[0] if beside else "rock", face))
    mesh = mk.Mesh()
    for material in sorted({material for material, _ in faces}):
        mesh.add(material, np.array([face for name, face in faces if name == material], dtype=float))
    kit.mesh.include(gallery.mirrored(mesh))


def cable(kit, part):
    kit.rod("cable", CABLES[part["run"]], CABLE_RADIUS, 4)


def wall_line(points):
    return [(CABLE_OUT, y, z) for y, z in points]


SIDE = HALF - CABLE_OUT
CABLES = {
    "wall": wall_line([(-1.5, CABLE_LOW), (-1.0, CABLE_LOW + 0.03), (-0.45, CABLE_LOW - 0.05), (0.0, CABLE_LOW + 0.02), (0.6, CABLE_LOW - 0.06), (1.0, CABLE_LOW + 0.03), (1.5, CABLE_LOW)]),
    "over": wall_line([(-1.5, CABLE_LOW), (-1.15, CABLE_HIGH), (0.0, CABLE_HIGH - 0.05), (1.15, CABLE_HIGH), (1.5, CABLE_LOW)]),
    "inside": [(-1.5, SIDE, CABLE_LOW), (-1.28, SIDE + 0.08, CABLE_LOW + 0.03), (-SIDE, HALF, CABLE_LOW)],
    "outside": [(-1.5, SIDE, CABLE_LOW), (-1.15, SIDE, CABLE_HIGH), (0.2, SIDE, CABLE_HIGH - 0.03), (SIDE, SIDE, CABLE_HIGH), (SIDE, 0.2, CABLE_HIGH - 0.03), (SIDE, -1.15, CABLE_HIGH), (SIDE, -1.5, CABLE_LOW)],
    "lamp": [(CABLE_OUT, 0.0, CABLE_LOW + 0.02), (0.42, 0.0, 2.1), (0.9, 0.02, 2.13), (HALF - 0.1, 0.0, 2.11)],
    "source": [(0.1, 0.25, 0.7), (0.35, 0.55, 1.35), (0.9, 1.0, 1.86), (1.5, SIDE, CABLE_LOW)],
}


def strung(nails, y):
    for (y0, z0), (y1, z1) in zip(nails, nails[1:]):
        if y <= y1:
            share = (y - y0) / (y1 - y0)
            return z0 + (z1 - z0) * share - 0.16 * (y1 - y0) * 4.0 * share * (1.0 - share)
    return nails[-1][1]


def sack(kit, rng, nails, length, columns, rows, torn):
    left, right = nails[0][0], nails[-1][0]
    shares = [(k + (rng.uniform(-0.3, 0.3) if 0 < k < columns else 0.0)) / columns for k in range(columns + 1)]
    for y, _ in nails[1:-1]:
        held = (y - left) / (right - left)
        shares[min(range(1, columns), key=lambda k: abs(shares[k] - held))] = held
    folds = [rng.uniform(0.55, 1.0) * (1 if k % 2 else -1) for k in range(columns + 1)]
    lean = rng.uniform(-0.05, 0.05)
    hem = [rng.uniform(-0.07, 0.07) for _ in shares]
    front = []
    for k, share in enumerate(shares):
        line = []
        top = strung(nails, left + (right - left) * share)
        for j in range(rows + 1):
            down = j / rows
            gather = 1.0 - 0.14 * math.sin(math.pi * down) - 0.05 * down
            y = left + (right - left) * (0.5 + (share - 0.5) * gather) + lean * down
            depth = 0.3 + 0.032 * folds[k] * (0.3 + 0.7 * down) + rng.uniform(-0.006, 0.006)
            if abs(y) > 0.17:
                depth -= 0.05 * (0.4 + math.sin(math.pi * down)) * (1.0 - folds[k])
            line.append((min(depth, REACH - 0.012), y, top - length * down + hem[k] * down * down))
        front.append(line)
    faces = []
    for k in range(columns):
        for j in range(rows):
            a, b, c, d = (k, j), (k + 1, j), (k + 1, j + 1), (k, j + 1)
            halves = [(a, b, d), (b, c, d)] if (k + j) % 2 else [(a, b, c), (a, c, d)]
            faces += [half for half in halves if not ((k, "left") in torn and j == rows - 1 and c in half)]
    edges = {(face[i], face[(i + 1) % 3]) for face in faces for i in range(3)}
    rim = {corner for edge in edges if edge[::-1] not in edges for corner in edge}

    def at(corner, behind):
        x, y, z = front[corner[0]][corner[1]]
        return surface.turned((x - (0.012 if behind and corner not in rim else 0.0), y, z))

    sheet = [[at(corner, False) for corner in face] for face in faces]
    sheet += [[at(corner, True) for corner in face[::-1]] for face in faces]
    kit.mesh.add("sacking", surface.oriented(np.array(sheet)))
    for _ in range(max(2, columns // 3)):
        k = rng.randrange(columns)
        x, y, z = front[k][rows]
        end = (x + rng.uniform(-0.01, 0.01), y + rng.uniform(-0.02, 0.02), z - rng.uniform(0.05, 0.13))
        kit.rod("sacking", [(x - 0.004, y, z + 0.02), end], 0.003, 3)


def sacking(kit, part):
    rng = random.Random(part["seed"])
    for cloth in part["cloths"]:
        sack(kit, rng, cloth["nails"], cloth["length"], cloth["columns"], cloth["rows"], {(k, "left") for k in cloth["torn"]})
    kit.rod("timber", [(0.27, -0.88, 1.9), (0.27, 0.88, 1.91)], 0.022, 4)


def puddle(kit, part):
    rng = random.Random(part["seed"])
    for material, x, y, long, wide, top in part["pools"]:
        count = 11
        turn = rng.uniform(0.0, math.pi)
        rim = []
        for k in range(count):
            angle = 2.0 * math.pi * k / count
            reach = rng.uniform(0.72, 1.0)
            u, v = long * reach * math.cos(angle), wide * reach * math.sin(angle)
            rim.append((x + u * math.cos(turn) - v * math.sin(turn), y + u * math.sin(turn) + v * math.cos(turn), top - 0.004))
        triangles = fill.cap(rim, [(x, y, top)]) + fill.back(rim[::-1], fill.behind(rim, 2, -0.05, 2))
        kit.mesh.add(material, np.array(triangles))


def glyph(kit, part):
    rng = random.Random(part["name_of"])
    for line in GLYPHS[part["name_of"]]:
        points = [((0.5 - u) * CHALK_WIDE + rng.uniform(-0.003, 0.003), (v - 0.5) * CHALK_HIGH + rng.uniform(-0.003, 0.003)) for u, v in line]
        rings = []
        for index, (y, z) in enumerate(points):
            before, after = points[max(index - 1, 0)], points[min(index + 1, len(points) - 1)]
            along = objects.unit((after[0] - before[0], after[1] - before[1]))
            half = STROKE / 2 * rng.uniform(0.8, 1.25)
            side = (-along[1] * half, along[0] * half)
            rings.append([surface.turned(p) for p in ((0.01, y + side[0], z + side[1]), (0.01, y - side[0], z - side[1]), (-0.012, y, z))])
        objects.loft(kit.mesh, "chalk", rings)


def plaque(kit, part):
    wide, high = PLAQUE
    kit.span("plaque", (-0.02, 0.0), (-wide / 2, wide / 2), (-high / 2, high / 2))


def shovel(kit, part):
    foot, head = np.array((0.3, -0.12, 0.3)), np.array((0.16, 0.2, 1.38))
    kit.rod("timber", [tuple(foot), tuple(head)], 0.018, 5)
    kit.rod("timber", [(0.16, 0.13, 1.37), (0.16, 0.27, 1.39)], 0.016, 4)
    blade = [(-0.11, 0.0), (0.11, 0.0), (0.12, 0.2), (0.0, 0.3), (-0.12, 0.2)]
    along = objects.unit(foot - head)
    side = objects.unit(np.cross(along, (1.0, 0.0, 0.0)))
    out = np.cross(side, along)
    rings = [[surface.turned(foot + side * u + along * v + out * lift) for u, v in blade] for lift in (-0.008, 0.008)]
    objects.loft(kit.mesh, "rust", rings)


def cart_wreck(kit, part):
    rng = random.Random(part["seed"])
    long, wide, low, high = 0.75, 0.40, 0.27, 0.80
    body = surface.Kit()
    body.span("grey_boards", (-long + 0.02, long - 0.02), (-wide + 0.02, wide - 0.02), (low, low + 0.04))
    for index, z in enumerate((0.36, 0.535, 0.71)):
        board(body, rng, "grey_boards", (long - 0.04, -wide + 0.02, z), (long - 0.04, wide - 0.02, z), 0.17, 0.035, 0.0)
        sides = [(-long, -long + 1.5)] if index < 2 else [(-long, -long + 0.62)]
        for x0, x1 in sides:
            surface.splintered(body, rng, (x0, -wide + 0.02, z), (x1, -wide + 0.02, z), 0.035, 0.17, "grey_boards")
    surface.splintered(body, rng, (-long, wide - 0.02, 0.36), (long - 0.05, wide - 0.02, 0.36), 0.035, 0.17, "grey_boards")
    surface.splintered(body, rng, (0.12, wide - 0.02, 0.535), (long - 0.02, wide - 0.02, 0.535), 0.035, 0.17, "grey_boards")
    for x, e, top in ((long - 0.08, -wide, high + 0.02), (-long + 0.08, -wide, high - 0.08), (long - 0.08, wide, high), (-long + 0.08, wide, 0.5)):
        body.span("timber", (x - 0.06, x + 0.06), (e - 0.018, e + 0.018), (low - 0.03, top))
    for e in (-0.2, 0.2):
        body.span("timber", (-long + 0.05, long - 0.05), (e - 0.045, e + 0.045), (low - 0.06, low))
    body.rod("iron", [(0.4, -0.34, 0.215), (0.4, 0.34, 0.215)], 0.025, 5)
    for e in (-0.3, 0.3):
        surface.wheel(body, (0.4, e, 0.215), 0.105)
    tilt = mk.rotation_x(math.radians(-7)) @ mk.rotation_y(math.radians(-13))
    kit.mesh.include(body.mesh, tilt, (0.0, 0.0, -0.03))
    kit.disc("rust", (-1.0, 0.5, 0.11), (0.25, 1.0, 0.45), 0.105, 0.05, 9)
    kit.disc("rust", (-0.55, -0.72, 0.035), (0.1, 0.12, 1.0), 0.105, 0.05, 9)
    kit.rod("iron", [(-0.98, 0.48, 0.1), (-0.62, 0.78, 0.04)], 0.025, 5)
    surface.splintered(kit, rng, (-0.7, 0.62, 0.05), (0.45, 0.98, 0.03), 0.17, 0.035, "grey_boards")
    surface.splintered(kit, rng, (-0.95, -0.1, 0.03), (-1.25, 0.95, 0.07), 0.16, 0.035, "grey_boards")
    for x, e, size in ((-0.86, 0.12, 0.3), (-0.72, -0.2, 0.36), (-1.05, -0.22, 0.24), (-0.6, 0.18, 0.28), (-0.35, 0.1, 0.33), (-1.18, 0.15, 0.17), (-0.95, -0.55, 0.18)):
        kit.stone(rng.choice(("coal", "coal", "slate")), rng, (x, e, size * (0.62 if x > -0.5 else 0.3)), (size, size * 0.8, size * 0.7))


BUILDERS = {builder.__name__: builder for builder in (brace, planks, rubble, pipe, log_pile, coal_face, barricade, alcove, cable, sacking, puddle, glyph, plaque, shovel, cart_wreck)}


def build(part):
    kit = surface.Kit()
    BUILDERS[part["name"]](kit, part)
    if part.get("clip"):
        clipped(kit)
    return surface.rounded(kit.mesh)
