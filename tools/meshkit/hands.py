import heapq
import math

import numpy as np

import meshkit as mk
import objects

CM = 0.01
MIN_AREA_CM2 = 0.03
FINGER_HEIGHTS = (3.05, 1.0, -0.98, -2.8)
FINGER_GIRTH = (1.0, 1.04, 0.98, 0.84)


def around(theta, rho, height):
    angle = math.radians(theta)
    return (rho * math.sin(angle), rho * math.cos(angle), height)


def chain(points, radii, blend):
    return (blend, [(points[i], points[i + 1], radii[i], radii[i + 1]) for i in range(len(points) - 1)])


def lerp(a, b, t):
    return tuple(a[i] + (b[i] - a[i]) * t for i in range(3))


def smooth_min(a, b, k):
    if k <= 0.0:
        return np.minimum(a, b)
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0.0, 1.0)
    return b + (a - b) * h - k * h * (1.0 - h)


def capsule(grid, a, b, radius_a, radius_b):
    a = np.array(a, dtype=float)
    axis = np.array(b, dtype=float) - a
    squared = float(axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]) or 1.0
    px, py, pz = grid[0] - a[0], grid[1] - a[1], grid[2] - a[2]
    t = np.clip((px * axis[0] + py * axis[1] + pz * axis[2]) / squared, 0.0, 1.0)
    dx, dy, dz = px - axis[0] * t, py - axis[1] * t, pz - axis[2] * t
    return np.sqrt(dx * dx + dy * dy + dz * dz) - (radius_a + (radius_b - radius_a) * t)


def field(groups, cell):
    ends = [(np.array(p, dtype=float), max(ra, rb)) for _, parts in groups for a, b, ra, rb in parts for p in (a, b)]
    low = np.min([p - r for p, r in ends], axis=0) - 2.0 * cell
    high = np.max([p + r for p, r in ends], axis=0) + 2.0 * cell
    counts = [int((high[i] - low[i]) / cell) + 2 for i in range(3)]
    axes = [low[i] + cell * np.arange(counts[i]) for i in range(3)]
    grid = np.meshgrid(*axes, indexing="ij")
    total = None
    for blend, parts in groups:
        one = None
        for a, b, radius_a, radius_b in parts:
            piece = capsule(grid, a, b, radius_a, radius_b)
            one = piece if one is None else smooth_min(one, piece, 0.25)
        total = one if total is None else smooth_min(total, one, blend)
    total[total == 0.0] = 1e-9
    return total, low


def surface_net(values, low, cell):
    inside = values < 0.0
    vertices = {}
    positions = []
    offsets = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    mixed = np.zeros(tuple(n - 1 for n in values.shape), dtype=int)
    for i, j, k in offsets:
        mixed += inside[i : values.shape[0] - 1 + i, j : values.shape[1] - 1 + j, k : values.shape[2] - 1 + k]
    for index in np.argwhere((mixed > 0) & (mixed < 8)):
        x, y, z = (int(v) for v in index)
        total = [0.0, 0.0, 0.0]
        count = 0
        for start in offsets:
            for axis in range(3):
                if start[axis]:
                    continue
                end = list(start)
                end[axis] = 1
                a = float(values[x + start[0], y + start[1], z + start[2]])
                b = float(values[x + end[0], y + end[1], z + end[2]])
                if (a < 0.0) != (b < 0.0):
                    t = min(max(a / (a - b), 0.12), 0.88)
                    for d in range(3):
                        total[d] += start[d] + (end[d] - start[d]) * t
                    count += 1
        vertices[(x, y, z)] = len(positions)
        positions.append([float(low[d]) + cell * ((x, y, z)[d] + total[d] / count) for d in range(3)])
    faces = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        head = [slice(None)] * 3
        tail = [slice(None)] * 3
        head[axis] = slice(None, -1)
        tail[axis] = slice(1, None)
        for index in np.argwhere(inside[tuple(head)] != inside[tuple(tail)]):
            corner = [int(value) for value in index]
            if corner[u] < 1 or corner[v] < 1:
                continue
            quad = []
            for du, dv in ((1, 1), (0, 1), (0, 0), (1, 0)):
                key = list(corner)
                key[u] -= du
                key[v] -= dv
                quad.append(vertices[tuple(key)])
            if not inside[tuple(corner)]:
                quad.reverse()
            faces += [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]]
    return positions, faces


