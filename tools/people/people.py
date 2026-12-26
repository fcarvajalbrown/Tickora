import argparse
import json
import math
import random
import sys
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "miner"))
sys.path.insert(0, str(HERE))

import dress
from flat import flattened, read_base
from miner import KEPT_GROUPS, activate, palm_signs, pose, still
from poses import POSES, NECK, SPINE, arm, bend, leg

PLUS = ("incr", "up", "out", "forward", "convex")
MINUS = ("decr", "down", "in", "backward", "concave")
BODY_TRIANGLES = {"near": 9000, "mid": 3000, "far": 900}
FAR_HEAD = {"mid": 2200, "far": 500}
EYE_RINGS, EYE_SPOKES = 10, 18
HAIR_TRIANGLES = 2300
BODY_SKIN = np.array((0.27, 0.18, 0.125))
EYE_REACH = math.radians(100)
IRIS = math.radians(24.5)
CALM_NORMALS = 0.08
TUFTS = 260
HAIR_UNDER_TUFTS = 1500
CAP = {**dress.STYLES["cap"], "lift": 0.009, "full": 0.02, "front": 0.022, "slope": 0.2, "brow": 0.07, "peak": 0.046, "droop": 0.5}
CAP_RINGS, CAP_BRIMS = 9, 4
CORNEA = 0.055
AO_SIZE = 1024


def read_person(path):
    person = json.loads(Path(path).read_text(encoding="utf-8"))
    if person.get("format") != "tickora-person" or person.get("version") != 0:
        raise SystemExit(f"{path} is not a tickora-person of version 0")
    person["name"] = Path(path).name.split(".")[0]
    return person


def slider_files(folder, name, value):
    group, _, slider = name.partition("/")
    place = folder / group
    exact = place / f"{slider}.target.gz"
    if exact.exists():
        return [(exact, value)]
    for lead in ([""], ["l-", "r-"]):
        for end in PLUS if value >= 0 else MINUS:
            files = [place / f"{side}{slider}-{end}.target.gz" for side in lead]
            if all(file.exists() for file in files):
                return [(file, abs(value)) for file in files]
        files = [place / f"{side}{slider}.target.gz" for side in lead]
        if all(file.exists() for file in files):
            return [(file, value) for file in files]
    raise SystemExit(f"no slider {name} for {value}")


def human(person, look):
    from bl_ext.user_default.mpfb.services.humanservice import HumanService
    from bl_ext.user_default.mpfb.services.locationservice import LocationService
    from bl_ext.user_default.mpfb.services.targetservice import TargetService

    for item in list(bpy.data.objects):
        bpy.data.objects.remove(item)
    macro = TargetService.get_default_macro_info_dict()
    macro.update({
        "gender": person["sex"], "age": person["age"], "muscle": person["muscle"],
        "weight": person["weight"], "height": person["height"], "proportions": person["proportions"],
    })
    macro["race"] = dict(person["ancestry"])
    body = HumanService.create_human(scale=0.1, macro_detail_dict=macro)
    folder = Path(LocationService.get_mpfb_data("targets"))
    wanted = [found for name, value in person["face"].items() for found in slider_files(folder, name, value)]
    for name, value in person["looks"][look].items():
        for race, share in person["ancestry"].items():
            wanted.append((folder / "expression" / "units" / race / f"{name}.target.gz", value * share))
    for index, (file, value) in enumerate(wanted):
        if not file.exists():
            raise SystemExit(f"no slider file {file}")
        key = TargetService.load_target(body, str(file), weight=value, name=f"face_{index}")
        key.slider_max = 3.0
        key.value = value
    rig = HumanService.add_builtin_rig(body, "default", import_weights=True)
    keep = body.vertex_groups.new(name="kept")
    for name in KEPT_GROUPS:
        index = body.vertex_groups[name].index
        keep.add([v.index for v in body.data.vertices if any(g.group == index for g in v.groups)], 1.0, "REPLACE")
    body.modifiers["Hide helpers"].vertex_group = "kept"
    return body, rig


