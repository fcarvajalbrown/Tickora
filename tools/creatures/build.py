import argparse
import importlib
import json
import os
import subprocess
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
PYTHON = os.environ["CREATURE_PYTHON"]
sys.path.insert(0, str(HERE))

from sdf import nearest_on, smoothstep, to_path


def mesh_object(name, points, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(p) for p in points], [], [tuple(int(i) for i in f) for f in faces])
    mesh.validate()
    item = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(item)
    return item


def activate(*items):
    bpy.ops.object.select_all(action="DESELECT")
    for item in items:
        item.select_set(True)
    bpy.context.view_layer.objects.active = items[-1]


def points_of(item):
    out = np.empty(len(item.data.vertices) * 3)
    item.data.vertices.foreach_get("co", out)
    return out.reshape(-1, 3)


def swell(points, warps):
    out = points.copy()
    for warp in warps:
        weight = 1 - smoothstep(warp["inner"], warp["outer"], to_path(points, warp["path"]))
        centre = warp["centre"] if "centre" in warp else nearest_on(points, warp["path"])
        out += (points - centre) * ((warp["scale"] - 1) * weight)[:, None]
    return out


def largest_piece(points, faces):
    parent = np.arange(len(points))
    edges = np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 3]], faces[:, [3, 0]]])
    while True:
        low = np.minimum(parent[edges[:, 0]], parent[edges[:, 1]])
        before = parent.copy()
        np.minimum.at(parent, edges[:, 0], low)
        np.minimum.at(parent, edges[:, 1], low)
        parent = parent[parent]
        if np.array_equal(parent, before):
            break
    names, counts = np.unique(parent, return_counts=True)
    keep = parent == names[counts.argmax()]
    order = np.cumsum(keep) - 1
    print("pieces", len(names), "points dropped", int((~keep).sum()))
    return points[keep], order[faces[keep[faces[:, 0]]]]


def closed(item):
    work = bmesh.new()
    work.from_mesh(item.data)
    broken = [edge for edge in work.edges if not edge.is_manifold]
    pinched = [vertex for vertex in work.verts if not vertex.is_manifold]
    if broken or pinched:
        centres = {vertex for edge in broken for vertex in edge.verts} | set(pinched)
        bmesh.ops.delete(work, geom=list(centres), context="VERTS")
        loose = [edge for edge in work.edges if edge.is_boundary]
        bmesh.ops.holes_fill(work, edges=loose, sides=0)
        bmesh.ops.triangulate(work, faces=[face for face in work.faces if len(face.verts) > 4])
    for _ in range(2):
        bmesh.ops.smooth_vert(work, verts=work.verts, factor=0.35, use_axis_x=True, use_axis_y=True, use_axis_z=True)
    if work.calc_volume(signed=True) < 0:
        bmesh.ops.reverse_faces(work, faces=work.faces)
    shortest = min(edge.calc_length() for edge in work.edges)
    left = sum(not edge.is_manifold for edge in work.edges)
    print("broken edges", len(broken), "pinched", len(pinched), "left", left, "volume", round(work.calc_volume(signed=True), 4), "shortest edge", shortest)
    work.to_mesh(item.data)
    work.free()
    return item


def remeshed(points, faces, warps, count, folder):
    warped = swell(points, warps)
    dense = closed(mesh_object("dense", warped, faces))
    dense.data.calc_loop_triangles()
    folder.mkdir(parents=True, exist_ok=True)
    np.savez(folder / "dense.npz", points=points_of(dense), faces=np.array([t.vertices for t in dense.data.loop_triangles]))
    bpy.data.objects.remove(dense)
    subprocess.run([PYTHON, "-I", str(HERE / "remesh.py"), str(folder / "dense.npz"), str(folder / "low.npz"), "--triangles", str(count)], check=True)
    found = np.load(folder / "low.npz")
    item = mesh_object("low", found["points"], found["faces"])
    triangles = np.array([(f[0], f[1], f[2]) for f in faces] + [(f[0], f[2], f[3]) for f in faces])
    tree = BVHTree.FromPolygons([Vector(p) for p in warped], [tuple(int(i) for i in t) for t in triangles])
    for vertex in item.data.vertices:
        at, _, index, _ = tree.find_nearest(vertex.co)
        corner = triangles[index]
        a, b, c = warped[corner]
        basis = np.stack([b - a, c - a], axis=1)
        u, v = np.linalg.lstsq(basis, np.array(at) - a, rcond=None)[0]
        vertex.co = Vector(points[corner[0]] * (1 - u - v) + points[corner[1]] * u + points[corner[2]] * v)
    return item


