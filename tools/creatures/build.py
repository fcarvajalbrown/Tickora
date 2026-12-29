import argparse
import importlib
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
MOST_MISSED = 0.002
<<<<<<< HEAD
LEAST_SLOPE = 0.2
SHELL_ROUNDS = 12
SMALLEST_SHELL = 60
=======
LEAST_SLOPE = 0.5
SHELL_ROUNDS = 12
SMALLEST_SHELL = 40
>>>>>>> origin/overnight/mine-next
TRIM_SHADE = 0.45
SAME_SHAPE_CAGE = 0.0006
NEAR_CAGE = 0.004
STRAY = 0.006
MOST_STRAYS = 0.012
FAR_FROM_ZERO = 10.0
PYTHON = os.environ["CREATURE_PYTHON"]
sys.path.insert(0, str(HERE))

from detail import fine, kept, key_of
<<<<<<< HEAD
from sdf import nearest_on, to_path
=======
from sdf import nearest_on, to_path, whole_line
>>>>>>> origin/overnight/mine-next


def mesh_object(name, points, faces):
    mesh = bpy.data.meshes.new(name)
    if isinstance(faces, np.ndarray):
        faces = faces.astype(np.int32)
        mesh.vertices.add(len(points))
        mesh.vertices.foreach_set("co", np.asarray(points, np.float32).ravel())
        mesh.loops.add(faces.size)
        mesh.loops.foreach_set("vertex_index", faces.ravel())
        mesh.polygons.add(len(faces))
        mesh.polygons.foreach_set("loop_start", np.arange(0, faces.size, faces.shape[1], dtype=np.int32))
        mesh.update(calc_edges=True)
    else:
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


def moved_by(points, warp):
    points = np.asarray(points, float)
    inner, outer, scale = warp["inner"], warp["outer"], warp["scale"]
    slope = (outer - scale * inner) / (outer - inner)
    if slope < LEAST_SLOPE:
        raise ValueError(f"a warp from {inner} to {outer} by {scale} folds the surface over itself: make outer larger or scale smaller")
    centre = warp["centre"] if "centre" in warp else nearest_on(points, warp["path"])
    away = points - centre
    far = np.linalg.norm(away, axis=1)
    wanted = np.where(far < inner, scale * far, np.where(far < outer, scale * inner + slope * (far - inner), far))
    return centre + away * (wanted / np.maximum(far, 1e-9))[:, None]


def swell(points, warps):
    done = []
    for warp in warps:
        placed = dict(warp)
        for earlier in done:
            for part in ("centre", "path"):
                if part in placed:
                    placed[part] = moved_by(np.atleast_2d(placed[part]), earlier).reshape(np.shape(placed[part]))
        points = moved_by(points, placed)
        done.append(placed)
    return points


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


def smoothed(table, edges):
    total, count = table.copy(), np.ones(len(table))
    for a, b in ((0, 1), (1, 0)):
        np.add.at(total, edges[:, a], table[edges[:, b]])
        np.add.at(count, edges[:, a], 1)
    return total / count[:, None]


def four_without_a_step(table):
    return np.maximum(table - np.sort(table, axis=1)[:, -5][:, None], 0)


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
        table = smoothed(table, edges)
    if hasattr(creature, "trunk_of"):
        part = creature.trunk_of(points_of(item))[:, None]
        for _ in range(creature.SMOOTH_TRUNK):
            table = table * (1 - part) + smoothed(table, edges) * part
        table = four_without_a_step(table)
    limit = np.sort(table, axis=1)[:, -4][:, None]
    table = np.where(table >= limit, table, 0)
    table /= table.sum(axis=1, keepdims=True)
    item.vertex_groups.clear()
    for name, column in order.items():
        group = item.vertex_groups.new(name=name)
        for index in np.nonzero(table[:, column] > 0.004)[0]:
            group.add([int(index)], float(table[index, column]), "REPLACE")


def grain(item, values):
    layer = item.data.attributes.new("grain", "FLOAT", "POINT")
    layer.data.foreach_set("value", np.asarray(values, np.float32))


