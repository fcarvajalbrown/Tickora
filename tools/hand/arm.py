import argparse
import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "miner"))
sys.path.insert(0, str(HERE))

from dress import duplicate, group_mask, largest, whole
from miner import activate, direction, human, palm_normal, palm_signs, spin, still

from folds import CUFF_AT, FOREARM_M, SLEEVE_END, SLEEVE_POWER, big_folds, held_folds
from form import formed
from grip import close_on_a_bar
import handle
from holds import POSES

SIDE = "L"
SKIN, SLEEVE = "hand_flesh", "hand_sleeve"
SKIN_REACH = 0.34
SLEEVE_ROUND, SLEEVE_ALONG = 24, 60
EVEN_PASSES = 24
FINGERS = (2, 3, 4, 5)
STEADY_ROW = 12
LINING_M, LINING_IS_PAINTED = 0.02, (0.01, 0.0112)
CUFF_HANGS_M, CUFF_WIDER_M, CLOTH_HANGS_M = 0.008, 0.003, 0.004


def bone_line(rig, name):
    bone = rig.data.bones[name]
    return np.array(bone.head_local), np.array(bone.tail_local)


def arm_frame(rig):
    shoulder, _ = bone_line(rig, f"upperarm01.{SIDE}")
    elbow, _ = bone_line(rig, f"lowerarm01.{SIDE}")
    wrist, _ = bone_line(rig, f"wrist.{SIDE}")
    return shoulder, elbow, wrist


def along_arm(points, rig):
    shoulder, elbow, wrist = arm_frame(rig)
    fore = ((points - wrist) @ (elbow - wrist)) / ((elbow - wrist) @ (elbow - wrist))
    upper = 1.0 + ((points - elbow) @ (shoulder - elbow)) / ((shoulder - elbow) @ (shoulder - elbow))
    return np.where(fore < 1.0, fore, np.maximum(upper, 1.0))


def of_the_arm(points, rig):
    shoulder, elbow, wrist = arm_frame(rig)
    knuckle, _ = bone_line(rig, f"finger3-1.{SIDE}")
    near = np.full(len(points), 9.0)
    for first, second in ((shoulder, elbow), (elbow, wrist), (wrist, knuckle)):
        line = second - first
        share = np.clip((points - first) @ line / (line @ line), 0.0, 1.0)
        near = np.minimum(near, np.linalg.norm(points - (first + share[:, None] * line), axis=1))
    return (near < 0.13) & (np.abs(points[:, 0]) > 0.2)


def cut_faces(item, keep):
    work = bmesh.new()
    work.from_mesh(item.data)
    work.verts.ensure_lookup_table()
    bmesh.ops.delete(work, geom=[vertex for vertex in work.verts if not keep[vertex.index]], context="VERTS")
    work.to_mesh(item.data)
    work.free()


def subdivided(item, levels):
    modifier = item.modifiers.new("finer", "SUBSURF")
    modifier.levels = levels
    modifier.uv_smooth = "NONE"
    activate(item)
    bpy.ops.object.modifier_apply(modifier="finer")
    item.data.polygons.foreach_set("use_smooth", np.ones(len(item.data.polygons), bool))


def skin_of(rest, rig):
    points = np.array([vertex.co for vertex in rest.data.vertices])
    side = (points[:, 0] > 0.16 if SIDE == "L" else points[:, 0] < -0.16) & of_the_arm(points, rig)
    keep = group_mask(rest, "body") & side & (along_arm(points, rig) < SKIN_REACH)
    skin = duplicate(rest, "skin")
    cut_faces(skin, keep)
    largest(skin)
    skin.data.uv_layers[0].name = "mh"
    atlas = skin.data.uv_layers.new(name="atlas")
    skin.data.uv_layers.active = atlas
    atlas.active_render = True
    activate(skin)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(margin=0.012)
    bpy.ops.object.mode_set(mode="OBJECT")
    nails = skin.vertex_groups["fingernails"].index
    layer = skin.data.color_attributes.new("nail", "FLOAT_COLOR", "POINT")
    values = np.zeros((len(skin.data.vertices), 4), np.float32)
    for vertex in skin.data.vertices:
        values[vertex.index, 0] = max((g.weight for g in vertex.groups if g.group == nails), default=0.0)
    layer.data.foreach_set("color", values.ravel())
    skin.data.polygons.foreach_set("use_smooth", np.ones(len(skin.data.polygons), bool))
    return skin


