import json
import sys
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
for tool in ("interior_kit", "meshkit", "signs"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import build_interior
import dressing
import gallery
import lettering
import parts
import plaques
import sacking

SPEC = ROOT / "specs" / "mine" / "dressing"
SPANISH = {"SECTOR", "HUINCHES", "ASCENSOR", "PELIGRO", "DERRUMBES"}
ON_WALLS = ("brace", "planks", "rubble", "pipe", "log_pile", "coal_face", "barricade", "sacking", "shovel")


class DressingAssetsTest(unittest.TestCase):
    def pieces(self):
        return build_interior.load(SPEC, "pieces")

    def built(self, name):
        return parts.build_piece(self.pieces()[name])["main"].merged()

    def test_wall_pieces_stay_within_reach_of_their_wall(self):
        for name, piece in self.pieces().items():
            if piece["parts"][0]["name"] in ON_WALLS:
                points = np.concatenate(list(self.built(name).values())).reshape(-1, 3)
                self.assertLessEqual(points[:, 0].max(), dressing.REACH, name)

    def test_alcoves_meet_the_wall_beside_them_on_the_same_flat_edge(self):
        for name in ("dress_alcove_a", "dress_alcove_b"):
            points = np.concatenate(list(self.built(name).values())).reshape(-1, 3)
            edge = points[np.abs(np.abs(points[:, 1]) - gallery.HALF) < 1e-9]
            self.assertTrue(np.all(edge[:, 0] == 0.0), name)
            self.assertEqual(sorted({float(z) for z in edge[:, 2]}), sorted(gallery.WALL_ROWS), name)

    def test_plaques_are_what_the_tool_paints(self):
        spec = json.loads((SPEC / "plaques.json").read_text(encoding="utf-8"))
        painted = plaques.sheet(spec)
        with Image.open(ROOT / spec["out"]) as image:
            self.assertEqual(image.size, (spec["row_size"][0], spec["row_size"][1] * len(spec["plaques"])))
            self.assertTrue(np.array_equal(np.asarray(image.convert("RGB")), np.asarray(painted.convert("RGB"))))

    def test_every_word_on_a_sign_is_spanish_and_no_sign_is_painted_twice(self):
        spec = json.loads((SPEC / "plaques.json").read_text(encoding="utf-8"))
        words = {word for entry in spec["plaques"] for line in entry["lines"] for word in line.split()}
        self.assertLessEqual(words, SPANISH)
        painted = [(tuple(entry["lines"]), entry.get("arrow")) for entry in spec["plaques"]]
        self.assertEqual(len(set(painted)), len(painted))

    def test_signs_are_dirty_and_can_still_be_read(self):
        spec = json.loads((SPEC / "plaques.json").read_text(encoding="utf-8"))
        high = spec["row_size"][1]
        with Image.open(ROOT / spec["out"]) as image:
            light = np.asarray(image.convert("L"), dtype=float)
        for row, entry in enumerate(spec["plaques"]):
            letters = light[row * high + 16:(row + 1) * high - 16, 24:-24]
            self.assertLess(np.quantile(letters, 0.99), 165.0, entry["lines"])
            self.assertGreater(np.quantile(letters, 0.95) - np.quantile(letters, 0.4), 50.0, entry["lines"])

    def test_the_sacking_is_what_the_tool_paints(self):
        spec = json.loads((SPEC / "sacking.json").read_text(encoding="utf-8"))
        with Image.open(ROOT / spec["out"]) as image:
            self.assertTrue(np.array_equal(np.asarray(image.convert("RGB")), np.asarray(sacking.cloth(spec).convert("RGB"))))

    def test_the_painted_textures_are_listed_with_the_others(self):
        table = json.loads((ROOT / "assets/gen/mine/textures/materials.json").read_text(encoding="utf-8"))
        self.assertLessEqual({"plaque", "sacking"}, set(table))

    def test_every_letter_stays_in_its_cell(self):
        spec = json.loads((SPEC / "plaques.json").read_text(encoding="utf-8"))
        for letter in sorted(set("".join(line for entry in spec["plaques"] for line in entry["lines"]))):
            solid, _ = lettering.glyph(letter, 0.62)
            for x, y in (point for outline in solid for point in outline):
                self.assertTrue(-1e-9 <= x <= 0.62 + 1e-9 and -1e-9 <= y <= 1.0 + 1e-9, letter)

    def test_chalk_has_every_digit_and_three_arrows(self):
        self.assertEqual(set(dressing.GLYPHS), set("0123456789") | {"ahead", "left", "right"})


if __name__ == "__main__":
    unittest.main()
