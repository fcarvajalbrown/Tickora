import math
import random

import numpy as np

import fill
import meshkit as mk
import objects

PALETTE = {name: (255, 255, 255) for name in ("cutting_brick", "pale_boards", "grey_boards", "desk", "earth", "step", "brick_moss_high", "brick_moss_low", "cutwood", "beam", "lettered", "facade", "lamp_board", "ledger", "ember", "pane")}

DROP = 5.0
RUN = 9.0
FLIGHT = 3.0
TREAD = 0.3
SLOPE = DROP / RUN
PITCH = math.atan2(DROP, RUN)

FACADE = {"width": 4.5, "height": 6.5, "arch_centre": 2.575, "arch_half": 1.875, "floor": 0.367, "spring": 1.1, "rise": 1.6, "ring": 0.16, "post": 0.26, "sign": (3.56, 5.0), "title": (5.0, 5.42), "sill": (3.32, 3.56)}
LETTERED = {"width": 10.2, "height": 5.1}
BOARD = {"width": 3.6, "height": 1.6, "rows": 3, "columns": 8, "first_hook": 0.33, "column_step": 0.42, "top_hook": 1.38, "row_step": 0.5}
EMPTY_HOOKS = {(0, 5), (1, 1), (1, 6), (2, 0), (2, 3), (2, 7)}
LEDGER = {"width": 0.56, "depth": 0.38}

WALL_TILE = 3.0
MOSS = {"top": 1.1, "floors": {"brick_moss_high": 3.7, "brick_moss_low": 3.7 - FLIGHT * SLOPE}}

SHED = {"half": 4.5, "eave": 3.2, "ridge": 4.75}


def arch_points(half, rise, spring, centre, floor, steps=12):
    points = [(centre - half, floor)]
    for index in range(steps + 1):
        angle = math.pi - math.pi * index / steps
        points.append((centre + half * math.cos(angle), spring + rise * math.sin(angle)))
    return [*points, (centre + half, floor)]


def hooks():
    return [(row, column, BOARD["first_hook"] + column * BOARD["column_step"], BOARD["top_hook"] - row * BOARD["row_step"]) for row in range(BOARD["rows"]) for column in range(BOARD["columns"])]


class Kit:
    def __init__(self):
        self.mesh = mk.Mesh()

    def span(self, material, x, e, z):
        size = (x[1] - x[0], e[1] - e[0], z[1] - z[0])
        self.mesh.box(material, size, (sum(x) / 2, -sum(e) / 2, sum(z) / 2))

    def beam(self, material, a, b, width, depth, lengthen=0.0):
        a, b = np.array(turned(a)), np.array(turned(b))
        along = objects.unit(b - a)
        a, b = a - along * lengthen, b + along * lengthen
        helper = np.array([0.0, 0.0, 1.0]) if abs(along[2]) < 0.95 else np.array([1.0, 0.0, 0.0])
        side = objects.unit(np.cross(along, helper))
        lift = np.cross(side, along)
        ring = [(-width / 2, -depth / 2), (width / 2, -depth / 2), (width / 2, depth / 2), (-width / 2, depth / 2)]
        objects.loft(self.mesh, material, [[end + side * u + lift * v for u, v in ring] for end in (a, b)])

    def rod(self, material, path, radius, sections=6):
        self.mesh.tube(material, [turned(point) for point in path], [radius] * len(path), sections)

    def lathe(self, material, base, axis, profile, sides):
        objects.lathe(self.mesh, material, turned(base), turned(axis), profile, sides)

    def disc(self, material, centre, axis, radius, thickness, sides):
        objects.disc(self.mesh, material, turned(centre), turned(axis), radius, thickness, sides)

    def ring(self, material, centre, axis, radius, thickness, sides, section=4):
        objects.torus(self.mesh, material, turned(centre), turned(axis), radius, thickness, sides, section)

    def slice(self, material, outline, x, inner=()):
        profile, inside = ([(-e, z) for e, z in points] for points in (outline, inner))
        self.mesh.extrude(material, profile, x[1] - x[0], "x", (x[0], 0.0, 0.0), inside)

    def across(self, material, outline, e):
        self.mesh.extrude(material, outline, e[1] - e[0], "y", (0.0, -e[0], 0.0))

    def stone(self, material, rng, centre, size):
        low = np.array([-0.5, -0.5, -0.5])
        corners = []
        for index in range(8):
            corner = low + np.array([index >> 2 & 1, index >> 1 & 1, index & 1], dtype=float)
            corners.append(corner * [rng.uniform(0.62, 1.0) * s for s in size])
        turn = mk.rotation_z(rng.uniform(0, math.pi)) @ mk.rotation_x(rng.uniform(-0.5, 0.5))
        corners = np.array(corners) @ turn.T + np.array(turned(centre))
        order = ((0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3))
        triangles = [t for a, b, c, d in order for t in ((corners[a], corners[b], corners[c]), (corners[a], corners[c], corners[d]))]
        self.mesh.add(material, mk.orient_away(np.array(triangles), np.tile(corners.mean(axis=0), (len(triangles), 1))))


def turned(point):
    return (float(point[0]), -float(point[1]), float(point[2]))


def rounded(mesh):
    out = mk.Mesh()
    for material, triangles in mesh.merged().items():
        out.add(material, np.round(triangles, 4) + 0.0)
    return out


