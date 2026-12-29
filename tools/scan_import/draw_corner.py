import argparse
import json
import math
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stains

TILE = 3.0
WALL_OUT = TILE / 2.0
EYE = 1.6
LEVELS = ("", "_mid", "_far")
NAILED = ("look_set_sound", "look_set_leaning", "look_set_bent")
PAINTED = ("look_set", "look_broken", "look_wall", "look_roof", "look_floor", "look_shale")
STAIN_SEED = 5
PLAIN_SPECULAR = 0.5
SIDES = {
    "look_floor": ((-1.0, 0.25, 0.75), (-0.5, -1.0, 0.3)),
    "look_roof": ((-1.0, 0.25, -0.75), (-0.5, -1.0, -0.35)),
    "look_shale": ((1.0, 0.7, 0.25), (0.35, -1.0, 0.1)),
    "look_set": ((-1.0, 0.18, 0.0), (-0.75, -0.8, 0.25)),
    "look_broken": ((-1.0, 0.18, 0.0), (-0.75, -0.8, 0.25)),
    "look_screw": ((-1.0, 0.5, 0.35), (0.3, 1.0, 0.1)),
}
BESIDE = ("look_floor_rock_a", "look_roof_shale_a", "look_set_sound_a", "look_set_split_post_a", "look_broken_cap", "look_shale_fallen_a")
CORNER = {
    "1_lantern": {"at": (0.0, 0.0, EYE), "to": (6.0, 0.0, EYE + 0.21), "light": "lantern"},
    "2_bulb": {"at": (0.0, 0.0, EYE), "to": (6.0, 0.0, EYE + 0.21), "light": "bulb"},
    "3_even": {"at": (0.0, 0.0, EYE), "to": (6.0, 0.0, EYE + 0.21), "light": "even"},
    "4_floor_joint": {"at": (2.3, 0.5, 1.5), "to": (4.7, -0.5, 0.0), "light": "even"},
    "5_roof_joint": {"at": (2.4, 0.3, 1.0), "to": (4.7, -0.2, 2.2), "light": "even"},
    "6_foot_of_the_wall": {"at": (3.4, 0.4, 0.9), "to": (4.7, -1.4, 0.35), "light": "lantern"},
    "7_broken_cap": {"at": (3.9, 0.2, EYE), "to": (6.0, 0.0, 1.95), "light": "lantern"},
    "8_split_post": {"at": (4.9, 0.3, EYE), "to": (6.9, -1.3, 1.5), "light": "lantern"},
    "9_shale_at_the_wall": {"at": (3.1, 0.6, EYE), "to": (4.0, -1.45, 1.9), "light": "lantern"},
    "w1_post": {"at": (3.05, 0.35, 1.5), "to": (4.0, 1.36, 1.35), "light": "lantern", "energy": 130.0},
    "w2_cap_and_boards": {"at": (2.75, -0.1, 1.45), "to": (4.0, 0.35, 2.15), "light": "lantern", "energy": 130.0},
    "w3_foot": {"at": (0.9, -0.3, 1.0), "to": (2.0, -1.36, 0.3), "light": "lantern", "energy": 130.0},
    "w4_cap_from_below": {"at": (1.15, -0.2, 1.6), "to": (2.0, 0.25, 2.05), "light": "lantern", "energy": 130.0},
}


def arguments():
    parser = argparse.ArgumentParser(description="Draw the pieces of the target corner with their pictures inside Blender, on the processor: each alone from two sides, three levels of detail beside each other, and the corner as its list places it, by lantern, by bulb and in even light.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/corner.json"))
    parser.add_argument("--made", type=Path, nargs="+", required=True, help="folders with meshes, textures and materials")
    parser.add_argument("--game", type=Path, default=Path("assets/gen/mine"))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--only", nargs="*", choices=("pieces", "levels", "corner"), default=("pieces", "levels", "corner"))
    parser.add_argument("--samples", type=int, default=24)
    parser.add_argument("--marks", type=Path, default=Path("specs/mine/look/marks/crushed_gallery.marks.json"))
    parser.add_argument("--stains", type=Path, help="the folder of the stain sheets; left out, the corner is drawn without stains")
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1:])