def stance(person):
    held = person["stance"]
    tilt, turn, bow = held["tilt"], held["turn"], held["bow"]
    steps = (
        [("root", "Y", tilt * 0.6)]
        + bend(SPINE, (1.0 + bow * 0.4, 2.0 + bow * 0.5, 3.0 + bow * 0.5, 3.0 + bow * 0.4, 2.0))
        + bend(NECK, (bow * 0.5, 0.0, -bow * 0.3))
        + [("neck01", "Z", turn * 0.4), ("head", "Z", turn), ("head", "Y", tilt), ("head", "X", -9.0 - bow * 1.6)]
        + [("clavicle.L", "Y", 5.0 + tilt), ("clavicle.R", "Y", -5.0 + tilt)]
        + arm("L", (0.2, -0.05, -1.0), (0.02, -0.3, -0.95))
        + arm("R", (-0.19, 0.02, -1.0), (-0.05, -0.22, -1.0))
        + leg("R", (-0.05, -0.02, -1.0), (-0.02, 0.05, -1.0), splay=-10.0)
        + leg("L", (0.1, -0.1, -1.0), (0.07, 0.08, -1.0), splay=14.0)
    )
    POSES[person["name"]] = {"curl": {"L": 24.0, "R": 32.0}, "steps": steps}


def wash_colours(person):
    clothes = person["clothes"]
    dress.COLOURS[dress.SHIRT] = tuple(clothes["shirt"])
    dress.COLOURS[dress.TROUSERS] = tuple(clothes["trousers"])
    dress.COLOURS[dress.SASH] = tuple(clothes["sash"])
    dress.COLOURS[dress.NECK] = tuple(clothes["neck"])
    dress.COLOURS[dress.SKIN] = tuple(np.array(person["skin"]["tint"]) * BODY_SKIN)


def points_of(item):
    values = np.empty(len(item.data.vertices) * 3)
    item.data.vertices.foreach_get("co", values)
    return values.reshape(-1, 3)


def hung(body, rig, name, group, keep, offset, held, bending, levels=1):
    rest = dress.whole(body)
    points = points_of(rest)
    mask = dress.group_mask(rest, group) & keep(points)
    made = dress.cut(rest, name, mask, np.full(len(points), offset) if np.isscalar(offset) else offset(points))
    bpy.data.objects.remove(rest)
    dress.finer(made, levels)
    dress.pin(made, held(points_of(made)))
    dress.cloth(made, rig, bending)
    return made


def womans(body, rig, made):
    bones = rig.data.bones
    neck = bones["neck01"].head_local.z
    waist = bones["spine05"].head_local.z + 0.07
    bpy.data.objects.remove(made.pop("trousers"))
    skirt = lambda p: (p[:, 2] < waist + 0.05)
    made["trousers"] = hung(body, rig, "trousers", "helper-skirt", skirt, 0.012, lambda p: dress.smooth(waist - 0.05, waist - 0.02, p[:, 2]), 0.6)
    cape = lambda p: (p[:, 2] > neck - 0.33) & (p[:, 2] < neck + 0.015) & (np.abs(p[:, 0]) < 0.3)
    away = lambda p: 0.018 + 0.03 * dress.smooth(0.02, 0.3, neck - p[:, 2])
    made["shawl"] = hung(body, rig, "shawl", "helper-tights", cape, away, lambda p: dress.smooth(neck - 0.05, neck - 0.01, p[:, 2]), 0.5)
    return made


