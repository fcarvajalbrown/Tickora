import argparse
import io
import sys
from pathlib import Path

import resvg_py
from PIL import Image

ICO_SIZES = (16, 24, 32, 48, 64, 128, 256)
FAVICON_SIZES = (16, 32, 48)
PNG_FILES = {
    "favicon-16x16.png": 16,
    "favicon-32x32.png": 32,
    "apple-touch-icon.png": 180,
    "icon-192.png": 192,
    "icon-512.png": 512,
}
SHEET_SIZES = (256, 128, 64, 32, 16)
SHEET_GROUNDS = ("#ffffff", "#0d1117")
SHEET_PAD = 24


def render(svg_path, size):
    png = resvg_py.svg_to_bytes(svg_path=str(svg_path), width=size, height=size)
    return Image.open(io.BytesIO(bytes(png))).convert("RGBA")


def save_ico(svg_path, target, sizes):
    frames = [render(svg_path, size) for size in sizes]
    frames[-1].save(target, sizes=[(size, size) for size in sizes], append_images=frames[:-1])
    print(f"{target} sizes {list(sizes)}")


def build(args):
    out = Path(args.out_dir)
    out.mkdir(parents=True, exist_ok=True)
    save_ico(args.svg, out / f"{Path(args.svg).stem}.ico", ICO_SIZES)
    save_ico(args.svg, out / "favicon.ico", FAVICON_SIZES)
    for name, size in PNG_FILES.items():
        render(args.svg, size).save(out / name, optimize=True)
        print(f"{out / name} {size}px")


def sheet(args):
    panel_width = sum(SHEET_SIZES) + SHEET_PAD * (len(SHEET_SIZES) + 1)
    row_height = SHEET_SIZES[0] + 2 * SHEET_PAD
    image = Image.new("RGBA", (panel_width * len(SHEET_GROUNDS), row_height * len(args.svgs)))
    for column, ground in enumerate(SHEET_GROUNDS):
        image.paste(ground, (column * panel_width, 0, (column + 1) * panel_width, image.height))
        for row, svg_path in enumerate(args.svgs):
            x = column * panel_width + SHEET_PAD
            for size in SHEET_SIZES:
                y = row * row_height + (row_height - size) // 2
                image.alpha_composite(render(svg_path, size), (x, y))
                x += size + SHEET_PAD
    Path(args.out).parent.mkdir(parents=True, exist_ok=True)
    image.save(args.out)
    print(f"{args.out} rows {[Path(p).stem for p in args.svgs]}")


def main():
    parser = argparse.ArgumentParser(description="Render a square SVG icon to .ico, favicon and PNG files, or compare SVGs on one sheet")
    commands = parser.add_subparsers(required=True)
    build_command = commands.add_parser("build", help="write <stem>.ico, favicon.ico and the web PNG sizes")
    build_command.add_argument("svg")
    build_command.add_argument("--out-dir", required=True)
    build_command.set_defaults(run=build)
    sheet_command = commands.add_parser("sheet", help="one row per SVG at 256 to 16 px on light and dark grounds")
    sheet_command.add_argument("svgs", nargs="+")
    sheet_command.add_argument("--out", required=True)
    sheet_command.set_defaults(run=sheet)
    args = parser.parse_args()
    args.run(args)
    return 0


if __name__ == "__main__":
    sys.exit(main())
