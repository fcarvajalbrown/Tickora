import json
import re
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "stain_sheets"))
import cut
import draw
import stain_sheets

SPEC = json.loads((ROOT / "specs" / "mine" / "look" / "stains.json").read_text(encoding="utf-8"))
WALL = np.array([180, 170, 150])
SIDE = 128
WALL_GRID_CM = 4.3
MOST_TRIANGLES = 2000


def painted(path, stain, where, side=256):
    picture = np.empty((side, side, 3), dtype=np.uint8)
    picture[:] = WALL
    picture[where] = stain
    path.parent.mkdir(parents=True, exist_ok=True)
    Image.fromarray(picture).save(path)


class CutTest(unittest.TestCase):
    def wall(self, stain, where):
        picture = np.empty((SIDE, SIDE, 3))
        picture[:] = WALL / 255.0
        picture[where] = np.asarray(stain) / 255.0
        return cut.linear(picture)

    def test_a_dark_stain_laid_on_its_own_wall_gives_the_photograph_back(self):
        light = self.wall((90, 40, 20), np.s_[40:90, 40:90])
        colour, alpha = cut.darker(light)
        again = light[0, 0] * (1.0 - alpha[..., None] * (1.0 - colour))
        np.testing.assert_allclose(again[50:80, 50:80], light[50:80, 50:80], atol=0.01)
        self.assertEqual(alpha[:20].max(), 0.0)

    def test_warm_keeps_rust_and_drops_grey_shadow(self):
        light = self.wall((120, 60, 20), np.s_[20:60, 20:60])
        light[80:120, 80:120] = cut.linear(np.array([90, 85, 75]) / 255.0)
        alpha = cut.darker(light, warm=True)[1]
        self.assertGreater(alpha[40, 40], 0.5)
        self.assertLess(alpha[100, 100], 0.05)

    def test_a_crack_is_found_and_a_broad_shadow_is_not(self):
        light = self.wall((20, 18, 16), np.s_[62:65, 10:118])
        light[:, 90:] *= 0.6
        alpha = cut.lines(light)[1]
        self.assertGreater(alpha[63, 50], 0.8)
        self.assertLess(alpha[20, 110], 0.05)

    def test_a_lost_patch_is_cut_out_whole(self):
        alpha = cut.patch(self.wall((90, 92, 95), np.s_[30:80, 30:80]))[1]
        self.assertGreater(alpha[35:75, 35:75].min(), 0.9)
        self.assertLess(alpha[100:, 100:].max(), 0.01)

    def test_a_pale_run_is_cut_out(self):
        alpha = cut.paler(self.wall((240, 238, 230), np.s_[20:100, 50:70]))[1]
        self.assertGreater(alpha[60, 60], 0.9)
        self.assertLess(alpha[60, 10], 0.01)

    def test_light_goes_there_and_back(self):
        values = np.linspace(0.0, 1.0, 256)
        np.testing.assert_allclose(cut.encoded(cut.linear(values)), values, atol=1e-9)

    def test_a_crop_keeps_its_shape_and_a_small_one_is_refused(self):
        self.assertEqual(cut.window_of(100, 100, (0, 0, 1, 1), 2.0), (0.0, 25.0, 100.0, 75.0))
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "wall.png"
            painted(path, (0, 0, 0), np.s_[:10, :10])
            with self.assertRaisesRegex(SystemExit, "fewer than"):
                cut.photograph(path, (512, 512))

    def test_a_quarter_turn_brings_the_right_side_up(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "wall.png"
            painted(path, (0, 0, 0), np.s_[:, 200:])
            light = cut.photograph(path, (64, 64), turn=90)
            self.assertLess(light[2].max(), 0.01)
            self.assertGreater(light[-2].min(), 0.2)

    def test_a_shape_without_a_clear_ground_is_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "full.png"
            Image.new("RGBA", (32, 32), (90, 0, 0, 255)).save(path)
            with self.assertRaisesRegex(SystemExit, "no clear background"):
                cut.shape(path, (16, 16))


class DrawTest(unittest.TestCase):
    def test_every_drawing_is_the_same_for_a_seed_and_differs_for_another(self):
        for name, make in draw.KINDS.items():
            shape = (128, 128)
            first, again, other = (make(shape, np.random.default_rng(seed))["alpha"] for seed in (1, 1, 2))
            np.testing.assert_array_equal(first, again, err_msg=name)
            self.assertGreater(np.abs(first - other).max(), 0.05, name)
            self.assertGreaterEqual(first.min(), 0.0, name)
            self.assertLessEqual(first.max(), 1.0, name)
            self.assertGreater(first.max(), 0.3, name)


class NumberTest(unittest.TestCase):
    SHAPE = (240, 240)

    def drawn(self, seed=1, **options):
        return draw.chalk(self.SHAPE, np.random.default_rng(seed), **options)["alpha"]

    def test_every_digit_can_be_written_and_none_looks_like_another(self):
        solid = {}
        for digit in "0123456789":
            made = self.drawn(mark="digits", digits=digit, thicker=1.7)
            self.assertGreater(made.max(), 0.7, digit)
            solid[digit] = cut.soft(made, 6.0)
        for one in solid:
            for other in solid:
                if one < other:
                    self.assertGreater(np.abs(solid[one] - solid[other]).max(), 0.12, one + other)

    def test_an_arrow_has_its_head_on_the_side_it_points_to(self):
        half = self.SHAPE[0] // 2
        ink = {way: self.drawn(mark="arrow", way=way, thicker=1.5) for way in ("right", "left", "ahead")}
        self.assertGreater(ink["right"][:, half:].sum(), 1.3 * ink["right"][:, :half].sum())
        self.assertGreater(ink["left"][:, :half].sum(), 1.3 * ink["left"][:, half:].sum())
        self.assertGreater(ink["ahead"][:half].sum(), 1.3 * ink["ahead"][half:].sum())

    def test_worn_chalk_is_rubbed_thin_and_still_there(self):
        for entry in SPEC["kinds"]["number"]["pieces"]:
            options = entry["options"]
            self.assertTrue(options["worn"])
            fresh = self.drawn(**{**options, "worn": False})
            worn = self.drawn(**options)
            self.assertTrue((worn <= fresh + 1e-9).all())
            self.assertLess(worn.sum(), 0.9 * fresh.sum(), options)
            self.assertGreater(worn.sum(), 0.35 * fresh.sum(), options)

    def test_the_numbers_are_darker_than_tallies_and_fit_a_sheet_of_1024(self):
        kind = SPEC["kinds"]["number"]
        self.assertLess(max(kind["color"]), 0.75 * max(SPEC["kinds"]["chalk"]["color"]))
        self.assertLessEqual(max(kind["sheet"]), 1024)


class SheetTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        painted(self.root / "cc0" / "wall.png", (90, 40, 20), np.s_[80:170, 80:170])
        self.spec = {
            "source_root": "cc0", "manifest": "found.json", "pieces": "pieces", "out": "made", "gap_share": 16, "seed": 1,
            "kinds": {
                "rust": {"sheet": [256, 128], "cells": [2, 1], "width_cm": [30, 30], "ratio": 1.0, "paints": "darkens", "opacity": 0.9, "each": {"cut": "darker"}, "pieces": [{"from": "wall.png"}, {"from": "wall.png", "turn": 180}]},
                "scratch": {"sheet": [256, 64], "cells": [1, 1], "width_cm": [80, 80], "ratio": 0.25, "paints": "covers", "opacity": 0.7, "rough": 0.8, "color": [130, 110, 80], "bumps_cm": 0.4, "pieces": [{"draw": "scrape"}]},
            },
        }
        self.out = self.root / "made"

    def picture(self, name, folder="textures"):
        with Image.open(self.out / folder / "marks" / f"{name}.png") as opened:
            return np.asarray(opened).copy()

    def test_cells_have_clear_room_and_colour_runs_past_the_edge(self):
        self.assertTrue(stain_sheets.sheet(self.root, self.spec, "rust", 2048, self.out))
        made = self.picture("rust")
        self.assertEqual(made.shape, (128, 256, 4))
        self.assertGreater(made[64, 64, 3], 100)
        for column in (0, 7, 120, 135, 248, 255):
            self.assertEqual(made[:, column, 3].max(), 0)
        red, _, blue = made[2, 2, :3].astype(int)
        self.assertGreater(red, blue)

    def test_bumps_are_flat_outside_and_of_length_one(self):
        stain_sheets.sheet(self.root, self.spec, "scratch", 2048, self.out)
        bent = self.picture("scratch", "normals")
        np.testing.assert_array_equal(bent[0, 0], stain_sheets.FLAT)
        lengths = np.linalg.norm(bent / 127.5 - 1.0, axis=-1)
        np.testing.assert_allclose(lengths, 1.0, atol=0.02)
        self.assertGreater(np.abs(bent[..., 1].astype(int) - 128).max(), 10)
        members = json.loads((self.out / "materials" / "marks" / "scratch.material.json").read_text(encoding="utf-8"))
        self.assertEqual((members["drawn"], members["paints"], members["bumps_picture"], members["cells"]), ("decal", "covers", "normals/marks/scratch.png", [1, 1]))

    def test_green_points_up_the_picture(self):
        rising = np.repeat(np.linspace(1.0, 0.0, 16)[:, None], 16, axis=1)
        self.assertLess(stain_sheets.normals(rising, 16.0)[8, 8, 1], 0.5)

    def test_a_stopped_run_goes_on_and_a_finished_one_does_nothing(self):
        stain_sheets.kept_piece(self.root, self.spec, "rust", 0, 2048)
        first = next((self.root / "pieces").glob("rust_0_*.npz"))
        made_at = first.stat().st_mtime_ns
        self.assertTrue(stain_sheets.sheet(self.root, self.spec, "rust", 2048, self.out))
        self.assertEqual(first.stat().st_mtime_ns, made_at)
        before = self.picture("rust")
        self.assertFalse(stain_sheets.sheet(self.root, self.spec, "rust", 2048, self.out))
        self.spec["kinds"]["rust"]["pieces"][1]["turn"] = 90
        self.assertTrue(stain_sheets.sheet(self.root, self.spec, "rust", 2048, self.out))
        np.testing.assert_array_equal(self.picture("rust")[:, :128], before[:, :128])
        self.assertEqual(list(self.root.rglob("*.part")), [])

    def test_each_photograph_is_noted_before_the_next_is_fetched(self):
        self.spec["kinds"]["rust"]["pieces"] = [{"from": "texture_ninja/a.jpg"}, {"from": "texture_ninja/b.jpg"}]
        asked = []

        def download(name, dest):
            asked.append(name)
            if name == "b.jpg" and len(asked) == 2:
                raise OSError("the line is cut")
            path = dest / "texture_ninja" / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(b"x")
            return {"asset": f"texture_ninja/{name}", "sha256": name}

        with self.assertRaises(OSError):
            stain_sheets.fetch(self.root, self.spec, download)
        self.assertEqual(stain_sheets.missing(self.root, self.spec), ["texture_ninja/b.jpg"])
        stain_sheets.fetch(self.root, self.spec, download)
        self.assertEqual(asked, ["a.jpg", "b.jpg", "b.jpg"])
        self.assertEqual(len(json.loads((self.root / "found.json").read_text(encoding="utf-8"))), 2)


class MineListTest(unittest.TestCase):
    def test_every_sheet_is_full_and_its_cells_have_the_shape_of_the_stain(self):
        for name, kind in SPEC["kinds"].items():
            columns, rows = kind["cells"]
            self.assertEqual(len(kind["pieces"]), columns * rows, name)
            wide, high = stain_sheets.cell_size(kind, 2048)
            self.assertAlmostEqual(high / wide, kind["ratio"], msg=name)
            for side in kind["sheet"]:
                self.assertEqual(side & (side - 1), 0, name)
                self.assertLessEqual(side, 2048, name)
            self.assertIn(kind["paints"], ("darkens", "covers"), name)
            self.assertEqual(kind["paints"] == "covers", "rough" in kind, name)
            self.assertTrue(kind["rule"] and kind["hand"], name)

    def test_the_largest_stain_stays_under_the_triangles_one_may_have(self):
        for name, kind in SPEC["kinds"].items():
            across = kind["width_cm"][1]
            self.assertLessEqual(2.0 * across * across * kind["ratio"] / WALL_GRID_CM ** 2, MOST_TRIANGLES, name)

    def test_what_darkens_is_dark_and_has_no_bumps(self):
        for name, kind in SPEC["kinds"].items():
            if kind["paints"] == "darkens":
                self.assertNotIn("bumps_cm", kind, name)
                self.assertLess(max(kind.get("color", [0])), 64, name)

    def test_every_place_has_a_list_of_its_own_made_of_known_kinds(self):
        places = json.loads((ROOT / "specs" / "mine" / "look" / "places.json").read_text(encoding="utf-8"))["places"]
        self.assertEqual({place["letter"] for place in places}, set(SPEC["places"]))
        seen = set()
        for letter, lists in SPEC["places"].items():
            self.assertLessEqual({*lists["rule"], *lists["hand"]}, set(SPEC["kinds"]), letter)
            seen |= {*lists["rule"], *lists["hand"]}
            for name in lists["rule"]:
                self.assertFalse(SPEC["kinds"][name]["rule"].startswith("nowhere"), f"{letter} {name}")
        self.assertEqual(seen, set(SPEC["kinds"]))
        self.assertEqual(len({json.dumps(lists) for lists in SPEC["places"].values()}), len(places))

    def test_a_cross_in_chalk_is_broad_and_worn_and_no_line_of_it_is_whole(self):
        crosses = [index for index, entry in enumerate(SPEC["kinds"]["chalk"]["pieces"]) if entry["options"]["mark"] == "cross"]
        self.assertEqual(crosses, [8, 9])
        with Image.open(ROOT / "assets/gen/stains/textures/marks/chalk.png") as sheet:
            alpha = np.asarray(sheet.getchannel("A"), dtype=float) / 255.0
        side = alpha.shape[0] // 4
        for index in crosses:
            cell = alpha[index // 4 * side:(index // 4 + 1) * side, index % 4 * side:(index % 4 + 1) * side]
            inked = cell[cell > 0.05]
            self.assertLess(float(np.mean(inked > 0.8)), 0.18, index)
            self.assertGreater(float(cell.sum()) / side**2, 0.01, index)

    def test_damp_fades_at_its_sides_and_wanders(self):
        with Image.open(ROOT / "assets/gen/stains/textures/marks/damp.png") as sheet:
            alpha = np.asarray(sheet.getchannel("A"), dtype=float) / 255.0
        step = np.abs(np.diff(alpha, axis=1))
        self.assertLess(float((step > 0.3).mean()), 0.002)

    def test_chalk_writes_no_words(self):
        for entry in SPEC["kinds"]["chalk"]["pieces"]:
            self.assertRegex(entry["options"].get("digits", "1"), re.compile(r"^[0-9]{1,2}$"))

    def test_the_sheets_stay_inside_their_memory(self):
        total = sum(stain_sheets.texels(SPEC, name, 2048) for name in SPEC["kinds"]) * stain_sheets.LEVELS * 4 / stain_sheets.MEGABYTE
        self.assertLess(total, 220)


if __name__ == "__main__":
    unittest.main()