def pores(tree, creature):
    where = tree.nodes.new("ShaderNodeTexCoord")
    strength = tree.nodes.new("ShaderNodeAttribute")
    strength.attribute_name = "grain"
    total = None
    for size, depth in creature.PORES:
        cells = tree.nodes.new("ShaderNodeTexVoronoi")
        cells.feature = "DISTANCE_TO_EDGE"
        cells.inputs["Scale"].default_value = 1 / size
        tree.links.new(where.outputs["Object"], cells.inputs["Vector"])
        rise = tree.nodes.new("ShaderNodeMapRange")
        rise.interpolation_type = "SMOOTHSTEP"
        rise.inputs["From Max"].default_value = 0.28
        rise.inputs["To Max"].default_value = depth
        tree.links.new(cells.outputs["Distance"], rise.inputs["Value"])
        if total is None:
            total = rise.outputs["Result"]
        else:
            both = tree.nodes.new("ShaderNodeMath")
            tree.links.new(total, both.inputs[0])
            tree.links.new(rise.outputs["Result"], both.inputs[1])
            total = both.outputs[0]
    scaled = tree.nodes.new("ShaderNodeMath")
    scaled.operation = "MULTIPLY"
    tree.links.new(total, scaled.inputs[0])
    tree.links.new(strength.outputs["Fac"], scaled.inputs[1])
    return scaled.outputs[0]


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
    rough = tree.nodes.new("ShaderNodeAttribute")
    rough.attribute_name = "grain"
    raised = tree.nodes.new("ShaderNodeMath")
    raised.operation = "MULTIPLY"
    tree.links.new(height.outputs["Color"], raised.inputs[0])
    tree.links.new(rough.outputs["Fac"], raised.inputs[1])
    tree.links.new(raised.outputs[0], bump.inputs["Height"])
    if hasattr(creature, "PORES"):
        close = tree.nodes.new("ShaderNodeBump")
        close.inputs["Distance"].default_value = 1.0
        tree.links.new(pores(tree, creature), close.inputs["Height"])
        tree.links.new(bump.outputs["Normal"], close.inputs["Normal"])
        bump = close
    plain = tree.nodes.new("ShaderNodeBsdfDiffuse")
    tree.links.new(bump.outputs["Normal"], plain.inputs["Normal"])
    tree.links.new(glow.outputs[0], out.inputs["Surface"])
    return material, tree, out, glow, plain


def cycles(scene):
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    if os.environ.get("CREATURE_GPU") == "1":
        options = bpy.context.preferences.addons["cycles"].preferences
        options.compute_device_type = "OPTIX"
        options.get_devices()
        for device in options.devices:
            device.use = device.type == "OPTIX"
        if not any(device.use for device in options.devices):
            raise SystemExit("CREATURE_GPU is set and no OptiX card was found")
        scene.cycles.device = "GPU"


def part_of(item, name, first, last):
    part = item.copy()
    part.data = item.data.copy()
    part.name = name
    bpy.context.collection.objects.link(part)
    work = bmesh.new()
    work.from_mesh(part.data)
    work.faces.ensure_lookup_table()
    bmesh.ops.delete(work, geom=[face for face in work.faces if not first <= face.index < last], context="FACES")
    work.to_mesh(part.data)
    work.free()
    return part


def drawn(item, size):
    data = item.data
    data.calc_loop_triangles()
    places = np.empty(len(data.loops) * 2, np.float32)
    data.uv_layers.active.data.foreach_get("uv", places)
    loops = np.empty(len(data.loop_triangles) * 3, np.int32)
    data.loop_triangles.foreach_get("loops", loops)
    vertices = np.empty(len(data.loop_triangles) * 3, np.int32)
    data.loop_triangles.foreach_get("vertices", vertices)
    solid = points_of(item)[vertices].reshape(-1, 3, 3)
    mask = np.zeros((size, size), bool)
    where = np.zeros((size, size, 3), np.float32)
    for corners, ends in zip(places.reshape(-1, 2)[loops].reshape(-1, 3, 2) * size - 0.5, solid):
        low = np.clip(np.floor(corners.min(0)).astype(int), 0, size - 1)
        high = np.clip(np.ceil(corners.max(0)).astype(int), 0, size - 1)
        x, y = np.meshgrid(np.arange(low[0], high[0] + 1), np.arange(low[1], high[1] + 1))
        a, b, c = corners
        area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(area) < 1e-9:
            continue
        u = ((b[0] - x) * (c[1] - y) - (b[1] - y) * (c[0] - x)) / area
        v = ((c[0] - x) * (a[1] - y) - (c[1] - y) * (a[0] - x)) / area
        inside = (u >= 0) & (v >= 0) & (u + v <= 1)
        mask[y, x] |= inside
        where[y[inside], x[inside]] = np.stack([u, v, 1 - u - v], axis=2)[inside] @ ends
    return mask[::-1], where[::-1]


