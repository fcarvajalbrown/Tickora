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
NEAR, MID, FAR = 16000, 5000, 1500
CAGE = 0.004
SHADE = 0.55
PARTS = ("skin", "shirt", "trousers", "extra", "cap")
SKIN, SHIRT, TROUSERS, SASH, SHOE, HAIR, CAP, NECK = range(8)
PART_OF = {SKIN: 0, HAIR: 0, SHIRT: 1, TROUSERS: 2, SASH: 3, SHOE: 3, CAP: 4, NECK: 3}
COLOURS = {
    SKIN: (0.15, 0.1, 0.08),
    HAIR: (0.006, 0.005, 0.005),
    SHIRT: (0.145, 0.133, 0.108),
    TROUSERS: (0.032, 0.029, 0.027),
    SASH: (0.115, 0.102, 0.08),
    SHOE: (0.01, 0.008, 0.007),
    CAP: (0.014, 0.011, 0.009),
    NECK: (0.13, 0.014, 0.011),
}
COAL = np.array((0.005, 0.005, 0.005))
DUST = np.array((0.095, 0.095, 0.105))
CAP_ROWS = 0.88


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
    belly = smooth(waist + 0.01, waist + 0.1, z) * (1 - smooth(neck - 0.2, neck - 0.06, z))
    shirt_offset = 0.007 + 0.038 * belly * (1 - sleeve) + 0.034 * sleeve * smooth(0.2, 0.26, np.abs(x))
    shirt = cut(rest, "shirt", shirt_keep, shirt_offset)
    trousers_keep = tights & (z < waist + 0.04) & (z > ankle)
    loose = 0.012 + 0.05 * (1 - smooth(waist - 0.12, waist, z))
    inner = np.where(z < crotch + 0.06, np.maximum(0.006, np.abs(x) * 0.5), 1.0)
    trousers = cut(rest, "trousers", trousers_keep, np.minimum(loose, inner))
    sash_keep = tights & (z > waist - 0.06) & (z < waist + 0.065)
    sash = cut(rest, "sash", sash_keep, 0.02 + 0.006 * np.sin(z * 260.0))
    neck_keep = skin & (z > neck - 0.015) & (z < neck + 0.05) & (np.abs(x) < 0.09) & (y > head[1] - 0.09)
    scarf = cut(rest, "scarf", neck_keep, 0.011 + 0.006 * np.sin(z * 300.0 + x * 40.0))
    shoe_keep = skin & (z < ankle - 0.012)
    shoes = cut(rest, "shoes", shoe_keep, np.full(len(points), 0.008))
    scalp = group_mask(rest, "scalp")
    top = points[scalp][:, 2].max()
    brow = top - 0.07
    rim = brow - (y - head[1]) * 0.1
    cap_keep = skin & (z > rim) & (z > neck + 0.1)
    above = z - rim
    lift = 0.009 + 0.014 * smooth(0.0, 0.06, above) + 0.006 * (1 - smooth(0.0, 0.022, above))
    cap = cut(rest, "cap", cap_keep, lift)
    peak = [vertex for vertex in cap.data.vertices if vertex.co.y < head[1] - 0.075 and vertex.co.z - (brow - (vertex.co.y - head[1]) * 0.1) < 0.03]
    for vertex in peak:
        reach = 1 - smooth(0.0, 0.03, vertex.co.z - (brow - (vertex.co.y - head[1]) * 0.1))
        vertex.co.y -= 0.065 * reach
        vertex.co.z -= 0.016 * reach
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
    for item, thickness, side in ((sash, 0.032, -1.0), (shoes, 0.013, -1.0), (cap, 0.012, 1.0), (scarf, 0.022, -1.0)):
        follow(item, rig)
        solid = item.modifiers.new("solid", "SOLIDIFY")
        solid.thickness = thickness
        solid.offset = side
    return {"shirt": shirt, "trousers": trousers, "sash": sash, "shoes": shoes, "cap": cap, "scarf": scarf}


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