class Shelf:
    def __init__(self, made, game):
        self.made, self.game = made, game
        self.meshes, self.materials = {}, {}

    def material(self, name, layer=None):
        if (name, layer) not in self.materials:
            made = self.pictured(name, layer)
            made["picture"] = name
            self.materials[name, layer] = made
        return self.materials[name, layer]

    def pictured(self, name, layer):
        for folder in self.made:
            told = folder / "materials" / f"{name}.material.json"
            if told.exists():
                return shaded(name, folder, json.loads(told.read_text(encoding="utf-8")), layer)
        picture = self.game / "textures" / f"{name}.png"
        if picture.exists():
            return shaded(name, self.game, {"color_picture": f"textures/{name}.png", "rough": 0.9}, layer)
        raise SystemExit(f"no picture is called {name}")

    def parts(self, name):
        if name not in self.meshes:
            path = next((folder / "meshes" / f"{name}.glb" for folder in (*self.made, self.game) if (folder / "meshes" / f"{name}.glb").exists()), None)
            if path is None:
                raise SystemExit(f"no mesh is called {name}")
            bpy.ops.import_scene.gltf(filepath=str(path))
            found = []
            for item in list(bpy.context.selected_objects):
                if item.type == "MESH":
                    layers = item.data.color_attributes
                    if name.startswith(PAINTED) and not len(layers):
                        raise SystemExit(f"{name} came in without its painted colour")
                    for slot in item.material_slots:
                        slot.material = self.material(slot.material.name.split(".")[0], layers[0].name if len(layers) else None)
                    found.append((item.data, item.matrix_world.copy()))
                bpy.data.objects.remove(item)
            self.meshes[name] = found
        return self.meshes[name]

    def put(self, name, where):
        items = []
        for data, at in self.parts(name):
            item = bpy.data.objects.new(name, data)
            item.matrix_world = where @ at
            bpy.context.scene.collection.objects.link(item)
            items.append(item)
        bpy.context.view_layer.update()
        return items