def covered(item, size):
    return drawn(item, size)[0]


def widened(mask, rounds):
    for _ in range(rounds):
        mask = mask | np.roll(mask, 1, 0) | np.roll(mask, -1, 0) | np.roll(mask, 1, 1) | np.roll(mask, -1, 1)
    return mask


def stop_at_holes(picture, masks, drawn):
    missed = sum(int((mask & (picture.max(axis=2) == 0)).sum()) for mask in masks)
    print(f"baked {drawn} pixels, {missed} of them missed the sculpture")
    if missed > drawn * MOST_MISSED:
        raise SystemExit(f"{missed} of {drawn} pixels found no sculpture: change CAGE")


def stop_at_strays(found, mask, places, stray, skeleton):
    away = np.linalg.norm(found[mask] - FAR_FROM_ZERO - places[mask], axis=1)
    strays = (away > stray).mean()
    lost = places[mask][away > stray][::50]
    if len(lost):
        distances = np.stack([to_path(lost, [skeleton.head(name), skeleton.tail(name)]) for name in skeleton.names], axis=1)
        bones, counts = np.unique(distances.argmin(axis=1), return_counts=True)
        print("strays lie at", ", ".join(f"{skeleton.names[bones[i]]} {counts[i] / len(lost):.0%}" for i in np.argsort(-counts)[:8]), f"and the farthest is {away.max() * 1000:.0f} mm away")
    print(f"baked from {np.median(away) * 1000:.1f} mm away, 99% within {np.quantile(away, 0.99) * 1000:.1f} mm, {strays:.2%} from more than {stray * 1000:.0f} mm")
    if strays > MOST_STRAYS:
        raise SystemExit(f"{strays:.2%} of the pixels took their colour from another part of the body")


def bake(pairs, creature, textures, size, folder, work, key):
    scene = bpy.context.scene
    cycles(scene)
    scene.cycles.samples = 1
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6
    material, tree, out, glow, plain = high_material(creature, textures)
    where = tree.nodes.new("ShaderNodeTexCoord")
    shifted = tree.nodes.new("ShaderNodeVectorMath")
    shifted.inputs[1].default_value = (FAR_FROM_ZERO,) * 3
    tree.links.new(where.outputs["Object"], shifted.inputs[0])
    place = tree.nodes.new("ShaderNodeEmission")
    tree.links.new(shifted.outputs[0], place.inputs["Color"])
    surfaces = {"place": place, "colour": glow, "normal": plain, "shade": plain}
    for high, _, _ in pairs:
        high.data.materials.clear()
        high.data.materials.append(material)
    receiver = bpy.data.materials.new("receiver")
    receiver.use_nodes = True
    node = receiver.node_tree.nodes.new("ShaderNodeTexImage")
    receiver.node_tree.nodes.active = node
    for _, low, _ in pairs:
        for index in range(len(low.data.materials)):
            low.data.materials[index] = receiver
    masks, places = zip(*(drawn(low, size) for _, low, _ in pairs))
    pixels_used = sum(int(mask.sum()) for mask in masks)
    results = {}
    for kind, passes, samples in (("place", "EMIT", 1), ("colour", "EMIT", 4), ("normal", "NORMAL", 4), ("shade", "AO", 24)):
        picture = bpy.data.images.new(kind, size, size, float_buffer=True)
        picture.colorspace_settings.name = "Non-Color"
        node.image = picture
        tree.links.new(surfaces[kind].outputs[0], out.inputs["Surface"])
        scene.cycles.samples = samples

        def shot(high, low, cage):
            for _, other, _ in pairs:
                other.hide_render = other is not low
            activate(high, low)
            bpy.ops.object.bake(
                type=passes,
                use_selected_to_active=True,
                cage_extrusion=cage,
                max_ray_distance=cage * 2,
                margin=12,
                normal_space="TANGENT",
            )
            pixels = np.empty(size * size * 4, np.float32)
            picture.pixels.foreach_get(pixels)
            return pixels.reshape(size, size, 4)[::-1, :, :3].copy()