def paint(points, normals, kind, marks, seed):
    colour = np.array([COLOURS[k] for k in range(8)])[kind]
    z = points[:, 2]
    blotch = cloudy(points, (9, 9, 9), seed)
    fine = cloudy(points, (70, 70, 70), seed + 5, 3)
    streak = cloudy(points, (55, 55, 5), seed + 9, 3)
    hands = np.minimum(np.linalg.norm(points - marks["hand_l"], axis=1), np.linalg.norm(points - marks["hand_r"], axis=1))
    face = np.linalg.norm(points - marks["face"], axis=1)
    near_hand = 1 - smooth(0.05, 0.34, hands)
    near_face = 1 - smooth(0.07, 0.2, face)
    up = normals[:, 2]

    skin = (kind == SKIN) | (kind == HAIR)
    coal = smooth(0.36, 0.82, blotch + 0.34 * near_hand + 0.14 * near_face + 0.1 * fine)
    coal = np.clip(coal + 0.5 * near_hand * smooth(0.3, 0.6, fine), 0, 1)
    sweat = smooth(0.6, 0.74, streak) * (1 - near_hand) * smooth(0.0, 0.3, 1 - np.abs(up))
    coal = coal * (1 - 0.75 * sweat)
    veil = 0.14 + 0.2 * smooth(0.3, 0.7, cloudy(points, (20, 20, 20), seed + 3))
    skin_colour = colour * (0.86 + 0.28 * fine)[:, None]
    skin_colour = skin_colour * (1 - veil[:, None]) + DUST * veil[:, None]
    skin_colour = skin_colour * (1 - 0.84 * coal[:, None]) + COAL * 0.84 * coal[:, None]
    skin_colour = skin_colour * (1 - 0.3 * sweat[:, None]) + np.array(COLOURS[SKIN]) * 0.8 * 0.3 * sweat[:, None]

    low = 1 - smooth(marks["floor"] + 0.02, marks["floor"] + 0.45, z)
    grime = smooth(0.25, 0.9, blotch * 0.8 + 0.25 * fine + 0.25 * near_hand + 0.2 * low)
    smear = smooth(0.5, 0.9, cloudy(points, (14, 14, 6), seed + 21)) * 0.55
    stain = smooth(0.55, 0.8, cloudy(points, (6, 6, 9), seed + 31))
    cloth_colour = colour * (0.8 + 0.34 * fine)[:, None]
    yellowed = cloth_colour * np.array((0.86, 0.78, 0.6))
    cloth_colour = cloth_colour * (1 - 0.45 * stain[:, None]) + yellowed * 0.45 * stain[:, None]
    dirt = np.clip(0.55 * grime + smear, 0, 0.85) * np.where(kind == NECK, 0.5, 1.0)
    cloth_colour = cloth_colour * (1 - dirt[:, None]) + (COAL * 1.8) * dirt[:, None]
    dusty = smooth(0.3, 0.9, up) * 0.3 * (kind == TROUSERS)
    cloth_colour = cloth_colour * (1 - dusty[:, None]) + DUST * 0.8 * dusty[:, None]

    hair = (kind == HAIR)[:, None]
    skin_colour = np.where(hair, np.array(COLOURS[HAIR]) * (0.6 + 0.9 * fine)[:, None] + DUST * 0.06, skin_colour)
    return np.where(skin[:, None], skin_colour, cloth_colour), (~skin).astype(float)


def set_colours(item, colours, cloth_share):
    layer = item.data.color_attributes.new("tint", "FLOAT_COLOR", "POINT")
    values = np.ones((len(colours), 4), np.float32)
    values[:, :3] = colours
    values[:, 3] = cloth_share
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
    bump = nodes.new("ShaderNodeBump")
    bump.inputs["Distance"].default_value = 0.0012
    links.new(ranged(tint.outputs["Alpha"], 0.25, 1.0), bump.inputs["Strength"])
    links.new(height, bump.inputs["Height"])
    plain = nodes.new("ShaderNodeBsdfDiffuse")
    links.new(bump.outputs["Normal"], plain.inputs["Normal"])
    return material, tree, out, glow, plain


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


def near_hands(item, marks):
    centres = np.array([polygon.center for polygon in item.data.polygons])
    apart = np.minimum(np.linalg.norm(centres - marks["hand_l"], axis=1), np.linalg.norm(centres - marks["hand_r"], axis=1))
    return int((apart < 0.13).sum())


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
    weight = np.maximum(1 - smooth(0.1, 0.22, hands), 0.6 * (1 - smooth(0.12, 0.2, np.linalg.norm(points - marks["face"], axis=1))))
    group = rough.vertex_groups.new(name="dense")
    for index, value in enumerate(weight):
        group.add([index], float(value), "REPLACE")
    tries = []
    for invert in (False, True):
        low = duplicate(rough, "low")
        fewer(low, triangles, "dense", 2.0, invert)
        tries.append((near_hands(low, marks), low))
    tries.sort(key=lambda found: found[0])
    print("triangles at the hands, one way and the other:", [count for count, _ in tries])
    bpy.data.objects.remove(tries[0][1])
    bpy.data.objects.remove(rough)
    low = tries[1][1]
    tidy(low)
    return low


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
    material, tree, out, glow, plain = high_material(textures)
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
    for kind, passes, samples in (("colour", "EMIT", 2), ("normal", "NORMAL", 2), ("shade", "AO", 40)):
        picture = bpy.data.images.new(kind, size, size, float_buffer=True)
        picture.colorspace_settings.name = "Non-Color"
        node.image = picture
        tree.links.new((glow if passes == "EMIT" else plain).outputs[0], out.inputs["Surface"])
        scene.cycles.samples = samples
        for high, low in pairs:
            for item in everything:
                item.hide_render = item is not low and item is not high
            activate(high, low)
            bpy.ops.object.bake(type=passes, use_selected_to_active=True, cage_extrusion=CAGE, max_ray_distance=CAGE * 3, margin=8, normal_space="TANGENT", use_clear=False)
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


