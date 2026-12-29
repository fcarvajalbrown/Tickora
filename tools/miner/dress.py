import json
import math
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

from miner import activate, human, palm_signs, pose, still

POSED_AT = 36
SETTLED_AT = 62
VOXEL = 0.003
NEAR, MID, FAR = 15000, 4450, 1270
HAT_LEVELS = ((30, 7, 3), (16, 4, 2), (10, 3, 1))
BODY_ROWS = 0.86
HAT_PLACES = {"cap": (0.004, 0.496, 0.866, 0.998), "hat": (0.504, 0.996, 0.866, 0.998)}
FOLDS = 0.3
CAGE = 0.004
SHADE = 0.55
PARTS = ("skin", "shirt", "trousers", "extra", "cap", "hat")
SKIN, SHIRT, TROUSERS, SASH, SHOE, HAIR, CAP, NECK, HAT = range(9)
PART_OF = {SKIN: 0, HAIR: 0, SHIRT: 1, TROUSERS: 2, SASH: 3, SHOE: 3, CAP: 4, NECK: 3, HAT: 5}
COLOURS = {
    SKIN: (0.15, 0.1, 0.08),
    HAIR: (0.006, 0.005, 0.005),
    SHIRT: (0.118, 0.108, 0.088),
    TROUSERS: (0.032, 0.029, 0.027),
    SASH: (0.115, 0.102, 0.08),
    SHOE: (0.01, 0.008, 0.007),
    CAP: (0.017, 0.012, 0.009),
    NECK: (0.05, 0.012, 0.01),
    HAT: (0.12, 0.09, 0.048),
}
STYLES = {
    "cap": {"kind": CAP, "brow": 0.078, "slope": 0.12, "lift": 0.011, "full": 0.012, "crown": 0.0, "front": 0.016, "peak": 0.05, "band": 0.004, "brim": 0.0, "droop": 0.3, "wave": 0.0, "thick": 0.005},
    "hat": {"kind": HAT, "brow": 0.07, "slope": 0.08, "lift": 0.01, "full": 0.004, "crown": 0.026, "front": 0.0, "peak": 0.0, "band": 0.0, "brim": 0.078, "droop": 0.42, "wave": 0.009, "thick": 0.005},
}
COAL = np.array((0.005, 0.005, 0.005))
DUST = np.array((0.095, 0.095, 0.105))


def smooth(low, high, value):
    along = np.clip((value - low) / (high - low), 0.0, 1.0)
    return along * along * (3.0 - 2.0 * along)


def lattice(cells, seed):
    mixed = (cells[..., 0] * 73856093) ^ (cells[..., 1] * 19349663) ^ (cells[..., 2] * 83492791) ^ (seed * 2654435761)
    mixed = (mixed ^ (mixed >> 13)) * 1274126177
    return ((mixed ^ (mixed >> 16)) & 0xFFFF) / 65535.0


def noise(points, scale, seed):
    scaled = np.asarray(points, float) * np.asarray(scale, float)
    base = np.floor(scaled).astype(np.int64)
    part = scaled - base
    part = part * part * (3.0 - 2.0 * part)
    total = 0.0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                weight = (part[:, 0] if dx else 1 - part[:, 0]) * (part[:, 1] if dy else 1 - part[:, 1]) * (part[:, 2] if dz else 1 - part[:, 2])
                total = total + weight * lattice(base + np.array((dx, dy, dz)), seed)
    return total


def cloudy(points, scale, seed, octaves=4):
    total, reach = 0.0, 0.0
    for octave in range(octaves):
        share = 0.5**octave
        total = total + share * noise(points, np.asarray(scale, float) * 2.0**octave, seed + octave * 17)
        reach += share
    return total / reach


def whole(body):
    shown = body.modifiers["Hide helpers"].show_viewport
    body.modifiers["Hide helpers"].show_viewport = False
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(body.evaluated_get(graph), depsgraph=graph)
    body.modifiers["Hide helpers"].show_viewport = shown
    bpy.context.view_layer.update()
    made = bpy.data.objects.new("whole", mesh)
    bpy.context.collection.objects.link(made)
    for group in body.vertex_groups:
        made.vertex_groups.new(name=group.name)
    return made


def group_mask(item, name):
    index = item.vertex_groups[name].index
    mask = np.zeros(len(item.data.vertices), bool)
    for vertex in item.data.vertices:
        mask[vertex.index] = any(g.group == index and g.weight > 0.5 for g in vertex.groups)
    return mask


def cut(source, name, keep, offset):
    item = source.copy()
    item.data = source.data.copy()
    item.name = name
    bpy.context.collection.objects.link(item)
    normals = np.array([vertex.normal for vertex in item.data.vertices])
    points = np.array([vertex.co for vertex in item.data.vertices]) + normals * offset[:, None]
    item.data.vertices.foreach_set("co", points.ravel())
    work = bmesh.new()
    work.from_mesh(item.data)
    work.verts.ensure_lookup_table()
    bmesh.ops.delete(work, geom=[vertex for vertex in work.verts if not keep[vertex.index]], context="VERTS")
    work.to_mesh(item.data)
    work.free()
    return item


def finer(item, levels=1):
    modifier = item.modifiers.new("finer", "SUBSURF")
    modifier.levels = levels
    activate(item)
    bpy.ops.object.modifier_apply(modifier="finer")


def pin(item, weights):
    group = item.vertex_groups.new(name="pin")
    for index, weight in enumerate(weights):
        if weight > 0.0:
            group.add([index], float(weight), "REPLACE")


def follow(item, rig):
    modifier = item.modifiers.new("rig", "ARMATURE")
    modifier.object = rig
    return modifier


