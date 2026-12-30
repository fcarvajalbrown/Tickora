import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "hand"))
import checks
import seen

HAND = ROOT / "assets" / "gen" / "hand" / "meshes"


class TheHeldArmsPassWhatTheGameAsks(unittest.TestCase):
    def test_the_hand_on_the_can(self):
        can = np.concatenate(list(seen.triangles(ROOT / "assets" / "gen" / "near" / "meshes" / "near_can.glb").values()))
        can = seen.yawed((can - seen.CAN_HANDLE) * seen.CAN_SCALE, seen.CAN_YAW)
        for name, passes, what in checks.can_hand(checks.read_arm(HAND / "hand_carry.glb"), can):
            self.assertTrue(passes, f"{name}: {what}")

    def test_both_legs_of_the_wire_are_seen(self):
        for name, passes, what in checks.lamp_hand(checks.read_arm(HAND / "hand_lamp.glb"), seen.triangles(HAND / "hand_lantern.glb")):
            self.assertTrue(passes, f"{name}: {what}")


if __name__ == "__main__":
    unittest.main()