def body_step(person, args):
    look = next(iter(person["looks"]))
    body, rig = human(person, look)
    name = person["name"]
    signs = palm_signs(rig)
    wash_colours(person)
    made, hats = dress.garments(body, rig)
    lower(made["scarf"])
    for style in hats.values():
        for item in style:
            bpy.data.objects.remove(item)
    if "skirt" in person["wears"]:
        womans(body, rig, made)
    body.modifiers.new("collision", "COLLISION")
    body.collision.thickness_outer = 0.004
    body.collision.cloth_friction = 25.0
    dress.record(rig, name, signs)
    dress.settle()

    neck_rest = rig.data.bones["neck01"].head_local.z
    rest = dress.whole(body)
    kept = dress.group_mask(rest, "kept")
    bpy.data.objects.remove(rest)
    rig.data.pose_position = "REST"
    rest = dress.whole(body)
    places = points_of(rest)[kept]
    behind = dress.smooth(0.0, 0.03, places[:, 1] - rig.data.bones["neck01"].head_local.y)
    limit = neck_rest - 0.012 + 0.062 * behind
    bpy.data.objects.remove(rest)
    rig.data.pose_position = "POSE"
    skin = still(body, "skin_still")
    headless(skin, places[:, 2] > limit)
    skin = dress.filled(skin)
    parts = {"skin": skin}
    for part in ("shirt", "trousers", "shawl"):
        if part in made:
            parts[part] = dress.filled(made[part])
            calm = parts[part].modifiers.new("calm", "SMOOTH")
            calm.factor, calm.iterations = 0.5, 2
            activate(parts[part])
            bpy.ops.object.modifier_apply(modifier="calm")
    for part in ("sash", "shoes", "scarf"):
        parts[part] = still(made[part], f"{part}_still")
    for item in [body, *made.values()]:
        item.hide_render = True
    drop = min(points_of(parts[part])[:, 2].min() for part in ("skin", "shoes"))
    lift = Vector((0.0, 0.0, -drop))
    for item in parts.values():
        item.data.transform(Matrix.Translation(lift))
    bones = rig.pose.bones
    place = lambda bone: np.array(bones[bone].head + lift)
    chest = dress.rest_to_pose(rig, "spine02").to_3x3()
    ahead = np.array((chest @ Vector((0.0, -1.0, 0.0))).normalized())
    marks = {
        "hand_l": place("finger3-1.L"), "hand_r": place("finger3-1.R"),
        "face": np.array((bones["head"].tail + bones["head"].head) / 2 + lift),
        "floor": 0.0, "ahead": ahead,
        "belly": place("spine04") + ahead * 0.1, "chest": place("spine02") + ahead * 0.09,
        "eye_l": place("eye.L"), "eye_r": place("eye.R"),
    }
    for side in ("l", "r"):
        for mark, bone in (("elbow", "lowerarm01"), ("wrist", "wrist"), ("knee", "lowerleg01"), ("hip", "upperleg01"), ("shoulder", "upperarm01")):
            marks[f"{mark}_{side}"] = place(f"{bone}.{side.upper()}")
    sources = [
        (dress.SKIN, dress.tree_of(skin), 0.0015), (dress.SHIRT, dress.tree_of(parts["shirt"]), 0.0),
        (dress.TROUSERS, dress.tree_of(parts["trousers"]), 0.0), (dress.SASH, dress.tree_of(parts["sash"]), 0.001),
        (dress.SHOE, dress.tree_of(parts["shoes"]), 0.001), (dress.NECK, dress.tree_of(parts["scarf"]), 0.001),
    ]
    if "shawl" in parts:
        sources.append((dress.NECK, dress.tree_of(parts["shawl"]), 0.004))
    high = dress.remeshed(dress.joined(tuple(parts.values()), "high"), dress.VOXEL)
    high_points = points_of(high)
    normals = np.array([vertex.normal for vertex in high.data.vertices])
    kind = dress.kinds(high_points, sources, sources[0][1], [False] * len(skin.data.loop_triangles))
    dress.set_colours(high, *dress.paint(high_points, normals, kind, marks, seed=person_seed(name)))
    low = dress.duplicate(high, "low")
    dress.fewer(low, BODY_TRIANGLES["near"])
    dress.tidy(low)
    dress.unwrap(low, 0.0, 1.0)
    for item in parts.values():
        item.hide_render = True
    folder = Path(args.out)
    dress.bake([(high, low)], args.textures, args.size, folder, f"{name}_body")
    export([(low, "body")], folder / f"{name}_body.glb")
    counts = {"near": triangles_of(low)}
    for label in ("mid", "far"):
        coarse = dress.duplicate(low, label)
        dress.fewer(coarse, BODY_TRIANGLES[label])
        dress.tidy(coarse)
        counts[label] = triangles_of(coarse)
        export([(coarse, "body")], folder / f"{name}_body_{label}.glb")
    facts = {"drop": float(drop), "triangles": counts}
    (folder / f"{name}_body.json").write_text(json.dumps(facts, indent=1) + "\n", encoding="utf-8")
    print(name, "body", facts)


def lower(scarf):
    points = points_of(scarf)
    middle = points[:, 2].mean()
    points[:, 2] = middle + (points[:, 2] - middle) * 0.6 - 0.036
    scarf.data.vertices.foreach_set("co", points.ravel())
    scarf.data.update()


def person_seed(name):
    return sum(ord(letter) * (index + 1) for index, letter in enumerate(name)) % 97


def headless(item, away):
    import bmesh

    if len(away) != len(item.data.vertices):
        raise SystemExit(f"{len(away)} heights for {len(item.data.vertices)} points")
    work = bmesh.new()
    work.from_mesh(item.data)
    work.verts.ensure_lookup_table()
    bmesh.ops.delete(work, geom=[vertex for vertex in work.verts if away[vertex.index]], context="VERTS")
    work.to_mesh(item.data)
    work.free()


def triangles_of(item):
    return sum(len(polygon.vertices) - 2 for polygon in item.data.polygons)


def named(item, name):
    layers = item.data.uv_layers
    for extra in [layer.name for layer in layers if layer != layers.active]:
        layers.remove(layers[extra])
    layers.active.name = "UVMap"
    item.data.materials.clear()
    item.data.materials.append(bpy.data.materials.get(name) or bpy.data.materials.new(name))
    item.data.polygons.foreach_set("material_index", np.zeros(len(item.data.polygons), np.int32))


