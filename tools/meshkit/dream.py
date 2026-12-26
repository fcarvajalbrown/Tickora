import math
import random

import numpy as np

import meshkit as mk

HALF_PILLAR = 2.25
RING_DEPTHS = (0.0, 0.22, 0.75, 1.9, 4.2, 8.0, 14.0)
RING_WIDTHS = (1.0, 1.03, 0.94, 0.86, 0.78, 0.86, 1.02)
SPAN = 0.82
BOARDS = 6
ROPE_STRAIGHT = 18


def facing(triangles, away_from):
    triangles = np.array(triangles, dtype=float)
    return mk.orient_away(triangles, triangles.mean(axis=1) - np.array(away_from, dtype=float))


def outward(triangles, axis_point=(0.0, 0.0)):
    triangles = np.array(triangles, dtype=float)
    anchors = triangles.mean(axis=1)
    anchors[:, 0] = axis_point[0]
    anchors[:, 1] = axis_point[1]
    return mk.orient_away(triangles, anchors)


def quads(grid, skipped=lambda i, j: False):
    triangles = []
    for i in range(len(grid) - 1):
        for j in range(len(grid[0]) - 1):
            if skipped(i, j):
                continue
            a, b, c, d = grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]
            triangles += [(a, b, c), (a, c, d)] if (i + j) % 2 else [(a, b, d), (b, c, d)]
    return triangles