def recoloured(mesh, start, end, axis, least):
    out = mk.Mesh()
    for material, triangles in mesh.merged().items():
        facing = np.abs(mk.face_normals(triangles) @ np.asarray(axis, dtype=float)) > least
        changed = facing & (material == start)
        out.add(material, triangles[~changed]).add(end, triangles[changed])
    return out


def oriented(triangles):
    centre = triangles.reshape(-1, 3).mean(axis=0)
    a, b, c = (triangles[:, index] - centre for index in range(3))
    return triangles[:, ::-1] if float(np.sum(a * np.cross(b, c))) < 0 else triangles


def tilted(kit, build):
    level = Kit()
    build(level)
    kit.mesh.include(level.mesh, mk.rotation_y(PITCH))


def shell(kit, material, levels, thickness, steps):
    rows = []
    for z, radius, half_angle in levels:
        angles = [-half_angle + 2.0 * half_angle * index / steps for index in range(steps + 1)]
        rows.append([[turned((r * math.cos(a), r * math.sin(a), z)) for r in (radius, radius - thickness)] for a in angles])
    quads = []
    for low, high in zip(rows, rows[1:]):
        for here, there, up_there, up_here in zip(low, low[1:], high[1:], high):
            quads += [(here[0], there[0], up_there[0], up_here[0]), (there[1], here[1], up_here[1], up_there[1])]
        quads += [(low[0][1], low[0][0], high[0][0], high[0][1]), (low[-1][0], low[-1][1], high[-1][1], high[-1][0])]
    for here, there in zip(rows[0], rows[0][1:]):
        quads.append((here[1], there[1], there[0], here[0]))
    for here, there in zip(rows[-1], rows[-1][1:]):
        quads.append((here[0], there[0], there[1], here[1]))
    kit.mesh.add(material, oriented(np.array([t for a, b, c, d in quads for t in ((a, b, c), (a, c, d))])))


def mound(kit, material, rng, centre, radius, height, sides):
    rims = []
    for scale, z in ((1.0, 0.0), (0.62, 0.7)):
        rims.append([(centre[0] + radius * scale * rng.uniform(0.85, 1.1) * math.cos(2 * math.pi * k / sides), centre[1] + radius * scale * rng.uniform(0.85, 1.1) * math.sin(2 * math.pi * k / sides), centre[2] + height * z * (rng.uniform(0.7, 1.2) if z else 1.0)) for k in range(sides)])
    outer, inner = ([turned(point) for point in rim] for rim in rims)
    top = turned((centre[0], centre[1], centre[2] + height))
    triangles = []
    for k in range(sides):
        j = (k + 1) % sides
        triangles += [(outer[k], outer[j], inner[j]), (outer[k], inner[j], inner[k])]
    triangles += fill.cap(inner, [top]) + fill.cap(outer[::-1])
    kit.mesh.add(material, oriented(np.array(triangles)))


def room_shell(kit, part):
    south, north, east, high = -1.2, 6.3, 6.2, 2.7
    pale, grey = "pale_boards", "grey_boards"
    window_x, window_e, window_z = (0.9, 2.1), (3.6, 4.8), (1.05, 1.95)
    for x, opening in (((south - 0.08, south), window_e), ((north, north + 0.08), None)):
        for e, z in framed((0.0, east), (0.0, high + 0.01), opening, window_z):
            kit.span(pale, x, e, z)
    for x, z in framed((south - 0.08, north + 0.08), (0.0, high + 0.01), window_x, window_z):
        kit.span(pale, x, (east, east + 0.08), z)
    west = (-0.08, 0.0)
    kit.span(pale, (south - 0.06, 0.0), (0.10, 0.18), (0.0, high + 0.005))
    kit.span(grey, (-0.08, 0.0), (-0.08, 0.10), (2.2, high + 0.005))
    kit.span(grey, (-0.08, 0.0), (0.002, 0.10), (0.0, 2.2))
    for x, z in (((0.0, 3.0), (2.34, high + 0.01)), ((3.0, 3.2), (0.0, high + 0.01)), ((3.2, 5.7), (2.2, high + 0.01)), ((5.7, north + 0.08), (0.0, high + 0.01))):
        kit.span(pale, x, west, z)
    for x, z in framed((3.2, 5.7), (0.0, 2.2), (3.85, 5.05), window_z):
        kit.span(pale, x, (-0.98, -0.9), z)
        kit.span(grey, x, (-1.02, -0.98), z)
    for x in ((3.12, 3.2), (5.7, 5.78)):
        kit.span(pale, x, (-1.02, -0.08), (0.0, 2.2))
    kit.span(grey, (3.12, 5.78), (-1.08, -0.08), (2.2, 2.25))
    for x, z in (((0.0, 3.12), (2.34, 3.2)), ((3.12, 5.78), (2.25, 3.2)), ((5.78, 6.0), (0.0, 3.2))):
        kit.span(grey, x, (-0.12, -0.08), z)
    kit.span(grey, (south - 0.07, north + 0.07), (0.002, east + 0.07), (high, high + 0.05))
    kit.span(grey, (south - 0.07, north + 0.07), (-0.01, east + 0.07), (-0.1, 0.02))
    kit.span(grey, (3.2, 5.7), (-0.9, -0.01), (-0.1, 0.02))
    for index in range(6):
        x = south + 0.62 + 1.25 * index
        kit.span("beam", (x - 0.07, x + 0.07), (0.0, east), (high - 0.17, high))
    for x, back in (((0.0, 0.12), 0.18), ((2.88, 3.0), 0.04)):
        kit.span("timber", x, (-0.09, back), (0.0, 2.22))
    kit.span("beam", (0.0, 3.0), (-0.16, 0.04), (2.22, 2.34))