def cloth(item, rig, bending):
    follow(item, rig)
    modifier = item.modifiers.new("cloth", "CLOTH")
    settings = modifier.settings
    settings.quality = 10
    settings.mass = 0.25
    settings.tension_stiffness = 14.0
    settings.compression_stiffness = 14.0
    settings.shear_stiffness = 4.0
    settings.bending_stiffness = bending
    settings.air_damping = 2.0
    settings.vertex_group_mass = "pin"
    settings.pin_stiffness = 1.0
    hits = modifier.collision_settings
    hits.collision_quality = 4
    hits.distance_min = 0.005
    hits.use_self_collision = True
    hits.self_distance_min = 0.004
    modifier.point_cache.frame_start = 1
    modifier.point_cache.frame_end = SETTLED_AT


def garments(body, rig):
    rest = whole(body)
    points = np.array([vertex.co for vertex in rest.data.vertices])
    x, y, z = points.T
    tights = group_mask(rest, "helper-tights")
    skin = group_mask(rest, "body")
    bones = rig.data.bones
    neck = bones["neck01"].head_local.z
    crotch = bones["upperleg01.L"].head_local.z - 0.09
    waist = bones["spine05"].head_local.z + 0.07
    ankle = bones["foot.L"].head_local.z + 0.035
    print("heights: neck", round(neck, 3), "waist", round(waist, 3), "crotch", round(crotch, 3), "ankle", round(ankle, 3), "tights", int(tights.sum()))
    limb = np.zeros(len(points))
    for side in ("L", "R"):
        elbow, wrist = (np.array(bones[f"{name}.{side}"].head_local) for name in ("lowerarm01", "wrist"))
        along = (points - elbow) @ (wrist - elbow) / ((wrist - elbow) @ (wrist - elbow))
        mine = (x > 0.16) if side == "L" else (x < -0.16)
        limb = np.where(mine, along, limb)
    head = np.array(bones["head"].head_local)
    sleeve = (np.abs(x) > 0.2).astype(float)
    open_collar = (y < -0.02) & (np.abs(x) < 0.028) & (z > neck - 0.1)
    shirt_keep = tights & (z > waist - 0.06) & (z < neck + 0.012) & (limb < 0.3) & ~open_collar
    belly = smooth(waist + 0.02, waist + 0.2, z) * (1 - smooth(neck - 0.2, neck - 0.06, z))
    shirt_offset = 0.007 + 0.017 * belly * (1 - sleeve) + 0.034 * sleeve * smooth(0.2, 0.26, np.abs(x))
    shirt = cut(rest, "shirt", shirt_keep, shirt_offset)
    trousers_keep = tights & (z < waist + 0.04) & (z > ankle)
    loose = 0.012 + 0.05 * (1 - smooth(waist - 0.12, waist, z))
    inner = np.where(z < crotch + 0.06, np.maximum(0.006, np.abs(x) * 0.5), 1.0)
    trousers = cut(rest, "trousers", trousers_keep, np.minimum(loose, inner))
    sash_keep = tights & (z > waist - 0.06) & (z < waist + 0.065)
    sash = cut(rest, "sash", sash_keep, 0.02 + 0.006 * np.sin(z * 260.0))
    neck_keep = skin & (z > neck - 0.04) & (z < neck + 0.04) & (np.abs(x) < 0.1)
    scarf = cut(rest, "scarf", neck_keep, 0.02 + 0.005 * np.sin(z * 300.0 + x * 40.0))
    shoe_keep = skin & (z < ankle - 0.012)
    shoes = cut(rest, "shoes", shoe_keep, np.full(len(points), 0.008))
    scalp = group_mask(rest, "scalp")
    hats = hats_of(rest, rig, points, skin, scalp, head)
    knot(scarf, points[neck_keep], neck)
    bpy.data.objects.remove(rest)

    for item in (shirt, trousers):
        finer(item)
    for item, bending in ((shirt, 0.35), (trousers, 0.9)):
        heights = np.array([vertex.co.z for vertex in item.data.vertices])
        behind = np.array([vertex.co.y for vertex in item.data.vertices])
        if item is shirt:
            weights = np.maximum(1 - smooth(waist - 0.01, waist + 0.03, heights), smooth(neck - 0.035, neck - 0.01, heights) * (behind > 0.0))
        else:
            weights = smooth(waist - 0.05, waist - 0.02, heights)
        pin(item, weights)
        cloth(item, rig, bending)
    for item, thickness, side in ((sash, 0.032, -1.0), (shoes, 0.013, -1.0), (scarf, 0.022, -1.0)):
        follow(item, rig)
        solid = item.modifiers.new("solid", "SOLIDIFY")
        solid.thickness = thickness
        solid.offset = side
    return {"shirt": shirt, "trousers": trousers, "sash": sash, "shoes": shoes, "scarf": scarf}, hats


def skull(tree, centre, turn, tilt):
    total, found = 0.0, 0
    for aside in (-0.17, -0.085, 0.0, 0.085, 0.17):
        way = Vector((math.sin(tilt) * math.sin(turn + aside), -math.sin(tilt) * math.cos(turn + aside), math.cos(tilt)))
        _, _, _, apart = tree.ray_cast(centre, way)
        if apart is not None:
            total += apart
            found += 1
    return total / found if found else 0.1


def hat_point(tree, centre, turn, tilt, lift):
    reach = skull(tree, centre, turn, tilt) + lift
    return centre + Vector((math.sin(tilt) * math.sin(turn), -math.sin(tilt) * math.cos(turn), math.cos(tilt))) * reach


