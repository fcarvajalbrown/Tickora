import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "shot_luminance"))
import shot_luminance
import shot_pairs

SIZE = (320, 180)
KINDS = {kind.key: kind for kind in shot_pairs.MEASURES}


def grain() -> Image.Image:
    levels = np.random.default_rng(7).integers(40, 200, (SIZE[1], SIZE[0]), dtype=np.uint8)
    return Image.fromarray(levels).convert("RGB")


class ShotPairsTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        for name in ("ours", "theirs"):
            (self.folder / name).mkdir()

    def save(self, name: str, image: Image.Image) -> Path:
        path = self.folder / name
        image.save(path)
        return path

    def values(self, image: Image.Image) -> dict[str, float]:
        return shot_pairs.pair_values(self.save("one.png", image), SIZE[1])

    def run_compare(self, rows: list[dict[str, str]]) -> tuple[int, str, Path]:
        pairs = self.folder / "pairs.json"
        pairs.write_text(json.dumps({"pairs": rows}), encoding="utf-8")
        out = self.folder / "out" / "sheet.png"
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            code = shot_luminance.main(
                [
                    "compare",
                    "--ours", str(self.folder / "ours"),
                    "--theirs", str(self.folder / "theirs"),
                    "--pairs", str(pairs),
                    "--out", str(out),
                ]
            )
        return code, printed.getvalue(), out

    def test_a_blurred_picture_is_less_sharp(self):
        sharp = self.values(grain())["sharpness"]
        blurred = self.values(grain().filter(ImageFilter.GaussianBlur(3)))["sharpness"]
        self.assertLess(blurred, sharp - KINDS["sharpness"].close_within)

    def test_the_size_of_a_picture_changes_sharpness_less_than_blur_does(self):
        sharp = self.values(grain())["sharpness"]
        blurred = self.values(grain().filter(ImageFilter.GaussianBlur(3)))["sharpness"]
        doubled = grain().resize((SIZE[0] * 2, SIZE[1] * 2), Image.Resampling.BICUBIC)
        self.assertLess(abs(self.values(doubled)["sharpness"] - sharp), sharp - blurred)

    def test_brightness_does_not_change_sharpness(self):
        darker = grain().point(lambda level: level // 2)
        difference = self.values(darker)["sharpness"] - self.values(grain())["sharpness"]
        self.assertLess(abs(difference), 2)

    def test_a_picture_of_one_colour_has_no_sharpness(self):
        self.assertEqual(self.values(Image.new("RGB", SIZE, (90, 90, 90)))["sharpness"], 0)

    def test_a_darker_picture_is_called_darker(self):
        bright = self.values(Image.new("RGB", SIZE, (90, 90, 90)))["middle"]
        dark = self.values(Image.new("RGB", SIZE, (30, 30, 30)))["middle"]
        self.assertEqual(shot_pairs.in_words(KINDS["middle"], dark, bright), "ours is 60 darker")
        self.assertEqual(shot_pairs.in_words(KINDS["middle"], bright, dark), "ours is 60 brighter")
        self.assertEqual(shot_pairs.in_words(KINDS["middle"], bright, bright), "the same")
        self.assertEqual(
            shot_pairs.in_words(KINDS["middle"], bright + 2, bright), "close, ours is 2 brighter"
        )

    def test_black_white_and_contrast_are_measured(self):
        image = Image.new("RGB", SIZE, (0, 0, 0))
        image.paste((255, 255, 255), (0, 0, SIZE[0] // 4, SIZE[1]))
        values = self.values(image)
        self.assertEqual((values["black"], values["white"], values["contrast"]), (75, 25, 255))

    def test_orange_is_warm_and_blue_is_cool(self):
        self.assertGreater(self.values(Image.new("RGB", SIZE, (200, 120, 60)))["warmth"], 0)
        self.assertLess(self.values(Image.new("RGB", SIZE, (60, 120, 200)))["warmth"], 0)
        self.assertEqual(self.values(Image.new("RGB", SIZE, (90, 90, 90)))["warmth"], 0)

    def test_one_command_prints_the_table_and_names_what_is_missing(self):
        self.save("ours/wall.png", Image.new("RGB", SIZE, (30, 30, 30)))
        self.save("theirs/04.jpg", Image.new("RGB", (640, 360), (90, 90, 90)))
        self.save("ours/alone.png", grain())
        code, printed, out = self.run_compare(
            [
                {"name": "wall", "ours": "wall", "theirs": "04"},
                {"name": "lonely", "ours": "alone", "theirs": "05"},
                {"name": "empty", "ours": "nobody", "theirs": "06"},
            ]
        )
        self.assertEqual(code, 0)
        self.assertIn("ours is 60 darker", printed)
        self.assertIn("missing: theirs, 05", printed)
        self.assertNotIn("missing: ours, alone", printed)
        self.assertIn("missing: ours, nobody", printed)
        self.assertIn("missing: theirs, 06", printed)
        self.assertIn("1 of 3 pairs complete", printed)
        width, height = shot_luminance.CELL_SIZE
        with Image.open(out) as sheet:
            self.assertEqual(
                sheet.size, (4 * width, 3 * (height + shot_luminance.LABEL_HEIGHT))
            )

    def test_the_sheet_keeps_shapes_and_shows_grey(self):
        orange = self.save("ours/a.png", Image.new("RGB", (180, 180), (200, 100, 50)))
        pair = shot_pairs.Pair("a", "a", "b", orange, None)
        sheet = shot_pairs.pair_sheet([pair])
        width, height = shot_luminance.CELL_SIZE
        middle = shot_luminance.LABEL_HEIGHT + height // 2
        self.assertEqual(sheet.getpixel((width // 2, middle)), (200, 100, 50))
        self.assertEqual(sheet.getpixel((10, middle)), shot_pairs.BACKGROUND)
        self.assertEqual(len(set(sheet.getpixel((2 * width + width // 2, middle)))), 1)

    def test_a_sheet_inside_the_repository_is_refused(self):
        self.assertTrue(shot_pairs.would_enter_the_repository(ROOT / "docs" / "sheet.png"))
        self.assertFalse(shot_pairs.would_enter_the_repository(ROOT / "work" / "sheet.png"))
        self.assertFalse(shot_pairs.would_enter_the_repository(self.folder / "sheet.png"))
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            shot_luminance.main(
                ["compare", "--ours", "a", "--theirs", "b", "--out", str(ROOT / "sheet.png")]
            )

    def test_the_pairs_of_the_mine_use_every_fixed_view_and_all_ten_stops(self):
        views = json.loads((shot_pairs.PAIRS.parent / "views.json").read_text(encoding="utf-8"))
        pairs = shot_pairs.read_pairs(shot_pairs.PAIRS, self.folder, self.folder)
        self.assertLessEqual(
            {view["name"] for view in views["views"]}, {pair.ours_name for pair in pairs}
        )
        self.assertLessEqual(
            {f"{stop:02}" for stop in range(1, 11)}, {pair.theirs_name for pair in pairs}
        )


if __name__ == "__main__":
    unittest.main()
