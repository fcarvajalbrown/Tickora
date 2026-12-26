import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
import soundfile
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
for tool in ("interior_kit", "meshkit", "check_mesh", "mesh_gate", "coplanar_check", "cc0_textures", "credits"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import build_credits
import build_interior
import check_mesh
import coplanar_check
import meshkit
import mesh_gate
import parts
import psx_bake

SPECS = ROOT / "specs" / "mine"
MINE = ROOT / "assets" / "gen" / "mine"
BUDGETS = {"wall": 60, "ceiling": 60, "monster": 1600, "hand": 2500}
PROP_BUDGET = 300
OBJECT_BUDGETS = {"generator": 2700, "generator_wheel": 400, "generator_needle": 80, "generator_led": 80, "fuel_can": 800, "lift": 1300, "hand_lamp": 2800, "hand_lamp_flame": 100, "hand_lamp_shutter": 400, "dress_cart_wreck": 600}
COMMITTED_LIMIT = 16 * 1024 * 1024
AUDIO = MINE / "audio"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def budget(name):
    if name in OBJECT_BUDGETS:
        return OBJECT_BUDGETS[name] + 1
    return BUDGETS.get(name.split("_")[0], PROP_BUDGET)


class MineAssetsTest(unittest.TestCase):
    def pieces(self):
        return build_interior.load_pieces(SPECS)

    def test_committed_meshes_are_what_interior_kit_builds(self):
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            build_interior.build(SPECS, out)
            built = sorted(path.relative_to(out).as_posix() for path in out.rglob("*") if path.is_file())
            committed = sorted(path.relative_to(MINE).as_posix() for path in [*(MINE / "meshes").iterdir(), MINE / "manifest.json"])
            self.assertEqual(built, committed)
            for name in built:
                self.assertEqual((out / name).read_bytes(), (MINE / name).read_bytes(), name)

    def test_every_mesh_passes_the_gate_and_its_triangle_budget(self):
        for path in sorted((MINE / "meshes").glob("*.glb")):
            report = check_mesh.check(path)
            self.assertEqual(mesh_gate.failures(report, path.stem), [], path.name)
            self.assertLess(report["triangles"], budget(path.stem), path.name)

    def test_no_two_boxes_share_a_face(self):
        for name, piece in self.pieces().items():
            self.assertEqual(coplanar_check.clashes(piece["parts"]), [], name)

    def test_wall_variants_meet_on_the_same_flat_edges(self):
        for suffix in ("main", "far"):
            edges = []
            for name, piece in self.pieces().items():
                if not name.startswith("gallery_wall_"):
                    continue
                points = np.concatenate(list(parts.build_piece(piece)[suffix].merged().values())).reshape(-1, 3)
                edge = points[(points[:, 0] >= 0.0) & (np.abs(np.abs(points[:, 1]) - 1.5) < 1e-9)]
                self.assertTrue(np.all(edge[:, 0] == 0.0), name)
                self.assertLessEqual(points[:, 0].max(), 0.1005, name)
                edges.append({tuple(point) for point in np.round(edge, 3)})
            self.assertEqual(len(edges), 5)
            self.assertTrue(all(edge == edges[0] for edge in edges), suffix)

    def test_no_wall_face_is_a_ledge_seen_edge_on(self):
        for name, piece in self.pieces().items():
            if not name.startswith("gallery_wall_"):
                continue
            for suffix, mesh in parts.build_piece(piece).items():
                triangles = np.concatenate(list(mesh.merged().values()))
                front = triangles[triangles[:, :, 0].min(axis=1) >= 0.0]
                normals = meshkit.face_normals(front)
                self.assertGreater(len(front), 0, name)
                self.assertGreater(normals[:, 0].min(), 0.25, f"{name} {suffix}")

    def test_rail_heads_face_up_and_not_into_the_rail(self):
        for name, piece in self.pieces().items():
            if not name.startswith("gallery_rail"):
                continue
            steel = parts.build_piece(piece)["main"].merged()["steel"]
            upward = steel[meshkit.face_normals(steel)[:, 2] > 0.9]
            self.assertGreater(len(upward), 0, name)
            self.assertTrue(np.all(upward[:, :, 2] == steel[:, :, 2].max()), name)

    def test_tube_caps_face_outwards(self):
        mesh = meshkit.Mesh().tube("wood", [[0, 0, 0], [0, 0, 1]], [0.5, 0.5], 6)
        triangles = mesh.merged()["wood"]
        normals = meshkit.face_normals(triangles)
        outward = np.einsum("ij,ij->i", normals, triangles.mean(axis=1) - np.array([0.0, 0.0, 0.5]))
        self.assertTrue(np.all(outward > 0))

    def test_every_baked_sound_matches_its_manifest_and_format(self):
        manifest = json.loads((AUDIO / "manifest.json").read_text(encoding="utf-8"))
        spec = json.loads((SPECS / "bake.json").read_text(encoding="utf-8"))
        synth = json.loads((SPECS / "synth.json").read_text(encoding="utf-8"))
        self.assertEqual(sorted(manifest), sorted(spec["sounds"]))
        self.assertEqual(sorted(manifest), sorted(synth["sounds"]))
        self.assertEqual(sorted(path.name for path in AUDIO.glob("*.wav")), sorted(row["file"] for row in manifest.values()))
        for name, row in manifest.items():
            path = AUDIO / row["file"]
            self.assertEqual(digest(path), row["sha256"], name)
            info = soundfile.info(str(path))
            self.assertEqual((info.samplerate, info.channels, info.subtype), (row.get("sample_rate", spec["sample_rate"]), 1, "PCM_16"), name)
            self.assertLess(row["peak_dbfs"], 0.0, name)

    def test_every_recorded_source_is_cc0_and_pinned(self):
        records = {row["page"]: row for row in json.loads((SPECS / "bigsoundbank.json").read_text(encoding="utf-8"))}
        for key, source in json.loads((SPECS / "synth.json").read_text(encoding="utf-8"))["sources"].items():
            self.assertEqual(source["licence"], "CC0 1.0", key)
            self.assertEqual(source["sha256"], records[source["url"]]["sha256"], key)

    def test_textures_are_small_powers_of_two_from_cc0_records(self):
        spec = json.loads((SPECS / "psx_bake.json").read_text(encoding="utf-8"))
        records = {row["asset"]: row for row in json.loads((SPECS / "cc0_textures.json").read_text(encoding="utf-8"))}
        self.assertEqual(sorted(path.stem for path in (MINE / "textures").glob("*.png")), sorted([*spec["materials"], "plaque", "sacking"]))
        for name, entry in spec["materials"].items():
            self.assertEqual(records[entry["asset"]]["licence"], "CC0 1.0", name)
            with Image.open(MINE / "textures" / f"{name}.png") as image:
                self.assertEqual((image.mode, image.size), ("RGB", (spec["size"], spec["size"])), name)

    def test_baked_textures_match_their_downloads_when_present(self):
        spec = json.loads((SPECS / "psx_bake.json").read_text(encoding="utf-8"))
        if not (ROOT / spec["source_root"]).is_dir():
            self.skipTest("the raw downloads are not in work/")
        for name, entry in spec["materials"].items():
            built = psx_bake.bake(ROOT / spec["source_root"] / entry["asset"], entry, spec["size"])
            with Image.open(MINE / "textures" / f"{name}.png") as image:
                self.assertTrue(np.array_equal(np.asarray(image), np.asarray(built)), name)

    def test_normal_maps_cover_their_materials_at_texture_size(self):
        spec = json.loads((SPECS / "psx_bake.json").read_text(encoding="utf-8"))
        named = json.loads((SPECS / "normal_maps.json").read_text(encoding="utf-8"))
        self.assertEqual(sorted({Path(path).stem for path in named.values()}), sorted(spec["normal_maps"]))
        self.assertLessEqual(set(spec["normal_maps"]), set(named))
        self.assertEqual(sorted(path.stem for path in (MINE / "normals").glob("*.png")), sorted(spec["normal_maps"]))
        for name, path in named.items():
            with Image.open(SPECS / path) as image:
                self.assertEqual((image.mode, image.size), ("RGB", (spec["size"], spec["size"])), name)
                vectors = np.asarray(image, dtype=np.float64) / 255.0 * 2.0 - 1.0
            self.assertTrue(np.all(np.abs(np.linalg.norm(vectors, axis=2) - 1.0) < 0.02), name)
            self.assertTrue(np.all(vectors[..., 2] > 0.0), name)

    def test_baked_normal_maps_match_their_downloads_when_present(self):
        spec = json.loads((SPECS / "psx_bake.json").read_text(encoding="utf-8"))
        if not (ROOT / spec["source_root"]).is_dir():
            self.skipTest("the raw downloads are not in work/")
        for name in spec["normal_maps"]:
            built = psx_bake.bake_normal(ROOT / spec["source_root"] / spec["materials"][name]["asset"], spec["size"])
            with Image.open(MINE / "normals" / f"{name}.png") as image:
                self.assertTrue(np.array_equal(np.asarray(image), np.asarray(built)), name)

    def test_credits_are_what_build_credits_writes_from_the_spec(self):
        spec = json.loads((SPECS / "credits.json").read_text(encoding="utf-8"))
        expected = build_credits.markdown(build_credits.build(spec, ROOT))
        self.assertEqual((MINE / "CREDITS.md").read_text(encoding="utf-8"), expected)

    def test_committed_assets_stay_within_their_size_budget(self):
        self.assertLess(sum(path.stat().st_size for path in MINE.rglob("*") if path.is_file()), COMMITTED_LIMIT)


if __name__ == "__main__":
    unittest.main()
