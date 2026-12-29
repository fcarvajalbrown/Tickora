import argparse
import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw

SAMPLE_SIZE = (320, 180)
CELL_SIZE = (640, 360)
LABEL_HEIGHT = 18
BLACK_BELOW = 8


def measure(path: Path, box: tuple[float, float, float, float] | None = None) -> dict[str, float]:
    with Image.open(path) as image:
        colour = image.convert("RGB")
        if box:
            wide, tall = colour.size
            colour = colour.crop(
                (round(box[0] * wide), round(box[1] * tall), round(box[2] * wide), round(box[3] * tall))
            )
        colour = colour.resize(SAMPLE_SIZE)
    grey = colour.convert("L").tobytes()
    ordered = sorted(grey)
    count = len(ordered)
    data = colour.tobytes()
    saturation = [0.0, 0]
    totals = [0, 0, 0]
    for index, level in enumerate(grey):
        if level < BLACK_BELOW:
            continue
        pixel = data[index * 3 : index * 3 + 3]
        saturation[0] += (max(pixel) - min(pixel)) / max(max(pixel), 1)
        saturation[1] += 1
        for channel in range(3):
            totals[channel] += pixel[channel]
    lit = max(saturation[1], 1)
    return {
        "mean": round(sum(ordered) / count, 1),
        "p5": ordered[count // 20],
        "median": ordered[count // 2],
        "p95": ordered[count * 19 // 20],
        "p99": ordered[count * 99 // 100],
        "black_pct": round(100 * sum(value < BLACK_BELOW for value in ordered) / count),
        "red": round(totals[0] / lit),
        "green": round(totals[1] / lit),
        "blue": round(totals[2] / lit),
        "saturation": round(saturation[0] / lit, 2),
    }


def boxed(text: str) -> tuple[float, float, float, float]:
    left, top, right, bottom = (float(part) for part in text.split(","))
    if not (0 <= left < right <= 1 and 0 <= top < bottom <= 1):
        raise argparse.ArgumentTypeError("a box is left,top,right,bottom as shares of the picture")
    return left, top, right, bottom


def table(paths: list[Path], box: tuple[float, float, float, float] | None = None) -> str:
    rows = [(f"{path.parent.name}/{path.name}", measure(path, box)) for path in paths]
    names = list(rows[0][1])
    width = max(len(name) for name, _ in rows)
    lines = [" ".join([" " * width, *(name.rjust(10) for name in names)])]
    for name, values in rows:
        cells = (str(values[key]).rjust(10) for key in names)
        lines.append(" ".join([name.ljust(width), *cells]))
    return "\n".join(lines)


def sheet(paths: list[Path], columns: int, grey: bool = False) -> Image.Image:
    rows = (len(paths) + columns - 1) // columns
    cell_width, cell_height = CELL_SIZE
    out = Image.new("RGB", (columns * cell_width, rows * (cell_height + LABEL_HEIGHT)), (60, 0, 60))
    draw = ImageDraw.Draw(out)
    for index, path in enumerate(paths):
        x = index % columns * cell_width
        y = index // columns * (cell_height + LABEL_HEIGHT)
        values = measure(path)
        label = (
            f"{path.parent.name}/{path.name}  mean {values['mean']} median {values['median']} "
            f"p99 {values['p99']} sat {values['saturation']}"
        )
        draw.text((x + 4, y + 3), label, fill=(255, 255, 255))
        with Image.open(path) as image:
            cell = image.convert("L" if grey else "RGB").resize(CELL_SIZE, Image.Resampling.LANCZOS)
        out.paste(cell, (x, y + LABEL_HEIGHT))
    return out


def compare(parser: argparse.ArgumentParser, arguments: argparse.Namespace) -> int:
    import shot_pairs

    if shot_pairs.would_enter_the_repository(arguments.out):
        parser.error("--out must be in work or target, so that no picture enters the repository")
    pairs = shot_pairs.read_pairs(
        arguments.pairs or shot_pairs.PAIRS, arguments.ours, arguments.theirs
    )
    print(shot_pairs.report(pairs))
    arguments.out.parent.mkdir(parents=True, exist_ok=True)
    shot_pairs.pair_sheet(pairs).save(arguments.out)
    print(arguments.out)
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Luminance numbers and contact sheets for shots.")
    commands = parser.add_subparsers(dest="command", required=True)
    stats = commands.add_parser("stats", help="print the numbers of each image")
    stats.add_argument("--json", action="store_true")
    stats.add_argument("--box", type=boxed, help="measure only left,top,right,bottom, as shares")
    stats.add_argument("images", nargs="+", type=Path)
    contact = commands.add_parser("sheet", help="place images side by side with their numbers")
    contact.add_argument("--out", required=True, type=Path)
    contact.add_argument("--columns", type=int, default=2)
    contact.add_argument("--grey", action="store_true", help="without colour, to judge the light alone")
    contact.add_argument("images", nargs="+", type=Path)
    beside = commands.add_parser("compare", help="set our pictures beside the reference pictures")
    beside.add_argument("--ours", required=True, type=Path)
    beside.add_argument("--theirs", required=True, type=Path)
    beside.add_argument("--out", required=True, type=Path)
    beside.add_argument("--pairs", type=Path)
    arguments = parser.parse_args(argv)
    if arguments.command == "compare":
        return compare(parser, arguments)
    if arguments.command == "sheet":
        if arguments.columns < 1:
            parser.error("--columns must be at least 1")
        arguments.out.parent.mkdir(parents=True, exist_ok=True)
        sheet(arguments.images, arguments.columns, arguments.grey).save(arguments.out, quality=90)
        print(arguments.out)
    elif arguments.json:
        print(json.dumps({path.as_posix(): measure(path, arguments.box) for path in arguments.images}, indent=1))
    else:
        print(table(arguments.images, arguments.box))
    return 0


if __name__ == "__main__":
    sys.exit(main())
