import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "scan_import"))
import glb
import scan_import
import wall_check
import walls

SPEC = json.loads((ROOT / "specs/mine/scans.json").read_text(encoding="utf-8"))


def post(height=4.0, half=0.1, at=(0.0, 0.0)):
    ring = np.array([[-half, -half], [half, -half], [half, half], [-half, half]])
    faces = []
    for index in range(4):
        (x0, z0), (x1, z1) = ring[index], ring[(index + 1) % 4]
        a, b = (x0, 0.0, z0), (x1, 0.0, z1)
        c, d = (x1, height, z1), (x0, height, z0)
        faces += [[a, c, b], [a, d, c]]
    points = np.array(faces) + np.array([at[0], 0.0, at[1]])
    flat = glb.unit(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]))
    return np.concatenate([points, np.repeat(flat[:, None], 3, axis=1), points[..., [0, 1]]], axis=-1)


def open_edges(corners):
    _, faces = scan_import.points_of(corners)
    edges = [(face[side], face[(side + 1) % 3]) for face in faces.tolist() for side in range(3)]
    return sum((b, a) not in set(edges) for a, b in edges)


class ScanImportTest(unittest.TestCase):
    def test_the_holes_a_cut_leaves_are_shut_and_face_outwards(self):
        standing = scan_import.placed(post(), {"stand": True, "keep_cm": [60, 265], "thick_cm": 20})
        self.assertGreater(open_edges(standing), 0)
        whole = scan_import.closed(standing)
        self.assertEqual(open_edges(whole), 0)
        lids = whole[len(standing):]
        self.assertEqual({tuple(normal) for normal in lids[..., 3:6].reshape(-1, 3).round(6) + 0.0}, {(0.0, 1.0, 0.0), (0.0, -1.0, 0.0)})
        volume = (whole[:, 0, :3] * np.cross(whole[:, 1, :3], whole[:, 2, :3])).sum() / 6.0
        self.assertAlmostEqual(volume, 0.2 * 0.2 * 2.05)

    @unittest.skipUnless(importlib.util.find_spec("pymeshlab"), "pymeshlab is not installed")
    def test_triangles_go_and_the_skin_stays_in_place(self):
        line = np.linspace(0.0, 1.0, 21)
        grid = np.stack(np.meshgrid(line, line, indexing="ij"), axis=-1)
        flat = np.concatenate([grid, 0.1 * np.sin(6.0 * grid[..., :1]), np.zeros_like(grid), np.ones_like(grid[..., :1]), grid], axis=-1)
        a, b, c, d = flat[:-1, :-1], flat[1:, :-1], flat[1:, 1:], flat[:-1, 1:]
        sheet = np.concatenate([np.stack([a, b, c], axis=2), np.stack([a, c, d], axis=2)]).reshape(-1, 3, 8)
        small = scan_import.reduced(sheet, 100)
        self.assertLessEqual(len(small), 110)
        np.testing.assert_allclose(small[..., 6:8], small[..., :2], atol=0.03)
        np.testing.assert_allclose(np.linalg.norm(small[..., 3:6], axis=-1), 1.0, atol=1e-6)

    def test_a_picture_larger_than_asked_is_made_smaller_and_another_is_copied(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "skin.jpg"
            Image.new("RGB", (64, 64), (128, 200, 128)).save(source)
            for role in ("color", "bumps"):
                scan_import.put_picture(source, Path(folder) / role / "small.jpg", role, 32)
                with Image.open(Path(folder) / role / "small.jpg") as made:
                    self.assertEqual(made.size, (32, 32))
            scan_import.put_picture(source, Path(folder) / "same.jpg", "color", 64)
            self.assertEqual((Path(folder) / "same.jpg").read_bytes(), source.read_bytes())

    def test_a_second_run_leaves_what_is_there_and_an_unknown_name_is_told(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            root = Path(folder)
            (root / "post.glb").write_bytes(glb.written("post", {"wood": post()}))
            spec = {"source_root": ".", "out": "made", "levels": [""], "pictures": {}, "pieces": {"pole": {"file": "post.glb", "part": "post", "picture": "wood", "triangles": [8]}}}
            (root / "spec.json").write_text(json.dumps(spec), encoding="utf-8")
            made = root / "made" / "meshes" / "pole.glb"
            made.parent.mkdir(parents=True)
            (root / "made" / "materials").mkdir()
            (root / "made" / "materials" / "wood.material.json").write_text("{}", encoding="utf-8")
            order = ["--spec", str(root / "spec.json"), "--root", folder, "--only", "pole"]
            scan_import.main(order)
            self.assertEqual(len(glb.Source(made).corners()), 8)
            made.write_bytes(b"kept")
            scan_import.main(order)
            self.assertEqual(made.read_bytes(), b"kept")
            with self.assertRaises(SystemExit):
                scan_import.main([*order[:-1], "poles"])

    def test_a_written_model_reads_back_the_same(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "post.glb"
            path.write_bytes(glb.written("post", {"wood": post()}))
            read = glb.Source(path).corners("post")
            with self.assertRaises(ValueError):
                glb.Source(path).corners("plank")
        np.testing.assert_allclose(read, post(), atol=1e-5)

    def test_a_file_cannot_name_a_picture_outside_its_folder(self):
        for uri in ("../a.jpg", "%2e%2e/a.jpg", "C:/a.jpg", "/a.jpg"):
            with self.subTest(uri=uri), self.assertRaises(ValueError):
                glb.inside(Path("folder"), uri)

    def test_a_cut_keeps_the_part_between_and_makes_no_corner_beyond(self):
        cut = scan_import.clipped(scan_import.clipped(post(), 1, 1.0, True), 1, 2.5, False)
        low, high = scan_import.box(cut)
        self.assertAlmostEqual(low[1], 1.0)
        self.assertAlmostEqual(high[1], 2.5)
        sides = np.linalg.norm(np.cross(cut[:, 1, :3] - cut[:, 0, :3], cut[:, 2, :3] - cut[:, 0, :3]), axis=1).sum() / 2.0
        self.assertAlmostEqual(sides, 4 * 0.2 * 1.5)
        np.testing.assert_allclose(cut[..., 7], cut[..., 1], atol=1e-9)

    def test_loose_parts_are_told_apart(self):
        found = scan_import.islands(np.concatenate([post(at=(2.0, 0.0)), post(at=(-2.0, 0.0))]))
        self.assertEqual([len(island) for island in found], [8, 8])
        self.assertLess(scan_import.box(found[0])[1][0], 0.0)

    def test_a_post_stands_and_a_cap_lies_at_the_size_asked(self):
        standing = scan_import.placed(post(at=(3.0, 1.0)), {"stand": True, "keep_cm": [60, 265], "thick_cm": 22, "foot_cm": -3})
        low, high = scan_import.box(standing)
        np.testing.assert_allclose(low, [-0.11, -0.03, -0.11], atol=1e-9)
        np.testing.assert_allclose(high, [0.11, 2.02, 0.11], atol=1e-9)
        lying = scan_import.placed(post(), {"stand": True, "keep_cm": [20, 324], "thick_cm": 19, "lay": True})
        low, high = scan_import.box(lying)
        np.testing.assert_allclose(low, [-0.095, 0.0, -1.52], atol=1e-9)
        np.testing.assert_allclose(high, [0.095, 0.19, 1.52], atol=1e-9)

    def test_every_level_of_every_piece_has_fewer_triangles_than_the_one_before(self):
        for name, piece in SPEC["pieces"].items():
            self.assertEqual(piece["triangles"], sorted(piece["triangles"], reverse=True), name)
            self.assertEqual(len(piece["triangles"]), len(SPEC["levels"]), name)
            self.assertIn(piece["picture"], SPEC["pictures"], name)


def rocks():
    rng = np.random.default_rng(7)
    return {rock: walls.relief(gaussian_filter(rng.normal(size=(256, 256)), 6.0, mode="wrap")) for rock in walls.ROCKS}


class WallTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.entry = SPEC["walls"]
        cls.fields = walls.depth_fields(cls.entry, rocks())
        cls.places = walls.borders(cls.entry, cls.fields[0])
        cls.near = {kind: wall_check.pieces(cls.entry, kind, cls.fields, cls.places, 0) for kind in cls.entry["kinds"]}

    def made(self, kind, index, level):
        return walls.wall(self.entry, self.entry["kinds"][kind], self.fields[level], self.places, index, *self.entry["grid"][level])

    def test_height_and_slope_run_on_across_every_joint(self):
        for kind in self.entry["kinds"]:
            for level in range(3):
                pieces = self.near[kind] if level == 0 else wall_check.pieces(self.entry, kind, self.fields, self.places, level)
                found = wall_check.joints(pieces)
                with self.subTest(kind=kind, level=level):
                    self.assertLess(found["height_step_cm"], 1e-9)
                    self.assertLess(found["normal_step"], 1e-9)
                    self.assertLess(found["turn_at_joint"], 1.5 * found["turn_inside"])
                    self.assertGreater(found["steepness_near_joint"], 0.8 * found["steepness_in_middle"])

    def test_the_border_lies_on_the_plane_so_corners_close_and_kinds_and_levels_meet(self):
        for kind in self.entry["kinds"]:
            for level in range(3):
                points = np.concatenate(list(self.made(kind, 3, level).values()))[..., :3].reshape(-1, 3)
                border = points[np.abs(np.abs(points[:, 2]) - 1.5) < 1e-6]
                self.assertLess(np.abs(border[:, 0]).max(), 1e-9)
                self.assertEqual((border[:, 1].min(), border[:, 1].max()), (0.0, 2.5))

    def test_no_two_walls_of_a_kind_look_alike(self):
        for kind, pieces in self.near.items():
            found = wall_check.likeness([wall_check.depth_map(piece) for piece in pieces])
            with self.subTest(kind=kind):
                self.assertLess(found["most_alike"], 0.5)
                self.assertLess(found["usual"], 0.2)
                self.assertLess(found["stones_seen_in_another"], 0.3)

    def test_the_likeness_check_knows_the_same_wall_again(self):
        depth = wall_check.depth_map(self.near["coal_two_sides"][0])
        found = wall_check.likeness([depth, np.roll(depth, 9, axis=1)])
        self.assertGreater(found["stones_seen_in_another"], 0.5)

    def test_every_wall_is_whole_faces_the_tunnel_and_keeps_its_count(self):
        for kind in self.entry["kinds"]:
            for index, level in ((0, 0), (5, 1), (7, 2), (11, 2)):
                layers = self.made(kind, index, level)
                wall = np.concatenate(list(layers.values()))
                columns, rows = self.entry["grid"][level]
                with self.subTest(kind=kind, index=index, level=level):
                    self.assertEqual(set(layers), set(walls.LAYERS))
                    self.assertEqual(len(wall), 2 * columns * rows)
                    self.assertEqual(self.loose_inside(wall), 0)
                    flat = np.cross(wall[:, 1, :3] - wall[:, 0, :3], wall[:, 2, :3] - wall[:, 0, :3])
                    self.assertTrue((flat[:, 0] > 0.0).all())
                    self.assertTrue(((wall[..., 3:6] * flat[:, None]).sum(axis=-1) > 0.0).all())

    def loose_inside(self, wall):
        points, faces = scan_import.points_of(wall)
        edges = {(face[side], face[(side + 1) % 3]) for face in faces.tolist() for side in range(3)}
        rim = points[sorted({end for edge in edges if edge[::-1] not in edges for end in edge})]
        outline = np.stack([np.abs(np.abs(rim[:, 2]) - 1.5), np.abs(rim[:, 1]), np.abs(rim[:, 1] - 2.5)])
        return int((outline.min(axis=0) > 1e-4).sum())

    def test_no_wall_reaches_the_player_or_opens_a_gap_at_floor_and_roof(self):
        for kind, pieces in self.near.items():
            for piece in pieces:
                depth, up = piece["points"][..., 0], piece["points"][..., 1]
                self.assertLessEqual(depth.max(), 10.0, kind)
                self.assertGreaterEqual(depth[(up < 1e-6) | (up > 214.0)].min(), -1e-9, kind)

    def test_the_picture_lies_as_large_as_the_rock_it_was_pressed_from(self):
        wall = np.concatenate(list(self.made("coal_two_sides", 4, 0).values()))
        flat = [np.abs(np.linalg.det(side[:, 1:] - side[:, :1])) for side in (wall[..., [2, 1]], wall[..., 6:8])]
        np.testing.assert_allclose(flat[1] * 9.0, flat[0], rtol=1e-6)

    def test_all_walls_show_the_same_picture_at_the_border(self):
        def border(index):
            wall = np.concatenate(list(self.made("coal_two_sides", index, 0).values())).reshape(-1, 8)
            return {tuple(corner) for corner in np.round(np.column_stack([wall[:, 1], np.modf(wall[:, 6:8] + 9.0)[0]])[np.abs(np.abs(wall[:, 2]) - 1.5) < 1e-6], 5)}

        self.assertEqual(border(0), border(7))

    def test_a_cut_keeps_away_from_what_differs(self):
        shared, own = np.zeros((20, 8)), np.ones((20, 8))
        own[:, 4] = 0.0
        self.assertEqual(set(walls.least_seen_cut(shared, own, 2, 6)), {4})

    def test_every_piece_has_its_own_part_of_each_rock(self):
        kind = self.entry["kinds"]["coal_two_sides"]
        self.assertLessEqual(self.entry["pieces"], walls.POSES)
        for rock in walls.ROCKS:
            laid = {(place["y"], place["turned"], place["mirrored"]) for place in (walls.poses(kind, index)[rock] for index in range(self.entry["pieces"]))}
            self.assertEqual(len(laid), self.entry["pieces"], rock)

    def test_no_piece_comes_back_on_the_same_side_within_33_m_or_across_within_15(self):
        order, count = self.entry["order"], self.entry["pieces"]
        for down, right in ((1, 0), (0, 1)):
            here = walls.piece_at(order, count, 0, 0, 0)
            for tiles in range(1, 12):
                self.assertNotEqual(walls.piece_at(order, count, down * tiles, right * tiles, 0), here)
            for tiles in range(-5, 6):
                self.assertNotEqual(walls.piece_at(order, count, down * tiles, right * tiles, 2), here)
        for side in (1, 3):
            self.assertNotEqual(walls.piece_at(order, count, 0, 0, side), walls.piece_at(order, count, 0, 0, 0))

    def test_a_wall_set_says_where_its_picture_lies(self):
        for kind in self.entry["kinds"]:
            told = scan_import.wall_set(SPEC, kind)
            self.assertEqual(told["texture_step"], 0.0)
            self.assertEqual(len(told["pieces"]), self.entry["pieces"])
            self.assertEqual({len(levels) for levels in told["pieces"]}, {3})

    def test_a_build_makes_two_sets_of_pictures_and_goes_on_where_it_stopped(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
            root, out = Path(folder), Path(folder) / "made"
            for rock, height in rocks().items():
                (root / rock).mkdir()
                grey = Image.fromarray((height * 255.0).astype(np.uint8)).resize((walls.FIELD_SIZE, walls.FIELD_SIZE))
                for role in ("Color", "Roughness", "Displacement", "NormalGL"):
                    grey.convert("RGB").save(root / rock / f"{rock}_{role}.png")
            entry = {**self.entry, "coal": "coal", "shale": "shale", "grid": [[16, 13]], "pieces": 2, "kinds": {"plain": self.entry["kinds"]["coal_two_sides"]}}
            spec = {"levels": [""], "walls": entry}
            scan_import.build_walls(spec, ROOT, root, out, 64, False)
            self.assertEqual(len(list((out / "textures").iterdir())), 4)
            self.assertEqual({path.name.split(".")[0] for path in (out / "materials").iterdir()}, set(walls.LAYERS))
            told = json.loads((out / "walls" / "plain.json").read_text(encoding="utf-8"))
            first, second = (out / "meshes" / f"{levels[0]}.glb" for levels in told["pieces"])
            self.assertEqual(len(glb.Source(second).corners()), 416)
            first.write_bytes(b"kept")
            second.unlink()
            scan_import.build_walls(spec, ROOT, root, out, 64, False)
            self.assertEqual(first.read_bytes(), b"kept")
            self.assertTrue(second.exists())

    def test_bumps_that_became_shape_leave_the_bump_picture(self):
        turns = np.arange(256) / 256 * 2.0 * np.pi
        slope = np.broadcast_to(0.3 * np.sin(turns), (256, 256))
        vectors = glb.unit(np.stack([slope, np.zeros_like(slope), np.ones_like(slope)], axis=-1))
        left = walls.fine_only(vectors * 0.5 + 0.5, 4.0) * 2.0 - 1.0
        self.assertLess(np.abs(left[..., 0]).max(), 0.02)


if __name__ == "__main__":
    unittest.main()
