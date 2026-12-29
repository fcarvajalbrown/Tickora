import argparse
import json
import shutil
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import grime
import material_file
import surface_bake
import walls

SAME_POINT = 5
BORDER_WEIGHT = 4.0
LAID = np.array([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]])
UP = 1


def points_of(corners):
    points, order = np.unique(np.round(corners[..., :3].reshape(-1, 3), SAME_POINT), axis=0, return_inverse=True)
    return points, order.reshape(-1, 3)


def labelled(corners):
    points, faces = points_of(corners)
    pairs = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]]])
    links = coo_matrix((np.ones(len(pairs)), (pairs[:, 0], pairs[:, 1])), shape=(len(points), len(points)))
    _, labels = connected_components(links, directed=False)
    return labels[faces[:, 0]]


def islands(corners):
    of_face = labelled(corners)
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
        kept.append(np.array([[ring[0], ring[i], ring[i + 1]] for i in range(1, len(ring) - 1)]).reshape(-1, 3, corners.shape[-1]))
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


def as_obj(points, faces, uv):
    lines = ["mtllib whole.mtl", "usemtl skin"]
    lines += [f"v {x!r} {y!r} {z!r}" for x, y, z in points.tolist()]
    lines += [f"vt {u!r} {v!r}" for u, v in uv.tolist()]
    lines += [f"f {a + 1}/{3 * at + 1} {b + 1}/{3 * at + 2} {c + 1}/{3 * at + 3}" for at, (a, b, c) in enumerate(faces.tolist())]
    return "\n".join(lines) + "\n"


def reduced(corners, count):
    if len(corners) <= count:
        return corners
    import pymeshlab

    points, faces = points_of(corners)
    solid = (faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])
    corners, faces = corners[solid], faces[solid]
    meshes = pymeshlab.MeshSet(verbose=False)
    with tempfile.TemporaryDirectory() as folder:
        whole = Path(folder) / "whole.obj"
        whole.write_text(as_obj(points, faces, corners[..., 6:8].reshape(-1, 2)), encoding="ascii")
        whole.with_suffix(".mtl").write_text("newmtl skin\nmap_Kd skin.png\n", encoding="ascii")
        Image.new("RGB", (8, 8)).save(whole.with_name("skin.png"))
        meshes.load_new_mesh(str(whole))
    meshes.meshing_decimation_quadric_edge_collapse_with_texture(targetfacenum=count, preserveboundary=False, boundaryweight=BORDER_WEIGHT, preservenormal=True)
    small = meshes.current_mesh()
    order = small.face_matrix()
    if len(order) > count * 1.1:
        raise ValueError(f"would not go below {len(order)} triangles where {count} were asked for")
    uv = small.wedge_tex_coord_matrix().reshape(-1, 3, 2)
    at = small.vertex_matrix()[order]
    return with_normals(np.concatenate([at, np.zeros_like(at), uv], axis=-1), corners)


def closed(corners):
    points, faces = points_of(corners)
    start, end = (np.concatenate([corners[:, order[side]] for order in ((0, 1), (1, 2), (2, 0))]) for side in (0, 1))
    a, b = (np.concatenate([faces[:, order[side]] for order in ((0, 1), (1, 2), (2, 0))]) for side in (0, 1))
    alone = (a != b) & ~np.isin(a * len(points) + b, b * len(points) + a)
    if not alone.any():
        return corners
    start, end, a, b = start[alone], end[alone], a[alone], b[alone]
    links = coo_matrix((np.ones(len(a)), (a, b)), shape=(len(points), len(points)))
    rim = connected_components(links, directed=False)[1][a]
    lids = [corners]
    for hole in np.unique(rim):
        here, there = start[rim == hole], end[rim == hole]
        middle = (here + there) / 2.0
        middle[:, :3] = here[:, :3].mean(axis=0)
        lid = np.stack([there, here, middle], axis=1)
        facing = np.cross(lid[:, 1, :3] - lid[:, 0, :3], lid[:, 2, :3] - lid[:, 0, :3]).sum(axis=0)
        lid[..., 3:6] = glb.unit(facing)
        lids.append(lid)
    return np.concatenate(lids)


def with_normals(small, whole):
    size = float(np.linalg.norm(box(whole)[1] - box(whole)[0]))
    keys = [np.concatenate([mesh[..., :3], mesh[..., 6:8] * size], axis=-1).reshape(-1, 5) for mesh in (whole, small)]
    _, nearest = cKDTree(keys[0]).query(keys[1])
    normals = whole[..., 3:6].reshape(-1, 3)[nearest].reshape(-1, 3, 3)
    flat = glb.unit(np.cross(small[:, 1, :3] - small[:, 0, :3], small[:, 2, :3] - small[:, 0, :3]))[:, None, :]
    facing = (normals * flat).sum(axis=-1, keepdims=True) > 0.0
    small[..., 3:6] = np.where(facing, normals, flat)
    return small


def without_green(values):
    values = values.copy()
    values[..., 1] = np.minimum(values[..., 1], (values[..., 0] + values[..., 2]) / 2.0)
    return values


def put_picture(source, target, role, size, dead=False):
    with Image.open(source) as opened:
        wide = max(opened.size) > size
    if not wide and not dead:
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        return
    quality = None if target.suffix == ".png" else surface_bake.BUMP_QUALITY
    if role == "bumps":
        values = surface_bake.bumps(source, size)
    else:
        with Image.open(source) as opened:
            values = np.asarray(opened.convert("RGB").resize((min(size, opened.width), min(size, opened.height)), Image.Resampling.BOX), dtype=np.float32) / 255.0
        values = without_green(values) if dead else values
    surface_bake.saved(values, target, quality)


