import argparse
import json
import shutil
import sys
from pathlib import Path

import numpy as np
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import material_file
import surface_bake
import walls

SAME_POINT = 5
LAID = np.array([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]])
UP = 1


def points_of(corners):
    points, order = np.unique(np.round(corners[..., :3].reshape(-1, 3), SAME_POINT), axis=0, return_inverse=True)
    return points, order.reshape(-1, 3)


def islands(corners):
    points, faces = points_of(corners)
    pairs = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]]])
    links = coo_matrix((np.ones(len(pairs)), (pairs[:, 0], pairs[:, 1])), shape=(len(points), len(points)))
    _, labels = connected_components(links, directed=False)
    of_face = labels[faces[:, 0]]
    found = [corners[of_face == label] for label in np.unique(of_face)]
    return sorted(found, key=lambda island: tuple(np.round(island[..., :3].reshape(-1, 3).min(axis=0), SAME_POINT)))


def clipped(corners, axis, level, above):
    side = (corners[..., axis] - level) * (1.0 if above else -1.0)
    kept = [corners[(side >= 0.0).all(axis=1)]]
    for triangle, sides in zip(corners[(side >= 0.0).any(axis=1) & (side < 0.0).any(axis=1)], side[(side >= 0.0).any(axis=1) & (side < 0.0).any(axis=1)]):
        ring = []
        for index in range(3):
            here, there = triangle[index], triangle[(index + 1) % 3]
            a, b = sides[index], sides[(index + 1) % 3]
            if a >= 0.0:
                ring.append(here)
            if (a >= 0.0) != (b >= 0.0):
                ring.append(here + (there - here) * (a / (a - b)))
        kept.append(np.array([[ring[0], ring[i], ring[i + 1]] for i in range(1, len(ring) - 1)]).reshape(-1, 3, 8))
    cut = np.concatenate(kept)
    cut[..., 3:6] = glb.unit(cut[..., 3:6])
    return cut


def box(corners):
    points = corners[..., :3].reshape(-1, 3)
    return points.min(axis=0), points.max(axis=0)


def placed(corners, piece):
    corners = corners.copy()
    if piece.get("stand"):
        low, _ = box(corners)
        first, last = (low[UP] + value / 100.0 for value in piece["keep_cm"])
        corners = clipped(clipped(corners, UP, first, True), UP, last, False)
        low, high = box(corners)
        middle = (low + high) / 2.0
        middle[UP] = low[UP]
        corners[..., :3] -= middle
        thick = piece["thick_cm"] / 100.0 / max(high[0] - low[0], high[2] - low[2])
        corners[..., [0, 2]] *= thick
        corners[..., [3, 5]] /= thick
        corners[..., 3:6] = glb.unit(corners[..., 3:6])
        corners[..., UP] += piece.get("foot_cm", 0.0) / 100.0
    if piece.get("lay"):
        low, high = box(corners)
        corners[..., UP] -= (low[UP] + high[UP]) / 2.0
        corners[..., :3] = corners[..., :3] @ LAID.T
        corners[..., 3:6] = corners[..., 3:6] @ LAID.T
        corners[..., UP] -= box(corners)[0][UP]
    return corners


def reduced(corners, count):
    if len(corners) <= count:
        return corners
    import pymeshlab

    points, faces = points_of(corners)
    solid = (faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])
    corners, faces = corners[solid], faces[solid]
    meshes = pymeshlab.MeshSet(verbose=False)
    meshes.add_mesh(pymeshlab.Mesh(vertex_matrix=points, face_matrix=faces.astype(np.int32), w_tex_coords_matrix=corners[..., 6:8].reshape(-1, 2)))
    meshes.meshing_decimation_quadric_edge_collapse_with_texture(targetfacenum=count, preserveboundary=True, preservenormal=True)
    small = meshes.current_mesh()
    order = small.face_matrix()
    if len(order) > count * 1.1:
        raise ValueError(f"would not go below {len(order)} triangles where {count} were asked for")
    uv = small.wedge_tex_coord_matrix().reshape(-1, 3, 2)
    at = small.vertex_matrix()[order]
    return with_normals(np.concatenate([at, np.zeros_like(at), uv], axis=-1), corners)


