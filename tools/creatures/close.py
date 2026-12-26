import argparse
import importlib
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build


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


main()