def export(items, path):
    for item, name in items:
        named(item, name)
    dress.export([item for item, _ in items], path)


def mesh_item(name, points, faces, uvs):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([tuple(map(float, point)) for point in points], [], [tuple(map(int, face)) for face in faces])
    layer = mesh.uv_layers.new(name="UVMap")
    layer.data.foreach_set("uv", np.asarray(uvs, np.float32).ravel())
    mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
    mesh.update()
    made = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(made)
    return made


def ball(points):
    ones = np.column_stack([2 * points, np.ones(len(points))])
    found, *_ = np.linalg.lstsq(ones, (points**2).sum(axis=1), rcond=None)
    centre = found[:3]
    return centre, math.sqrt(found[3] + centre @ centre)


def eyeball(name, centre, radius, turned):
    points, uvs_at = [], []
    for ring in range(EYE_RINGS + 1):
        angle = EYE_REACH * (ring / EYE_RINGS) ** 1.15
        out = radius * (0.985 + CORNEA * (1 - dress.smooth(IRIS * 0.55, IRIS * 1.15, angle)))
        for spoke in range(EYE_SPOKES):
            around = math.tau * spoke / EYE_SPOKES
            way = Vector((math.sin(angle) * math.cos(around), -math.cos(angle), math.sin(angle) * math.sin(around)))
            points.append(np.array(turned @ way) * out + centre)
            reach = angle / EYE_REACH * 0.5
            uvs_at.append((0.5 + reach * math.cos(around), 0.5 + reach * math.sin(around)))
    faces = []
    for ring in range(EYE_RINGS):
        for spoke in range(EYE_SPOKES):
            a, b = ring * EYE_SPOKES + spoke, ring * EYE_SPOKES + (spoke + 1) % EYE_SPOKES
            c, d = b + EYE_SPOKES, a + EYE_SPOKES
            faces += [(a, b, c), (a, c, d)] if ring else [(0, c, d)]
    faces = [face[::-1] for face in faces]
    made = mesh_item(name, points, faces, [uvs_at[index] for face in faces for index in face])
    ahead = np.array(turned @ Vector((0.0, -1.0, 0.0)))
    normals = np.array([np.array(point) - centre for point in points])
    normals /= np.linalg.norm(normals, axis=1, keepdims=True)
    share = CALM_NORMALS * np.clip(normals @ ahead, 0, 1)[:, None]
    normals = normals * (1 - share) + ahead * share
    made.data.normals_split_custom_set_from_vertices([tuple(normal / np.linalg.norm(normal)) for normal in normals])
    return made


def hood(tree, centre, segments=48, rings=16):
    turns = np.linspace(0, math.tau, segments, endpoint=False)
    front = np.radians(np.interp(np.degrees(np.minimum(turns, math.tau - turns)), (0, 45, 90, 130, 180), (66, 74, 86, 80, 62)))
    reach = np.zeros((rings + 1, segments))
    ways = np.zeros((rings + 1, segments, 3))
    for ring in range(rings + 1):
        for index, turn in enumerate(turns):
            tilt = front[index] + (math.pi - front[index]) * ring / rings
            way = Vector((math.sin(turn) * math.sin(tilt), -math.cos(tilt), math.cos(turn) * math.sin(tilt)))
            ways[ring, index] = way
            _, _, _, apart = tree.ray_cast(centre + way * 0.3, -way, 0.3)
            reach[ring, index] = min(0.3 - apart, 0.15) if apart is not None else 0.1
    snug = reach[:1].copy()
    bare = reach.copy()
    for _ in range(2):
        reach = np.maximum(reach, 0.25 * (np.roll(reach, 1, 1) + np.roll(reach, -1, 1) + np.vstack([reach[:1], reach[:-1]]) + np.vstack([reach[1:], reach[-1:]])))
    for _ in range(3):
        reach = 0.4 * reach + 0.15 * (np.roll(reach, 1, 1) + np.roll(reach, -1, 1) + np.vstack([reach[:1], reach[:-1]]) + np.vstack([reach[1:], reach[-1:]]))
    back = np.linspace(0, 1, rings + 1)[:, None]
    for _ in range(4):
        snug = 0.5 * snug + 0.25 * (np.roll(snug, 1, 1) + np.roll(snug, -1, 1))
    hug = 1 - dress.smooth(0.0, 0.16, back)
    reach = reach * (1 - hug) + np.minimum(reach, snug + 0.002) * hug
    fold = np.sin(turns * 11 + 5 * back + 1.3 * np.sin(turns * 3)) + 0.6 * np.sin(turns * 19 - 9 * back)
    reach = reach + 0.0035 + 0.0065 * dress.smooth(0.0, 0.25, back) + 0.0032 * fold * np.clip(0.35 + 1.4 * back, 0, 1) * (1 - back) ** 0.4
    bare = np.maximum.reduce([bare, np.roll(bare, 1, 1), np.roll(bare, -1, 1)])
    for _ in range(3):
        bare = 0.5 * bare + 0.25 * (np.roll(bare, 1, 1) + np.roll(bare, -1, 1))
    reach = np.maximum(reach, bare + 0.0075)
    points = np.array(centre) + ways * reach[..., None]
    faces, flats = [], []
    at = lambda ring, spoke: ring * segments + spoke % segments
    for ring in range(rings):
        for spoke in range(segments):
            faces.append((at(ring, spoke), at(ring, spoke + 1), at(ring + 1, spoke + 1), at(ring + 1, spoke)))
            flats += [(spoke / 8, ring / 7), ((spoke + 1) / 8, ring / 7), ((spoke + 1) / 8, (ring + 1) / 7), (spoke / 8, (ring + 1) / 7)]
    made = mesh_item("hood", points.reshape(-1, 3), faces, flats)
    solid = made.modifiers.new("solid", "SOLIDIFY")
    solid.thickness, solid.offset = 0.006, -1.0
    activate(made)
    bpy.ops.object.modifier_apply(modifier="solid")
    return made


