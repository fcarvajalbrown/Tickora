import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import scan_import

DECODE = 2.2
HARDNESS = 0.45
LEAST_WEIGHT = 0.0001
LONG_CM = 60.0
LIGHT = np.array([0.35, -0.25, 1.0])
CUTS_CM = {"beam": (-150.0, 150.0, 186.0, 236.0), "post": (-150.0, -90.0, 0.0, 200.0)}


def primitives(path):
    source = glb.Source(path)
    for _, mesh, _ in source.places():
        for primitive in mesh["primitives"]:
            told = primitive["attributes"]
            order = source.values(primitive["indices"]).astype(np.int64)
            name = source.document["materials"][primitive["material"]]["name"]
            columns = [source.values(told[key]).astype(float) for key in ("POSITION", "NORMAL", "TEXCOORD_0")]
            colors = source.values(told["COLOR_0"]).astype(float) / 255.0 if "COLOR_0" in told else np.ones((len(columns[0]), 4))
            yield name, np.concatenate([*columns, colors], axis=1)[order].reshape(-1, 3, 12)


def along_and_across(corners, axis):
    edges = corners[:, 1:, :3] - corners[:, :1, :3]
    turns = corners[:, 1:, 6:8] - corners[:, :1, 6:8]
    flat = np.cross(edges[:, 0], edges[:, 1])
    area = np.linalg.norm(flat, axis=1)
    ways = np.stack([glb.unit(axis - flat * ((flat @ axis) / np.maximum(area**2, 1e-12))[:, None]), np.zeros_like(flat)], axis=1)
    ways[:, 1] = glb.unit(np.cross(flat, ways[:, 0]))
    local = np.einsum("nek,nwk->new", edges, ways)
    kept = np.abs(np.linalg.det(local)) > 1e-9
    slope = np.linalg.solve(local[kept], turns[kept])
    return np.linalg.norm(slope, axis=2), area[kept] / 2.0


def middle_of(values, weights):
    order = np.argsort(values)
    return float(np.interp(0.5, np.cumsum(weights[order]) / weights.sum(), values[order]))


def measured(corners, pixels):
    found = []
    labels = scan_import.labelled(corners[..., :8])
    for label in np.unique(labels):
        one = corners[labels == label]
        points = one[..., :3].reshape(-1, 3)
        _, _, axes = np.linalg.svd(points - points.mean(axis=0), full_matrices=False)
        long_cm = float(np.ptp(points @ axes[0])) * 100.0
        if long_cm < LONG_CM:
            continue
        slope, area = along_and_across(one, axes[0])
        edges = np.linalg.norm(one[..., :3] - np.roll(one[..., :3], 1, axis=1), axis=-1).max(axis=1) * 100.0
        tone = np.log(np.maximum(one[..., 11], 0.02))
        kind = "stands" if abs(axes[0][1]) > 0.7 else "lies"
        found.append((kind, long_cm, middle_of(slope[:, 0], area) * pixels / 100.0, middle_of(slope[:, 1], area) * pixels / 100.0, float(np.median(edges)), float(tone.std()), float((one[..., 10] / np.maximum(one[..., 8:11].sum(axis=-1), 1e-6)).std())))
    return found


def picture(path):
    with Image.open(path) as opened:
        return np.asarray(opened.convert("RGB"), dtype=np.float32) / 255.0


