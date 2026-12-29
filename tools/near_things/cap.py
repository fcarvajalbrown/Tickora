import math

import bmesh
import bpy
import numpy as np

CENTRE = np.array((0.136, 0.036, 0.415))
AXIS = np.array((0.277, 0.0, 0.961)) / np.hypot(0.277, 0.961)
CUT_ROUND_M, CUT_FROM_M = 0.043, -0.007
LEVER_BEHIND_M, LEVER_ABOVE_M = 0.094, 0.424
PROFILE = (
    (0.0, 0.0085),
    (0.008, 0.0088),
    (0.0155, 0.0084),
    (0.0175, 0.0100),
    (0.0215, 0.0104),
    (0.0262, 0.0088),
    (0.0285, 0.0058),
    (0.0306, 0.0030),
    (0.0312, 0.0004),
    (0.0304, -0.0022),
    (0.0296, -0.0040),
    (0.0294, -0.0160),
)
DENTS = ((0.021, 0.7, 0.0085, 0.0022), (0.03, 3.6, 0.0075, 0.0026), (0.006, 5.2, 0.007, 0.0014))
BAIL = ((-0.0335, -0.012), (-0.0350, 0.0045), (-0.0255, 0.0128), (0.0, 0.0138), (0.0255, 0.0128), (0.0350, 0.0045), (0.0335, -0.012))
BAIL_THICK_M = 0.0026
PAINT_FROM = np.array((0.108, 0.2))
PAINT_NEAR_M = 0.035
PAINT_SHARE = 0.8


def axes():
    ahead = np.array((AXIS[2], 0.0, -AXIS[0]))
    return ahead, np.cross(AXIS, ahead)


def off_the_axis(points):
    ahead, aside = axes()
    off = points - CENTRE
    return np.hypot(off @ ahead, off @ aside), off @ AXIS


def without_the_old(item):
    work = bmesh.new()
    work.from_mesh(item.data)
    points = np.array([vertex.co for vertex in work.verts])
    out, up = off_the_axis(points)
    old = (out < CUT_ROUND_M) & (up > CUT_FROM_M) | (points[:, 0] > LEVER_BEHIND_M) & (points[:, 2] > LEVER_ABOVE_M)
    chosen = [vertex for vertex, gone in zip(work.verts, old) if gone]
    print("cap: old corners taken away", len(chosen), "of", len(points))
    assert chosen
    bmesh.ops.delete(work, geom=chosen, context="VERTS")
    work.to_mesh(item.data)
    work.free()


def paint_of_a_flat_side(item):
    mesh = item.data
    layer = mesh.uv_layers.active.data
    side = max(vertex.co.y for vertex in mesh.vertices)
    known, places = [], []
    for polygon in mesh.polygons:
        if polygon.normal.y < 0.9 or polygon.center.y < side - 0.012:
            continue
        if np.hypot(polygon.center.x - PAINT_FROM[0], polygon.center.z - PAINT_FROM[1]) > PAINT_NEAR_M:
            continue
        for loop in polygon.loop_indices:
            at = mesh.vertices[mesh.loops[loop].vertex_index].co
            known.append((at.x, at.z, 1.0))
            places.append(tuple(layer[loop].uv))
    assert len(known) >= 3, len(known)
    known, places = np.array(known), np.array(places)
    turn = np.linalg.lstsq(known, places, rcond=None)[0]
    print("cap: corners the paint is read from", len(known), "furthest off", round(float(np.abs(known @ turn - places).max()), 4))
    return lambda flat: np.column_stack([PAINT_FROM + flat * PAINT_SHARE, np.ones(len(flat))]) @ turn


def lid(sides):
    ahead, aside = axes()
    turns = 2.0 * math.pi * np.arange(sides) / sides
    points, flat = [], []
    unrolled = 0.0
    for row, (out, up) in enumerate(PROFILE):
        if row:
            unrolled += math.dist(PROFILE[row - 1], (out, up))
        for turn in turns:
            spoke = ahead * math.cos(turn) + aside * math.sin(turn)
            push = sum(deep * math.exp(-(math.dist((out * math.cos(turn), out * math.sin(turn)), (far * math.cos(at), far * math.sin(at))) / wide) ** 2) for far, at, wide, deep in DENTS)
            down = push if up > 0.0 else 0.0
            inward = push * 0.5 if out > 0.025 else 0.0
            points.append(CENTRE + spoke * (out - inward) + AXIS * (up - down))
            flat.append((unrolled * math.cos(turn), unrolled * math.sin(turn)))
    index = lambda row, turn: row * sides + turn % sides
    faces = [(index(row, turn), index(row + 1, turn), index(row + 1, turn + 1), index(row, turn + 1)) for row in range(len(PROFILE) - 1) for turn in range(sides)]
    return points, faces, flat


def bail(sides):
    ahead, aside = axes()
    path = [CENTRE + aside * across + AXIS * up for across, up in BAIL]
    points, flat = [], []
    for row, middle in enumerate(path):
        along = path[min(row + 1, len(path) - 1)] - path[max(row - 1, 0)]
        along = along / np.linalg.norm(along)
        other = np.cross(ahead, along)
        for turn in 2.0 * math.pi * np.arange(sides) / sides:
            points.append(middle + (ahead * 1.7 * math.cos(turn) + other * math.sin(turn)) * BAIL_THICK_M)
            flat.append((0.03 + 0.004 * math.cos(turn), BAIL[row][0]))
    index = lambda row, turn: row * sides + turn % sides
    faces = [(index(row, turn), index(row, turn + 1), index(row + 1, turn + 1), index(row + 1, turn)) for row in range(len(path) - 1) for turn in range(sides)]
    return points, faces, flat


def made(name, sides, material, paint):
    points, faces, flat = [], [], []
    for more, over, places in (lid(sides), bail(max(sides // 3, 4))):
        base = len(points)
        points += [tuple(point) for point in more]
        faces += [tuple(base + corner for corner in face) for face in over]
        flat += places
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    places = paint(np.array(flat))
    layer = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        layer.data[loop.index].uv = places[loop.vertex_index]
    work = bmesh.new()
    work.from_mesh(mesh)
    bmesh.ops.remove_doubles(work, verts=work.verts, dist=1e-6)
    bmesh.ops.recalc_face_normals(work, faces=work.faces)
    bmesh.ops.triangulate(work, faces=work.faces)
    work.to_mesh(mesh)
    work.free()
    mesh.materials.append(material)
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    item = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(item)
    return item
