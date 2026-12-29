import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "tools" / "hand"))

from holds import LANTERN_TURNS

GEN = ROOT / "assets" / "gen"
CAN_REST, CAN_LEANS, CAN_TURNS = Vector((0.57, -0.19, -0.19)), 24.0, 22.0
CAN_POURS_AT, CAN_POURS, CAN_LEANS_POURED = CAN_REST + Vector((0.09, -0.004, 0.203)), -58.0, 36.0
LAMP_REST = Vector((0.44, 0.215, -0.12))
LAMP_FIST = LAMP_REST + Vector((0.25, 0.0, 0.154))
LANTERN_MIDDLE = Vector((0.25, 0.0, 0.0))
LIGHT_FOR_THE_HAND = LAMP_REST + Vector((0.12, -0.19, 0.255))
SHUTTER_OPEN = Vector((0.0, 0.0, -0.09))
CAN_HANDLE = Vector((-0.016, -0.003, 0.442))
CAN_TURN, CAN_SCALE = 100.0, 0.8
CRANK_AXLE = Vector((1.47, 1.22, 0.94))
FLYWHEEL, GAUGE, STATUS_LAMP = Vector((0.70, 0.36, 0.52)), Vector((-0.36, 0.30, 0.98)), Vector((-0.58, 0.30, 0.98))
NEEDLE_LEANS = 25.0
NEAR_PLANE = 0.1 / 0.34
EYE_ANGLE = 80.0

