import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "scan_import"))
import glb
import scan_import
import walls

SPEC = json.loads((ROOT / "specs/mine/scans.json").read_text(encoding="utf-8"))


def post(height=4.0, half=0.1, at=(0.0, 0.0)):
    ring = np.array([[-half, -half], [half, -half], [half, half], [-half, half]])
    faces = []
    for index in range(4):
        (x0, z0), (x1, z1) = ring[index], ring[(index + 1) % 4]
        a, b = (x0, 0.0, z0), (x1, 0.0, z1)
        c, d = (x1, height, z1), (x0, height, z0)
        faces += [[a, c, b], [a, d, c]]
    points = np.array(faces) + np.array([at[0], 0.0, at[1]])
    flat = glb.unit(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]))
    return np.concatenate([points, np.repeat(flat[:, None], 3, axis=1), points[..., [0, 1]]], axis=-1)


class ScanImportTest(unittest.TestCase):
    def test_a_written_model_reads_back_the_same(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "post.glb"
            path.write_bytes(glb.written("post", {"wood": post()}))
            read = glb.Source(path).corners("post")
            with self.assertRaises(ValueError):
                glb.Source(path).corners("plank")
        np.testing.assert_allclose(read, post(), atol=1e-5)

    def test_a_file_cannot_name_a_picture_outside_its_folder(self):
        for uri in ("../a.jpg", "%2e%2e/a.jpg", "C:/a.jpg", "/a.jpg"):
            with self.subTest(uri=uri), self.assertRaises(ValueError):
                glb.inside(Path("folder"), uri)

    def test_a_cut_keeps_the_part_between_and_makes_no_corner_beyond(self):
        cut = scan_import.clipped(scan_import.clipped(post(), 1, 1.0, True), 1, 2.5, False)
        low, high = scan_import.box(cut)
        self.assertAlmostEqual(low[1], 1.0)
        self.assertAlmostEqual(high[1], 2.5)
        sides = np.linalg.norm(np.cross(cut[:, 1, :3] - cut[:, 0, :3], cut[:, 2, :3] - cut[:, 0, :3]), axis=1).sum() / 2.0
        self.assertAlmostEqual(sides, 4 * 0.2 * 1.5)
        np.testing.assert_allclose(cut[..., 7], cut[..., 1], atol=1e-9)

    def test_loose_parts_are_told_apart(self):
        found = scan_import.islands(np.concatenate([post(at=(2.0, 0.0)), post(at=(-2.0, 0.0))]))
        self.assertEqual([len(island) for island in found], [8, 8])
        self.assertLess(scan_import.box(found[0])[1][0], 0.0)

    def test_a_post_stands_and_a_cap_lies_at_the_size_asked(self):
        standing = scan_import.placed(post(at=(3.0, 1.0)), {"stand": True, "keep_cm": [60, 265], "thick_cm": 22, "foot_cm": -3})
        low, high = scan_import.box(standing)
        np.testing.assert_allclose(low, [-0.11, -0.03, -0.11], atol=1e-9)
        np.testing.assert_allclose(high, [0.11, 2.02, 0.11], atol=1e-9)
        lying = scan_import.placed(post(), {"stand": True, "keep_cm": [20, 324], "thick_cm": 19, "lay": True})
        low, high = scan_import.box(lying)
        np.testing.assert_allclose(low, [-0.095, 0.0, -1.52], atol=1e-9)
        np.testing.assert_allclose(high, [0.095, 0.19, 1.52], atol=1e-9)

    def test_every_level_of_every_piece_has_fewer_triangles_than_the_one_before(self):
        for name, piece in SPEC["pieces"].items():
            self.assertEqual(piece["triangles"], sorted(piece["triangles"], reverse=True), name)
            self.assertEqual(len(piece["triangles"]), len(SPEC["levels"]), name)
            self.assertIn(piece["picture"], SPEC["pictures"], name)


class WallTest(unittest.TestCase):
    def setUp(self):
        self.entry = SPEC["walls"]
        turns = np.arange(256) / 256 * 2.0 * np.pi
        self.height = (0.5 + 0.25 * np.sin(3 * turns)[None, :] + 0.25 * np.cos(4 * turns)[:, None]).astype(np.float32)

    def made(self, seed, level):
        return walls.wall(self.entry, self.height, seed, *self.entry["grid"][level])

    def edge(self, wall):
        points = wall[..., :3].reshape(-1, 3)
        return {tuple(point) for point in np.round(points[np.abs(np.abs(points[:, 2]) - 1.5) < 1e-6], 5) + 0.0}

    def test_all_walls_of_a_level_share_one_straight_edge(self):
        for level in range(3):
            first = self.edge(self.made(1, level))
            self.assertEqual(first, self.edge(self.made(2, level)))
            self.assertEqual({point[0] for point in first}, {0.0})

    def test_no_wall_reaches_the_player_or_opens_a_gap_at_floor_and_roof(self):
        for seed in range(5):
            points = self.made(seed, 0)[..., :3].reshape(-1, 3)
            self.assertLessEqual(points[:, 0].max(), 0.1)
            self.assertGreaterEqual(points[:, 0].min(), -0.08)
            shut = (points[:, 1] < 1e-6) | (points[:, 1] > 2.14)
            self.assertGreaterEqual(points[shut, 0].min(), -1e-9)

    def test_walls_differ_and_face_the_tunnel(self):
        one, other = self.made(1, 0), self.made(2, 0)
        self.assertGreater(np.abs(one[..., 0] - other[..., 0]).max() if one.shape == other.shape else 1.0, 0.005)
        flat = np.cross(one[:, 1, :3] - one[:, 0, :3], one[:, 2, :3] - one[:, 0, :3])
        self.assertTrue((flat[:, 0] > 0.0).all())
        self.assertTrue(((one[..., 3:6] * flat[:, None]).sum(axis=-1) > 0.0).all())

    def test_the_layers_cover_the_wall_once_with_coal_below_and_shale_above(self):
        level = np.full((250, 250), 0.5, dtype=np.float32)
        share = walls.shares(self.entry, level, level)
        np.testing.assert_allclose(share.sum(axis=-1), 1.0, atol=1e-6)
        self.assertTrue((share[-10:, :, 0] == 1.0).all())
        self.assertTrue((share[:10, :, 3] == 1.0).all())

    def test_bumps_that_became_shape_leave_the_bump_picture(self):
        turns = np.arange(256) / 256 * 2.0 * np.pi
        slope = np.broadcast_to(0.3 * np.sin(turns), (256, 256))
        vectors = glb.unit(np.stack([slope, np.zeros_like(slope), np.ones_like(slope)], axis=-1))
        left = walls.fine_only(vectors * 0.5 + 0.5, 4.0) * 2.0 - 1.0
        self.assertLess(np.abs(left[..., 0]).max(), 0.02)


if __name__ == "__main__":
    unittest.main()
