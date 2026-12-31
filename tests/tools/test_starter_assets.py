import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
for tool in ("interior_kit", "meshkit", "credits", "check_mesh", "mesh_gate"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import build_credits
import build_interior
import check_mesh
import mesh_gate
from PIL import Image

STARTER = ROOT / "templates" / "starter"
ART = STARTER / "art"
ASSETS = STARTER / "assets"
UNTEXTURED = {"bottle_glass", "glass", "void"}


def load(path):
    return json.loads(path.read_text(encoding="utf-8"))


class StarterAssets(unittest.TestCase):
    def test_every_mesh_rebuilds_as_committed(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            build_interior.build(ART / "meshes", out)
            self.assertEqual(load(out / "manifest.json"), load(ASSETS / "manifest.json"))
            built = {path.name: path.read_bytes() for path in (out / "meshes").glob("*.glb")}
            committed = {path.name: path.read_bytes() for path in (ASSETS / "meshes").glob("*.glb")}
            self.assertEqual(built, committed)

    def test_every_mesh_passes_the_gate(self):
        for path in sorted((ASSETS / "meshes").glob("*.glb")):
            self.assertEqual(mesh_gate.failures(check_mesh.check(path), path.stem), [], path.name)

    def test_every_small_thing_is_light_and_has_one_material(self):
        for path in sorted((ASSETS / "meshes" / "things").glob("*.glb")):
            data = path.read_bytes()
            document = json.loads(data[20:20 + int.from_bytes(data[12:16], "little")])
            parts = [part for mesh in document["meshes"] for part in mesh["primitives"]]
            triangles = sum(document["accessors"][part["indices"]]["count"] // 3 for part in parts)
            self.assertLessEqual(triangles, 2000, path.name)
            self.assertEqual(len(document["materials"]), 1, path.name)
            material = load(ASSETS / "materials" / f"{document['materials'][0]['name']}.material.json")
            for picture in (value for member, value in material.items() if member.endswith("_picture")):
                with Image.open(ASSETS / picture) as opened:
                    self.assertLessEqual(max(opened.size), 512, picture)
            if "glow" not in path.stem:
                self.assertLessEqual({"color_picture", "surface_picture", "bumps_picture"}, set(material), path.name)

    def test_every_small_thing_comes_from_a_listed_source(self):
        spec = load(ART / "things.json").values()
        surfaces = {row["asset"] for row in load(ART / "cc0_textures.json")}
        models = {row["asset"] for row in load(ART / "cc0_models.json")}
        for entry in spec:
            self.assertLessEqual({entry[role] for role in ("iron", "rust", "paper") if role in entry}, surfaces)
            self.assertLessEqual({entry["model"].split("/")[0]} if "model" in entry else set(), models)

    def test_every_surface_has_a_texture(self):
        used = {name for mesh in load(ASSETS / "manifest.json")["meshes"].values() for name in mesh["materials"]}
        self.assertEqual(used - UNTEXTURED, set(load(ASSETS / "textures" / "materials.json")))

    def test_every_sound_is_the_file_its_table_names(self):
        table = load(ASSETS / "audio" / "manifest.json")
        self.assertEqual(set(table), set(load(ART / "bake.json")["sounds"]))
        for name, entry in table.items():
            data = (ASSETS / "audio" / entry["file"]).read_bytes()
            self.assertEqual(hashlib.sha256(data).hexdigest(), entry["sha256"], name)

    def test_every_source_is_cc0_and_credited(self):
        textures = load(ART / "cc0_textures.json")
        sounds = {row["file"]: row for row in load(ART / "bigsoundbank.json")}
        for row in [*textures, *sounds.values(), *load(ART / "cc0_models.json")]:
            self.assertIn("CC0", row["licence"])
        baked = {entry["asset"] for entry in load(ART / "psx_bake.json")["materials"].values()}
        self.assertLessEqual(baked, {row["asset"] for row in textures})
        for source in [source for name in ("synth", "synth_things") for source in load(ART / f"{name}.json")["sources"].values()]:
            row = sounds[Path(source["path"]).name]
            self.assertEqual(source["sha256"], row["sha256"])
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder) / "CREDITS.md"
            build_credits.main(["--spec", str(ART / "credits.json"), "--root", str(STARTER), "--out", str(out)])
            self.assertEqual(out.read_text(encoding="utf-8"), (ASSETS / "CREDITS.md").read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