def rim_tilt(tree, centre, turn, style, top):
    low, high = 0.5, 2.3
    for _ in range(22):
        tilt = (low + high) / 2
        at = hat_point(tree, centre, turn, tilt, style["lift"])
        if at.z > top - style["brow"] + style["slope"] * (centre.y - at.y):
            low = tilt
        else:
            high = tilt
    return (low + high) / 2


def lathe(tree, centre, top, style, name, segments, rings, brims):
    front = lambda turn: max(0.0, math.cos(turn))
    rows = []
    for segment in range(segments):
        turn = math.tau * segment / segments
        rim = rim_tilt(tree, centre, turn, style, top)
        row = []
        for ring in range(1, rings + 1):
            along = ring / rings
            lift = style["lift"] + style["full"] * math.sin(along * math.pi) + style["crown"] * (1 - along) ** 0.6
            lift += style["front"] * front(turn) ** 3 * smooth(0.35, 0.9, along) * (1 - smooth(0.9, 1.0, along))
            row.append(hat_point(tree, centre, turn, rim * along, lift))
        edge = row[-1]
        out = Vector((math.sin(turn), -math.cos(turn), 0.0))
        wide = style["band"] + style["peak"] * front(turn) ** 0.55 * smooth(0.0, 0.35, front(turn)) + style["brim"] * (1 + 0.1 * math.sin(3 * turn + 1.0))
        top_side = []
        for brim in range(1, brims + 1):
            along = brim / brims
            wave = style["wave"] * (math.sin(2 * turn + 0.7) + 0.6 * math.sin(5 * turn + 2.0)) * along
            top_side.append(edge + out * wide * along + Vector((0.0, 0.0, -style["droop"] * wide * along * along + wave)))
        under = [point - Vector((0.0, 0.0, style["thick"])) - out * (style["thick"] * 0.5 if index == brims - 1 else 0.0) for index, point in enumerate(top_side)]
        row += top_side + under[::-1]
        for ring in range(rings, 0, -2):
            row.append(hat_point(tree, centre, turn, rim * ring / rings, 0.004))
        rows.append(row)
    stations = len(rows[0])
    apex_out = hat_point(tree, centre, 0.0, 0.0, style["lift"] + style["crown"])
    apex_in = hat_point(tree, centre, 0.0, 0.0, 0.004)
    points = [apex_out] + [point for row in rows for point in row] + [apex_in]
    index = lambda segment, station: 1 + (segment % segments) * stations + station
    faces, flats = [], []
    u_low, u_high, v_low, v_high = HAT_PLACES[name]
    place = lambda segment, station: (u_low + (u_high - u_low) * segment / segments, v_high - (v_high - v_low) * (station + 1) / (stations + 1))
    for segment in range(segments):
        faces.append((0, index(segment + 1, 0), index(segment, 0)))
        flats.append(((u_low + (u_high - u_low) * (segment + 0.5) / segments, v_high), place(segment + 1, 0), place(segment, 0)))
        for station in range(stations - 1):
            faces.append((index(segment, station), index(segment + 1, station), index(segment + 1, station + 1), index(segment, station + 1)))
            flats.append((place(segment, station), place(segment + 1, station), place(segment + 1, station + 1), place(segment, station + 1)))
        faces.append((len(points) - 1, index(segment, stations - 1), index(segment + 1, stations - 1)))
        flats.append(((u_low + (u_high - u_low) * (segment + 0.5) / segments, v_low), place(segment, stations - 1), place(segment + 1, stations - 1)))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(point) for point in points], [], faces)
    mesh.update()
    layer = mesh.uv_layers.new(name="UVMap")
    for polygon, flat in zip(mesh.polygons, flats):
        for loop, uv in zip(polygon.loop_indices, flat):
            layer.data[loop].uv = uv
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    made = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(made)
    return made


def hats_of(rest, rig, points, skin, scalp, head):
    rest.data.calc_loop_triangles()
    faces = [tuple(triangle.vertices) for triangle in rest.data.loop_triangles if all(skin[index] for index in triangle.vertices)]
    tree = BVHTree.FromPolygons([Vector(point) for point in points], faces)
    crown = points[scalp]
    top = crown[:, 2].max()
    centre = Vector((0.0, (crown[:, 1].min() + crown[:, 1].max()) / 2, top - 0.1))
    totals = {}
    for index in np.flatnonzero(scalp):
        for found in rest.data.vertices[index].groups:
            name = rest.vertex_groups[found.group].name
            if name in rig.data.bones:
                totals[name] = totals.get(name, 0.0) + found.weight
    bone = max(totals, key=totals.get)
    print("hats follow the bone", bone, "top", round(top, 3), "centre", [round(v, 3) for v in centre])
    hats = {}
    for name, style in STYLES.items():
        hats[name] = []
        for level, (segments, rings, brims) in enumerate(HAT_LEVELS):
            made = lathe(tree, centre, top, style, name, segments, rings, brims)
            made.name = f"{name}_{level}"
            made.vertex_groups.new(name=bone).add(list(range(len(made.data.vertices))), 1.0, "REPLACE")
            follow(made, rig)
            hats[name].append(made)
    return hats


