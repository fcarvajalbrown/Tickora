import argparse
from pathlib import Path

from PIL import Image, ImageDraw

VIEWS = ("a_east", "c_wall", "h_enter")
CELL = (960, 540)


def fitted(path):
    picture = Image.open(path).convert("RGB")
    wide, high = picture.size
    share = max(CELL[0] / wide, CELL[1] / high)
    picture = picture.resize((round(wide * share), round(high * share)), Image.LANCZOS)
    left, top = (picture.width - CELL[0]) // 2, (picture.height - CELL[1]) // 2
    return picture.crop((left, top, left + CELL[0], top + CELL[1]))


def main():
    parser = argparse.ArgumentParser(description="Before, after and the reference, three in a row.")
    parser.add_argument("before")
    parser.add_argument("after")
    parser.add_argument("out")
    parser.add_argument("references", nargs=3)
    args = parser.parse_args()
    sheet = Image.new("RGB", (CELL[0] * 3, CELL[1] * 3))
    pen = ImageDraw.Draw(sheet)
    for row, view in enumerate(VIEWS):
        cells = (Path(args.before) / f"{view}.png", Path(args.after) / f"{view}.png", Path(args.references[row]))
        for column, (path, word) in enumerate(zip(cells, ("before", "after", "The Bunker"))):
            sheet.paste(fitted(path), (column * CELL[0], row * CELL[1]))
            pen.text((column * CELL[0] + 12, row * CELL[1] + 10), f"{view[0]}  {word}", fill=(235, 235, 235))
    sheet.save(args.out, quality=90)


if __name__ == "__main__":
    main()
