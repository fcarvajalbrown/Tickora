import argparse
import json
import math
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import wood_sheet
from wood_sheet import glb

TILE_CM = 300.0
EYE_CM = 170.0
FIELD_OF_VIEW = 80.0
NEAREST_CM = 8.0
LANTERN_CM = (-28.0, -34.0, 34.0)
LANTERN_REACH_CM = 200.0
AROUND = 0.05


def view_of(told):
    row, column, yaw, pitch = told["row"], told["column"], math.radians(told["yaw"]), math.radians(told["pitch"])
    eye = np.array([-row * TILE_CM, EYE_CM, column * TILE_CM])
    ahead = np.array([math.cos(yaw) * math.cos(pitch), math.sin(pitch), math.sin(yaw) * math.cos(pitch)])
    right = np.array([-math.sin(yaw), 0.0, math.cos(yaw)])
    return eye, np.stack([right, np.cross(right, ahead), ahead])


def laid_near(table, eye, reach_cm):
    for tile, pieces in table["tiles"].items():
        row, column = map(int, tile.split(","))
        middle = np.array([-row * TILE_CM, column * TILE_CM])
        away = np.hypot(*(middle - eye[[0, 2]]))
        if away > reach_cm:
            continue
        ending = next((name for name, far in zip(table["levels"], table["levels_cm"]) if away < far), table["levels"][-1])
        for name, north, east, up, yaw in pieces:
            yield name, ending, np.array([middle[0] + north, up, middle[1] + east]), math.radians(yaw)


def stood(corners, at_cm, yaw):
    turn = np.array([[math.cos(yaw), 0.0, -math.sin(yaw)], [0.0, 1.0, 0.0], [math.sin(yaw), 0.0, math.cos(yaw)]])
    made = corners.copy()
    made[..., :3] = corners[..., :3] * 100.0 @ turn.T + at_cm
    made[..., 3:6] = corners[..., 3:6] @ turn.T
    return made


def cut_at_the_eye(corners, depth):
    inside = depth > NEAREST_CM
    kept = [corners[inside.all(axis=1)]]
    for one, near in zip(corners[inside.any(axis=1) & ~inside.all(axis=1)], depth[inside.any(axis=1) & ~inside.all(axis=1)]):
        ring = []
        for at in range(3):
            here, there = near[at], near[(at + 1) % 3]
            if here > NEAREST_CM:
                ring.append(one[at])
            if (here > NEAREST_CM) != (there > NEAREST_CM):
                ring.append(one[at] + (one[(at + 1) % 3] - one[at]) * (NEAREST_CM - here) / (there - here))
        kept.append(np.array([[ring[0], ring[at], ring[at + 1]] for at in range(1, len(ring) - 1)]))
    return np.concatenate(kept)


def pixels_a_cm(size):
    return size[0] / 2.0 / math.tan(math.radians(FIELD_OF_VIEW / 2.0))


def rastered(corners, eye, axes, size):
    wide, high = size
    scale = pixels_a_cm(size)
    seen = (corners[..., :3] - eye) @ axes.T
    x, y = seen[..., 0] / seen[..., 2] * scale + wide / 2.0, high / 2.0 - seen[..., 1] / seen[..., 2] * scale
    inverse = 1.0 / seen[..., 2]
    area = (x[:, 1] - x[:, 0]) * (y[:, 2] - y[:, 0]) - (x[:, 2] - x[:, 0]) * (y[:, 1] - y[:, 0])
    first, last = np.clip(x.min(axis=1).astype(int), 0, wide), np.clip(x.max(axis=1).astype(int) + 1, 0, wide)
    top, low = np.clip(y.min(axis=1).astype(int), 0, high), np.clip(y.max(axis=1).astype(int) + 1, 0, high)
    near, which, shares = np.zeros((high, wide)), np.full((high, wide), -1), np.zeros((high, wide, 3))
    for at in np.flatnonzero((np.abs(area) > 1e-9) & (last > first) & (low > top)):
        across, down = np.meshgrid(np.arange(first[at], last[at]) + 0.5, np.arange(top[at], low[at]) + 0.5)
        two = ((across - x[at, 0]) * (y[at, 2] - y[at, 0]) - (x[at, 2] - x[at, 0]) * (down - y[at, 0])) / area[at]
        three = ((x[at, 1] - x[at, 0]) * (down - y[at, 0]) - (across - x[at, 0]) * (y[at, 1] - y[at, 0])) / area[at]
        flat = np.stack([1.0 - two - three, two, three], axis=-1) * inverse[at]
        close = flat.sum(axis=-1)
        part = (slice(top[at], low[at]), slice(first[at], last[at]))
        front = (two >= 0.0) & (three >= 0.0) & (two + three <= 1.0) & (close > near[part])
        near[part][front], which[part][front] = close[front], at
        shares[part][front] = flat[front] / close[front][:, None]
    return which, shares