def knot(scarf, band, neck):
    front = band[np.abs(band[:, 0]) < 0.02]
    at = Vector((0.012, float(front[:, 1].min()) - 0.024, neck - 0.022))
    nearest = min(scarf.data.vertices, key=lambda vertex: (vertex.co - at).length)
    weights = [(scarf.vertex_groups[found.group].name, found.weight) for found in nearest.groups]
    work = bmesh.new()
    work.from_mesh(scarf.data)
    for middle, size, lean in (((0.0, 0.0, 0.0), (0.021, 0.016, 0.018), 0.0), ((-0.022, -0.014, -0.045), (0.013, 0.007, 0.04), 0.3), ((0.026, -0.012, -0.036), (0.012, 0.007, 0.032), -0.45)):
        made = bmesh.ops.create_icosphere(work, subdivisions=2, radius=1.0)
        shape = Matrix.Translation(at + Vector(middle)) @ Matrix.Rotation(lean, 4, "Y") @ Matrix.Diagonal((*size, 1.0))
        bmesh.ops.transform(work, matrix=shape, verts=made["verts"])
    work.to_mesh(scarf.data)
    work.free()
    known = len(band)
    for name, weight in weights:
        scarf.vertex_groups[name].add([vertex.index for vertex in scarf.data.vertices if vertex.index >= known], weight, "REPLACE")


def record(rig, name, signs):
    pose(rig, name, signs)
    ended = {bone.name: bone.matrix_basis.copy() for bone in rig.pose.bones}
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
        bone.matrix_basis = Matrix.Identity(4)
        bone.keyframe_insert("rotation_quaternion", frame=1)
        bone.keyframe_insert("location", frame=1)
        bone.matrix_basis = ended[bone.name]
        if bone.rotation_quaternion.w < 0:
            bone.rotation_quaternion = -bone.rotation_quaternion
        bone.keyframe_insert("rotation_quaternion", frame=POSED_AT)
        bone.keyframe_insert("location", frame=POSED_AT)


def settle():
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 1, SETTLED_AT
    for frame in range(1, SETTLED_AT + 1):
        scene.frame_set(frame)
        bpy.context.view_layer.update()


def filled(item):
    made = still(item, item.name + "_still")
    work = bmesh.new()
    work.from_mesh(made.data)
    bmesh.ops.holes_fill(work, edges=[edge for edge in work.edges if edge.is_boundary], sides=0)
    bmesh.ops.triangulate(work, faces=[face for face in work.faces if len(face.verts) > 4])
    bmesh.ops.recalc_face_normals(work, faces=work.faces[:])
    work.to_mesh(made.data)
    work.free()
    return made


def tree_of(item):
    item.data.calc_loop_triangles()
    points = [vertex.co.copy() for vertex in item.data.vertices]
    return BVHTree.FromPolygons(points, [tuple(triangle.vertices) for triangle in item.data.loop_triangles])


def duplicate(item, name):
    copy = item.copy()
    copy.data = item.data.copy()
    copy.name = name
    bpy.context.collection.objects.link(copy)
    return copy


def joined(items, name):
    copies = [duplicate(item, item.name + "_part") for item in items]
    activate(*copies)
    bpy.ops.object.join()
    made = bpy.context.view_layer.objects.active
    made.name = name
    return made


def largest(item):
    work = bmesh.new()
    work.from_mesh(item.data)
    work.verts.ensure_lookup_table()
    seen, best = set(), []
    for start in work.verts:
        if start.index in seen:
            continue
        piece, edge = [start], [start]
        seen.add(start.index)
        while edge:
            vertex = edge.pop()
            for link in vertex.link_edges:
                other = link.other_vert(vertex)
                if other.index not in seen:
                    seen.add(other.index)
                    piece.append(other)
                    edge.append(other)
        if len(piece) > len(best):
            best = piece
    kept = {vertex.index for vertex in best}
    bmesh.ops.delete(work, geom=[vertex for vertex in work.verts if vertex.index not in kept], context="VERTS")
    work.to_mesh(item.data)
    work.free()


def remeshed(item, size):
    item.data.remesh_voxel_size = size
    item.data.remesh_voxel_adaptivity = 0.0
    activate(item)
    bpy.ops.object.voxel_remesh()
    largest(item)
    item.data.polygons.foreach_set("use_smooth", np.ones(len(item.data.polygons), bool))
    return item


def kinds(points, sources, scalp_tree, scalp_of):
    found = np.zeros(len(points), np.int32)
    for index, at in enumerate(points):
        best, kind = 1e9, SKIN
        for name, tree, slack in sources:
            _, _, face, apart = tree.find_nearest(Vector(at))
            if apart is not None and apart - slack < best:
                best, kind = apart - slack, name
        if kind == SKIN:
            _, _, face, _ = scalp_tree.find_nearest(Vector(at))
            if face is not None and scalp_of[face]:
                kind = HAIR
        found[index] = kind
    return found


def near(points, place, low, high):
    return 1 - smooth(low, high, np.linalg.norm(points - place, axis=1))


def along(points, first, second, low, high):
    line = second - first
    part = np.clip((points - first) @ line / (line @ line), 0.0, 1.0)
    return 1 - smooth(low, high, np.linalg.norm(points - (first + part[:, None] * line), axis=1))