def smaller(held):
    found = [held]
    while found[-1].shape[0] > 4 and found[-1].shape[1] > 4:
        found.append(found[-1].reshape(found[-1].shape[0] // 2, 2, found[-1].shape[1] // 2, 2, -1).mean(axis=(1, 3)))
    return found


def sampled_small(found, uv, blur):
    level = np.clip(np.floor(blur + 0.5), 0, len(found) - 1).astype(int)
    seen = np.zeros((len(uv), found[0].shape[-1]))
    for one in np.unique(level):
        seen[level == one] = sampled(found[one], uv[level == one])
    return seen


def sampled(held, uv):
    size = np.array([held.shape[1], held.shape[0]])
    at = (uv % 1.0) * size - 0.5
    low = np.floor(at).astype(int)
    part = (at - low)[..., None]
    found = 0.0
    for right in (0, 1):
        for down in (0, 1):
            share = (part[:, 0] if right else 1.0 - part[:, 0]) * (part[:, 1] if down else 1.0 - part[:, 1])
            found = found + held[(low[:, 1] + down) % size[1], (low[:, 0] + right) % size[0]] * share
    return found


class Wood:
    def __init__(self, folder, name):
        told = json.loads((folder / "materials" / f"{name}.material.json").read_text(encoding="utf-8"))
        names = told.get("layers", [name])
        self.layers = [json.loads((folder / "materials" / f"{one}.material.json").read_text(encoding="utf-8")) for one in names]
        self.repeats = told.get("repeats", [1.0])
        self.held = {}
        for layer in self.layers:
            for member in ("color_picture", "bumps_picture"):
                if member in layer:
                    self.held.setdefault(layer[member], picture(folder / layer[member]))
        self.small = {}

    def seen(self, name, uv, repeat, blur):
        if blur is None:
            return sampled(self.held[name], uv * repeat)
        found = self.small.setdefault(name, None) or smaller(self.held[name])
        self.small[name] = found
        return sampled_small(found, uv * repeat, blur + np.log2(repeat * found[0].shape[0]))

    def at(self, uv, paint, blur=None):
        raw = paint[:, :len(self.layers)] + LEAST_WEIGHT
        kept = np.maximum(raw - raw.max(axis=1, keepdims=True) * HARDNESS, 0.0)
        kept /= kept.sum(axis=1, keepdims=True)
        color, bent = 0.0, 0.0
        for share, layer, repeat in zip(kept.T, self.layers, self.repeats):
            seen = self.seen(layer["color_picture"], uv, repeat, blur) ** DECODE if "color_picture" in layer else 1.0
            color = color + share[:, None] * np.array(layer.get("color", [1.0] * 3)) * seen
            lie = self.seen(layer["bumps_picture"], uv, repeat, blur) * 2.0 - 1.0 if "bumps_picture" in layer else np.array([[0.0, 0.0, 1.0]])
            bent = bent + share[:, None] * lie * np.array([layer.get("bumps", 1.0)] * 2 + [1.0])
        return color, bent


def drawn(parts, woods, cut_cm, scale, plain_paint):
    left, right, low, high = cut_cm
    wide, tall = int((right - left) * scale), int((high - low) * scale)
    image, depth = np.full((tall, wide, 3), 0.004), np.full((tall, wide), -np.inf)
    light = LIGHT / np.linalg.norm(LIGHT)
    for name, corners in parts:
        if name not in woods:
            continue
        px = (-corners[..., 2] * 100.0 - left) * scale
        py = (high - corners[..., 1] * 100.0) * scale
        area = (px[:, 1] - px[:, 0]) * (py[:, 2] - py[:, 0]) - (px[:, 2] - px[:, 0]) * (py[:, 1] - py[:, 0])
        for at in np.flatnonzero(np.abs(area) > 1e-6):
            x, y = px[at], py[at]
            x0, x1, y0, y1 = max(int(x.min()), 0), min(int(x.max()) + 1, wide), max(int(y.min()), 0), min(int(y.max()) + 1, tall)
            if x0 >= x1 or y0 >= y1:
                continue
            gx, gy = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
            two = ((gx - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (gy - y[0])) / area[at]
            three = ((x[1] - x[0]) * (gy - y[0]) - (gx - x[0]) * (y[1] - y[0])) / area[at]
            share = np.stack([1.0 - two - three, two, three], axis=-1)
            inside = (share >= -1e-6).all(axis=-1)
            values = share[inside] @ corners[at]
            rows, columns = gy[inside].astype(int), gx[inside].astype(int)
            front = values[:, 0] > depth[rows, columns]
            values, rows, columns = values[front], rows[front], columns[front]
            if not len(values):
                continue
            depth[rows, columns] = values[:, 0]
            paint = np.broadcast_to([1.0, 0.0, 0.0, 0.6], (len(values), 4)) if plain_paint else values[:, 8:12]
            color, bent = woods[name].at(values[:, 6:8], paint)
            turned = np.stack([-values[:, 5], values[:, 4], values[:, 3]], axis=1)
            turned *= np.where(turned[:, 2:] < 0.0, -1.0, 1.0)
            slope = np.linalg.lstsq(np.stack([[x[1] - x[0], y[0] - y[1]], [x[2] - x[0], y[0] - y[2]]]), corners[at, 1:, 6:8] - corners[at, :1, 6:8], rcond=None)[0]
            across, along = (np.append(glb.unit(slope[:, way]), 0.0) for way in (0, 1))
            normal = glb.unit(bent[:, :1] * across + bent[:, 1:2] * -along + bent[:, 2:] * turned)
            image[rows, columns] = color * paint[:, 3:4] * np.maximum(normal @ light, 0.0)[:, None]
    return image


def shown(image, bright):
    return Image.fromarray((np.clip(image * bright, 0.0, 1.0) ** (1.0 / DECODE) * 255.0).astype(np.uint8))


def main(argv=None):
    parser = argparse.ArgumentParser(description="Measure and draw the timber of a kit on the processor alone. For every long piece of wood: the pixels of its picture for each centimetre along and across it, the length of its triangles, and how much its painted shade and its black layer change from corner to corner. With --out it also draws beam or post face on with the kit's own layers, pictures and relief, one row for each kit, so two kits stand under each other.")
    parser.add_argument("--kit", type=Path, nargs="+", required=True, help="folders with meshes, materials and textures; the meshes of one kit may lie in a folder of their own")
    parser.add_argument("--piece", nargs="+", default=["look_set_sound_a", "look_set_boarded_a", "look_wall_boards_a"])
    parser.add_argument("--cut", choices=sorted(CUTS_CM), default="beam")
    parser.add_argument("--scale", type=float, default=6.0, help="pixels drawn for each centimetre")
    parser.add_argument("--bright", type=float, default=12.0)
    parser.add_argument("--plain-paint", action="store_true", help="draw all of it in the first layer at one shade, so that what is left comes from the picture")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args(argv)
    rows = []
    for folder in args.kit:
        for name in args.piece:
            parts = list(primitives(folder / "meshes" / f"{name}.glb"))
            woods = {material: Wood(folder, material) for material, _ in parts if material.startswith("look_timber")}
            for material, corners in parts:
                if material not in woods:
                    continue
                pixels = next(iter(woods[material].held.values())).shape[0]
                for kind, long_cm, along, across, edge, tone, black in measured(corners, pixels):
                    print(f"{folder.name} {name} {kind} {long_cm:.0f} cm: {along:.1f} pixels a cm along, {across:.1f} across, triangles {edge:.0f} cm long, shade varies {tone:.2f}, black {black:.2f}")
            if args.out:
                image = shown(drawn(parts, woods, CUTS_CM[args.cut], args.scale, args.plain_paint), args.bright)
                ImageDraw.Draw(image).text((6, 4), f"{folder.name} {name}", fill=(255, 220, 120))
                rows.append(image)
    if rows:
        beside = args.cut == "post"
        wide = sum(row.width for row in rows) if beside else max(row.width for row in rows)
        sheet = Image.new("RGB", (wide, max(row.height for row in rows) if beside else sum(row.height for row in rows)))
        at = 0
        for row in rows:
            sheet.paste(row, (at, 0) if beside else (0, at))
            at += row.width if beside else row.height
        sheet.save(args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
