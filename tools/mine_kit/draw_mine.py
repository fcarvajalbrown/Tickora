import argparse
import json
import math
import re
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

TILE = 3.0
EYE = 1.7
FIELD_OF_VIEW = 80.0
REACH_TILES = 11
SMOOTHNESS = 0.25
PLAIN_SPECULAR = 0.5
RAILS = {"straight": "look_rail_a", "swerve": "look_rail_swerve", "curve": "look_rail_curve"}
WEAK_ROOF = "look_litter_weak"
LIGHTS = {"lit": ("bulbs", "open"), "glow": ("open",), "lamp": ("open",), "torch": ("shut", "spill"), "new": ("open",)}
SPILL = 45.0
SIDES = ((-1, 0), (0, 1), (1, 0), (0, -1))


def arguments():
    parser = argparse.ArgumentParser(description="Draw views of the mine as the kit's rule lays it, inside Blender, on the processor: every tile near the eye with its pieces at the level of detail its distance asks for, rails and lamps, by the light the view names. The walls of layers are mixed as the game mixes them. It judges shape, picture and variety, not the game's tone.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/kit.json"))
    parser.add_argument("--views", type=Path, default=Path("specs/mine/look/views.json"))
    parser.add_argument("--made", type=Path, nargs="+", required=True, help="folders with meshes, textures and materials")
    parser.add_argument("--game", type=Path, default=Path("assets/gen/mine"))
    parser.add_argument("--rails", type=Path, default=Path("crates/tickora-mine/src/look/gallery.rs"))
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--only", nargs="*", help="starts of the names of the views to draw")
    parser.add_argument("--more", type=Path, help="a file of further views, in the form of views.json")
    parser.add_argument("--samples", type=int, default=24)
    parser.add_argument("--threads", type=int, default=6)
    parser.add_argument("--size", type=int, nargs=2, default=(960, 540))
    parser.add_argument("--even", action="store_true", help="add an even light, to judge the pieces and not the dark")
    return parser.parse_args(sys.argv[sys.argv.index("--") + 1:])


def told(folders, name):
    for folder in folders:
        path = folder / "materials" / f"{name}.material.json"
        if path.exists():
            return folder, json.loads(path.read_text(encoding="utf-8"))
    return None, None


class Nodes:
    def __init__(self, tree):
        self.tree = tree

    def new(self, kind, **members):
        node = self.tree.nodes.new(kind)
        for member, value in members.items():
            setattr(node, member, value)
        return node

    def math(self, operation, first, second=None):
        node = self.new("ShaderNodeMath", operation=operation)
        for field, value in zip(node.inputs, (first, second)):
            if value is None:
                continue
            if isinstance(value, (int, float)):
                field.default_value = value
            else:
                self.tree.links.new(value, field)
        return node.outputs[0]

    def vector(self, operation, first, second=None):
        node = self.new("ShaderNodeVectorMath", operation=operation)
        for field, value in zip(node.inputs, (first, second)):
            if value is None:
                continue
            if isinstance(value, (tuple, list)):
                field.default_value = value
            else:
                self.tree.links.new(value, field)
        return node.outputs["Value" if operation in ("LENGTH", "DOT_PRODUCT") else "Vector"]

    def scaled(self, vector, by):
        node = self.new("ShaderNodeVectorMath", operation="SCALE")
        self.tree.links.new(vector, node.inputs[0])
        if isinstance(by, (int, float)):
            node.inputs["Scale"].default_value = by
        else:
            self.tree.links.new(by, node.inputs["Scale"])
        return node.outputs["Vector"]

    def picture(self, path, space, at=None):
        node = self.new("ShaderNodeTexImage")
        node.image = bpy.data.images.load(str(path.resolve()), check_existing=True)
        node.image.colorspace_settings.name = space
        if at is not None:
            self.tree.links.new(at, node.inputs["Vector"])
        return node.outputs["Color"]