def tidy(item):
    activate(item)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.dissolve_degenerate(threshold=1e-5)
    bpy.ops.object.mode_set(mode="OBJECT")


def armature(skeleton):
    data = bpy.data.armatures.new("rig")
    rig = bpy.data.objects.new("rig", data)
    bpy.context.collection.objects.link(rig)
    activate(rig)
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent, head, tail in skeleton.bones:
        bone = data.edit_bones.new(name)
        bone.head, bone.tail = Vector(skeleton.joints[head]), Vector(skeleton.joints[tail])
        if parent:
            bone.parent = data.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    return rig


def bone_weights(points, skeleton, fall, girth):
    distances = np.stack(
        [to_path(points, [skeleton.head(n), skeleton.tail(n)]) / girth.get(n, 1.0) for n in skeleton.names], axis=1
    )
    nearest = distances.min(axis=1, keepdims=True)
    weights = 1 / (distances / np.maximum(nearest, 0.012)) ** fall
    keep = np.sort(weights, axis=1)[:, -4][:, None]
    weights = np.where(weights >= np.maximum(keep, 0.02), weights, 0)
    return weights / weights.sum(axis=1, keepdims=True)


def skin(item, rig, creature):
    activate(item, rig)
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")
    names = {group.index: group.name for group in item.vertex_groups}
    order = {name: i for i, name in enumerate(creature.SKELETON.names)}
    table = np.zeros((len(item.data.vertices), len(order)))
    for vertex in item.data.vertices:
        for slot in vertex.groups:
            table[vertex.index, order[names[slot.group]]] = slot.weight
    empty = table.sum(axis=1) < 0.05
    print("bone heat left", int(empty.sum()), "of", len(table), "vertices without weights")
    if empty.any():
        spare = bone_weights(points_of(item), creature.SKELETON, 4, getattr(creature, "GIRTH", {}))
        table[empty] = spare[empty]
    if hasattr(creature, "weigh"):
        table = creature.weigh(points_of(item), table, order)
    edges = np.array([edge.vertices for edge in item.data.edges])
    for _ in range(getattr(creature, "SMOOTH_WEIGHTS", 2)):
        total, count = table.copy(), np.ones(len(table))
        for a, b in ((0, 1), (1, 0)):
            np.add.at(total, edges[:, a], table[edges[:, b]])
            np.add.at(count, edges[:, a], 1)
        table = total / count[:, None]
    limit = np.sort(table, axis=1)[:, -4][:, None]
    table = np.where(table >= limit, table, 0)
    table /= table.sum(axis=1, keepdims=True)
    item.vertex_groups.clear()
    for name, column in order.items():
        group = item.vertex_groups.new(name=name)
        for index in np.nonzero(table[:, column] > 0.004)[0]:
            group.add([int(index)], float(table[index, column]), "REPLACE")


def colour(item, values):
    layer = item.data.color_attributes.new("col", "FLOAT_COLOR", "POINT")
    layer.data.foreach_set("color", np.column_stack([values, np.ones(len(values))]).astype(np.float32).ravel())


def image_node(tree, path, space, size):
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image = bpy.data.images.load(str(path), check_existing=True)
    node.image.colorspace_settings.name = space
    node.projection = "BOX"
    node.projection_blend = 0.35
    where = tree.nodes.new("ShaderNodeTexCoord")
    scale = tree.nodes.new("ShaderNodeMapping")
    scale.inputs["Scale"].default_value = (1 / size,) * 3
    tree.links.new(where.outputs["Object"], scale.inputs["Vector"])
    tree.links.new(scale.outputs["Vector"], node.inputs["Vector"])
    return node


