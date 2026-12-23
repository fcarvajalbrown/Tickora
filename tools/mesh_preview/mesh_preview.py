import argparse
import math
import sys
from pathlib import Path

import numpy as np
import trimesh
from PIL import Image, ImageDraw


def load(paths, textures):
    found = []
    for path in paths:
        scene = trimesh.load(path, force="scene")
        for geometry in scene.dump():
            name = geometry.visual.material.name
            texture = textures / f"{name}.png" if textures else None
            if texture and texture.is_file():
                colour = np.asarray(Image.open(texture).convert("RGB"), dtype=np.float32).mean(axis=(0, 1))
            else:
                colour = np.array({"flame": (255, 190, 80), "lamp": (80, 220, 90), "void": (0, 0, 0)}.get(name, (150, 150, 150)), dtype=np.float32)
            corners = geometry.vertices[geometry.faces]
            found.append((np.stack([corners[..., 0], -corners[..., 2], corners[..., 1]], axis=-1), colour))
    return found


def render(parts, yaw, pitch, size):
    y, p = math.radians(yaw), math.radians(pitch)
    toward = np.array([math.sin(y) * math.cos(p), math.cos(y) * math.cos(p), math.sin(p)])
    right = np.array([-math.cos(y), math.sin(y), 0.0])
    up = np.cross(right, toward)
    if up[2] < 0:
        up = -up
    every = np.concatenate([t.reshape(-1, 3) for t, _ in parts])
    centre = (every.min(axis=0) + every.max(axis=0)) / 2
    flat = (every - centre) @ np.stack([right, up], axis=1)
    scale = 0.92 * size / max(np.ptp(flat[:, 0]), np.ptp(flat[:, 1]), 1e-6)
    image = np.zeros((size, size, 3), dtype=np.float32) + 28.0
    depth = np.full((size, size), -np.inf, dtype=np.float32)
    light = toward + 0.6 * up + 0.5 * right
    light /= np.linalg.norm(light)
    for triangles, colour in parts:
        for triangle in triangles - centre:
            normal = np.cross(triangle[1] - triangle[0], triangle[2] - triangle[0])
            length = np.linalg.norm(normal)
            if length == 0 or normal @ toward <= 0:
                continue
            shade = 0.3 + 0.9 * max(float(normal @ light) / length, 0.0)
            px = size / 2 + (triangle @ right) * scale
            py = size / 2 - (triangle @ up) * scale
            pz = triangle @ toward
            x0, x1 = max(int(px.min()), 0), min(int(px.max()) + 1, size - 1)
            y0, y1 = max(int(py.min()), 0), min(int(py.max()) + 1, size - 1)
            if x1 < x0 or y1 < y0:
                continue
            gx, gy = np.meshgrid(np.arange(x0, x1 + 1) + 0.5, np.arange(y0, y1 + 1) + 0.5)
            area = (px[1] - px[0]) * (py[2] - py[0]) - (px[2] - px[0]) * (py[1] - py[0])
            if abs(area) < 1e-9:
                continue
            w1 = ((gx - px[0]) * (py[2] - py[0]) - (px[2] - px[0]) * (gy - py[0])) / area
            w2 = ((px[1] - px[0]) * (gy - py[0]) - (gx - px[0]) * (py[1] - py[0])) / area
            w0 = 1 - w1 - w2
            z = w0 * pz[0] + w1 * pz[1] + w2 * pz[2]
            region = depth[y0 : y1 + 1, x0 : x1 + 1]
            hit = (w0 >= 0) & (w1 >= 0) & (w2 >= 0) & (z > region)
            region[hit] = z[hit]
            image[y0 : y1 + 1, x0 : x1 + 1][hit] = np.clip(colour * shade * 1.5, 0, 255)
    return Image.fromarray(image.astype(np.uint8))


def main(argv=None):
    parser = argparse.ArgumentParser(description="Draw GLB meshes on the CPU, several angles per row, to judge shapes without the GPU. Each --row is a comma-separated list of GLBs drawn together.")
    parser.add_argument("--row", action="append", required=True)
    parser.add_argument("--textures", type=Path)
    parser.add_argument("--views", nargs="+", default=["0:10", "40:25", "90:10", "180:20"], help="yaw:pitch in degrees; yaw 0 looks at the meshkit +y face")
    parser.add_argument("--size", type=int, default=400)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)
    sheet = Image.new("RGB", (args.size * len(args.views), args.size * len(args.row)))
    for row, names in enumerate(args.row):
        parts = load(names.split(","), args.textures)
        for column, view in enumerate(args.views):
            yaw, pitch = (float(v) for v in view.split(":"))
            sheet.paste(render(parts, yaw, pitch, args.size), (column * args.size, row * args.size))
        ImageDraw.Draw(sheet).text((6, row * args.size + 6), Path(names.split(",")[0]).stem, fill=(255, 255, 255))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out)
    print(args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
