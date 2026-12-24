import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "mesh_gate"))

import mesh_gate


class MeshGateTest(unittest.TestCase):
    def test_touching_parts_and_round_parts_pass(self):
        report = {"winding_consistent": True, "open_edges": 0, "degenerate_triangles": 0, "non_manifold_edges": 80, "vertices_off_grid": 28}
        self.assertEqual(mesh_gate.failures(report), [])

    def test_open_edges_and_bad_winding_fail(self):
        report = {"winding_consistent": False, "open_edges": 3, "degenerate_triangles": 0}
        self.assertEqual(mesh_gate.failures(report), ["winding_consistent", "open_edges"])

    def test_a_fan_and_needles_fail(self):
        clean = {"winding_consistent": True, "open_edges": 0, "degenerate_triangles": 0, "pole": 12, "needles": 4, "needle_share": 0.075}
        self.assertEqual(mesh_gate.failures(clean), [])
        self.assertEqual(mesh_gate.failures({**clean, "pole": 13}), ["pole"])
        self.assertEqual(mesh_gate.failures({**clean, "needles": 5}), ["needles"])
        self.assertEqual(mesh_gate.failures({**clean, "needle_share": 0.08}), ["needle_share"])

    def test_every_exception_says_why_and_reaches_only_its_own_mesh(self):
        report = {"winding_consistent": True, "needles": 6}
        self.assertEqual(mesh_gate.failures(report, "facade"), [])
        self.assertEqual(mesh_gate.failures(report, "winch"), ["needles"])
        for name, entry in mesh_gate.LIMITS["exceptions"].items():
            self.assertGreater(len(entry["why"]), 40, name)


if __name__ == "__main__":
    unittest.main()
