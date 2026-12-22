import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "cc0_textures"))

import psx_bake


class PsxBakeTest(unittest.TestCase):
    def test_the_table_carries_opacity_only_where_set(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "src" / "Sheet").mkdir(parents=True)
            Image.fromarray(np.full((8, 8, 3), 160, dtype=np.uint8)).save(root / "src" / "Sheet" / "Sheet_Color.png")
            spec = {"source_root": "src", "out": "out", "size": 4, "materials": {
                "clear": {"asset": "Sheet", "tile_m": 1.0, "opacity": 0.5},
                "solid": {"asset": "Sheet", "tile_m": 2.0}}}
            (root / "spec.json").write_text(json.dumps(spec), encoding="utf-8")
            psx_bake.main(["--spec", str(root / "spec.json"), "--root", str(root)])
            table = json.loads((root / "out" / "materials.json").read_text(encoding="utf-8"))
            self.assertEqual(table["clear"]["opacity"], 0.5)
            self.assertNotIn("opacity", table["solid"])

    def test_generated_looks_are_listed_but_not_baked(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            spec = {"source_root": "src", "out": "out", "size": 4, "materials": {"painted": {"generated": True, "tile_m": 1.0}}}
            (root / "spec.json").write_text(json.dumps(spec), encoding="utf-8")
            psx_bake.main(["--spec", str(root / "spec.json"), "--root", str(root)])
            table = json.loads((root / "out" / "materials.json").read_text(encoding="utf-8"))
            self.assertEqual(table["painted"]["tile_m"], 1.0)
            self.assertFalse((root / "out" / "painted.png").exists())

    def test_normal_maps_are_averaged_as_vectors_and_renormalised(self):
        with tempfile.TemporaryDirectory() as folder:
            source = np.zeros((2, 4, 3), dtype=np.uint8)
            source[:, 0] = [218, 128, 218]
            source[:, 1] = [128, 218, 218]
            source[:, 2:] = [128, 128, 255]
            source = np.repeat(source, 2, axis=0)
            Image.fromarray(source).save(Path(folder) / "Sheet_NormalGL.png")
            built = np.asarray(psx_bake.bake_normal(Path(folder), 2), dtype=np.float64) / 255.0 * 2.0 - 1.0
        self.assertEqual(built.shape, (2, 2, 3))
        self.assertTrue(np.all(np.abs(np.linalg.norm(built, axis=2) - 1.0) < 0.01))
        self.assertAlmostEqual(built[0, 0, 0], built[0, 0, 1])
        self.assertGreater(built[0, 0, 0], 0.3)
        self.assertLess(abs(built[0, 1, 0]), 0.01)

if __name__ == "__main__":
    unittest.main()
