import importlib
import sys
import types
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "creatures"))
sys.modules.setdefault("openvdb", types.ModuleType("openvdb"))

import sdf

NAMES = ("stooper", "mare", "hide")
LEAST_SLOPE = 0.5


class CreatureShapesTest(unittest.TestCase):
    def test_no_warp_squeezes_the_skin_beside_it(self):
        for name in NAMES:
            creature = importlib.import_module(name)
            for warp in getattr(creature, "WARPS", []) + getattr(creature, "CLOSER", []):
                inner, outer, scale = warp["inner"], warp["outer"], warp["scale"]
                self.assertGreaterEqual((outer - scale * inner) / (outer - inner), LEAST_SLOPE, (name, warp))

    def test_every_view_names_a_pose_and_a_bone_that_are_there(self):
        for name in NAMES:
            creature = importlib.import_module(name)
            views = [view for group in creature.CLOSE_VIEWS.values() for view in group] + creature.PAIR_VIEWS
            self.assertLessEqual({view[1] for view in views}, set(creature.poses()), name)
            self.assertLessEqual({view[2] for view in views}, set(creature.SKELETON.names), name)

    def test_every_tooth_and_claw_is_cut_along_edges_it_has(self):
        for name in NAMES:
            for extra in importlib.import_module(name).extras():
                line = extra.get("seam") or sdf.whole_line(len(extra["verts"]), extra["faces"])
                edges = {tuple(sorted((face[i], face[(i + 1) % len(face)]))) for face in extra["faces"] for i in range(len(face))}
                cut = {tuple(sorted(pair)) for pair in zip(line[:-1], line[1:])}
                self.assertLessEqual(cut, edges, name)
                self.assertEqual(len(line), len(set(line)), name)

    def test_every_piece_of_the_jaw_faces_one_way(self):
        normals = np.vstack([np.eye(3), -np.eye(3)])
        self.assertEqual(sorted(sdf.side_of_a_box(normals)), list(range(6)))
        for name in ("stooper", "mare"):
            creature = importlib.import_module(name)
            path = next(path for kind, path, _ in creature.shells() if kind == "jaw")
            at = np.repeat([np.mean(path, axis=0) - (0, 0, 0.04)], 6, axis=0)
            self.assertEqual(len(set(creature.shell_of(at, normals))), 6, name)

    def test_the_skin_of_the_mare_lies_behind_her_ribs(self):
        mare = importlib.import_module("mare")
        rib = np.array((0.1, 0.17, 1.03))
        np.testing.assert_allclose(mare.behind_the_rib(rib), (0.1, 0.146, 1.03))

    def test_the_last_ribs_of_the_stooper_end_on_its_body(self):
        stooper = importlib.import_module("stooper")
        far = stooper.on_the_belly((0.076, 0.07, 1.607))
        self.assertLess(np.hypot(far[0], far[1]), 0.09)
        near = stooper.on_the_belly((0.02, 0.01, 1.607))
        np.testing.assert_allclose(near, (0.02, 0.01, 1.607))


if __name__ == "__main__":
    unittest.main()