def assign(low, high_points, kind):
    for name in PARTS:
        low.data.materials.append(bpy.data.materials.get(name) or bpy.data.materials.new(name))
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
    made = garments(body, rig)
    body.modifiers.new("collision", "COLLISION")
    body.collision.thickness_outer = 0.004
    body.collision.cloth_friction = 25.0
    record(rig, name, signs)
    settle()
    folder = Path(args.out)
    folder.mkdir(parents=True, exist_ok=True)

    skin = still(body, "skin_still")
    shirt, trousers = filled(made["shirt"]), filled(made["trousers"])
    sash, shoes, cap = still(made["sash"], "sash_still"), still(made["shoes"], "shoes_still"), still(made["cap"], "cap_still")
    scarf = still(made["scarf"], "scarf_still")
    for item in [body, *made.values()]:
        item.hide_render = True
    parts = (skin, shirt, trousers, sash, shoes, cap, scarf)
    drop = min(vertex.co.z for item in (skin, shoes) for vertex in item.data.vertices)
    for item in parts:
        item.data.transform(Matrix.Translation((0.0, 0.0, -drop)))
    lift = Vector((0.0, 0.0, -drop))
    bones = rig.pose.bones
    marks = {
        "hand_l": np.array(bones["finger3-1.L"].head + lift),
        "hand_r": np.array(bones["finger3-1.R"].head + lift),
        "face": np.array((bones["head"].tail + bones["head"].head) / 2 + lift),
        "floor": 0.0,
    }
    seat = min(vertex.co.z for vertex in trousers.data.vertices if abs(vertex.co.x) < 0.12)

    whole_rest = whole(body)
    in_scalp = group_mask(whole_rest, "scalp")
    in_kept = group_mask(whole_rest, "kept")
    bpy.data.objects.remove(whole_rest)
    scalp_points = in_scalp[in_kept]
    if len(scalp_points) != len(skin.data.vertices):
        raise SystemExit(f"the body has {len(skin.data.vertices)} points and its scalp list {len(scalp_points)}")
    skin.data.calc_loop_triangles()
    scalp_of = [all(scalp_points[i] for i in triangle.vertices) for triangle in skin.data.loop_triangles]
    scalp_tree = tree_of(skin)
    sources = [(SKIN, scalp_tree, 0.0015), (SHIRT, tree_of(shirt), 0.0), (TROUSERS, tree_of(trousers), 0.0), (SASH, tree_of(sash), 0.001), (SHOE, tree_of(shoes), 0.001), (NECK, tree_of(scarf), 0.001)]

    high = remeshed(joined((skin, shirt, trousers, sash, shoes, scarf), "high"), VOXEL)
    high_points = np.array([vertex.co for vertex in high.data.vertices])
    high_normals = np.array([vertex.normal for vertex in high.data.vertices])
    print(name, "high", len(high.data.polygons), "faces")
    kind = kinds(high_points, sources, scalp_tree, scalp_of)
    colours, cloth_share = paint(high_points, high_normals, kind, marks, seed=7)
    set_colours(high, colours, cloth_share)

    cap_high = remeshed(duplicate(cap, "cap_high"), 0.002)
    cap_points = np.array([vertex.co for vertex in cap_high.data.vertices])
    cap_kind = np.full(len(cap_points), CAP, np.int32)
    cap_colours, cap_cloth = paint(cap_points, np.array([vertex.normal for vertex in cap_high.data.vertices]), cap_kind, marks, seed=11)
    set_colours(cap_high, cap_colours, cap_cloth)
    cap_low = duplicate(cap_high, "cap_low")
    fewer(cap_low, 700)
    tidy(cap_low)

    low = lowered(high, marks, NEAR - 700)
    unwrap(low, 0.0, CAP_ROWS)
    unwrap(cap_low, CAP_ROWS + 0.005, 1.0)
    for item in parts:
        item.hide_render = True
    bake([(high, low), (cap_high, cap_low)], args.textures, args.size, folder, f"miner_{name}")
    low.data.materials.clear()
    assign(low, high_points, kind)
    cap_low.data.materials.clear()
    for part in PARTS:
        cap_low.data.materials.append(bpy.data.materials[part])
    cap_low.data.polygons.foreach_set("material_index", np.full(len(cap_low.data.polygons), PARTS.index("cap"), np.int32))

    counts = {"near": export((low, cap_low), folder / f"miner_{name}.glb")}
    for level, triangles, cap_triangles in (("mid", MID, 300), ("far", FAR, 120)):
        coarse, coarse_cap = duplicate(low, level), duplicate(cap_low, f"cap_{level}")
        fewer(coarse, triangles - cap_triangles)
        fewer(coarse_cap, cap_triangles)
        tidy(coarse)
        tidy(coarse_cap)
        counts[level] = export((coarse, coarse_cap), folder / f"miner_{name}_{level}.glb")
    facts = {"pose": name, "triangles": counts, "seat_m": round(seat, 3), "high_faces": len(high.data.polygons)}
    (folder / f"miner_{name}.json").write_text(json.dumps(facts, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(facts))
    bpy.ops.wm.save_as_mainfile(filepath=str(Path(args.work) / f"miner_{name}.blend"))


def full(args):
    for name in args.poses:
        one(args, name)