def pillar(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    corners = []
    steps = (-1.0, -1.0 / 3.0, 1.0 / 3.0)
    corners += [(x, -1.0) for x in steps]
    corners += [(1.0, y) for y in steps]
    corners += [(-x, 1.0) for x in steps]
    corners += [(-1.0, -y) for y in steps]
    rings = []
    for index, (depth, width) in enumerate(zip(RING_DEPTHS, RING_WIDTHS)):
        ring = []
        for x, y in corners:
            corner = abs(x) == 1.0 and abs(y) == 1.0
            round_off = 1.0 - (0.13 if corner and index > 1 else 0.0)
            rough = rng.uniform(-0.09, 0.09) if index > 1 else 0.0
            reach = HALF_PILLAR * (width * round_off + rough)
            drop = depth + (rng.uniform(-0.12, 0.12) * depth if 1 < index < len(RING_DEPTHS) - 1 else 0.0)
            ring.append((x * reach, y * reach, -drop))
        rings.append(ring)
    bands = ("slate", "rock", "coal", "rock", "olive", "rock")
    for index, (upper, lower) in enumerate(zip(rings, rings[1:])):
        triangles = []
        for k in range(len(corners)):
            m = (k + 1) % len(corners)
            triangles += [(upper[k], upper[m], lower[m]), (upper[k], lower[m], lower[k])]
        mesh.add(bands[index], outward(triangles))
    lines = (-1.0, -1.0 / 3.0, 1.0 / 3.0, 1.0)
    top = []
    for i, x in enumerate(lines):
        row = []
        for j, y in enumerate(lines):
            inner = 0 < i < 3 and 0 < j < 3
            shift = [rng.uniform(-0.18, 0.18) if inner else 0.0 for _ in range(2)]
            row.append((x * HALF_PILLAR + shift[0], y * HALF_PILLAR + shift[1], rng.uniform(0.0, 0.03) if inner else 0.0))
        top.append(row)
    mesh.add("gravel", facing(quads(top), (0, 0, 1)))
    return mesh


def span(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    stations = []
    along = (-SPAN, -0.35, 0.3, SPAN)
    for index, x in enumerate(along):
        end = index in (0, len(along) - 1)
        rough = (lambda low, high: (low + high) / 2) if end else rng.uniform
        crown = -0.012 if end else 0.0
        stations.append([
            (x, -rough(0.68, 0.76), crown),
            (x, rough(0.68, 0.76), crown),
            (x, rough(0.66, 0.84), -rough(0.16, 0.3)),
            (x, rough(0.24, 0.42), -rough(0.6, 0.85)),
            (x, -rough(0.24, 0.42), -rough(0.62, 0.95)),
            (x, -rough(0.66, 0.84), -rough(0.16, 0.3)),
        ])
    sides = ("gravel", "slate", "rock", "rock", "rock", "slate")
    for k, material in enumerate(sides):
        m = (k + 1) % len(sides)
        triangles = []
        for near, far in zip(stations, stations[1:]):
            triangles += [(near[k], near[m], far[m]), (near[k], far[m], far[k])]
        triangles = np.array(triangles, dtype=float)
        anchors = triangles.mean(axis=1)
        anchors[:, 1] = 0.0
        anchors[:, 2] = -0.35
        mesh.add(material, mk.orient_away(triangles, anchors))
    return mesh


def gangway(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    for side in (-0.5, 0.5):
        mesh.box("beam", (2 * SPAN, 0.13, 0.17), (0.0, side, -0.145))
    for index in range(BOARDS):
        x = -0.75 + 1.5 * (index + 0.5) / BOARDS
        board = mk.Mesh().box("timber", (rng.uniform(0.19, 0.235), rng.uniform(1.3, 1.48), 0.045))
        turn = mk.rotation_z(rng.uniform(-0.045, 0.045)) @ mk.rotation_y(rng.uniform(-0.02, 0.02))
        mesh.include(board, turn, (x + rng.uniform(-0.01, 0.01), rng.uniform(-0.05, 0.05), -0.036 + rng.uniform(0.0, 0.012)))
    return mesh


def trestle(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    depth = float(p.get("depth", 13.0))
    feet = [(-0.05, side * 1.25, -depth) for side in (-1, 1)]
    heads = [(0.0, side * 0.5, -0.22) for side in (-1, 1)]
    for foot, head in zip(feet, heads):
        bend = [(a + b) / 2 + rng.uniform(-0.06, 0.06) for a, b in zip(foot, head)]
        mesh.tube("timber", [foot, bend, head], [0.15, 0.13, 0.11], 5)
    mesh.box("beam", (0.2, 1.5, 0.17), (0.0, 0.0, -0.31))
    levels = [0.12, 0.34, 0.58]
    for index, level in enumerate(levels):
        def point(side, part):
            foot, head = (feet[0], heads[0]) if side < 0 else (feet[1], heads[1])
            return tuple(h + (f - h) * part for f, h in zip(foot, head))
        way = 1 if index % 2 else -1
        mesh.tube("timber", [point(-way, level), point(way, level + 0.17)], [0.06, 0.06], 4)
        mesh.tube("timber", [point(-1, level), point(1, level)], [0.06, 0.06], 4)
    return mesh


def stump(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    rings = []
    for z, reach in ((-0.1, 0.66), (0.22, 0.6), (0.46, 0.36)):
        rings.append([(math.cos(a) * reach * rng.uniform(0.86, 1.06), math.sin(a) * reach * rng.uniform(0.86, 1.06), z + (rng.uniform(-0.06, 0.06) if z > 0 else 0.0)) for a in (2 * math.pi * k / 7 for k in range(7))])
    crown = (0.0, 0.0, 0.52)
    triangles = []
    for lower, upper in zip(rings, rings[1:]):
        for k in range(7):
            m = (k + 1) % 7
            triangles += [(lower[k], lower[m], upper[m]), (lower[k], upper[m], upper[k])]
    triangles += [(rings[-1][k], rings[-1][(k + 1) % 7], crown) for k in range(7)]
    triangles = np.array(triangles, dtype=float)
    mesh.add("rock", mk.orient_away(triangles, np.tile((0.0, 0.0, 0.1), (len(triangles), 1))))
    mesh.tube("timber", [(-0.12, 0.0, 0.3), (-0.1, 0.02, 1.3), (-0.12, 0.0, 2.35)], [0.085, 0.08, 0.075], 5)
    mesh.box("beam", (0.78, 0.09, 0.1), (0.2, 0.0, 2.24))
    mesh.tube("timber", [(-0.1, 0.0, 1.78), (0.32, 0.0, 2.2)], [0.04, 0.04], 4)
    return mesh


def bell(p):
    mesh = mk.Mesh()
    outline = ((0.035, 0.0), (0.095, -0.05), (0.115, -0.17), (0.19, -0.3))
    for (r1, z1), (r2, z2) in zip(outline, outline[1:]):
        triangles = []
        for k in range(9):
            a, b = 2 * math.pi * k / 9, 2 * math.pi * (k + 1) / 9
            u1, u2 = [(r1 * math.cos(t), r1 * math.sin(t), z1) for t in (a, b)]
            l1, l2 = [(r2 * math.cos(t), r2 * math.sin(t), z2) for t in (a, b)]
            triangles += [(u1, u2, l2), (u1, l2, l1)]
        mesh.add("brass", outward(triangles))
        inner = np.array(triangles) * np.array([0.93, 0.93, 1.0])
        mesh.add("iron", outward(inner)[:, ::-1])
    mesh.tube("iron", [(0.0, 0.0, 0.1), (0.0, 0.0, -0.02)], [0.02, 0.02], 4)
    mesh.tube("cable", [(0.0, 0.0, -0.05), (0.012, 0.0, -0.6), (0.0, 0.0, -1.05)], [0.012, 0.012, 0.012], 4)
    mesh.box("timber", (0.05, 0.14, 0.05), (0.0, 0.0, -1.06))
    return mesh


def gate(p):
    mesh = mk.Mesh()
    for index in range(9):
        y = -1.38 + 2.76 * index / 8
        mesh.tube("iron", [(0.0, y, 0.03), (0.0, y, 2.95)], [0.034, 0.034], 5)
    for z in (0.18, 1.1, 2.05, 2.86):
        mesh.box("iron", (0.045, 2.92, 0.09), (0.028, 0.0, z))
    return mesh


def winch_board(p):
    mesh = mk.Mesh()
    for y in (-0.16, 0.16):
        mesh.box("timber", (0.07, 0.3, 1.55), (0.0, y, 0.74))
    for z in (0.35, 1.25):
        mesh.box("beam", (0.05, 0.7, 0.12), (0.06, 0.0, z))
    mesh.tube("cable", [(0.05, 0.0, 1.0), (0.04, 0.03, 2.3), (0.0, 0.6, 3.6)], [0.014] * 3, 4)
    return mesh


def bed(rng, middle, thick, slope, columns):
    phase, turn = rng.uniform(0.0, 6.3), rng.uniform(0.0, 6.3)
    edges = []
    for y in columns:
        centre = middle + slope * y + 0.45 * math.sin(y * 0.19 + phase)
        half = thick / 2 * (1.0 + 0.3 * math.sin(y * 0.31 + turn))
        edges.append((centre - half + rng.uniform(-0.1, 0.1), centre + half + rng.uniform(-0.1, 0.1)))
    return edges


def cliff(p):
    rng = random.Random(int(p["seed"]))
    wide, low, high = p["half_width"], p["low"], p["high"]
    half, foot, head = p["opening"]
    back = float(p.get("back", 0.0))
    side = list(np.linspace(half + 1.1, wide, int(p.get("columns", 7))))
    across = [-value for value in reversed(side)] + [-half, half] + side
    slate = bed(rng, (low + foot) / 2 + 0.6, 2.4, 0.03, across)
    coal = bed(rng, head + 2.6, 1.7, 0.045, across)
    hole = (len(side), 3)
    materials = {1: "slate", 5: "coal"}
    grid = []
    for i, y in enumerate(across):
        over = coal[i][1]
        heights = [low, *slate[i], foot, head, *coal[i], over + (high - over) * 0.35, over + (high - over) * 0.68, high]
        line = []
        for j, z in enumerate(heights):
            at_the_hole = i in (hole[0], hole[0] + 1)
            beside = at_the_hole and j in (hole[1], hole[1] + 1)
            near = abs(y) <= half + 1.2 and j in range(hole[1], hole[1] + 2)
            edge = i in (0, len(across) - 1) or j in (0, len(heights) - 1)
            bedded = j in (1, 2, 5, 6)
            depth = 0.0 if beside else rng.uniform(-0.25, 0.05) if near else rng.uniform(-0.55, 0.1)
            aside = 0.0 if beside or edge or at_the_hole else 0.3 if near or bedded else 0.6
            up = 0.0 if beside or edge or bedded else 0.3 if near else 0.6
            line.append((depth, y + rng.uniform(-aside, aside), z + rng.uniform(-up, up)))
        grid.append(line)
    mesh = mk.Mesh()
    by_material = {}
    for i in range(len(across) - 1):
        for j in range(len(grid[0]) - 1):
            if (i, j) != hole:
                a, b, c, d = grid[i][j], grid[i + 1][j], grid[i + 1][j + 1], grid[i][j + 1]
                by_material.setdefault(materials.get(j, "rock"), []).extend([(a, b, c), (a, c, d)])
    for material, triangles in by_material.items():
        mesh.add(material, facing(triangles, (1, 0, 0)))
    if back > 0.0:
        def tunnel(points, normal, material):
            a, b = points
            near_a, near_b, far_a, far_b = (0.0, *a), (0.0, *b), (-back, *a), (-back, *b)
            mesh.add(material, facing([(near_a, near_b, far_b), (near_a, far_b, far_a)], normal))
        tunnel(((-half, foot), (-half, head)), (0, 1, 0), "rock")
        tunnel(((half, foot), (half, head)), (0, -1, 0), "rock")
        tunnel(((-half, head), (half, head)), (0, 0, -1), "slate")
        tunnel(((-half, foot), (half, foot)), (0, 0, 1), "gravel")
    return mesh


def sea(p):
    rng = random.Random(int(p["seed"]))
    half_x, half_y = p["half"]
    rows, columns = p["cells"]
    grid = [[(-half_x + 2 * half_x * i / rows, -half_y + 2 * half_y * j / columns, rng.uniform(-0.16, 0.16)) for j in range(columns + 1)] for i in range(rows + 1)]
    return mk.Mesh().add("water", facing(quads(grid), (0, 0, 1)))


def track_bed(p):
    rng = random.Random(int(p["seed"]))
    alongs = [-1.5 + 0.6 * i for i in range(6)]
    grid = []
    for i, x in enumerate(alongs):
        ends = i in (0, len(alongs) - 1)
        left, right = (0.72, 0.72) if ends else (rng.uniform(0.56, 0.95), rng.uniform(0.56, 0.95))
        grid.append([(x, -left, -0.03), (x, -0.42, 0.014), (x, 0.42, 0.014), (x, right, -0.03)])
    return mk.Mesh().add("gravel", facing(quads(grid), (0, 0, 1)))


def rail_far(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    for y in (-0.3, 0.3):
        mesh.add("steel", facing(quads([[(-1.5, y - 0.03, 0.1), (-1.5, y + 0.03, 0.1)], [(1.5, y - 0.03, 0.1), (1.5, y + 0.03, 0.1)]]), (0, 0, 1)))
    for index in range(5):
        x = -1.2 + 0.6 * index + rng.uniform(-0.07, 0.07)
        half, wide = rng.uniform(0.46, 0.55), 0.09
        mesh.add("slate", facing(quads([[(x - wide, -half, 0.047), (x - wide, half, 0.047)], [(x + wide, -half, 0.047), (x + wide, half, 0.047)]]), (0, 0, 1)))
    return mesh


def stall(p):
    rng = random.Random(int(p["seed"]))
    mesh = mk.Mesh()
    deep, roof = 1.5, 2.0
    grid = [[(-deep + (rng.uniform(-0.08, 0.1) if 0 < i < 4 and 0 < j < 3 else 0.0), -1.5 + 0.75 * i, roof * j / 3) for j in range(4)] for i in range(5)]
    mesh.add("rock", facing(quads(grid), (1, 0, 0)))
    for side in (-1.5, 1.5):
        mesh.add("rock", facing(quads([[(-deep, side, 0.0), (-deep, side, roof)], [(0.0, side, 0.0), (0.0, side, roof)]]), (0, -side, 0)))
    mesh.add("slate", facing(quads([[(-deep, -1.5, roof), (-deep, 1.5, roof)], [(0.0, -1.5, roof), (0.0, 1.5, roof)]]), (0, 0, -1)))
    mesh.add("rock", facing(quads([[(0.0, -1.5, roof), (0.0, -1.5, 2.5)], [(0.0, 1.5, roof), (0.0, 1.5, 2.5)]]), (1, 0, 0)))
    mesh.box("beam", (0.16, 3.0, 0.2), (0.0, 0.0, roof - 0.08))
    for index in range(4):
        z = 0.14 + index * 0.31
        lost = rng.uniform(0.0, 0.18)
        mesh.box("timber", (1.32 - lost, 0.04, 0.24), (-0.78 - lost / 2, rng.uniform(-0.012, 0.012), z))
    if p.get("far"):
        mesh.box("timber", (0.15, 0.15, roof - 0.05), (-0.1, 0.0, roof / 2 - 0.05))
        return mesh
    mesh.tube("timber", [(-0.1, 0.0, -0.05), (-0.1, 0.0, roof - 0.1)], [0.075, 0.07], 5)
    for middle in (-0.75, 0.75):
        mesh.box("grey_boards", (0.05, 1.2, 0.3), (-1.0, middle, 0.86))
        mesh.box("grey_boards", (0.4, 1.2, 0.05), (-1.2, middle, 0.72))
        halter(mesh, rng, middle)
    return mesh


def halter(mesh, rng, y):
    hook = (-0.12, y + rng.uniform(-0.3, 0.3), roof_beam())
    low = hook[2] - rng.uniform(0.62, 0.8)
    mesh.tube("cable", [hook, (hook[0], hook[1], low + 0.3)], [0.014, 0.014], 4)
    loop = [(hook[0], hook[1] + math.sin(a) * 0.13, low + 0.12 + math.cos(a) * 0.19) for a in (2 * math.pi * k / 7 for k in range(8))]
    mesh.tube("cable", loop, [0.016] * len(loop), 4)
    mesh.tube("cable", [(hook[0], hook[1] - 0.12, low + 0.14), (hook[0], hook[1] + 0.12, low + 0.14)], [0.014, 0.014], 4)


def dropped_halter(p):
    rng = random.Random(p["seed"])
    mesh = mk.Mesh()
    noseband = [(math.cos(a) * 0.13, math.sin(a) * 0.17, 0.02 + 0.05 * max(0.0, math.sin(a))) for a in (2 * math.pi * k / 12 for k in range(13))]
    mesh.tube("cable", noseband, [0.017] * len(noseband), 4, False)
    cheek = [(-0.12 - math.sin(a) * 0.34, -0.05 + math.cos(a) * 0.15, 0.02 + 0.03 * math.sin(a)) for a in (math.pi * k / 7 for k in range(8))]
    mesh.tube("cable", cheek, [0.016] * len(cheek), 4, False)
    mesh.tube("cable", [(-0.3, -0.17, 0.035), (-0.34, 0.0, 0.05), (-0.3, 0.08, 0.035)], [0.015] * 3, 4, False)
    ring = [(0.17 + math.cos(a) * 0.035, math.sin(a) * 0.035, 0.03) for a in (2 * math.pi * k / 7 for k in range(8))]
    mesh.tube("brass", ring, [0.008] * len(ring), 3, False)
    rope = fallen_rope(rng)
    rope = rope[:ROPE_STRAIGHT:3] + rope[ROPE_STRAIGHT::2]
    mesh.tube("cable", rope, [0.016] * len(rope), 5)
    return mesh


def fallen_rope(rng):
    step, straight, crosses = 0.045, 0.95, 1.62
    x, y, points = 0.2, 0.0, []
    for k in range(41):
        along = step * k
        points.append((x, y, 0.02 + 0.03 * min(1.0, max(0.0, (along - crosses) / 0.1))))
        heading = 0.95 * math.sin(3.6 * along) + 6.4 * max(0.0, along - straight) + rng.uniform(-0.05, 0.05)
        x, y = x + step * math.cos(heading), y + step * math.sin(heading)
    return points


def hoof_mark(p):
    length, width, web, gap = p["length"], p["width"], p["web"], math.radians(p["open"])
    steps = 14
    rails = [[], [], []]
    for step in range(steps + 1):
        angle = -math.pi + gap / 2 + (2 * math.pi - gap) * step / steps
        for rail, inset, height in zip(rails, (0.0, web / 2, web), (0.0, 0.004, 0.0)):
            rail.append((math.cos(angle) * (length / 2 - inset), math.sin(angle) * (width / 2 - inset), height))
    return mk.Mesh().add("water", facing(quads(rails), (0.0, 0.0, -1.0)))


def roof_beam():
    return 1.84


def daylight(p):
    half, foot, head = p["opening"]
    corners = [[(0.0, -half, foot), (0.0, -half, head)], [(0.0, half, foot), (0.0, half, head)]]
    return mk.Mesh().add("lamp", facing(quads(corners), (1, 0, 0)))


KINDS = {
    "pillar": pillar,
    "span": span,
    "gangway": gangway,
    "trestle": trestle,
    "stump": stump,
    "bell": bell,
    "gate": gate,
    "cliff": cliff,
    "winch_board": winch_board,
    "sea": sea,
    "rail_far": rail_far,
    "track_bed": track_bed,
    "stall": stall,
    "daylight": daylight,
    "dropped_halter": dropped_halter,
    "hoof_mark": hoof_mark,
}


def build(p):
    return KINDS[p["kind"]](p)