def framed(across, height, opening, opening_height):
    if opening is None:
        return [(across, height)]
    return [((across[0], opening[0]), height), ((opening[1], across[1]), height), (opening, (height[0], opening_height[0])), (opening, (opening_height[1], height[1]))]


def window(kit, part):
    half, low, high = 0.6, 0.0, 0.9
    kit.span("pane", (-half, half), (-0.012, 0.012), (low, high))
    for x in ((-half - 0.05, -half + 0.04), (half - 0.04, half + 0.05)):
        kit.span("timber", x, (-0.07, 0.07), (low - 0.05, high + 0.05))
    for z in ((low - 0.05, low + 0.04), (high - 0.04, high + 0.05)):
        kit.span("beam", (-half + 0.04, half - 0.04), (-0.065, 0.065), z)
    kit.span("timber", (-0.035, 0.035), (-0.05, 0.05), (low + 0.04, high - 0.04))
    for x in (-0.3, 0.3):
        kit.span("timber", (x - 0.016, x + 0.016), (-0.03, 0.03), (low + 0.04, high - 0.04))
    for z in (0.3, 0.6):
        for x in ((-half + 0.04, -0.035), (0.035, half - 0.04)):
            kit.span("beam", x, (-0.026, 0.026), (z - 0.016, z + 0.016))


def door_leaf(kit, part):
    wide, high, hand = 1.36, 2.2, part.get("hand", 1)

    def piece(material, x, e, z):
        kit.span(material, tuple(sorted((hand * x[0], hand * x[1]))), e, z)

    for x in ((0.0, 0.13), (wide - 0.13, wide)):
        piece("timber", x, (-0.028, 0.028), (0.02, high))
    for z in ((0.02, 0.24), (0.98, 1.14), (high - 0.13, high)):
        piece("beam", (0.13, wide - 0.13), (-0.026, 0.026), z)
    piece("grey_boards", (0.12, wide - 0.12), (-0.012, 0.012), (0.23, 0.99))
    piece("timber", (wide / 2 - 0.05, wide / 2 + 0.05), (-0.022, 0.022), (0.235, 0.985))
    piece("pane", (0.12, wide - 0.12), (-0.008, 0.008), (1.13, high - 0.12))
    for index in range(1, 4):
        x = 0.13 + (wide - 0.26) * index / 4
        piece("timber", (x - 0.017, x + 0.017), (-0.022, 0.022), (1.135, high - 0.125))
    for index in range(1, 3):
        z = 1.14 + (high - 0.13 - 1.14) * index / 3
        piece("beam", (0.125, wide - 0.125), (-0.018, 0.018), (z - 0.017, z + 0.017))
    piece("iron", (wide - 0.1, wide - 0.03), (-0.045, 0.045), (1.0, 1.12))
    for z in (0.35, 1.9):
        piece("iron", (-0.01, 0.34), (-0.036, 0.036), (z - 0.025, z + 0.025))


def stove(kit, part):
    up = (0, 0, 1)
    if part.get("embers"):
        rng = random.Random(4)
        mound(kit, "ember", rng, (0.05, 0.0, 0.462), 0.37, 0.10, 10)
        for index in range(9):
            angle = index * 2.4
            reach = 0.07 + 0.026 * index
            kit.stone("ember", rng, (0.05 + reach * math.cos(angle), reach * math.sin(angle), 0.55 - 0.09 * reach), (0.13, 0.11, 0.09))
        return
    kit.lathe("iron", (0, 0, 0.021), up, ((0.0, 0.30), (0.03, 0.262)), 10)
    kit.lathe("iron", (0, 0, 0.05), up, ((0.0, 0.06), (0.30, 0.05)), 8)
    kit.lathe("iron", (0, 0, 0.34), up, ((0.0, 0.30), (0.08, 0.52), (0.12, 0.52)), 14)
    wide, narrow = math.radians(172), math.radians(128)
    levels = [(0.44, 0.56, narrow), (0.62, 0.52, narrow), (0.78, 0.46, math.radians(134)), (0.90, 0.40, math.radians(148)), (0.97, 0.36, wide)]
    turned_shell = Kit()
    shell(turned_shell, "iron", levels, 0.025, 16)
    kit.mesh.include(turned_shell.mesh, mk.rotation_z(math.pi))
    kit.lathe("iron", (0, 0, 0.965), up, ((0.0, 0.362), (0.12, 0.25), (0.24, 0.165)), 14)
    kit.lathe("iron", (0, 0, 1.2), up, ((0.0, 0.15), (1.55, 0.15)), 10)
    for z in (1.24, 1.95):
        kit.ring("rust", (0, 0, z), up, 0.152, 0.016, 10, 3)
    kit.span("rust", (0.44, 0.50), (-0.30, 0.30), (0.455, 0.53))
    kit.rod("iron", [(0.12, 0.13, 1.42), (0.30, 0.24, 1.34), (0.34, 0.26, 1.18)], 0.016, 5)