<<<<<<< HEAD
        results[kind] = kept(work, f"bake_{kind}", key_of(key, kind, size, samples), baked)["picture"]
        if kind == "colour":
            stop_at_holes(results[kind], masks, drawn)
=======
        def baked():
            shots = {}
            for index, (high, low, cages) in enumerate(pairs):
                for step, cage in enumerate(cages):
                    shots[f"{index}_{step}"] = shot(high, low, cage)
            return shots

        results[kind] = kept(work, f"bake_{kind}", key_of(key, kind, size, samples), baked)
    chosen = {}
    for kind, shots in results.items():
        whole = None
        for index, (_, _, cages) in enumerate(pairs):
            found = shots[f"{index}_{len(cages) - 1}"]
            for step in range(len(cages) - 2, -1, -1):
                met = results["place"][f"{index}_{step}"].max(axis=2, keepdims=True) > 0
                found = np.where(met, shots[f"{index}_{step}"], found)
            whole = found if whole is None else np.where(widened(masks[index], 2)[..., None], found, whole)
        chosen[kind] = whole
    results = chosen
    stop_at_holes(results["place"], masks, pixels_used)
    stop_at_strays(results["place"], masks[0], places[0], getattr(creature, "STRAY", STRAY), creature.SKELETON)
>>>>>>> origin/overnight/mine-next
    trimmed = widened(masks[1], 2)[..., None] if len(masks) > 1 else False
    shade = np.where(trimmed, np.maximum(results["shade"][..., :1], TRIM_SHADE), results["shade"][..., :1])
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