def tube_uv(points, rig):
    shoulder, elbow, wrist = arm_frame(rig)
    part = along_arm(points, rig)
    axis = np.where((part < 1.0)[:, None], elbow - wrist, shoulder - elbow)
    axis = axis / np.linalg.norm(axis, axis=1)[:, None]
    base = np.where((part < 1.0)[:, None], wrist, elbow)
    spoke = points - base
    spoke = spoke - axis * np.sum(spoke * axis, axis=1)[:, None]
    first = np.cross(elbow - wrist, (0.0, 0.0, 1.0))
    first = first / np.linalg.norm(first)
    second = np.cross(axis, first)
    turn = np.arctan2(np.sum(spoke * second, axis=1), spoke @ first) / (2.0 * math.pi) + 0.5
    return turn, (part - CUFF_AT) / (SLEEVE_END - CUFF_AT)


def sleeve_of(rest, rig):
    points = np.array([vertex.co for vertex in rest.data.vertices])
    part = along_arm(points, rig)
    side = (points[:, 0] > 0.16 if SIDE == "L" else points[:, 0] < -0.16) & of_the_arm(points, rig)
    keep = group_mask(rest, "body") & side & (part > CUFF_AT - 0.1) & (part < SLEEVE_END + 0.15)
    core = duplicate(rest, "core")
    cut_faces(core, keep)
    core_points = np.array([vertex.co for vertex in core.data.vertices])
    core_part = along_arm(core_points, rig)
    shoulder, elbow, wrist = arm_frame(rig)
    shares = CUFF_AT + (SLEEVE_END - CUFF_AT) * (np.arange(SLEEVE_ALONG + 1) / SLEEVE_ALONG) ** SLEEVE_POWER
    line = np.array([wrist + (elbow - wrist) * at if at < 1.0 else elbow + (shoulder - elbow) * (at - 1.0) for at in shares])
    centres, radii = [], []
    for at, on_line in zip(shares, line):
        weight = np.exp(-(((core_part - at) / 0.05) ** 2)) + 1e-12
        middle = (core_points * weight[:, None]).sum(axis=0) / weight.sum()
        centres.append(middle)
        radii.append(float((np.linalg.norm(core_points - middle, axis=1) * weight).sum() / weight.sum()))
    radii = np.array(radii)
    aside = np.array(centres) - line
    for _ in range(6):
        line[1:-1] = (line[:-2] + 2.0 * line[1:-1] + line[2:]) / 4.0
    lengthwise = np.gradient(line, axis=0)
    lengthwise /= np.linalg.norm(lengthwise, axis=1)[:, None]
    aside -= lengthwise * np.sum(aside * lengthwise, axis=1)[:, None]
    for _ in range(EVEN_PASSES):
        radii[1:-1] = (radii[:-2] + 2.0 * radii[1:-1] + radii[2:]) / 4.0
        aside[1:-1] = (aside[:-2] + 2.0 * aside[1:-1] + aside[2:]) / 4.0
    centres = line + aside
    first = np.cross(lengthwise, (0.0, 0.0, 1.0))
    first /= np.linalg.norm(first, axis=1)[:, None]
    second = np.cross(lengthwise, first)
    rows, columns = np.meshgrid(np.arange(SLEEVE_ALONG + 1), np.arange(SLEEVE_ROUND), indexing="ij")
    u = columns / SLEEVE_ROUND
    v = (rows / SLEEVE_ALONG) ** SLEEVE_POWER
    angle = 2.0 * math.pi * u
    reach = radii[:, None] + big_folds(u, v)
    fray = 0.0012 * np.sin(angle * 5.0 + 1.3) * np.sin(angle * 7.0) * (rows == 0)
    rings = centres[:, None, :] + (first[:, None, :] * np.cos(angle)[..., None] + second[:, None, :] * np.sin(angle)[..., None]) * reach[..., None] + lengthwise[:, None, :] * fray[..., None]
    vertices = [tuple(p) for p in rings.reshape(-1, 3)]
    lip = len(vertices)
    inner = centres[0] + (first[0] * np.cos(angle[0])[:, None] + second[0] * np.sin(angle[0])[:, None]) * (radii[0] + 0.001) + lengthwise[0] * 0.015
    vertices += [tuple(p) for p in inner]
    faces, places = [], []
    index = lambda row, column: row * SLEEVE_ROUND + column % SLEEVE_ROUND
    for row in range(SLEEVE_ALONG):
        for column in range(SLEEVE_ROUND):
            faces.append((index(row, column), index(row, column + 1), index(row + 1, column + 1), index(row + 1, column)))
            low, high = (row / SLEEVE_ALONG) ** SLEEVE_POWER, ((row + 1) / SLEEVE_ALONG) ** SLEEVE_POWER
            left, right = column / SLEEVE_ROUND, (column + 1) / SLEEVE_ROUND
            places.append(((left, low), (right, low), (right, high), (left, high)))
    for column in range(SLEEVE_ROUND):
        after = (column + 1) % SLEEVE_ROUND
        faces.append((lip + column, lip + after, index(0, after), index(0, column)))
        left, right = column / SLEEVE_ROUND, (column + 1) / SLEEVE_ROUND
        places.append(((left, 0.0), (right, 0.0), (right, 0.004), (left, 0.004)))
    mesh = bpy.data.meshes.new("sleeve")
    mesh.from_pydata(vertices, [], faces)
    layer = mesh.uv_layers.new(name="atlas")
    layer.data.foreach_set("uv", np.array(places, np.float32).ravel())
    sleeve = bpy.data.objects.new("sleeve", mesh)
    bpy.context.collection.objects.link(sleeve)
    mesh.update()
    out = rings[3, 0] - centres[3]
    if float(out @ np.array(mesh.polygons[3 * SLEEVE_ROUND].normal)) < 0:
        mesh.flip_normals()
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    weigh(sleeve, core)
    bpy.data.objects.remove(core)
    return sleeve