def with_normals(small, whole):
    size = float(np.linalg.norm(box(whole)[1] - box(whole)[0]))
    keys = [np.concatenate([mesh[..., :3], mesh[..., 6:8] * size], axis=-1).reshape(-1, 5) for mesh in (whole, small)]
    _, nearest = cKDTree(keys[0]).query(keys[1])
    normals = whole[..., 3:6].reshape(-1, 3)[nearest].reshape(-1, 3, 3)
    flat = glb.unit(np.cross(small[:, 1, :3] - small[:, 0, :3], small[:, 2, :3] - small[:, 0, :3]))[:, None, :]
    facing = (normals * flat).sum(axis=-1, keepdims=True) > 0.0
    small[..., 3:6] = np.where(facing, normals, flat)
    return small


def put_pictures(out, name, source, material):
    pictures, metal, rough = source.pictures(material)
    members = {"metal": float(metal), "rough": float(rough)}
    for role, folder, ending, member in (("color", "textures", "", "color_picture"), ("surface", "textures", "_surface", "surface_picture"), ("bumps", "normals", "", "bumps_picture")):
        if role not in pictures:
            continue
        served = f"{folder}/{name}{ending}{pictures[role].suffix.lower()}"
        (out / folder).mkdir(parents=True, exist_ok=True)
        shutil.copyfile(pictures[role], out / served)
        members[member] = served
    material_file.write(out, name, members)


def put_mesh(out, name, surfaces):
    path = out / "meshes" / f"{name}.glb"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(glb.written(name, surfaces))
    print(f"{name}: {sum(len(corners) for corners in surfaces.values())} triangles", flush=True)


def import_pieces(spec, sources, out, only):
    for name, piece in spec["pieces"].items():
        if only and name not in only:
            continue
        corners = glb.Source(sources / piece["file"]).corners(piece.get("part"))
        if "island" in piece:
            corners = islands(corners)[piece["island"]]
        corners = placed(corners, piece)
        for ending, count in zip(spec["levels"], piece["triangles"]):
            put_mesh(out, name + ending, {piece["picture"]: reduced(corners, count)})
    wanted = {piece["picture"] for name, piece in spec["pieces"].items() if not only or name in only}
    for name in sorted(wanted):
        entry = spec["pictures"][name]
        put_pictures(out, name, glb.Source(sources / entry["file"]), entry["material"])


def build_walls(spec, root, sources, out, largest):
    entry = spec["walls"]
    size = min(entry["size"], largest)
    made = walls.blended(entry, root, sources, size)
    name = entry["picture"]
    surface_bake.saved(made["color"], out / "textures" / f"{name}.jpg", surface_bake.COLOUR_QUALITY)
    surface_bake.saved(made["surface"], out / "textures" / f"{name}_surface.jpg", surface_bake.COLOUR_QUALITY)
    surface_bake.saved(made["bumps"], out / "normals" / f"{name}.jpg", surface_bake.BUMP_QUALITY)
    for index, wall in enumerate(entry["names"]):
        for ending, (columns, rows) in zip(spec["levels"], entry["grid"]):
            put_mesh(out, wall + ending, {name: walls.wall(entry, made["height"], entry["seed"] + 1 + index, columns, rows)})
    material_file.write(out, name, {"color_picture": f"textures/{name}.jpg", "rough": 1.0, "surface_picture": f"textures/{name}_surface.jpg", "bumps_picture": f"normals/{name}.jpg"})


def main(argv=None):
    parser = argparse.ArgumentParser(description="Turn downloaded scans into game models at three levels of detail: takes one part of a file, cuts and places it, removes triangles, and writes plain GLBs with their pictures and material files beside them. Builds the tunnel walls from two scanned rock surfaces.")
    parser.add_argument("--spec", type=Path, required=True)
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--sources", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--out", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--largest", type=int, default=2048, help="the wall's pictures are no wider than this")
    parser.add_argument("--only", nargs="*", help="names of the pieces to make; 'walls' for the tunnel walls")
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    sources = args.sources or args.root / spec["source_root"]
    out = args.out or args.root / spec["out"]
    if not args.only or set(args.only) - {"walls"}:
        import_pieces(spec, sources, out, args.only)
    if not args.only or "walls" in args.only:
        build_walls(spec, args.root, sources, out, args.largest)
    return 0


if __name__ == "__main__":
    sys.exit(main())
