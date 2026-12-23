import argparse
import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent))
import build_surface
import meshkit

ROOT = build_surface.ROOT
VIEWS = ROOT / "specs" / "mine" / "surface" / "views.json"
FLAT = {"glass": (160, 170, 160), "void": (0, 0, 0)}
NEAR = 0.1
SUN = np.array([-0.45, 0.55, 0.70]) / np.linalg.norm([-0.45, 0.55, 0.70])


def textures():
    found = {}
    for folder in ("mine", "surface"):
        for path in sorted((ROOT / "assets" / "gen" / folder / "textures").glob("*.png")):
            found[path.stem] = np.asarray(Image.open(path).convert("RGB"), dtype=np.float32)
    for name, colour in FLAT.items():
        found.setdefault(name, np.full((1, 1, 3), colour, dtype=np.float32))
    return found


def scene():
    specs = build_surface.build_interior.load_pieces(build_surface.SPEC)
    pieces = build_surface.built_pieces()
    mapped = {}
    for name, groups in pieces.items():
        tile, axes = specs[name].get("uv_tile", meshkit.UV_TILE_METRES), specs[name].get("uv_axes")
        merged = meshkit.Mesh()
        for group in groups.values():
            merged.include(group)
        mapped[name] = [(material, triangles, meshkit.box_uv(triangles, tile, axes)) for material, triangles in merged.merged().items()]
    placed = []
    for row in build_surface.placed_rows():
        turn = meshkit.rotation_z(math.radians(row["yaw"]))
        placed.append((row["piece"], [(material, triangles @ turn.T + np.array(row["at"]), uv) for material, triangles, uv in mapped[row["piece"]]]))
    return placed


def camera(view):
    yaw, pitch = -math.radians(view["yaw"]), math.radians(view["pitch"])
    ahead = np.array([math.cos(yaw) * math.cos(pitch), math.sin(yaw) * math.cos(pitch), math.sin(pitch)])
    right = np.array([math.sin(yaw), -math.cos(yaw), 0.0])
    x, east, z = view["eye"]
    return np.array([x, -east, z]), np.stack([right, np.cross(right, ahead), ahead])


def clipped(points, uv):
    kept = []
    for index in range(len(points)):
        here, there = index, (index + 1) % len(points)
        inside, after = points[here][2] >= NEAR, points[there][2] >= NEAR
        if inside:
            kept.append((points[here], uv[here]))
        if inside != after:
            t = (NEAR - points[here][2]) / (points[there][2] - points[here][2])
            kept.append((points[here] + (points[there] - points[here]) * t, uv[here] + (uv[there] - uv[here]) * t))
    return [(np.array([kept[0][0], kept[k][0], kept[k + 1][0]]), np.array([kept[0][1], kept[k][1], kept[k + 1][1]])) for k in range(1, len(kept) - 1)]


def in_view(corners, tangent, aspect):
    x, y, z = corners[:, 0], corners[:, 1], corners[:, 2]
    wide, high = z * tangent, z * tangent / aspect
    return not (np.all(z < NEAR) or np.all(x > wide) or np.all(x < -wide) or np.all(y > high) or np.all(y < -high))


def draw(placed, images, view, spec):
    width, height = spec["size"]
    tangent = math.tan(math.radians(spec["fov"]) / 2)
    focal = width / 2 / tangent
    eye, axes = camera(view)
    picture = np.tile(np.array(spec["sky"], dtype=np.float32) * 1.6, (height, width, 1))
    depth = np.zeros((height, width), dtype=np.float32)
    counted = 0
    for _, meshes in placed:
        cloud = np.concatenate([triangles.reshape(-1, 3) for _, triangles, _ in meshes])
        low, high = cloud.min(axis=0), cloud.max(axis=0)
        corners = np.array([[x, y, z] for x in (low[0], high[0]) for y in (low[1], high[1]) for z in (low[2], high[2])])
        if not in_view((corners - eye) @ axes.T, tangent, width / height):
            continue
        counted += sum(len(triangles) for _, triangles, _ in meshes)
        for material, triangles, uvs in meshes:
            texture = images[material]
            normals = meshkit.face_normals(triangles)
            facing = np.einsum("ij,ij->i", normals, eye - triangles[:, 0]) > 0
            for normal, triangle, uv in zip(normals[facing], (triangles[facing] - eye) @ axes.T, uvs[facing]):
                if np.all(triangle[:, 2] < NEAR):
                    continue
                shade = 0.62 + 0.55 * max(float(normal @ SUN), 0.0) + 0.18 * float(normal[2])
                shade = 1.5 if material in ("ember", "pane") else shade
                for points, coords in clipped(triangle, uv):
                    fill(picture, depth, points, coords, texture, shade, focal)
    return Image.fromarray(np.clip(picture, 0, 255).astype(np.uint8)), counted


def fill(picture, depth, points, coords, texture, shade, focal):
    height, width = depth.shape
    inverse = 1.0 / points[:, 2]
    px, py = width / 2 + points[:, 0] * focal * inverse, height / 2 - points[:, 1] * focal * inverse
    x0, x1 = max(int(px.min()), 0), min(int(px.max()) + 1, width - 1)
    y0, y1 = max(int(py.min()), 0), min(int(py.max()) + 1, height - 1)
    area = (px[1] - px[0]) * (py[2] - py[0]) - (px[2] - px[0]) * (py[1] - py[0])
    if x1 < x0 or y1 < y0 or abs(area) < 1e-9:
        return
    gx, gy = np.arange(x0, x1 + 1)[None, :] + 0.5, np.arange(y0, y1 + 1)[:, None] + 0.5
    w1 = ((gx - px[0]) * (py[2] - py[0]) - (px[2] - px[0]) * (gy - py[0])) / area
    w2 = ((px[1] - px[0]) * (gy - py[0]) - (gx - px[0]) * (py[1] - py[0])) / area
    w0 = 1 - w1 - w2
    near = w0 * inverse[0] + w1 * inverse[1] + w2 * inverse[2]
    region = depth[y0:y1 + 1, x0:x1 + 1]
    hit = (w0 >= 0) & (w1 >= 0) & (w2 >= 0) & (near > region)
    if not hit.any():
        return
    region[hit] = near[hit]
    u, v = ((w0 * coords[0, k] * inverse[0] + w1 * coords[1, k] * inverse[1] + w2 * coords[2, k] * inverse[2])[hit] / near[hit] for k in (0, 1))
    rows, columns = texture.shape[:2]
    picture[y0:y1 + 1, x0:x1 + 1][hit] = texture[(np.floor(v * rows).astype(int)) % rows, (np.floor(u * columns).astype(int)) % columns] * shade * 1.35


def main(argv=None):
    parser = argparse.ArgumentParser(description="Draw the assembled surface kit on the CPU from the eye points in views.json, textured and evenly lit, and report the triangles of the pieces in each view.")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--view", action="append")
    args = parser.parse_args(argv)
    spec = json.loads(VIEWS.read_text(encoding="utf-8"))
    placed, images = scene(), textures()
    args.out.mkdir(parents=True, exist_ok=True)
    for name in args.view or spec["views"]:
        picture, counted = draw(placed, images, spec["views"][name], spec)
        ImageDraw.Draw(picture).text((8, 6), f"{name}  {counted} triangles", fill=(255, 255, 255))
        picture.save(args.out / f"{name}.png")
        print(f"{name:14s} {counted:6d} triangles")
    return 0


if __name__ == "__main__":
    sys.exit(main())
