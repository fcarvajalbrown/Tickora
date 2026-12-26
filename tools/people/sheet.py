import argparse
from pathlib import Path

from PIL import Image, ImageDraw

GAP = 4


def main():
    parser = argparse.ArgumentParser(description="Lay pictures side by side: each FILE may end in @LEFT,TOP,RIGHT,BOTTOM in parts of the picture, and in =LABEL.")
    parser.add_argument("out", type=Path)
    parser.add_argument("files", nargs="+")
    parser.add_argument("--columns", type=int, default=4)
    parser.add_argument("--width", type=int, default=480)
    args = parser.parse_args()
    shown = []
    for spec in args.files:
        spec, _, label = spec.partition("=")
        name, _, box = spec.partition("@")
        picture = Image.open(name).convert("RGB")
        if box:
            left, top, right, bottom = (float(part) for part in box.split(","))
            width, height = picture.size
            picture = picture.crop((int(left * width), int(top * height), int(right * width), int(bottom * height)))
        picture = picture.resize((args.width, round(picture.height * args.width / picture.width)), Image.Resampling.LANCZOS)
        ImageDraw.Draw(picture).text((6, 4), label or Path(name).stem, fill=(255, 255, 255))
        shown.append(picture)
    rows = [shown[at:at + args.columns] for at in range(0, len(shown), args.columns)]
    heights = [max(picture.height for picture in row) for row in rows]
    whole = Image.new("RGB", (args.columns * (args.width + GAP), sum(heights) + GAP * len(rows)))
    top = 0
    for row, height in zip(rows, heights):
        for index, picture in enumerate(row):
            whole.paste(picture, (index * (args.width + GAP), top))
        top += height + GAP
    whole.save(args.out)
    print(args.out, whole.size)


if __name__ == "__main__":
    main()