def table(kit, part):
    wide, deep, high = 2.1, 0.68, 0.78
    kit.span("desk", (-wide / 2, wide / 2), (-deep / 2, deep / 2), (high - 0.045, high))
    for x in (-1, 1):
        for e in (-1, 1):
            kit.beam("desk", (x * (wide / 2 - 0.09), e * (deep / 2 - 0.08), 0.0), (x * (wide / 2 - 0.09), e * (deep / 2 - 0.08), high - 0.04), 0.075, 0.075)
    kit.span("desk", (-wide / 2 + 0.12, wide / 2 - 0.12), (-deep / 2 + 0.06, deep / 2 - 0.09), (high - 0.17, high - 0.035))
    for x in (-0.68, 0.0, 0.68):
        kit.span("desk", (x - 0.27, x + 0.27), (deep / 2 - 0.09, deep / 2 - 0.06), (high - 0.155, high - 0.06))
        kit.lathe("brass", (x, deep / 2 - 0.06, high - 0.107), (0, 1, 0), ((0.0, 0.012), (0.022, 0.018)), 6)
    kit.span("desk", (0.38, wide / 2 - 0.13), (-deep / 2 + 0.07, deep / 2 - 0.10), (0.16, high - 0.17))
    for z in (0.18, 0.40):
        kit.span("desk", (0.42, wide / 2 - 0.17), (deep / 2 - 0.10, deep / 2 - 0.075), (z, z + 0.19))
        kit.lathe("brass", (0.65, deep / 2 - 0.075, z + 0.1), (0, 1, 0), ((0.0, 0.012), (0.022, 0.018)), 6)
    kit.lathe("iron", (0.52, -0.16, high), (0, 0, 1), ((0.0, 0.045), (0.05, 0.04), (0.055, 0.022), (0.07, 0.022)), 8)
    kit.beam("cutwood", (0.45, 0.10, high + 0.007), (0.60, 0.17, high + 0.007), 0.012, 0.012)


def register(kit, part):
    wide, deep = LEDGER["width"] / 2, LEDGER["depth"] / 2
    leaf = [(-wide, 0.012), (-wide, 0.036), (-wide * 0.55, 0.046), (-0.05, 0.043), (0.0, 0.030), (0.05, 0.043), (wide * 0.55, 0.046), (wide, 0.036), (wide, 0.012)]
    kit.across("ledger", leaf, (-deep, deep))
    kit.span("iron", (-wide - 0.012, wide + 0.012), (-deep - 0.012, deep + 0.012), (0.0, 0.012))


def lamp_board(kit, part):
    kit.span("lamp_board", (-0.05, 0.0), (0.0, BOARD["width"]), (0.0, BOARD["height"]))


def lamp_hooks(kit, part):
    for _, _, e, z in hooks():
        kit.rod("iron", [(0.0, e, z + 0.035), (-0.08, e, z - 0.01), (-0.112, e, z - 0.008), (-0.118, e, z + 0.03)], 0.0075, 3)
    for z in (-0.02, BOARD["height"] + 0.02):
        kit.span("beam", (-0.075, 0.0), (-0.05, BOARD["width"] + 0.05), (z - 0.035, z + 0.035))
    for e in (-0.03, BOARD["width"] + 0.03):
        kit.span("timber", (-0.07, 0.0), (e - 0.03, e + 0.03), (0.015, BOARD["height"] - 0.015))


def rack_lantern(kit, part):
    up = (0, 0, 1)
    kit.lathe("brass", (0, 0, -0.300), up, ((0.0, 0.062), (0.055, 0.062), (0.074, 0.045)), 6)
    kit.lathe("glass", (0, 0, -0.226), up, ((0.0, 0.040), (0.10, 0.036)), 6)
    for side in (-1, 1):
        kit.rod("iron", [(0.052 * side, 0.0, -0.24), (0.052 * side, 0.0, -0.115)], 0.0065, 3)
    kit.lathe("brass", (0, 0, -0.124), up, ((0.0, 0.060), (0.022, 0.054), (0.058, 0.024)), 6)
    kit.rod("iron", [(0, -0.056, -0.11), (0, -0.02, -0.006), (0, 0.02, -0.006), (0, 0.056, -0.11)], 0.0065, 3)


def stretcher(kit, part):
    outline = [(-0.13, 0.10), (0.13, 0.10), (0.27, 0.42), (0.28, 1.45), (0.17, 1.92), (-0.17, 1.92), (-0.28, 1.45), (-0.27, 0.42)]
    points = [(x, 0.0, z) for x, z in outline]
    for a, b in zip(points, points[1:] + points[:1]):
        kit.rod("rust", [a, b], 0.019, 5)
    inner = [(x * 0.90, 0.10 + (z - 0.10) * 0.985) for x, z in outline]
    kit.across("iron", inner, (-0.075, -0.05))
    for z, half in ((0.42, 0.27), (0.80, 0.275), (1.15, 0.278), (1.45, 0.28)):
        kit.rod("rust", [(-half, 0.0, z), (-half * 0.8, -0.05, z), (half * 0.8, -0.05, z), (half, 0.0, z)], 0.016, 5)
    for x in (-0.12, 0.12):
        kit.rod("rust", [(x, -0.045, 0.12), (x, -0.045, 1.90)], 0.016, 5)


