import argparse
import json
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check import TYPES, WIDTHS, report

NORMALS = {5121: 255, 5123: 65535}
WORSE = 1.15
MOST_BLACK = 0.02
MOST_FLAT = 0.5
MOST_BENT = 0.05
MATRIX = {**WIDTHS, "MAT4": 16}


class Creature:
    def __init__(self, path):
        data = path.read_bytes()
        size = struct.unpack_from("<I", data, 12)[0]
        self.name = path.name
        self.document = json.loads(data[20:20 + size])
        self.blob = data[20 + size + 8:]
        self.nodes = self.document["nodes"]
        self.parents = {child: index for index, node in enumerate(self.nodes) for child in node.get("children", [])}
        skinned = [node for node in self.nodes if "mesh" in node and "skin" in node]
        if len(skinned) != 1:
            raise SystemExit(f"{path}: {len(skinned)} skinned meshes, the engine reads exactly one")
        skin = self.document["skins"][skinned[0]["skin"]]
        self.joints = skin["joints"]
        self.unbind = self.read(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        points, joints, weights, uvs, faces, start = [], [], [], [], [], 0
        for part in self.document["meshes"][skinned[0]["mesh"]]["primitives"]:
            have = part["attributes"]
            points.append(self.read(have["POSITION"]))
            joints.append(self.read(have["JOINTS_0"]).astype(int))
            weights.append(self.read(have["WEIGHTS_0"]))
            uvs.append(self.read(have["TEXCOORD_0"]))
            faces.append(self.read(part["indices"]).astype(int).reshape(-1, 3) + start)
            start += len(points[-1])
        self.points, self.bones, self.weights = np.vstack(points), np.vstack(joints), np.vstack(weights)
        self.uvs, self.faces = np.vstack(uvs), np.vstack(faces)
        self.clips = {clip["name"]: self.tracks(clip) for clip in self.document.get("animations", [])}

    def read(self, index):
        accessor = self.document["accessors"][index]
        view = self.document["bufferViews"][accessor["bufferView"]]
        kind, width = TYPES[accessor["componentType"]], MATRIX[accessor["type"]]
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        stride = view.get("byteStride", np.dtype(kind).itemsize * width)
        raw = np.ndarray((accessor["count"], width), kind, self.blob, start, (stride, np.dtype(kind).itemsize))
        return raw / NORMALS[accessor["componentType"]] if accessor.get("normalized") else raw.astype(float)

    def tracks(self, clip):
        out = []
        for channel in clip["channels"]:
            sampler = clip["samplers"][channel["sampler"]]
            if sampler.get("interpolation", "LINEAR") != "LINEAR":
                raise SystemExit(f"{self.name}: {clip['name']} is not linear")
            target = channel["target"]
            out.append((target["node"], target["path"], self.read(sampler["input"]).ravel(), self.read(sampler["output"])))
        return out

    def seconds(self, clip):
        return max(times[-1] for _, _, times, _ in self.clips[clip])

    def names(self):
        return [self.nodes[joint]["name"] for joint in self.joints]

    def places(self, clip=None, seconds=0.0):
        local = [
            {"translation": node.get("translation", (0, 0, 0)), "rotation": node.get("rotation", (0, 0, 0, 1)), "scale": node.get("scale", (1, 1, 1))}
            for node in self.nodes
        ]
        for node, path, times, values in self.clips[clip] if clip else ():
            local[node][path] = sampled(times, values, seconds, path == "rotation")
        found = {}

        def place(index):
            if index not in found:
                own = matrix(**local[index])
                parent = self.parents.get(index)
                found[index] = own if parent is None else place(parent) @ own
            return found[index]

        return np.array([place(joint) for joint in self.joints])

    def posed(self, clip=None, seconds=0.0):
        moves = self.places(clip, seconds) @ self.unbind
        blended = np.einsum("vk,vkij->vij", self.weights, moves[self.bones])
        return np.einsum("vij,vj->vi", blended[:, :3, :3], self.points) + blended[:, :3, 3]


def sampled(times, values, seconds, turns):
    after = int(np.searchsorted(times, seconds, side="right"))
    first, last = max(after - 1, 0), min(after, len(times) - 1)
    span = times[last] - times[first]
    part = np.clip((seconds - times[first]) / span, 0, 1) if span > 0 else 0.0
    a, b = values[first], values[last]
    if turns and np.dot(a, b) < 0:
        b = -b
    mixed = a * (1 - part) + b * part
    return mixed / np.linalg.norm(mixed) if turns else mixed


def matrix(translation, rotation, scale):
    x, y, z, w = rotation
    out = np.eye(4)
    out[:3, :3] = np.array(
        [
            [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
            [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
            [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
        ]
    ) * np.asarray(scale)
    out[:3, 3] = translation
    return out


def lengths(points, edges):
    return np.linalg.norm(points[edges[:, 0]] - points[edges[:, 1]], axis=1)


def reach_of(creature, frames):
    faces = creature.faces
    edges = np.unique(np.sort(np.vstack([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), axis=1), axis=0)
    rest = np.maximum(lengths(creature.posed(), edges), 1e-6)
    long_enough = rest > np.median(rest) * 0.25
    out = {}
    for clip in creature.clips:
        low, high, stretch = np.full(3, np.inf), np.full(3, -np.inf), 0.0
        for seconds in np.linspace(0, creature.seconds(clip), frames):
            points = creature.posed(clip, seconds)
            low, high = np.minimum(low, points.min(0)), np.maximum(high, points.max(0))
            ratio = lengths(points, edges)[long_enough] / rest[long_enough]
            stretch = max(stretch, float(np.quantile(ratio, 0.999)))
        ahead, up, side = 0, 1, 2
        out[clip] = {
            "seconds": round(creature.seconds(clip), 3),
            "ahead": round(high[ahead] * 100, 1),
            "behind": round(-low[ahead] * 100, 1),
            "left": round(-low[side] * 100, 1),
            "right": round(high[side] * 100, 1),
            "top": round(high[up] * 100, 1),
            "bottom": round(low[up] * 100, 1),
            "stretch": round(stretch, 2),
        }
    return out


def weight_faults(creature):
    total = creature.weights.sum(axis=1)
    faults = []
    if (np.abs(total - 1) > 0.01).any():
        faults.append(f"{int((np.abs(total - 1) > 0.01).sum())} vertices whose weights do not add up to 1")
    if creature.bones.max() >= len(creature.joints):
        faults.append("a weight on a bone that is not there")
        return faults
    used = np.zeros(len(creature.joints), bool)
    used[creature.bones[creature.weights > 0.01]] = True
    idle = [name for name, busy in zip(creature.names(), used) if not busy]
    if idle:
        faults.append(f"bones that move nothing: {', '.join(idle)}")
    return faults


def picture_faults(creature):
    outside = ((creature.uvs < -0.001) | (creature.uvs > 1.001)).any(axis=1).sum()
    corners = creature.uvs[creature.faces]
    first, second = corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]
    flat = np.abs(first[:, 0] * second[:, 1] - first[:, 1] * second[:, 0]) < 1e-10
    faults = [f"{int(outside)} vertices outside the picture"] if outside else []
    if flat.mean() > 0.005:
        faults.append(f"{int(flat.sum())} triangles without room in the picture")
    return faults


def painted(path):
    from PIL import Image

    name = path.stem.removesuffix("_far")
    found = []
    for kind in ("skin", "normal"):
        with Image.open(path.with_name(f"{name}_{kind}.png")) as picture:
            found.append(np.asarray(picture.convert("RGB")))
    return found


def bake_faults(creature, skin, normal):
    centres = creature.uvs[creature.faces].mean(axis=1)

    def under(picture):
        size = np.array(picture.shape[1::-1])
        column, row = np.clip((centres * size).astype(int), 0, size - 1).T
        return picture[row, column].astype(int)

    black = (under(skin).max(axis=1) == 0).mean()
    bends = under(normal)
    flat = (np.abs(bends - (128, 128, 255)).max(axis=1) <= 1).mean()
    bent = (np.abs(np.linalg.norm(bends / 127.5 - 1, axis=1) - 1) > 0.25).mean()
    faults = []
    if black > MOST_BLACK:
        faults.append(f"{black:.1%} of the triangles lie on black in the skin: holes, or a shifted picture")
    if flat > MOST_FLAT:
        faults.append(f"{flat:.1%} of the triangles lie on flat blue in the normal map: it is empty or shifted")
    if bent > MOST_BENT:
        faults.append(f"{bent:.1%} of the triangles lie on no direction in the normal map")
    return faults


def shape_faults(found, budget):
    faults = [f"{found[key]} {key.replace('_', ' ')}" for key in ("open_edges", "crowded_edges", "flipped_edges") if found[key]]
    if found["triangles"] > budget:
        faults.append(f"{found['triangles']} triangles, more than {budget}")
    return faults


def changes(creature, reach, older, older_reach, slack):
    faults = []
    if creature.names() != older.names():
        faults.append(f"bones differ: {sorted(set(creature.names()) ^ set(older.names())) or 'order'}")
    else:
        moved = np.linalg.norm(creature.places()[:, :3, 3] - older.places()[:, :3, 3], axis=1).max() * 100
        if moved > 0.1:
            faults.append(f"a bone rests {moved:.1f} cm from where it did")
    if list(reach) != list(older_reach):
        faults.append(f"clips differ: {list(older_reach)} became {list(reach)}")
    for clip in set(reach) & set(older_reach):
        for key, value in reach[clip].items():
            before = older_reach[clip][key]
            limit = 0.01 if key == "seconds" else slack
            if key != "stretch" and abs(value - before) > limit:
                faults.append(f"{clip}: {key} was {before} and is {value}")
    return faults


def judge(path, args):
    creature = Creature(path)
    found = report(path)
    budget = args.far_budget if path.stem.endswith("_far") else args.budget
    reach = reach_of(creature, args.frames)
    faults = shape_faults(found, budget) + weight_faults(creature) + picture_faults(creature) + bake_faults(creature, *painted(path))
    older_reach = {}
    if args.like:
        older = Creature(args.like)
        older_reach = reach_of(older, args.frames)
        faults += changes(creature, reach, older, older_reach, args.slack)
    for clip, at in reach.items():
        before = older_reach[clip]["stretch"] if clip in older_reach else 0.0
        allowed = max(args.stretch, before * WORSE)
        if at["stretch"] > allowed:
            faults.append(f"{clip}: skin stretched {at['stretch']} times")
    print(f"{'FAIL' if faults else 'ok  '} {path.name}: {found['triangles']} triangles, {len(creature.points)} vertices, {len(creature.joints)} bones, {len(reach)} clips")
    for clip, at in reach.items():
        print("    ", clip, json.dumps(at))
    for fault in faults:
        print("     fault:", fault)
    return {"file": path.name, "shape": found, "reach": reach, "faults": faults}


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Judge finished creature GLBs and the pictures beside them: surface, triangles, weights, room in the picture, holes and shifts in it, and how far each clip reaches, in cm before the game's scale."
    )
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--like", type=Path, help="an older GLB whose bones, clips and reach must be kept")
    parser.add_argument("--slack", type=float, default=2.0, help="cm a reach may differ from the older GLB")
    parser.add_argument("--budget", type=int, default=50000)
    parser.add_argument("--far-budget", type=int, default=7000)
    parser.add_argument("--frames", type=int, default=24)
    parser.add_argument("--stretch", type=float, default=3.0)
    parser.add_argument("--json", type=Path)
    args = parser.parse_args(argv)
    found = [judge(path, args) for path in args.files]
    if args.json:
        args.json.write_text(json.dumps(found, indent=1))
    return int(any(one["faults"] for one in found))


if __name__ == "__main__":
    sys.exit(main())
