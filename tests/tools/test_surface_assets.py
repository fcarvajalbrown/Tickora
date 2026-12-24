import csv
import json
import sys
import tempfile
import unittest
from collections import defaultdict
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
for tool in ("interior_kit", "meshkit", "check_mesh", "mesh_gate", "credits", "signs", "cc0_textures", "canonical_glb"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import build_credits
import build_interior
import build_surface
import canonical_glb
import check_mesh
import mesh_gate
import meshkit
import paint
import psx_bake
import surface

SPECS = ROOT / "specs" / "mine" / "surface"
OUT = ROOT / "assets" / "gen" / "surface"
MINE = ROOT / "assets" / "gen" / "mine"
CC0 = ROOT / "work" / "cc0"
COMMITTED_LIMIT = 3 * 1024 * 1024
PLACED_LIMIT = 18_000
UNTEXTURED = {"glass"}
EYE_HEIGHT = 1.7
BODY_HALF = 0.35
NEAR_CORNER = 0.14
BODY_HEIGHTS = (0.35, 1.8)
BODY_CLEARANCE = 0.30
ACCEPTED_CLEARANCE = {"room_shell": 0.22, "door_leaf_south": 0.22, "door_leaf_north": 0.27, "facade": 0.18}
WRITER_ROUNDING = 2e-6
TILE = 3.0
FLOOR = 5.0
WALKABLE = {
    -33: "234", -30: "234", -27: "3456", -24: "356", -21: "3", -18: "3", -15: "3", -12: "3", -9: "3",
}


def centre_areas():
    tiles = {(start, int(east) * TILE) for start, easts in WALKABLE.items() for east in easts}
    areas = []
    for x, east in sorted(tiles):
        for wide, deep in ((1, 1), (2, 1), (1, 2), (2, 2)):
            if all((x + TILE * i, east + TILE * j) in tiles for i in range(wide) for j in range(deep)):
                areas.append((x + BODY_HALF, x + TILE * wide - BODY_HALF, east + BODY_HALF, east + TILE * deep - BODY_HALF))
    return np.array(areas)


def clearances(points, areas):
    x, east = points[:, 0][:, None], -points[:, 1][:, None]
    away_x = np.maximum(np.maximum(areas[:, 0] - x, x - areas[:, 1]), 0.0)
    away_east = np.maximum(np.maximum(areas[:, 2] - east, east - areas[:, 3]), 0.0)
    return np.hypot(away_x, away_east).min(axis=1)


def heights_above_floor(points):
    return points[:, 2] - FLOOR + np.maximum(0.0, points[:, 0] + 12.0) * surface.SLOPE


def in_position_order(corners):
    triangles = corners.reshape(-1, 3, corners.shape[1])
    places = np.round(triangles[..., :3].astype(float), 4) + 0.0
    first = np.array([min(range(3), key=lambda k: tuple(place[k])) for place in places])
    turn = (first[:, None] + np.arange(3)) % 3
    triangles = np.take_along_axis(triangles, turn[..., None], axis=1)
    places = np.take_along_axis(places, turn[..., None], axis=1).reshape(len(places), -1)
    return triangles[np.lexsort(places.T)]


def decoded(data):
    document, start = canonical_glb.read_glb(data)
    binary = data[start:]

    def values(index):
        accessor = document["accessors"][index]
        view = document["bufferViews"][accessor["bufferView"]]
        kind = {5126: np.float32, 5123: np.uint16, 5125: np.uint32}[accessor["componentType"]]
        width = {"SCALAR": 1, "VEC2": 2, "VEC3": 3}[accessor["type"]]
        return np.frombuffer(binary, kind, accessor["count"] * width, view["byteOffset"]).reshape(-1, width)

    corners = {}
    for primitive in document["meshes"][0]["primitives"]:
        order = values(primitive["indices"])[:, 0]
        name = document["materials"][primitive["material"]]["name"]
        corners[name] = in_position_order(np.concatenate([values(primitive["attributes"][key])[order] for key in ("POSITION", "NORMAL", "TEXCOORD_0")], axis=1))
    pictures = [binary[view["byteOffset"]:view["byteOffset"] + view["byteLength"]] for view in (document["bufferViews"][image["bufferView"]] for image in document.get("images", []))]
    return document["materials"], pictures, corners


def sampled(triangle, spacing):
    longest = max(np.linalg.norm(triangle[k] - triangle[(k + 1) % 3]) for k in range(3))
    count = int(np.ceil(longest / spacing)) + 1
    u, v = np.meshgrid(np.linspace(0, 1, count), np.linspace(0, 1, count))
    inside = u + v <= 1.0 + 1e-9
    u, v = u[inside][:, None], v[inside][:, None]
    return triangle[0] * (1 - u - v) + triangle[1] * u + triangle[2] * v


def overlap_area(first, second):
    polygon = [tuple(point) for point in first]
    turn = np.sign((second[1][0] - second[0][0]) * (second[2][1] - second[0][1]) - (second[1][1] - second[0][1]) * (second[2][0] - second[0][0]))
    for k in range(3):
        a, b = second[k], second[(k + 1) % 3]
        side = [turn * ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) for p in polygon]
        clipped = []
        for i, here in enumerate(polygon):
            j = (i + 1) % len(polygon)
            if side[i] >= 0:
                clipped.append(here)
            if side[i] * side[j] < 0:
                t = side[i] / (side[i] - side[j])
                clipped.append((here[0] + (polygon[j][0] - here[0]) * t, here[1] + (polygon[j][1] - here[1]) * t))
        polygon = clipped
        if len(polygon) < 3:
            return 0.0
    return abs(meshkit.signed_area(polygon))


class SurfaceAssetsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.specs = build_interior.load_pieces(build_surface.SPEC)
        cls.pieces = build_surface.built_pieces()
        cls.rows = build_surface.placed_rows()
        cls.placed = build_surface.assembled(cls.rows, cls.pieces)
        cls.textures = json.loads((SPECS / "textures.json").read_text(encoding="utf-8"))

    def test_committed_meshes_and_layout_are_what_the_spec_builds(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            build_interior.build(build_surface.SPEC, out)
            built = sorted(path.relative_to(out).as_posix() for path in out.rglob("*") if path.is_file())
            committed = sorted(path.relative_to(OUT).as_posix() for path in [*(OUT / "meshes").iterdir(), OUT / "manifest.json", OUT / "layout.csv"])
            self.assertEqual(built, committed)
            for name in built:
                fresh, kept = (out / name).read_bytes(), (OUT / name).read_bytes()
                if name.endswith(".glb"):
                    self.assert_same_mesh(fresh, kept, name)
                else:
                    self.assertEqual(fresh, kept, name)

    def assert_same_mesh(self, fresh, kept, name):
        materials, pictures, corners = decoded(fresh)
        kept_materials, kept_pictures, kept_corners = decoded(kept)
        self.assertEqual((materials, pictures, list(corners)), (kept_materials, kept_pictures, list(kept_corners)), name)
        for material, rows in corners.items():
            self.assertEqual(rows.shape, kept_corners[material].shape, f"{name} {material}")
            self.assertLessEqual(float(np.abs(rows - kept_corners[material]).max()), WRITER_ROUNDING, f"{name} {material}")

    def test_every_mesh_passes_the_gate(self):
        for path in sorted((OUT / "meshes").glob("*.glb")):
            self.assertEqual(mesh_gate.failures(check_mesh.check(path), path.stem), [], path.name)

    def test_every_piece_keeps_to_its_triangle_budget_and_is_placed(self):
        used = {row["piece"] for row in self.rows}
        for name, groups in self.pieces.items():
            self.assertLessEqual(sum(mesh.triangle_count() for mesh in groups.values()), self.specs[name]["budget"], name)
            self.assertIn(name, used)

    def test_no_face_leans_exactly_between_two_texture_sides(self):
        for name, groups in self.pieces.items():
            if "uv_axes" in self.specs[name]:
                continue
            for group in groups.values():
                for material, triangles in group.merged().items():
                    sizes = np.sort(np.abs(meshkit.face_normals(triangles)), axis=1)
                    self.assertEqual(int(np.sum(sizes[:, 2] - sizes[:, 1] < 1e-5)), 0, f"{name} {material}")

    def test_the_whole_surface_drawn_at_once_stays_far_under_the_frame_limit(self):
        total = sum(len(triangles) for _, group in self.placed for triangles in group.values())
        self.assertLess(total, PLACED_LIMIT)

    def test_no_two_faces_of_the_assembled_surface_fight_for_the_same_plane(self):
        planes = defaultdict(list)
        for piece, group in self.placed:
            for triangles in group.values():
                for normal, triangle in zip(meshkit.face_normals(triangles), triangles):
                    buried = normal[2] < -0.99999 and triangle[:, 2].max() < FLOOR + 0.03
                    if np.abs(normal).max() > 0.99999 and not buried:
                        axis = int(np.abs(normal).argmax())
                        planes[(axis, normal[axis] > 0, round(float(triangle[:, axis].mean()), 3))].append((piece, np.delete(triangle, axis, axis=1)))
        clashes = set()
        for (axis, up, level), faces in planes.items():
            low = np.array([face.min(axis=0) for _, face in faces])
            high = np.array([face.max(axis=0) for _, face in faces])
            for index, (piece, face) in enumerate(faces):
                near = np.all((low[index + 1:] < high[index] - 1e-4) & (high[index + 1:] > low[index] + 1e-4), axis=1)
                for other in np.flatnonzero(near) + index + 1:
                    if overlap_area(face, faces[other][1]) > 1e-4:
                        clashes.add((piece, faces[other][0], "xyz"[axis], bool(up), level))
        self.assertEqual(sorted(clashes), [])

    def walked_pieces(self):
        anchors = build_interior.load(build_surface.SPEC, "placements")["anchors"]
        rows = [row for row in self.rows if not row["piece"].startswith("door_leaf")]
        rows += [{"piece": f"door_leaf_{side}", "at": anchors[f"door_{side}_open"]["at"], "yaw": anchors[f"door_{side}_open"]["yaw"]} for side in ("south", "north")]
        for piece, group in build_surface.assembled(rows, self.pieces):
            yield piece, np.concatenate([sampled(triangle, 0.05) for triangles in group.values() for triangle in triangles])

    def closest_between(self, low, high):
        areas, closest = centre_areas(), {}
        for piece, points in self.walked_pieces():
            heights = heights_above_floor(points)
            points = points[(heights > low) & (heights < high)]
            if len(points):
                closest[piece] = min(closest.get(piece, np.inf), float(clearances(points, areas).min()))
        return closest

    def test_nothing_reaches_the_eye_of_a_player_walking_the_plan(self):
        closest = self.closest_between(EYE_HEIGHT - 0.1, EYE_HEIGHT + 0.1)
        self.assertEqual({piece: away for piece, away in closest.items() if away < NEAR_CORNER}, {})

    def test_nothing_stands_inside_the_body_of_a_player_walking_the_plan(self):
        closest = self.closest_between(*BODY_HEIGHTS)
        self.assertEqual({piece: round(away, 3) for piece, away in closest.items() if away < ACCEPTED_CLEARANCE.get(piece, BODY_CLEARANCE)}, {})
        self.assertEqual({piece for piece in ACCEPTED_CLEARANCE if closest[piece] >= BODY_CLEARANCE}, set())

    def test_moss_is_painted_only_where_the_mossy_faces_show_it_once(self):
        faces = self.pieces["cutting_wall_moss"]["main"].merged()
        floor = surface.MOSS["floors"]["brick_moss_high"]
        shown = faces["cutting_brick"][faces["cutting_brick"][..., 1].min(axis=1) > -0.3]
        self.assertGreaterEqual(float(surface.above_stair(shown, floor).min()), surface.MOSS["top"])
        for material in surface.MOSS["floors"]:
            self.assertLess(float(surface.above_stair(faces[material], floor).max()), surface.WALL_TILE, material)

    def test_every_material_has_an_opaque_texture(self):
        manifest = json.loads((OUT / "manifest.json").read_text(encoding="utf-8"))
        used = {name for entry in manifest["meshes"].values() for name in entry["materials"]}
        own = {path.stem for path in (OUT / "textures").glob("*.png")}
        shared = {path.stem for path in (MINE / "textures").glob("*.png")}
        self.assertEqual(own, set(self.textures["materials"]))
        self.assertEqual(own & shared, set())
        self.assertEqual(own - used, set())
        self.assertEqual(used - own - shared, UNTEXTURED)
        for name, entry in self.textures["materials"].items():
            with Image.open(OUT / "textures" / f"{name}.png") as image:
                self.assertEqual((image.mode, list(image.size)), ("P", entry["size"]), name)
                self.assertNotIn("transparency", image.info, name)
                self.assertTrue(all(side & (side - 1) == 0 and side <= 1024 for side in image.size), name)

    def test_painted_textures_are_what_the_spec_paints(self):
        for name, entry in self.textures["materials"].items():
            if entry["kind"] in paint.PAINTED:
                self.assert_same_picture(OUT / "textures" / f"{name}.png", paint.paint(entry), name)

    def test_baked_textures_match_their_downloads_when_present(self):
        if not CC0.is_dir():
            self.skipTest("the raw downloads are not in work/")
        for name, entry in self.textures["materials"].items():
            if entry["kind"] in paint.BAKED:
                self.assert_same_picture(OUT / "textures" / f"{name}.png", paint.paint(entry, CC0), name)
            if "normal_size" in entry:
                self.assert_same_picture(OUT / "normals" / f"{name}.png", psx_bake.bake_normal(CC0 / entry["asset"], entry["normal_size"]), name)

    def assert_same_picture(self, path, expected, name):
        with Image.open(path) as image:
            self.assertTrue(np.array_equal(np.asarray(image.convert("RGB")), np.asarray(expected.convert("RGB"))), name)

    def test_material_table_matches_the_spec(self):
        table = json.loads((OUT / "textures" / "materials.json").read_text(encoding="utf-8"))
        self.assertEqual(table, {name: {key: entry[key] for key in ("size", "specular", "specular_power")} for name, entry in self.textures["materials"].items()})

    def test_every_downloaded_source_is_cc0_and_recorded(self):
        records = {row["asset"]: row for row in json.loads((SPECS / "cc0_textures.json").read_text(encoding="utf-8"))}
        self.assertEqual({entry["asset"] for entry in self.textures["materials"].values() if "asset" in entry}, set(records))
        self.assertEqual({row["licence"] for row in records.values()}, {"CC0 1.0"})

    def test_rack_lanterns_hang_on_the_hooks_that_are_not_empty(self):
        board = next(row for row in self.rows if row["piece"] == "lamp_hooks")
        hung = {(round(-row["at"][1], 2), round(row["at"][2], 2)) for row in self.rows if row["piece"] == "rack_lantern" and row["folder"] == "LampRoom"}
        hooks = {(round(e - board["at"][1], 2), round(z + board["at"][2], 2)) for row, column, e, z in surface.hooks() if (row, column) not in surface.EMPTY_HOOKS}
        self.assertEqual(hung, hooks)

    def test_layout_is_in_the_mine_grid_centimetres(self):
        with (OUT / "layout.csv").open(encoding="utf-8", newline="") as handle:
            rows = {row["piece"]: row for row in csv.DictReader(handle)}
        start, facade = rows["anchor_start"], rows["facade"]
        self.assertEqual((float(start["x_cm"]), float(start["y_cm"]), float(start["z_cm"]), float(start["yaw_deg"])), (-2550.0, 1950.0, 500.0, -90.0))
        self.assertAlmostEqual(float(facade["x_cm"]), -600.0, delta=0.5)
        self.assertEqual(float(facade["y_cm"]), 750.0)

    def test_credits_are_what_build_credits_writes_from_the_spec(self):
        spec = json.loads((SPECS / "credits.json").read_text(encoding="utf-8"))
        self.assertEqual((OUT / "CREDITS.md").read_text(encoding="utf-8"), build_credits.markdown(build_credits.build(spec, ROOT)))

    def test_committed_assets_stay_within_their_size_budget(self):
        self.assertLess(sum(path.stat().st_size for path in OUT.rglob("*") if path.is_file()), COMMITTED_LIMIT)


if __name__ == "__main__":
    unittest.main()