def paint(points, normals, kind, marks, seed):
    colour = np.array([COLOURS[k] for k in range(9)])[kind]
    z = points[:, 2]
    blotch = cloudy(points, (9, 9, 9), seed)
    fine = cloudy(points, (70, 70, 70), seed + 5, 3)
    streak = cloudy(points, (55, 55, 5), seed + 9, 3)
    hands = np.minimum(np.linalg.norm(points - marks["hand_l"], axis=1), np.linalg.norm(points - marks["hand_r"], axis=1))
    near_hand = 1 - smooth(0.05, 0.34, hands)
    near_face = near(points, marks["face"], 0.07, 0.2)
    up = normals[:, 2]
    ahead = normals @ marks["ahead"]

    skin = (kind == SKIN) | (kind == HAIR)
    coal = np.clip(0.48 + 0.4 * smooth(0.3, 0.7, blotch) + 0.55 * near_hand + 0.25 * near_face + 0.1 * (fine - 0.5), 0, 1)
    sweat = smooth(0.56, 0.72, streak) * (1 - near_hand) * smooth(0.0, 0.3, 1 - np.abs(up))
    skin_coal = np.clip(coal * (1 - 0.85 * sweat), 0, 1)
    veil = 0.1 + 0.14 * smooth(0.3, 0.7, cloudy(points, (20, 20, 20), seed + 3))
    skin_colour = colour * (0.86 + 0.28 * fine)[:, None]
    skin_colour = skin_colour * (1 - veil[:, None]) + DUST * veil[:, None]
    sockets = np.maximum(near(points, marks["eye_l"], 0.008, 0.034), near(points, marks["eye_r"], 0.008, 0.034))
    skin_colour = skin_colour * (1 - 0.8 * sockets[:, None])

    low = 1 - smooth(marks["floor"] + 0.02, marks["floor"] + 0.45, z)
    cuffs = np.maximum(along(points, marks["elbow_l"], marks["wrist_l"], 0.04, 0.15), along(points, marks["elbow_r"], marks["wrist_r"], 0.04, 0.15))
    belly = near(points, marks["belly"], 0.07, 0.25) * smooth(-0.2, 0.4, ahead)
    knees = np.maximum(near(points, marks["knee_l"], 0.05, 0.2), near(points, marks["knee_r"], 0.05, 0.2))
    shoulders = np.maximum(near(points, marks["shoulder_l"], 0.04, 0.17), near(points, marks["shoulder_r"], 0.04, 0.17)) * smooth(0.0, 0.6, up)
    thighs = np.maximum(along(points, marks["hip_l"], marks["knee_l"], 0.06, 0.16), along(points, marks["hip_r"], marks["knee_r"], 0.06, 0.16)) * smooth(-0.3, 0.4, np.maximum(ahead, up))
    smear = smooth(0.5, 0.9, cloudy(points, (14, 14, 6), seed + 21))
    worn = 0.95 * cuffs + 0.8 * belly + 0.9 * knees + 0.6 * shoulders + 0.45 * thighs + 0.4 * low + 0.3 * near_hand
    worn = np.where((kind == CAP) | (kind == HAT) | (kind == NECK), 0.5, worn)
    cloth_coal = 0.1 + 0.22 * smooth(0.4, 0.8, blotch) + 0.9 * smooth(0.18, 0.62, worn * (0.6 + 0.8 * blotch)) + 0.25 * smear * smooth(0.3, 0.7, fine)
    cloth_coal = np.clip(cloth_coal, 0, 1)
    cloth_coal = cloth_coal * np.where(kind == SHOE, 0.3, 1.0)

    grime = smooth(0.3, 0.9, blotch * 0.8 + 0.25 * fine + 0.2 * low)
    stain = smooth(0.55, 0.8, cloudy(points, (6, 6, 9), seed + 31))
    cloth_colour = colour * (0.8 + 0.34 * fine)[:, None]
    yellowed = cloth_colour * np.array((0.86, 0.78, 0.6))
    cloth_colour = cloth_colour * (1 - 0.45 * stain[:, None]) + yellowed * 0.45 * stain[:, None]
    dirt = 0.28 * grime
    cloth_colour = cloth_colour * (1 - dirt[:, None]) + (COAL * 1.8) * dirt[:, None]
    dusty = smooth(0.3, 0.9, up) * 0.3 * (kind == TROUSERS)
    cloth_colour = cloth_colour * (1 - dusty[:, None]) + DUST * 0.8 * dusty[:, None]

    hair = (kind == HAIR)[:, None]
    skin_colour = np.where(hair, np.array(COLOURS[HAIR]) * (0.6 + 0.9 * fine)[:, None] + DUST * 0.06, skin_colour)
    return np.where(skin[:, None], skin_colour, cloth_colour), (~skin).astype(float), np.where(skin, skin_coal, cloth_coal)


def set_colours(item, colours, cloth_share, coal):
    layer = item.data.color_attributes.new("tint", "FLOAT_COLOR", "POINT")
    values = np.ones((len(colours), 4), np.float32)
    values[:, :3] = colours
    values[:, 3] = cloth_share
    layer.data.foreach_set("color", values.ravel())
    layer = item.data.color_attributes.new("coal", "FLOAT_COLOR", "POINT")
    values = np.ones((len(colours), 4), np.float32)
    values[:, 0] = coal
    values[:, 1] = cloth_share
    values[:, 2] = 0.0
    layer.data.foreach_set("color", values.ravel())


