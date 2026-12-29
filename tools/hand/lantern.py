import argparse
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "miner"))
sys.path.insert(0, str(HERE))

import tin
from miner import activate

AT = (0.25, 0.0, -0.125)
BAIL_TOP = 0.28
BRASS, GLASS, SHUTTER, FLAME = "hand_lantern", "hand_glass", "hand_shutter", "flame"
FLAME_SHAPE = ((0.08, 0.0), (0.083, 0.0045), (0.09, 0.0075), (0.098, 0.0068), (0.108, 0.0042), (0.116, 0.0018), (0.122, 0.0))
DENTS = ((0.03, 0.4, 0.016, 0.004), (0.045, 2.3, 0.02, 0.005), (0.02, 4.1, 0.014, 0.003), (0.2, 1.2, 0.016, 0.004), (0.215, 3.6, 0.02, 0.005), (0.05, 5.4, 0.012, 0.003))


def named(name):
    return bpy.data.materials.get(name) or bpy.data.materials.new(name)


def dress(item, name):
    item.data.materials.clear()
    item.data.materials.append(named(name))
    item.data.polygons.foreach_set("use_smooth", np.ones(len(item.data.polygons), bool))


def dented(item):
    points = np.array([vertex.co for vertex in item.data.vertices])
    out = np.hypot(points[:, 0], points[:, 1])
    turn = np.arctan2(points[:, 1], points[:, 0])
    for high, at, wide, deep in DENTS:
        around = np.abs(((turn - at + math.pi) % (2.0 * math.pi)) - math.pi) * out
        apart = np.hypot(around, points[:, 2] - high)
        push = deep * np.exp(-((apart / wide) ** 2)) * (out > 0.03)
        points[:, 0] -= push * np.cos(turn)
        points[:, 1] -= push * np.sin(turn)
    item.data.vertices.foreach_set("co", points.ravel())


def fewer(item, triangles):
    now = sum(len(polygon.vertices) - 2 for polygon in item.data.polygons)
    modifier = item.modifiers.new("fewer", "DECIMATE")
    modifier.ratio = min(1.0, triangles / now)
    modifier.use_collapse_triangulate = True
    activate(item)
    bpy.ops.object.modifier_apply(modifier="fewer")


def round_uv(item):
    points = np.array([vertex.co for vertex in item.data.vertices])
    low, high = points[:, 2].min(), points[:, 2].max()
    layer = item.data.uv_layers.active or item.data.uv_layers.new(name="UVMap")
    for polygon in item.data.polygons:
        middle = math.atan2(polygon.center.y, polygon.center.x)
        for loop in polygon.loop_indices:
            at = points[item.data.loops[loop].vertex_index]
            turn = math.atan2(at[1], at[0])
            turn = middle + ((turn - middle + math.pi) % (2.0 * math.pi)) - math.pi
            layer.data[loop].uv = (turn / (2.0 * math.pi) + 0.5, (at[2] - low) / (high - low))


def lantern(args):
    bpy.ops.import_scene.gltf(filepath=args.model)
    parts = [item for item in bpy.context.scene.objects if item.type == "MESH"]
    for item in parts:
        activate(item)
        bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
        bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    glass = min(parts, key=lambda item: len(item.data.polygons))
    brass = max(parts, key=lambda item: len(item.data.polygons))
    points = np.array([vertex.co for vertex in brass.data.vertices])
    top = points[points[:, 2] > points[:, 2].max() - 0.01]
    quarter = math.radians(90.0) if np.ptp(top[:, 0]) > np.ptp(top[:, 1]) else 0.0
    size = BAIL_TOP / points[:, 2].max()
    fit = Matrix.Scale(size, 4) @ Matrix.Rotation(quarter, 4, "Z")
    for item in (brass, glass):
        item.data.transform(fit)
    dented(brass)
    fewer(brass, args.triangles)
    fewer(glass, args.glass_triangles)
    round_uv(glass)
    dress(brass, BRASS)
    dress(glass, GLASS)
    facts = {"scale": round(size, 4), "glass_low": round(float(min(v.co.z for v in glass.data.vertices)), 4), "glass_high": round(float(max(v.co.z for v in glass.data.vertices)), 4)}
    return brass, glass, facts


def baked(item, size):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 1
    material = bpy.data.materials.new("bake")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    glow = nodes.new("ShaderNodeEmission")
    where = nodes.new("ShaderNodeNewGeometry")
    target = nodes.new("ShaderNodeTexImage")
    nodes.active = target
    links.new(glow.outputs[0], out.inputs["Surface"])
    kept = item.data.materials[0]
    item.data.materials[0] = material
    activate(item)
    found = {}
    for name in ("Position", "Normal"):
        picture = bpy.data.images.new(name, size, size, float_buffer=True)
        picture.colorspace_settings.name = "Non-Color"
        target.image = picture
        links.new(where.outputs[name], glow.inputs["Color"])
        bpy.ops.object.bake(type="EMIT", margin=0, use_clear=True)
        values = np.empty(size * size * 4, np.float32)
        picture.pixels.foreach_get(values)
        found[name.lower()] = values.reshape(size, size, 4)[::-1, :, :3].copy()
    item.data.materials[0] = kept
    return found


