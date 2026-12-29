import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "shot_luminance"))
import shot_luminance


class ShotLuminanceTest(unittest.TestCase):
    def test_a_half_black_half_orange_image_is_measured_exactly(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "half.png"
            image = Image.new("RGB", (320, 180), (0, 0, 0))
            image.paste((200, 100, 50), (0, 0, 160, 180))
            image.save(path)
            values = shot_luminance.measure(path)
        grey = Image.new("RGB", (1, 1), (200, 100, 50)).convert("L").getpixel((0, 0))
        self.assertEqual(values["black_pct"], 50)
        self.assertEqual(values["median"], grey)
        self.assertEqual(values["p99"], grey)
        self.assertEqual(values["mean"], round(grey / 2, 1))
        self.assertEqual((values["red"], values["green"], values["blue"]), (200, 100, 50))
        self.assertEqual(values["saturation"], 0.75)

    def test_a_sheet_holds_every_image_and_the_command_writes_it(self):
        with tempfile.TemporaryDirectory() as folder:
            paths = []
            for index in range(3):
                path = Path(folder) / f"{index}.png"
                Image.new("RGB", (64, 36), (index * 40,) * 3).save(path)
                paths.append(path)
            out = Path(folder) / "out" / "sheet.png"
            code = shot_luminance.main(["sheet", "--out", str(out), *map(str, paths)])
            self.assertEqual(code, 0)
            with Image.open(out) as sheet:
                width, height = shot_luminance.CELL_SIZE
                self.assertEqual(sheet.size, (2 * width, 2 * (height + shot_luminance.LABEL_HEIGHT)))

    def test_a_grey_sheet_has_no_colour(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "orange.png"
            Image.new("RGB", (64, 36), (200, 100, 50)).save(path)
            out = Path(folder) / "sheet.png"
            shot_luminance.main(["sheet", "--grey", "--out", str(out), "--columns", "1", str(path)])
            with Image.open(out) as sheet:
                red, green, blue = sheet.getpixel((320, shot_luminance.LABEL_HEIGHT + 180))
        self.assertEqual(red, green)
        self.assertEqual(green, blue)
        self.assertGreater(red, 0)


if __name__ == "__main__":
    unittest.main()
