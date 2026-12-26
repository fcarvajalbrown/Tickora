import argparse
import sys
from pathlib import Path

from PIL import Image


def main(argv=None):
    parser = argparse.ArgumentParser(description="Lay the pictures of two folders side by side, one row for each name both hold: the left folder on the left. For looking at the mine before and after in one sheet.")
    parser.add_argument("left", type=Path)
    parser.add_argument("right", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--only", nargs="*", help="starts of the names to take")
    parser.add_argument("--width", type=int, default=640, help="of one picture")
    parser.add_argument("--gap", type=int, default=6)
    args = parser.parse_args(argv)
    names = sorted(path.name for path in args.left.glob("*.png") if (args.right / path.name).exists())
    if args.only:
        names = [name for name in names if any(name.startswith(start) for start in args.only)]
    if not names:
        parser.error("the two folders share no picture")
    rows = []
    for name in names:
        pair = []
        for folder in (args.left, args.right):
            with Image.open(folder / name) as opened:
                picture = opened.convert("RGB")
            pair.append(picture.resize((args.width, round(picture.height * args.width / picture.width)), Image.Resampling.LANCZOS))
        rows.append(pair)
    tall = sum(max(one.height for one in pair) + args.gap for pair in rows) - args.gap
    sheet = Image.new("RGB", (2 * args.width + args.gap, tall), (40, 40, 44))
    up = 0
    for pair in rows:
        for at, picture in enumerate(pair):
            sheet.paste(picture, (at * (args.width + args.gap), up))
        up += max(one.height for one in pair) + args.gap
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=90)
    print(f"{args.out}: {len(rows)} rows, left {args.left}, right {args.right}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
