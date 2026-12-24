import re
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "brand"))
import brand_kit

SPEC = brand_kit.load_spec()
BASE = ROOT / SPEC["folder"]


class BrandKitTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.setter = brand_kit.Typesetter(SPEC["fonts"])
        cls.tokens = brand_kit.mark_tokens(ROOT / SPEC["mark"])

    def compose(self, entry):
        return brand_kit.compose(BASE / entry["source"], SPEC["themes"][entry["theme"]], self.tokens, self.setter)

    def test_shipped_svg_files_match_their_sources(self):
        for entry in SPEC["builds"]:
            if "svg" in entry:
                self.assertEqual((BASE / entry["svg"]).read_text(encoding="utf-8"), self.compose(entry), entry["svg"])

    def test_composed_files_need_no_font(self):
        for entry in SPEC["builds"]:
            self.assertNotIn("<text", self.compose(entry), entry["source"])

    def test_shipped_rasters_have_the_size_the_spec_asks_for(self):
        for entry in SPEC["builds"]:
            if "raster" in entry:
                with Image.open(BASE / entry["raster"]) as image:
                    self.assertEqual(image.size, (entry["width"], entry["height"]), entry["raster"])

    def test_rasters_keep_the_proportions_of_their_source(self):
        for entry in SPEC["builds"]:
            if "raster" in entry:
                box = re.search(r'viewBox="0 0 (\d+) (\d+)"', self.compose(entry))
                self.assertAlmostEqual(entry["width"] / entry["height"], int(box[1]) / int(box[2]), places=3, msg=entry["raster"])

    def test_logos_do_not_touch_the_right_edge(self):
        for name in ("horizontal", "stacked"):
            for theme in ("light", "dark"):
                with Image.open(BASE / "logo" / f"{name}-{theme}.png") as image:
                    alpha = image.convert("RGBA").getchannel("A")
                    self.assertIsNone(alpha.crop((image.width - 1, 0, image.width, image.height)).getbbox(), f"{name}-{theme}")

    def test_social_preview_is_under_the_github_limit(self):
        self.assertLess((BASE / "promo" / "social-preview.png").stat().st_size, 1_000_000)

    def test_every_screenshot_in_the_spec_is_shipped(self):
        listed = {Path(shot["out"]).name for shot in SPEC["screens"]}
        self.assertEqual({path.name for path in (BASE / "press" / "screens").glob("*")}, listed)

    def test_contrast_matches_the_wcag_extremes(self):
        self.assertAlmostEqual(brand_kit.contrast("#000000", "#FFFFFF"), 21.0)
        self.assertAlmostEqual(brand_kit.contrast("#777777", "#777777"), 1.0)

    def test_the_brand_page_holds_the_measured_contrast_table(self):
        page = (ROOT / "docs" / "brand" / "README.md").read_text(encoding="utf-8")
        self.assertIn(brand_kit.contrast_table(SPEC["palette"]), page)

    def test_centred_text_is_centred(self):
        width = self.setter.width("Barlow Condensed Medium", "mine", 100)
        self.assertGreater(width, 0)
        self.assertAlmostEqual(self.setter.width("Barlow Condensed Medium", "mine", 50), width / 2)

    def test_an_unknown_token_or_glyph_stops_the_build(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "bad.svg"
            source.write_text('<svg xmlns="http://www.w3.org/2000/svg"><g fill="{missing}"/></svg>', encoding="utf-8")
            with self.assertRaises(SystemExit):
                brand_kit.compose(source, {}, self.tokens, self.setter)
        with self.assertRaises(SystemExit):
            self.setter.outline("Barlow Condensed Medium", "\u6f22", 0, 0, 10)

    def test_the_press_kit_holds_the_fact_sheet_logos_and_screens(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "kit.zip"
            brand_kit.main(["pack", "--out", str(target)])
            with zipfile.ZipFile(target) as archive:
                names = archive.namelist()
        for wanted in ("press/fact-sheet.md", "logo/horizontal-light.svg", "press/screens/gallery.jpg", "tickora.svg"):
            self.assertIn(f"tickora-press-kit/{wanted}", names)


if __name__ == "__main__":
    unittest.main()
