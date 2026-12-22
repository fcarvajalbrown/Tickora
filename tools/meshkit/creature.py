import math
import random

import numpy as np

import meshkit as mk


def point(x, y, z):
    return np.array([x, y, z], dtype=float)


def unit(vector):
    return vector / (np.linalg.norm(vector) or 1.0)


def outward_of(triangles):
    triangles = np.array(triangles, dtype=float)
    volume = np.einsum("ij,ij->", triangles[:, 0], np.cross(triangles[:, 1], triangles[:, 2]))
    return triangles if volume >= 0 else triangles[:, ::-1]


def loft(mesh, material, rng, rings, sides, jitter, turn=0.0, floor=-math.inf, roof=math.inf):
    def clamp(corner):
        corner[2] = min(max(corner[2], floor), roof)
        return corner

    shells = []
    for index, (centre, width, height) in enumerate(rings):
        shell = []
        for side in range(sides):
            angle = turn + 2.0 * math.pi * (side + 0.5 * (index % 2)) / sides
            grow = 1.0 + rng.uniform(-jitter, jitter)
            along = rng.uniform(-jitter, jitter) * 0.5 * min(width, height)
            shell.append(clamp(centre + point(along, width * grow * math.cos(angle), height * grow * math.sin(angle))))
        shells.append(shell)
    triangles = []
    for index in range(len(rings) - 1):
        for side in range(sides):
            step = (side + 1) % sides
            low, high = shells[index], shells[index + 1]
            if index % 2:
                triangles += [(low[side], low[step], high[side]), (low[step], high[step], high[side])]
            else:
                triangles += [(low[side], low[step], high[step]), (low[side], high[step], high[side])]
    first, last = clamp(rings[0][0].copy()), clamp(rings[-1][0].copy())
    for side in range(sides):
        step = (side + 1) % sides
        triangles.append((first, shells[0][step], shells[0][side]))
        triangles.append((last, shells[-1][side], shells[-1][step]))
    groups = {}
    for triangle in outward_of(triangles):
        lined = np.all(np.abs(triangle[:, 2] - floor) < 1e-9) or np.all(np.abs(triangle[:, 2] - roof) < 1e-9)
        groups.setdefault("maw" if lined else material, []).append(triangle)
    for name, group in groups.items():
        mesh.add(name, group)


def shard(mesh, material, rng, base, outward, radius, length, sides=3):
    outward = unit(outward)
    helper = point(0.0, 0.0, 1.0) if abs(outward[2]) < 0.9 else point(1.0, 0.0, 0.0)
    across = unit(np.cross(outward, helper))
    other = np.cross(outward, across)
    turn = rng.uniform(0.0, 2.0 * math.pi)
    ring = []
    for side in range(sides):
        angle = turn + 2.0 * math.pi * side / sides
        reach = radius * rng.uniform(0.7, 1.3)
        ring.append(base + across * (reach * math.cos(angle)) + other * (reach * math.sin(angle)))
    tip = base + outward * length + across * (radius * rng.uniform(-0.6, 0.6))
    triangles = [(ring[side], ring[(side + 1) % sides], tip) for side in range(sides)]
    triangles += [(ring[0], ring[side + 1], ring[side]) for side in range(1, sides - 1)]
    mesh.add(material, outward_of(triangles))


def slab(mesh, material, rng, base, outward, lean, width, height, thickness):
    outward = unit(outward)
    across = unit(np.cross(outward, lean))
    flat = unit(np.cross(across, outward))
    outline = [(-0.5, -0.3), (0.45, -0.3), (0.55, 0.45), (0.15, 1.0), (-0.2, 0.7), (-0.55, 0.35)]
    front, back = [], []
    for side, rise in outline:
        corner = base + across * (side * width * rng.uniform(0.8, 1.2)) + outward * (rise * height * rng.uniform(0.85, 1.15))
        front.append(corner + flat * (thickness / 2.0 + rng.uniform(-0.008, 0.008)))
        back.append(corner - flat * (thickness / 2.0))
    triangles = []
    for index in range(1, len(outline) - 1):
        triangles += [(front[0], front[index], front[index + 1]), (back[0], back[index + 1], back[index])]
    for index in range(len(outline)):
        step = (index + 1) % len(outline)
        triangles += [(front[index], back[index], back[step]), (front[index], back[step], front[step])]
    mesh.add(material, outward_of(triangles))


