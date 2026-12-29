import argparse
import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import left
import mine_kit
import road

LIGHT = np.array([0.55, 0.75, -0.35])
TONES = {road.SCAN + "spade": (0.5, 0.36, 0.27), road.SCAN + "pick": (0.45, 0.33, 0.24), road.SCAN + "sledge": (0.42, 0.36, 0.3), road.SCAN + "bucket": (0.4, 0.37, 0.33), road.SCAN + "can": (0.55, 0.33, 0.2), road.SCAN + "lantern": (0.55, 0.45, 0.25), left.TIMBER: (0.62, 0.52, 0.42), left.SHEET: (1.0, 1.0, 1.0)}
GROUND = (0.3, 0.27, 0.24)
WALL = (0.36, 0.35, 0.35)


def colours(material, corners):
    tone = np.array(TONES.get(material, (0.3, 0.3, 0.32)))
    if corners.shape[-1] < 12:
        return np.broadcast_to(tone, (len(corners), 3))
    paint = corners[..., 8:12].mean(axis=1)
    return tone * (paint[:, 3:4] if material == left.TIMBER else paint[:, :3])


def drawn(parts, eye_cm, at_cm, size, view=52.0):
    wide, high = size
    ahead = np.asarray(at_cm, dtype=float) - eye_cm
    ahead /= np.linalg.norm(ahead)
    right = np.cross(ahead, [0.0, 1.0, 0.0])
    right /= np.linalg.norm(right)
    axes = np.stack([right, np.cross(right, ahead), ahead])
    scale = wide / 2.0 / math.tan(math.radians(view / 2.0))
    picture, depth = np.zeros((high, wide, 3)), np.full((high, wide), np.inf)
    light = LIGHT / np.linalg.norm(LIGHT)
    for points_cm, tones in parts:
        normals = np.cross(points_cm[:, 1] - points_cm[:, 0], points_cm[:, 2] - points_cm[:, 0])
        normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
        shades = tones * (0.3 + 0.9 * np.abs(normals @ light))[:, None]
        seen = (points_cm - eye_cm) @ axes.T
        for triangle, shade in zip(seen, shades):
            if triangle[:, 2].min() < 10.0:
                continue
            x, y = triangle[:, 0] / triangle[:, 2] * scale + wide / 2.0, high / 2.0 - triangle[:, 1] / triangle[:, 2] * scale
            first, last = max(int(x.min()), 0), min(int(x.max()) + 2, wide)
            top, low = max(int(y.min()), 0), min(int(y.max()) + 2, high)
            whole = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0])
            if first >= last or top >= low or abs(whole) < 1e-9:
                continue
            across, down = np.meshgrid(np.arange(first, last) + 0.5, np.arange(top, low) + 0.5)
            second = ((across - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (down - y[0])) / whole
            third = ((x[1] - x[0]) * (down - y[0]) - (across - x[0]) * (y[1] - y[0])) / whole
            near = 1.0 / ((1.0 - second - third) / triangle[0, 2] + second / triangle[1, 2] + third / triangle[2, 2])
            part = (slice(top, low), slice(first, last))
            covers = (second >= 0.0) & (third >= 0.0) & (second + third <= 1.0) & (near < depth[part])
            depth[part][covers] = near[covers]
            picture[part][covers] = shade
    return Image.fromarray((np.clip(picture, 0.0, 1.0) ** (1.0 / 2.2) * 255.0).astype(np.uint8))


def around(kit, name):
    row, column, side = kit.spec["left"]["places"][name]
    yaw = side * 90.0 + 180.0
    at = np.array([150.0 * math.cos(math.radians(side * 90.0)), 150.0 * math.sin(math.radians(side * 90.0))])
    for piece in kit.laid()["tiles"][f"{row},{column}"]:
        kind = piece[0].split("_")[1]
        beside = np.hypot(piece[1] - at[0], piece[2] - at[1]) < 1.0
        if kind in ("floor", "set") or kind in ("wall", "rock", "lagging") and beside:
            points = left.Site.beside(kit.piece(piece[0], 0), piece, at, yaw)
            yield points, np.broadcast_to(GROUND if kind == "floor" else WALL, (len(points), 3))


def main(argv=None):
    parser = argparse.ArgumentParser(description="Draw what people left, each group at its own wall, from two metres away, in plain colours under one even light and without Blender. It shows shape and place, not surface.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/kit.json"))
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--sources", type=Path, default=Path("work/models-in"))
    parser.add_argument("--only", nargs="*", default=[left.USED_START], help="starts of the names to draw")
    parser.add_argument("--level", type=int, default=0)
    parser.add_argument("--columns", type=int, default=4)
    parser.add_argument("--size", type=int, nargs=2, default=(480, 360))
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)
    spec = json.loads((args.root / args.spec).read_text(encoding="utf-8"))
    kit = mine_kit.Kit(spec, args.root, args.sources)
    names = [name for name in spec["left"]["places"] if name.startswith(tuple(args.only))]
    wide, high = args.size
    sheet = Image.new("RGB", (wide * args.columns, high * math.ceil(len(names) / args.columns)))
    for place, name in enumerate(names):
        made = kit.piece(name, args.level)
        parts = [*around(kit, name), *((corners[..., :3] * 100.0, colours(material, corners)) for material, corners in made.items())]
        one = drawn(parts, np.array([225.0, 160.0, 0.0]), (10.0, 45.0, 0.0), (wide, high))
        ImageDraw.Draw(one).text((6, 4), name.removeprefix(left.START), fill=(255, 220, 120))
        sheet.paste(one, (wide * (place % args.columns), high * (place // args.columns)))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=88)
    print(f"{len(names)} groups -> {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
