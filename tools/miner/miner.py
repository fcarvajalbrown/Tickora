import argparse
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

from poses import POSES

MACRO = {"gender": 1.0, "age": 0.62, "muscle": 0.48, "weight": 0.3, "height": 0.4, "proportions": 0.42}
RACE = {"asian": 0.34, "caucasian": 0.56, "african": 0.1}
KEPT_GROUPS = ("body", "helper-l-eye", "helper-r-eye")
FINGER_SHARE = {2: 0.7, 3: 0.9, 4: 1.1, 5: 1.3}
JOINT_SHARE = (0.75, 1.0, 0.7)
VIEWS = (("front", 28.0), ("side", 90.0), ("back", 205.0))


def activate(*items):
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = items[-1]


def human():
    from bl_ext.user_default.mpfb.services.humanservice import HumanService
    from bl_ext.user_default.mpfb.services.targetservice import TargetService

    for item in list(bpy.data.objects):
        bpy.data.objects.remove(item)
    macro = TargetService.get_default_macro_info_dict()
    macro.update(MACRO)
    macro["race"] = dict(RACE)
    body = HumanService.create_human(scale=0.1, macro_detail_dict=macro)
    rig = HumanService.add_builtin_rig(body, "default", import_weights=True)
    keep = body.vertex_groups.new(name="kept")
    for name in KEPT_GROUPS:
        index = body.vertex_groups[name].index
        chosen = [vertex.index for vertex in body.data.vertices if any(g.group == index for g in vertex.groups)]
        keep.add(chosen, 1.0, "REPLACE")
    body.modifiers["Hide helpers"].vertex_group = "kept"
    return body, rig


def direction(bone):
    return (bone.tail - bone.head).normalized()


def palm_normal(rig, side, sign):
    first = direction(rig.pose.bones[f"metacarpal1.{side}"])
    last = direction(rig.pose.bones[f"metacarpal4.{side}"])
    return (first.cross(last)).normalized() * sign


def palm_signs(rig):
    signs = {}
    for side in ("L", "R"):
        signs[side] = 1.0 if palm_normal(rig, side, 1.0).z < 0 else -1.0
    return signs


def spin(bone, axis, degrees):
    pivot = Matrix.Translation(bone.head)
    turn = Matrix.Rotation(math.radians(degrees), 4, axis)
    bone.matrix = pivot @ turn @ pivot.inverted() @ bone.matrix
    bpy.context.view_layer.update()


def point(bone, target):
    turn = direction(bone).rotation_difference(Vector(target).normalized()).to_matrix().to_4x4()
    pivot = Matrix.Translation(bone.head)
    bone.matrix = pivot @ turn @ pivot.inverted() @ bone.matrix
    bpy.context.view_layer.update()


def level(rig, bone):
    rest = rig.data.bones[bone.name].matrix_local.to_3x3().to_4x4()
    rest.translation = bone.head
    bone.matrix = rest
    bpy.context.view_layer.update()


def aim_palm(rig, bone, side, sign, target):
    axis = direction(bone)
    flat = lambda v: (v - axis * v.dot(axis))
    now, wanted = flat(palm_normal(rig, side, sign)), flat(Vector(target).normalized())
    if now.length < 1e-6 or wanted.length < 1e-6:
        return
    angle = math.degrees(math.atan2(now.cross(wanted).dot(axis), now.dot(wanted)))
    spin(bone, axis, angle)


def curl(rig, side, sign, degrees):
    normal = palm_normal(rig, side, sign)
    for finger, share in FINGER_SHARE.items():
        for joint, part in enumerate(JOINT_SHARE, 1):
            bone = rig.pose.bones[f"finger{finger}-{joint}.{side}"]
            spin(bone, direction(bone).cross(normal).normalized(), degrees * share * part)
    toward = (normal + direction(rig.pose.bones[f"finger2-1.{side}"]) * 0.6).normalized()
    for joint in (2, 3):
        bone = rig.pose.bones[f"finger1-{joint}.{side}"]
        spin(bone, direction(bone).cross(toward).normalized(), degrees * 0.45)


def pose(rig, name, signs):
    for bone in rig.pose.bones:
        bone.matrix_basis = Matrix.Identity(4)
    bpy.context.view_layer.update()
    spec = POSES[name]
    for side in ("L", "R"):
        curl(rig, side, signs[side], spec["curl"][side])
    for bone_name, kind, value in spec["steps"]:
        bone = rig.pose.bones[bone_name]
        if kind == "point":
            point(bone, value)
        elif kind == "level":
            level(rig, bone)
        elif kind == "palm":
            aim_palm(rig, bone, bone_name[-1], signs[bone_name[-1]], value)
        else:
            spin(bone, kind, value)