def prop(mesh, rng, foot, direction, length, radius):
    direction = unit(direction)
    end = foot + direction * length
    mesh.tube("timber", [list(foot), list(end)], [radius, radius * 0.92], 7)
    for _ in range(5):
        offset = point(rng.uniform(-1, 1), rng.uniform(-1, 1), rng.uniform(-1, 1))
        offset = unit(offset - direction * np.dot(offset, direction)) * radius * 0.55
        shard(mesh, "timber", rng, end + offset - direction * 0.02, direction, radius * 0.38, rng.uniform(0.05, 0.16))


def crust(mesh, rng, rings, count, radius, length, lean, low=0.1):
    for _ in range(count):
        index = rng.randrange(len(rings) - 1)
        blend = rng.random()
        centre = rings[index][0] * (1 - blend) + rings[index + 1][0] * blend
        width = rings[index][1] * (1 - blend) + rings[index + 1][1] * blend
        height = rings[index][2] * (1 - blend) + rings[index + 1][2] * blend
        angle = rng.uniform(low * math.pi, (1.0 - low) * math.pi)
        normal = point(0.0, math.cos(angle) / max(width, 1e-3), math.sin(angle) / max(height, 1e-3))
        base = centre + point(0.0, width * math.cos(angle), height * math.sin(angle)) * 0.9
        base[0] = centre[0]
        base[2] = centre[2] + height * math.sin(angle) * 0.9
        size = rng.uniform(0.6, 1.4)
        shard(mesh, "hide", rng, base, unit(normal) + lean, radius * size, length * size)


def torso(mesh, rng):
    shape = [(-0.24, -0.02, 0.13, 0.14), (-0.08, 0.02, 0.33, 0.26), (0.14, 0.03, 0.34, 0.27),
             (0.32, 0.03, 0.27, 0.24), (0.50, 0.08, 0.37, 0.31), (0.70, 0.14, 0.53, 0.38),
             (0.90, 0.17, 0.60, 0.40), (1.08, 0.09, 0.48, 0.32), (1.20, 0.02, 0.27, 0.2), (1.26, -0.02, 0.09, 0.07)]
    rings = [(point(x, 0.0, z), width, height) for x, z, width, height in shape]
    loft(mesh, "hide", rng, rings, 13, 0.14, math.pi / 2)
    crust(mesh, rng, rings, 130, 0.055, 0.075, point(-0.55, 0.0, 0.1))
    for index in range(9):
        x = -0.05 + 0.13 * index
        top = np.interp(x, [s[0] for s in shape], [s[1] + s[3] for s in shape])
        shard(mesh, "hide", rng, point(x, rng.uniform(-0.03, 0.03), top - 0.05), point(-0.5, rng.uniform(-0.15, 0.15), 1.0), 0.065, 0.13 + 0.07 * math.sin(math.pi * index / 8.0), 4)
    plates = [((0.92, 0.27, 0.45), (-0.2, 0.55, 1.0), 0.36, 0.24), ((0.62, -0.25, 0.40), (-0.35, -0.6, 1.0), 0.32, 0.22),
              ((0.80, -0.40, 0.33), (0.0, -0.9, 0.7), 0.24, 0.16), ((0.18, 0.14, 0.24), (-0.3, 0.4, 1.0), 0.24, 0.15)]
    for base, outward, width, height in plates:
        slab(mesh, "slate", rng, point(*base), point(*outward), point(1.0, 0.3, 0.0), width, height, 0.045)
    prop(mesh, rng, point(0.82, -0.14, 0.38), point(-0.55, -0.5, 0.75), 0.56, 0.062)
    prop(mesh, rng, point(0.52, 0.2, 0.28), point(-0.85, 0.35, 0.55), 0.62, 0.055)
    prop(mesh, rng, point(0.98, 0.22, 0.36), point(0.1, 0.75, 0.62), 0.34, 0.05)


