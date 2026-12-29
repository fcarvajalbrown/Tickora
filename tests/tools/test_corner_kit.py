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
import corner_kit
import glb
import scan_import
import shapes
import timber
import walls

SPEC = json.loads((ROOT / "specs/mine/look/corner.json").read_text(encoding="utf-8"))
SCANS = json.loads((ROOT / "specs/mine/scans.json").read_text(encoding="utf-8"))
RULES = SPEC["rules"]
PIECES = corner_kit.listed(SPEC)
HALF = walls.TILE_CM / 2.0


def of(kind):
    return [name for name, piece in PIECES.items() if piece[0] == kind]


def rock(seed):
    return walls.relief(gaussian_filter(np.random.default_rng(seed).normal(size=(256, 256)), 6.0, mode="wrap"))


def pole(seed):
    rows, angles = 24, np.arange(8) / 8.0 * 2.0 * np.pi
    uneven = np.random.default_rng(seed).uniform(0.11, 0.13, (rows + 1, 8))
    points = np.stack([uneven * np.sin(angles), np.linspace(0.0, 3.6, rows + 1)[:, None].repeat(8, axis=1), uneven * np.cos(angles)], axis=-1)
    whole = np.concatenate([shapes.quads(low, high) for low, high in zip(points, points[1:])])
    return shapes.skinned(whole, whole[..., :2], 60.0)


def together(made):
    return np.concatenate(list(made.values()))


def centimetres(corners):
    return corners[..., :3].reshape(-1, 3) * 100.0


class CornerKitTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.kit = corner_kit.Kit(SPEC, None)
        cls.kit.known = {("height", "rocky_trail"): rock(3), ("height", "dark_rock_02"): rock(4), "poles": timber.Store([pole(seed) for seed in range(3)], "pole", lambda corners, count: corners)}
        cls.made = {(name, level): cls.kit.piece(name, level) for name, piece in PIECES.items() for level in range(3) if piece[0] != "timber" or level != 1}

    def border(self, name, level, side):
        corners = together(self.made[name, level]).reshape(-1, 8)
        rows = corners[np.abs(corners[:, 0] * 100.0 - side * HALF) < 1e-6]
        rows = np.concatenate([rows[:, [2, 1, 3, 4, 5]], np.modf(rows[:, 6:] + 9.0)[0]], axis=1)
        return np.unique(np.round(rows, 5) + 0.0, axis=0)

    def test_any_two_roofs_and_any_two_straight_floors_meet_without_a_line(self):
        straight = [name for name in of("floor") if SPEC["floor"]["pieces"][name]["raised"] == [1, 1]]
        for names in (straight, of("roof")):
            for level in range(3):
                first = self.border(names[0], level, 1.0)
                for name in names:
                    for side in (-1.0, 1.0):
                        with self.subTest(name=name, level=level, side=side):
                            np.testing.assert_allclose(self.border(name, level, side), first, atol=2e-5)

    def test_a_slope_is_taken_along_the_gallery_and_not_between_heights_in_order(self):
        line = np.linspace(-1.0, 1.0, 5)
        along, across = np.meshgrid(line, line, indexing="ij")
        points = np.stack([along, along * across, across], axis=-1)
        a, b, c, d = points[:-1, :-1], points[:-1, 1:], points[1:, 1:], points[1:, :-1]
        sheet = np.concatenate([np.stack([a, b, c], axis=2), np.stack([a, c, d], axis=2)]).reshape(-1, 3, 3)
        np.testing.assert_allclose(corner_kit.slopes(sheet), np.broadcast_to(line, (4, 5)), atol=1e-4)

    def test_the_slope_changes_no_more_at_a_joint_than_inside(self):
        for kind in corner_kit.SHELL:
            for level in range(3):
                joint, inside = corner_kit.joints([together(self.made[name, level]) for name in of(kind) if "_end_" not in name])
                self.assertLess(joint, 1.5 * inside, f"{kind} {level}")

    def test_a_floor_that_ends_meets_the_straight_one_and_lies_level_at_its_other_side(self):
        for name, straight, level_side in (("look_floor_rock_end_a", 1.0, -1.0), ("look_floor_rock_end_b", -1.0, 1.0)):
            for level in range(3):
                np.testing.assert_allclose(self.border(name, level, straight)[:, :2], self.border("look_floor_rock_a", level, 1.0)[:, :2], atol=2e-5)
                np.testing.assert_allclose(self.border(name, level, level_side)[:, 1], 0.0, atol=1e-6)

    def test_floors_and_roofs_of_every_level_have_one_border(self):
        bands = SPEC["floor"]["bands"]["knots_cm"]
        for level in range(3):
            edge = self.border("look_floor_rock_b", level, 1.0)
            np.testing.assert_allclose(edge[:, 1] * 100.0, np.interp(np.abs(edge[:, 0]) * 100.0, bands, SPEC["floor"]["rise_cm"]), atol=2e-3)
            np.testing.assert_allclose(self.border("look_roof_shale_b", level, 1.0)[:, 1] * 100.0, SPEC["roof"]["level_cm"], atol=2e-3)

    def test_floor_and_roof_run_on_behind_the_wall_so_no_gap_opens(self):
        entry = SCANS["walls"]
        fields = walls.depth_fields(entry, {"coal": rock(5), "shale": rock(4)})
        deepest = 0.0
        for level in range(3):
            for index in (0, 5, 11):
                made = walls.surface(entry, entry["kinds"]["shale_low"], fields[level], walls.borders(entry, fields[0]), index, *entry["grid"][level])
                deepest = min(deepest, made["points"][..., 0].min())
        for name in (*of("floor"), *of("roof")):
            for level in range(3):
                points = centimetres(together(self.made[name, level]))
                outer = points[np.abs(points[:, 2]) > HALF - 1.0]
                self.assertGreater(np.abs(points[:, 2]).max(), HALF - deepest)
                self.assertGreaterEqual(outer[:, 1].min(), -1e-6, name)
                self.assertLess(outer[:, 1].max(), walls.WALL_CM - 10.0, name)

    def test_sheets_have_no_hole_and_face_the_tunnel(self):
        for kind, facing in (("floor", 1.0), ("roof", -1.0)):
            for name in of(kind):
                for level in range(3):
                    corners = together(self.made[name, level])
                    points, faces = scan_import.points_of(corners)
                    edges = {(face[side], face[(side + 1) % 3]) for face in faces.tolist() for side in range(3)}
                    rim = points[sorted({end for edge in edges if edge[::-1] not in edges for end in edge})]
                    self.assertLess(np.minimum(np.abs(np.abs(rim[:, 0]) - 1.5), np.abs(np.abs(rim[:, 2]) - 1.6)).max(), 1e-4, name)
                    self.assertTrue((facing * shapes.flat_normals(corners[..., :3])[:, 1] > 0.0).all(), name)

    def test_everything_that_is_no_sheet_is_closed_and_faces_outwards(self):
        for (name, level), made in self.made.items():
            if PIECES[name][0] in corner_kit.SHELL:
                continue
            corners = together(made)
            with self.subTest(name=name, level=level):
                self.assertEqual(shapes.open_edges(corners), 0)
                self.assertGreater(min(shapes.volume(part) for part in scan_import.islands(corners)), -1e-8)
                for part in made.values():
                    self.assertFalse(np.isnan(part).any())
                    np.testing.assert_allclose(np.linalg.norm(part[..., 3:6], axis=-1), 1.0, atol=1e-5)

    def test_a_split_post_shows_two_half_logs_and_not_two_gutters(self):
        for name, piece in SPEC["timber"]["pieces"].items():
            if piece["kind"] != "split_post":
                continue
            foot = piece["split_from_cm"] + timber.FOOT_CM - 6.0
            parts = scan_import.islands(together(self.made[name, 0])[..., :8])
            halves = [part for part in parts if abs(centimetres(part)[:, 1].min() - foot) < 3.0 and np.ptp(centimetres(part)[:, 1]) > 50.0]
            self.assertEqual(len(halves), 2, name)
            lower = next(part for part in parts if abs(centimetres(part)[:, 1].min() - timber.FOOT_CM) < 3.0 and 50.0 < np.ptp(centimetres(part)[:, 1]) < 130.0)
            log = shapes.volume(lower) * np.ptp(centimetres(halves[0])[:, 1]) / np.ptp(centimetres(lower)[:, 1])
            self.assertGreater(sum(shapes.volume(half) for half in halves), 0.75 * log, name)

    def test_the_props_beside_a_bowed_cap_stand_under_it(self):
        for name, piece in SPEC["timber"]["pieces"].items():
            if piece["kind"] != "bent_cap":
                continue
            logs = [centimetres(part) for part in scan_import.islands(self.made[name, 0]["pole"])]
            cap = next(log for log in logs if np.ptp(log[:, 2]) > 250.0)
            uprights = [log for log in logs if np.ptp(log[:, 1]) > 150.0]
            self.assertEqual(len(uprights), 4, name)
            for log in uprights:
                head = log[log[:, 1] > log[:, 1].max() - 1.0]
                over = cap[np.abs(cap[:, 2] - head[:, 2].mean()) < 20.0]
                middles = [(points[:, 0].min() + points[:, 0].max()) / 2.0 for points in (head, over)]
                self.assertLess(abs(middles[0] - middles[1]), 14.0, name)

    def test_the_picture_of_fresh_wood_is_not_drawn_out_to_a_line_where_a_log_is_cut_across(self):
        for corners in (shapes.wedge((20.0, 5.0, 8.0)), self.made["look_broken_cap", 0]["cutwood"], self.made["look_set_split_post_a", 0]["cutwood"]):
            points, uv = corners[..., :3], corners[..., 6:8]
            size = np.linalg.norm(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]), axis=1)
            one, other = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
            shown = np.abs(one[:, 0] * other[:, 1] - one[:, 1] * other[:, 0]) * shapes.WOOD_TILE ** 2
            self.assertTrue((shown >= 0.4 * size - 1e-9).all())

    def test_nothing_hangs_or_stands_in_the_way_of_the_player(self):
        for (name, level), made in self.made.items():
            kind, group = PIECES[name][:2]
            points = centimetres(together(made))
            with self.subTest(name=name, level=level):
                if kind in ("timber", "roof"):
                    self.assertGreaterEqual(timber.lowest_between(made, -RULES["clear_half_width_cm"], RULES["clear_half_width_cm"]), RULES["free_height_cm"])
                if group == "leaning":
                    self.assertGreater(points[:, 1].min(), RULES["free_height_cm"])
                if kind == "shale":
                    self.assertLessEqual(points[:, 0].max(), RULES["solid_reach_from_wall_cm"])

    def test_the_floor_stays_below_the_rail(self):
        for name in of("floor"):
            points = centimetres(together(self.made[name, 0]))
            self.assertLess(points[np.abs(points[:, 2]) < 60.0, 1].max(), 3.0)

    def test_the_roof_opens_over_the_broken_cap_and_is_level_at_the_lamp(self):
        for level in range(3):
            opened = centimetres(together(self.made["look_roof_shale_break", level]))
            self.assertGreaterEqual(opened[np.abs(opened[:, 0]) < 12.0, 1].min(), 230.0)
            lamp = centimetres(together(self.made["look_roof_shale_lamp", level]))
            np.testing.assert_allclose(lamp[np.hypot(lamp[:, 0], lamp[:, 2]) < 20.0, 1], 220.0, atol=1e-4)

    def test_every_piece_keeps_its_triangles_and_gets_simpler_with_distance(self):
        for name, (kind, _, _, budget) in PIECES.items():
            counts = [len(together(self.made[name, level])) for level in range(3) if (name, level) in self.made]
            with self.subTest(name=name):
                self.assertEqual(budget, sorted(budget, reverse=True))
                self.assertEqual(counts, sorted(counts, reverse=True))
                if kind != "timber":
                    self.assertTrue(all(most * 0.7 <= count <= most for count, most in zip(counts, budget)), counts)
                self.assertLessEqual(counts[-1], budget[-1])

    @unittest.skipUnless(importlib.util.find_spec("pymeshlab"), "pymeshlab is not installed")
    def test_timber_keeps_its_triangles_once_reduced(self):
        store = timber.Store(self.kit.known["poles"].poles, "pole")
        for name in ("look_set_leaning_b", "look_set_split_post_a", "look_broken_cap"):
            for level, most in enumerate(PIECES[name][3]):
                made = together(timber.build(SPEC["timber"], SPEC["timber"]["pieces"][name], store, level))
                self.assertLessEqual(len(made), most, name)
                self.assertEqual(shapes.open_edges(made), 0, name)

    def test_every_piece_fits_the_size_in_the_list(self):
        for (name, level), made in self.made.items():
            kind, group = PIECES[name][:2]
            entry = SPEC["shale"]["groups"][group] if group else SPEC[kind]
            size = np.ptp(centimetres(together(made)), axis=0)
            self.assertTrue((size <= np.array(entry["fits_cm"]) + 0.1).all(), f"{name} {level} {size}")

    def test_variants_differ_and_levels_of_one_piece_stay_in_place(self):
        for kind in ("shale", "timber"):
            boxes = {}
            for name in of(kind):
                near, far = (centimetres(together(self.made[name, level])) for level in (0, 2))
                ends = [np.concatenate([part.min(axis=0), part.max(axis=0)]) for part in (near, far)]
                self.assertLess(np.abs(ends[0] - ends[1])[[1, 2, 4, 5]].max(), 9.0, name)
                boxes[name] = tuple(ends[0].round(2))
            self.assertEqual(len(set(boxes.values())), len(boxes))

    def test_every_material_is_a_picture_of_the_list_and_only_one_set_is_new(self):
        used = {material for made in self.made.values() for material in made}
        self.assertEqual(used, set(SPEC["pictures"]))
        surfaces = json.loads((ROOT / "specs/mine/large_surfaces.json").read_text(encoding="utf-8"))
        known = {**surfaces["materials"], **surfaces["scans"]}
        self.assertEqual({name for name in used if name not in known}, {"roof_shale"})
        for name in used - {"roof_shale"}:
            self.assertEqual(SPEC["pictures"][name]["size"], {**surfaces["defaults"], **known[name]}["size"], name)

    def test_the_corner_is_placed_whole_and_within_the_plan(self):
        placed = SPEC["placed"]["tiles"]
        self.assertEqual(list(placed), ["12,7", "11,7", "10,7", "9,7"])
        for tile, names in placed.items():
            names = [name.split()[0] for name in names]
            kinds = [PIECES[name][0] for name in names if name in PIECES]
            self.assertEqual({name for name in names if name not in PIECES} - set(SPEC["asked"]), set())
            self.assertEqual((kinds.count("floor"), kinds.count("roof"), kinds.count("timber")), (1, 1, 2 if tile == "11,7" else 3))
        for low, high in zip(list(placed.values()), list(placed.values())[1:]):
            before, after = (SPEC["floor"]["pieces"][tile[0]]["raised"] for tile in (low, high))
            self.assertEqual(before[1], after[0])
        counts = corner_kit.heaviest(SPEC)
        self.assertLess(max(count for _, count in counts.values()), 59_800)

    def test_the_kit_stays_out_of_the_files_of_the_game(self):
        there = corner_kit.names_of_the_game(ROOT)
        self.assertTrue(there)
        self.assertFalse({name + ending for name in PIECES for ending in SPEC["levels"]} & there)
        for folder in ("assets/gen/mine", "assets", ".", "crates/tickora-mine"):
            with self.subTest(folder=folder), self.assertRaises(ValueError):
                corner_kit.build(SPEC, ROOT, None, ROOT / folder)

    def test_a_name_the_game_has_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            taken = Path(folder) / "assets" / "look_screw_jack_far.glb"
            taken.parent.mkdir()
            taken.write_bytes(b"kept")
            with self.assertRaises(ValueError):
                corner_kit.build(SPEC, Path(folder), None, Path(folder) / "work", ["look_screw_jack"])
            self.assertEqual(taken.read_bytes(), b"kept")

    def test_a_second_run_goes_on_and_makes_the_missing_picture(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stdout(io.StringIO()):
            root, out = Path(folder), Path(folder) / "work"
            (root / "rocky_trail").mkdir()
            grey = Image.fromarray((rock(3) * 255.0).astype(np.uint8)).resize((walls.FIELD_SIZE, walls.FIELD_SIZE))
            for role in ("Color", "Roughness", "Displacement", "NormalGL"):
                grey.convert("RGB").save(root / "rocky_trail" / f"rocky_trail_{role}.png")
            like = root / SPEC["pictures"]["floor_rock"]["like"]
            like.parent.mkdir(parents=True)
            grey.convert("RGB").save(like)
            first = out / "meshes" / "look_floor_rock_a.glb"
            first.parent.mkdir(parents=True)
            first.write_bytes(b"kept")
            corner_kit.build(SPEC, root, root, out, ["look_floor_rock_a"], 64)
            self.assertEqual(first.read_bytes(), b"kept")
            self.assertEqual(len(glb.Source(out / "meshes" / "look_floor_rock_a_far.glb").corners()), 288)
            self.assertTrue(scan_import.material_there(out, "floor_rock"))
            with Image.open(out / "textures" / "floor_rock.jpg") as made:
                self.assertEqual(made.size, (64, 64))


if __name__ == "__main__":
    unittest.main()