def blades(rest, posed, faces, centre, person, turned):
    rng = random.Random(person_seed(person["name"]))
    style = person["moustache"]
    corner = centre["corner"]
    middles = rest[faces].mean(axis=1)
    lip = centre["lip"]
    wide = abs(corner[0] - lip[0]) * 1.12
    inside = (np.abs(middles[:, 0] - lip[0]) < wide) & (middles[:, 2] > lip[2] + 0.001) & (middles[:, 2] < centre["nose"][2] - 0.004) & (middles[:, 1] < lip[1] + 0.022)
    chosen = np.flatnonzero(inside)
    areas = np.linalg.norm(np.cross(rest[faces[chosen, 1]] - rest[faces[chosen, 0]], rest[faces[chosen, 2]] - rest[faces[chosen, 0]]), axis=1)
    print("moustache on", len(chosen), "triangles")
    points, made, uvs = [], [], []
    for index in rng.choices(list(chosen), weights=list(areas), k=900):
        a, b = sorted((rng.random(), rng.random()))
        share = np.array((a, b - a, 1 - b))
        root = share @ posed[faces[index]]
        where = share @ rest[faces[index]]
        first, second, third = posed[faces[index]]
        normal = np.cross(second - first, third - first)
        normal /= np.linalg.norm(normal)
        side = (where[0] - lip[0]) / wide
        down = np.array(turned @ Vector((side * 1.5 + rng.uniform(-0.3, 0.3), 0.0, -1.0 + 0.35 * abs(side))))
        length = style["length"] * rng.uniform(0.6, 1.1)
        way = down / np.linalg.norm(down)
        across = np.cross(way, normal)
        across /= np.linalg.norm(across)
        thick = rng.uniform(0.0003, 0.0007)
        middle = root + way * length * 0.5 + normal * length * 0.24
        tip = root + way * length + normal * length * 0.08
        start = len(points)
        points += [root - across * thick, root + across * thick, middle - across * thick * 0.8, middle + across * thick * 0.8, tip]
        for face in ((0, 1, 3), (0, 3, 2), (2, 3, 4)):
            made.append(tuple(start + corner_index for corner_index in face))
            uvs += [((start % 97) / 97, 0.1 + 0.2 * corner_index) for corner_index in face]
    item = mesh_item("moustache", points, made, uvs)
    return outward(item, normal_of=lambda: np.array(turned @ Vector((0.0, -1.0, 0.0))))


def outward(item, normal_of):
    ahead = normal_of()
    flips = [polygon.index for polygon in item.data.polygons if np.array(polygon.normal) @ ahead < 0]
    for index in flips:
        item.data.polygons[index].flip()
    item.data.update()
    return item


def worn_asset(folder, kind, name, body):
    from bl_ext.user_default.mpfb.services.humanservice import HumanService

    file = folder / kind / name / f"{name}.mhclo"
    return HumanService.add_mhclo_asset(str(file), body, asset_type=kind.capitalize(), subdiv_levels=0, material_type="NONE")


