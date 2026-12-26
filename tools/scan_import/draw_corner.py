import argparse
import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

TILE = 3.0
WALL_OUT = TILE / 2.0
EYE = 1.6
LEVELS = ("", "_mid", "_far")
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
}


def arguments():
    parser = argparse.ArgumentParser(description="Draw the pieces of the target corner with their pictures inside Blender, on the processor: each alone from two sides, three levels of detail beside each other, and the corner as its list places it, by lantern, by bulb and in even light.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/corner.json"))
    parser.add_argument("--made", type=Path, nargs="+", required=True, help="folders with meshes, textures and materials")
    parser.add_argument("--game", type=Path, default=Path("assets/gen/mine"))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--only", nargs="*", choices=("pieces", "levels", "corner"), default=("pieces", "levels", "corner"))
    parser.add_argument("--samples", type=int, default=24)
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1:])


class Shelf:
    def __init__(self, made, game):
        self.made, self.game = made, game
        self.meshes, self.materials = {}, {}

    def material(self, name):
        if name not in self.materials:
            self.materials[name] = self.painted(name)
        return self.materials[name]

    def painted(self, name):
        for folder in self.made:
            told = folder / "materials" / f"{name}.material.json"
            if told.exists():
                return shaded(name, folder, json.loads(told.read_text(encoding="utf-8")))
        picture = self.game / "textures" / f"{name}.png"
        if picture.exists():
            return shaded(name, self.game, {"color_picture": f"textures/{name}.png", "rough": 0.9})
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
                    for slot in item.material_slots:
                        slot.material = self.material(slot.material.name.split(".")[0])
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


def shaded(name, folder, told):
    material = bpy.data.materials.new(f"seen_{name}")
    material.use_nodes = True
    tree = material.node_tree
    shader = next(node for node in tree.nodes if node.type == "BSDF_PRINCIPLED")

    def picture(member, space):
        node = tree.nodes.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str((folder / told[member]).resolve()), check_existing=True)
        node.image.colorspace_settings.name = space
        return node.outputs["Color"]

    tree.links.new(picture("color_picture", "sRGB"), shader.inputs["Base Color"])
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
    walls = 0
    for tile, names in spec["placed"]["tiles"].items():
        along = (spec["placed"]["from_row"] - int(tile.split(",")[0])) * TILE
        for side in (1, -1):
            shelf.put(f"look_wall_shale_low_{chr(ord('a') + walls)}_mid", at_wall(along, side))
            walls += 1
        shelf.put("gallery_rail", Matrix.Translation((along, 0.0, 0.0)))
        plates = 0
        sets = [one for one in names if one.startswith(("look_set", "look_broken"))]
        for one in names:
            name, *turned = one.split()
            if name in spec["asked"]:
                continue
            turn = Matrix.Rotation(math.pi, 4, "Z") if turned else Matrix.Identity(4)
            if one in sets:
                step = 1.0 if len(sets) == 3 else 2.0
                shelf.put(name, Matrix.Translation((along + (sets.index(one) - (len(sets) - 1) / 2.0) * step, 0.0, 0.0)) @ turn)
            elif name.startswith("look_shale"):
                shelf.put(name, at_wall(along + (0.5, -0.5, 0.5)[plates % 3], (-1, 1, -1)[plates % 3]))
                plates += 1
            elif name.startswith("look_screw"):
                shelf.put(name, Matrix.Translation((along + 0.75, 1.05, 0.03)))
            else:
                shelf.put(name, Matrix.Translation((along, 0.0, 0.0)) @ turn)


def lit(kind, at, way, across):
    world(0.0015)
    if kind == "lantern":
        hand = at + across * 0.28 - Vector((0.0, 0.0, 0.3)) + way * 0.2
        lamp("SPOT", hand, hand + way, 420.0, (1.0, 0.72, 0.42), spot_size=math.radians(124.0), spot_blend=0.5, shadow_soft_size=0.02)
    elif kind == "bulb":
        lamp("POINT", (TILE, 0.0, 2.05), (TILE, 0.0, 0.0), 260.0, (1.0, 0.7, 0.4), shadow_soft_size=0.03)
    else:
        lamp("POINT", at - across * 0.5 + Vector((0.0, 0.0, 0.1)), at + way, 420.0, shadow_soft_size=0.3)


def draw_corner(spec, shelf, out, samples):
    for name, view in CORNER.items():
        cleared()
        build_corner(spec, shelf)
        at, to = Vector(view["at"]), Vector(view["to"])
        way = (to - at).normalized()
        lit(view["light"], at, way, way.cross(Vector((0.0, 0.0, 1.0))).normalized())
        seen(out / "corner" / f"{name}.png", at, to, (960, 540), 21.0, samples)


def main():
    args = arguments()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    shelf = Shelf(args.made, args.game)
    if "corner" in args.only:
        draw_corner(spec, shelf, args.out, args.samples)
    if "pieces" in args.only:
        draw_pieces(spec, shelf, args.out, args.samples)
    if "levels" in args.only:
        draw_levels(shelf, args.out, args.samples)


main()