def light_and_camera(target, distance, side, lift):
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
    camera.location = Vector(target) + Vector((np.cos(turn) * distance, np.sin(turn) * distance, lift))
    camera.rotation_euler = (Vector(target) - camera.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = camera


def render(path, target, distance, side=90.0, size=(620, 620), samples=12, lift=0.15):
    light_and_camera(target, distance, side, lift)
    scene = bpy.context.scene
    cycles(scene)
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


def cut(item, line):
    wanted = {tuple(sorted(pair)) for pair in zip(line[:-1], line[1:])}
    found = [edge for edge in item.data.edges if tuple(sorted(edge.vertices)) in wanted]
    if len(found) != len(wanted):
        raise ValueError(f"{item.name}: {len(wanted) - len(found)} edges of its seam are not there")
    for edge in found:
        edge.use_seam = True


def add_extras(low, high, colours, creature):
    lows, highs = [low], [high]
    tints = [colours]
    for i, extra in enumerate(creature.extras()):
        for target, kept in ((f"xl{i}", lows), (f"xh{i}", highs)):
            item = mesh_object(target, extra["verts"], extra["faces"])
            kept.append(item)
            if target.startswith("xl"):
                item.data.materials.append(bpy.data.materials[f"{creature.NAME}_{extra['material']}"])
                cut(item, extra.get("seam") or whole_line(len(extra["verts"]), extra["faces"]))
                for bone, weight in extra["bones"].items():
                    group = item.vertex_groups.new(name=bone)
                    values = np.broadcast_to(weight, len(extra["verts"]))
                    for index, value in enumerate(values):
                        group.add([index], float(value), "REPLACE")
            if target.startswith("xh"):
                grain(item, np.zeros(len(extra["verts"])))
                item.data.polygons.foreach_set("use_smooth", np.ones(len(item.data.polygons), bool))
        tint = np.asarray(extra["colour"], float)
        tints.append(np.broadcast_to(tint, (len(extra["verts"]), 3)))
    return lows, highs, np.vstack(tints)


def make_far(low, triangles):
    far = low.copy()
    far.data = low.data.copy()
    far.name = "far"
    bpy.context.collection.objects.link(far)
    for modifier in list(far.modifiers):
        if modifier.type != "ARMATURE":
            far.modifiers.remove(modifier)
    now = sum(len(polygon.vertices) - 2 for polygon in far.data.polygons)
    fewer = far.modifiers.new("fewer", "DECIMATE")
    fewer.ratio = triangles / now
    fewer.use_collapse_triangulate = True
    activate(far)
    bpy.ops.object.modifier_move_to_index(modifier="fewer", index=0)
    bpy.ops.object.modifier_apply(modifier="fewer")
    corners = np.empty(len(far.data.loops) * 2, np.float32)
    layer = far.data.uv_layers.active.data
    layer.foreach_get("uv", corners)
    layer.foreach_set("uv", np.clip(corners, 0, 1))
    print("far", len(far.data.polygons), "triangles")
    far.hide_render = True
    return far


def materials(low, creature):
    names = creature.MATERIALS
    for name in names:
        low.data.materials.append(bpy.data.materials.new(f"{creature.NAME}_{name}"))
    centres = np.array([polygon.center for polygon in low.data.polygons])
    chosen = creature.material_of(centres)
    low.data.polygons.foreach_set("material_index", chosen.astype(np.int32))


def choose_faces(item, first, last):
    bpy.ops.mesh.select_mode(type="FACE")
    work = bmesh.from_edit_mesh(item.data)
    for face in work.faces:
        face.select_set(first <= face.index < last)
    bmesh.update_edit_mesh(item.data)


def pieces_of(labels, pairs):
    names = np.arange(len(labels))
    pairs = pairs[labels[pairs[:, 0]] == labels[pairs[:, 1]]]
    while True:
        low = np.minimum(names[pairs[:, 0]], names[pairs[:, 1]])
        before = names.copy()
        np.minimum.at(names, pairs[:, 0], low)
        np.minimum.at(names, pairs[:, 1], low)
        names = names[names]
        if np.array_equal(names, before):
            return names


def votes_of(labels, pairs, count):
    votes = np.zeros((len(labels), count))
    np.add.at(votes, (pairs[:, 0], labels[pairs[:, 1]]), 1.0)
    np.add.at(votes, (pairs[:, 1], labels[pairs[:, 0]]), 1.0)
    return votes


def smooth_shells(labels, pairs):
    count = int(labels.max()) + 1
    for _ in range(SHELL_ROUNDS):
        votes = votes_of(labels, pairs, count)
        votes[np.arange(len(labels)), labels] += 1.2
        labels = votes.argmax(axis=1)
    for _ in range(4):
        names = pieces_of(labels, pairs)
        kinds, places, sizes = np.unique(names, return_inverse=True, return_counts=True)
        small = sizes < SMALLEST_SHELL
        if not small.any():
            break
        votes = np.zeros((len(kinds), count))
        np.add.at(votes, places, votes_of(labels, pairs, count))
        votes[np.arange(len(kinds)), labels[kinds]] = 0.0
        labels = np.where(small[places], votes.argmax(axis=1)[places], labels)
    return labels, pieces_of(labels, pairs)


def lay_out(item, creature, body_faces, margin):
    centres = np.array([polygon.center for polygon in item.data.polygons])[:body_faces]
<<<<<<< HEAD
=======
    normals = np.array([polygon.normal for polygon in item.data.polygons])[:body_faces]
>>>>>>> origin/overnight/mine-next
    work = bmesh.new()
    work.from_mesh(item.data)
    work.edges.ensure_lookup_table()
    beside = [(edge.index, *(face.index for face in edge.link_faces)) for edge in work.edges if len(edge.link_faces) == 2]
    work.free()
    beside = np.array([row for row in beside if max(row[1:]) < body_faces])
<<<<<<< HEAD
    labels, names = smooth_shells(creature.shell_of(centres), beside[:, 1:])
    seams = np.zeros(len(item.data.edges), bool)
=======
    labels, names = smooth_shells(creature.shell_of(centres, normals), beside[:, 1:])
    seams = np.empty(len(item.data.edges), bool)
    item.data.edges.foreach_get("use_seam", seams)
>>>>>>> origin/overnight/mine-next
    seams[beside[names[beside[:, 1]] != names[beside[:, 2]], 0]] = True
    item.data.edges.foreach_set("use_seam", seams)
    print("shells", len(np.unique(names)), "smallest", int(np.unique(names, return_counts=True)[1].min()), "faces")
    bpy.ops.object.mode_set(mode="EDIT")
<<<<<<< HEAD
    choose_faces(item, 0, body_faces)
    bpy.ops.uv.unwrap(method="ANGLE_BASED", fill_holes=True, margin=0.0)
    choose_faces(item, body_faces, len(item.data.polygons))
    bpy.ops.uv.smart_project(angle_limit=np.radians(75), island_margin=margin)
    choose_faces(item, 0, len(item.data.polygons))
=======
    choose_faces(item, 0, len(item.data.polygons))
    bpy.ops.uv.unwrap(method="MINIMUM_STRETCH", fill_holes=True, iterations=12, no_flip=True, margin=0.0)
>>>>>>> origin/overnight/mine-next
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bpy.ops.uv.pack_islands(rotate=True, scale=True, margin_method="FRACTION", margin=margin)
    bpy.ops.object.mode_set(mode="OBJECT")


def room_of(item):
    size = 1024
    item.data.calc_loop_triangles()
    places = np.empty(len(item.data.loops) * 2, np.float32)
    item.data.uv_layers.active.data.foreach_get("uv", places)
    loops = np.empty(len(item.data.loop_triangles) * 3, np.int32)
    item.data.loop_triangles.foreach_get("loops", loops)
    a, b, c = np.moveaxis(places.reshape(-1, 2)[loops].reshape(-1, 3, 2), 1, 0)
    asked = np.abs((b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])).sum() / 2
    print(f"picture: {asked:.1%} asked for by the triangles, {covered(item, size).mean():.1%} covered")


