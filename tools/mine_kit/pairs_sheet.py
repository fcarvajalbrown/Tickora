import argparse
import sys
from pathlib import Path

from PIL import Image


def main(argv=None):
    parser = argparse.ArgumentParser(description="Lay the pictures of two or more folders side by side, one row for each name all of them hold, in the order the folders are named. For looking at the mine before and after in one sheet.")
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--under", type=Path, help="one picture laid under the rows at the sheet's whole width, as the measure")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--only", nargs="*", help="starts of the names to take")
    parser.add_argument("--width", type=int, default=640, help="of one picture")
    parser.add_argument("--gap", type=int, default=6)
    args = parser.parse_args(argv)
    if len(args.folders) < 2:
        parser.error("name two folders or more")
    first, others = args.folders[0], args.folders[1:]
    names = sorted(path.name for path in first.glob("*.png") if all((other / path.name).exists() for other in others))
    if args.only:
        names = [name for name in names if any(name.startswith(start) for start in args.only)]
    if not names:
        parser.error("the folders share no picture")
    rows = []
    for name in names:
        pair = []
        for folder in args.folders:
            with Image.open(folder / name) as opened:
                picture = opened.convert("RGB")
            pair.append(picture.resize((args.width, round(picture.height * args.width / picture.width)), Image.Resampling.LANCZOS))
        rows.append(pair)
    wide = len(args.folders) * (args.width + args.gap) - args.gap
    under = None
    if args.under:
        with Image.open(args.under) as opened:
            picture = opened.convert("RGB")
        under = picture.resize((wide, round(picture.height * wide / picture.width)), Image.Resampling.LANCZOS)
    tall = sum(max(one.height for one in pair) + args.gap for pair in rows) - args.gap
    sheet = Image.new("RGB", (wide, tall + (under.height + args.gap if under else 0)), (40, 40, 44))
    up = 0
    for pair in rows:
        for at, picture in enumerate(pair):
            sheet.paste(picture, (at * (args.width + args.gap), up))
        up += max(one.height for one in pair) + args.gap
    if under:
        sheet.paste(under, (0, up))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=90)
    print(f"{args.out}: {len(rows)} rows of {', '.join(str(folder) for folder in args.folders)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
