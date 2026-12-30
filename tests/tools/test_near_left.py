import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "near_things"))
other_paint = sys.modules.pop("paint", None)
import belongings
import shade
import sketch

sys.modules.pop("paint", None)
if other_paint is not None:
    sys.modules["paint"] = other_paint

HELD = ROOT / "assets" / "gen" / "near" / "meshes"
KIT_RIM_CM = (17.5, -18.8)
KIT_INSIDE_CM = ((17.0, -18.8), (16.0, -18.0), (7.3, -11.5), (2.9, -6.0))
MOST_SHADE_TRIANGLES = 1100
OLD_GATE_TRIANGLES = (2394, 158)
OLD_GATE_FILLS = ((1.307, 0.062, -1.18), (1.412, 1.259, 1.18))
OLD_WAGON_TRIANGLES = 10258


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

    def test_what_hangs_stays_before_the_wall_and_only_its_nail_goes_in(self):
        for name in ("near_coat", "near_bag"):
            points = spots(self.near[name])
            in_the_wall = points[points[:, 0] < 0.0]
            self.assertLess(np.abs(in_the_wall[:, 1:]).max(), 2.0, name)
            self.assertLess(points[:, 1].max(), 2.0, name)

    def test_the_jacket_hangs_open_with_its_lining_behind(self):
        corners = self.near["near_coat"]
        middle = corners[..., :3].mean(axis=1) * 100.0
        in_the_gap = middle[(np.abs(middle[:, 2]) < 2.0) & (middle[:, 1] < -30.0) & (corners[..., 3].mean(axis=1) > 0.5)]
        self.assertGreater(len(in_the_gap), 0)
        self.assertLess(in_the_gap[:, 0].max(), 5.0)

    def test_the_shoulders_fall_away_from_the_nail(self):
        points = spots(self.near["near_coat"])
        for aside, least_drop in ((8.0, 4.0), (14.0, 9.0), (18.0, 14.0)):
            beyond = points[np.abs(points[:, 2]) > aside]
            self.assertLess(beyond[:, 1].max(), -least_drop, aside)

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


class TheGate(unittest.TestCase):
    def setUp(self):
        self.near, self.far = (sketch.surfaces("near_gate", fine)["near_iron"] for fine in (True, False))

    def test_it_costs_no_more_than_the_loose_bars_did(self):
        self.assertLessEqual(len(self.near), OLD_GATE_TRIANGLES[0])
        self.assertLessEqual(len(self.far), OLD_GATE_TRIANGLES[1])

    def test_it_fills_the_space_of_the_old_one(self):
        for corners in (self.near, self.far):
            points = corners[..., :3].reshape(-1, 3)
            self.assertLess(np.abs(points.min(axis=0) - OLD_GATE_FILLS[0]).max(), 0.025)
            self.assertLess(np.abs(points.max(axis=0) - OLD_GATE_FILLS[1]).max(), 0.025)

    def test_every_face_looks_out_of_its_part(self):
        front = self.near[self.near[..., 3].mean(axis=1) > 0.9][..., 0]
        behind = self.near[self.near[..., 3].mean(axis=1) < -0.9][..., 0]
        self.assertGreater(front.mean(), behind.mean())


class TheRingOfTheWagon(unittest.TestCase):
    def test_the_wagon_costs_what_it_did(self):
        self.assertLessEqual(len(sketch.surfaces("near_wagon_wreck", True)["near_wagon"]), OLD_WAGON_TRIANGLES)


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
