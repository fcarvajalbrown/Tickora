import bpy
import numpy as np

from miner import activate, direction, palm_normal

FINER = 2
FLESH_TRIANGLES = 5000
FINGERS = (2, 3, 4, 5)
SKIN_OVER_THE_KNUCKLE_M = {2: 0.0115, 3: 0.0115, 4: 0.0105, 5: 0.0095}
KNUCKLE_M = {2: 0.0043, 3: 0.005, 4: 0.0043, 5: 0.0038}
KNUCKLE_WIDE_M, KNUCKLE_LONG_M = 0.0056, 0.0074
VALLEY_M, VALLEY_WIDE_M, VALLEY_LONG_M = 0.0046, 0.0034, 0.013
TENDON_M, TENDON_WIDE_M, TENDON_FROM, TENDON_TO = 0.0023, 0.0021, 0.06, 0.8
JOINT_M = {2: 0.0021, 3: 0.0012}
JOINT_WIDE_M = {2: 0.0054, 3: 0.0042}
WAIST_M = 0.0006
FULL_FLEX = 1.1


def at(vector):
    return np.array(vector)


def unit(vector):
    return vector / max(np.linalg.norm(vector), 1e-9)


def bump(points, middle, axes, sizes):
    off = points - middle
    return np.exp(-sum(((off @ axis) / size) ** 2 for axis, size in zip(axes, sizes)) / 2.0)


def subdivided(item):
    modifier = item.modifiers.new("finer", "SUBSURF")
    modifier.levels = FINER
    modifier.uv_smooth = "NONE"
    activate(item)
    bpy.ops.object.modifier_apply(modifier="finer")


def thinned(item, triangles):
    shape = item.copy()
    shape.data = item.data.copy()
    bpy.context.collection.objects.link(shape)
    activate(item)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.quads_convert_to_tris()
    bpy.ops.object.mode_set(mode="OBJECT")
    modifier = item.modifiers.new("fewer", "DECIMATE")
    modifier.ratio = triangles / len(item.data.polygons)
    bpy.ops.object.modifier_apply(modifier="fewer")
    item.data.polygons.foreach_set("use_smooth", np.ones(len(item.data.polygons), bool))
    modifier = item.modifiers.new("shading", "DATA_TRANSFER")
    modifier.object = shape
    modifier.use_loop_data = True
    modifier.data_types_loops = {"CUSTOM_NORMAL"}
    modifier.loop_mapping = "POLYINTERP_NEAREST"
    bpy.ops.object.modifier_apply(modifier="shading")
    bpy.data.objects.remove(shape)


def pushed(item, rig, side, normal):
    points = np.array([vertex.co for vertex in item.data.vertices])
    facing = np.array([vertex.normal for vertex in item.data.vertices])
    bones = rig.pose.bones
    joint = lambda finger, index: bones[f"finger{finger}-{index}.{side}"]
    back = -at(normal)
    out = np.zeros(len(points))
    heads = {finger: at(joint(finger, 1).head) for finger in FINGERS}
    across = unit(heads[2] - heads[5])
    ahead = unit(at(direction(bones[f"metacarpal2.{side}"])))
    wrist = at(bones[f"wrist.{side}"].head)
    tops = {}
    for finger in FINGERS:
        near, middle, last = (at(direction(joint(finger, index))) for index in (1, 2, 3))
        flexed = min(np.arccos(np.clip(near @ ahead, -1.0, 1.0)) / FULL_FLEX, 1.0)
        over = unit(back + 0.55 * flexed * ahead)
        tops[finger] = heads[finger] + over * SKIN_OVER_THE_KNUCKLE_M[finger]
        run = unit(np.cross(across, over))
        out += KNUCKLE_M[finger] * bump(points, tops[finger], (across, run, over), (KNUCKLE_WIDE_M, KNUCKLE_LONG_M, 0.012))
        end = wrist + back * 0.017 + across * 0.25 * ((heads[finger] - wrist) @ across)
        line = end - tops[finger]
        long = np.linalg.norm(line)
        share = (points - tops[finger]) @ line / long**2
        off = points - tops[finger] - np.clip(share, 0.0, 1.0)[:, None] * line
        beside = off @ unit(np.cross(line, back))
        within = np.clip((share - TENDON_FROM) / 0.1, 0.0, 1.0) * np.clip((TENDON_TO - share) / 0.4, 0.0, 1.0)
        seen = np.clip(facing @ back * 2.0, 0.0, 1.0)
        out += TENDON_M * within * seen * np.exp(-((beside / TENDON_WIDE_M) ** 2) / 2.0) * (np.abs(off @ back) < 0.02)
        for index, (before, after) in ((2, (near, middle)), (3, (middle, last))):
            centre = at(joint(finger, index).head)
            outward = unit(before - after)
            top = centre + outward * 0.008
            wide = JOINT_WIDE_M[index]
            out += JOINT_M[index] * np.exp(-(np.linalg.norm(points - top, axis=1) / wide) ** 2 / 2.0)
        for index in (1, 2):
            centre = (at(joint(finger, index).head) + at(joint(finger, index).tail)) / 2.0
            out -= WAIST_M * np.exp(-(np.linalg.norm(points - centre, axis=1) / 0.01) ** 2 / 2.0) * np.abs(facing @ across)
    for first, second in ((2, 3), (3, 4), (4, 5)):
        middle = (tops[first] + tops[second]) / 2.0
        out -= VALLEY_M * bump(points, middle, (across, ahead, back), (VALLEY_WIDE_M, VALLEY_LONG_M, 0.012))
    points += facing * out[:, None]
    item.data.vertices.foreach_set("co", points.astype(np.float32).ravel())
    item.data.update()


def formed(item, rig, side, sign, spent=0):
    subdivided(item)
    pushed(item, rig, side, palm_normal(rig, side, sign))
    thinned(item, FLESH_TRIANGLES - spent)
