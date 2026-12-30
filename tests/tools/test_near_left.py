import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "near_things"))
other_paint = sys.modules.pop("paint", None)
import belongings
import shade

sys.modules.pop("paint", None)
if other_paint is not None:
    sys.modules["paint"] = other_paint

HELD = ROOT / "assets" / "gen" / "near" / "meshes"
KIT_RIM_CM = (17.5, -18.8)
KIT_INSIDE_CM = ((17.0, -18.8), (16.0, -18.0), (7.3, -11.5), (2.9, -6.0))
MOST_SHADE_TRIANGLES = 1100


def spots(corners):
    return corners[..., :3].reshape(-1, 3) * 100.0


class WhatTheMinersLeft(unittest.TestCase):
    def setUp(self):
        self.near, self.far = ({name: belongings.made(name, level) for name in belongings.THINGS} for level in (belongings.NEAR, belongings.FAR))

    def test_each_thing_is_cheap_and_its_far_mesh_costs_a_quarter(self):
        for name, corners in self.near.items():
            self.assertLess(len(corners), belongings.MOST_TRIANGLES, name)
            self.assertLessEqual(4 * len(self.far[name]), len(corners), name)

    def test_a_far_mesh_fills_the_space_of_the_near_one(self):
        for name, corners in self.near.items():
            for end in (np.min, np.max):
                apart = np.abs(end(spots(corners), axis=0) - end(spots(self.far[name]), axis=0))
                self.assertLess(apart.max(), 3.0, name)

    def test_the_jacket_hangs_before_the_wall_and_only_its_nail_goes_in(self):
        points = spots(self.near["near_coat"])
        in_the_wall = points[points[:, 0] < 0.0]
        self.assertLess(np.abs(in_the_wall[:, 1:]).max(), 2.0)

    def test_what_is_laid_rests_on_the_ground(self):
        for name in ("near_cap", "near_dinner"):
            low = spots(self.near[name])[:, 1].min()
            self.assertTrue(-0.1 < low < 0.5, f"{name} {low}")

    def test_corners_are_whole_and_stay_on_the_sheet(self):
        for corners in (*self.near.values(), *self.far.values()):
            self.assertTrue(np.isfinite(corners).all())
            self.assertTrue(((corners[..., 6:8] >= 0.0) & (corners[..., 6:8] <= 1.0)).all())
            self.assertTrue(np.allclose(np.linalg.norm(corners[..., 3:6], axis=-1), 1.0, atol=1e-3))

    def test_the_held_files_are_those_the_script_makes(self):
        for made, end in ((self.near, ""), (self.far, "_far")):
            for name, corners in made.items():
                held = belongings.glb.Source(HELD / f"{name}{end}.glb").document
                self.assertEqual(held["accessors"][held["meshes"][0]["primitives"][0]["indices"]]["count"], 3 * len(corners), name)


class TheShade(unittest.TestCase):
    def test_the_rolled_rim_hides_the_rim_of_the_kit(self):
        bead = np.array(shade.OUTSIDE_CM[3:])
        self.assertGreater(bead[:, 0].max(), KIT_RIM_CM[0])
        self.assertLess(bead[:, 1].min(), KIT_RIM_CM[1])
        self.assertLess(bead[:, 0].min(), KIT_INSIDE_CM[1][0])

    def test_the_lining_lies_before_the_kits_own_and_joins_the_rim(self):
        inside = np.array(KIT_INSIDE_CM)[::-1]
        for out, high in shade.LINING_CM:
            if high < -6.0:
                self.assertLess(out, np.interp(-high, -inside[:, 1], inside[:, 0]) - 0.3)
        self.assertEqual(shade.OUTSIDE_CM[-1], shade.LINING_CM[0])

    def test_the_lining_faces_the_bulb_and_the_outside_faces_out(self):
        lining = shade.lining()
        self.assertLess((lining[..., 3] * lining[..., 0] + lining[..., 5] * lining[..., 2]).max(), 0.0)
        for corners in (lining, shade.outside()):
            self.assertLess(len(corners), MOST_SHADE_TRIANGLES)
            faces = np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3])
            self.assertGreater((faces * corners[..., 3:6].mean(axis=1)).sum(axis=1).min(), 0.0)

    def test_the_lining_is_brightest_beside_the_bulb(self):
        tones = np.array(shade.LINING_LIGHT)
        self.assertEqual(int(tones.argmax()), 3)
        self.assertLess(max(tones[0], tones[-1]), 0.5)


if __name__ == "__main__":
    unittest.main()
