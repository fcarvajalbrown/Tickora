import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "meshkit"))
import meshkit


def leaning(lean):
    return np.array([[[0.0, 0.0, 0.0], [-1.0, 1.0 + lean, 0.0], [0.0, 0.0, 1.0]]])


class BoxUvTest(unittest.TestCase):
    def test_rounding_does_not_choose_the_side_of_a_face_at_forty_five_degrees(self):
        for lean in (-1e-12, 0.0, 1e-12):
            uv = meshkit.box_uv(leaning(lean), 1.0)
            self.assertTrue(np.allclose(uv, leaning(lean)[..., [1, 2]]), lean)

    def test_a_face_that_really_leans_uses_its_own_side(self):
        self.assertTrue(np.array_equal(meshkit.box_uv(leaning(-0.1), 1.0), leaning(-0.1)[..., [1, 2]]) != np.array_equal(meshkit.box_uv(leaning(0.1), 1.0), leaning(0.1)[..., [1, 2]]))

    def test_rounding_noise_is_not_written(self):
        noisy = np.array([1.3e-15, -1.2e-16, 0.25 + 1e-15, -0.0])
        self.assertEqual(meshkit.settled(noisy).astype(np.float32).tobytes(), np.array([0.0, 0.0, 0.25, 0.0], dtype=np.float32).tobytes())


if __name__ == "__main__":
    unittest.main()