def shaded(items, others, size):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 48
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6
    if scene.world is None:
        scene.world = bpy.data.worlds.new("plain")
    scene.world.light_settings.distance = 0.05
    found = {}
    for item in bpy.data.objects:
        item.hide_render = item not in items and item not in others
    for item in items:
        picture = bpy.data.images.new(f"shade_{item.name}", size, size, float_buffer=True)
        material = bpy.data.materials.new(f"shade_{item.name}")
        material.use_nodes = True
        node = material.node_tree.nodes.new("ShaderNodeTexImage")
        node.image = picture
        material.node_tree.nodes.active = node
        item.data.materials.clear()
        item.data.materials.append(material)
        activate(item)
        bpy.ops.object.bake(type="AO", margin=6, use_clear=True)
        values = np.empty(size * size * 4, np.float32)
        picture.pixels.foreach_get(values)
        found[item.name] = values.reshape(size, size, 4)[::-1, :, 0].astype(np.float16)
    return found


def head_step(person, args):
    name = person["name"]
    folder = Path(args.out)
    packs = Path(args.packs)
    drop = json.loads((folder / f"{name}_body.json").read_text(encoding="utf-8"))["drop"]
    lift = np.array((0.0, 0.0, -drop))
    base = read_base()
    corners, uvs = base["head_corners"], base["head_uvs"]
    faces = np.vstack([corners[:, (0, 1, 2)], corners[:, (0, 2, 3)]])
    for look in person["looks"]:
        body, rig = human(person, look)
        assets = {}
        for part, kind, source in (("brow", "eyebrows", person["brows"]["from"]), ("lash", "eyelashes", person["lashes"]), ("hair", "hair", person["hair"]["from"])):
            if source:
                assets[part] = worn_asset(packs, kind, source, body)
        signs = palm_signs(rig)
        rig.data.pose_position = "REST"
        rest_item = dress.whole(body)
        rest = points_of(rest_item)
        groups = {group: dress.group_mask(rest_item, group) for group in ("helper-l-eye", "helper-r-eye", "scalp")}
        rest_normals = np.array([vertex.normal for vertex in rest_item.data.vertices])
        brow_rest = still(assets["brow"], "brow_rest")
        brow_points = points_of(brow_rest)
        hair_rest = still(assets["hair"], "hair_rest") if "hair" in assets else None
        brow_rest.data.calc_loop_triangles()
        layer = brow_rest.data.uv_layers.active.data
        brow = {
            "corners": np.array([brow_points[list(t.vertices)] for t in brow_rest.data.loop_triangles]),
            "uvs": np.array([[tuple(layer[loop].uv) for loop in t.loops] for t in brow_rest.data.loop_triangles]),
        }
        bones = rig.data.bones
        spot = lambda bone, end="tail": np.array(getattr(bones[bone], f"{end}_local"))
        marks = {
            "eye_l": spot("eye.L", "head"), "eye_r": spot("eye.R", "head"),
            "upper": spot("oris05"), "lower": spot("oris01"),
            "corner_l": spot("oris03.L"), "corner_r": spot("oris03.R"),
            "neck": spot("neck01", "head"), "head": spot("head", "head"), "top": spot("head"),
        }
        head_points = rest[np.unique(corners)]
        middle = head_points[np.abs(head_points[:, 0]) < 0.02]
        between = (middle[:, 2] > marks["upper"][2]) & (middle[:, 2] < marks["eye_l"][2])
        marks["nose"] = middle[between][np.argmin(middle[between][:, 1])]
        rig.data.pose_position = "POSE"
        pose(rig, name, signs)
        posed_item = dress.whole(body)
        posed = points_of(posed_item) + lift
        turned = (rig.pose.bones["head"].matrix @ bones["head"].matrix_local.inverted()).to_3x3()
        parts = {"skin": mesh_item("skin", posed, corners, flattened(uvs))}
        parts["skin"].data.validate()
        loose(parts["skin"])
        sideways, upward = person["eyes"]["gaze"]
        eyes = []
        for side in ("l", "r"):
            centre, radius = ball(posed[groups[f"helper-{side}-eye"]])
            gaze = turned @ Matrix.Rotation(math.radians(sideways), 3, "Z") @ Matrix.Rotation(math.radians(-upward), 3, "X")
            if look == next(iter(person["looks"])):
                print(name, side, "eye radius mm", round(radius * 1000, 2))
            eyes.append(eyeball(f"eye_{side}", centre, radius, gaze))
        parts["eye_l"], parts["eye_r"] = eyes
        for part, item in assets.items():
            if part == "brow":
                continue
            parts[part] = still(item, part)
            if part == "lash":
                heights = points_of(parts[part])[:, 2]
                headless(parts[part], heights < np.mean([posed[groups[f"helper-{side}-eye"]][:, 2].mean() for side in ("l", "r")]) - lift[2] - 0.0025)
            if part == "hair":
                hidden = tucked(person, points_of(hair_rest), rest, groups["scalp"], marks)
                headless(parts[part], hidden)
            parts[part].data.transform(Matrix.Translation(lift))
        trees = [parts["skin"]] + ([parts["hair"]] if "hair" in parts else [])
        whole_head = dress.joined(trees, "whole_head")
        tree = dress.tree_of(whole_head)
        crown = posed[groups["scalp"]]
        middle_of = Vector(((crown.min(0) + crown.max(0)) / 2).tolist())
        most = HAIR_UNDER_TUFTS if person["hair"].get("tufts") else HAIR_TRIANGLES
        if "hair" in parts and triangles_of(parts["hair"]) > most:
            dress.fewer(parts["hair"], most)
        if person["hair"].get("tufts"):
            parts["tuft"] = tufts(parts["hair"], person, turned, np.array(middle_of))
        if "cap" in person["wears"]:
            parts["wool"] = cap(tree_at_rest(rest, faces), rest, groups["scalp"], rig, lift)
        if "scarf" in person["wears"]:
            inside = middle_of - Vector((0.0, 0.0, 0.035))
            parts["wool"] = hood(tree, inside)
        bpy.data.objects.remove(whole_head)
        if "moustache" in person:
            centre = {"corner": marks["corner_l"], "lip": marks["upper"], "nose": marks["nose"]}
            parts["moustache"] = blades(rest, posed, faces, centre, person, turned)
        solid = [parts[part] for part in ("skin", "eye_l", "eye_r")]
        others = [parts[part] for part in ("wool", "moustache", "hair") if part in parts]
        shade = shaded(solid, others, AO_SIZE)
        listed = [(item, "eye_" + part[-1] if part.startswith("eye_") else part) for part, item in parts.items()]
        counts = {part: triangles_of(item) for part, item in parts.items()}
        stem = f"{name}_{look}"
        export(listed, folder / f"{stem}_head.glb")
        for label, share in FAR_HEAD.items():
            coarse = []
            for part, item in parts.items():
                if part == "lash":
                    continue
                copy = dress.duplicate(item, f"{part}_{label}")
                now = triangles_of(copy)
                dress.fewer(copy, max(24, now * share / sum(counts.values())))
                coarse.append((copy, part))
            export(coarse, folder / f"{stem}_head_{label}.glb")
        eye_height = float((np.mean([ball(posed[groups[f"helper-{side}-eye"]])[0] for side in ("l", "r")], axis=0))[2])
        face_at = np.mean([posed[groups["helper-l-eye"]].mean(0), posed[groups["helper-r-eye"]].mean(0)], axis=0)
        np.savez(
            Path(args.work) / f"{stem}_maps.npz",
            rest=rest, normals=rest_normals, brow_corners=brow["corners"], brow_uvs=brow["uvs"],
            **{f"mark_{key}": value for key, value in marks.items()},
            **{f"shade_{key}": value for key, value in shade.items()},
        )
        facts = {"triangles": counts, "head": sum(counts.values()), "eyes_m": round(eye_height, 3), "face": [round(float(v), 3) for v in face_at]}
        (folder / f"{stem}_head.json").write_text(json.dumps(facts, indent=1) + "\n", encoding="utf-8")
        print(stem, facts)


