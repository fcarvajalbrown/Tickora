import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parents[2] / "tools"
for tool in ("model_list", "scan_import"):
    sys.path.insert(0, str(TOOLS / tool))
import glb
import model_list


def slab(length, height, width):
    corners = np.array([[0, 0, 0], [0, height, width], [length, 0, 0], [length, height, width]], dtype=float)
    faces = corners[np.array([[0, 1, 2], [2, 1, 3]])]
    rest = np.zeros((2, 3, 5))
    rest[..., 1] = 1.0
    return np.concatenate([faces, rest], axis=-1)


class ModelListTest(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        self.addCleanup(self.folder.cleanup)
        (self.root / "yard" / "meshes").mkdir(parents=True)
        (self.root / "code").mkdir()
        (self.root / "yard" / "meshes" / "dress_plank.glb").write_bytes(glb.written("dress_plank", {"wood": slab(2.0, 0.1, 0.5)}))

    def test_triangles_and_size_in_length_width_height(self):
        found = model_list.measure(self.root / "yard" / "meshes" / "dress_plank.glb")
        self.assertEqual(found["triangles"], 2)
        self.assertEqual(found["corners"], 4)
        self.assertEqual(found["size_cm"], [200.0, 50.0, 10.0])
        self.assertEqual(found["materials"], ["wood"])

    def test_a_turned_and_scaled_node_changes_the_size(self):
        half = 0.5 ** 0.5
        matrix = model_list.node_matrix({"rotation": [0.0, half, 0.0, half], "scale": [2.0, 1.0, 1.0], "translation": [0.0, 3.0, 0.0]})
        np.testing.assert_allclose(matrix @ [1.0, 0.0, 0.0, 1.0], [0.0, 3.0, -2.0, 1.0], atol=1e-9)

    def test_code_that_names_the_model_is_found_by_its_long_and_its_short_name(self):
        sources = {"a.rs": '"plank"', "b.rs": '"meshes/dress_plank.glb"', "c.rs": '"planks"', "d.rs": "plank"}
        self.assertEqual(model_list.used_in("dress_plank", sources), ["a.rs", "b.rs"])

    def test_placements_are_counted_from_the_layout(self):
        (self.root / "yard" / "layout.csv").write_text("piece,x_cm\ndress_plank,1\ndress_plank,2\nanchor_door,3\n", encoding="utf-8")
        self.assertEqual(model_list.placements(self.root / "yard"), {"dress_plank": 2, "anchor_door": 1})

    def test_the_list_can_be_read_by_a_program(self):
        (self.root / "code" / "look.rs").write_text('piece!("dress_plank")', encoding="utf-8")
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            model_list.main([str(self.root / "yard"), "--code", str(self.root / "code"), "--json"])
        [row] = json.loads(said.getvalue())
        self.assertEqual((row["folder"], row["name"], row["used_in"], row["placed"]), ("yard", "dress_plank", ["look.rs"], None))


if __name__ == "__main__":
    unittest.main()