def high_material(textures):
    material = bpy.data.materials.new("high")
    material.use_nodes = True
    tree = material.node_tree
    nodes, links = tree.nodes, tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    tint = nodes.new("ShaderNodeAttribute")
    tint.attribute_name = "tint"
    where = nodes.new("ShaderNodeTexCoord")

    def picture(folder, kind, scale):
        mapping = nodes.new("ShaderNodeMapping")
        mapping.inputs["Scale"].default_value = (scale, scale, scale)
        links.new(where.outputs["Object"], mapping.inputs["Vector"])
        node = nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str(Path(textures) / folder / f"{folder}_1k_{kind}.jpg"))
        node.image.colorspace_settings.name = "Non-Color"
        node.projection = "BOX"
        node.projection_blend = 0.3
        links.new(mapping.outputs["Vector"], node.inputs["Vector"])
        return node

    def mixed(first, second):
        node = nodes.new("ShaderNodeMix")
        node.data_type = "FLOAT"
        links.new(tint.outputs["Alpha"], node.inputs[0])
        for socket, value in ((node.inputs[2], first), (node.inputs[3], second)):
            if isinstance(value, float):
                socket.default_value = value
            else:
                links.new(value, socket)
        return node.outputs[0]

    def ranged(value, low, high):
        node = nodes.new("ShaderNodeMapRange")
        node.inputs["To Min"].default_value = low
        node.inputs["To Max"].default_value = high
        links.new(value, node.inputs["Value"])
        return node.outputs["Result"]

    weave = picture("rough_linen", "Displacement", 7.0)
    pores = picture("leather_white", "Displacement", 9.0)
    height = mixed(pores.outputs["Color"], weave.outputs["Color"])
    woven = mixed(1.0, ranged(weave.outputs["Color"], 0.72, 1.22))
    colour = nodes.new("ShaderNodeVectorMath")
    colour.operation = "SCALE"
    links.new(tint.outputs["Color"], colour.inputs[0])
    links.new(woven, colour.inputs["Scale"])
    glow = nodes.new("ShaderNodeEmission")
    links.new(colour.outputs["Vector"], glow.inputs["Color"])
    coal = nodes.new("ShaderNodeAttribute")
    coal.attribute_name = "coal"
    mask = nodes.new("ShaderNodeEmission")
    links.new(coal.outputs["Color"], mask.inputs["Color"])
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Distance"].default_value = 0.0012
    links.new(ranged(tint.outputs["Alpha"], 0.25, 1.0), bump.inputs["Strength"])
    links.new(height, bump.inputs["Height"])
    plain = nodes.new("ShaderNodeBsdfDiffuse")
    links.new(bump.outputs["Normal"], plain.inputs["Normal"])
    return material, tree, out, {"EMIT": glow, "MASK": mask, "NORMAL": plain, "AO": plain}


def fewer(item, triangles, group=None, factor=1.0, invert=False):
    now = sum(len(polygon.vertices) - 2 for polygon in item.data.polygons)
    modifier = item.modifiers.new("fewer", "DECIMATE")
    modifier.ratio = min(1.0, triangles / now)
    modifier.use_collapse_triangulate = True
    if group:
        modifier.vertex_group = group
        modifier.vertex_group_factor = factor
        modifier.invert_vertex_group = invert
    activate(item)
    bpy.ops.object.modifier_apply(modifier="fewer")


def count_near(item, place, reach):
    centres = np.array([polygon.center for polygon in item.data.polygons])
    return int((np.linalg.norm(centres - place, axis=1) < reach).sum())


def tidy(item):
    activate(item)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.dissolve_degenerate(threshold=1e-5)
    bpy.ops.mesh.quads_convert_to_tris()
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    item.data.polygons.foreach_set("use_smooth", np.ones(len(item.data.polygons), bool))


def lowered(high, marks, triangles):
    rough = duplicate(high, "rough")
    fewer(rough, 150000)
    points = np.array([vertex.co for vertex in rough.data.vertices])
    hands = np.minimum(np.linalg.norm(points - marks["hand_l"], axis=1), np.linalg.norm(points - marks["hand_r"], axis=1))
    weight = np.maximum(0.1 * (1 - smooth(0.08, 0.16, hands)), 0.25 * (1 - smooth(0.13, 0.2, np.linalg.norm(points - marks["face"], axis=1))))
    group = rough.vertex_groups.new(name="dense")
    for index, value in enumerate(weight):
        group.add([index], float(value), "REPLACE")
    tries = []
    for invert in (False, True):
        low = duplicate(rough, "low")
        fewer(low, triangles, "dense", 1.5, invert)
        tries.append((count_near(low, marks["face"], 0.15), low))
    tries.sort(key=lambda found: found[0])
    bpy.data.objects.remove(tries[0][1])
    bpy.data.objects.remove(rough)
    low = tries[1][1]
    tidy(low)
    shares = {"head": count_near(low, marks["face"], 0.15), "hands": count_near(low, marks["hand_l"], 0.13) + count_near(low, marks["hand_r"], 0.13)}
    print("triangles at the head and at the hands:", shares)
    return low, shares


def unwrap(item, low_v, high_v):
    soft = duplicate(item, "soft")
    modifier = soft.modifiers.new("soft", "SMOOTH")
    modifier.factor = 1.0
    modifier.iterations = 60
    activate(soft)
    bpy.ops.object.modifier_apply(modifier="soft")
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(72), island_margin=0.006)
    bpy.ops.uv.seams_from_islands()
    bpy.ops.object.mode_set(mode="OBJECT")
    places = np.empty(len(soft.data.loops) * 2, np.float32)
    soft.data.uv_layers.active.data.foreach_get("uv", places)
    seams = np.zeros(len(soft.data.edges), bool)
    soft.data.edges.foreach_get("use_seam", seams)
    bpy.data.objects.remove(soft)
    print(item.name, "seam edges", int(seams.sum()), "of", len(seams))
    places = places.reshape(-1, 2)
    places[:, 1] = low_v + places[:, 1] * (high_v - low_v)
    if not item.data.uv_layers:
        item.data.uv_layers.new(name="UVMap")
    item.data.uv_layers.active.data.foreach_set("uv", places.ravel())


def spread(values, empty, rounds=48):
    values = values.copy()
    for _ in range(rounds):
        if not empty.any():
            break
        total = np.zeros_like(values)
        count = np.zeros(empty.shape, np.float32)
        for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
            total += np.roll(np.where(empty[..., None], 0.0, values), step, axis)
            count += np.roll(~empty, step, axis)
        found = empty & (count > 0)
        values[found] = total[found] / count[found][:, None]
        empty = empty & ~found
    return values


def save(path, values):
    height, width, _ = values.shape
    picture = bpy.data.images.new(path.stem + "_file", width, height)
    picture.colorspace_settings.name = "Non-Color"
    pixels = np.ones((height, width, 4), np.float32)
    pixels[..., :3] = np.clip(values, 0, 1)
    picture.pixels.foreach_set(pixels[::-1].ravel())
    picture.filepath_raw = str(path)
    picture.file_format = "PNG"
    picture.save()