def weigh(item, source):
    for group in source.vertex_groups:
        item.vertex_groups.new(name=group.name)
    modifier = item.modifiers.new("weights", "DATA_TRANSFER")
    modifier.object = source
    modifier.use_vert_data = True
    modifier.data_types_verts = {"VGROUP_WEIGHTS"}
    modifier.vert_mapping = "POLYINTERP_NEAREST"
    modifier.layers_vgroup_select_src = "ALL"
    modifier.layers_vgroup_select_dst = "NAME"
    activate(item)
    bpy.ops.object.modifier_apply(modifier="weights")


def bake_skin(skin, args):
    high = duplicate(skin, "skin_high")
    subdivided(high, 3)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    material = bpy.data.materials.new("bake")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    glow = nodes.new("ShaderNodeEmission")
    plain = nodes.new("ShaderNodeBsdfDiffuse")
    where = nodes.new("ShaderNodeNewGeometry")
    mapped = nodes.new("ShaderNodeUVMap")
    mapped.uv_map = "mh"
    photo = nodes.new("ShaderNodeTexImage")
    photo.image = bpy.data.images.load(args.skin)
    photo.image.colorspace_settings.name = "Non-Color"
    links.new(mapped.outputs["UV"], photo.inputs["Vector"])
    nail = nodes.new("ShaderNodeAttribute")
    nail.attribute_name = "nail"
    target = nodes.new("ShaderNodeTexImage")
    nodes.active = target
    high.data.materials.clear()
    high.data.materials.append(material)
    for item in bpy.data.objects:
        item.hide_render = item is not high
    activate(high)
    found = {}
    sources = (("position", where.outputs["Position"], "EMIT", 1), ("normal", where.outputs["Normal"], "EMIT", 1), ("photo", photo.outputs["Color"], "EMIT", 1), ("nail", nail.outputs["Color"], "EMIT", 1), ("shade", None, "AO", 48))
    for name, source, kind, samples in sources:
        picture = bpy.data.images.new(name, args.size, args.size, float_buffer=True)
        picture.colorspace_settings.name = "Non-Color"
        target.image = picture
        if source is None:
            links.new(plain.outputs[0], out.inputs["Surface"])
        else:
            links.new(source, glow.inputs["Color"])
            links.new(glow.outputs[0], out.inputs["Surface"])
        scene.cycles.samples = samples
        bpy.ops.object.bake(type=kind, margin=0, use_clear=True)
        values = np.empty(args.size * args.size * 4, np.float32)
        picture.pixels.foreach_get(values)
        found[name] = values.reshape(args.size, args.size, 4)[::-1, :, :3].copy()
        bpy.data.images.remove(picture)
    bpy.data.objects.remove(high)
    return found


