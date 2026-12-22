import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
for tool in ("interior_kit", "meshkit", "check_mesh", "mesh_gate", "coplanar_check"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import build_interior
import check_mesh
import coplanar_check
import meshkit
import mesh_gate
import parts

SPECS = ROOT / "specs" / "mine"
MINE = ROOT / "assets" / "gen" / "mine"
BUDGETS = {"wall": 60, "ceiling": 60, "monster": 800}
PROP_BUDGET = 300


def budget(name):
    return BUDGETS.get(name.split("_")[0], PROP_BUDGET)


class MineAssetsTest(unittest.TestCase):
    def pieces(self):
        return json.loads((SPECS / "pieces.json").read_text(encoding="utf-8"))

    def test_committed_meshes_are_what_interior_kit_builds(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            build_interior.build(SPECS, out)
            built = sorted(path.relative_to(out).as_posix() for path in out.rglob("*") if path.is_file())
            committed = sorted(path.relative_to(MINE).as_posix() for path in MINE.rglob("*") if path.is_file() and (path.parent.name == "meshes" or path.name == "manifest.json") and path.parent.name != "audio")
            self.assertEqual(built, committed)
            for name in built:
                self.assertEqual((out / name).read_bytes(), (MINE / name).read_bytes(), name)

    def test_every_mesh_passes_the_gate_and_its_triangle_budget(self):
        for path in sorted((MINE / "meshes").glob("*.glb")):
            report = check_mesh.check(path)
            self.assertEqual(mesh_gate.failures(report), [], path.name)
            self.assertLess(report["triangles"], budget(path.stem), path.name)

    def test_no_two_boxes_share_a_face(self):
        for name, piece in self.pieces().items():
            self.assertEqual(coplanar_check.clashes(piece["parts"]), [], name)

    def test_wall_variants_meet_at_the_same_flat_edges(self):
        for name, piece in self.pieces().items():
            if not name.startswith("wall_"):
                continue
            points = np.concatenate(list(parts.build_piece(piece)["main"].merged().values())).reshape(-1, 3)
            front = points[points[:, 0] >= 0.0]
            edge = front[(np.abs(np.abs(front[:, 1]) - 1.5) < 1e-9) | (front[:, 2] < 1e-9) | (np.abs(front[:, 2] - 2.5) < 1e-9)]
            self.assertTrue(np.all(edge[:, 0] == 0.0), name)
            self.assertLessEqual(points[:, 0].max(), 0.22, name)

    def test_tube_caps_face_outwards(self):
        mesh = meshkit.Mesh().tube("wood", [[0, 0, 0], [0, 0, 1]], [0.5, 0.5], 6)
        triangles = mesh.merged()["wood"]
        normals = meshkit.face_normals(triangles)
        outward = np.einsum("ij,ij->i", normals, triangles.mean(axis=1) - np.array([0.0, 0.0, 0.5]))
        self.assertTrue(np.all(outward > 0))


if __name__ == "__main__":
    unittest.main()
