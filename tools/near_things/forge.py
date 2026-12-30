import math

import bmesh
import bpy
import numpy as np

from strips import METRES_ROUND, strip

UP = np.array((0.0, 0.0, 1.0))
CHIPS = ((0.9, 1.05), (0.975, 1.015))


def unit(vector):
    vector = np.asarray(vector, float)
    return vector / np.linalg.norm(vector)


def across(along):
    helper = UP if abs(along[2]) < 0.9 else np.array((1.0, 0.0, 0.0))
    side = unit(np.cross(helper, along))
    return side, np.cross(along, side)


def broken(rng, points, finer):
    seam = unit([rng.gauss(0, 0.45), rng.gauss(0, 0.45), 1.0])
    cuts = [(seam, rng.uniform(0.42, 0.7)), (-seam, rng.uniform(0.42, 0.7))]
    turn = rng.uniform(0, 2 * math.pi)
    first, second = across(seam)
    for _ in range(rng.randint(4, 5)):
        turn += rng.uniform(0.8, 1.7)
        cuts.append((unit(first * math.cos(turn) + second * math.sin(turn) + seam * rng.uniform(-0.45, 0.45)), rng.uniform(0.48, 0.78)))
    for _ in range(3 * (finer - 1)):
        cuts.append((unit([rng.gauss(0, 1) for _ in range(3)]), rng.uniform(0.62, 0.86)))
    for facing, away in cuts:
        points = points - np.maximum(points @ facing - away, 0.0)[:, None] * facing
    if finer > 1:
        for _ in range(finer - 1):
            layer, side = rng.uniform(-0.2, 0.3), unit(first * rng.gauss(0, 1) + second * rng.gauss(0, 1))
            above = points @ seam > layer
            points = points - (above * np.maximum(points @ side - rng.uniform(0.15, 0.45), 0.0))[:, None] * side
    return points