def shutter():
    steps = tin.STEPS
    low, high = tin.SPAN_M
    middle = (low + high) / 2.0
    lips = ((0.0, 0.0012), (0.003, 0.0024), (0.006, 0.0))
    rows = [(low + up, lip) for up, lip in lips] + [(low + up, 0.0) for up in (0.018, 0.034)]
    rows += [(middle - 0.004, 0.0), (middle, 0.0018), (middle + 0.004, 0.0)]
    rows += [(high - up, 0.0) for up in (0.034, 0.018)] + [(high - up, lip) for up, lip in reversed(lips)]
    vertices, faces, places = [], [], []
    for side, thick in ((0, 0.0), (1, -0.0012)):
        for step in range(steps + 1):
            share = step / steps
            turn = math.radians(tin.ARC[0] + (tin.ARC[1] - tin.ARC[0]) * share)
            for row, (high, lip) in enumerate(rows):
                bowed = -float(tin.pushed_in(share * tin.ROUND_M, high - low))
                out = tin.OUT_M + lip + thick + bowed
                vertices.append((out * math.cos(turn), out * math.sin(turn), high))
    count = len(rows)
    index = lambda side, step, row: side * (steps + 1) * count + step * count + row
    span = tin.SPAN_M[1] - tin.SPAN_M[0]
    for side in (0, 1):
        for step in range(steps):
            for row in range(count - 1):
                quad = (index(side, step, row), index(side, step + 1, row), index(side, step + 1, row + 1), index(side, step, row + 1))
                faces.append(quad if side == 0 else quad[::-1])
                at = lambda s, r: (s / steps, (rows[r][0] - tin.SPAN_M[0]) / span)
                where = (at(step, row), at(step + 1, row), at(step + 1, row + 1), at(step, row + 1))
                places.append(where if side == 0 else where[::-1])
    for step in range(steps):
        for row, flip in ((0, True), (count - 1, False)):
            quad = (index(0, step, row), index(0, step + 1, row), index(1, step + 1, row), index(1, step, row))
            faces.append(quad[::-1] if flip else quad)
            places.append(((0.5, 0.5),) * 4)
    for step, flip in ((0, False), (steps, True)):
        for row in range(count - 1):
            quad = (index(0, step, row), index(0, step, row + 1), index(1, step, row + 1), index(1, step, row))
            faces.append(quad[::-1] if flip else quad)
            places.append(((0.5, 0.5),) * 4)
    for corners, sides, spots in tin.hangers():
        first = len(vertices)
        vertices += [tuple(corner) for corner in corners]
        faces += [tuple(first + corner for corner in side) for side in sides]
        places += spots
    mesh = bpy.data.meshes.new("shutter")
    mesh.from_pydata(vertices, [], faces)
    layer = mesh.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", np.array(places, np.float32).ravel())
    item = bpy.data.objects.new("shutter", mesh)
    bpy.context.collection.objects.link(item)
    activate(item)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode="OBJECT")
    dress(item, SHUTTER)
    return item


def flame():
    turns = 12
    vertices = [(0.0, 0.0, FLAME_SHAPE[0][0])]
    for high, out in FLAME_SHAPE[1:-1]:
        lean = 0.0012 * (high - FLAME_SHAPE[0][0]) / 0.04
        vertices += [(out * math.cos(2 * math.pi * turn / turns) + lean, out * math.sin(2 * math.pi * turn / turns), high) for turn in range(turns)]
    vertices.append((0.0015, 0.0, FLAME_SHAPE[-1][0]))
    rings = len(FLAME_SHAPE) - 2
    faces = [(0, 1 + (turn + 1) % turns, 1 + turn) for turn in range(turns)]
    for ring in range(rings - 1):
        for turn in range(turns):
            a, b = 1 + ring * turns + turn, 1 + ring * turns + (turn + 1) % turns
            faces.append((a, b, b + turns, a + turns))
    last = 1 + (rings - 1) * turns
    faces += [(last + turn, last + (turn + 1) % turns, len(vertices) - 1) for turn in range(turns)]
    mesh = bpy.data.meshes.new("flame")
    mesh.from_pydata(vertices, [], faces)
    mesh.uv_layers.new(name="UVMap")
    item = bpy.data.objects.new("flame", mesh)
    bpy.context.collection.objects.link(item)
    dress(item, FLAME)
    return item


def export(items, path):
    counts = {}
    for item in items:
        item.data.transform(Matrix.Translation(AT))
        activate(item)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.quads_convert_to_tris()
        bpy.ops.object.mode_set(mode="OBJECT")
        counts[item.data.materials[0].name] = len(item.data.polygons)
    activate(*items)
    bpy.ops.export_scene.gltf(filepath=str(path), use_selection=True, export_format="GLB", export_yup=True, export_apply=False, export_skins=False, export_morph=False, export_animations=False, export_materials="EXPORT", export_image_format="NONE", export_vertex_color="NONE")
    return counts


def main():
    parser = argparse.ArgumentParser(description="Make the lantern the player carries from Poly Haven's Lantern_01: fitted to the hand, dented, made coarser, with a tin shutter and a flame. Without --model only the shutter is made.")
    parser.add_argument("--out", required=True)
    parser.add_argument("--textures", required=True)
    parser.add_argument("--model")
    parser.add_argument("--triangles", type=int, default=5900)
    parser.add_argument("--glass-triangles", type=int, default=420)
    parser.add_argument("--size", type=int, default=1024)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    folder = Path(args.out)
    for item in list(bpy.data.objects):
        bpy.data.objects.remove(item)
    if args.model is None:
        print(json.dumps(export((shutter(),), folder / "hand_lamp_shutter.glb")))
        return
    brass, glass, facts = lantern(args)
    for name, values in baked(brass, args.size).items():
        np.save(folder / f"lantern_{name}.npy", values.astype(np.float32))
    facts["triangles"] = {
        "hand_lantern": export((brass, glass), folder / "hand_lantern.glb"),
        "hand_lamp_shutter": export((shutter(),), folder / "hand_lamp_shutter.glb"),
        "hand_lamp_flame": export((flame(),), folder / "hand_lamp_flame.glb"),
    }
    (folder / "lantern.json").write_text(json.dumps(facts, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(facts))


if __name__ == "__main__":
    main()