def plain(name, folder, members, layer):
    material = bpy.data.materials.new(f"seen_{name}")
    material.use_nodes = True
    nodes = Nodes(material.node_tree)
    shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    link = material.node_tree.links.new
    color = nodes.picture(folder / members["color_picture"], "sRGB") if "color_picture" in members else nodes.new("ShaderNodeRGB").outputs[0]
    if "color_picture" not in members:
        color.default_value = (1.0, 1.0, 1.0, 1.0)
    if "color" in members:
        color = nodes.vector("MULTIPLY", color, (*members["color"], ))
    if layer is not None:
        paint = nodes.new("ShaderNodeVertexColor", layer_name=layer)
        color = nodes.vector("MULTIPLY", color, paint.outputs["Color"])
        link(nodes.math("MULTIPLY", paint.outputs["Alpha"], members.get("shine", PLAIN_SPECULAR)), shader.inputs["Specular IOR Level"])
    link(color, shader.inputs["Base Color"])
    shader.inputs["Roughness"].default_value = members.get("rough", 1.0)
    shader.inputs["Metallic"].default_value = members.get("metal", 0.0)
    if "surface_picture" in members:
        split = nodes.new("ShaderNodeSeparateColor")
        link(nodes.picture(folder / members["surface_picture"], "Non-Color"), split.inputs[0])
        link(nodes.math("MULTIPLY", split.outputs[1], members.get("rough", 1.0)), shader.inputs["Roughness"])
    if "bumps_picture" in members:
        bumps = nodes.new("ShaderNodeNormalMap")
        link(nodes.picture(folder / members["bumps_picture"], "Non-Color"), bumps.inputs["Color"])
        link(bumps.outputs["Normal"], shader.inputs["Normal"])
    return material


def layered(name, folders, members, layer):
    material = bpy.data.materials.new(f"seen_{name}")
    material.use_nodes = True
    nodes = Nodes(material.node_tree)
    shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    link = material.node_tree.links.new
    paint = nodes.new("ShaderNodeVertexColor", layer_name=layer)
    split = nodes.new("ShaderNodeSeparateColor")
    link(paint.outputs["Color"], split.inputs[0])
    raw = [nodes.math("ADD", split.outputs[at], 2.0 / 255.0) for at in range(3)]
    most = nodes.math("MAXIMUM", nodes.math("MAXIMUM", raw[0], raw[1]), raw[2])
    floor = nodes.math("MULTIPLY", most, 1.0 - members.get("smoothness", SMOOTHNESS))
    kept = [nodes.math("MAXIMUM", nodes.math("SUBTRACT", one, floor), 0.0) for one in raw]
    total = nodes.math("ADD", nodes.math("ADD", kept[0], kept[1]), kept[2])
    parts = [nodes.math("DIVIDE", one, total) for one in kept]
    place = nodes.new("ShaderNodeUVMap")
    color = rough = shine = normal = None
    for at, (layer_name, repeat) in enumerate(zip(members["layers"], members.get("repeats", (1.0, 1.0, 1.0)))):
        folder, one = told(folders, layer_name)
        if one is None:
            raise SystemExit(f"{name}: its layer {layer_name} has no material file")
        uv = nodes.scaled(place.outputs["UV"], repeat)
        tint = nodes.vector("MULTIPLY", nodes.picture(folder / one["color_picture"], "sRGB", uv), tuple(one.get("color", (1.0, 1.0, 1.0))))
        mine = nodes.scaled(tint, parts[at])
        color = mine if color is None else nodes.vector("ADD", color, mine)
        grain = nodes.new("ShaderNodeSeparateColor")
        link(nodes.picture(folder / one["surface_picture"], "Non-Color", uv), grain.inputs[0])
        own = nodes.math("MULTIPLY", nodes.math("MULTIPLY", grain.outputs[1], one.get("rough", 1.0)), parts[at])
        rough = own if rough is None else nodes.math("ADD", rough, own)
        gloss = nodes.math("MULTIPLY", parts[at], one.get("shine", PLAIN_SPECULAR))
        shine = gloss if shine is None else nodes.math("ADD", shine, gloss)
        bumps = nodes.new("ShaderNodeNormalMap")
        bumps.inputs["Strength"].default_value = one.get("bumps", 1.0)
        link(nodes.picture(folder / one["bumps_picture"], "Non-Color", uv), bumps.inputs["Color"])
        way = nodes.scaled(bumps.outputs["Normal"], parts[at])
        normal = way if normal is None else nodes.vector("ADD", normal, way)
    link(nodes.scaled(color, paint.outputs["Alpha"]), shader.inputs["Base Color"])
    link(rough, shader.inputs["Roughness"])
    link(shine, shader.inputs["Specular IOR Level"])
    link(nodes.vector("NORMALIZE", normal), shader.inputs["Normal"])
    return material