def main():
    parser = argparse.ArgumentParser(description="Sculpt, retopologise, bake, rig, pose and export one creature inside Blender.")
    parser.add_argument("creature")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--work", type=Path, required=True)
    parser.add_argument("--textures", type=Path, required=True)
    parser.add_argument("--stage", choices=("clay", "low", "full"), default="full")
    parser.add_argument("--step", type=float)
    parser.add_argument("--map", type=int, help="side of the baked pictures, for a small trial")
    parser.add_argument("--triangles", type=int, help="triangles of the game mesh without teeth, claws and hair, for a small trial")
    parser.add_argument("--views", default="0,90")
    parser.add_argument("--poses")
    parser.add_argument("--no-preview", action="store_true")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    args.work.mkdir(parents=True, exist_ok=True)
    args.out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    creature = importlib.import_module(args.creature)
    creature.MAP = args.map or creature.MAP
    creature.TRIANGLES = args.triangles or creature.TRIANGLES
    views = [float(v) for v in args.views.split(",")]
    step = args.step or creature.STEP
    sources = [HERE / name for name in (f"{args.creature}.py", "sdf.py", "rig.py", "detail.py")]
    shape = key_of(*sources, step)

    def sculpted():
        points, faces = largest_piece(*creature.sculpt(step))
        return {"points": points, "faces": faces}

    def detailed():
        made = kept(args.work, "shape", shape, sculpted)
        points, faces = made["points"], made["faces"]
        if hasattr(creature, "relief"):
            points, faces = fine(points, faces, creature.relief, creature.ROUNDS)
        return {"points": points, "faces": faces, "colours": creature.paint(points, faces)}

    made = kept(args.work, "shape", shape, sculpted)
    points, faces = made["points"], made["faces"]
    made = kept(args.work, "fine", shape, detailed)
    colours = made["colours"]
    print("high", len(made["points"]), "points", points.min(0).round(2), points.max(0).round(2))
    high = mesh_object("high", made["points"], made["faces"])
    high.data.polygons.foreach_set("use_smooth", np.ones(len(high.data.polygons), bool))
    grain(high, creature.grain_of(made["points"]) if hasattr(creature, "grain_of") else np.ones(len(made["points"])))
    if args.stage == "clay":
        colour(high, colours)
        material, tree, out, glow, plain = high_material(creature, args.textures)
        tree.links.new(glow.inputs["Color"].links[0].from_socket, plain.inputs["Color"])
        tree.links.new(plain.outputs[0], out.inputs["Surface"])
        high.data.materials.append(material)
        for i, extra in enumerate(creature.extras()):
            item = mesh_object(f"x{i}", extra["verts"], extra["faces"])
            colour(item, np.broadcast_to(np.asarray(extra["colour"], float), (len(extra["verts"]), 3)))
            grain(item, np.zeros(len(extra["verts"])))
            item.data.materials.append(material)
        wanted = args.poses.split(",") if args.poses else None
        for view in creature.CLAY_VIEWS:
            if wanted and view[0] not in wanted:
                continue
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
    body_faces = len(low.data.polygons)
    lows, highs, tints = add_extras(low, high, colours, creature)
    colour(high, colours)
    trimmings = highs[1]
    activate(*reversed(highs[1:]))
    bpy.ops.object.join()
    colour(trimmings, tints[len(colours):])
    activate(*reversed(lows))
    bpy.ops.object.join()
    for polygon in low.data.polygons:
        polygon.use_smooth = True
    activate(low)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.object.mode_set(mode="OBJECT")
    places = points_of(low)
    if hasattr(creature, "CLOSER"):
        low.data.vertices.foreach_set("co", swell(places, creature.CLOSER).ravel())
    margin = 12 / creature.MAP / 2
    if hasattr(creature, "shell_of"):
        lay_out(low, creature, body_faces, margin)
    else:
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.uv.smart_project(angle_limit=np.radians(getattr(creature, "UV_ANGLE", 75)), island_margin=margin, area_weight=0.6)
        bpy.ops.object.mode_set(mode="OBJECT")
    room_of(low)
