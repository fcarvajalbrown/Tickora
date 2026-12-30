import argparse
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scan_import"))
import glb

AMBIENT = 0.16
GROUND = 12


def corners_of(path):
    source = glb.Source(path)
    document = source.document
    found = []
    for primitive in document["meshes"][0]["primitives"]:
        order = np.asarray(source.values(primitive["indices"])).reshape(-1).astype(int)
        read = lambda name: np.asarray(source.values(primitive["attributes"][name]), dtype=float)[order]
        color = read("COLOR_0") if "COLOR_0" in primitive["attributes"] else np.ones((len(order), 4))
        color = color / 255.0 if color.max() > 1.5 else color
        rows = np.concatenate([read("POSITION"), read("NORMAL"), read("TEXCOORD_0"), color[:, :3]], axis=1)
        found.append((document["materials"][primitive["material"]]["name"].split(".")[0], rows.reshape(-1, 3, 11)))
    return found


def pictures(name, folders):
    for folder in folders:
        if (folder / "textures" / f"{name}.jpg").exists():
            read = lambda path: np.asarray(Image.open(path).convert("RGB"), dtype=float) / 255.0
            return read(folder / "textures" / f"{name}.jpg") ** 2.2, read(folder / "normals" / f"{name}.jpg") * 2.0 - 1.0
    return np.full((2, 2, 3), 0.3), np.broadcast_to(np.array([0.0, 0.0, 1.0]), (2, 2, 3))


def drawn(parts, folders, eye, at, angle, light, size, power=1.0, changed=None):
    ahead = glb.unit(np.array(at, float) - np.array(eye, float))
    right = glb.unit(np.cross(ahead, [0.0, 1.0, 0.0]))
    frame = np.stack([right, np.cross(right, ahead), ahead])
    scale = size / 2.0 / math.tan(math.radians(angle) / 2.0)
    image, depth = np.zeros((size, size, 3)) + (GROUND / 255.0) ** 2.2, np.full((size, size), np.inf)
    for name, corners in parts:
        colour, bumps = pictures(name, folders)
        if changed is not None:
            colour, bumps, corners = changed(name, colour, bumps, corners)
        high, wide = colour.shape[:2]
        for face in corners:
            seen = (face[:, :3] - eye) @ frame.T
            if seen[:, 2].min() < 0.01:
                continue
            x, y = size / 2.0 + seen[:, 0] / seen[:, 2] * scale, size / 2.0 - seen[:, 1] / seen[:, 2] * scale
            turned = (x[1] - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (y[1] - y[0])
            if turned >= 0.0:
                continue
            left, right_end = max(int(x.min()), 0), min(int(x.max()) + 2, size)
            top, low = max(int(y.min()), 0), min(int(y.max()) + 2, size)
            if left >= right_end or top >= low:
                continue
            px, py = np.meshgrid(np.arange(left, right_end) + 0.5, np.arange(top, low) + 0.5)
            b = ((px - x[0]) * (y[2] - y[0]) - (x[2] - x[0]) * (py - y[0])) / turned
            c = ((x[1] - x[0]) * (py - y[0]) - (px - x[0]) * (y[1] - y[0])) / turned
            share = np.stack([1.0 - b - c, b, c], axis=-1) / seen[:, 2]
            inside = (np.stack([1.0 - b - c, b, c]) >= -1e-6).all(axis=0)
            away = 1.0 / share.sum(axis=-1)
            part = depth[top:low, left:right_end]
            shown = inside & (away < part)
            if not shown.any():
                continue
            values = (share[shown] * away[shown][:, None]) @ face
            u, v = values[:, 6] % 1.0, values[:, 7] % 1.0
            rows, columns = (v * high).astype(int) % high, (u * wide).astype(int) % wide
            edges, spans = face[1:, :3] - face[0, :3], face[1:, 6:8] - face[0, 6:8]
            spread = spans[0, 0] * spans[1, 1] - spans[1, 0] * spans[0, 1]
            normal = glb.unit(values[:, 3:6])
            if abs(spread) > 1e-12:
                along = glb.unit((edges[0] * spans[1, 1] - edges[1] * spans[0, 1]) / spread)
                down = glb.unit((edges[0] * spans[1, 0] - edges[1] * spans[0, 0]) / spread)
                lie = bumps[rows, columns]
                normal = glb.unit(lie[:, :1] * along + lie[:, 1:2] * down + lie[:, 2:] * normal)
            towards = np.array(light) - values[:, :3]
            far = np.linalg.norm(towards, axis=1)
            lit = np.clip((normal * towards).sum(axis=1) / far, 0.0, 1.0) * power / far**2 + AMBIENT
            part[shown] = away[shown]
            image[top:low, left:right_end][shown] = colour[rows, columns] * values[:, 8:11] * lit[:, None] * np.array([1.0, 0.82, 0.62])
    return Image.fromarray((np.clip(image, 0.0, 1.0) ** (1.0 / 2.2) * 255.0).astype(np.uint8))


def main():
    parser = argparse.ArgumentParser(description="Draw made things with their pictures and painted corners by the lantern's kind of light, without Blender and without the game: one row for each file, or one row for all of them together, one column for each turn of the eye.")
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--pictures", nargs="+", type=Path, required=True, help="folders that hold textures and normals")
    parser.add_argument("--turns", nargs="+", type=float, default=[90.0, 45.0, 150.0], help="degrees round the thing; 90 looks along -x at its front")
    parser.add_argument("--lift", type=float, default=18.0)
    parser.add_argument("--away", type=float, default=1.0)
    parser.add_argument("--size", type=int, default=600)
    parser.add_argument("--power", type=float, default=1.6)
    parser.add_argument("--at", type=float, nargs=3, help="look at this place, in metres with y up, and not at the middle")
    parser.add_argument("--angle", type=float, help="how wide the eye sees, in degrees")
    parser.add_argument("--together", action="store_true", help="draw all files as one thing")
    parser.add_argument("--dye", type=float, nargs=3, default=[1.0, 1.0, 1.0], help="the colour the game lays over the whole thing")
    parser.add_argument("--light-inside", type=float, nargs=3)
    args = parser.parse_args()
    things = [corners_of(path) for path in args.files]
    for _, corners in (part for parts in things for part in parts):
        corners[..., 8:11] *= args.dye
    if args.together:
        things = [[part for parts in things for part in parts]]
    sheet = Image.new("RGB", (args.size * len(args.turns), args.size * len(things)))
    for row, parts in enumerate(things):
        every = np.concatenate([corners[..., :3].reshape(-1, 3) for _, corners in parts])
        middle, reach = (every.min(axis=0) + every.max(axis=0)) / 2.0, np.linalg.norm(np.ptp(every, axis=0)) / 2.0
        middle = middle if args.at is None else np.array(args.at)
        for column, turn in enumerate(args.turns):
            y, p = math.radians(turn), math.radians(args.lift)
            toward = np.array([math.sin(y) * math.cos(p), math.sin(p), math.cos(y) * math.cos(p)])
            eye = middle + toward * args.away
            light = args.light_inside or eye + np.array([0.15, 0.25, 0.3])
            angle = args.angle or 2.1 * math.degrees(math.asin(min(reach / args.away, 0.9)))
            sheet.paste(drawn(parts, args.pictures, eye, middle, angle, light, args.size, args.power * (0.05 if args.light_inside else 1.0)), (column * args.size, row * args.size))
    sheet.save(args.out)


if __name__ == "__main__":
    main()
