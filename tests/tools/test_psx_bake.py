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

    def test_patches_tint_the_asked_share_where_the_other_map_is_bright(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ("Plain", "Blotch"):
                (root / name).mkdir()
            ramp = np.repeat(np.arange(64, dtype=np.uint8)[None, :] * 4, 64, axis=0)
            Image.fromarray(np.full((64, 64, 3), 200, dtype=np.uint8)).save(root / "Plain" / "Plain_Color.png")
            Image.fromarray(np.dstack([ramp] * 3)).save(root / "Blotch" / "Blotch_Color.png")
            patch = {"asset": "Blotch", "cover": 0.25, "tint": [1.0, 0.0, 0.0]}
            plain = np.asarray(psx_bake.bake(root / "Plain", {"tint": [1.0, 1.0, 1.0]}, 64))
            patched = np.asarray(psx_bake.bake(root / "Plain", {"tint": [1.0, 1.0, 1.0], "patches": [patch]}, 64))
            self.assertTrue(np.all(plain == 200))
            share = float((patched[..., 1] < 100).mean())
            self.assertAlmostEqual(share, 0.25, delta=0.06)
            self.assertTrue(np.all(patched[:, 10:30, 1] == 200))
            self.assertTrue(np.all(patched[..., 0] == 200))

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