def tucked(person, hair, rest, scalp, marks):
    crown = rest[scalp]
    top, middle = crown[:, 2].max(), (crown[:, 1].min() + crown[:, 1].max()) / 2
    if "scarf" in person["wears"]:
        return (hair[:, 1] > marks["eye_l"][1] + 0.055) | (hair[:, 2] < marks["eye_l"][2] - 0.02)
    if "cap" in person["wears"]:
        style = CAP
        return hair[:, 2] > top - style["brow"] + style["slope"] * (middle - hair[:, 1]) - 0.002
    return np.zeros(len(hair), bool)


def loose(item):
    import bmesh

    work = bmesh.new()
    work.from_mesh(item.data)
    bmesh.ops.delete(work, geom=[vertex for vertex in work.verts if not vertex.link_faces], context="VERTS")
    work.to_mesh(item.data)
    work.free()


def tree_at_rest(rest, faces):
    return BVHTree.FromPolygons([Vector(point) for point in rest], [tuple(map(int, face)) for face in faces])


def cap(tree, rest, scalp, rig, lift):
    crown = rest[scalp]
    top = crown[:, 2].max()
    centre = Vector((0.0, float(crown[:, 1].min() + crown[:, 1].max()) / 2, float(top) - 0.1))
    made = dress.lathe(tree, centre, float(top), CAP, "cap", 40, CAP_RINGS, CAP_BRIMS)
    peaked(made, centre, 40)
    layer = made.data.uv_layers.active.data
    for loop in layer:
        loop.uv = (loop.uv[0] * 14, loop.uv[1] * 26)
    bone = "head"
    made.vertex_groups.new(name=bone).add(list(range(len(made.data.vertices))), 1.0, "REPLACE")
    dress.follow(made, rig)
    item = still(made, "wool")
    item.data.transform(Matrix.Translation(lift))
    bpy.data.objects.remove(made)
    dress.tidy(item)
    return item


