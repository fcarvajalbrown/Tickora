import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
for tool in ("interior_kit", "meshkit", "check_mesh"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import build_interior
import check_mesh

SPECS = ROOT / "specs" / "mine_dream"
DREAM = ROOT / "assets" / "gen" / "dream"
PIECE_BUDGET = 400


class DreamAssetsTest(unittest.TestCase):
    def test_committed_meshes_are_what_interior_kit_builds(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            build_interior.build(SPECS, out)
            built = sorted(path.relative_to(out).as_posix() for path in out.rglob("*") if path.is_file())
            committed = sorted(path.relative_to(DREAM).as_posix() for path in DREAM.rglob("*") if path.is_file())
            self.assertEqual(built, committed)
            for name in built:
                self.assertEqual((out / name).read_bytes(), (DREAM / name).read_bytes(), name)

    def test_every_piece_stays_within_its_budget(self):
        for path in sorted((DREAM / "meshes").glob("*.glb")):
            self.assertLess(check_mesh.check(path)["triangles"], PIECE_BUDGET, path.name)


if __name__ == "__main__":
    unittest.main()
