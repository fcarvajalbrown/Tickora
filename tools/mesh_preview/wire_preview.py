import argparse
import math
import sys
from pathlib import Path

import numpy as np
import trimesh
from PIL import Image, ImageDraw

LINE = (215, 215, 215)
POLE = (230, 120, 70)
GROUND = (16, 16, 18)
MOST_AT_A_POLE = 12


def triangles_of(path):
    scene = trimesh.load(path, force="scene")
    corners = np.concatenate([mesh.vertices[mesh.faces] for mesh in scene.dump()])
    return np.stack([corners[..., 0], -corners[..., 2], corners[..., 1]], axis=-1)


def draw(triangles, yaw, pitch, size, culled, bounds=None):
    turn, lean = math.radians(yaw), math.radians(pitch)
    toward = np.array([math.sin(turn) * math.cos(lean), math.cos(turn) * math.cos(lean), math.sin(lean)])
    right = np.array([-math.cos(turn), math.sin(turn), 0.0])
    up = np.cross(right, toward)
    up = up if up[2] >= 0 else -up
    points = triangles.reshape(-1, 3) if bounds is None else bounds.reshape(-1, 3)
    centre = (points.min(axis=0) + points.max(axis=0)) / 2
    flat = (points - centre) @ np.stack([right, up], axis=1)
    middle = (flat.min(axis=0) + flat.max(axis=0)) / 2
    scale = 0.92 * size / max(*np.ptp(flat, axis=0), 1e-6)
    image = Image.new("RGB", (size * 2, size * 2), GROUND)
    pen = ImageDraw.Draw(image)
    normals = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
    shown = triangles[normals @ toward > 0] if culled else triangles
    placed = (shown - centre) @ np.stack([right, up], axis=1) - middle
    pixels = np.stack([size + placed[..., 0] * scale * 2, size - placed[..., 1] * scale * 2], axis=-1)
    for corners in pixels:
        pen.line([tuple(p) for p in (*corners, corners[0])], fill=LINE, width=2)
    keys, counts = np.unique(np.round(shown.reshape(-1, 3), 4), axis=0, return_counts=True)
    for key in keys[counts > MOST_AT_A_POLE]:
        x, y = (key - centre) @ np.stack([right, up], axis=1) - middle
        x, y = size + x * scale * 2, size - y * scale * 2
        pen.ellipse((x - 9, y - 9, x + 9, y + 9), outline=POLE, width=3)
    return image.resize((size, size), Image.Resampling.LANCZOS)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Draw the wireframes of two versions of GLB meshes side by side on the CPU, --before on the left and --after on the right, at the same scale. Orange rings mark points where more than twelve of the drawn triangles meet.")
    parser.add_argument("--before", type=Path, required=True, help="folder searched for NAME.glb")
    parser.add_argument("--after", type=Path, required=True, help="folder searched for NAME.glb")
    parser.add_argument("--view", action="append", required=True, help="NAME:YAW:PITCH in degrees, one row each; yaw 0 looks at the +y face. A fourth part, :front, leaves out the triangles that face away")
    parser.add_argument("--size", type=int, default=640)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)
    sheet = Image.new("RGB", (args.size * 2, args.size * len(args.view)), GROUND)
    for row, view in enumerate(args.view):
        name, yaw, pitch, *rest = view.split(":")
        versions = [triangles_of(next(folder.rglob(f"{name}.glb"))) for folder in (args.before, args.after)]
        for column, (triangles, label) in enumerate(zip(versions, ("before", "after"))):
            sheet.paste(draw(triangles, float(yaw), float(pitch), args.size, "front" in rest, versions[0]), (column * args.size, row * args.size))
            ImageDraw.Draw(sheet).text((column * args.size + 8, row * args.size + 8), f"{name}  {label}  {len(triangles)} triangles", fill=(255, 255, 255))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out)
    print(args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