def bent_over(corners, normals, bent):
    along, turns = corners[:, 1:, :3] - corners[:, :1, :3], corners[:, 1:, 6:8] - corners[:, :1, 6:8]
    whole = turns[:, 0, 0] * turns[:, 1, 1] - turns[:, 1, 0] * turns[:, 0, 1]
    whole = np.where(np.abs(whole) < 1e-12, 1e-12, whole)[:, None]
    across = glb.unit((along[:, 0] * turns[:, 1, 1:] - along[:, 1] * turns[:, 0, 1:]) / whole)
    down = glb.unit((along[:, 1] * turns[:, 0, :1] - along[:, 0] * turns[:, 1, :1]) / whole)
    return glb.unit(bent[:, :1] * across - bent[:, 1:2] * down + bent[:, 2:] * normals)


def blurred_by(corners, points, eye, pixels):
    along, turns = corners[:, 1:, :3] - corners[:, :1, :3], corners[:, 1:, 6:8] - corners[:, :1, 6:8]
    flat = np.linalg.norm(np.cross(along[:, 0], along[:, 1]), axis=1)
    laid = np.abs(turns[:, 0, 0] * turns[:, 1, 1] - turns[:, 1, 0] * turns[:, 0, 1])
    return np.log2(np.maximum(np.sqrt(laid / np.maximum(flat, 1e-9)) * np.linalg.norm(points - eye, axis=1) / pixels, 1e-9))


def lit(corners, surface, shares, eye, lamp, pixels):
    values = np.einsum("nk,nkv->nv", shares, corners)
    color, bent = surface.at(values[:, 6:8], values[:, 8:12], blurred_by(corners, values[:, :3], eye, pixels))
    color = color * (values[:, 11:12] if len(surface.layers) > 1 else values[:, 8:11])
    normals = glb.unit(values[:, 3:6])
    normals = np.where((normals * (eye - values[:, :3])).sum(axis=1, keepdims=True) < 0.0, -normals, normals)
    to_lamp = lamp - values[:, :3]
    far = np.linalg.norm(to_lamp, axis=1, keepdims=True)
    straight = np.maximum((bent_over(corners, normals, bent) * to_lamp / far).sum(axis=1, keepdims=True), 0.0)
    return color * (AROUND + straight / (0.15 + (far / LANTERN_REACH_CM) ** 2))


def drawn(folder, table, told, size, reach_cm, instead=None, picked=()):
    eye, axes = view_of(told)
    lamp = eye + np.array(LANTERN_CM) @ axes
    known, parts, pieces = {}, {}, []
    for name, ending, at_cm, yaw in laid_near(table, eye, reach_cm):
        path = next((one / "meshes" / f"{name}{ending}.glb" for one in (*(instead or []), folder) if (one / "meshes" / f"{name}{ending}.glb").exists()), None)
        if path is None:
            continue
        if path not in known:
            known[path] = list(wood_sheet.primitives(path))
        for material, corners in known[path]:
            parts.setdefault(material, []).append(stood(corners, at_cm, yaw))
            pieces.append((name + ending, at_cm, yaw, material))
    whole, owner, names = [], [], sorted(parts)
    for order, material in enumerate(names):
        corners = np.concatenate(parts[material])
        corners = cut_at_the_eye(corners, (corners[..., :3] - eye) @ axes[2])
        whole.append(corners)
        owner.append(np.full(len(corners), order))
    whole, owner = np.concatenate(whole), np.concatenate(owner)
    which, shares = rastered(whole, eye, axes, size)
    for across, down in picked:
        at = which[int(down * size[1]), int(across * size[0])]
        print(f"{told['name']} at {across:.2f}, {down:.2f}: {piece_at(whole[at], names[owner[at]], pieces, parts) if at >= 0 else 'nothing'}", flush=True)
    image = np.zeros((size[1], size[0], 3))
    for order, material in enumerate(names):
        here = (which >= 0) & (owner[which] == order)
        if here.any():
            home = next(one for one in (*(instead or []), folder) if (one / "materials" / f"{material}.material.json").exists())
            image[here] = lit(whole[which[here]], wood_sheet.Wood(home, material), shares[here], eye, lamp, pixels_a_cm(size))
    return image


