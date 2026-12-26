import argparse
import importlib
import json
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix

sys.path.insert(0, str(Path(__file__).resolve().parent))

FRAMES_PER_SECOND = 240


def rest_pose(rig):
    for bone in rig.pose.bones:
        bone.rotation_mode = "QUATERNION"
        bone.matrix_basis = Matrix.Identity(4)


def basis(rig, bone, matrices):
    def placed(name):
        return matrices[name] @ np.array(rig.data.bones[name].matrix_local)

    rest = np.array(bone.bone.matrix_local)
    if bone.parent is None:
        return Matrix((np.linalg.inv(rest) @ placed(bone.name)).tolist())
    parent_rest = np.array(bone.parent.bone.matrix_local)
    offset = np.linalg.inv(parent_rest) @ rest
    return Matrix((np.linalg.inv(placed(bone.parent.name) @ offset) @ placed(bone.name)).tolist())


def record(rig, name, seconds, poses):
    action = bpy.data.actions.new(name)
    rig.animation_data.action = action
    last = {}
    for index, pose in enumerate(poses):
        frame = round(seconds * FRAMES_PER_SECOND * index / (len(poses) - 1))
        matrices = pose.matrices()
        for bone in rig.pose.bones:
            bone.matrix_basis = basis(rig, bone, matrices)
            turn = bone.rotation_quaternion.copy()
            if bone.name in last and turn.dot(last[bone.name]) < 0:
                turn.negate()
                bone.rotation_quaternion = turn
            last[bone.name] = turn
            bone.keyframe_insert("rotation_quaternion", frame=frame)
            if bone.parent is None:
                bone.keyframe_insert("location", frame=frame)
    for layer in action.layers:
        for strip in layer.strips:
            for bag in strip.channelbags:
                for curve in bag.fcurves:
                    for key in curve.keyframe_points:
                        key.interpolation = "LINEAR"


def main():
    parser = argparse.ArgumentParser(description="Open a creature's saved Blender file, record its clips on the rig and export one GLB with skeleton, weights and clips.")
    parser.add_argument("creature")
    parser.add_argument("--blend", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    creature = importlib.import_module(args.creature)
    bpy.ops.wm.open_mainfile(filepath=str(args.blend))
    scene = bpy.context.scene
    scene.render.fps = FRAMES_PER_SECOND
    scene.render.fps_base = 1.0
    rig = next(item for item in bpy.data.objects if item.type == "ARMATURE")
    bodies = [item for item in bpy.data.objects if item.type == "MESH" and any(m.type == "ARMATURE" for m in item.modifiers)]
    for item in (rig, *bodies):
        item.hide_set(False)
        item.hide_viewport = False
    rest_pose(rig)
    rig.animation_data_create()
    for action in list(bpy.data.actions):
        bpy.data.actions.remove(action)
    for name, (seconds, poses) in creature.clips().items():
        record(rig, name, seconds, poses)
    rig.animation_data.action = None
    rest_pose(rig)
    for body in bodies:
        name = f"{creature.NAME}_far" if body.name == "far" else creature.NAME
        write(rig, body, args.out / f"{name}.glb")


def write(rig, body, path):
    bpy.ops.object.select_all(action="DESELECT")
    rig.select_set(True)
    body.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.export_scene.gltf(
        filepath=str(path),
        use_selection=True,
        export_format="GLB",
        export_yup=True,
        export_apply=False,
        export_skins=True,
        export_influence_nb=4,
        export_all_influences=False,
        export_def_bones=False,
        export_rest_position_armature=True,
        export_morph=False,
        export_animations=True,
        export_animation_mode="ACTIONS",
        export_force_sampling=False,
        export_optimize_animation_size=False,
        export_materials="EXPORT",
        export_image_format="NONE",
        export_vertex_color="NONE",
    )
    print(json.dumps({"file": str(path), "bytes": path.stat().st_size, "bones": len(rig.pose.bones), "clips": [action.name for action in bpy.data.actions]}))


main()