def cross(a, b, c):
    ux, uy, uz = b[0] - a[0], b[1] - a[1], b[2] - a[2]
    vx, vy, vz = c[0] - a[0], c[1] - a[1], c[2] - a[2]
    return (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx)


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def add_quadric(into, other):
    for i in range(10):
        into[i] += other[i]


def error(q, p):
    x, y, z = p
    return (q[0] * x * x + 2 * q[1] * x * y + 2 * q[2] * x * z + 2 * q[3] * x + q[4] * y * y
            + 2 * q[5] * y * z + 2 * q[6] * y + q[7] * z * z + 2 * q[8] * z + q[9])


class Decimator:
    def __init__(self, positions, faces):
        self.positions = [tuple(p) for p in positions]
        self.faces = [list(f) for f in faces]
        self.live = len(self.faces)
        self.around = [set() for _ in self.positions]
        self.quadrics = [[0.0] * 10 for _ in self.positions]
        self.stamp = [0] * len(self.positions)
        for index, face in enumerate(self.faces):
            normal = cross(*(self.positions[i] for i in face))
            length = math.sqrt(dot(normal, normal)) or 1.0
            a, b, c = (n / length for n in normal)
            d = -dot((a, b, c), self.positions[face[0]])
            plane = [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d]
            for vertex in face:
                self.around[vertex].add(index)
                add_quadric(self.quadrics[vertex], plane)
        self.queue = []
        for a, b in sorted({tuple(sorted((f[i], f[(i + 1) % 3]))) for f in self.faces for i in range(3)}):
            self.offer(a, b)

    def offer(self, a, b):
        q = [self.quadrics[a][i] + self.quadrics[b][i] for i in range(10)]
        pa, pb = self.positions[a], self.positions[b]
        middle = tuple((pa[i] + pb[i]) / 2 for i in range(3))
        edge = sum((pa[i] - pb[i]) ** 2 for i in range(3))
        cost, place = min((error(q, p), n, p) for n, p in enumerate((middle, pa, pb)))[::2]
        heapq.heappush(self.queue, (cost + 0.02 * edge * edge, a, b, self.stamp[a], self.stamp[b], place))

    def neighbours(self, vertex):
        return {v for f in self.around[vertex] for v in self.faces[f]} - {vertex}

    def allowed(self, a, b, place, floor=MIN_AREA_CM2, turn=0.35):
        shared = self.around[a] & self.around[b]
        wings = {v for f in shared for v in self.faces[f]} - {a, b}
        if len(shared) != 2 or self.neighbours(a) & self.neighbours(b) != wings:
            return False
        for index in (self.around[a] | self.around[b]) - shared:
            before = [self.positions[v] for v in self.faces[index]]
            after = [place if v in (a, b) else self.positions[v] for v in self.faces[index]]
            old, new = cross(*before), cross(*after)
            size = math.sqrt(dot(new, new))
            old_size = math.sqrt(dot(old, old))
            if old_size < 2.0 * MIN_AREA_CM2:
                if size < old_size * 0.5:
                    return False
            elif size < 2.0 * floor or dot(old, new) < turn * old_size * size:
                return False
                return False
        return True

    def collapse(self, a, b, place):
        shared = self.around[a] & self.around[b]
        for index in shared:
            for vertex in self.faces[index]:
                self.around[vertex].discard(index)
            self.faces[index] = None
        for index in list(self.around[b]):
            self.faces[index] = [a if v == b else v for v in self.faces[index]]
            self.around[a].add(index)
        self.around[b] = set()
        self.positions[a] = place
        add_quadric(self.quadrics[a], self.quadrics[b])
        self.live -= len(shared)
        self.stamp[a] += 1
        self.stamp[b] += 1
        for other in sorted(self.neighbours(a)):
            self.offer(a, other)

    def size(self, face):
        normal = cross(*(self.positions[v] for v in face))
        return math.sqrt(dot(normal, normal)) / 2.0

    def clean(self):
        changed = True
        while changed:
            changed = False
            for index in range(len(self.faces)):
                face = self.faces[index]
                if face is None or self.size(face) >= MIN_AREA_CM2:
                    continue
                edges = sorted(
                    (sum((self.positions[a][i] - self.positions[b][i]) ** 2 for i in range(3)), a, b)
                    for a, b in ((face[i], face[(i + 1) % 3]) for i in range(3))
                )
                for _, a, b in edges:
                    middle = tuple((self.positions[a][i] + self.positions[b][i]) / 2 for i in range(3))
                    place = next((p for p in (middle, self.positions[a], self.positions[b]) if self.allowed(a, b, p, floor=0.0, turn=-0.2)), None)
                    if place:
                        self.collapse(a, b, place)
                        changed = True
                        break

    def run(self, target):
        while self.live > target and self.queue:
            _, a, b, stamp_a, stamp_b, place = heapq.heappop(self.queue)
            if stamp_a == self.stamp[a] and stamp_b == self.stamp[b] and self.allowed(a, b, place):
                self.collapse(a, b, place)
        self.clean()
        return np.array([[self.positions[v] for v in f] for f in self.faces if f is not None], dtype=float)