def peaked(item, centre, segments):
    points = points_of(item)
    row = (len(points) - 2) // segments
    for segment in range(segments):
        turn = (math.tau * segment / segments + math.pi) % math.tau - math.pi
        aside = float(dress.smooth(0.55, 1.05, abs(turn)))
        first = 1 + segment * row
        edge = points[first + CAP_RINGS - 1].copy()
        for step in range(CAP_RINGS, CAP_RINGS + 2 * CAP_BRIMS):
            points[first + step] += (edge + (0, 0, -0.004) - points[first + step]) * aside * 0.92
    item.data.vertices.foreach_set("co", points.ravel())
    item.data.update()


def tufts(hair, person, turned, middle_of):
    rng = random.Random(person_seed(person["name"]) + 1)
    points = points_of(hair)
    hair.data.calc_loop_triangles()
    faces = np.array([tuple(triangle.vertices) for triangle in hair.data.loop_triangles])
    corners = points[faces]
    normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    areas = np.linalg.norm(normals, axis=1)
    normals /= np.maximum(areas, 1e-12)[:, None]
    middles = corners.mean(axis=1)
    normals *= np.sign(((middles - middle_of) * normals).sum(axis=1))[:, None]
    low = middles[:, 2] < np.percentile(points[:, 2], 62)
    ahead = np.array(turned @ Vector((0.0, -1.0, 0.0)))
    fringe = low & (normals @ ahead > 0.15)
    weights = areas * np.where(fringe, 0.0, np.where(low, 1.6, 1.0))
    made, places, uvs, leans = [], [], [], []
    down = np.array(turned @ Vector((0.0, -0.45, -1.0)))
    for index in rng.choices(range(len(faces)), weights=list(weights), k=TUFTS):
        normal = normals[index]
        way = down + np.array([rng.uniform(-0.45, 0.45) for _ in range(3)])
        way = way - normal * (way @ normal)
        way /= max(np.linalg.norm(way), 1e-6)
        across = np.cross(way, normal)
        length, wide = rng.uniform(0.009, 0.02), rng.uniform(0.0011, 0.0022)
        root = middles[index] - normal * 0.001
        bend_at = root + way * length * 0.5 + normal * length * 0.16
        tip = root + way * length + normal * length * rng.uniform(0.0, 0.2)
        start = len(places)
        places += [root - across * wide, root + across * wide, bend_at - across * wide * 0.7, bend_at + across * wide * 0.7, tip]
        leans += [normal] * 5
        for face in ((0, 1, 3), (0, 3, 2), (2, 3, 4)):
            made.append(tuple(start + corner for corner in face))
            uvs += [((start % 97) / 97, 0.1 + 0.2 * corner) for corner in face]
    item = mesh_item("tuft", places, made, uvs)
    item.data.normals_split_custom_set_from_vertices([tuple(normal) for normal in leans])
    return item


def main():
    parser = argparse.ArgumentParser(description="Make a person from a small text file: a dressed body and a head for each look, as GLBs, with what the skin painter needs.")
    parser.add_argument("step", choices=("body", "head"))
    parser.add_argument("people", nargs="+")
    parser.add_argument("--out", required=True)
    parser.add_argument("--work", required=True)
    parser.add_argument("--packs", required=True)
    parser.add_argument("--textures", required=True)
    parser.add_argument("--size", type=int, default=1024)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    Path(args.out).mkdir(parents=True, exist_ok=True)
    for path in args.people:
        person = read_person(path)
        stance(person)
        {"body": body_step, "head": head_step}[args.step](person, args)


if __name__ == "__main__":
    main()