def mean_colour(path):
    image = bpy.data.images.load(str(path), check_existing=True)
    pixels = np.array(image.pixels[:]).reshape(-1, 4)[:, :3]
    linear = np.where(pixels <= 0.04045, pixels / 12.92, ((pixels + 0.055) / 1.055) ** 2.4)
    return linear.mean(axis=0)


def high_material(creature, textures):
    material = bpy.data.materials.new("high")
    material.use_nodes = True
    tree = material.node_tree
    tree.nodes.clear()
    out = tree.nodes.new("ShaderNodeOutputMaterial")
    attribute = tree.nodes.new("ShaderNodeAttribute")
    attribute.attribute_name = "col"
    folder = textures / creature.TEXTURE
    colour_map = next(folder.glob("*Color*"))
    height_map = next(folder.glob("*Displacement*"))
    picture = image_node(tree, colour_map, "sRGB", creature.TEXTURE_SIZE)
    level = tree.nodes.new("ShaderNodeVectorMath")
    level.operation = "DIVIDE"
    level.inputs[1].default_value = tuple(mean_colour(colour_map))
    tree.links.new(picture.outputs["Color"], level.inputs[0])
    blend = tree.nodes.new("ShaderNodeMix")
    blend.data_type = "RGBA"
    blend.inputs["Factor"].default_value = creature.TEXTURE_MIX
    blend.inputs[6].default_value = (1, 1, 1, 1)
    tree.links.new(level.outputs[0], blend.inputs[7])
    product = tree.nodes.new("ShaderNodeVectorMath")
    product.operation = "MULTIPLY"
    tree.links.new(attribute.outputs["Color"], product.inputs[0])
    tree.links.new(blend.outputs[2], product.inputs[1])
    glow = tree.nodes.new("ShaderNodeEmission")
    tree.links.new(product.outputs[0], glow.inputs["Color"])
    height = image_node(tree, height_map, "Non-Color", creature.TEXTURE_SIZE)
    bump = tree.nodes.new("ShaderNodeBump")
    bump.inputs["Distance"].default_value = creature.BUMP
    tree.links.new(height.outputs["Color"], bump.inputs["Height"])
    plain = tree.nodes.new("ShaderNodeBsdfDiffuse")
    tree.links.new(bump.outputs["Normal"], plain.inputs["Normal"])
    tree.links.new(glow.outputs[0], out.inputs["Surface"])
    return material, tree, out, glow, plain


def bake(high, low, creature, textures, size, folder):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 1
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6
    material, tree, out, glow, plain = high_material(creature, textures)
    high.data.materials.clear()
    high.data.materials.append(material)
    receiver = bpy.data.materials.new("receiver")
    receiver.use_nodes = True
    node = receiver.node_tree.nodes.new("ShaderNodeTexImage")
    receiver.node_tree.nodes.active = node
    kept = [slot.material for slot in low.material_slots]
    for slot in low.material_slots:
        slot.material = receiver
    results = {}
    for kind, passes, samples in (("colour", "EMIT", 4), ("normal", "NORMAL", 4), ("shade", "AO", 48)):
        picture = bpy.data.images.new(kind, size, size, float_buffer=True)
        picture.colorspace_settings.name = "Non-Color"
        node.image = picture
        tree.links.new((glow if passes == "EMIT" else plain).outputs[0], out.inputs["Surface"])
        scene.cycles.samples = samples
        activate(high, low)
        bpy.ops.object.bake(
            type=passes,
            use_selected_to_active=True,
            cage_extrusion=creature.CAGE,
            max_ray_distance=creature.CAGE * 2,
            margin=12,
            normal_space="TANGENT",
        )
        results[kind] = np.array(picture.pixels[:]).reshape(size, size, 4)[::-1, :, :3]
    for slot, original in zip(low.material_slots, kept):
        slot.material = original
    shade = results["shade"][..., :1]
    albedo = np.clip(results["colour"] * (1 - creature.SHADE + creature.SHADE * shade), 0, 1)
    encoded = np.where(albedo <= 0.0031308, albedo * 12.92, 1.055 * albedo ** (1 / 2.4) - 0.055)
    save(folder / f"{creature.NAME}_skin.png", encoded)
    save(folder / f"{creature.NAME}_normal.png", results["normal"])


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