def still(item, name):
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(item.evaluated_get(graph), depsgraph=graph)
    made = bpy.data.objects.new(name, mesh)
    made.matrix_world = item.matrix_world
    bpy.context.collection.objects.link(made)
    return made


def ground(item):
    lowest = min((item.matrix_world @ vertex.co).z for vertex in item.data.vertices)
    item.location.z -= lowest
    bpy.context.view_layer.update()
    return lowest


def grey():
    material = bpy.data.materials.new("grey")
    material.use_nodes = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (0.5, 0.5, 0.5, 1.0)
    shader.inputs["Roughness"].default_value = 0.9
    return material


def stage():
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = False
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6
    scene.view_settings.view_transform = "Standard"
    world = bpy.data.worlds.new("plain")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs["Color"].default_value = (0.2, 0.2, 0.2, 1.0)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.5
    scene.world = world
    floor = bpy.data.meshes.new("floor")
    floor.from_pydata([(-4, -4, 0), (4, -4, 0), (4, 4, 0), (-4, 4, 0)], [], [(0, 1, 2, 3)])
    ground_plane = bpy.data.objects.new("floor", floor)
    bpy.context.collection.objects.link(ground_plane)
    lamp = bpy.data.lights.new("key", "AREA")
    lamp.energy = 120.0
    lamp.size = 1.5
    key = bpy.data.objects.new("key", lamp)
    key.location = (1.6, -2.6, 2.6)
    key.rotation_euler = (math.radians(52), 0.0, math.radians(30))
    bpy.context.collection.objects.link(key)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.lens = 50.0
    bpy.context.collection.objects.link(camera)
    scene.camera = camera
    return camera


def shoot(camera, path, turn, centre, apart=4.2, size=(400, 520)):
    scene = bpy.context.scene
    angle = math.radians(turn)
    eye = Vector((centre[0] + math.sin(angle) * apart, centre[1] - math.cos(angle) * apart, 1.25))
    camera.location = eye
    aim = Vector((centre[0], centre[1], 0.85)) - eye
    camera.rotation_euler = aim.to_track_quat("-Z", "Y").to_euler()
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def pixels(path):
    picture = bpy.data.images.load(str(path))
    width, height = picture.size
    values = np.empty(width * height * 4, np.float32)
    picture.pixels.foreach_get(values)
    bpy.data.images.remove(picture)
    return values.reshape(height, width, 4)


def sheet(rows, path):
    lines = [np.concatenate([pixels(file) for file in row], axis=1) for row in rows]
    whole = np.concatenate(lines[::-1], axis=0)
    height, width, _ = whole.shape
    picture = bpy.data.images.new("sheet", width, height)
    picture.pixels.foreach_set(whole.ravel())
    picture.filepath_raw = str(path)
    picture.file_format = "PNG"
    picture.save()


def silhouettes(args):
    body, rig = human()
    signs = palm_signs(rig)
    camera = stage()
    plain = grey()
    folder = Path(args.out) / "grey"
    folder.mkdir(parents=True, exist_ok=True)
    body.hide_render = True
    rows = []
    for name in args.poses:
        pose(rig, name, signs)
        made = still(body, name)
        made.data.materials.clear()
        made.data.materials.append(plain)
        ground(made)
        corners = np.array([made.matrix_world @ vertex.co for vertex in made.data.vertices])
        centre = (corners.min(0) + corners.max(0)) / 2
        print(name, "low", corners.min(0).round(3), "high", corners.max(0).round(3))
        row = []
        for view, turn in VIEWS:
            file = folder / f"{name}_{view}.png"
            shoot(camera, file, turn, centre)
            row.append(file)
        rows.append(row)
        made.hide_render = True
    sheet(rows, Path(args.out) / "grey_sheet.png")


def main():
    parser = argparse.ArgumentParser(description="Make the miner: a body from MPFB, posed, dressed, baked and written as GLBs.")
    parser.add_argument("poses", nargs="*", default=list(POSES))
    parser.add_argument("--stage", choices=("grey", "full"), default="full")
    parser.add_argument("--out", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--textures", required=True)
    parser.add_argument("--size", type=int, default=2048)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    args.poses = args.poses or list(POSES)
    if args.stage == "grey":
        silhouettes(args)
    else:
        from dress import full

        full(args)


if __name__ == "__main__":
    main()