SCENES = {
    "hand": (
        ("eye", (0.0, 0.0, 0.0), (1.0, 0.0, 0.0), EYE_ANGLE),
        ("held", (0.0, 0.0, 0.0), CAN_REST, 30.0),
        ("beside", CAN_REST + Vector((-0.1, 0.4, 0.15)), CAN_REST, 40.0),
        ("fingers", CAN_REST + Vector((0.38, 0.12, 0.08)), CAN_REST, 40.0),
        ("above", CAN_REST + Vector((-0.05, -0.02, 0.45)), CAN_REST, 40.0),
        ("thumb", CAN_REST + Vector((-0.12, 0.32, 0.3)), CAN_REST, 32.0),
    ),
    "pour": (
        ("eye", (0.0, 0.0, 0.0), (1.0, 0.0, 0.0), EYE_ANGLE),
        ("held", (0.0, 0.0, 0.0), CAN_POURS_AT, 30.0),
        ("near", CAN_POURS_AT + Vector((-0.3, 0.3, 0.1)), CAN_POURS_AT, 45.0),
    ),
    "lamp": (
        ("eye", (0.0, 0.0, 0.0), (1.0, 0.0, 0.0), EYE_ANGLE),
        ("held", (0.0, 0.0, 0.0), LAMP_FIST - Vector((0.0, -0.03, 0.04)), 24.0),
        ("near", LAMP_FIST + Vector((-0.24, -0.2, 0.08)), LAMP_FIST, 40.0),
        ("thumb", LAMP_FIST + Vector((-0.03, -0.36, 0.0)), LAMP_FIST, 32.0),
        ("fingers", LAMP_FIST + Vector((0.34, -0.12, 0.02)), LAMP_FIST, 32.0),
        ("above", LAMP_FIST + Vector((-0.12, 0.0, 0.34)), LAMP_FIST, 32.0),
        ("sleeve", (0.3, 0.02, 0.1), (0.4, 0.28, -0.05), 50.0),
        ("tin", (0.1, 0.1, 0.0), (0.69, 0.215, -0.22), 24.0),
    ),
    "can": (
        ("cap", (0.42, 0.3, 0.72), (0.13, 0.036, 0.42), 24.0),
        ("above", (0.1, 0.04, 0.95), (0.13, 0.036, 0.42), 20.0),
        ("whole", (0.75, 0.75, 1.0), (0.0, 0.0, 0.22), 36.0),
    ),
    "wagon": (
        ("open_side", (-1.9, 1.9, 1.6), (0.0, 0.0, 0.4), 60.0),
        ("head", (1.6, 1.3, 1.2), (0.4, 0.3, 0.4), 60.0),
        ("corner", (0.9, 1.3, 0.7), (0.4, 0.35, 0.3), 45.0),
        ("wheel_and_coal", (-1.7, 1.0, 0.8), (-1.0, 0.4, 0.1), 50.0),
        ("coal", (-1.5, -0.9, 0.7), (-0.85, -0.1, 0.12), 45.0),
        ("above", (-0.1, 0.0, 3.6), (-0.1, 0.01, 0.0), 55.0),
    ),
    "cage": (
        ("front", (3.6, 0.5, 1.7), (0.0, 0.0, 1.2), 75.0),
        ("bell", (1.9, 0.7, 1.75), (1.45, 1.2, 1.75), 60.0),
        ("post", (2.0, -0.6, 1.75), (1.2, -1.31, 1.5), 60.0),
        ("inside", (0.3, 0.2, 1.7), (-1.0, 1.31, 1.9), 75.0),
    ),
    "gate": (
        ("shut", (3.3, -0.4, 1.7), (1.3, 0.0, 0.9), 60.0),
        ("close", (2.0, 0.3, 1.45), (1.34, 0.7, 1.0), 50.0),
    ),
    "crank": (
        ("front", (2.25, 0.75, 1.35), (1.42, 1.22, 0.98), 42.0),
        ("close", (1.85, 0.95, 1.15), (1.42, 1.22, 0.95), 42.0),
        ("whole_post", (3.0, 0.4, 1.6), (1.4, 1.22, 1.3), 60.0),
    ),
    "engine": (
        ("eye", (0.35, 2.0, 1.6), (0.0, 0.0, 0.75), 62.0),
        ("whole", (-1.5, 2.3, 1.7), (0.0, 0.0, 0.75), 55.0),
        ("gauge", (-0.42, 1.05, 1.12), (-0.45, 0.28, 0.98), 42.0),
        ("filler", (-0.2, 0.75, 1.65), (-0.55, -0.13, 1.25), 38.0),
        ("wheel", (1.15, 1.35, 0.95), (0.62, 0.3, 0.52), 48.0),
        ("cylinder", (0.75, 1.15, 1.25), (0.22, 0.0, 0.72), 45.0),
        ("dynamo", (-0.95, 1.35, 0.8), (-0.55, 0.1, 0.3), 50.0),
        ("above", (0.0, 0.3, 3.2), (0.0, 0.0, 0.5), 48.0),
    ),
    "logs": (
        ("eye", (1.5, 0.6, 1.6), (0.2, -0.3, 0.6), 65.0),
        ("ends", (0.95, -1.0, 1.1), (0.2, -0.75, 0.75), 55.0),
    ),
    "far": (
        ("wagon", (-2.9, 2.9, 1.7), (0.0, 0.0, 0.4), 45.0),
        ("lift", (5.2, 0.6, 1.7), (0.0, 0.0, 1.2), 55.0),
        ("engine", (0.6, 4.4, 1.7), (0.0, 0.0, 0.7), 40.0),
        ("engine_farther", (1.0, 9.0, 1.7), (0.0, 0.0, 0.7), 20.0),
        ("logs", (4.4, 0.6, 1.7), (0.2, 0.0, 0.6), 45.0),
    ),
}


def picture(nodes, path, plain):
    node = nodes.new("ShaderNodeTexImage")
    node.image = bpy.data.images.load(str(path), check_existing=True)
    if not plain:
        node.image.colorspace_settings.name = "Non-Color"
    return node.outputs[0]