def head(mesh, rng):
    shape = [(-0.14, 0.04, 0.16, 0.15), (0.02, 0.06, 0.23, 0.17), (0.17, 0.06, 0.22, 0.13), (0.30, 0.02, 0.14, 0.09), (0.41, 0.0, 0.095, 0.065), (0.475, -0.015, 0.005, 0.005)]
    rings = [(point(x, 0.0, z), width, height) for x, z, width, height in shape]
    loft(mesh, "hide", rng, rings, 10, 0.1, math.pi / 2, floor=-0.04)
    crust(mesh, rng, rings, 36, 0.04, 0.05, point(-0.6, 0.0, 0.2))
    loft(mesh, "maw", rng, [(point(-0.03, 0, -0.09), 0.13, 0.08), (point(0.03, 0, -0.09), 0.15, 0.09), (point(0.07, 0, -0.08), 0.08, 0.04)], 8, 0.1)
    for side in (-1.0, 1.0):
        for x, z, length in ((0.19, 0.17, 0.1), (0.10, 0.2, 0.15), (0.0, 0.2, 0.17)):
            shard(mesh, "hide", rng, point(x, side * 0.13, z), point(-0.7, side * 0.45, 0.7), 0.05, length, 4)
        shard(mesh, "hide", rng, point(0.29, side * 0.09, 0.095), point(0.75, side * 0.35, 0.15), 0.04, 0.085, 4)
        eye = point(0.348, side * 0.082, 0.062)
        loft(mesh, "eye", rng, [(eye + point(-0.012, 0, 0), 0.006, 0.005), (eye + point(0.004, 0, 0), 0.02, 0.012), (eye + point(0.016, 0, 0), 0.008, 0.006)], 6, 0.0)
        for x, y, drop in ((0.41, 0.03, 0.085), (0.375, 0.074, 0.11), (0.32, 0.095, 0.05), (0.27, 0.125, 0.075), (0.215, 0.15, 0.045), (0.16, 0.168, 0.06)):
            shard(mesh, "bone", rng, point(x, side * y, -0.045), point(0.08, side * 0.12, -1.0), 0.015, drop, 4)
    shard(mesh, "bone", rng, point(0.425, 0.0, -0.04), point(0.2, 0.0, -1.0), 0.012, 0.055, 4)
    for side in (-1.0, 1.0):
        shard(mesh, "slate", rng, point(0.39, side * 0.035, 0.04), point(0.6, side * 0.2, 0.75), 0.022, 0.045)


def jaw(mesh, rng):
    shape = [(-0.04, -0.03, 0.15, 0.07), (0.10, -0.075, 0.16, 0.065), (0.24, -0.08, 0.115, 0.05), (0.39, -0.06, 0.06, 0.03)]
    rings = [(point(x, 0.0, z), width, height) for x, z, width, height in shape]
    loft(mesh, "hide", rng, rings, 8, 0.1, math.pi / 2, roof=-0.028)
    loft(mesh, "maw", rng, [(point(0.04, 0, -0.026), 0.045, 0.01), (point(0.18, 0, -0.012), 0.055, 0.018), (point(0.31, 0, -0.022), 0.018, 0.006)], 6, 0.08)
    for side in (-1.0, 1.0):
        for x, y, z, rise in ((0.385, 0.028, -0.05, 0.08), (0.335, 0.07, -0.055, 0.045), (0.28, 0.092, -0.05, 0.09), (0.21, 0.12, -0.045, 0.04), (0.13, 0.14, -0.035, 0.06)):
            shard(mesh, "bone", rng, point(x, side * y, z), point(0.05, side * 0.1, 1.0), 0.014, rise, 4)
        shard(mesh, "hide", rng, point(0.06, side * 0.15, -0.09), point(-0.4, side * 0.5, -0.6), 0.045, 0.1)


