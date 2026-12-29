import numpy as np
import openvdb


def unit(v):
    v = np.asarray(v, float)
    return v / max(np.linalg.norm(v), 1e-9)


def frame(axis, up):
    w = unit(axis)
    u = np.asarray(up, float)
    u = u - w * np.dot(u, w)
    if np.linalg.norm(u) < 1e-6:
        u = np.cross(w, (0.31, 0.95, 0.11))
    u = unit(u)
    return np.stack([u, np.cross(w, u), w])


def spline(points, count):
    points = np.asarray(points, float)
    padded = np.vstack([2 * points[0] - points[1], points, 2 * points[-1] - points[-2]])
    out = []
    for t in np.linspace(0, len(points) - 1 - 1e-9, count):
        i = int(t)
        f = t - i
        a, b, c, d = padded[i:i + 4]
        out.append(0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3))
    return np.array(out)


class Field:
    def __init__(self, low, high, step):
        self.low = np.asarray(low, float)
        self.step = step
        self.shape = np.ceil((np.asarray(high, float) - self.low) / step).astype(int) + 1
        self.values = np.full(self.shape, 1.0, np.float32)
        self.axes = [self.low[i] + step * np.arange(self.shape[i]) for i in range(3)]

    def region(self, low, high, pad):
        start = np.clip(np.floor((np.asarray(low) - pad - self.low) / self.step).astype(int), 0, self.shape)
        stop = np.clip(np.ceil((np.asarray(high) + pad - self.low) / self.step).astype(int) + 1, 0, self.shape)
        where = tuple(slice(a, b) for a, b in zip(start, stop))
        x, y, z = (self.axes[i][where[i]] for i in range(3))
        return where, x[:, None, None], y[None, :, None], z[None, None, :]

    def join(self, where, distance, k, carve):
        old = self.values[where]
        new = distance.astype(np.float32)
        if carve:
            old, new = -old, new
        if k > 0:
            h = np.clip(0.5 + 0.5 * (old - new) / k, 0, 1)
            mixed = old + (new - old) * h - k * h * (1 - h)
        else:
            mixed = np.minimum(old, new)
        self.values[where] = -mixed if carve else mixed

    def cone(self, a, b, ra, rb, k=0.02, flat=(1.0, 1.0), up=(0, 0, 1), carve=False):
        a, b = np.asarray(a, float), np.asarray(b, float)
        reach = max(ra, rb) * max(flat) + k + 3 * self.step
        where, x, y, z = self.region(np.minimum(a, b), np.maximum(a, b), reach)
        if self.values[where].size == 0:
            return
        length = max(np.linalg.norm(b - a), 1e-6)
        u, v, w = frame(b - a, up)
        x, y, z = x - a[0], y - a[1], z - a[2]
        t = np.clip((x * w[0] + y * w[1] + z * w[2]) / length, 0, 1)
        along = x * w[0] + y * w[1] + z * w[2] - t * length
        pu = (x * u[0] + y * u[1] + z * u[2]) / flat[0]
        pv = (x * v[0] + y * v[1] + z * v[2]) / flat[1]
        distance = (np.sqrt(pu * pu + pv * pv + along * along) - (ra + (rb - ra) * t)) * min(1.0, *flat)
        self.join(where, distance, k, carve)

    def tube(self, points, radii, k=0.02, count=None, flat=(1.0, 1.0), up=(0, 0, 1), carve=False):
        count = count or 6 * (len(points) - 1) + 1
        path = spline(points, count)
        radii = np.interp(np.linspace(0, 1, count), np.linspace(0, 1, len(radii)), radii)
        part = Field.__new__(Field)
        reach = max(radii) * max(flat) + k + 4 * self.step
        where, _, _, _ = self.region(path.min(0), path.max(0), reach)
        part.low = np.array([self.axes[i][where[i]][0] if self.axes[i][where[i]].size else 0 for i in range(3)])
        part.step = self.step
        part.axes = [self.axes[i][where[i]] for i in range(3)]
        part.shape = np.array([len(axis) for axis in part.axes])
        if part.shape.min() == 0:
            return
        part.values = np.full(part.shape, 1.0, np.float32)
        for i in range(count - 1):
            part.cone(path[i], path[i + 1], radii[i], radii[i + 1], 0, flat, up)
        self.join(where, part.values, k, carve)

    def ball(self, centre, radii, k=0.02, forward=(1, 0, 0), up=(0, 0, 1), carve=False):
        centre = np.asarray(centre, float)
        radii = np.broadcast_to(np.asarray(radii, float), 3)
        reach = radii.max() + k + 3 * self.step
        where, x, y, z = self.region(centre, centre, reach)
        if self.values[where].size == 0:
            return
        u, v, w = frame(forward, up)
        x, y, z = x - centre[0], y - centre[1], z - centre[2]
        q = [(x * axis[0] + y * axis[1] + z * axis[2]) for axis in (w, v, u)]
        near = np.sqrt(sum((c / r) ** 2 for c, r in zip(q, radii)))
        slope = np.sqrt(sum((c / (r * r)) ** 2 for c, r in zip(q, radii)))
        distance = np.where(slope > 1e-6, near * (near - 1) / np.maximum(slope, 1e-6), -radii.min())
        self.join(where, distance, k, carve)

    def surface(self):
        band = 3 * self.step
        grid = openvdb.FloatGrid(band)
        grid.copyFromArray(np.clip(self.values, -band, band).astype(np.float32))
        points, quads = grid.convertToQuads(isovalue=0.0)
        return outward(points.astype(float) * self.step + self.low, quads.astype(int))


