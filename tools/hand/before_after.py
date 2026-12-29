import argparse
from pathlib import Path

from PIL import Image, ImageDraw

CELL = (800, 600)


def cut(path, box):
    picture = Image.open(path).convert("RGB")
    left, top, right, bottom = (share * side for share, side in zip(box, picture.size * 2))
    return picture.crop((round(left), round(top), round(right), round(bottom))).resize(CELL, Image.LANCZOS)


def main():
    parser = argparse.ArgumentParser(description="Lay pictures of the hands beside each other: each cell is a word, a picture and the part of it to show, as shares of its width and height.")
    parser.add_argument("out", type=Path)
    parser.add_argument("--columns", type=int, default=3)
    parser.add_argument("--cell", nargs=6, action="append", metavar=("WORD", "PICTURE", "LEFT", "TOP", "RIGHT", "BOTTOM"), required=True)
    args = parser.parse_args()
    rows = -(-len(args.cell) // args.columns)
    sheet = Image.new("RGB", (CELL[0] * args.columns, CELL[1] * rows))
    pen = ImageDraw.Draw(sheet)
    for index, (word, path, *box) in enumerate(args.cell):
        at = (index % args.columns * CELL[0], index // args.columns * CELL[1])
        sheet.paste(cut(path, [float(share) for share in box]), at)
        pen.text((at[0] + 12, at[1] + 10), word, fill=(235, 235, 235), font_size=24)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=90)


if __name__ == "__main__":
    main()
