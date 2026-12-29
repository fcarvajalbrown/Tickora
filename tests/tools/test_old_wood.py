import json
import math
import struct
import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
for folder in ("tools/scan_import", "tests/tools"):
    sys.path.insert(0, str(ROOT / folder))
import corner_kit
import glb
import grime
import shapes
import shell
import stains
import timber
from test_corner_kit import PIECES, SPEC, of, pole

MARKS = ROOT / "specs/mine/look/marks/crushed_gallery.marks.json"
SHEETS = json.loads((ROOT / "specs/mine/look/stains.json").read_text(encoding="utf-8"))["kinds"]
FINE_CM = 8.0


def light(colors):
    return colors @ np.array([0.2126, 0.7152, 0.0722])


def fine(corners, count):
    return timber.subdivided(corners, FINE_CM)


class PaintTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.store = timber.Store([pole(seed) for seed in range(3)], "pole", fine)
        cls.made = {name: timber.build(SPEC["timber"], SPEC["timber"]["pieces"][name], cls.store, 0) for name in of("timber")}

    def posts(self):
        for name, made in self.made.items():
            corners = made["pole"]
            for side in (-1.0, 1.0):
                yield name, side, corners[(np.sign(corners[..., 2]) == side).all(axis=1) & (np.abs(corners[..., 2]) > 1.2).all(axis=1)]

    def test_every_corner_has_a_colour_and_none_is_as_light_as_the_picture(self):
        for name, made in self.made.items():
            for material, corners in made.items():
                self.assertEqual(corners.shape[-1], 12, f"{name} {material}")
                self.assertGreaterEqual(corners[..., 8:11].min(), grime.DARKEST)
                self.assertLessEqual(corners[..., 8:11].max(), grime.LIGHTEST)
            self.assertLess(light(made["pole"][..., 8:11]).mean(), 0.35, name)

    def test_the_head_and_the_foot_of_a_post_are_darker_than_its_middle(self):
        parts = {"head": [], "middle": [], "foot": []}
        for _, _, corners in self.posts():
            up, shade = corners[..., 1] * 100.0, light(corners[..., 8:11])
            for part, low, high in (("foot", -5.0, 8.0), ("middle", 80.0, 130.0), ("head", 180.0, 192.0)):
                parts[part].append(shade[(up > low) & (up < high)].mean())
        means = {part: float(np.mean(found)) for part, found in parts.items()}
        self.assertLess(means["head"], 0.75 * means["middle"], means)
        self.assertLess(means["foot"], 0.7 * means["middle"], means)

    def test_no_two_posts_have_the_same_colour(self):
        tones = []
        for name, side, corners in self.posts():
            up = corners[..., 1] * 100.0
            tones.append(corners[(up > 60.0) & (up < 140.0)][:, 8:11].mean(axis=0))
        tones = np.array(tones)
        away = np.linalg.norm(tones[:, None] - tones[None], axis=-1) + np.eye(len(tones))
        self.assertGreater(away.min(), 0.002)
        self.assertGreater(light(tones).max(), 1.5 * light(tones).min())

    def test_the_three_logs_of_a_set_start_from_three_tones(self):
        for piece in range(15):
            firsts = {(grime.LOGS_A_SET * piece + log) * grime.TONE_STEP % len(grime.TONES) for log in range(grime.LOGS_A_SET)}
            self.assertEqual(len(firsts), grime.LOGS_A_SET)

    def test_a_post_keeps_its_colour_with_distance(self):
        for name in ("look_set_sound_a", "look_set_bent_cap_a", "look_set_split_post_a"):
            far = timber.build(SPEC["timber"], SPEC["timber"]["pieces"][name], self.store, 2)
            near = self.made[name]
            for side in (-1.0, 1.0):
                shades = []
                for made in (near, far):
                    corners = made["pole"].reshape(-1, 12)
                    kept = corners[(corners[:, 2] * side > 1.2) & (corners[:, 1] > 0.6) & (corners[:, 1] < 1.45)]
                    shades.append(float(light(kept[:, 8:11]).mean()))
                self.assertLess(abs(shades[0] - shades[1]), 0.14, f"{name} {side} {shades}")

    def test_the_same_piece_is_painted_the_same_twice(self):
        again = timber.build(SPEC["timber"], SPEC["timber"]["pieces"]["look_set_leaning_a"], self.store, 0)
        for material, corners in again.items():
            np.testing.assert_array_equal(corners, self.made["look_set_leaning_a"][material])

    def test_no_wood_is_new(self):
        for name, made in self.made.items():
            if "cutwood" in made:
                self.assertLess(light(made["cutwood"][..., 8:11]).max(), 0.75, name)

    def test_every_set_has_old_nails_that_leave_the_way_free(self):
        for name, made in self.made.items():
            found = timber.nails(made["pole"][..., :8], [SPEC["timber"]["seed"], 0, PIECES[name][2]])[timber.IRON]
            self.assertEqual(len(found) % timber.NAIL_TRIANGLES, 0)
            self.assertGreaterEqual(len(found), 2 * timber.NAIL_TRIANGLES, name)
            self.assertGreater(np.abs(found[..., 2]).min() * 100.0, SPEC["rules"]["clear_half_width_cm"], name)
            self.assertEqual(shapes.open_edges(found), 0)

    def test_each_log_of_the_kit_is_its_own_cut_of_a_scan(self):
        firsts = [timber.first_pole(piece) for piece in SPEC["timber"]["pieces"].values()]
        self.assertEqual(len(set(firsts)), len(firsts))
        self.assertGreaterEqual(np.diff(sorted(firsts)).min(), timber.POLES_A_PIECE)


