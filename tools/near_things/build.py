import argparse
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "miner"))

import cage
import wagon
from miner import activate

KEPT = {"near_landing": ("lift_landing", ("timber", "void")), "near_cage": ("lift", ("tread",))}


def kept(folder, name, materials):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(Path(folder) / f"{name}.glb"))
    items = [item for item in bpy.data.objects if item not in before and item.type == "MESH"]
    for item in items:
        activate(item)
        bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
        bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="DESELECT")
        bpy.ops.object.mode_set(mode="OBJECT")
        names = [material.name.split(".")[0] for material in item.data.materials]
        for polygon in item.data.polygons:
            polygon.select = names[polygon.material_index] not in materials
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.delete(type="FACE")
        bpy.ops.object.mode_set(mode="OBJECT")
        for slot in item.material_slots:
            slot.material.name = slot.material.name.split(".")[0]
        bpy.ops.object.material_slot_remove_unused()
    return [item for item in items if item.data.polygons]


def export(items, path):
    activate(*items)
    bpy.context.view_layer.objects.active = items[0]
    if len(items) > 1:
        bpy.ops.object.join()
    item = bpy.context.view_layer.objects.active
    item.name = item.data.name = path.stem
    bpy.ops.export_scene.gltf(filepath=str(path), use_selection=True, export_format="GLB", export_yup=True, export_apply=False, export_skins=False, export_morph=False, export_animations=False, export_materials="EXPORT", export_image_format="NONE", export_vertex_color="NONE")
    points = np.array([vertex.co for vertex in item.data.vertices])
    count = len(item.data.polygons)
    print(path.stem, count, points.min(axis=0).round(3), points.max(axis=0).round(3))
    for left in list(bpy.data.objects):
        bpy.data.objects.remove(left)
    bpy.ops.outliner.orphans_purge(do_recursive=True)
    return count


def main():
    parser = argparse.ArgumentParser(description="Build the cage, its gate, the crank box with its handle, the bell beside it and the broken wagon, near and far, from round bars, plates, planks and wheels.")
    parser.add_argument("--out", required=True)
    parser.add_argument("--old", required=True)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    folder = Path(args.out)
    for item in list(bpy.data.objects):
        bpy.data.objects.remove(item)
    counts = {}
    for end, fine in (("", True), ("_far", False)):
        makers = {
            "near_cage": lambda: [cage.cage(fine).item("cage")],
            "near_gate": lambda: [cage.gate(fine).item("gate")],
            "near_crank": lambda: [cage.crank(fine).item("crank")],
            "near_crank_handle": lambda: [work.item(name) for work, name in zip(cage.crank_handle(fine), ("iron", "grip"))],
            "near_landing": lambda: [cage.bell(fine).item("bell")],
            "near_wagon_wreck": lambda: [work.item(name, sharp) for work, name, sharp in zip(wagon.wreck(fine), ("iron", "wood", "coal", "dust"), (38.0, 50.0, 24.0, 60.0))],
        }
        for name, make in makers.items():
            items = make()
            if name in KEPT:
                old, materials = KEPT[name]
                items += kept(args.old, old, materials)
            counts[f"{name}{end}"] = export(items, folder / f"{name}{end}.glb")
    print(json.dumps(counts))


if __name__ == "__main__":
    main()