def dressed(name):
    material = bpy.data.materials.new(f"drawn_{name}")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    surface = nodes["Principled BSDF"]
    for folder in (GEN / "near", GEN / "hand"):
        if not (folder / "textures" / f"{name}.jpg").exists():
            continue
        links.new(picture(nodes, folder / "textures" / f"{name}.jpg", True), surface.inputs["Base Color"])
        split = nodes.new("ShaderNodeSeparateColor")
        links.new(picture(nodes, folder / "textures" / f"{name}_surface.jpg", False), split.inputs[0])
        links.new(split.outputs[1], surface.inputs["Roughness"])
        links.new(split.outputs[2], surface.inputs["Metallic"])
        bump = nodes.new("ShaderNodeNormalMap")
        links.new(picture(nodes, folder / "normals" / f"{name}.jpg", False), bump.inputs["Color"])
        links.new(bump.outputs[0], surface.inputs["Normal"])
        return material
    surface.inputs["Roughness"].default_value = 0.8
    path = GEN / "mine" / "textures" / f"{'coal' if name == 'culm' else name}.png"
    if path.exists():
        links.new(picture(nodes, path, True), surface.inputs["Base Color"])
    else:
        print("no picture for", name)
        surface.inputs["Base Color"].default_value = (0.02, 0.02, 0.02, 1.0)
    return material


def load(path, materials):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=str(path))
    items = [item for item in bpy.data.objects if item not in before and item.type == "MESH"]
    for item in items:
        for slot in item.material_slots:
            name = slot.material.name.split(".")[0]
            if name not in materials:
                materials[name] = dressed(name)
            slot.material = materials[name]
    return items


def moved(items, matrix):
    bpy.context.view_layer.update()
    for item in items:
        item.matrix_world = matrix @ item.matrix_world


def ground():
    bpy.ops.mesh.primitive_plane_add(size=12.0)
    material = bpy.data.materials.new("ground")
    material.use_nodes = True
    material.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.05, 0.04, 0.032, 1.0)
    material.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.95
    bpy.context.active_object.data.materials.append(material)


def generator(near, materials, end, wheel_end):
    body = load(near / f"near_generator{end}.glb", materials)
    wheel = load(near / f"near_generator_wheel{wheel_end}.glb", materials)
    needle = load(near / "near_generator_needle.glb", materials)
    lamp = load(GEN / "mine" / "meshes" / "generator_led.glb", materials)
    moved(wheel, Matrix.Translation(FLYWHEEL))
    moved(needle, Matrix.Translation(GAUGE) @ Matrix.Rotation(math.radians(-NEEDLE_LEANS), 4, "Y"))
    moved(lamp, Matrix.Translation(STATUS_LAMP))
    return [*body, *wheel, *needle, *lamp]


def staged(scene, near, hand):
    materials = {}
    thing = lambda name: load(near / f"{name}.glb", materials)
    if scene == "lamp":
        turned = Matrix.Translation(LANTERN_MIDDLE) @ Matrix.Rotation(math.radians(LANTERN_TURNS), 4, "Z") @ Matrix.Translation(-LANTERN_MIDDLE)
        moved(load(hand / "hand_lamp.glb", materials), Matrix.Translation(LAMP_REST))
        moved(load(hand / "hand_lantern.glb", materials), Matrix.Translation(LAMP_REST) @ turned)
        moved(load(hand / "hand_lamp_shutter.glb", materials), Matrix.Translation(LAMP_REST + SHUTTER_OPEN))
        return
    if scene in ("hand", "pour"):
        fist = Matrix.Translation(CAN_REST) @ Matrix.Rotation(math.radians(CAN_TURNS), 4, "Z") @ Matrix.Rotation(math.radians(-CAN_LEANS), 4, "Y")
        if scene == "pour":
            fist = Matrix.Translation(CAN_POURS_AT) @ Matrix.Rotation(math.radians(CAN_POURS), 4, "X") @ Matrix.Rotation(math.radians(-CAN_LEANS_POURED), 4, "Y")
        moved(load(hand / "hand_carry.glb", materials), fist)
        held = fist @ Matrix.Rotation(math.radians(CAN_TURN), 4, "Z") @ Matrix.Scale(CAN_SCALE, 4) @ Matrix.Translation(-CAN_HANDLE)
        moved(thing("near_can"), held)
        return
    ground()
    handle = lambda: moved(thing("near_crank_handle"), Matrix.Translation(CRANK_AXLE))
    if scene == "can":
        thing("near_can")
    elif scene == "wagon":
        thing("near_wagon_wreck")
    elif scene == "cage":
        thing("near_cage"), thing("near_landing"), thing("near_crank"), handle()
    elif scene == "gate":
        thing("near_gate"), thing("near_landing"), thing("near_crank"), handle()
    elif scene == "crank":
        thing("near_landing"), thing("near_crank"), handle()
    elif scene == "engine":
        generator(near, materials, "", "")
    elif scene == "logs":
        thing("near_logs")