def skin(mesh, material, groups, cell, triangles):
    values, low = field(groups, cell)
    positions, faces = surface_net(values, low, cell)
    mesh.add(material, Decimator(positions, faces).run(triangles) * CM)


def finger(points, girth, blend):
    return chain(points, [1.18 * girth, 1.0 * girth, 0.92 * girth, 0.72 * girth], blend)


def cloth_tube(wrist, elbow, spans, around, radius):
    wrist, elbow = np.array(wrist, dtype=float), np.array(elbow, dtype=float)
    axis = elbow - wrist
    along = axis / math.sqrt(float(axis @ axis))
    helper = np.array([0.0, 0.0, 1.0]) if abs(along[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
    side = np.cross(along, helper)
    side /= math.sqrt(float(side @ side))
    lift = np.cross(along, side)
    angles = [2.0 * math.pi * index / around for index in range(around)]
    rings = [[wrist + axis * t + (side * math.cos(angle) + lift * math.sin(angle)) * radius(t, angle) for angle in angles] for t in spans]
    triangles = []
    for here, there in zip(rings, rings[1:]):
        for index in range(around):
            after = (index + 1) % around
            triangles += [(here[index], there[after], there[index]), (here[index], here[after], there[after])]
    first, last = np.mean(rings[0], axis=0), np.mean(rings[-1], axis=0)
    for index in range(around):
        after = (index + 1) % around
        triangles += [(first, rings[0][after], rings[0][index]), (last, rings[-1][index], rings[-1][after])]
    triangles = np.array(triangles)
    centre = triangles.reshape(-1, 3).mean(axis=0)
    a, b, c = triangles[:, 0] - centre, triangles[:, 1] - centre, triangles[:, 2] - centre
    return triangles if float(np.sum(a * np.cross(b, c))) > 0 else triangles[:, ::-1]


def wound(t, angle):
    if t <= WRAP_SPAN[0] or t >= WRAP_SPAN[1]:
        return WRAP_TUCKED
    part = (t - WRAP_SPAN[0]) / (WRAP_SPAN[1] - WRAP_SPAN[0])
    turn = part * WRAP_TURNS + angle / (2.0 * math.pi) + 0.11 * math.sin(3.0 * angle + 9.0 * part) + 0.07 * math.sin(11.0 * part)
    step = turn - math.floor(turn)
    loose = 0.14 * math.sin(2.0 * angle + 5.0 * part) * part
    return 2.9 + 0.45 * part + WRAP_STEP * (1.0 - step) ** 2.4 + loose


def folded(t, angle):
    if t <= SLEEVE_SPAN[0]:
        return SLEEVE_TUCKED
    part = (t - SLEEVE_SPAN[0]) / (SLEEVE_SPAN[1] - SLEEVE_SPAN[0])
    cuff = CUFF_THICK * math.exp(-((part - 0.07) / 0.05) ** 2) * (1.0 + 0.22 * math.sin(3.0 * angle + 1.0) + 0.12 * math.sin(7.0 * angle))
    hang = 0.55 * part * max(0.0, -math.sin(angle)) ** 2
    out = 3.75 + 1.7 * part ** 0.8 + cuff + hang
    for middle, slope, high, wide, towards in SLEEVE_FOLDS:
        along = part - middle - slope * math.sin(angle - towards)
        facing = max(0.0, math.cos((angle - towards) / 2.0)) ** 2
        out += high * facing * (math.exp(-((along / wide) ** 2)) - 0.55 * math.exp(-(((along - 1.5 * wide) / wide) ** 2)))
    return out + SEAM_HIGH * math.exp(-((math.remainder(angle - SEAM_AT, 2.0 * math.pi) / 0.16) ** 2))


WRAP_SPAN = (0.04, 0.6)
WRAP_TURNS = 2.2
WRAP_STEP = 0.62
WRAP_TUCKED = 2.3
SLEEVE_SPAN = (0.52, 1.3)
SLEEVE_TUCKED = 3.0
CUFF_THICK = 1.15
SEAM_AT = 2.2
SEAM_HIGH = 0.16
SLEEVE_FOLDS = (
    (0.2, 0.05, 0.71, 0.035, 0.6),
    (0.29, -0.07, 0.85, 0.045, 2.4),
    (0.41, 0.09, 1.05, 0.05, 4.4),
    (0.5, 0.03, 0.61, 0.03, 1.3),
    (0.6, -0.1, 1.19, 0.06, 3.3),
    (0.72, 0.07, 0.94, 0.05, 5.5),
    (0.82, -0.04, 1.02, 0.055, 0.9),
    (0.93, 0.08, 0.85, 0.05, 2.9),
)


def forearm(mesh, wrist, elbow, triangles):
    at = lambda t: lerp(wrist, elbow, t)
    skin(mesh, "flesh", [chain([at(-0.04), at(0.11)], [2.55, 2.3], 0.5)], 0.45, triangles // 10)
    wrap_rings = [WRAP_SPAN[0] - 0.012] + [WRAP_SPAN[0] + (WRAP_SPAN[1] - WRAP_SPAN[0]) * index / 7.0 for index in range(8)]
    mesh.add("wrap", cloth_tube(wrist, elbow, wrap_rings, 10, wound) * CM)
    sleeve_rings = [SLEEVE_SPAN[0] - 0.01] + [SLEEVE_SPAN[0] + 0.004 + (SLEEVE_SPAN[1] - SLEEVE_SPAN[0]) * (index / 11.0) ** 1.25 for index in range(12)]
    mesh.add("sleeve", cloth_tube(wrist, elbow, sleeve_rings, 12, folded) * CM)


def nail(mesh, at, along, out, length, width):
    along = np.array(along, dtype=float)
    out = np.array(out, dtype=float)
    out /= np.linalg.norm(out)
    along -= out * (along @ out)
    along /= np.linalg.norm(along)
    side = np.cross(out, along)
    shape = ((-0.5, -0.32), (-0.3, -0.5), (0.34, -0.42), (0.52, 0.0), (0.34, 0.42), (-0.3, 0.5), (-0.5, 0.32))
    rings = [
        [np.array(at) + along * (a * length * grow) + side * (b * width * grow) + out * height for a, b in shape]
        for height, grow in ((-0.25, 1.0), (0.08, 1.0), (0.2, 0.7))
    ]
    objects.loft(mesh, "nail", [np.array(ring) * CM for ring in rings])


def grip_nails(mesh, mirror):
    flip = lambda p: (p[0], p[1] * mirror, p[2])
    for height, girth in zip(FINGER_HEIGHTS, FINGER_GIRTH):
        a, b = around(166, 2.5, height - 0.3), around(222, 2.25, height - 0.4)
        mid = lerp(a, b, 0.55)
        out = np.array((mid[0], mid[1], 0.0)) / math.hypot(mid[0], mid[1])
        at = np.array(mid) + out * (0.86 * girth)
        nail(mesh, flip(at), flip([b[i] - a[i] for i in range(3)]), flip(out), 1.15, 1.05 * girth)
    a, b = (-1.8, -2.3, 4.7), (0.2, -2.9, 4.6)
    mid = lerp(a, b, 0.6)
    out = np.array((mid[0] * 0.35, mid[1], (mid[2] - 1.0) * 0.6))
    out /= np.linalg.norm(out)
    nail(mesh, flip(np.array(mid) + out * 0.93), flip([b[i] - a[i] for i in range(3)]), flip(out), 1.35, 1.15)


def knuckles(joints, girth):
    return [chain([joint, lerp(joint, (0.0, 0.0, joint[2]), 0.08)], [size * girth, size * girth * 0.9], 0.3) for joint, size in ((joints[0], 1.42), (joints[1], 1.16))]


def grip_hand(mirror):
    flip = lambda p: (p[0], p[1] * mirror, p[2])
    wrist = (-6.6, 4.6, -2.6)
    groups = []
    for height, girth in zip(FINGER_HEIGHTS, FINGER_GIRTH):
        joints = [around(28, 3.05, height), around(98, 2.75, height - 0.15), around(166, 2.5, height - 0.3), around(222, 2.25, height - 0.4)]
        groups.append(finger([flip(p) for p in joints], girth, 0.25))
        groups.extend(knuckles([flip(p) for p in joints], girth))
        root = lerp(wrist, (0.0, 2.0, height * 0.6), 0.2)
        groups.append(chain([flip(root), flip(joints[0])], [1.9, 1.3 * girth], 0.9))
    heel = chain([flip(wrist), flip((-1.4, 3.1, -2.2))], [2.55, 1.9], 0.9)
    thenar = chain([flip(wrist), flip((-3.4, 2.0, 2.6))], [2.4, 1.6], 0.9)
    thumb = chain([flip(p) for p in ((-3.4, 2.0, 2.6), (-3.3, -0.3, 4.4), (-1.8, -2.3, 4.7), (0.2, -2.9, 4.6))], [1.6, 1.3, 1.1, 0.82], 0.35)
    return flip(wrist), [heel, thenar, *groups, thumb]


def bail_arm(p):
    mesh = mk.Mesh()
    wrist, groups = grip_hand(1.0)
    fist = mk.Mesh()
    skin(fist, "flesh", groups, 0.32, int(p["hand_triangles"]))
    grip_nails(fist, 1.0)
    turn = mk.rotation_z(math.radians(float(p.get("twist", 0.0))))
    mesh.include(fist, turn)
    forearm(mesh, tuple(turn @ np.array(wrist)), (-26.0, -17.0, -19.0), int(p["arm_triangles"]))
    return mesh


def can_arm(p):
    mesh = mk.Mesh()
    wrist, groups = grip_hand(-1.0)
    skin(mesh, "flesh", groups, 0.32, int(p["hand_triangles"]))
    grip_nails(mesh, -1.0)
    forearm(mesh, wrist, (-13.0, 17.0, -17.0), int(p["arm_triangles"]))
    return mesh


def reach_arm(p):
    mesh = mk.Mesh()
    wrist = (0.0, 0.0, 0.0)
    groups = []
    ends = []
    for index, (y, length, girth) in enumerate(((2.75, 0.97, 1.0), (0.85, 1.05, 1.02), (-1.05, 0.99, 0.96), (-2.85, 0.82, 0.83))):
        spread = (y * 0.16, y * 0.26, y * 0.34)
        knuckle = (8.4 - 0.25 * index, y, 0.0)
        middle = (knuckle[0] + 3.9 * length, y + spread[0], -0.7 - 0.2 * index)
        distal = (middle[0] + 2.4 * length, y + spread[1], -1.7 - 0.45 * index)
        tip = (distal[0] + 1.9 * length, y + spread[2], -2.8 - 0.7 * index)
        groups.append(finger([knuckle, middle, distal, tip], girth, 0.25))
        groups.append(chain([(1.2, y * 0.45, 0.0), knuckle], [1.9, 1.25 * girth], 0.8))
        groups.append(chain([knuckle, (knuckle[0] + 0.2, y, 0.25)], [1.4 * girth, 1.2 * girth], 0.3))
        ends.append((distal, tip, girth))
    heel = chain([wrist, (3.0, -1.6, -0.3)], [2.5, 1.9], 0.9)
    thumb = chain([(1.6, 1.8, -0.6), (4.6, 4.4, -1.3), (7.4, 5.5, -2.0), (9.6, 5.7, -2.7)], [2.1, 1.45, 1.1, 0.8], 0.6)
    skin(mesh, "flesh", [heel, *groups, thumb], 0.32, int(p["hand_triangles"]))
    for distal, tip, girth in [*ends, ((7.4, 5.5, -2.0), (9.6, 5.7, -2.7), 1.15)]:
        along = [tip[i] - distal[i] for i in range(3)]
        out = (-along[2], 0.0, along[0])
        at = np.array(lerp(distal, tip, 0.6)) + np.array(out) / np.linalg.norm(out) * (0.86 * girth)
        nail(mesh, at, along, out, 1.2, 1.05 * girth)
    forearm(mesh, wrist, (-20.0, -18.0, -1.0), int(p["arm_triangles"]))
    return mesh


BUILDERS = {"bail_arm": bail_arm, "can_arm": can_arm, "reach_arm": reach_arm}


def build(part):
    return BUILDERS[part["pose"]](part)
