import math

import numpy as np

import meshkit as mk
from fill import cap

WHEEL = (0.70, 0.36, 0.52)
WHEEL_RADIUS = 0.39
GAUGE = (-0.36, 0.30, 0.98)
STATUS_LAMP = (-0.58, 0.30, 0.98)
DIAL_SWEEP = 60.0


def unit(vector):
    vector = np.asarray(vector, dtype=float)
    return vector / np.linalg.norm(vector)


def rod(mesh, material, a, b, radius, sections=6, end=None):
    return mesh.tube(material, [a, b], [radius, radius if end is None else end], sections)


def path_rod(mesh, material, path, radius, sections=6):
    return mesh.tube(material, path, [radius] * len(path), sections)


def loft(mesh, material, rings):
    rings = [np.asarray(ring, dtype=float) for ring in rings]
    centre = np.mean([ring.mean(axis=0) for ring in rings], axis=0)
    count = len(rings[0])
    triangles = []
    for here, there in zip(rings, rings[1:]):
        for i in range(count):
            j = (i + 1) % count
            triangles += [(here[i], here[j], there[j]), (here[i], there[j], there[i])]
    if count > 4:
        triangles += cap(rings[-1]) + cap(rings[0][::-1])
    else:
        for i in range(1, count - 1):
            triangles.append((rings[0][0], rings[0][i + 1], rings[0][i]))
            triangles.append((rings[-1][0], rings[-1][i], rings[-1][i + 1]))
    triangles = np.array(triangles)
    a, b, c = triangles[:, 0] - centre, triangles[:, 1] - centre, triangles[:, 2] - centre
    if float(np.sum(a * np.cross(b, c))) < 0:
        triangles = triangles[:, ::-1]
    return mesh.add(material, triangles)


