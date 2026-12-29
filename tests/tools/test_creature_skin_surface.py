import sys
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "creatures"))

import judge
import skin_surface

skin_surface.SAMPLES = 400
MODEL = ROOT / "assets" / "gen" / "creatures" / "stooper.glb"
PYRAMID = np.array(((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 1)), float)
SIDES = np.array(((0, 2, 1), (0, 1, 3), (0, 3, 2), (1, 2, 3)))


class CreatureSurfaceTest(unittest.TestCase):
    def test_a_closed_shape_has_its_skin_outside(self):
        wrong, area = skin_surface.buried_or_inside_out(PYRAMID, SIDES)
        self.assertEqual(wrong.sum(), 0)
        wrong, _ = skin_surface.buried_or_inside_out(PYRAMID, SIDES[:, ::-1])
        self.assertAlmostEqual(wrong.sum() / area, 1)

    def test_hair_is_told_from_skin(self):
        self.assertFalse(judge.Creature(MODEL).hair().any())
        self.assertTrue(judge.Creature(MODEL.with_name("mare.glb")).hair().any())

    def test_a_way_through_the_body_is_counted(self):
        self.assertEqual(skin_surface.tunnels(PYRAMID, SIDES), 0)
        around, across = 6, 4
        turn, tilt = np.meshgrid(np.arange(around) * 2 * np.pi / around, np.arange(across) * 2 * np.pi / across, indexing="ij")
        far = 2 + np.cos(tilt)
        ring = np.stack([far * np.cos(turn), far * np.sin(turn), np.sin(tilt)], axis=2).reshape(-1, 3)
        at = np.arange(around * across).reshape(around, across)
        a, b, c, d = at, np.roll(at, -1, 0), np.roll(at, (-1, -1), (0, 1)), np.roll(at, -1, 1)
        faces = np.vstack([np.stack([a, b, c], 2).reshape(-1, 3), np.stack([a, c, d], 2).reshape(-1, 3)])
        self.assertEqual(skin_surface.tunnels(ring, faces), 1)

    def test_a_patch_pushed_through_the_body_is_found(self):
        creature = judge.Creature(MODEL)
        before = judge.skin_of(creature, judge.painted(MODEL)[0])
        chest = creature.places()[creature.names().index("cage"), :3, 3]
        near = np.linalg.norm(creature.points - chest, axis=1) < 0.16
        creature.points[near] = 2 * chest - creature.points[near]
        after = judge.skin_of(creature, judge.painted(MODEL)[0])
        self.assertGreater(after["buried"], before["buried"] + 0.02)
        self.assertTrue(judge.skin_faults(after, before))

    def test_a_black_patch_is_found(self):
        creature = judge.Creature(MODEL)
        skin = judge.painted(MODEL)[0]
        before = judge.skin_of(creature, skin)
        elbow = creature.places()[creature.names().index("fore_l"), :3, 3]
        near = np.linalg.norm(creature.points[creature.faces].mean(axis=1) - elbow, axis=1) < 0.06
        dark = skin.copy()
        for corners in creature.uvs[creature.faces[near]]:
            low, high = (corners.min(0) * len(skin)).astype(int), (corners.max(0) * len(skin)).astype(int) + 1
            dark[low[1]:high[1], low[0]:high[0]] = 0
        after = judge.skin_of(creature, dark)
        self.assertGreater(after["black_patch_cm2"], before["black_patch_cm2"] + 5)
        self.assertTrue(judge.skin_faults(after, before))

    def test_a_seam_between_two_colours_is_found(self):
        points = np.array(((0, 0, 0), (1, 0, 0), (0, 1, 0), (0, 0, 0), (1, 0, 0), (0, -1, 0)), float)
        faces = np.array(((0, 1, 2), (4, 3, 5)))
        uvs = np.array(((0.05, 0.05), (0.45, 0.05), (0.05, 0.45), (0.55, 0.05), (0.95, 0.05), (0.55, 0.45)))
        skin = np.full((64, 64, 3), 60, np.uint8)
        self.assertEqual(skin_surface.colour_steps(points, faces, uvs, skin)[0], 0)
        skin[:, 32:] = 200
        self.assertEqual(skin_surface.colour_steps(points, faces, uvs, skin)[0], 1)

    def test_skin_squeezed_into_a_corner_of_the_picture_is_found(self):
        points = np.array(((0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0), (2, 0, 0), (2, 1, 0)), float)
        faces = np.array(((0, 1, 2), (0, 2, 3), (1, 4, 5)))
        uvs = points[:, :2] / 4
        self.assertEqual(skin_surface.blurred(points, faces, uvs, 0.4).sum(), 0)
        uvs[4:, 0] = 0.26
        self.assertAlmostEqual(skin_surface.blurred(points, faces, uvs, 0.4).sum(), 0.5)

    def test_a_pose_that_turns_the_skin_inside_out_is_found(self):
        still = np.broadcast_to(np.eye(3), (4, 3, 3))
        self.assertEqual(skin_surface.turned_by_a_pose(PYRAMID, SIDES, PYRAMID, still).sum(), 0)
        self.assertGreater(skin_surface.turned_by_a_pose(PYRAMID, SIDES, PYRAMID * (1, 1, -1), still).sum(), 0.4)


if __name__ == "__main__":
    unittest.main()
