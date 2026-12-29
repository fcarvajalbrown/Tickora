import argparse
import json
import math
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "miner"))
sys.path.insert(0, str(HERE.parent / "hand"))

import cap
from lantern import baked, dress, fewer
from miner import activate

NAME = "near_can"
HANDLE_MIDDLE_Y = -0.003
HANDLE_NARROWS = 0.78
CAP_SIDES, FAR_CAP_SIDES = 24, 8


def smooth(low, high, value):
    along = np.clip((value - low) / (high - low), 0.0, 1.0)
    return along * along * (3.0 - 2.0 * along)


def round_handle(points):
    beside = points[:, 1] - HANDLE_MIDDLE_Y
    near = (1 - smooth(0.02, 0.03, np.abs(beside))) * smooth(0.422, 0.43, points[:, 2])
    inside = smooth(-0.065, -0.045, points[:, 0]) * (1 - smooth(0.06, 0.08, points[:, 0]))
    points[:, 1] -= beside * (1 - HANDLE_NARROWS) * near * inside
    return points


def model(path):
    bpy.ops.import_scene.gltf(filepath=path)
    item = next(item for item in bpy.context.scene.objects if item.type == "MESH")
    activate(item)
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    item.data.transform(Matrix.Rotation(math.pi, 4, "Z"))
    work = bmesh.new()
    work.from_mesh(item.data)
    bmesh.ops.remove_doubles(work, verts=work.verts, dist=1e-6)
    work.to_mesh(item.data)
    work.free()
    points = round_handle(np.array([vertex.co for vertex in item.data.vertices]))
    item.data.vertices.foreach_set("co", points.ravel())
    if item.data.has_custom_normals:
        bpy.ops.mesh.customdata_custom_splitnormals_clear()
    dress(item, NAME)
    return item


def export(item, path):
    activate(item)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.quads_convert_to_tris()
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.export_scene.gltf(filepath=str(path), use_selection=True, export_format="GLB", export_yup=True, export_apply=False, export_skins=False, export_morph=False, export_animations=False, export_materials="EXPORT", export_image_format="NONE", export_vertex_color="NONE")
    return len(item.data.polygons)


def main():
    parser = argparse.ArgumentParser(description="Make the fuel can from Poly Haven's metal_jerrycan: spout ahead, the middle bar of its handle made round for a fist, and two coarser meshes.")
    parser.add_argument("--out", required=True)
    parser.add_argument("--textures")
    parser.add_argument("--model", required=True)
    parser.add_argument("--triangles", type=int, default=6000)
    parser.add_argument("--far-triangles", type=int, default=900)
    parser.add_argument("--size", type=int, default=1024)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    folder = Path(args.out)
    folder.mkdir(parents=True, exist_ok=True)
    for item in list(bpy.data.objects):
        bpy.data.objects.remove(item)
    whole = model(args.model)
    for name, values in baked(whole, args.size).items():
        np.save(folder / f"can_{name}.npy", values.astype(np.float32))
    facts = {}
    cap.without_the_old(whole)
    paint = cap.paint_of_a_flat_side(whole)
    for name, triangles, sides in (("near_can", args.triangles, CAP_SIDES), ("near_can_far", args.far_triangles, FAR_CAP_SIDES)):
        item = whole.copy()
        item.data = whole.data.copy()
        item.name = item.data.name = name
        bpy.context.collection.objects.link(item)
        lid = cap.made(f"{name}_cap", sides, item.data.materials[0], paint)
        item.data.uv_layers.active.name = lid.data.uv_layers.active.name
        fewer(item, triangles - len(lid.data.polygons))
        activate(item, lid)
        bpy.context.view_layer.objects.active = item
        bpy.ops.object.join()
        facts[name] = export(item, folder / f"{name}.glb")
        bpy.data.objects.remove(item)
    print(json.dumps(facts))


if __name__ == "__main__":
    main()