class Shelf:
    def __init__(self, made, game):
        self.made, self.game = made, game
        self.meshes, self.materials = {}, {}

    def material(self, name, layer):
        if (name, layer) not in self.materials:
            folder, members = told(self.made, name)
            if members is None:
                picture = self.game / "textures" / f"{name}.png"
                if picture.exists():
                    made = plain(name, self.game, {"color_picture": f"textures/{name}.png", "rough": 0.9}, layer)
                else:
                    made = bpy.data.materials.new(f"seen_{name}")
            elif members.get("drawn") == "layers":
                made = layered(name, self.made, members, layer)
            else:
                made = plain(name, folder, members, layer)
            self.materials[name, layer] = made
        return self.materials[name, layer]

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
                    for slot in item.material_slots:
                        slot.material = self.material(slot.material.name.split(".")[0], layers[0].name if len(layers) else None)
                    found.append((item.data, item.matrix_world.copy()))
                bpy.data.objects.remove(item)
            self.meshes[name] = found
        return self.meshes[name]

    def put(self, name, where):
        for data, at in self.parts(name):
            item = bpy.data.objects.new(name, data)
            item.matrix_world = where @ at
            bpy.context.scene.collection.objects.link(item)


def placed(x, y, z, yaw):
    return Matrix.Translation((x / 100.0, -y / 100.0, z / 100.0)) @ Matrix.Rotation(math.radians(-yaw), 4, "Z")


def centre(tile):
    return -tile[0] * TILE * 100.0, tile[1] * TILE * 100.0


def haulage(path):
    text = path.read_text(encoding="utf-8")
    body = text[text.index("const HAULAGE"):]
    body = body[body.index("= [") : body.index("];")]
    return [(int(row), int(column)) for row, column in re.findall(r"\((\d+),\s*(\d+)\)", body)]


def side_towards(tile, other):
    step = (other[0] - tile[0], other[1] - tile[1])
    return SIDES.index(step) * 90.0 if step in SIDES else None


def rail_on(way, index):
    tile = way[index]
    back = side_towards(tile, way[index - 1]) if index else None
    ahead = side_towards(tile, way[index + 1]) if index + 1 < len(way) else None
    if ahead is None:
        return None
    if back is None:
        return "swerve", ahead
    turn = (back - ahead) % 360.0
    if turn == 90.0:
        return "curve", (ahead - 90.0) % 360.0
    if turn == 270.0:
        return "curve", (back - 90.0) % 360.0
    return "straight", ahead


def level_of(table, away_cm):
    return next((ending for ending, most in zip(table["levels"], table["levels_cm"]) if away_cm <= most), table["levels"][-1])


def build(table, shelf, eye, way):
    for key, pieces in table["tiles"].items():
        tile = tuple(int(part) for part in key.split(","))
        x, y = centre(tile)
        away = math.hypot(x - eye[0], y - eye[1])
        if away > REACH_TILES * TILE * 100.0:
            continue
        ending = level_of(table, away)
        for name, dx, dy, z, yaw in pieces:
            shelf.put(name + ending, placed(x + dx, y + dy, z, yaw))
        if key in table["fallen"]:
            shelf.put(WEAK_ROOF + ending, placed(x, y, 0.0, table["fallen"][key][0][4]))
        if tile in way:
            found = rail_on(way, way.index(tile))
            if found:
                kind, yaw = found
                shelf.put(RAILS[kind] + ending, placed(x, y, 0.0, yaw))
        if key in table["lamps_cm"]:
            for name in ("gallery_lamp", "gallery_lamp_bulb"):
                shelf.put(name, placed(x, y, table["lamps_cm"][key], 0.0))


