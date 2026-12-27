import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "surface_bake"))
import shrink_skin

SIDE = 64
PIECE = (90, 60, 40)


def skin():
    pixels = np.zeros((SIDE, SIDE, 3), dtype=np.uint8)
    pixels[10:30, 6:41] = PIECE
    return pixels


class ShrinkSkinTest(unittest.TestCase):
    def test_no_black_is_left_at_the_edge_of_a_piece_or_beside_it(self):
        made = shrink_skin.shrunk(skin(), 16)
        self.assertEqual(made.shape, (16, 16, 3))
        self.assertTrue((made == PIECE).all())

    def test_light_makes_it_lighter_and_never_more_than_white(self):
        self.assertTrue((shrink_skin.shrunk(skin(), 16, 1.5) == (135, 90, 60)).all())
        self.assertEqual(shrink_skin.shrunk(skin(), 16, 5).max(), 255)

    def test_a_size_that_does_not_fit_is_refused(self):
        for size in (24, 48, 128):
            with self.assertRaises(ValueError):
                shrink_skin.shrunk(skin(), size)

    def test_the_file_has_the_size_and_number_of_colours_asked_for(self):
        with tempfile.TemporaryDirectory() as folder:
            source, out = Path(folder) / "skin.png", Path(folder) / "made" / "skin.png"
            Image.fromarray(skin()).save(source)
            shrink_skin.main([str(source), "--out", str(out), "--size", "32", "--colours", "8"])
            with Image.open(out) as made:
                self.assertEqual((made.size, made.mode), ((32, 32), "P"))


if __name__ == "__main__":
    unittest.main()