def laid_straight(sleeve, along):
    points = np.array([vertex.co for vertex in sleeve.data.vertices])
    rings = points[: (SLEEVE_ALONG + 1) * SLEEVE_ROUND].reshape(SLEEVE_ALONG + 1, SLEEVE_ROUND, 3)
    lip = points[(SLEEVE_ALONG + 1) * SLEEVE_ROUND :]
    along = np.array(along)
    start = rings[0].mean(axis=0)
    first = rings[0, 0] - start
    first -= along * (first @ along)
    first /= np.linalg.norm(first)
    second = np.cross(along, first)
    second *= np.sign((rings[0, SLEEVE_ROUND // 4] - start) @ second)
    rows, columns = np.meshgrid(np.arange(SLEEVE_ALONG + 1), np.arange(SLEEVE_ROUND), indexing="ij")
    u, v = columns / SLEEVE_ROUND, (rows / SLEEVE_ALONG) ** SLEEVE_POWER
    spokes = first * np.cos(2.0 * math.pi * u)[..., None] + second * np.sin(2.0 * math.pi * u)[..., None]
    slim = float(np.linalg.norm(lip - lip.mean(axis=0), axis=1).mean())
    reach = slim + CUFF_WIDER_M + 0.012 * v + held_folds(u, v)
    below = np.clip(-spokes[..., 2], 0.0, 1.0)
    reach += below * (CUFF_HANGS_M * np.exp(-((v / 0.09) ** 2)) + CLOTH_HANGS_M * np.sin(math.pi * np.clip(v / 0.5, 0.0, 1.0)))
    steady = rings[STEADY_ROW].mean(axis=0)
    middle = steady - along * ((steady - start) @ along)
    share = np.clip(rows[:, 0] / STEADY_ROW, 0.0, 1.0)[:, None]
    centres = start * (1.0 - share) + middle * share + along * (v[:, 0] * (SLEEVE_END - CUFF_AT) * FOREARM_M)[:, None]
    rings = centres[:, None, :] + spokes * reach[..., None]
    lip = centres[0] + spokes[0] * slim + along * LINING_M
    sleeve.data.vertices.foreach_set("co", np.vstack([rings.reshape(-1, 3), lip]).astype(np.float32).ravel())
    places = sleeve.data.uv_layers["atlas"].data
    for face in sleeve.data.polygons[SLEEVE_ALONG * SLEEVE_ROUND :]:
        for loop in face.loop_indices:
            inside = sleeve.data.loops[loop].vertex_index >= (SLEEVE_ALONG + 1) * SLEEVE_ROUND
            places[loop].uv[1] = LINING_IS_PAINTED[int(inside)]
    sleeve.data.update()


def marks_of(rig, signs):
    bones = {}
    for bone in rig.data.bones:
        if bone.name.endswith("." + SIDE) and bone.name.startswith(("finger", "metacarpal", "wrist", "lowerarm")):
            bones[bone.name[:-2]] = [list(bone.head_local), list(bone.tail_local)]
    for bone in rig.pose.bones:
        bone.matrix_basis = Matrix.Identity(4)
    bpy.context.view_layer.update()
    return {"bones": bones, "palm": list(palm_normal(rig, SIDE, signs[SIDE]))}


def curl(rig, signs, spec):
    bones = rig.pose.bones
    normal = palm_normal(rig, SIDE, signs[SIDE])
    hinges = {finger: direction(bones[f"finger{finger}-1.{SIDE}"]).cross(normal).normalized() for finger in FINGERS}
    toward = (normal + direction(bones[f"finger2-1.{SIDE}"]) * 0.6).normalized()
    thumb = direction(bones[f"finger1-2.{SIDE}"]).cross(toward).normalized()
    for finger, degrees in zip(FINGERS, spec.get("spread", (0, 0, 0, 0))):
        spin(bones[f"finger{finger}-1.{SIDE}"], normal, degrees)
    for finger, bends in zip(FINGERS, spec["fingers"]):
        for joint, degrees in enumerate(bends, 1):
            spin(bones[f"finger{finger}-{joint}.{SIDE}"], hinges[finger], degrees)
    for joint, (bend, swing) in enumerate(spec["thumb"], 1):
        bone = bones[f"finger1-{joint}.{SIDE}"]
        spin(bone, thumb, bend)
        spin(bone, normal, swing)


def hand_axes(rig):
    bones = rig.pose.bones
    joints = lambda finger: [bones[f"finger{finger}-{joint}.{SIDE}"].head for joint in (1, 2, 3)] + [bones[f"finger{finger}-3.{SIDE}"].tail]
    middle = sum((sum(joints(finger), Vector()) / 4.0 for finger in FINGERS), Vector()) / 4.0
    bar = (bones[f"finger2-1.{SIDE}"].head - bones[f"finger5-1.{SIDE}"].head).normalized()
    wrist = bones[f"wrist.{SIDE}"].head.copy()
    knuckle = bones[f"finger3-1.{SIDE}"].head.copy()
    return middle, bar, wrist, knuckle


def frame(first, second):
    x = Vector(first).normalized()
    y = (Vector(second) - x * Vector(second).dot(x)).normalized()
    return Matrix((x, y, x.cross(y))).transposed()


def placed(rig, spec, held=None, lies=None):
    middle, bar, wrist, knuckle = hand_axes(rig)
    if held is not None:
        middle = rig.pose.bones[f"metacarpal2.{SIDE}"].matrix @ held
    if lies is not None:
        bar = rig.pose.bones[f"metacarpal2.{SIDE}"].matrix.to_3x3() @ lies
    fore = -direction(rig.pose.bones[f"lowerarm02.{SIDE}"])
    if spec["kind"] == "grip":
        now, origin = frame(bar, fore), middle
    else:
        now, origin = frame(knuckle - wrist, bar), wrist
    wanted = frame(spec["first"], spec["second"])
    turn = wanted @ now.transposed()
    return Matrix.Translation(Vector(spec["at"])) @ turn.to_4x4() @ Matrix.Translation(-origin)


def aim_wrist(rig, spec):
    middle, bar, wrist, knuckle = hand_axes(rig)
    fore = -direction(rig.pose.bones[f"lowerarm02.{SIDE}"])
    if spec["kind"] == "grip":
        now = frame(bar, fore)
        wanted = frame(spec["first"], spec["second"])
    else:
        now = frame(knuckle - wrist, bar)
        wanted = frame(spec["first"], spec["second"])
    local = wanted.transposed() @ Vector(spec["forearm"]).normalized()
    there = (now @ local).normalized()
    bone = rig.pose.bones[f"wrist.{SIDE}"]
    swing = there.rotation_difference(fore)
    angle = min(swing.angle, math.radians(spec.get("most", 55.0)))
    if angle > 1e-4:
        spin(bone, swing.axis, math.degrees(angle))


def held_handle(at, turned):
    points, faces, places = handle.shape(at, turned)
    mesh = bpy.data.meshes.new(handle.MATERIAL)
    mesh.from_pydata([tuple(point) for point in points], [], faces)
    layer = mesh.uv_layers.new(name="atlas")
    layer.data.foreach_set("uv", np.array([spot for face in places for spot in face], np.float32).ravel())
    mesh.materials.append(bpy.data.materials.get(handle.MATERIAL) or bpy.data.materials.new(handle.MATERIAL))
    item = bpy.data.objects.new(handle.MATERIAL, mesh)
    bpy.context.collection.objects.link(item)
    activate(item)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.delete_loose()
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    mesh.set_sharp_from_angle(angle=math.radians(50.0))
    return item


def posed(rig, signs, skin, sleeve, name):
    spec = POSES[name]
    for bone in rig.pose.bones:
        bone.matrix_basis = Matrix.Identity(4)
    bpy.context.view_layer.update()
    if "bar" in spec:
        held, lies = close_on_a_bar(rig, signs, SIDE, skin, spec)
    else:
        held = lies = None
        curl(rig, signs, spec)
        for _ in range(3):
            aim_wrist(rig, spec)
    place = placed(rig, spec, held, lies)
    made = []
    bar = held_handle(*spec["handle"]) if "handle" in spec else None
    spent = sum(len(polygon.vertices) - 2 for polygon in bar.data.polygons) if bar else 0
    for item, material in ((skin, SKIN), (sleeve, SLEEVE)):
        modifier = item.modifiers.new("rig", "ARMATURE")
        modifier.object = rig
        modifier.use_deform_preserve_volume = True
        copy = still(item, f"{name}_{material}")
        item.modifiers.remove(modifier)
        if material == SKIN:
            formed(copy, rig, SIDE, signs[SIDE], spent)
        copy.data.transform(place)
        if spec.get("mirror"):
            copy.data.transform(Matrix.Scale(-1.0, 4, (0.0, 1.0, 0.0)))
            copy.data.flip_normals()
        if "straight" in spec and material == SLEEVE:
            x, y, z = Vector(spec["forearm"]).normalized()
            copy.data.polygons.foreach_set("use_smooth", np.ones(len(copy.data.polygons), bool))
            laid_straight(copy, (x, -y if spec.get("mirror") else y, z))
        copy.matrix_world = Matrix.Identity(4)
        while len(copy.data.uv_layers) > 1:
            copy.data.uv_layers.remove(next(layer for layer in copy.data.uv_layers if layer.name != "atlas"))
        copy.data.materials.clear()
        copy.data.materials.append(bpy.data.materials.get(material) or bpy.data.materials.new(material))
        made.append(copy)
    if bar:
        made.append(bar)
    elbow = place @ rig.pose.bones[f"lowerarm01.{SIDE}"].head
    wrist = place @ rig.pose.bones[f"wrist.{SIDE}"].head
    print(name, "wrist", [round(v, 3) for v in wrist], "elbow", [round(v, 3) for v in elbow])
    return made


def export(items, path):
    for item in items:
        activate(item)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.quads_convert_to_tris()
        bpy.ops.object.mode_set(mode="OBJECT")
    activate(*items)
    bpy.ops.object.join()
    whole_item = bpy.context.view_layer.objects.active
    whole_item.name = path.stem
    bpy.ops.export_scene.gltf(filepath=str(path), use_selection=True, export_format="GLB", export_yup=True, export_apply=False, export_skins=False, export_morph=False, export_animations=False, export_materials="EXPORT", export_image_format="NONE", export_vertex_color="NONE")
    counts = {}
    for polygon in whole_item.data.polygons:
        name = whole_item.data.materials[polygon.material_index].name
        counts[name] = counts.get(name, 0) + len(polygon.vertices) - 2
    return whole_item, counts


def look(items, path, eye, at):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 12
    scene.render.resolution_x, scene.render.resolution_y = 960, 540
    if scene.world is None:
        scene.world = bpy.data.worlds.new("plain")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.6
    camera = bpy.data.objects.get("look") or bpy.data.objects.new("look", bpy.data.cameras.new("look"))
    if camera.name not in bpy.context.collection.objects:
        bpy.context.collection.objects.link(camera)
    camera.data.lens = 28.0
    camera.location = eye
    camera.rotation_euler = (Vector(at) - Vector(eye)).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera
    if "key" not in bpy.data.objects:
        lamp = bpy.data.objects.new("key", bpy.data.lights.new("key", "POINT"))
        lamp.data.energy = 30.0
        bpy.context.collection.objects.link(lamp)
    bpy.data.objects["key"].location = Vector(eye) + Vector((0.0, 0.3, 0.3))
    for item in bpy.data.objects:
        if item.type == "MESH":
            item.hide_render = item not in items
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def main():
    parser = argparse.ArgumentParser(description="Make the player's arms: the miner's own hand and forearm from MPFB, a loose sleeve, posed for each thing held, with the pictures of skin and cloth baked once in the rest pose.")
    parser.add_argument("poses", nargs="*")
    parser.add_argument("--out", required=True)
    parser.add_argument("--textures", required=True)
    parser.add_argument("--skin", required=True)
    parser.add_argument("--size", type=int, default=2048)
    parser.add_argument("--no-bake", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    folder = Path(args.out)
    body, rig = human()
    signs = palm_signs(rig)
    rest = whole(body)
    skin = skin_of(rest, rig)
    sleeve = sleeve_of(rest, rig)
    bpy.data.objects.remove(rest)
    body.hide_render = True
    facts = marks_of(rig, signs)
    if not args.no_bake:
        for name, values in bake_skin(skin, args).items():
            np.save(folder / f"skin_{name}.npy", values.astype(np.float32))
    facts["triangles"] = {}
    for name in args.poses or list(POSES):
        made = posed(rig, signs, skin, sleeve, name)
        look(made, folder / f"{name}_grey.png", POSES[name]["eye"], POSES[name]["toward"])
        side = -1.0 if POSES[name].get("mirror") else 1.0
        for view, (x, y, z) in (("back", (-0.12, 0.05, 0.3)), ("thumb", (0.0, -0.3, 0.1)), ("palm", (0.1, 0.1, -0.3))):
            centre = Vector(POSES[name]["at"])
            look(made, folder / f"{name}_{view}.png", centre + Vector((x, y * side, z)), centre)
        _, counts = export(made, folder / f"{name}.glb")
        facts["triangles"][name] = counts
    (folder / "arm.json").write_text(json.dumps(facts, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(facts["triangles"]))


if __name__ == "__main__":
    main()