def bake(pairs, textures, size, folder, name):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6
    material, tree, out, surfaces = high_material(textures)
    receiver = bpy.data.materials.new("receiver")
    receiver.use_nodes = True
    node = receiver.node_tree.nodes.new("ShaderNodeTexImage")
    receiver.node_tree.nodes.active = node
    everything = [item for item in bpy.data.objects if item.type == "MESH"]
    for high, low in pairs:
        high.data.materials.clear()
        high.data.materials.append(material)
        low.data.materials.clear()
        low.data.materials.append(receiver)
    results = {}
    for kind, passes, samples in (("colour", "EMIT", 2), ("coal", "MASK", 2), ("normal", "NORMAL", 2), ("shade", "AO", 40)):
        picture = bpy.data.images.new(kind, size, size, float_buffer=True)
        picture.colorspace_settings.name = "Non-Color"
        node.image = picture
        tree.links.new(surfaces[passes].outputs[0], out.inputs["Surface"])
        scene.cycles.samples = samples
        for high, low in pairs:
            for item in everything:
                item.hide_render = item is not low and item is not high
            activate(high, low)
            bpy.ops.object.bake(type="EMIT" if passes == "MASK" else passes, use_selected_to_active=True, cage_extrusion=CAGE, max_ray_distance=CAGE * 3, margin=8, normal_space="TANGENT", use_clear=False)
        values = np.empty(size * size * 4, np.float32)
        picture.pixels.foreach_get(values)
        results[kind] = values.reshape(size, size, 4)[::-1, :, :3].copy()
    empty = results["colour"].max(axis=2) <= 0.0
    shade = results["shade"][..., :1]
    albedo = np.clip(results["colour"] * (1 - SHADE + SHADE * shade), 0, 1)
    albedo = spread(albedo, empty)
    encoded = np.where(albedo <= 0.0031308, albedo * 12.92, 1.055 * albedo ** (1 / 2.4) - 0.055)
    save(folder / f"{name}_skin.png", encoded)
    save(folder / f"{name}_normal.png", spread(results["normal"], empty))
    coal = spread(results["coal"], empty)
    folds = FOLDS * smooth(0.2, 0.95, 1 - shade[..., 0]) * coal[..., 1]
    coal = np.clip(coal[..., :1] + folds[..., None], 0, 1)
    save(folder / f"{name}_coal.png", np.repeat(coal, 3, axis=2))


def part_materials(item):
    item.data.materials.clear()
    for name in PARTS:
        item.data.materials.append(bpy.data.materials.get(name) or bpy.data.materials.new(name))


def hat_meshes(hats, name, lift, marks):
    made = []
    for level, item in enumerate(hats[name]):
        low = still(item, f"{name}_low_{level}")
        low.data.transform(Matrix.Translation(lift))
        tidy(low)
        made.append(low)
    high = duplicate(made[0], f"{name}_high")
    finer_flat = high.modifiers.new("finer", "SUBSURF")
    finer_flat.subdivision_type = "SIMPLE"
    finer_flat.levels = 3
    activate(high)
    bpy.ops.object.modifier_apply(modifier="finer")
    points = np.array([vertex.co for vertex in high.data.vertices])
    kind = np.full(len(points), STYLES[name]["kind"], np.int32)
    set_colours(high, *paint(points, np.array([vertex.normal for vertex in high.data.vertices]), kind, marks, seed=11))
    return high, made


def rest_to_pose(rig, name):
    return rig.pose.bones[name].matrix @ rig.data.bones[name].matrix_local.inverted()


def assign(low, high_points, kind):
    part_materials(low)
    tree = KDTree(len(high_points))
    for index, at in enumerate(high_points):
        tree.insert(at, index)
    tree.balance()
    chosen = [PART_OF[int(kind[tree.find(polygon.center)[1]])] for polygon in low.data.polygons]
    low.data.polygons.foreach_set("material_index", np.array(chosen, np.int32))


def export(items, path):
    whole_item = joined(items, path.stem)
    activate(whole_item)
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        use_selection=True,
        export_format="GLB",
        export_yup=True,
        export_apply=False,
        export_skins=False,
        export_morph=False,
        export_animations=False,
        export_materials="EXPORT",
        export_image_format="NONE",
        export_vertex_color="NONE",
    )
    count = sum(len(polygon.vertices) - 2 for polygon in whole_item.data.polygons)
    bpy.data.objects.remove(whole_item)
    return count