class RockTest(unittest.TestCase):
    def test_the_dust_of_any_two_pieces_is_the_same_where_they_meet(self):
        across = np.linspace(0.0, 1.5, 9)
        for kind, place in (("wall", lambda end: np.stack([np.zeros(9), across, np.full(9, end)], axis=-1)), ("roof", lambda end: np.stack([np.full(9, end), np.full(9, 2.2), across], axis=-1)), ("floor", lambda end: np.stack([np.full(9, end), np.zeros(9), across], axis=-1))):
            found = [grime.dusty_rock(kind, index, {"rock": np.concatenate([place(end), np.zeros((9, 5))], axis=-1).reshape(3, 3, 8)})["rock"][..., 8:11] for index in (0, 3, 11) for end in (-1.5, 1.5)]
            for one in found[1:]:
                np.testing.assert_allclose(one, found[0], atol=1e-9, err_msg=kind)

    def test_rock_differs_inside_a_piece_and_from_piece_to_piece(self):
        points = np.random.default_rng(3).uniform([0.0, 0.8, -1.0], [0.1, 1.4, 1.0], (60, 3))
        rock = np.concatenate([points, np.zeros((60, 5))], axis=-1).reshape(20, 3, 8)
        first, other = (grime.dusty_rock("wall", index, {"rock": rock})["rock"][..., 8] for index in (0, 1))
        self.assertGreater(first.std(), 0.05)
        self.assertGreater(np.abs(first - other).mean(), 0.05)


class FileTest(unittest.TestCase):
    def test_the_painted_colour_is_written_in_four_bytes_a_corner(self):
        corners = np.zeros((1, 3, 12))
        corners[0, :, :3] = np.eye(3)
        corners[0, :, 5] = 1.0
        corners[0, :, 8:] = [[0.0, 0.5, 1.0, 1.0], [0.2, 0.2, 0.2, 0.4], [1.0, 0.0, 0.0, 0.0]]
        data = glb.written("one", {"wood": corners})
        length = struct.unpack_from("<I", data, 12)[0]
        document = json.loads(data[20:20 + length])
        accessor = document["accessors"][document["meshes"][0]["primitives"][0]["attributes"]["COLOR_0"]]
        self.assertEqual((accessor["type"], accessor["componentType"], accessor["normalized"], accessor["count"]), ("VEC4", 5121, True, 3))
        start = 28 + length + document["bufferViews"][accessor["bufferView"]]["byteOffset"]
        self.assertEqual(list(data[start:start + 12]), [0, 128, 255, 255, 51, 51, 51, 102, 255, 0, 0, 0])

    def test_a_mesh_without_paint_is_written_as_before(self):
        corners = np.zeros((1, 3, 8))
        corners[0, :, :3] = np.eye(3)
        self.assertNotIn(b"COLOR_0", glb.written("one", {"wood": corners}))


class RoofTest(unittest.TestCase):
    def test_a_broken_edge_that_bends_a_little_is_round_and_a_sharp_one_stays_sharp(self):
        def strip(degrees):
            c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))
            a, b, d, e = np.array([0.0, 0.0, 0.0]), np.array([0.0, 1.0, 0.0]), np.array([1.0, 0.0, 0.0]), np.array([1.0, 1.0, 0.0])
            f, g = d + [c, 0.0, s], e + [c, 0.0, s]
            points = np.array([[a, d, e], [a, e, b], [d, f, g], [d, g, e]])
            return shell.broken_edges(np.concatenate([points, np.zeros((4, 3, 5))], axis=-1))

        gentle, sharp = strip(30.0), strip(80.0)
        np.testing.assert_allclose(gentle[0, 1, 3:6], gentle[2, 0, 3:6], atol=1e-9)
        self.assertLess(sharp[0, 1, 3:6] @ sharp[2, 0, 3:6], 0.3)


def wall(size=1.0, count=8, names="pole"):
    line = np.linspace(-size, size, count + 1)
    across, up = np.meshgrid(line, line, indexing="ij")
    points = np.stack([across, np.zeros_like(across), up + size], axis=-1)
    a, b, c, d = points[:-1, :-1], points[1:, :-1], points[1:, 1:], points[:-1, 1:]
    whole = np.concatenate([np.stack([a, b, c], axis=2), np.stack([a, c, d], axis=2)]).reshape(-1, 3, 3)
    return stains.soup(whole, np.broadcast_to([0.0, -1.0, 0.0], whole.shape).copy(), [names] * len(whole))