def counted(folders, table, reach_cm=1800.0):
    known, most = {}, {}
    for tile in table["tiles"]:
        row, column = map(int, tile.split(","))
        eye = np.array([-row * TILE_CM, EYE_CM, column * TILE_CM])
        total, drawn_parts, shadow = 0, 0, 0
        for name, ending, _, _ in laid_near(table, eye, reach_cm):
            for one in (ending, table["levels"][-1]):
                if name + one not in known:
                    path = next((folder / "meshes" / f"{name}{one}.glb" for folder in folders if (folder / "meshes" / f"{name}{one}.glb").exists()), None)
                    known[name + one] = [len(corners) for _, corners in wood_sheet.primitives(path)] if path else []
            total, drawn_parts, shadow = total + sum(known[name + ending]), drawn_parts + len(known[name + ending]), shadow + sum(known[name + table["levels"][-1]])
        most[tile] = (total, drawn_parts, shadow)
    return most


def piece_at(triangle, material, pieces, parts):
    middle = triangle[:, :3].mean(axis=0)
    own = [piece for piece in pieces if piece[3] == material]
    far = [np.linalg.norm(corners[..., :3].mean(axis=1) - middle, axis=1).min() for corners in parts[material]]
    name, at_cm, yaw, _ = own[int(np.argmin(far))]
    return f"{name}, {material}, {middle.round(1).tolist()} cm, laid at {at_cm.round(1).tolist()}"


def chosen(paths, only):
    views = [view for path in paths for view in json.loads(path.read_text(encoding="utf-8"))["views"]]
    return [view for view in views if any(re.match(start, view["name"]) for start in only)]


def main(argv=None):
    parser = argparse.ArgumentParser(description="Draw places of the mine from a made kit on the processor alone, without Blender and without the game: every laid piece near the eye with its own pictures, relief and painted layers, by a lantern held low on the left. No shadows, stains, haze or baked light: it shows form, joints and surface, not the tone of the game. With two kits each place is drawn once for each, side by side.")
    parser.add_argument("--kit", type=Path, nargs="+", required=True, help="folders with meshes, materials and textures")
    parser.add_argument("--under", type=Path, help="a whole kit from which comes what a folder of --kit does not hold")
    parser.add_argument("--laid", type=Path, default=Path("specs/mine/look/laid.json"))
    parser.add_argument("--views", type=Path, nargs="+", default=[Path("specs/mine/look/kit_views.json")])
    parser.add_argument("--count", action="store_true", help="draw nothing: for each kit, the most triangles, parts and triangles of the third form within 18 m of any tile in all directions, and what changes from the first kit")
    parser.add_argument("--only", nargs="+", default=[""], help="starts of the names of the views")
    parser.add_argument("--size", type=int, nargs=2, default=(960, 540))
    parser.add_argument("--reach", type=float, default=900.0, help="tiles further than so many centimetres are left out")
    parser.add_argument("--part", type=float, nargs=4, help="left, top, right and lower side of the part to keep, as shares of the picture")
    parser.add_argument("--pick", type=float, nargs="*", default=[], help="pairs of shares of the picture, across and down: name the piece that is seen there")
    parser.add_argument("--bright", type=float, default=4.0)
    parser.add_argument("--out", type=Path)
    args = parser.parse_args(argv)
    table = json.loads(args.laid.read_text(encoding="utf-8"))
    if args.count:
        found = [counted([kit, *([args.under] if args.under else [])], table) for kit in args.kit]
        for kit, most in zip(args.kit, found):
            values = np.array(list(most.values()))
            gained = values - np.array(list(found[0].values()))
            print(f"{kit.name}: most {values.max(axis=0).tolist()} triangles, parts, shadow triangles; over {args.kit[0].name} at most {gained.max(axis=0).tolist()}, at the tile with most triangles {gained[values[:, 0].argmax()].tolist()}")
        return 0
    if args.out is None:
        parser.error("name a picture with --out, or ask for --count")
    views = chosen(args.views, args.only)
    rows = []
    for view in views:
        for kit in args.kit:
            image = wood_sheet.shown(drawn(args.under or kit, table, view, tuple(args.size), args.reach, [kit], list(zip(args.pick[::2], args.pick[1::2]))), args.bright)
            if args.part:
                image = image.crop(tuple(round(share * side) for share, side in zip(args.part, (*args.size, *args.size))))
            ImageDraw.Draw(image).text((6, 4), f"{kit.name} {view['name']}", fill=(255, 220, 120))
            rows.append(image)
    wide, high = rows[0].size
    sheet = Image.new("RGB", (wide * len(args.kit), high * len(views)))
    for at, image in enumerate(rows):
        sheet.paste(image, (wide * (at % len(args.kit)), high * (at // len(args.kit))))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=90)
    print(f"{len(views)} places from {len(args.kit)} kits -> {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
