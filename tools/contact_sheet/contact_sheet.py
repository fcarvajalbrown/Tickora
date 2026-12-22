import argparse
import sys
from pathlib import Path

from PIL import Image, ImageDraw


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Lay every PNG matching a pattern out on one labelled contact sheet.")
    parser.add_argument("folder", type=Path)
    parser.add_argument("--match", default="*.png")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--columns", type=int, default=4)
    parser.add_argument("--width", type=int, default=480)
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    paths = sorted(path for path in args.folder.glob(args.match) if path.resolve() != args.out.resolve())
    if not paths:
        print(f"no pictures match {args.match} in {args.folder}", file=sys.stderr)
        return 1
    with Image.open(paths[0]) as first:
        height = round(args.width * first.height / first.width)
    label, gap = 18, 8
    rows = (len(paths) + args.columns - 1) // args.columns
    sheet = Image.new("RGB", (args.columns * (args.width + gap) + gap, rows * (height + label + gap) + gap), (60, 60, 64))
    draw = ImageDraw.Draw(sheet)
    for index, path in enumerate(paths):
        x = gap + index % args.columns * (args.width + gap)
        y = gap + index // args.columns * (height + label + gap)
        draw.text((x, y + 3), path.stem, fill=(235, 235, 235))
        with Image.open(path) as picture:
            sheet.paste(picture.convert("RGB").resize((args.width, height), Image.LANCZOS), (x, y + label))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out)
    print(args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
