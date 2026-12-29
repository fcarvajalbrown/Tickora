import argparse
import importlib
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build

<<<<<<< HEAD
VIEWS = (
    ("face", "head", (0.05, 0.0, 0.05), 0.9, 25.0),
    ("face_side", "head", (0.0, 0.0, 0.05), 0.9, 95.0),
    ("palm", "f11_l", (0.0, 0.0, 0.0), 0.9, 20.0),
    ("back_of_the_hand", "f11_l", (0.0, 0.0, 0.0), 0.9, 200.0),
    ("fingers", "f22_l", (0.0, 0.0, 0.0), 0.45, 60.0),
    ("elbow", "fore_l", (0.0, 0.0, 0.0), 0.9, 150.0),
    ("forearm", "palm_l", (0.0, 0.0, -0.1), 0.6, 120.0),
    ("ankle", "foot_l", (0.0, 0.0, 0.0), 0.5, 100.0),
    ("hips", "pelvis", (0.0, 0.0, 0.05), 1.0, 60.0),
    ("ribs", "top", (0.0, 0.0, -0.1), 1.5, 30.0),
    ("back", "top", (0.0, 0.0, -0.1), 1.5, 200.0),
    ("feet", "toes_l", (0.0, -0.1, 0.05), 1.1, 40.0),
)


def main():
    parser = argparse.ArgumentParser(description="Open a creature's saved Blender file and draw its finished game mesh from near: face, hands, joints, ribs, back and feet.")
    parser.add_argument("creature")
    parser.add_argument("--blend", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--pose", default="stand")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    bpy.ops.wm.open_mainfile(filepath=str(args.blend))
    rig = next(item for item in bpy.data.objects if item.type == "ARMATURE")
    rig.hide_viewport = False
    creature = importlib.import_module(args.creature)
    build.pose_rig(rig, creature.poses()[args.pose].matrices())
    ends = {}
    for bone in rig.pose.bones:
        ends[bone.name] = bone.head.copy()
    missing = sorted({view[1] for view in VIEWS} - set(ends))
    if missing:
        raise SystemExit(f"no bone is called {', '.join(missing)}; there are {', '.join(ends)}")
    for name, bone, offset, distance, side in VIEWS:
        target = tuple(ends[bone][axis] + offset[axis] for axis in range(3))
        build.render(args.out / f"{args.creature}_close_{name}.png", target, distance, side, (720, 720), 16)
=======

def opened(path, creature, pictures):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    rig = next(item for item in bpy.data.objects if item.type == "ARMATURE")
    rig.animation_data_clear()
    body = next(item for item in bpy.data.objects if item.type == "MESH" and any(m.type == "ARMATURE" for m in item.modifiers))
    build.preview_materials(body, creature, pictures)
    return rig


def views_of(creature, wanted):
    if wanted == "pair":
        return [("pair", *view) for view in creature.PAIR_VIEWS]
    return [(f"close_{group}", *view) for group, views in creature.CLOSE_VIEWS.items() for view in views]


def main():
    parser = argparse.ArgumentParser(description="Draw a finished creature GLB from near in its still poses: face, hands, joints, folds and feet, or the views that stand beside another version of it.")
    parser.add_argument("creature")
    parser.add_argument("--model", type=Path, required=True)
    parser.add_argument("--pictures", type=Path, required=True, help="folder with the creature's skin and normal pictures")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--views", choices=("close", "pair"), default="close")
    parser.add_argument("--mark", default="", help="added to the name of each picture")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    creature = importlib.import_module(args.creature)
    rig = opened(args.model, creature, args.pictures)
    poses = creature.poses()
    for index, (group, name, pose, bone, offset, distance, side, lift) in enumerate(views_of(creature, args.views)):
        build.pose_rig(rig, poses[pose].matrices())
        at = rig.pose.bones[bone].head
        target = tuple(at[axis] + offset[axis] for axis in range(3))
        path = args.out / f"{args.creature}_{group}_{index:02d}_{name}{args.mark}.png"
        build.render(path, target, distance, side, (720, 720), 16, lift)
>>>>>>> origin/overnight/mine-next


main()