class Work:
    def __init__(self, sheet):
        self.sheet = sheet
        self.points, self.faces, self.places = [], [], []
        self.moved = 0

    def shift(self):
        self.moved += 1
        return (self.moved * 0.381966) % 1.0

    def add(self, points, faces, places):
        base = len(self.points)
        self.points += [tuple(point) for point in points]
        self.faces += [tuple(base + corner for corner in face) for face in faces]
        self.places += places

    def grid(self, rings, us, vs, closed):
        rings = np.asarray(rings, float)
        rows, columns = rings.shape[:2]
        faces, places = [], []
        for row in range(rows - 1):
            for column in range(columns if closed else columns - 1):
                after = (column + 1) % columns
                corners = ((row, column, column), (row, after, column + 1), (row + 1, after, column + 1), (row + 1, column, column))
                faces.append(tuple(r * columns + c for r, c, _ in corners))
                places.append(tuple((us[r], vs[p]) for r, _, p in corners))
        self.add(rings.reshape(-1, 3), faces, places)

    def tube(self, name, path, radius, sides=8, ends=True, repeats=1):
        path = [np.asarray(point, float) for point in path]
        radii = np.broadcast_to(radius, len(path))
        top, low = strip(self.sheet, name)
        lengths = np.concatenate(([0.0], np.cumsum([np.linalg.norm(b - a) for a, b in zip(path, path[1:])])))
        us = lengths / METRES_ROUND + self.shift()
        rings = []
        side = None
        for index, middle in enumerate(path):
            before, after = path[max(index - 1, 0)], path[min(index + 1, len(path) - 1)]
            along = unit(after - before)
            if side is None:
                side, _ = across(along)
            side = unit(side - along * (side @ along))
            other = np.cross(along, side)
            turn = 2 * math.pi * np.arange(sides) / sides
            rings.append(middle + radii[index] * (np.cos(turn)[:, None] * side + np.sin(turn)[:, None] * other))
        vs = top + (low - top) * np.arange(sides + 1) / sides
        self.grid(rings, us, vs, True)
        if ends:
            self.cap(name, rings[0][::-1], us[0])
            self.cap(name, rings[-1], us[-1])

    def cap(self, name, ring, at=0.0, zone=0.5):
        ring = np.asarray(ring, float)
        top, low = strip(self.sheet, name)
        middle = ring.mean(axis=0)
        normal = unit(sum(np.cross(a - middle, b - middle) for a, b in zip(ring, np.roll(ring, -1, axis=0))))
        side, other = across(normal)
        flat = np.stack([(ring - middle) @ side, (ring - middle) @ other], axis=1)
        reach = max(np.abs(flat[:, 1]).max(), 1e-6)
        room = min(reach / METRES_ROUND, (top - low) / 2) / reach
        centre = low + reach * room + (top - low - 2 * reach * room) * zone
        place = [(at + x / METRES_ROUND, centre + y * room) for x, y in flat]
        self.add(ring, [tuple(range(len(ring)))], [tuple(place)])

    def beam(self, name, start, end, profile, side, closed=True, ends=True, cuts=None, end_name=None):
        start, end = np.asarray(start, float), np.asarray(end, float)
        along = unit(end - start)
        side = unit(np.asarray(side, float) - along * (np.asarray(side, float) @ along))
        other = np.cross(along, side)
        shares = cuts or (0.0, 1.0)
        base = self.shift()
        length = np.linalg.norm(end - start)
        ring = lambda share: np.array([start + (end - start) * share + side * x + other * y for x, y in profile["points"]])
        rings = [ring(share) for share in shares]
        for first, last, face_name in profile["faces"]:
            top, low = strip(self.sheet, face_name or name)
            picked = [at % len(profile["points"]) for at in range(first, last + 1)]
            points = np.array([profile["points"][at] for at in picked])
            steps = np.concatenate(([0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))))
            vs = top + (low - top) * steps / steps[-1]
            us = [base + first * 0.13 + share * length / METRES_ROUND for share in shares]
            self.grid([one[picked] for one in rings], us, vs, False)
        if ends:
            self.cap(end_name or name, rings[0][::-1], base)
            self.cap(end_name or name, rings[-1], base)

    def lathe(self, name, base, axis, profile, sides=16, rows=None):
        base, axis = np.asarray(base, float), unit(axis)
        side, other = across(axis)
        top, low = rows or strip(self.sheet, name)
        turn = 2 * math.pi * np.arange(sides) / sides
        steps = np.concatenate(([0.0], np.cumsum([math.dist(a, b) for a, b in zip(profile, profile[1:])])))
        vs = low + (top - low) * steps / steps[-1]
        rings = [base + axis * high + out * (np.cos(turn)[:, None] * side + np.sin(turn)[:, None] * other) for high, out in profile]
        widest = max(out for _, out in profile)
        us = self.shift() + 2 * math.pi * widest / METRES_ROUND * np.arange(sides + 1) / sides
        faces, places = [], []
        for row in range(len(rings) - 1):
            for column in range(sides):
                after = (column + 1) % sides
                faces.append((row * sides + column, row * sides + after, (row + 1) * sides + after, (row + 1) * sides + column))
                places.append(((us[column], vs[row]), (us[column + 1], vs[row]), (us[column + 1], vs[row + 1]), (us[column], vs[row + 1])))
        self.add(np.concatenate(rings), faces, places)

    def ring(self, name, middle, axis, radius, thick, sides=16, round_sides=8):
        middle, axis = np.asarray(middle, float), unit(axis)
        side, other = across(axis)
        path = [middle + radius * (math.cos(t) * side + math.sin(t) * other) for t in 2 * np.pi * np.arange(sides + 1) / sides]
        top, low = strip(self.sheet, name)
        rings = []
        for index, at in enumerate(path):
            out = unit(at - middle)
            turn = 2 * math.pi * np.arange(round_sides) / round_sides
            rings.append(at + thick * (np.cos(turn)[:, None] * out + np.sin(turn)[:, None] * axis))
        us = self.shift() + 2 * math.pi * radius * np.arange(sides + 1) / sides
        self.grid(rings, us, top + (low - top) * np.arange(round_sides + 1) / round_sides, True)

    def lump(self, rng, middle, size, finer=1, tile=0.55):
        shape = np.array((1.0, rng.uniform(0.62, 0.95), rng.uniform(0.55, 0.85))) * size / 2
        ball = bmesh.new()
        bmesh.ops.create_icosphere(ball, subdivisions=finer, radius=1.0)
        ball.verts.index_update()
        points = np.array([vertex.co for vertex in ball.verts])
        faces = [tuple(vertex.index for vertex in face.verts) for face in ball.faces]
        ball.free()
        points = broken(rng, points, finer)
        points *= np.array([rng.uniform(*CHIPS[finer > 1]) for _ in points])[:, None] * shape
        turn = rng.uniform(0, 2 * math.pi)
        points = points @ np.array(((math.cos(turn), math.sin(turn), 0), (-math.sin(turn), math.cos(turn), 0), (0, 0, 1))) + np.asarray(middle, float)
        shift = np.array((rng.uniform(0, 1), rng.uniform(0, 1)))
        places = []
        for corners in faces:
            a, b, c = points[list(corners)]
            main = int(np.argmax(np.abs(np.cross(b - a, c - a))))
            flat_on = [axis for axis in range(3) if axis != main]
            places.append(tuple(tuple(points[at][flat_on] / tile + shift) for at in corners))
        self.add(points, faces, places)

    def spill(self, rng, middle, long, wide, high, sides=12, tile=1.5):
        rings = []
        for share in (1.0, 0.62, 0.25):
            ring = []
            for side in range(sides):
                turn = 2 * math.pi * side / sides
                out = share * rng.uniform(0.68, 1.0)
                rise = high * (1.0 - share) * rng.uniform(0.7, 1.2) + (0.001 if share == 1.0 else 0.0)
                ring.append(np.asarray(middle, float) + (long * out * math.cos(turn), wide * out * math.sin(turn), rise))
            rings.append(ring)
        points = [point for ring in rings for point in ring] + [np.asarray(middle, float) + (0.0, 0.0, high)]
        faces = []
        for row in range(2):
            for side in range(sides):
                after = (side + 1) % sides
                faces.append((row * sides + side, row * sides + after, (row + 1) * sides + after, (row + 1) * sides + side))
        faces += [(2 * sides + side, 2 * sides + (side + 1) % sides, 3 * sides) for side in range(sides)]
        self.add(points, faces, [tuple((points[at][0] / tile, points[at][1] / tile) for at in face) for face in faces])

    def rivets(self, name, places, axis, radius, high=None, sides=6):
        high = high or radius * 0.6
        for place in places:
            self.lathe(name, place, axis, ((-0.002, radius), (high * 0.55, radius * 0.86), (high, radius * 0.4), (high * 1.05, 0.0005)), sides)

    def item(self, name, sharp=38.0):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(self.points, [], self.faces)
        layer = mesh.uv_layers.new(name="UVMap")
        layer.data.foreach_set("uv", np.array([place for face in self.places for place in face], np.float32).ravel())
        mesh.materials.append(bpy.data.materials.get(self.sheet) or bpy.data.materials.new(self.sheet))
        item = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(item)
        bpy.context.view_layer.objects.active = item
        for other in bpy.context.selected_objects:
            other.select_set(False)
        item.select_set(True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.remove_doubles(threshold=2e-6)
        bpy.ops.mesh.normals_make_consistent(inside=False)
        bpy.ops.mesh.quads_convert_to_tris()
        bpy.ops.object.mode_set(mode="OBJECT")
        mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
        mesh.set_sharp_from_angle(angle=math.radians(sharp))
        return item


def flat(wide, thick, cut=0.0):
    w, t = wide / 2, thick / 2
    if cut <= 0.0:
        return {"points": [(-w, t), (w, t), (w, -t), (-w, -t)], "faces": [(0, 1, None), (1, 2, None), (2, 3, None), (3, 4, None)]}
    c = cut
    points = [(-w, t - c), (-w + c, t), (w - c, t), (w, t - c), (w, c - t), (w - c, -t), (c - w, -t), (-w, c - t)]
    return {"points": points, "faces": [(0, 3, None), (3, 4, None), (4, 7, None), (7, 8, None)]}


def corner(wide, thick):
    points = [(0, 0), (wide, 0), (wide, thick), (thick, thick), (thick, wide), (0, wide)]
    return {"points": points, "faces": [(0, 1, None), (1, 2, None), (2, 3, None), (3, 4, None), (4, 5, None), (5, 6, None)]}


def channel(high, deep, thick):
    h, t = high / 2, thick
    points = [(-h, 0), (h, 0), (h, deep), (h - t, deep), (h - t, t), (t - h, t), (t - h, deep), (-h, deep)]
    return {"points": points, "faces": [(0, 1, None), (1, 2, None), (2, 3, None), (3, 4, None), (4, 5, None), (5, 6, None), (6, 7, None), (7, 8, None)]}