def preview_materials(low, creature, folder):
    for slot in low.material_slots:
        material = slot.material
        material.use_nodes = True
        tree = material.node_tree
        shader = next(node for node in tree.nodes if node.type == "BSDF_PRINCIPLED")
        for kind, space in (("skin", "sRGB"), ("normal", "Non-Color")):
            node = tree.nodes.new("ShaderNodeTexImage")
            node.image = bpy.data.images.load(str(folder / f"{creature.NAME}_{kind}.png"), check_existing=True)
            node.image.colorspace_settings.name = space
            if kind == "skin":
                tree.links.new(node.outputs["Color"], shader.inputs["Base Color"])
            else:
                bump = tree.nodes.new("ShaderNodeNormalMap")
                tree.links.new(node.outputs["Color"], bump.inputs["Color"])
                tree.links.new(bump.outputs["Normal"], shader.inputs["Normal"])
        shader.inputs["Roughness"].default_value = 0.25 if "wet" in material.name else 0.6


def light_and_camera(target, distance, side):
    scene = bpy.context.scene
    camera = bpy.data.objects.get("eye")
    if camera is None:
        camera = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
        scene.collection.objects.link(camera)
        for name, at, power in (("key", (3, -3, 3.5), 260), ("back", (-3, 2.5, 3), 160), ("fill", (3, 3, 1), 50)):
            data = bpy.data.lights.new(name, "AREA")
            data.energy, data.size = power, 1.5
            lamp = bpy.data.objects.new(name, data)
            lamp.location = at
            lamp.rotation_euler = (Vector((0, 0, 1)) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
            scene.collection.objects.link(lamp)
        scene.world = bpy.data.worlds.new("world")
        scene.world.use_nodes = True
        scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.05, 0.055, 0.065, 1)
    camera.data.lens = 50
    turn = np.radians(side)
    camera.location = Vector(target) + Vector((np.cos(turn) * distance, np.sin(turn) * distance, 0.15))
    camera.rotation_euler = (Vector(target) - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera


def render(path, target, distance, side=90.0, size=(620, 620), samples=12):
    light_and_camera(target, distance, side)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.render.resolution_x, scene.render.resolution_y = size
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)


def pose_rig(rig, matrices):
    for bone in rig.pose.bones:
        rest = np.array(rig.data.bones[bone.name].matrix_local)
        bone.matrix = Matrix((matrices[bone.name] @ rest).tolist())
        bpy.context.view_layer.update()


def export(low, path):
    graph = bpy.context.evaluated_depsgraph_get()
    mesh = bpy.data.meshes.new_from_object(low.evaluated_get(graph), depsgraph=graph)
    still = bpy.data.objects.new("still", mesh)
    bpy.context.collection.objects.link(still)
    activate(still)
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
    low_z = min(vertex.co.z for vertex in mesh.vertices)
    corners = np.array([vertex.co for vertex in mesh.vertices])
    bpy.data.objects.remove(still)
    return {"low": corners.min(0).round(3).tolist(), "high": corners.max(0).round(3).tolist(), "floor": round(low_z, 3)}


def add_extras(low, high, colours, creature):
    lows, highs = [low], [high]
    tints = [colours]
    for i, extra in enumerate(creature.extras()):
        for target, kept in ((f"xl{i}", lows), (f"xh{i}", highs)):
            item = mesh_object(target, extra["verts"], extra["faces"])
            kept.append(item)
            if target.startswith("xl"):
                item.data.materials.append(bpy.data.materials[f"{creature.NAME}_{extra['material']}"])
                for bone, weight in extra["bones"].items():
                    group = item.vertex_groups.new(name=bone)
                    values = np.broadcast_to(weight, len(extra["verts"]))
                    for index, value in enumerate(values):
                        group.add([index], float(value), "REPLACE")
        tint = np.asarray(extra["colour"], float)
        tints.append(np.broadcast_to(tint, (len(extra["verts"]), 3)))
    return lows, highs, np.vstack(tints)


