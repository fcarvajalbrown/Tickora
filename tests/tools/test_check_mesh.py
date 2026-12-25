import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
import trimesh

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "check_mesh"))
sys.path.insert(0, str(ROOT / "tools" / "mesh_gate"))
import check_mesh
import mesh_gate


def write_glb(mesh, folder, name):
    path = Path(folder) / name
    path.write_bytes(trimesh.Scene(mesh).export(file_type="glb"))
    return path


def grid_box(low, high):
    box = trimesh.creation.box(bounds=[low, high])
    box.vertices = np.round(box.vertices, 6)
    return box


class SizeAwareCheckTest(unittest.TestCase):
    def test_small_prop_passes_with_its_own_grid(self):
        with tempfile.TemporaryDirectory() as folder:
            pad = grid_box([0.0, 0.0, 0.0], [0.07, 0.11, 0.025])
            path = write_glb(pad, folder, "pad.glb")
            report = check_mesh.check(path, grid=0.005)
            self.assertAlmostEqual(report["volume_m3"], 0.0001925, delta=1e-6)
            self.assertTrue(report["clean"])

    def test_two_decilitre_prop_passes_on_the_default_grid(self):
        with tempfile.TemporaryDirectory() as folder:
            stamp = grid_box([0.0, 0.0, 0.0], [0.1, 0.05, 0.04])
            report = check_mesh.check(write_glb(stamp, folder, "stamp.glb"))
            self.assertAlmostEqual(report["volume_m3"], 0.0002, places=6)
            self.assertTrue(report["clean"])

    def test_degenerate_mesh_still_fails(self):
        with tempfile.TemporaryDirectory() as folder:
            box = grid_box([0.0, 0.0, 0.0], [0.1, 0.05, 0.04])
            flat = trimesh.Trimesh(vertices=np.vstack([box.vertices, [[0.0, 0.0, 0.0], [0.1, 0.0, 0.0], [0.2, 0.0, 0.0]]]), faces=np.vstack([box.faces, [[8, 9, 10]]]), process=False)
            report = check_mesh.check(write_glb(flat, folder, "flat.glb"), grid=0.005)
            self.assertGreater(report["degenerate_triangles"] + report["open_edges"], 0)
            self.assertFalse(report["clean"])

    def test_default_grid_is_one_centimetre(self):
        with tempfile.TemporaryDirectory() as folder:
            half = grid_box([0.0, 0.0, 0.0], [0.105, 0.05, 0.04])
            path = write_glb(half, folder, "half.glb")
            default = check_mesh.check(path)
            self.assertEqual(default["grid_m"], 0.01)
            self.assertGreater(default["vertices_off_grid"], 0)
            self.assertFalse(default["clean"])
            self.assertTrue(check_mesh.check(path, grid=0.005)["clean"])


def drum(sides, centre):
    angles = 2.0 * np.pi * np.arange(sides) / sides
    ring = np.stack([np.cos(angles), np.sin(angles)], axis=1)
    points = [np.column_stack([ring, np.full(sides, z)]) for z in (0.0, 1.0)]
    faces = []
    for k in range(sides):
        j = (k + 1) % sides
        faces += [(k, j, sides + j), (k, sides + j, sides + k)]
        if centre:
            faces += [(2 * sides, j, k), (2 * sides + 1, sides + k, sides + j)]
        elif 0 < k < sides - 1:
            faces += [(0, j, k), (sides, sides + k, sides + j)]
    middle = [[[0.0, 0.0, 0.0], [0.0, 0.0, 1.0]]] if centre else []
    return trimesh.Trimesh(vertices=np.concatenate([*points, *middle]), faces=faces, process=False)


class LayoutTest(unittest.TestCase):
    def report(self, mesh):
        with tempfile.TemporaryDirectory() as folder:
            return check_mesh.check(write_glb(mesh, folder, "part.glb"))

    def test_a_fan_fails_the_gate_at_its_centre(self):
        report = self.report(drum(24, True))
        self.assertEqual(report["pole"], 24)
        self.assertIn("pole", mesh_gate.failures(report))

    def test_needles_across_a_wide_face_fail_the_gate(self):
        report = self.report(drum(40, False))
        self.assertGreater(report["needles"], 4)
        self.assertIn("needles", mesh_gate.failures(report))

    def test_a_plank_is_thin_without_needles(self):
        report = self.report(grid_box([0.0, 0.0, 0.0], [3.0, 0.1, 0.02]))
        self.assertGreater(report["thin_triangles"], 0)
        self.assertEqual(report["needles"], 0)
        self.assertEqual(mesh_gate.failures(report), [])

    def test_boxes_that_touch_at_a_corner_are_not_a_pole(self):
        boxes = [grid_box([x, y, 0.0], [x + 1.0, y + 1.0, 1.0]) for x in (0.0, 1.0) for y in (0.0, 1.0)]
        self.assertLessEqual(self.report(trimesh.util.concatenate(boxes))["pole"], 6)


if __name__ == "__main__":
    unittest.main()