def one(args, name):
    body, rig = human()
    signs = palm_signs(rig)
    made, hats = garments(body, rig)
    body.modifiers.new("collision", "COLLISION")
    body.collision.thickness_outer = 0.004
    body.collision.cloth_friction = 25.0
    record(rig, name, signs)
    settle()
    folder = Path(args.out)
    folder.mkdir(parents=True, exist_ok=True)

    skin = still(body, "skin_still")
    shirt, trousers = filled(made["shirt"]), filled(made["trousers"])
    for item in (shirt, trousers):
        calm = item.modifiers.new("calm", "SMOOTH")
        calm.factor = 0.5
        calm.iterations = 2
        activate(item)
        bpy.ops.object.modifier_apply(modifier="calm")
    sash, shoes = still(made["sash"], "sash_still"), still(made["shoes"], "shoes_still")
    scarf = still(made["scarf"], "scarf_still")
    for item in [body, *made.values(), *hats["cap"], *hats["hat"]]:
        item.hide_render = True
    parts = (skin, shirt, trousers, sash, shoes, scarf)
    drop = min(vertex.co.z for item in (skin, shoes) for vertex in item.data.vertices)
    for item in parts:
        item.data.transform(Matrix.Translation((0.0, 0.0, -drop)))
    lift = Vector((0.0, 0.0, -drop))
    bones = rig.pose.bones
    place = lambda bone: np.array(bones[bone].head + lift)
    chest_turn = rest_to_pose(rig, "spine02").to_3x3()
    ahead = np.array((chest_turn @ Vector((0.0, -1.0, 0.0))).normalized())
    marks = {
        "hand_l": place("finger3-1.L"),
        "hand_r": place("finger3-1.R"),
        "face": np.array((bones["head"].tail + bones["head"].head) / 2 + lift),
        "floor": 0.0,
        "ahead": ahead,
        "belly": place("spine04") + ahead * 0.1,
        "chest": place("spine02") + ahead * 0.09,
    }
    for side in ("l", "r"):
        for mark, bone in (("elbow", "lowerarm01"), ("wrist", "wrist"), ("knee", "lowerleg01"), ("hip", "upperleg01"), ("shoulder", "upperarm01")):
            marks[f"{mark}_{side}"] = place(f"{bone}.{side.upper()}")
    seat = min(vertex.co.z for vertex in trousers.data.vertices if abs(vertex.co.x) < 0.12)

    whole_rest = whole(body)
    in_scalp = group_mask(whole_rest, "scalp")
    in_kept = group_mask(whole_rest, "kept")
    eyes = {side: group_mask(whole_rest, f"helper-{side}-eye")[in_kept] for side in ("l", "r")}
    bpy.data.objects.remove(whole_rest)
    scalp_points = in_scalp[in_kept]
    if len(scalp_points) != len(skin.data.vertices):
        raise SystemExit(f"the body has {len(skin.data.vertices)} points and its scalp list {len(scalp_points)}")
    skin_points = np.array([vertex.co for vertex in skin.data.vertices])
    for side in ("l", "r"):
        marks[f"eye_{side}"] = skin_points[eyes[side]].mean(axis=0)
    skin.data.calc_loop_triangles()
    scalp_of = [all(scalp_points[i] for i in triangle.vertices) for triangle in skin.data.loop_triangles]
    scalp_tree = tree_of(skin)
    sources = [(SKIN, scalp_tree, 0.0015), (SHIRT, tree_of(shirt), 0.0), (TROUSERS, tree_of(trousers), 0.0), (SASH, tree_of(sash), 0.001), (SHOE, tree_of(shoes), 0.001), (NECK, tree_of(scarf), 0.001)]

    high = remeshed(joined((skin, shirt, trousers, sash, shoes, scarf), "high"), VOXEL)
    high_points = np.array([vertex.co for vertex in high.data.vertices])
    high_normals = np.array([vertex.normal for vertex in high.data.vertices])
    print(name, "high", len(high.data.polygons), "faces")
    kind = kinds(high_points, sources, scalp_tree, scalp_of)
    set_colours(high, *paint(high_points, high_normals, kind, marks, seed=7))

    cap_high, caps = hat_meshes(hats, "cap", lift, marks)
    hat_high, brims = hat_meshes(hats, "hat", lift, marks)
    low, shares = lowered(high, marks, NEAR)
    unwrap(low, 0.0, BODY_ROWS)
    for item in parts:
        item.hide_render = True
    bake([(high, low), (cap_high, caps[0]), (hat_high, brims[0])], args.textures, args.size, folder, f"miner_{name}")
    low.data.materials.clear()
    assign(low, high_points, kind)
    for part, items in (("cap", caps), ("hat", brims)):
        for item in items:
            part_materials(item)
            item.data.polygons.foreach_set("material_index", np.full(len(item.data.polygons), PARTS.index(part), np.int32))

    counts = {"near": export((low, caps[0], brims[0]), folder / f"miner_{name}.glb")}
    for level, (label, triangles) in enumerate((("mid", MID), ("far", FAR)), 1):
        coarse = duplicate(low, label)
        fewer(coarse, triangles)
        tidy(coarse)
        counts[label] = export((coarse, caps[level], brims[level]), folder / f"miner_{name}_{label}.glb")
    points = np.array([vertex.co for vertex in low.data.vertices])
    middle = points[np.abs(points[:, 0]) < 0.16]
    told = lambda values: [round(float(value), 3) for value in values]
    facts = {
        "pose": name,
        "triangles": counts,
        "near_head": shares["head"],
        "near_hands": shares["hands"],
        "seat_m": round(seat, 3),
        "high_faces": len(high.data.polygons),
        "axes": "x to his left, y behind him, z up, metres, feet on z 0",
        "chest": told(marks["chest"]),
        "ahead": told(marks["ahead"]),
        "hand_l": told(marks["hand_l"]),
        "hand_r": told(marks["hand_r"]),
        "elbow_l": told(marks["elbow_l"]),
        "elbow_r": told(marks["elbow_r"]),
        "low": told(points.min(axis=0)),
        "high": told(points.max(axis=0)),
        "rear_m": round(float(middle[(middle[:, 2] > 0.3) & (middle[:, 2] < 0.75)][:, 1].max(initial=-9.0)), 3),
        "front_m": round(float(middle[(middle[:, 2] > 0.55) & (middle[:, 2] < 0.8)][:, 1].min(initial=9.0)), 3),
    }
    (folder / f"miner_{name}.json").write_text(json.dumps(facts, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(facts))
    bpy.ops.wm.save_as_mainfile(filepath=str(Path(args.work) / f"miner_{name}.blend"))


def full(args):
    for name in args.poses:
        one(args, name)