def shed_truss(kit, part):
    half, eave, ridge = SHED["half"], SHED["eave"], SHED["ridge"]
    kit.span("beam", (-0.07, 0.07), (0.05, 2 * half - 0.05), (eave - 0.02, eave + 0.2))
    for side in (-1, 1):
        kit.beam("beam", (0.0, half + side * (half + 0.2), eave - 0.02), (0.0, half, ridge), 0.09 + 0.004 * side, 0.17)
        kit.beam("beam", (0.034 * side, half + side * 0.12, eave + 0.25), (0.034 * side, half + side * 2.1, eave + 0.84), 0.07, 0.12)
    kit.span("timber", (-0.06, 0.06), (half - 0.08, half + 0.08), (eave + 0.2, ridge - 0.05))


def shed_roof(kit, part):
    half, eave, ridge = SHED["half"], SHED["eave"], SHED["ridge"]
    rng = random.Random(part["seed"])
    for side in (-1, 1):
        low = np.array([half + side * (half + 0.25), eave + 0.02])
        top = np.array([half + side * 0.02, ridge + 0.10])
        for x in (0.75, 1.5, 2.25):
            kit.beam("beam", (x, low[0], low[1]), (x, top[0], top[1] - 0.07), 0.06, 0.11)
        count = 7
        for index in range(count):
            if (side, index) in {tuple(gap) for gap in part["gaps"]}:
                continue
            middle = low + (top - low) * (index + 0.5) / count
            rise = objects.unit(np.array([-(top - low)[1] * side, abs((top - low)[0])]))
            lifted = middle + np.array([side * abs(rise[0]), rise[1]]) * 0.085
            slant = (top - low) / np.linalg.norm(top - low) * rng.uniform(0.25, 0.31)
            start, end = -rng.uniform(0.0, 0.05), 3.0 + rng.uniform(0.0, 0.05)
            ring = [(lifted - slant, 0.0), (lifted + slant, 0.0), (lifted + slant, 0.028), (lifted - slant, 0.028)]
            objects.loft(kit.mesh, "grey_boards", [[turned((x, p[0], p[1] + up)) for p, up in ring] for x in (start, end)])


def shed_post(kit, part):
    kit.span("timber", (-0.085, 0.085), (-0.085, 0.085), (-0.05, 3.19))
    for way in part.get("braces", [1]):
        kit.beam("timber", (0.07 * way, 0.0, 2.45), (0.72 * way, 0.0, 3.12), 0.07, 0.10)


def siding_outline(front, back, high, lap):
    count = round(high / lap)
    points = [(back, 0.0), (front, 0.0)]
    for index in range(count):
        points.append((front + (back - front) * 0.42, (index + 1) * lap))
        if index + 1 < count:
            points.append((front, (index + 1) * lap))
    return [*points, (back, high)]


def shed_wall(kit, part):
    side = part["side"]
    kit.slice("grey_boards", siding_outline(-0.12 * side, 0.0, 2.7, 0.3), (0.0, 3.0))
    kit.span("beam", (0.0, 3.0), tuple(sorted((-0.15 * side, 0.02 * side))), (2.7, 2.82))


def shed_end(kit, part):
    kit.across("grey_boards", siding_outline(-0.12, 0.0, 2.7, 0.3), (0.0, part["wide"]))
    kit.span("beam", (-0.15, 0.02), (0.0, part["wide"]), (2.72, 2.84))


def wheel(kit, centre, radius):
    kit.disc("rust", centre, (0, 1, 0), radius, 0.05, 10)
    kit.disc("iron", centre, (0, 1, 0), radius * 0.42, 0.09, 6)


def cart(kit, part):
    rng = random.Random(part["seed"])
    long, wide, low, high = 0.75, 0.40, 0.27, 0.80
    kit.span("grey_boards", (-long + 0.02, long - 0.02), (-wide + 0.02, wide - 0.02), (low, high - 0.06))
    for e in (-1, 1):
        kit.span("grey_boards", (-long, long), tuple(sorted((e * (wide - 0.035), e * wide))), (low - 0.01, high))
        for x in (-1, 1):
            kit.span("timber", tuple(sorted((x * (long - 0.14), x * (long - 0.02)))), tuple(sorted((e * (wide - 0.005), e * (wide + 0.018)))), (low - 0.03, high + 0.015))
            wheel(kit, (x * 0.40, e * 0.30, 0.215), 0.105)
    for x in (-1, 1):
        kit.span("grey_boards", tuple(sorted((x * (long - 0.03), x * (long + 0.005)))), (-wide + 0.035, wide - 0.035), (low - 0.02, high - 0.01))
        kit.rod("iron", [(x * 0.40, -0.33, 0.215), (x * 0.40, 0.33, 0.215)], 0.025, 5)
        kit.span("iron", tuple(sorted((x * (long + 0.005), x * (long + 0.09)))), (-0.05, 0.05), (low - 0.06, low + 0.02))
    for e in (-0.20, 0.20):
        kit.span("timber", (-long + 0.05, long - 0.05), (e - 0.045, e + 0.045), (low - 0.055, low - 0.005))
    across = 3
    for index in range(part["stones"]):
        column, line = divmod(index, across)
        x = -long + 0.22 + (2 * long - 0.44) * (column + rng.uniform(0.2, 0.8)) / math.ceil(part["stones"] / across)
        e = (line - 1) * 0.215 + rng.uniform(-0.03, 0.03)
        size = rng.uniform(0.27, 0.37)
        kit.stone("rock", rng, (x, e, high - 0.05 + rng.uniform(0.0, 0.05)), (size, size * rng.uniform(0.7, 0.85), size * rng.uniform(0.65, 0.95)))


