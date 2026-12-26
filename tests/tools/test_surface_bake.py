import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "surface_bake"))
import material_file
import surface_bake

SIDE = 256
ROOT = Path(__file__).resolve().parents[2]


class SurfaceBakeTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.turns = np.arange(SIDE) / SIDE * 2.0 * np.pi
        source = self.root / "cc0" / "rock"
        source.mkdir(parents=True)
        for role, shape in (("Color", (SIDE, SIDE, 3)), ("Roughness", (SIDE, SIDE)), ("Displacement", (SIDE, SIDE)), ("AmbientOcclusion", (SIDE, SIDE))):
            wave = 130.0 + 35.0 * np.sin(3.0 * self.turns)[:, None] + 35.0 * np.cos(5.0 * self.turns)[None, :]
            Image.fromarray(np.broadcast_to(wave[..., None] if len(shape) == 3 else wave, shape).astype(np.uint8)).save(source / f"rock_{role}.png")
        Image.new("RGB", (SIDE, SIDE), (128, 128, 255)).save(source / "rock_NormalGL.png")
        (self.root / "small").mkdir()
        Image.new("RGB", (8, 8), (90, 70, 50)).save(self.root / "small" / "stone.png")
        looks = {"size": 128, "out": "small", "materials": {"stone": {"asset": "rock", "ao": 0.5, "height_shade": 0.3, "contrast": 1.2, "patches": [{"asset": "rock", "cover": 0.2, "tint": [0.5, 0.5, 0.5]}]}}}
        (self.root / "looks.json").write_text(json.dumps(looks), encoding="utf-8")
        self.spec = {"looks": "looks.json", "source_root": "cc0", "out": "made", "defaults": {"size": SIDE, "metal": 0.0, "rough": 1.0, "height": True}, "materials": {"stone": {"rough": 0.5}}}
        (self.root / "spec.json").write_text(json.dumps(self.spec), encoding="utf-8")

    def test_a_surface_gets_all_its_pictures_and_keeps_todays_light(self):
        out = self.root / "made"
        self.assertEqual(surface_bake.bake(self.root, self.spec, "stone", 2048, out), SIDE)
        for made in ("textures/stone.jpg", "textures/stone_surface.jpg", "normals/stone.jpg", "heights/stone.png"):
            with Image.open(out / made) as picture:
                self.assertEqual(picture.size, (SIDE, SIDE), made)
        today = surface_bake.mean_light(self.root / "small" / "stone.png").mean(axis=(0, 1))
        np.testing.assert_allclose(surface_bake.mean_light(out / "textures" / "stone.jpg").mean(axis=(0, 1)), today, rtol=0.05)
        members = json.loads((out / "materials" / "stone.material.json").read_text(encoding="utf-8"))
        self.assertEqual((members["format"], members["version"], members["rough"]), ("tickora-material", 0, 0.5))
        self.assertTrue((out / members["surface_picture"]).exists())

    def test_a_source_that_is_not_square_gets_square_bumps_of_length_one(self):
        source = self.root / "cc0" / "rock" / "rock_NormalGL.png"
        Image.new("RGB", (SIDE, SIDE + 2), (188, 100, 200)).save(source)
        vectors = surface_bake.bumps(source, 128) * 2.0 - 1.0
        self.assertEqual(vectors.shape, (128, 128, 3))
        np.testing.assert_allclose(np.linalg.norm(vectors, axis=-1), 1.0, atol=1e-5)
        self.assertGreater(vectors[..., 0].min(), 0.4)
        self.assertLess(vectors[..., 1].max(), -0.1)
        surface_bake.bake(self.root, self.spec, "stone", 2048, self.root / "made")

    def test_a_source_without_its_bumps_counts_as_missing(self):
        self.assertEqual(surface_bake.fetched(self.root, self.spec), (["rock"], []))
        (self.root / "cc0" / "rock" / "rock_NormalGL.png").unlink()
        self.assertEqual(surface_bake.fetched(self.root, self.spec), (["rock"], ["rock"]))

    def test_walls_and_floors_are_2048_and_nothing_else_is(self):
        spec = json.loads((ROOT / "specs/mine/large_surfaces.json").read_text(encoding="utf-8"))
        entries = {**spec["materials"], **spec["scans"]}
        large = {name for name, entry in entries.items() if entry["size"] > 1024}
        self.assertEqual(large, {"brick", "coal", "earth", "gravel", "ochre", "olive", "pale", "rock", "wall_coal", "wall_shale", "floor_rock", "moss_brick"})
        self.assertEqual({entries[name]["size"] for name in large}, {2048})

    def test_the_largest_size_holds_and_a_small_source_is_refused(self):
        self.assertEqual(surface_bake.bake(self.root, self.spec, "stone", 128, self.root / "made"), 128)
        with self.assertRaises(SystemExit):
            surface_bake.picture(self.root / "cc0" / "rock", "Color", "RGB", 512)

    def test_a_second_run_leaves_what_is_there(self):
        order = ["--spec", str(self.root / "spec.json"), "--root", str(self.root), "--out", str(self.root / "made")]
        surface_bake.main(order)
        picture = self.root / "made" / "textures" / "stone.jpg"
        picture.write_bytes(b"kept")
        surface_bake.main(order)
        self.assertEqual(picture.read_bytes(), b"kept")

    def test_a_shared_material_has_no_pictures_of_its_own_and_the_light_asked_for(self):
        self.spec["shared"] = {"dust": {"pictures_of": "stone", "like": "small/dust.png", "rough": 0.9}}
        Image.new("RGB", (8, 8), (30, 28, 26)).save(self.root / "small" / "dust.png")
        (self.root / "spec.json").write_text(json.dumps(self.spec), encoding="utf-8")
        order = ["--spec", str(self.root / "spec.json"), "--root", str(self.root), "--out", str(self.root / "made")]
        with self.assertRaises(SystemExit):
            surface_bake.main([*order, "--only", "dust"])
        surface_bake.main([*order, "--only", "dust", "stone"])
        dust, stone = (json.loads((self.root / "made" / "materials" / f"{name}.material.json").read_text(encoding="utf-8")) for name in ("dust", "stone"))
        for picture in ("color_picture", "surface_picture", "bumps_picture"):
            self.assertEqual(dust[picture], stone[picture])
        self.assertEqual(dust["rough"], 0.9)
        light = surface_bake.mean_light(self.root / "made" / dust["color_picture"]).mean(axis=(0, 1)) * dust["color"]
        np.testing.assert_allclose(light, surface_bake.mean_light(self.root / "small" / "dust.png").mean(axis=(0, 1)), rtol=0.01)

    def test_every_shared_material_of_the_mine_uses_pictures_that_are_made(self):
        spec = json.loads((ROOT / "specs/mine/large_surfaces.json").read_text(encoding="utf-8"))
        for name, entry in spec["shared"].items():
            self.assertIn(entry["pictures_of"], spec["materials"], name)
            self.assertNotIn(name, spec["materials"])
            self.assertTrue((ROOT / entry["like"]).exists(), name)

    def test_memory_counts_the_smaller_levels(self):
        self.assertAlmostEqual(surface_bake.card_memory([1024], "plain"), 1024 * 1024 * 12 * 4 / 3 / 1e6)
        self.assertAlmostEqual(surface_bake.card_memory([1024], "plain") / surface_bake.card_memory([1024], "packed"), 4.0)

    def test_the_mines_list_names_only_known_looks(self):
        spec = json.loads((ROOT / "specs/mine/large_surfaces.json").read_text(encoding="utf-8"))
        looks = json.loads((ROOT / spec["looks"]).read_text(encoding="utf-8"))["materials"]
        for name, entry in spec["materials"].items():
            self.assertIn("asset", {**looks.get(name, {}), **entry.get("look", {})}, name)
            self.assertEqual({**spec["defaults"], **entry}["size"] % 128, 0, name)

    def test_a_material_file_lists_members_in_the_engines_order(self):
        text = material_file.text({"bumps_picture": "normals/a.jpg", "metal": 1.0, "color_picture": "textures/a.jpg"})
        self.assertEqual(list(json.loads(text)), ["format", "version", "color_picture", "metal", "bumps_picture"])
        with self.assertRaises(ValueError):
            material_file.text({"roughness": 1.0})


if __name__ == "__main__":
    unittest.main()