def materials(low, creature):
    names = creature.MATERIALS
    for name in names:
        low.data.materials.append(bpy.data.materials.new(f"{creature.NAME}_{name}"))
    centres = np.array([polygon.center for polygon in low.data.polygons])
    chosen = creature.material_of(centres)
    low.data.polygons.foreach_set("material_index", chosen.astype(np.int32))


def main():
    parser = argparse.ArgumentParser(description="Sculpt, retopologise, bake, rig, pose and export one creature inside Blender.")
    parser.add_argument("creature")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--textures", type=Path, required=True)
    parser.add_argument("--stage", choices=("clay", "low", "full"), default="full")
    parser.add_argument("--step", type=float)
    parser.add_argument("--views", default="0,90")
    parser.add_argument("--poses")
    parser.add_argument("--no-preview", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    args.work.mkdir(parents=True, exist_ok=True)
    args.out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    creature = importlib.import_module(args.creature)
    views = [float(v) for v in args.views.split(",")]
    points, faces = creature.sculpt(args.step or creature.STEP)
    points, faces = largest_piece(points, faces)
    print("high", len(points), "points", points.min(0).round(2), points.max(0).round(2))
    high = mesh_object("high", points, faces)
    for polygon in high.data.polygons:
        polygon.use_smooth = True
    colours = creature.paint(points, faces)
    if args.stage == "clay":
        colour(high, colours)
        material, tree, out, glow, plain = high_material(creature, args.textures)
        tree.links.new(glow.inputs["Color"].links[0].from_socket, plain.inputs["Color"])
        tree.links.new(plain.outputs[0], out.inputs["Surface"])
        high.data.materials.append(material)
        for i, extra in enumerate(creature.extras()):
            item = mesh_object(f"x{i}", extra["verts"], extra["faces"])
            colour(item, np.broadcast_to(np.asarray(extra["colour"], float), (len(extra["verts"]), 3)))
            item.data.materials.append(material)
        for view in creature.CLAY_VIEWS:
            render(args.work / f"{creature.NAME}_clay_{view[0]}.png", *view[1:])
        return
    if hasattr(creature, "low"):
        low = mesh_object("low", *creature.low())
    else:
        low = remeshed(points, faces, creature.WARPS, creature.TRIANGLES, args.work)
    tidy(low)
    materials(low, creature)
    rig = armature(creature.SKELETON)
    skin(low, rig, creature)
    lows, highs, tints = add_extras(low, high, colours, creature)
    activate(*reversed(highs))
    bpy.ops.object.join()
    colour(high, tints)
    activate(*reversed(lows))
    bpy.ops.object.join()
    for polygon in low.data.polygons:
        polygon.use_smooth = True
    activate(low)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=np.radians(75), island_margin=0.006, area_weight=0.6)
    bpy.ops.object.mode_set(mode="OBJECT")
    for modifier in low.modifiers:
        modifier.show_viewport = modifier.show_render = False
        modifier.use_deform_preserve_volume = True
    bake(high, low, creature, args.textures, creature.MAP, args.out)
    for modifier in low.modifiers:
        modifier.show_viewport = modifier.show_render = True
    high.hide_render = True
    high.hide_set(True)
    preview_materials(low, creature, args.out)
    report = {"triangles": sum(len(p.vertices) - 2 for p in low.data.polygons), "poses": {}}
    wanted = args.poses.split(",") if args.poses else None
    for name, pose in creature.poses().items():
        if wanted and name not in wanted:
            continue
        pose_rig(rig, pose.matrices())
        report["poses"][name] = export(low, args.out / f"{creature.NAME}_{name}.glb")
        if not args.no_preview:
            for view in views:
                render(args.work / f"{creature.NAME}_{name}_{int(view)}.png", *creature.POSE_VIEW, view)
    bpy.data.objects.remove(high)
    bpy.ops.file.pack_all()
    bpy.ops.wm.save_as_mainfile(filepath=str(args.work / f"{creature.NAME}.blend"), compress=True)
    print(json.dumps(report))
    (args.work / f"{creature.NAME}.json").write_text(json.dumps(report, indent=1))


main()