class Noise:
    def __init__(self, seed):
        self.lattice = np.random.default_rng(seed).uniform(-1, 1, (32, 32, 32))

    def at(self, points, size):
        p = np.asarray(points, float) / np.asarray(size, float) + 100.37
        base = np.floor(p).astype(int)
        f = p - base
        f = f * f * (3 - 2 * f)
        total = 0.0
        for corner in range(8):
            o = np.array([corner & 1, corner >> 1 & 1, corner >> 2 & 1])
            weight = np.prod(np.where(o, f, 1 - f), axis=1)
            i = (base + o) % 32
            total = total + weight * self.lattice[i[:, 0], i[:, 1], i[:, 2]]
        return total

    def layers(self, points, size, count=3):
        size = np.asarray(size, float)
        return sum(self.at(points, size / 2**i) / 2**i for i in range(count)) / (2 - 0.5 ** (count - 1))


def outward(points, quads):
    a, b, c, d = (points[quads[:, i]] for i in range(4))
    volume = (a * np.cross(b, c)).sum() + (a * np.cross(c, d)).sum()
    return points, quads if volume > 0 else quads[:, ::-1]


def smoothstep(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def to_segment(points, a, b):
    a, b = np.asarray(a, float), np.asarray(b, float)
    t = np.clip((points - a) @ (b - a) / max(np.dot(b - a, b - a), 1e-12), 0, 1)
    return np.linalg.norm(points - a - t[:, None] * (b - a), axis=1)


def to_path(points, path):
    return np.min([to_segment(points, path[i], path[i + 1]) for i in range(len(path) - 1)], axis=0)


def nearest_on(points, path):
    best, found = np.full(len(points), np.inf), np.zeros_like(points)
    for a, b in zip(np.asarray(path[:-1], float), np.asarray(path[1:], float)):
        t = np.clip((points - a) @ (b - a) / max(np.dot(b - a, b - a), 1e-12), 0, 1)
        at = a + t[:, None] * (b - a)
        far = np.linalg.norm(points - at, axis=1)
        closer = far < best
        best[closer], found[closer] = far[closer], at[closer]
    return found


def vertex_normals(points, quads):
    a, b, c, d = (points[quads[:, i]] for i in range(4))
    face = np.cross(c - a, d - b)
    normals = np.zeros_like(points)
    for i in range(4):
        np.add.at(normals, quads[:, i], face)
    return normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)


def taper(path, radii, sides=6, twist=0.0):
    path = np.asarray(path, float)
    verts, faces = [], []
    up = np.array((0.13, 0.31, 0.94))
    for i, (at, radius) in enumerate(zip(path[:-1], radii)):
        axis = path[min(i + 1, len(path) - 1)] - path[max(i - 1, 0)]
        u, v, _ = frame(axis, up)
        up = u
        for s in range(sides):
            angle = 2 * np.pi * s / sides + twist * i
            verts.append(at + radius * (np.cos(angle) * u + np.sin(angle) * v))
    rings = len(path) - 1
    for i in range(rings - 1):
        for s in range(sides):
            a, b = i * sides + s, i * sides + (s + 1) % sides
            faces.append((a, b, b + sides, a + sides))
    verts.append(path[-1])
    verts.append(path[0] - unit(path[1] - path[0]) * radii[0] * 0.3)
    tip, tail = len(verts) - 2, len(verts) - 1
    last = (rings - 1) * sides
    for s in range(sides):
        faces.append((last + s, last + (s + 1) % sides, tip))
        faces.append(((s + 1) % sides, s, tail))
    return np.array(verts), faces


def orb(centre, radii, segments=10, rings=6):
    centre, radii = np.asarray(centre, float), np.broadcast_to(np.asarray(radii, float), 3)
    verts = [centre + radii * (0, 0, 1)]
    for r in range(1, rings):
        polar = np.pi * r / rings
        for s in range(segments):
            turn = 2 * np.pi * s / segments
            verts.append(centre + radii * (np.sin(polar) * np.cos(turn), np.sin(polar) * np.sin(turn), np.cos(polar)))
    verts.append(centre - radii * (0, 0, 1))
    faces = [(0, 1 + s, 1 + (s + 1) % segments) for s in range(segments)]
    for r in range(rings - 2):
        for s in range(segments):
            a, b = 1 + r * segments + s, 1 + r * segments + (s + 1) % segments
            faces.append((a, a + segments, b + segments, b))
    base = 1 + (rings - 2) * segments
    faces += [(len(verts) - 1, base + (s + 1) % segments, base + s) for s in range(segments)]
    return np.array(verts), faces


def whole_line(count, faces):
    tail = count - 1
    sides = sum(tail in face for face in faces)
    return [tail, *range(0, count - 2, sides), count - 2]


def orb_line(count, segments):
    return [0, *range(1, count - 1, segments), count - 1]


def side_of_a_box(normals):
    return np.hstack([normals, -normals]).argmax(axis=1)