def segment(mesh, rng, length, radii, joint, spurs, count):
    rings = [(point(length * t, 0.0, 0.0), radius, radius * 0.92) for t, radius in radii]
    loft(mesh, "hide", rng, rings, 9, 0.16)
    loft(mesh, "hide", rng, [(point(-joint * 0.75, 0, 0), joint * 0.45, joint * 0.45), (point(0.0, 0, 0), joint, joint), (point(joint * 0.75, 0, 0), joint * 0.55, joint * 0.55)], 7, 0.2, 0.4)
    crust(mesh, rng, rings, count, 0.04, 0.05, point(-0.6, 0.0, 0.0), -0.9)
    for t, size in spurs:
        radius = np.interp(t, [r[0] for r in radii], [r[1] for r in radii])
        shard(mesh, "hide", rng, point(length * t, 0.0, radius * 0.8), point(-0.75, 0.0, 0.65), size * 0.34, size, 4)


def paw(mesh, rng, size, toes):
    wrist = point(0.0, 0.0, 0.15 * size)
    loft(mesh, "hide", rng, [(point(-0.11 * size, 0, 0.075 * size), 0.06 * size, 0.05 * size), (point(0.0, 0, 0.11 * size), 0.13 * size, 0.1 * size),
                              (point(0.11 * size, 0, 0.065 * size), 0.15 * size, 0.06 * size)], 8, 0.15)
    loft(mesh, "hide", rng, [(point(0.0, 0, 0.1 * size), 0.1 * size, 0.08 * size), (wrist + point(0, 0, 0.02), 0.085 * size, 0.07 * size)], 7, 0.15)
    for spread in toes:
        root = point(0.09 * size, spread * size, 0.06 * size)
        knuckle = root + point(0.13 * size, spread * 0.55 * size, 0.035 * size)
        tip = knuckle + point(0.085 * size, spread * 0.25 * size, -0.05 * size)
        mesh.tube("hide", [list(root), list(knuckle), list(tip)], [0.055 * size, 0.05 * size, 0.026 * size], 5)
        shard(mesh, "slate", rng, tip, point(1.0, spread, -0.65), 0.024 * size, 0.13 * size)


def build(part):
    rng = random.Random(int(part.get("seed", 1)))
    mesh = mk.Mesh()
    kind = part["part"]
    if kind == "torso":
        torso(mesh, rng)
    elif kind == "head":
        head(mesh, rng)
    elif kind == "jaw":
        jaw(mesh, rng)
    elif kind == "arm":
        segment(mesh, rng, 0.62, [(0.0, 0.16), (0.18, 0.205), (0.48, 0.175), (0.8, 0.12), (1.0, 0.1)], 0.17, [(1.0, 0.2), (0.35, 0.11)], 24)
    elif kind == "forearm":
        segment(mesh, rng, 0.68, [(0.0, 0.11), (0.2, 0.165), (0.48, 0.155), (0.76, 0.1), (1.0, 0.08)], 0.125, [(0.02, 0.19), (0.25, 0.1)], 24)
    elif kind == "thigh":
        segment(mesh, rng, 0.55, [(0.0, 0.17), (0.25, 0.19), (0.6, 0.14), (1.0, 0.085)], 0.15, [(1.0, 0.11)], 16)
    elif kind == "shin":
        segment(mesh, rng, 0.55, [(0.0, 0.095), (0.3, 0.12), (0.65, 0.085), (1.0, 0.065)], 0.1, [(0.0, 0.1)], 10)
    elif kind == "hand":
        paw(mesh, rng, 1.25, (-0.11, -0.01, 0.1))
    elif kind == "foot":
        paw(mesh, rng, 0.92, (-0.09, 0.0, 0.09))
    else:
        raise ValueError(f"unknown creature part {kind!r}")
    return mesh
