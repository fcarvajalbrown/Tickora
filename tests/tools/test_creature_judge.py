import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "creatures"))

import judge
import skin_surface

skin_surface.SAMPLES = 400

MODELS = ROOT / "assets" / "gen" / "creatures"


class CreatureJudgeTest(unittest.TestCase):
    def judged(self, *arguments):
        return judge.main([*map(str, arguments), "--frames", "3", "--forgive-the-skin"])

    def test_every_creature_keeps_its_own_bones_clips_and_reach(self):
        for name in ("stooper", "mare", "hide"):
            model = MODELS / f"{name}.glb"
            self.assertEqual(self.judged(model, "--like", model), 0, name)

    def test_the_far_mesh_moves_as_the_near_one(self):
        for name in ("stooper", "mare", "hide"):
            far = MODELS / f"{name}_far.glb"
            self.assertEqual(self.judged(far, "--like", MODELS / f"{name}.glb", "--slack", "6"), 0, name)

    def test_another_skeleton_and_too_many_triangles_are_faults(self):
        self.assertEqual(self.judged(MODELS / "mare.glb", "--like", MODELS / "stooper.glb"), 1)
        self.assertEqual(self.judged(MODELS / "stooper.glb", "--budget", "100"), 1)

    def test_a_black_an_empty_and_a_turned_picture_are_faults(self):
        path = MODELS / "hide.glb"
        creature = judge.Creature(path)
        skin, normal = judge.painted(path)
        empty = np.full_like(normal, (128, 128, 255))
        self.assertEqual(judge.bake_faults(creature, skin, normal), [])
        for one, other in ((skin * 0, normal), (skin, normal * 0), (skin, empty), (skin[::-1], normal)):
            self.assertEqual(len(judge.bake_faults(creature, one, other)), 1)


if __name__ == "__main__":
    unittest.main()
