import argparse
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

WALLS = (("brick", "Brick, 1.5 cm deep"), ("stone", "Stone floor, 2 cm deep"), ("layers", "Three layers: plaster, brick, soot"))
VIEWS = (("front", "from the front"), ("60", "from 60 degrees"), ("flat", "from 78 degrees"))
WIDE = 2880
LINE = 44


def fitted(path, size, crop=None):
    picture = Image.open(path).convert("RGB")
    if crop:
        picture = picture.crop(crop)
    return picture.resize(size, Image.Resampling.LANCZOS)


class Sheet:
    def __init__(self, font):
        self.rows = []
        self.font = ImageFont.truetype(font, 26) if font else ImageFont.load_default()

    def said(self, text):
        row = Image.new("RGB", (WIDE, LINE), (24, 24, 24))
        ImageDraw.Draw(row).text((12, 6), text, fill=(230, 230, 230), font=self.font)
        self.rows.append(row)

    def shown(self, paths, high, crop=None):
        width = WIDE // len(paths)
        row = Image.new("RGB", (WIDE, high))
        for at, path in enumerate(paths):
            row.paste(fitted(path, (width - 4, high - 4), crop), (at * width, 0))
        self.rows.append(row)

    def saved(self, path):
        whole = Image.new("RGB", (WIDE, sum(row.height for row in self.rows)))
        top = 0
        for row in self.rows:
            whole.paste(row, (0, top))
            top += row.height
        whole.save(path, quality=90)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Lay the pictures of relief_room and of the trial walls of the mine on one sheet, without and with depth, beside pictures of the reference game.")
    parser.add_argument("--room", type=Path, required=True, help="what the example relief_room drew")
    parser.add_argument("--mine", type=Path, required=True, help="folder with sheet_off, sheet_full and sheet_step, drawn by mine_shot")
    parser.add_argument("--places", nargs="+", default=[], help="NAME=WORDS for each picture in sheet_off and sheet_full")
    parser.add_argument("--steps", nargs="+", default=[], help="pictures in sheet_step, in order")
    parser.add_argument("--crop", type=int, nargs=4, help="part of the steps to show")
    parser.add_argument("--reference", type=Path, nargs="+", required=True)
    parser.add_argument("--font", default="C:/Windows/Fonts/segoeui.ttf")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)
    sheet = Sheet(args.font)
    for wall, words in WALLS:
        sheet.said(f"{words}. Pairs: without, with. " + "; ".join(view[1] for view in VIEWS))
        sheet.shown([args.room / f"{wall}_{view}_{level}.png" for view, _ in VIEWS for level in ("off", "full")], 300)
    for wall, words in WALLS:
        sheet.said(f"{words}: eight pictures of a step to the side, 4 cm each. Above without, below with")
        for level in ("off", "full"):
            sheet.shown([args.room / f"{wall}_step{step}_{level}.png" for step in range(8)], 360)
    for place in args.places:
        name, words = place.split("=", 1)
        sheet.said(f"Trial in the mine, not in its kit: {words}. Without, with")
        sheet.shown([args.mine / f"sheet_{level}" / f"{name}.png" for level in ("off", "full")], 810)
    if args.steps:
        sheet.said("The same wall in the mine: a step to the side")
        sheet.shown([args.mine / "sheet_step" / f"{name}.png" for name in args.steps], 480, tuple(args.crop) if args.crop else None)
    sheet.said("Amnesia: The Bunker, for comparison")
    sheet.shown(args.reference, 540)
    sheet.saved(args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