def lamp(kind, at, to, energy, color=(1.0, 1.0, 1.0), **members):
    data = bpy.data.lights.new(kind, kind)
    data.energy, data.color = energy, color
    for member, value in members.items():
        setattr(data, member, value)
    item = bpy.data.objects.new(kind, data)
    item.location = at
    item.rotation_euler = (Vector(to) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(item)


def world(value):
    scene = bpy.context.scene
    scene.world = scene.world or bpy.data.worlds.new("world")
    scene.world.use_nodes = True
    ground = next(node for node in scene.world.node_tree.nodes if node.type == "BACKGROUND")
    ground.inputs[0].default_value = (value, value, value, 1.0)


def lit(kinds, table, at, way, across, even):
    world(0.012 if even else 0.0015)
    hand = at + across * 0.28 - Vector((0.0, 0.0, 0.3)) + way * 0.2
    bulbs = []
    if "bulbs" in kinds:
        for key, high in table["lamps_cm"].items():
            x, y = centre(tuple(int(part) for part in key.split(",")))
            bulbs.append(Vector((x / 100.0, -y / 100.0, high / 100.0 - 0.3)))
    lit_by_bulbs = any((spot - at).length < 2.5 * TILE for spot in bulbs)
    if "open" in kinds:
        lamp("SPOT", hand, hand + way, 90.0 if lit_by_bulbs else 420.0, (1.0, 0.72, 0.42), spot_size=math.radians(124.0), spot_blend=0.5, shadow_soft_size=0.02)
    if "shut" in kinds:
        lamp("SPOT", hand, hand + way, 1500.0, (1.0, 0.73, 0.43), spot_size=math.radians(53.0), spot_blend=0.25, shadow_soft_size=0.02)
    if "spill" in kinds:
        lamp("POINT", hand, hand + way, SPILL, (1.0, 0.73, 0.43), shadow_soft_size=0.05)
    for spot in bulbs:
        if (spot - at).length < REACH_TILES * TILE:
            lamp("POINT", spot, spot - Vector((0.0, 0.0, 1.0)), 230.0, (1.0, 0.8, 0.52), shadow_soft_size=0.04)
    if even:
        lamp("POINT", at - across * 0.5 + Vector((0.0, 0.0, 0.1)), at + way, 300.0, shadow_soft_size=0.3)


def seen(path, at, way, size, samples, threads):
    scene = bpy.context.scene
    eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
    eye.location = at
    eye.data.sensor_fit, eye.data.angle, eye.data.clip_start = "HORIZONTAL", math.radians(FIELD_OF_VIEW), 0.02
    eye.rotation_euler = way.to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(eye)
    scene.camera = eye
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.render.threads_mode, scene.render.threads = "FIXED", threads
    scene.cycles.samples, scene.cycles.use_denoising = samples, True
    scene.cycles.max_bounces = 4
    scene.render.resolution_x, scene.render.resolution_y = size
    path.parent.mkdir(parents=True, exist_ok=True)
    scene.render.filepath = str(path.resolve())
    bpy.ops.render.render(write_still=True)


def cleared():
    for item in list(bpy.context.scene.collection.objects):
        bpy.data.objects.remove(item)


def main():
    args = arguments()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    table = json.loads(Path(spec["laid"]).read_text(encoding="utf-8"))
    views = json.loads(args.views.read_text(encoding="utf-8"))["views"]
    if args.more:
        views = views + json.loads(args.more.read_text(encoding="utf-8"))["views"]
    way_of_rails = haulage(args.rails)
    shelf = Shelf(args.made, args.game)
    for view in views:
        if args.only and not any(view["name"].startswith(start) for start in args.only):
            continue
        if f"{round(view['row'])},{round(view['column'])}" not in table["tiles"]:
            print(f"{view['name']}: above ground, which the kit does not lay", flush=True)
            continue
        cleared()
        x, y = -view["row"] * TILE * 100.0, view["column"] * TILE * 100.0
        build(table, shelf, (x, y), way_of_rails)
        yaw, pitch = math.radians(view["yaw"]), math.radians(view["pitch"])
        at = Vector((x / 100.0, -y / 100.0, EYE))
        way = Vector((math.cos(yaw) * math.cos(pitch), -math.sin(yaw) * math.cos(pitch), math.sin(pitch)))
        lit(LIGHTS[view["light"]], table, at, way, way.cross(Vector((0.0, 0.0, 1.0))).normalized(), args.even)
        seen(args.out / f"{view['name']}.png", at, way, args.size, args.samples, args.threads)
        print(f"{view['name']}: drawn", flush=True)


main()
