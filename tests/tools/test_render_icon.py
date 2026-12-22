import sys
import tempfile
import unittest
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "icon"))
import render_icon

BRAND = ROOT / "assets" / "brand"
SVG = BRAND / "tickora.svg"


class RenderIconTest(unittest.TestCase):
    def test_shipped_ico_files_hold_every_size(self):
        for name, sizes in (("tickora.ico", render_icon.ICO_SIZES), ("favicon.ico", render_icon.FAVICON_SIZES)):
            with Image.open(BRAND / name) as icon:
                self.assertEqual(icon.info["sizes"], {(size, size) for size in sizes}, name)

    def test_shipped_png_files_match_their_size(self):
        for name, size in render_icon.PNG_FILES.items():
            with Image.open(BRAND / name) as image:
                self.assertEqual(image.size, (size, size), name)

    def test_favicon_svg_is_the_logo(self):
        self.assertEqual((BRAND / "favicon.svg").read_bytes(), SVG.read_bytes())

    def test_ico_frames_are_rendered_at_their_own_size(self):
        with tempfile.TemporaryDirectory() as folder:
            target = Path(folder) / "icon.ico"
            render_icon.save_ico(SVG, target, render_icon.FAVICON_SIZES)
            with Image.open(target) as icon:
                for size in render_icon.FAVICON_SIZES:
                    frame = icon.ico.getimage((size, size)).convert("RGBA")
                    self.assertEqual(frame.tobytes(), render_icon.render(SVG, size).tobytes(), size)


if __name__ == "__main__":
    unittest.main()