def put_pictures(out, name, source, material, size, dead=False):
    pictures, metal, rough = source.pictures(material)
    members = {"metal": float(metal), "rough": float(rough)}
    for role, folder, ending, member in (("color", "textures", "", "color_picture"), ("surface", "textures", "_surface", "surface_picture"), ("bumps", "normals", "", "bumps_picture")):
        if role not in pictures:
            continue
        served = f"{folder}/{name}{ending}{pictures[role].suffix.lower()}"
        put_picture(pictures[role], out / served, role, size, dead and role == "color")
        members[member] = served
    material_file.write(out, name, members)


def put_mesh(out, name, surfaces):
    path = out / "meshes" / f"{name}.glb"
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_suffix(".part")
    part.write_bytes(glb.written(name, surfaces))
    part.replace(path)
    print(f"{name}: {sum(len(corners) for corners in surfaces.values())} triangles", flush=True)


def material_there(out, name):
    return (out / "materials" / f"{name}.material.json").exists()


def import_pieces(spec, sources, out, only, largest, again):
    for name, piece in spec["pieces"].items():
        if only and name not in only:
            continue
        levels = [(name + ending, count) for ending, count in zip(spec["levels"], piece["triangles"]) if again or not (out / "meshes" / f"{name}{ending}.glb").exists()]
        if not levels:
            print(f"{name}: already there", flush=True)
            continue
        corners = glb.Source(sources / piece["file"]).corners(piece.get("part"))
        if "island" in piece:
            corners = islands(corners)[piece["island"]]
        corners = placed(corners, piece)
        for made, count in levels:
            small = reduced(corners, count)
            put_mesh(out, made, {piece["picture"]: closed(small) if piece.get("stand") else small})
    wanted = {piece["picture"] for name, piece in spec["pieces"].items() if not only or name in only}
    for name in sorted(wanted):
        if not again and material_there(out, name):
            continue
        entry = spec["pictures"][name]
        put_pictures(out, name, glb.Source(sources / entry["file"]), entry["material"], min(entry["size"], largest), entry.get("moss") == "dead")


def put_rock(entry, root, sources, out, rock, size, name=None):
    name = name or f"wall_{rock}"
    made = walls.skin(entry, root, sources, rock, size)
    surface_bake.saved(made["color"], out / "textures" / f"{name}.jpg", surface_bake.COLOUR_QUALITY)
    surface_bake.saved(made["surface"], out / "textures" / f"{name}_surface.jpg", surface_bake.COLOUR_QUALITY)
    surface_bake.saved(made["bumps"], out / "normals" / f"{name}.jpg", surface_bake.BUMP_QUALITY)
    material_file.write(out, name, {"color_picture": f"textures/{name}.jpg", "rough": 1.0, "surface_picture": f"textures/{name}_surface.jpg", "bumps_picture": f"normals/{name}.jpg"})


def wall_set(spec, kind):
    entry = spec["walls"]
    pieces = [[walls.piece_name(kind, index, ending) for ending in spec["levels"]] for index in range(entry["pieces"])]
    return {"format": "tickora-wall-set", "version": 0, "pieces": pieces, "order": entry["order"], "texture_step": entry["texture_step"]}


def put_wall_set(spec, kind, out):
    path = out / "walls" / f"{kind}.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(wall_set(spec, kind), indent=1) + "\n", encoding="utf-8", newline="\n")


def build_walls(spec, root, sources, out, largest, again):
    entry = spec["walls"]
    for rock in walls.ROCKS:
        if again or not material_there(out, f"wall_{rock}"):
            put_rock(entry, root, sources, out, rock, min(entry["size"], largest))
    for band in ("pale", "ochre"):
        surface_bake.share(out, f"wall_{band}", "wall_shale", root / entry[f"{band}_like"], 1.0)
    wanted = [(kind, index, level) for kind in entry["kinds"] for index in range(entry["pieces"]) for level in range(len(entry["grid"]))]
    if not again:
        wanted = [(kind, index, level) for kind, index, level in wanted if not (out / "meshes" / f"{walls.piece_name(kind, index, spec['levels'][level])}.glb").exists()]
    if wanted:
        fields = walls.depth_fields(entry, walls.heights(entry, sources))
        places = walls.borders(entry, fields[0])
        for kind, index, level in wanted:
            put_mesh(out, walls.piece_name(kind, index, spec["levels"][level]), grime.dusty_rock("wall", index, walls.wall(entry, entry["kinds"][kind], fields[level], places, index, *entry["grid"][level])))
    for kind in entry["kinds"]:
        put_wall_set(spec, kind, out)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Turn downloaded scans into game models at three levels of detail: takes one part of a file, cuts and places it, removes triangles, and writes plain GLBs with their pictures and material files beside them. Builds the tunnel walls from two scanned rock surfaces.")
    parser.add_argument("--spec", type=Path, required=True)
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--sources", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--out", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--largest", type=int, default=2048, help="no picture is wider than this, such as 1024")
    parser.add_argument("--only", nargs="*", help="names of the pieces to make; 'walls' for the tunnel walls")
    parser.add_argument("--again", action="store_true", help="also remake what is already there, as after a change to the list")
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    unknown = sorted(set(args.only or []) - {"walls", *spec["pieces"]})
    if unknown:
        parser.error(f"no piece is called {', '.join(unknown)}; there are walls, {', '.join(spec['pieces'])}")
    sources = args.sources or args.root / spec["source_root"]
    out = args.out or args.root / spec["out"]
    if not args.only or "walls" in args.only:
        build_walls(spec, args.root, sources, out, args.largest, args.again)
    if not args.only or set(args.only) - {"walls"}:
        import_pieces(spec, sources, out, args.only, args.largest, args.again)
    return 0


if __name__ == "__main__":
    sys.exit(main())