def shaded(name, folder, told, layer=None):
    material = bpy.data.materials.new(f"seen_{name}")
    material.use_nodes = True
    tree = material.node_tree
    shader = next(node for node in tree.nodes if node.type == "BSDF_PRINCIPLED")

    def picture(member, space):
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str((folder / told[member]).resolve()), check_existing=True)
        node.image.colorspace_settings.name = space
        return node.outputs["Color"]

    color = picture("color_picture", "sRGB")
    if layer is not None:
        paint = tree.nodes.new("ShaderNodeVertexColor")
        paint.layer_name = layer
        both = tree.nodes.new("ShaderNodeVectorMath")
        both.operation = "MULTIPLY"
        tree.links.new(color, both.inputs[0])
        tree.links.new(paint.outputs["Color"], both.inputs[1])
        color = both.outputs["Vector"]
        dull = tree.nodes.new("ShaderNodeMath")
        dull.operation = "MULTIPLY"
        dull.inputs[1].default_value = PLAIN_SPECULAR
        tree.links.new(paint.outputs["Alpha"], dull.inputs[0])
        tree.links.new(dull.outputs[0], shader.inputs["Specular IOR Level"])
    tree.links.new(color, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = told.get("rough", 1.0)
    shader.inputs["Metallic"].default_value = told.get("metal", 0.0)
    if "surface_picture" in told:
        split = tree.nodes.new("ShaderNodeSeparateColor")
        tree.links.new(picture("surface_picture", "Non-Color"), split.inputs[0])
        tree.links.new(split.outputs[1], shader.inputs["Roughness"])
    if "bumps_picture" in told:
        bumps = tree.nodes.new("ShaderNodeNormalMap")
        tree.links.new(picture("bumps_picture", "Non-Color"), bumps.inputs["Color"])
        tree.links.new(bumps.outputs["Normal"], shader.inputs["Normal"])
    return material


def stained(folder, told, opacity):
    material = bpy.data.materials.new("stain")
    material.use_nodes = True
    tree = material.node_tree
    shader = next(node for node in tree.nodes if node.type == "BSDF_PRINCIPLED")
    surface = next(node for node in tree.nodes if node.type == "OUTPUT_MATERIAL").inputs["Surface"]

    def picture(member, space):
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str((folder / told[member]).resolve()), check_existing=True)
        node.image.colorspace_settings.name = space
        node.image.alpha_mode = "CHANNEL_PACKED"
        return node

    color = picture("color_picture", "sRGB")
    part = tree.nodes.new("ShaderNodeMath")
    part.operation = "MULTIPLY"
    part.inputs[1].default_value = told["opacity"] * opacity
    tree.links.new(color.outputs["Alpha"], part.inputs[0])
    clear = tree.nodes.new("ShaderNodeBsdfTransparent")
    if told["paints"] == "darkens":
        shade = tree.nodes.new("ShaderNodeMix")
        shade.data_type = "RGBA"
        fields = {field.identifier: field for field in shade.inputs}
        fields["A_Color"].default_value = (1.0, 1.0, 1.0, 1.0)
        tree.links.new(part.outputs[0], fields["Factor_Float"])
        tree.links.new(color.outputs["Color"], fields["B_Color"])
        tree.links.new(next(field for field in shade.outputs if field.identifier == "Result_Color"), clear.inputs["Color"])
        tree.links.new(clear.outputs[0], surface)
        return material
    tree.links.new(color.outputs["Color"], shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = told.get("rough", 1.0)
    if "bumps_picture" in told:
        bumps = tree.nodes.new("ShaderNodeNormalMap")
        tree.links.new(picture("bumps_picture", "Non-Color").outputs["Color"], bumps.inputs["Color"])
        tree.links.new(bumps.outputs["Normal"], shader.inputs["Normal"])
    mixed = tree.nodes.new("ShaderNodeMixShader")
    tree.links.new(part.outputs[0], mixed.inputs[0])
    tree.links.new(clear.outputs[0], mixed.inputs[1])
    tree.links.new(shader.outputs[0], mixed.inputs[2])
    tree.links.new(mixed.outputs[0], surface)
    return material


def triangles_of(item):
    mesh = item.data
    mesh.calc_loop_triangles()
    count = len(mesh.loop_triangles)
    loops, kinds = np.empty(count * 3, dtype=np.int32), np.empty(count, dtype=np.int32)
    ends, points = np.empty(len(mesh.loops), dtype=np.int32), np.empty(len(mesh.vertices) * 3, dtype=np.float32)
    normals = np.empty(len(mesh.loops) * 3, dtype=np.float32)
    mesh.loop_triangles.foreach_get("loops", loops)
    mesh.loop_triangles.foreach_get("material_index", kinds)
    mesh.loops.foreach_get("vertex_index", ends)
    mesh.vertices.foreach_get("co", points)
    mesh.corner_normals.foreach_get("vector", normals)
    place = np.array(item.matrix_world)
    points = points.reshape(-1, 3)[ends[loops]] @ place[:3, :3].T + place[:3, 3]
    normals = stains.unit(normals.reshape(-1, 3)[loops] @ np.linalg.inv(place[:3, :3]))
    names = np.array([slot.material["picture"] for slot in item.material_slots])[kinds]
    return points.reshape(-1, 3, 3).astype(float), normals.reshape(-1, 3, 3).astype(float), names


class Stains:
    def __init__(self, folder, marks):
        self.folder, self.rules = folder, stains.rules_of(marks)
        self.made = None

    def told(self, material):
        return json.loads((self.folder / "materials" / f"{material}.material.json").read_text(encoding="utf-8"))

    def meshes(self, items, anchors):
        parts = [(item, *triangles_of(item)) for item in items if item.type == "MESH"]
        scene = stains.soup(*(np.concatenate([part[at] for part in parts]) for at in (1, 2, 3)))
        nails = [points.mean(axis=1)[names == "iron"] for item, points, _, names in parts if item.name.startswith(NAILED)]
        anchors = {**anchors, "nail": stains.clusters(np.concatenate(nails)) if nails else []}
        kinds = {rule["material"]: self.told(rule["material"]) for rule in self.rules}
        found, triangles = [], 0
        for index, stain in enumerate(stains.placed(scene, self.rules, {name: kind["cells"][0] * kind["cells"][1] for name, kind in kinds.items()}, anchors, STAIN_SEED)):
            kind = kinds[stain["material"]]
            corners, places = stains.cut(scene, stain)
            if not len(corners):
                continue
            mesh = bpy.data.meshes.new(f"stain_{index}")
            mesh.from_pydata(corners.reshape(-1, 3).tolist(), [], np.arange(len(corners) * 3).reshape(-1, 3).tolist())
            mesh.uv_layers.new(name="cell").data.foreach_set("uv", stains.in_cell(places, stain["cell"], kind["cells"]).reshape(-1).astype(np.float32))
            mesh.materials.append(stained(self.folder, kind, stain["opacity"]))
            mesh.use_fake_user = True
            found.append(mesh)
            triangles += len(corners)
        print(f"{len(found)} stains of {triangles} triangles", flush=True)
        return found

    def put(self, items, anchors):
        if self.made is None:
            self.made = self.meshes(items, anchors)
        for mesh in self.made:
            item = bpy.data.objects.new(mesh.name, mesh)
            item.visible_shadow = False
            bpy.context.scene.collection.objects.link(item)


def cleared():
    for item in list(bpy.context.scene.collection.objects):
        bpy.data.objects.remove(item)


def faced(item, to):
    item.rotation_euler = (Vector(to) - item.location).to_track_quat("-Z", "Y").to_euler()


def lamp(kind, at, to, energy, color=(1.0, 1.0, 1.0), **members):
    data = bpy.data.lights.new(kind, kind)
    data.energy, data.color = energy, color
    for member, value in members.items():
        setattr(data, member, value)
    item = bpy.data.objects.new(kind, data)
    item.location = at
    faced(item, to)
    bpy.context.scene.collection.objects.link(item)


def world(value):
    scene = bpy.context.scene
    scene.world = scene.world or bpy.data.worlds.new("world")
    scene.world.use_nodes = True
    ground = next(node for node in scene.world.node_tree.nodes if node.type == "BACKGROUND")
    ground.inputs[0].default_value = (value, value, value, 1.0)


def seen(path, at, to, size, lens, samples):
    scene = bpy.context.scene
    eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
    eye.location, eye.data.lens, eye.data.clip_start = at, lens, 0.02
    faced(eye, to)
    scene.collection.objects.link(eye)
    scene.camera = eye
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples, scene.cycles.use_denoising = samples, True
    scene.cycles.max_bounces = 4
    scene.cycles.transparent_max_bounces = 24
    scene.render.resolution_x, scene.render.resolution_y = size
    path.parent.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(path.resolve())
    bpy.ops.render.render(write_still=True)


def ends(items):
    corners = [item.matrix_world @ Vector(corner) for item in items for corner in item.bound_box]
    low = Vector([min(corner[axis] for corner in corners) for axis in range(3)])
    high = Vector([max(corner[axis] for corner in corners) for axis in range(3)])
    return low, high


def alone(items, side, path, size, samples, near=1.35, tall=1.9):
    low, high = ends(items)
    middle, way = (low + high) / 2.0, Vector(side).normalized()
    at = middle + way * max((high - low).length * near, (high - low).z * tall)
    across = way.cross(Vector((0.0, 0.0, 1.0))).normalized()
    world(0.18)
    lamp("SUN", at, at - way - across * 1.1 - Vector((0.0, 0.0, math.copysign(0.7, way.z + 0.01))), 4.0, angle=0.05)
    seen(path, at, middle, size, 45.0, samples)


def pieces_of(spec):
    names = [*spec["floor"]["pieces"], *spec["roof"]["pieces"], *spec["timber"]["pieces"], *spec["jack"]["pieces"]]
    return names + [name for group in spec["shale"]["groups"].values() for name in group["pieces"]]


def sides_of(name):
    return next(sides for start, sides in SIDES.items() if name.startswith(start))


def draw_pieces(spec, shelf, out, samples):
    for name in pieces_of(spec):
        for index, side in enumerate(sides_of(name)):
            cleared()
            alone(shelf.put(name, Matrix.Identity(4)), side, out / "pieces" / f"{name}_{index}.png", (640, 480), samples)


def draw_levels(shelf, out, samples):
    for name in BESIDE:
        for index, ending in enumerate(LEVELS):
            cleared()
            alone(shelf.put(name + ending, Matrix.Identity(4)), sides_of(name)[0], out / "levels" / f"{name}_{index}.png", (640, 480), samples)


def at_wall(along, side):
    return Matrix.Translation((along, WALL_OUT * side, 0.0)) @ Matrix.Rotation(math.radians(-90.0 * side), 4, "Z")


def build_corner(spec, shelf):
    walls, items = 0, []
    for tile, names in spec["placed"]["tiles"].items():
        along = (spec["placed"]["from_row"] - int(tile.split(",")[0])) * TILE
        for side in (1, -1):
            items += shelf.put(f"look_wall_shale_low_{chr(ord('a') + walls)}_mid", at_wall(along, side))
            walls += 1
        items += shelf.put("gallery_rail", Matrix.Translation((along, 0.0, 0.0)))
        plates = 0
        sets = [one for one in names if one.startswith(("look_set", "look_broken"))]
        for one in names:
            name, *turned = one.split()
            if name in spec["asked"]:
                continue
            turn = Matrix.Rotation(math.pi, 4, "Z") if turned else Matrix.Identity(4)
            if one in sets:
                step = 1.0 if len(sets) == 3 else 2.0
                items += shelf.put(name, Matrix.Translation((along + (sets.index(one) - (len(sets) - 1) / 2.0) * step, 0.0, 0.0)) @ turn)
            elif name.startswith("look_shale"):
                items += shelf.put(name, at_wall(along + (0.5, -0.5, 0.5)[plates % 3], (-1, 1, -1)[plates % 3]))
                plates += 1
            elif name.startswith("look_screw"):
                items += shelf.put(name, Matrix.Translation((along + 0.75, 1.05, 0.03)))
            else:
                items += shelf.put(name, Matrix.Translation((along, 0.0, 0.0)) @ turn)
    return items


def anchors_of(spec):
    from_row = spec["placed"]["from_row"]
    along = {name.split()[0]: (from_row - int(tile.split(",")[0])) * TILE for tile, names in spec["placed"]["tiles"].items() for name in names}
    lamp, broken = along["look_roof_shale_lamp"], along["look_roof_shale_break"]
    return {"spot_light": [(lamp, 0.0, 2.05)], "break": [(broken - 0.5, 0.7, 2.2), (broken + 0.55, -0.6, 2.2)]}


def lit(kind, at, way, across, energy):
    world(0.0015)
    if kind == "lantern":
        hand = at + across * 0.28 - Vector((0.0, 0.0, 0.3)) + way * 0.2
        lamp("SPOT", hand, hand + way, energy, (1.0, 0.72, 0.42), spot_size=math.radians(124.0), spot_blend=0.5, shadow_soft_size=0.02)
    elif kind == "bulb":
        lamp("POINT", (TILE, 0.0, 2.05), (TILE, 0.0, 0.0), 260.0, (1.0, 0.7, 0.4), shadow_soft_size=0.03)
    else:
        lamp("POINT", at - across * 0.5 + Vector((0.0, 0.0, 0.1)), at + way, 420.0, shadow_soft_size=0.3)


def draw_corner(spec, shelf, out, samples, marks):
    for name, view in CORNER.items():
        cleared()
        items = build_corner(spec, shelf)
        if marks:
            marks.put(items, anchors_of(spec))
        at, to = Vector(view["at"]), Vector(view["to"])
        way = (to - at).normalized()
        lit(view["light"], at, way, way.cross(Vector((0.0, 0.0, 1.0))).normalized(), view.get("energy", 420.0))
        seen(out / "corner" / f"{name}.png", at, to, (960, 540), 21.0, samples)


def main():
    args = arguments()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    shelf = Shelf(args.made, args.game)
    if "corner" in args.only:
        draw_corner(spec, shelf, args.out, args.samples, Stains(args.stains, args.marks) if args.stains else None)
    if "pieces" in args.only:
        draw_pieces(spec, shelf, args.out, args.samples)
    if "levels" in args.only:
        draw_levels(shelf, args.out, args.samples)


main()
