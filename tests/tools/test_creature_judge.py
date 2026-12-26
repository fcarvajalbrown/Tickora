import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "creatures"))

import judge

MODELS = ROOT / "assets" / "gen" / "creatures"


class CreatureJudgeTest(unittest.TestCase):
    def judged(self, *arguments):
        return judge.main([*map(str, arguments), "--frames", "3"])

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


if __name__ == "__main__":
    unittest.main()