class StainTest(unittest.TestCase):
    def one(self, **members):
        return {"material": "marks/dirt", "on": None, "centre": np.array([0.0, 0.0, 1.0]), "facing": np.array([0.0, -1.0, 0.0]), "turn": 0.0, "width": 0.6, "height": 0.3, "opacity": 1.0, "cell": 0, "order": 0, **members}

    def test_a_stain_is_cut_to_its_size_and_lies_before_the_wall(self):
        corners, places = stains.cut(wall(), self.one())
        area = np.linalg.norm(np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), axis=1).sum() / 2.0
        self.assertAlmostEqual(area, 0.6 * 0.3, places=6)
        np.testing.assert_allclose(corners[..., 1], -stains.LIFT_M, atol=1e-9)
        self.assertAlmostEqual(places.min(), 0.0)
        self.assertAlmostEqual(places.max(), 1.0)

    def test_up_the_picture_is_up_the_wall_and_right_is_right_for_who_looks_at_it(self):
        corners, places = stains.cut(wall(), self.one())
        points, places = corners.reshape(-1, 3), places.reshape(-1, 2)
        self.assertGreater(np.corrcoef(points[:, 2], places[:, 1])[0, 1], 0.99)
        self.assertGreater(np.corrcoef(points[:, 0], places[:, 0])[0, 1], 0.99)

    def test_a_stain_skips_what_turns_away_and_what_is_not_on_its_list(self):
        self.assertEqual(len(stains.cut(wall(), self.one(facing=np.array([0.0, 1.0, 0.0])))[0]), 0)
        self.assertEqual(len(stains.cut(wall(), self.one(on=["wall_coal"]))[0]), 0)

    def test_cells_count_from_the_upper_left(self):
        places = np.array([[[0.0, 0.0], [1.0, 1.0], [0.0, 1.0]]])
        np.testing.assert_allclose(stains.in_cell(places, 0, [2, 4])[0], [[0.0, 0.75], [0.5, 1.0], [0.0, 1.0]])
        np.testing.assert_allclose(stains.in_cell(places, 7, [2, 4])[0], [[0.5, 0.0], [1.0, 0.25], [0.5, 0.25]])

    def test_a_rule_keeps_its_height_its_count_and_its_distance(self):
        rule = {"name": "axe cuts", "material": "marks/axe", "on": ["pole"], "faces": "side", "height": [50, 150], "each_square_metre": 3.0, "width": [12, 22], "apart": 20}
        found = stains.placed(wall(), [rule], {"marks/axe": 8}, {}, 3)
        self.assertEqual(len(found), 6)
        for one in found:
            self.assertTrue(0.5 <= one["at"][2] <= 1.5)
            self.assertTrue(0.12 <= one["width"] <= 0.22)
        for index, one in enumerate(found):
            for other in found[index + 1:]:
                self.assertGreaterEqual(np.linalg.norm(one["at"] - other["at"]), 0.2)

    def test_rust_hangs_below_its_nail(self):
        rule = {"name": "rust", "material": "marks/rust", "near": {"kind": "nail", "within": 30}, "one_for_each": True, "hangs": True, "width": [10, 10], "ratio": 2.0, "turn": [0, 0]}
        found = stains.placed(wall(), [rule], {"marks/rust": 8}, {"nail": [np.array([0.2, -0.02, 1.2]), np.array([5.0, 0.0, 1.0])]}, 3)
        self.assertEqual(len(found), 1)
        np.testing.assert_allclose(found[0]["centre"], [0.2, 0.0, 1.2 - 0.42 * 0.2], atol=1e-9)

    def test_two_stains_that_meet_do_not_lie_in_one_plane(self):
        near, over, far = ({**self.one(), "centre": np.array([along, 0.0, 1.0])} for along in (0.0, 0.3, 9.0))
        self.assertEqual([one["layer"] for one in stains.layered([near, over, far])], [0, 1, 0])

    def test_the_list_of_the_crushed_gallery_asks_for_what_there_is(self):
        pictures = set(SPEC["pictures"]) | {"wall_coal"}
        for rule in stains.rules_of(MARKS):
            kind = SHEETS[rule["material"].removeprefix("marks/")]
            self.assertLessEqual(set(rule["on"]), pictures, rule["name"])
            self.assertEqual(rule.get("ratio", 1.0), kind["ratio"], rule["name"])
            self.assertTrue("each_square_metre" in rule or rule.get("one_for_each"), rule["name"])
            if not rule.get("hangs"):
                self.assertTrue(kind["width_cm"][0] <= rule["width"][0] <= rule["width"][1] <= kind["width_cm"][1], rule["name"])


if __name__ == "__main__":
    unittest.main()