<<<<<<< HEAD
=======
    print("laid out after", round(time.perf_counter()), "s")
>>>>>>> origin/overnight/mine-next
    low.data.vertices.foreach_set("co", places.ravel())
    low.data.update()
    for modifier in low.modifiers:
        modifier.show_viewport = modifier.show_render = False
        modifier.use_deform_preserve_volume = True
    unwrapped = np.empty(len(low.data.loops) * 2, np.float32)
    low.data.uv_layers.active.data.foreach_get("uv", unwrapped)
    key = key_of(shape, HERE / "build.py", unwrapped, points_of(low))
    body, rest = part_of(low, "body", 0, body_faces), part_of(low, "rest", body_faces, len(low.data.polygons))
    low.hide_render = True
    bake([(high, body, (NEAR_CAGE, creature.CAGE)), (trimmings, rest, (SAME_SHAPE_CAGE,))], creature, args.textures, creature.MAP, args.out, args.work, key)
    for item in (body, rest, trimmings):
        bpy.data.objects.remove(item)
    low.hide_render = False
    for modifier in low.modifiers:
        modifier.show_viewport = modifier.show_render = True
    high.hide_render = True
    high.hide_set(True)
    preview_materials(low, creature, args.out)
    if hasattr(creature, "FAR"):
        still = make_far(low, creature.FAR)
    else:
        still = low
    report = {"triangles": sum(len(p.vertices) - 2 for p in low.data.polygons), "poses": {}}
    wanted = args.poses.split(",") if args.poses else None
    for name, pose in creature.poses().items():
        if wanted and name not in wanted:
            continue
        pose_rig(rig, pose.matrices())
        report["poses"][name] = export(still, (args.out if getattr(creature, "SHIPS_STILLS", False) else args.work) / f"{creature.NAME}_{name}.glb")
        if not args.no_preview:
            for view in views:
                render(args.work / f"{creature.NAME}_{name}_{int(view)}.png", *creature.POSE_VIEW, view)
    bpy.data.objects.remove(high)
    bpy.ops.file.pack_all()
    bpy.ops.wm.save_as_mainfile(filepath=str(args.work / f"{creature.NAME}.blend"), compress=True)
    print(json.dumps(report))
    (args.work / f"{creature.NAME}.json").write_text(json.dumps(report, indent=1))


if __name__ == "__main__":
    main()