def log(kit, rng, a, b, radius, sides=7):
    a, b = np.array(turned(a)), np.array(turned(b))
    axis = objects.unit(b - a)
    turn = rng.uniform(0, math.pi)
    trunk = objects.loft(mk.Mesh(), "timber", [objects.circle(point, axis, r, sides, turn) for point, r in ((a, radius), (b, radius * rng.uniform(0.82, 0.96)))])
    kit.mesh.include(recoloured(trunk, "timber", "cutwood", axis, 0.9))


def log_stack(kit, part):
    rng = random.Random(part["seed"])
    radius = 0.17
    for row in range(part["rows"]):
        count = part["wide"] - row % 2
        for index in range(count):
            x = (index - (count - 1) / 2) * radius * 2.04
            z = radius + row * radius * 1.76
            ends = (rng.uniform(-0.05, 0.04), 1.5 + rng.uniform(-0.06, 0.08))
            log(kit, rng, (x, ends[0], z), (x + rng.uniform(-0.02, 0.02), ends[1], z), radius * rng.uniform(0.86, 0.99))
    span = part["wide"] * radius * 1.04
    for x in (-1, 1):
        kit.beam("timber", (x * (span + 0.10), 1.25, 0.0), (x * (span + 0.02), 1.25, 1.6), 0.10, 0.10)