def circle(centre, axis, radius, sides, turn=0.0):
    axis = unit(axis)
    helper = np.array([0.0, 0.0, 1.0]) if abs(axis[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
    side = unit(np.cross(axis, helper))
    lift = np.cross(axis, side)
    angles = [turn + 2.0 * math.pi * i / sides for i in range(sides)]
    return [np.array(centre, dtype=float) + radius * (math.cos(a) * side + math.sin(a) * lift) for a in angles]


def lathe(mesh, material, base, axis, profile, sides=10):
    axis = unit(axis)
    return loft(mesh, material, [circle(np.array(base, dtype=float) + axis * along, axis, radius, sides) for along, radius in profile])


def disc(mesh, material, centre, axis, radius, thickness, sides=10):
    return lathe(mesh, material, centre, axis, ((-thickness / 2, radius), (thickness / 2, radius)), sides)


def torus(mesh, material, centre, axis, radius, thickness, sides=16, section=6):
    axis = unit(axis)
    centre = np.array(centre, dtype=float)
    rings = []
    for point in circle(centre, axis, radius, sides):
        out = unit(point - centre)
        rings.append([point + thickness * (math.cos(a) * out + math.sin(a) * axis) for a in (2.0 * math.pi * k / section for k in range(section))])
    triangles = []
    for index in range(sides):
        here, there = rings[index], rings[(index + 1) % sides]
        for k in range(section):
            j = (k + 1) % section
            triangles += [(here[k], there[j], here[j]), (here[k], there[k], there[j])]
    triangles = np.array(triangles)
    probe = triangles[0]
    normal = np.cross(probe[1] - probe[0], probe[2] - probe[0])
    middle = probe.mean(axis=0)
    spine = centre + radius * unit((middle - centre) - axis * np.dot(middle - centre, axis))
    if np.dot(normal, middle - spine) < 0:
        triangles = triangles[:, ::-1]
    return mesh.add(material, triangles)


def octagon(half_width, z0, z1, chamfer, y):
    w = half_width
    flat = ((-w + chamfer, z0), (w - chamfer, z0), (w, z0 + chamfer), (w, z1 - chamfer), (w - chamfer, z1), (-w + chamfer, z1), (-w, z1 - chamfer), (-w, z0 + chamfer))
    return [(x, y, z) for x, z in flat]


def slab(mesh, material, half_width, z0, z1, half_depth, chamfer, at=(0.0, 0.0, 0.0)):
    inset = chamfer * 0.6
    rings = [
        octagon(half_width - inset, z0 + inset, z1 - inset, chamfer, -half_depth),
        octagon(half_width, z0, z1, chamfer, -half_depth + chamfer),
        octagon(half_width, z0, z1, chamfer, half_depth - chamfer),
        octagon(half_width - inset, z0 + inset, z1 - inset, chamfer, half_depth),
    ]
    return loft(mesh, material, [np.array(ring) + np.array(at) for ring in rings])


def bolts(mesh, material, points, axis, radius=0.012, sides=4):
    for point in points:
        lathe(mesh, material, point, axis, ((0.0, radius), (radius * 0.9, radius * 0.7)), sides)


def lantern(part):
    mesh = mk.Mesh()
    up = (0, 0, 1)
    origin = (0, 0, 0)
    lathe(mesh, "brass", origin, up, ((0.0, 0.058), (0.008, 0.064), (0.018, 0.056)), 10)
    lathe(mesh, "brass", origin, up, ((0.019, 0.050), (0.032, 0.064), (0.052, 0.064), (0.068, 0.046)), 10)
    lathe(mesh, "iron", origin, up, ((0.069, 0.034), (0.077, 0.030)), 10)
    lathe(mesh, "brass", origin, up, ((0.078, 0.020), (0.090, 0.014)), 8)
    torus(mesh, "brass", (0, 0, 0.082), up, 0.053, 0.006, 12, 4)
    torus(mesh, "brass", (0, 0, 0.176), up, 0.053, 0.006, 12, 4)
    for index in range(4):
        angle = math.radians(45 + 90 * index)
        x, y = math.cos(angle), math.sin(angle)
        path_rod(mesh, "brass", [(0.047 * x, 0.047 * y, 0.064), (0.056 * x, 0.056 * y, 0.092), (0.056 * x, 0.056 * y, 0.168), (0.046 * x, 0.046 * y, 0.190)], 0.0048, 4)
    lathe(mesh, "brass", origin, up, ((0.180, 0.046), (0.188, 0.066), (0.194, 0.064), (0.212, 0.030)), 10)
    lathe(mesh, "iron", origin, up, ((0.213, 0.026), (0.232, 0.026)), 10)
    lathe(mesh, "brass", origin, up, ((0.233, 0.038), (0.240, 0.036), (0.250, 0.012)), 10)
    bail = [(0, -0.062, 0.188), (0, -0.064, 0.232), (0, -0.045, 0.272), (0, -0.018, 0.280), (0, 0.018, 0.280), (0, 0.045, 0.272), (0, 0.064, 0.232), (0, 0.062, 0.188)]
    path_rod(mesh, "iron", bail, 0.0045, 4)
    rod(mesh, "timber", (0, -0.036, 0.280), (0, 0.036, 0.280), 0.0115, 6)
    for side in (-1, 1):
        disc(mesh, "brass", (0, side * 0.061, 0.188), (0, 1, 0), 0.010, 0.012, 8)
    return mesh


def flame(part):
    mesh = mk.Mesh()
    lathe(mesh, "flame", (0, 0, 0.091), (0, 0, 1), ((0.0, 0.006), (0.010, 0.015), (0.026, 0.012), (0.044, 0.006), (0.056, 0.003)), 6)
    return mesh


SHUTTER_ARC = (80.0, 280.0)
SHUTTER_RIBS = (0.2, 0.5, 0.8)
SHUTTER_HEIGHTS = ((0.065, 0.0030), (0.069, 0.0034), (0.073, 0.0), (0.118, 0.0), (0.163, 0.0), (0.167, 0.0030), (0.171, 0.0026))
SHUTTER_DENTS = ((0.31, 0.105, 0.0016), (0.66, 0.14, 0.0012), (0.88, 0.09, 0.0014))


def shutter(part):
    parts = sorted({index / 12 for index in range(13)} | {rib + side * 0.022 for rib in SHUTTER_RIBS for side in (-1, 0, 1)})

    def out(share, height, lip):
        rib = max(0.0, 1.0 - min(abs(share - rib) for rib in SHUTTER_RIBS) / 0.022) * 0.0026
        dent = sum(deep * math.exp(-(((share - at) / 0.09) ** 2) - ((height - up) / 0.022) ** 2) for at, up, deep in SHUTTER_DENTS)
        return 0.0755 + rib + lip - dent

    def point(share, radius, height):
        turn = math.radians(SHUTTER_ARC[0] + (SHUTTER_ARC[1] - SHUTTER_ARC[0]) * share)
        return (radius * math.cos(turn), radius * math.sin(turn), height)

    body, lips = [], []
    for near, far in zip(parts, parts[1:]):
        for (low, low_lip), (high, high_lip) in zip(SHUTTER_HEIGHTS, SHUTTER_HEIGHTS[1:]):
            a, b = point(near, out(near, low, low_lip), low), point(far, out(far, low, low_lip), low)
            c, d = point(far, out(far, high, high_lip), high), point(near, out(near, high, high_lip), high)
            (lips if low_lip or high_lip else body).extend([(a, b, c), (a, c, d)])
        bottom, top = SHUTTER_HEIGHTS[0], SHUTTER_HEIGHTS[-1]
        a, b = point(near, 0.0725, bottom[0]), point(far, 0.0725, bottom[0])
        c, d = point(far, 0.0725, top[0]), point(near, 0.0725, top[0])
        body.extend([(b, a, d), (b, d, c)])
        lips.extend([(point(near, out(near, top[0], top[1]), top[0]), point(far, out(far, top[0], top[1]), top[0]), c), (point(near, out(near, top[0], top[1]), top[0]), c, d)])
        lips.extend([(point(far, out(far, bottom[0], bottom[1]), bottom[0]), point(near, out(near, bottom[0], bottom[1]), bottom[0]), a), (point(far, out(far, bottom[0], bottom[1]), bottom[0]), a, b)])
    for share, flip in ((parts[0], False), (parts[-1], True)):
        for (low, low_lip), (high, high_lip) in zip(SHUTTER_HEIGHTS, SHUTTER_HEIGHTS[1:]):
            a, b = point(share, 0.0725, low), point(share, out(share, low, low_lip), low)
            c, d = point(share, out(share, high, high_lip), high), point(share, 0.0725, high)
            body.extend([(a, c, b), (a, d, c)] if flip else [(a, b, c), (a, c, d)])
    mesh = mk.Mesh()
    mesh.add("rust", body)
    mesh.add("brass", lips)
    return mesh


def cylinder_fins(mesh, x):
    up = (0, 0, 1)
    lathe(mesh, "iron", (x, 0, 0), up, ((0.44, 0.12), (0.90, 0.12)), 8)
    for index in range(6):
        radius = 0.185 if index % 5 else 0.170
        disc(mesh, "iron", (x, 0, 0.51 + 0.066 * index), up, radius, 0.022, 8)
    lathe(mesh, "iron", (x, 0, 0), up, ((0.895, 0.15), (0.915, 0.16), (0.975, 0.13), (0.99, 0.08)), 8)
    bolts(mesh, "rust", [(x + 0.10 * a, 0.10 * b, 0.98) for a in (-1, 1) for b in (-1, 1)], up, 0.018)
    lathe(mesh, "dial", (x, 0.02, 0), up, ((0.98, 0.022), (1.04, 0.018)), 8)
    rod(mesh, "brass", (x, 0.02, 1.035), (x, 0.02, 1.07), 0.008)


def generator(part):
    mesh = mk.Mesh()
    up = (0, 0, 1)
    for y in (-0.34, 0.34):
        mesh.box("iron", (1.96, 0.09, 0.085), (0.0, y, 0.043))
    for x in (-0.83, 0.02, 0.86):
        mesh.box("iron", (0.09, 0.66, 0.05), (x, 0.0, 0.047))
    case = [(-0.23, 0.10), (0.23, 0.10), (0.23, 0.34), (0.15, 0.46), (-0.15, 0.46), (-0.23, 0.34)]
    mesh.extrude("iron", case, 0.46, "x", (-0.02, 0.0, 0.0))
    for x in (-0.035, 0.455):
        disc(mesh, "rust", (x, 0.0, 0.28), (1, 0, 0), 0.13, 0.04, 12)
        bolts(mesh, "iron", [(x, 0.09 * math.cos(a), 0.28 + 0.09 * math.sin(a)) for a in (0.8, 3.9)], (-1 if x < 0 else 1, 0, 0), 0.016)
    mesh.box("rust", (0.36, 0.018, 0.17), (0.215, 0.234, 0.225))
    mesh.box("iron", (0.27, 0.014, 0.09), (0.215, 0.247, 0.225))
    bolts(mesh, "brass", [(x, 0.243, z) for x in (0.06, 0.37) for z in (0.165, 0.285)], (0, 1, 0), 0.014)
    for x in (0.03, 0.14, 0.29, 0.40):
        rod(mesh, "iron", (x, 0.236, 0.335), (x, 0.158, 0.462), 0.014, 4)
    cylinder_fins(mesh, 0.22)
    path_rod(mesh, "rust", [(0.22, -0.08, 0.93), (0.22, -0.26, 0.93), (0.30, -0.33, 0.96), (0.38, -0.34, 1.03)], 0.042, 6)
    lathe(mesh, "rust", (0.38, -0.34, 1.02), up, ((0.0, 0.045), (0.03, 0.082), (0.23, 0.082), (0.27, 0.035)), 10)
    path_rod(mesh, "rust", [(0.38, -0.34, 1.28), (0.38, -0.34, 1.40), (0.46, -0.34, 1.46)], 0.032, 7)
    wx, wy, wz = WHEEL
    pedestal = [(-0.17, 0.085), (0.17, 0.085), (0.07, 0.56), (-0.07, 0.56)]
    mesh.extrude("iron", pedestal, 0.16, "yp", (wx, -0.02, 0.0))
    disc(mesh, "iron", (wx, 0.06, wz), (0, 1, 0), 0.085, 0.20, 10)
    rod(mesh, "rust", (wx, 0.15, wz), (wx, wy + 0.02, wz), 0.028, 8)
    rod(mesh, "rust", (0.45, 0.0, 0.30), (wx, 0.02, 0.44), 0.035, 8)
    belt_y = 0.245
    drive, driven = (wx, wz, 0.115), (-0.32, 0.29, 0.10)
    for x, z, radius in (drive, driven):
        disc(mesh, "rust", (x, belt_y, z), (0, 1, 0), radius, 0.07, 10)
    for sign in (-1, 1):
        path_rod(mesh, "timber", [(drive[0], belt_y, drive[1] + sign * (drive[2] + 0.016)), (driven[0], belt_y, driven[1] + sign * (driven[2] + 0.016))], 0.022, 4)
    lathe(mesh, "iron", (-0.32, -0.20, 0.29), (0, 1, 0), ((0.0, 0.11), (0.04, 0.165), (0.33, 0.165), (0.37, 0.12), (0.40, 0.05)), 8)
    for y in (-0.08, 0.08):
        disc(mesh, "rust", (-0.32, y, 0.29), (0, 1, 0), 0.172, 0.018, 10)
    mesh.box("iron", (0.30, 0.30, 0.09), (-0.32, -0.02, 0.11))
    drum = (-0.82, 0.02, 0.33)
    for offset in (-0.15, 0.15):
        disc(mesh, "iron", (drum[0], drum[1] + offset, drum[2]), (0, 1, 0), 0.215, 0.025, 12)
        disc(mesh, "rust", (drum[0], drum[1] + offset * 1.12, drum[2]), (0, 1, 0), 0.06, 0.02, 8)
    lathe(mesh, "iron", (drum[0], drum[1] - 0.138, drum[2]), (0, 1, 0), [(0.0, 0.11)] + [(0.012 + 0.0276 * k, 0.168 if k % 2 == 0 else 0.135) for k in range(10)] + [(0.276, 0.11)], 10)
    for offset in (-0.19, 0.19):
        mesh.extrude("iron", [(-0.09, 0.085), (0.09, 0.085), (0.03, 0.34), (-0.03, 0.34)], 0.03, "yp", (drum[0], drum[1] + offset - 0.015, 0.0))
    path_rod(mesh, "iron", [(-0.90, 0.13, 0.46), (-0.95, 0.30, 0.36), (-0.93, 0.40, 0.10), (-0.70, 0.43, 0.025), (-0.40, 0.45, 0.02)], 0.018, 6)
    path_rod(mesh, "iron", [(-0.40, -0.20, 0.36), (-0.56, -0.24, 0.55), (-0.72, -0.12, 0.60), (-0.82, 0.02, 0.50)], 0.018, 6)
    lathe(mesh, "iron", (-0.86, -0.13, 1.03), (1, 0, 0), ((0.0, 0.12), (0.04, 0.175), (0.62, 0.175), (0.66, 0.12)), 12)
    for x in (-0.74, -0.34):
        disc(mesh, "rust", (x, -0.13, 1.03), (1, 0, 0), 0.183, 0.02, 10)
        mesh.box("iron", (0.05, 0.22, 0.05), (x, -0.13, 0.84))
        for y in (-0.22, -0.04):
            mesh.box("iron", (0.04, 0.035, 0.74), (x, y, 0.46))
    lathe(mesh, "brass", (-0.55, -0.13, 1.20), up, ((0.0, 0.035), (0.05, 0.035), (0.055, 0.055), (0.095, 0.03)), 8)
    path_rod(mesh, "brass", [(-0.22, -0.10, 0.91), (-0.12, -0.02, 0.80), (0.02, 0.03, 0.84), (0.12, 0.02, 0.90)], 0.012, 5)
    mesh.box("iron", (0.60, 0.044, 0.32), (-0.45, 0.262, 0.98))
    for x in (-0.70, -0.20):
        mesh.box("iron", (0.045, 0.045, 0.80), (x, 0.28, 0.47))
    bolts(mesh, "brass", [(x, 0.286, z) for x in (-0.72, -0.18) for z in (0.855, 1.105)], (0, 1, 0), 0.013)
    gx, gy, gz = GAUGE
    disc(mesh, "dial", (gx, gy - 0.008, gz), (0, 1, 0), 0.128, 0.02, 16)
    torus(mesh, "brass", (gx, gy + 0.004, gz), (0, 1, 0), 0.134, 0.016, 14, 4)
    for index in range(7):
        theta = math.radians(-DIAL_SWEEP + index * DIAL_SWEEP / 3)
        out = np.array([-math.sin(theta), 0.0, math.cos(theta)])
        wide = 0.011 if index % 3 == 0 else 0.006
        material = "enamel" if index < 2 else "iron"
        rod(mesh, material, np.array((gx, gy + 0.006, gz)) + out * 0.074, np.array((gx, gy + 0.006, gz)) + out * 0.112, wide / 2 + 0.001, 4)
    for index in range(5):
        a, b = (math.radians(-DIAL_SWEEP + (index + k) * DIAL_SWEEP / 9) for k in (0, 1))
        rod(mesh, "enamel", (gx + 0.095 * math.sin(-a), gy + 0.007, gz + 0.095 * math.cos(a)), (gx + 0.095 * math.sin(-b), gy + 0.007, gz + 0.095 * math.cos(b)), 0.012, 4)
    sx, sy, sz = STATUS_LAMP
    torus(mesh, "brass", (sx, sy - 0.006, sz), (0, 1, 0), 0.034, 0.010, 10, 4)
    disc(mesh, "iron", (sx, sy - 0.016, sz), (0, 1, 0), 0.036, 0.012, 8)
    return mesh


def flywheel(part):
    mesh = mk.Mesh()
    axis = (0, 1, 0)
    torus(mesh, "iron", (0, 0, 0), axis, WHEEL_RADIUS - 0.045, 0.048, 18, 4)
    disc(mesh, "iron", (0, 0, 0), axis, 0.085, 0.11, 10)
    disc(mesh, "brass", (0, 0.065, 0), axis, 0.035, 0.03, 8)
    for index in range(5):
        a = 2.0 * math.pi * index / 5
        path = [(0.06 * math.sin(a), 0, 0.06 * math.cos(a)), (0.19 * math.sin(a + 0.16), 0, 0.19 * math.cos(a + 0.16)), (0.33 * math.sin(a), 0, 0.33 * math.cos(a))]
        mesh.tube("iron", path, [0.034, 0.024, 0.028], 5)
    mesh.box("rust", (0.09, 0.04, 0.035), (0.0, 0.05, WHEEL_RADIUS - 0.045))
    return mesh


def needle(part):
    mesh = mk.Mesh()
    flat = [(-0.014, -0.030), (0.014, -0.030), (0.011, 0.0), (0.0025, 0.104), (-0.0025, 0.104), (-0.011, 0.0)]
    loft(mesh, "iron", [[(x, y, z) for x, z in flat] for y in (0.012, 0.019)])
    disc(mesh, "brass", (0, 0.022, 0), (0, 1, 0), 0.018, 0.008, 10)
    return mesh


def status_lamp(part):
    mesh = mk.Mesh()
    lathe(mesh, "lamp", (0, -0.006, 0), (0, 1, 0), ((0.0, 0.025), (0.014, 0.022), (0.024, 0.010)), 10)
    return mesh


def fuel_can(part):
    mesh = mk.Mesh()
    slab(mesh, "enamel", 0.168, 0.0, 0.365, 0.082, 0.03)
    for y in (-0.0825, 0.0825):
        out = 1 if y > 0 else -1
        for sign in (-1, 1):
            a = np.array((-0.11, y, 0.18 - sign * 0.11))
            b = np.array((0.11, y, 0.18 + sign * 0.11))
            lift = np.array((0.0, out * 0.001 * (sign + 1), 0.0))
            mesh.tube("enamel", [a + lift, a * 0.9 + b * 0.1 + lift + (0, out * 0.006, 0), a * 0.1 + b * 0.9 + lift + (0, out * 0.006, 0), b + lift], [0.008, 0.012, 0.012, 0.008], 4)
        frame = [(-0.135, 0.045), (0.135, 0.045), (0.135, 0.315), (-0.135, 0.315)]
        for i in range(4):
            (x0, z0), (x1, z1) = frame[i], frame[(i + 1) % 4]
            rod(mesh, "enamel", (x0, y, z0), (x1, y, z1), 0.006, 4)
    seam = [(-0.14, 0.001), (0.14, 0.001), (0.171, 0.032), (0.171, 0.333), (0.14, 0.364), (-0.14, 0.364), (-0.171, 0.333), (-0.171, 0.032)]
    for i in range(len(seam)):
        (x0, z0), (x1, z1) = seam[i], seam[(i + 1) % len(seam)]
        rod(mesh, "iron", (x0, 0, z0), (x1, 0, z1), 0.006, 4)
    for y in (-0.068, 0.068):
        rod(mesh, "rust", (-0.13, y, 0.006), (0.13, y, 0.006), 0.012, 4)
    torus(mesh, "rust", (0.118, 0, 0.358), (0.45, 0, 1), 0.043, 0.007, 8, 3)
    for y in (-0.028, 0.0, 0.028):
        path_rod(mesh, "enamel", [(-0.135, y, 0.355), (-0.108, y, 0.43), (0.048, y, 0.43), (0.075, y, 0.355)], 0.0095, 6)
    lathe(mesh, "enamel", (0.115, 0, 0.345), (0.45, 0, 1), ((0.0, 0.042), (0.038, 0.032), (0.062, 0.030)), 10)
    lathe(mesh, "iron", (0.142, 0, 0.405), (0.45, 0, 1), ((0.0, 0.037), (0.024, 0.037), (0.028, 0.02)), 8)
    return mesh


def cage(part):
    mesh = mk.Mesh()
    front, back, side = 1.20, -1.28, 1.31
    mesh.box("tread", (front - back, 2 * side, 0.05), ((front + back) / 2, 0.0, 0.0))
    for x in (back, front):
        for y in (-side, side):
            mesh.box("yellow", (0.09, 0.09, 2.12), (x, y, 1.07))
            mesh.box("rust", (0.13, 0.13, 0.025), (x, y, 0.038))
            bolts(mesh, "iron", [(x + 0.05 * (1 if x < 0 else -1), y - 0.05 * np.sign(y), z) for z in (1.6,)], (1 if x < 0 else -1, 0, 0), 0.018)
    for y in (-side, side):
        mesh.box("yellow", (front - back - 0.09, 0.07, 0.09), ((front + back) / 2, y, 2.09))
        mesh.box("rust", (front - back - 0.09, 0.035, 0.06), ((front + back) / 2, y, 1.05))
        mesh.box("rust", (front - back - 0.09, 0.02, 0.22), ((front + back) / 2, y, 0.14))
        count = 8
        for i in range(1, count + 1):
            x = back + (front - back) * i / (count + 1)
            mesh.box("rust", (0.028, 0.028, 1.87), (x, y, 1.135))
    for x, material in ((back, "yellow"), (front, "yellow")):
        mesh.box(material, (0.07, 2 * side - 0.09, 0.11), (x, 0.0, 2.075))
    mesh.box("rust", (0.035, 2 * side - 0.09, 0.06), (back, 0.0, 1.05))
    mesh.box("rust", (0.02, 2 * side - 0.09, 0.22), (back, 0.0, 0.14))
    for i in range(1, 10):
        y = -side + 2 * side * i / 10
        mesh.box("rust", (0.028, 0.028, 1.84), (back, y, 1.12))
    hub = (0.0, 0.0, 1.97)
    for x in (back + 0.03, front - 0.03):
        for y in (-side + 0.03, side - 0.03):
            rod(mesh, "rust", (x, y, 2.12), (hub[0] + 0.05 * np.sign(x), 0.05 * np.sign(y), 1.99), 0.022, 5)
    disc(mesh, "iron", hub, (0, 0, 1), 0.11, 0.07, 10)
    torus(mesh, "iron", (0.0, 0.0, 2.10), (1, 0, 0), 0.12, 0.027, 12, 4)
    lathe(mesh, "rust", (0.0, 0.0, 2.205), (0, 0, 1), ((0.0, 0.062), (0.05, 0.045)), 8)
    rod(mesh, "rust", (0.0, 0.0, 2.23), (0.0, 0.0, 2.60), 0.036, 6)
    for index in range(5):
        x = front + 0.085 + 0.032 * index
        y = -(side - 0.02 - 0.03 * (index % 2))
        rod(mesh, "rust", (x, y, 0.10), (x, y, 1.45), 0.015, 4)
    for z0, z1 in ((0.2, 0.75), (0.75, 1.3)):
        rod(mesh, "iron", (front + 0.075, 0.02 - side, z0), (front + 0.22, 0.05 - side, z1), 0.012, 4)
        rod(mesh, "iron", (front + 0.075, 0.052 - side, z1), (front + 0.22, 0.082 - side, z0), 0.012, 4)
    return mesh


def landing(part):
    mesh = mk.Mesh()
    front, side, roof = 1.20, 1.31, 2.5
    post = (front + 0.07, side - 0.005)
    mesh.box("timber", (0.11, 0.11, 2.14), (post[0], post[1], 1.07))
    path_rod(mesh, "iron", [(post[0] + 0.04, post[1], 2.09), (post[0] + 0.19, post[1] - 0.05, 2.12), (post[0] + 0.22, post[1] - 0.08, 2.06)], 0.018, 5)
    bell = (post[0] + 0.22, post[1] - 0.08, 1.84)
    lathe(mesh, "brass", bell, (0, 0, 1), ((0.0, 0.115), (0.033, 0.095), (0.085, 0.078), (0.16, 0.066), (0.20, 0.032)), 8)
    torus(mesh, "iron", (bell[0], bell[1], 2.062), (1, 0, 0), 0.028, 0.009, 6, 3)
    path_rod(mesh, "wrap", [(bell[0], bell[1], 1.84), (bell[0] - 0.02, bell[1] + 0.02, 1.50), (post[0] + 0.07, post[1] - 0.02, 1.20)], 0.010, 4)
    lathe(mesh, "iron", (bell[0], bell[1], 1.805), (0, 0, 1), ((0.0, 0.026), (0.03, 0.022)), 6)
    mesh.box("void", (2.62, 2.70, 0.02), (-0.04, 0.0, roof - 0.02))
    for y in (-1.27, 1.27):
        mesh.box("timber", (2.86, 0.17, 0.15), (-0.04, y, roof - 0.085))
    for x in (-1.38, 1.30):
        mesh.box("timber", (0.16, 2.36, 0.14), (x, 0.0, roof - 0.09))
    for y in (-0.42, 0.42):
        rod(mesh, "rust", (-1.36, y, 0.0), (-1.36, y, roof - 0.03), 0.035, 5)
    return mesh


def gate(part):
    mesh = mk.Mesh()
    x, side = 1.34, 1.18
    for z in (0.16, 1.12):
        mesh.box("yellow", (0.05, 2 * side, 0.09), (x, 0.0, z))
    count = 11
    for index in range(count):
        y = -side + 0.05 + (2 * side - 0.1) * index / (count - 1)
        mesh.box("rust", (0.026, 0.026, 1.2), (x + 0.04, y, 0.66))
    rod(mesh, "iron", (x, -side + 0.1, 0.22), (x, side - 0.1, 1.06), 0.014, 4)
    return mesh


def crank(part):
    mesh = mk.Mesh()
    post, axle = 1.325, (1.47, 1.22, 0.94)
    mesh.box("iron", (0.02, 0.19, 0.46), (post + 0.01, 1.285, 0.94))
    bolts(mesh, "rust", [(post + 0.02, 1.355, z) for z in (0.76, 1.12)], (1, 0, 0), 0.014)
    mesh.box("rust", (0.12, 0.17, 0.32), (post + 0.075, axle[1], axle[2]))
    lathe(mesh, "iron", (post + 0.135, axle[1], axle[2]), (1, 0, 0), ((0.0, 0.06), (0.012, 0.05)), 10)
    tilted = [(axle[0] + 0.012, axle[1] + 0.04, axle[2] + 0.155), (axle[0] + 0.012, axle[1] + 0.075, axle[2] + 0.07)]
    rod(mesh, "iron", tilted[0], tilted[1], 0.011, 4)
    rod(mesh, "iron", (post + 0.075, 1.36, axle[2] + 0.02), (post + 0.075, 1.29, axle[2] + 0.02), 0.03, 8)
    path_rod(mesh, "iron", [(post + 0.075, 1.36, axle[2]), (post + 0.075, 1.37, 1.30), (post + 0.075, 1.37, 2.42)], 0.012, 5)
    return mesh


def crank_handle(part):
    mesh = mk.Mesh()
    radius = 0.24
    lathe(mesh, "iron", (-0.012, 0.0, 0.0), (1, 0, 0), ((0.0, 0.085), (0.02, 0.085)), 10)
    for index in range(10):
        angle = 2.0 * math.pi * index / 10
        mesh.box("iron", (0.02, 0.022, 0.022), (-0.002, 0.088 * math.cos(angle), 0.088 * math.sin(angle)))
    rod(mesh, "iron", (0.0, 0.0, 0.0), (0.085, 0.0, 0.0), 0.02, 8)
    mesh.box("iron", (0.018, 0.045, radius + 0.06), (0.075, 0.0, radius / 2.0))
    rod(mesh, "iron", (0.07, 0.0, radius), (0.215, 0.0, radius), 0.009, 6)
    lathe(mesh, "timber", (0.09, 0.0, radius), (1, 0, 0), ((0.0, 0.017), (0.03, 0.021), (0.09, 0.021), (0.115, 0.016)), 8)
    return mesh


def prop(part):
    mesh = mk.Mesh()
    half = 0.95
    loft(mesh, "timber", [circle((0.0, 0.0, z), (0, 0, 1), r, 8) for z, r in ((-half, 0.066), (-0.3, 0.07), (0.35, 0.064), (half, 0.068))])
    return mesh


def prop_set(part):
    mesh = mk.Mesh()
    under = 1.97
    mesh.box("timber", (0.2, 2.5, 0.12), (0.0, 0.0, under + 0.06))
    for side in (-1, 1):
        y = side * 1.12
        loft(mesh, "timber", [circle((0.0, y, z), (0, 0, 1), r, 8) for z, r in ((0.0, 0.08), (0.9, 0.076), (under, 0.07))])
        rod(mesh, "timber", (0.0, side * 1.1, 1.45), (0.0, side * 0.62, under + 0.02), 0.045, 6)
        mesh.box("timber", (0.24, 0.24, 0.05), (0.0, y, 0.025))
    return mesh


BUILDERS = {
    "lantern": lantern,
    "flame": flame,
    "shutter": shutter,
    "generator": generator,
    "flywheel": flywheel,
    "needle": needle,
    "status_lamp": status_lamp,
    "fuel_can": fuel_can,
    "cage": cage,
    "landing": landing,
    "gate": gate,
    "crank": crank,
    "crank_handle": crank_handle,
    "prop": prop,
    "prop_set": prop_set,
}


def build(part):
    return BUILDERS[part["name"]](part)
