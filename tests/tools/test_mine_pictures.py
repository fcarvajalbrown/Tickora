import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "mine_pictures"))

import measure


class MeasureTest(unittest.TestCase):
    def picture(self, lit_columns: int) -> Image.Image:
        pixels = np.zeros((1080, 1920, 3), dtype=np.uint8)
        pixels[:, :lit_columns] = 100
        return Image.fromarray(pixels)

    def test_a_quarter_lit_is_a_quarter_seen(self):
        found = measure.measure(self.picture(480))
        self.assertAlmostEqual(found["seen"], 25.0)
        self.assertAlmostEqual(found["below4"], 75.0)

    def test_an_even_haze_is_not_counted_as_seen(self):
        haze = Image.new("RGB", (1920, 1080), (20, 20, 20))
        self.assertEqual(measure.measure(haze)["seen"], 0.0)

    def test_every_picture_is_named_with_its_folder_and_kept_small(self):
        with tempfile.TemporaryDirectory() as made:
            now = Path(made) / "now"
            now.mkdir()
            self.picture(480).save(now / "wall.png")
            measure.main([str(now), "--jpg", str(Path(made) / "small")])
            self.assertIn("wall now", measure.table([now]))
            self.assertTrue((Path(made) / "small" / "now" / "wall.jpg").is_file())


if __name__ == "__main__":
    unittest.main()
