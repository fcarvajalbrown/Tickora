import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "hand"))
import checks
import regrip

MESHES = ROOT / "assets" / "gen" / "hand" / "meshes"
FLESH_TRIANGLES = 5000


class TheHandOnTheCan(unittest.TestCase):
    def test_it_holds_the_bar_as_the_tests_of_the_game_ask(self):
        arm = checks.read_arm(MESHES / "hand_carry.glb")
        for name, passes, what in checks.can_hand(arm, checks.can_in_the_hand()):
            self.assertTrue(passes, f"{name}: {what}")

    def test_it_costs_no_more_triangles_than_before(self):
        self.assertLessEqual(len(checks.read_arm(MESHES / "hand_carry.glb")[checks.FLESH]), FLESH_TRIANGLES)

    def test_a_hand_already_closed_is_closed_where_it_was(self):
        hand = regrip.Hand(MESHES, checks.Bar(checks.can_in_the_hand()))
        self.assertLess(np.linalg.norm(hand.shift), 0.1)


if __name__ == "__main__":
    unittest.main()