def drawn(scene, views, args, prepare=None):
    show = bpy.context.scene
    show.render.engine = "CYCLES"
    show.cycles.device = "CPU"
    show.cycles.samples = args.samples
    show.cycles.use_denoising = True
    show.view_settings.view_transform = "Standard"
    show.render.resolution_x, show.render.resolution_y = args.width, args.width * 9 // 16
    world = bpy.data.worlds.new("dark")
    show.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.7
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    lamp = bpy.data.objects.new("lamp", bpy.data.lights.new("lamp", "POINT"))
    lamp.data.color, lamp.data.shadow_soft_size = (1.0, 0.78, 0.55), 0.04
    for item in (camera, lamp):
        show.collection.objects.link(item)
    show.camera = camera
    for name, eye, at, angle in views:
        if prepare:
            prepare(name)
        eye, at = Vector(eye), Vector(at)
        looking = at - eye
        camera.data.clip_start = NEAR_PLANE if angle == EYE_ANGLE else 0.01
        camera.data.angle = math.radians(angle)
        camera.location = eye
        camera.rotation_euler = looking.to_track_quat("-Z", "Y").to_euler()
        if scene in ("hand", "pour", "lamp"):
            lamp.location, lamp.data.energy = LIGHT_FOR_THE_HAND, 16.0
        else:
            left = Vector((0.0, 0.0, 1.0)).cross(looking).normalized()
            lamp.location = eye + left * 0.35 - Vector((0.0, 0.0, 0.1))
            lamp.data.energy = 60.0 * looking.length_squared
        show.render.filepath = str(Path(args.out) / f"{scene}_{name}.png")
        bpy.ops.render.render(write_still=True)
        print("drawn", scene, name, flush=True)


def main():
    parser = argparse.ArgumentParser(description="Draw the things nearest the eye as they were made: the can in the fist from the player's own eye with the game's near plane, the wagon, the cage, the gate, the crank box, the generator, the stacked timbers, and the coarser meshes from afar.")
    parser.add_argument("scenes", nargs="*")
    parser.add_argument("--out", required=True)
    parser.add_argument("--near", type=Path, default=GEN / "near" / "meshes")
    parser.add_argument("--hand", type=Path, default=GEN / "hand" / "meshes")
    parser.add_argument("--views", nargs="*")
    parser.add_argument("--samples", type=int, default=40)
    parser.add_argument("--width", type=int, default=960)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    Path(args.out).mkdir(parents=True, exist_ok=True)
    for scene in args.scenes or SCENES:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        prepare = None
        if scene == "far":
            ground()
            materials = {}
            shown = {"wagon": load(args.near / "near_wagon_wreck_far.glb", materials), "lift": [item for name in ("cage", "landing", "crank") for item in load(args.near / f"near_{name}_far.glb", materials)], "engine": generator(args.near, materials, "_far", "_far"), "engine_farther": generator(args.near, materials, "_farther", "_far"), "logs": load(args.near / "near_logs_far.glb", materials)}

            def prepare(name):
                for group, items in shown.items():
                    for item in items:
                        item.hide_render = group != name
        else:
            staged(scene, args.near, args.hand)
        drawn(scene, [view for view in SCENES[scene] if args.views is None or view[0] in args.views], args, prepare)


if __name__ == "__main__":
    main()