def splintered(kit, rng, a, b, width, thick, material):
    a, b = np.array(turned(a)), np.array(turned(b))
    along = objects.unit(b - a)
    side = np.cross(along, [0.0, 0.0, 1.0])
    side = objects.unit(side) if np.linalg.norm(side) > 0.05 else np.array([1.0, 0.0, 0.0])
    lift = np.cross(side, along)
    corners = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    ends = []
    for point, way in ((a, -1), (b, 1)):
        slip = [rng.uniform(0.0, 0.16) for _ in range(2)]
        ends.append([point + side * u * width / 2 + lift * v * thick / 2 + along * way * slip[(u + 1) // 2] for u, v in corners])
    objects.loft(kit.mesh, material, ends)


def broken_planks(kit, part):
    rng = random.Random(part["seed"])
    for index in range(part["count"]):
        angle = rng.uniform(-0.55, 0.55) + (math.pi if index % 3 == 0 else 0.0)
        reach = rng.uniform(0.45, 0.85)
        x, e, z = rng.uniform(-0.45, 0.45), rng.uniform(-0.3, 0.3), 0.04 + 0.052 * index * 0.9
        tip = rng.uniform(-0.05, 0.17)
        dx, de = reach * math.cos(angle), reach * math.sin(angle)
        splintered(kit, rng, (x - dx, e - de, max(z - tip, 0.03)), (x + dx, e + de, z + tip), rng.uniform(0.12, 0.2), 0.03, "timber" if index % 4 else "grey_boards")
    for x, lean in ((-0.62, 0.42), (0.55, 0.34)):
        splintered(kit, rng, (x, 0.5 - lean, 0.02), (x + 0.12, 0.58, 1.5 + x * 0.3), 0.16, 0.032, "grey_boards")


def winch(kit, part):
    centre, along = 0.72, (1, 0, 0)
    for x in (-0.55, 0.55):
        kit.disc("iron", (x, 0, centre), along, 0.60, 0.035, 16)
        kit.ring("rust", (x, 0, centre), along, 0.585, 0.024, 16, 3)
        kit.disc("iron", (x * 1.05, 0, centre), along, 0.24, 0.05, 10)
    turns = 8
    profile = [(0.0, 0.30)]
    for index in range(turns):
        start = 0.012 + index * 1.02 / turns
        profile += [(start, 0.36), (start + 0.062, 0.41)]
    kit.lathe("iron", (-0.53, 0, centre), along, [*profile, (1.045, 0.36), (1.06, 0.30)], 10)
    kit.rod("iron", [(-0.98, 0, centre), (1.02, 0, centre)], 0.055, 8)
    for x in (-0.74, 0.74):
        cheek = [(-0.62, 0.10), (0.62, 0.10), (0.46, 0.44), (0.17, 0.92), (-0.17, 0.92), (-0.46, 0.44)]
        kit.slice("iron", cheek, (x - 0.03, x + 0.03))
        kit.disc("rust", (x * 1.06, 0, centre), along, 0.13, 0.05, 8)
        kit.span("iron", (x - 0.09, x + 0.09), (-0.74, 0.74), (0.0, 0.10))
    for e in (-0.62, 0.62):
        kit.span("beam", (-0.95, 1.05), (e - 0.08, e + 0.08), (-0.06, 0.055))
    teeth = []
    for index in range(20):
        for step, reach in ((-0.32, 0.47), (-0.2, 0.525), (0.2, 0.525), (0.32, 0.47)):
            angle = 2 * math.pi * (index + step) / 20 + 0.03
            teeth.append((reach * math.cos(angle), centre + reach * math.sin(angle)))
    web = [(0.34 * math.cos(2 * math.pi * k / 10), centre + 0.34 * math.sin(2 * math.pi * k / 10)) for k in range(10)]
    kit.slice("rust", teeth, (0.895, 0.965), web)
    kit.disc("rust", (0.93, -0.60, 0.42), along, 0.13, 0.09, 10)
    kit.rod("iron", [(0.80, -0.60, 0.42), (1.12, -0.60, 0.42)], 0.03, 6)
    kit.rod("iron", [(-0.90, -0.42, 0.12), (-0.90, -0.62, 1.12)], 0.022, 6)
    kit.lathe("timber", (-0.90, -0.605, 1.05), (0, -0.2, 1), ((0.0, 0.026), (0.18, 0.03)), 6)
    kit.ring("rust", (-0.93, 0, centre), along, 0.22, 0.02, 10, 3)


def haul_cable(kit, part):
    kit.rod("iron", part["path"], 0.014, 4)
    for x, e, z, axis in part["sheaves"]:
        spin = (0, 1, 0) if axis == "e" else (1, 0, 0)
        kit.disc("iron", (x, e, z), spin, 0.13, 0.034, 10)
        for side in (-1, 1):
            reach = side * 0.045
            along, across = ((x - 0.03, x + 0.03), (e + reach - 0.01, e + reach + 0.01)) if axis == "e" else ((x + reach - 0.01, x + reach + 0.01), (e - 0.03, e + 0.03))
            kit.span("rust", along, across, (z - 0.05, z + 0.23))


def slab(kit, part):
    (x0, x1), (e0, e1), (z0, z1) = part["x"], part["e"], part["z"]
    kit.span(part["m"], (x0, x1), (e0, e1), (z0, z1))


def yard_ground(kit, part):
    slab(kit, {"m": "earth", **part})
    rng = random.Random(part["seed"])
    for x, e, size in part.get("stones", []):
        kit.stone("rock", rng, (x, e, 0.02), (size, size * 0.8, size * 0.6))


def lettered_wall(kit, part):
    wide, high, board = LETTERED["width"], LETTERED["height"], 0.6
    count = round(wide / board)
    outline = [(-0.08, -wide * k / 4) for k in range(5)]
    for index in reversed(range(count)):
        depth = 0.0 if index % 2 else 0.03
        outline += [(depth, -(index + 1) * board), (depth, -index * board)]
    profile = [(x, -e) for x, e in outline]
    kit.mesh.extrude("lettered", profile, high)


def stair_flight(kit, part):
    drop, count = DROP / RUN * TREAD, round(FLIGHT / TREAD)
    rng = random.Random(1)
    worn = [0.0, *(rng.uniform(-0.005, 0.005) for _ in range(count - 2)), 0.0]
    levels = [-(index + 1) * drop + offset for index, offset in enumerate(worn)]
    outline = [(0.0, levels[0])]
    for index in range(count):
        edge, level = (index + 1) * TREAD, levels[index]
        outline += [(edge + 0.025, level), (edge + 0.025, level - 0.045), (edge, level - 0.055)]
        if index + 1 < count:
            outline.append((edge, levels[index + 1]))
    outline += [(FLIGHT * k / 5, -FLIGHT * k / 5 * SLOPE - 0.45) for k in range(5, -1, -1)]
    treads = Kit()
    treads.across("step", outline, (0.0, 3.005))
    kit.mesh.include(recoloured(treads.mesh, "step", "rock", (1, 0, 0), 0.9))


def landing(kit, part):
    kit.span("step", (0.0, 3.0), (0.0, 3.0), (-0.4, 0.0))
    kit.span("step", (3.0, 3.025), (0.0, 3.0), (-0.045, 0.0))


def rails(kit, part):
    sloped, bedded = part.get("sloped", False), part.get("bed", True)
    length = math.hypot(FLIGHT, FLIGHT * SLOPE) if sloped else FLIGHT
    middle = 1.12

    def build(level):
        rng = random.Random(part["seed"])
        if bedded:
            level.span("gravel", (0.0, length), (part.get("inset", 0.0), 1.5 - part.get("inset", 0.0)), (-0.45, -0.075))
            for index in range(5):
                level.stone("rock", rng, (rng.uniform(0.2, length - 0.2), rng.uniform(0.06, 0.42), -0.06), (rng.uniform(0.14, 0.3), rng.uniform(0.12, 0.24), rng.uniform(0.1, 0.2)))
        for index in range(4):
            x = length * (index + 0.5) / 4
            slip = rng.uniform(-0.03, 0.03)
            level.span("cutwood", (x - 0.1, x + 0.1), (middle - 0.47 + slip, middle + 0.36), (-0.11, 0.012 + 0.008 * (index % 2)))
        for side in (-0.3, 0.3):
            e = middle + side
            rail = [(e - 0.055, 0.012), (e + 0.055, 0.012), (e + 0.012, 0.035), (e + 0.012, 0.085), (e + 0.032, 0.095), (e + 0.032, 0.125), (e - 0.032, 0.125), (e - 0.032, 0.095), (e - 0.012, 0.085), (e - 0.012, 0.035)]
            level.slice("rust", rail, (0.0, length))

    if sloped:
        tilted(kit, build)
    else:
        build(kit)


def handrail(kit, part):
    fall = SLOPE if part.get("sloped", False) else 0.0
    kit.rod("rust", [(0.0, 0.0, 1.0), (3.0, 0.0, 1.0 - 3.0 * fall)], 0.032, 6)
    kit.rod("yellow", [(0.0, 0.0, 0.55), (3.0, 0.0, 0.55 - 3.0 * fall)], 0.022, 5)
    for x in (0.75, 2.25):
        kit.rod("yellow", [(x, 0.0, -0.25 - x * fall), (x, 0.0, 0.985 - x * fall)], 0.03, 6)


def above_stair(triangles, floor):
    return triangles[..., 2] - floor + SLOPE * triangles[..., 0]


def cutting_wall(kit, part):
    rng = random.Random(part["seed"])
    side, high, columns, rows = 1, FACADE["height"], 4, 7
    points = []
    for j in range(rows + 1):
        for i in range(columns + 1):
            x, z, depth = 3.0 * i / columns, high * j / rows, 0.0
            if 0 < i < columns and 0 < j < rows:
                x, z, depth = x + rng.uniform(-0.2, 0.2), z + rng.uniform(-0.22, 0.22), rng.uniform(0.0, 0.11)
            points.append(turned((x, side * depth, z)))
    faces = []
    for j in range(rows):
        for i in range(columns):
            a = j * (columns + 1) + i
            b, c, d = a + 1, a + columns + 2, a + columns + 1
            faces += [(a, b, c), (a, c, d)] if rng.random() < 0.5 else [(a, b, d), (b, c, d)]
    front = len(faces)
    rim = [points[index] for index in fill.open_rim(faces)]
    hidden = fill.back(rim, fill.behind(rim, 1, turned((0.0, side * 0.6, 0.0))[1], 4))
    bricks = oriented(np.array([[points[index] for index in face] for face in faces] + [list(face) for face in hidden]))
    mossy = np.zeros(len(bricks), dtype=bool)
    if "moss" in part:
        mossy[:front] = above_stair(bricks[:front], MOSS["floors"][part["moss"]]).min(axis=1) < MOSS["top"]
        kit.mesh.add(part["moss"], bricks[mossy])
    kit.mesh.add("cutting_brick", bricks[~mossy])
    kit.span("step", (0.0, 3.0), tuple(sorted((-0.05 * side, 0.35 * side))), (high, high + 0.14))


def brace_bay(kit, part):
    way, reach = part["way"], part["reach"]
    outline = [(-0.09, 0.0), (0.09, 0.0), (0.09, 0.022), (0.014, 0.022), (0.014, 0.168), (0.09, 0.168), (0.09, 0.19), (-0.09, 0.19), (-0.09, 0.168), (-0.014, 0.168), (-0.014, 0.022), (-0.09, 0.022)]
    kit.mesh.extrude("rust", outline, part["high"])
    a, b = part["strut"]
    out = part.get("out", 0.10)
    kit.beam("rust", (0.02 * way, -out, a), (reach * way, -out, b), 0.05, 0.13)
    for x, z in ((0.05, a), (reach - 0.03, b)):
        kit.span("iron", (x * way - 0.12, x * way + 0.12), (-out - 0.035, -out + 0.035), (z - 0.13, z + 0.13))


def wall_cables(kit, part):
    for path, radius in part["cables"]:
        kit.rod("iron", path, radius, 5)
    for x, z in part["hooks"]:
        kit.rod("rust", [(x, -0.02, z), (x, 0.13, z + 0.02), (x + 0.02, 0.16, z - 0.09), (x + 0.03, 0.08, z - 0.14)], 0.02, 4)


def facade(kit, part):
    f = FACADE
    wide, high, spring = f["width"], f["height"], f["floor"] + f["spring"]
    arch = arch_points(f["arch_half"], f["rise"], spring, f["arch_centre"], 0.0)
    plate = [(0.0, 0.0), *arch, (wide, 0.0), (wide, spring), (wide, 4.1), (wide, high), (0.0, high), (0.0, spring)]
    kit.slice("facade", plate, (-0.14, 0.0), [(e, 4.1) for e in (1.0, 2.2, 3.4)])
    outer = arch_points(f["arch_half"] + f["ring"], f["rise"] + f["ring"], spring, f["arch_centre"], 0.0)
    right = min(outer[-1][0], wide - 0.004)
    outer = [(min(e, right), z) for e, z in outer]
    kit.slice("facade", [*arch, *reversed(outer)], (-0.175, -0.14))
    low = f["sill"][0]
    for e in ((0.0, f["post"]), (wide - f["post"], wide)):
        start = 0.0 if e[0] == 0.0 else spring + f["rise"] * 0.62
        kit.span("facade", (-0.23, -0.14), e, (start, f["title"][1]))
    kit.span("facade", (-0.215, -0.14), (f["post"], wide - f["post"]), f["title"])
    kit.span("facade", (-0.205, -0.14), (f["post"], wide - f["post"]), (low, f["sill"][1]))
    kit.span("facade", (-0.30, -0.14), (0.0, wide), (f["title"][1] + 0.16, high))


BUILDERS = {
    builder.__name__: builder
    for builder in (
        room_shell, window, door_leaf, stove, table, register, lamp_board, lamp_hooks, rack_lantern, stretcher, shed_truss, shed_roof, shed_post, shed_wall, shed_end, cart, log_stack,
        broken_planks, winch, haul_cable, yard_ground, lettered_wall, stair_flight, landing, rails, handrail, cutting_wall, brace_bay, wall_cables, facade,
    )
}


def build(part):
    kit = Kit()
    BUILDERS[part["name"]](kit, part)
    return rounded(kit.mesh)
