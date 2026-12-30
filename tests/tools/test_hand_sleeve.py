import json
import sys
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "hand"))
import outline
import resleeve
import seen
import sleeve

HAND = ROOT / "assets" / "gen" / "hand"
SLEEVE_TRIANGLES = 2928
RING_KEYS = outline.RING_KEYS
STEEPEST_AT_THE_ELBOW, ELBOW_FROM = 0.4, 0.45
HILL_TO_HOLLOW_CM = 0.5
HANGS_CM = 0.15
OPEN_WITHIN_CM = 6.0


def rings_of(name):
    return outline.rings_of(dict(seen.preview.corners_of(HAND / "meshes" / f"{name}.glb"))["hand_sleeve"])


middle = outline.middle


class TheSleeveOfAHeldArm(unittest.TestCase):
    def test_it_costs_no_more_triangles_than_before(self):
        for name in resleeve.HELD:
            corners = dict(seen.preview.corners_of(HAND / "meshes" / f"{name}.glb"))["hand_sleeve"]
            self.assertEqual(len(corners), SLEEVE_TRIANGLES, name)

    def test_the_held_files_are_those_the_script_makes(self):
        frames = json.loads(resleeve.FRAMES.read_text(encoding="utf-8"))
        for name in resleeve.HELD:
            made = resleeve.resleeved(HAND / "meshes" / f"{name}.glb", frames[name])["hand_sleeve"]
            held = dict(seen.preview.corners_of(HAND / "meshes" / f"{name}.glb"))["hand_sleeve"][..., :8]
            self.assertEqual(made.shape, held.shape, name)
            self.assertLess(np.abs(np.sort(made.reshape(-1, 8), axis=0) - np.sort(held.reshape(-1, 8), axis=0)).max(), 2e-5, name)

    def test_every_ring_has_its_own_place_along_the_arm(self):
        for name in resleeve.HELD:
            lining = [round(part * RING_KEYS) for part in sleeve.LINING_IS_PAINTED]
            whole = [ring for part, ring, _ in rings_of(name) if round(part * RING_KEYS) not in lining]
            self.assertEqual(len(whole), sleeve.ALONG + 1, name)
            self.assertEqual({len(ring) for ring in whole}, {sleeve.ROUND + 1}, name)

    def test_no_groove_runs_across_it_at_the_elbow(self):
        for name in resleeve.HELD:
            self.assertLess(outline.steepest(rings_of(name)), STEEPEST_AT_THE_ELBOW - 0.015, name)

    def test_folds_break_its_outline_at_wrist_and_elbow(self):
        for name in resleeve.HELD:
            self.assertGreater(min(outline.hills(rings_of(name), outline.PLACED[name])), HILL_TO_HOLLOW_CM + 0.04, name)

    def test_its_cuff_hangs_open_below_the_wrist(self):
        for name in resleeve.HELD:
            _, cuff, turns = rings_of(name)[0]
            high = cuff[:, 2] - middle(cuff, turns)[2]
            self.assertGreater(-high.min() - high.max(), HANGS_CM, name)

    def test_it_is_open_only_at_its_cuff_and_at_the_end_the_game_closes(self):
        for name in resleeve.HELD:
            corners = np.round(seen.triangles(HAND / "meshes" / f"{name}.glb")["hand_sleeve"] * 1000.0).astype(np.int64)
            edges = {}
            for face in corners:
                for start, end in ((0, 1), (1, 2), (2, 0)):
                    ends = tuple(sorted((tuple(face[start]), tuple(face[end]))))
                    if ends[0] != ends[1]:
                        edges[ends] = edges.get(ends, 0) + 1
            open_at = np.array([ends[0] for ends, faces in edges.items() if faces == 1]) / 1000.0
            rings = rings_of(name)
            (_, cuff, turns), (_, end, end_turns) = rings[0], rings[-1]
            self.assertGreater(len(open_at), 0, name)
            at_the_end = np.linalg.norm(open_at[:, None, :] - np.round(end * 1000.0)[None] / 1000.0, axis=2).min(axis=1) < 1e-6
            self.assertLess(np.linalg.norm(open_at[~at_the_end] - middle(cuff, turns), axis=1).max(), OPEN_WITHIN_CM, name)


class TheClothOfTheSleeve(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.whole, cls.modelled = sleeve.fine_field()
        cls.step = sleeve.LONG_M / sleeve.FINE_ALONG

    def test_a_fold_has_a_sharp_side_that_the_mesh_alone_cannot_hold(self):
        steep = np.abs(np.gradient(self.whole, self.step, axis=0))
        in_the_mesh = np.abs(np.gradient(self.modelled, self.step, axis=0))
        self.assertGreater(steep.max(), 1.0)
        self.assertLess(in_the_mesh[round(0.5 * sleeve.FINE_ALONG) :].max(), STEEPEST_AT_THE_ELBOW)
        self.assertGreater(np.abs(self.whole - self.modelled).max(), 0.002)

    def test_five_folds_or_more_stand_at_the_cuff_and_five_at_the_elbow(self):
        for low, high in ((0.03, 0.11), (0.165, 0.27)):
            folds = [fold for fold in sleeve.FOLDS if low <= fold[0] < high and fold[2] >= 0.005]
            self.assertGreaterEqual(len(folds), 5, (low, high))

    def test_the_relief_picture_carries_what_the_mesh_leaves_out(self):
        bumps = np.asarray(Image.open(HAND / "normals" / "hand_sleeve.jpg").convert("RGB"), float) / 255.0 * 2.0 - 1.0
        leaning = np.hypot(bumps[..., 0], bumps[..., 1]) / np.maximum(bumps[..., 2], 1e-3)
        self.assertEqual(bumps.shape[0], 2048)
        self.assertGreater(float((leaning > 0.5).mean()), 0.02)
        self.assertLess(float((leaning > 0.5).mean()), 0.3)

    def test_the_cloth_is_dirtiest_at_the_cuff_and_stays_dark_and_dull(self):
        colour = np.asarray(Image.open(HAND / "textures" / "hand_sleeve.jpg").convert("L"), float)
        band = round(sleeve.BAND_M / sleeve.LONG_M * len(colour))
        self.assertLess(colour[-band:].mean(), 0.85 * colour[: -3 * band].mean())
        told = json.loads((HAND / "materials" / "hand_sleeve.material.json").read_text(encoding="utf-8"))
        self.assertLessEqual(told["shine"], 0.15)


if __name__ == "__main__":
    unittest.main()
