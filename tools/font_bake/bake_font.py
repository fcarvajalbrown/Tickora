import argparse
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

SIZES = [11, 13, 15, 17, 20, 24, 28, 32, 38, 46, 56, 68, 84, 100, 150, 200]
CHARACTERS = [chr(code) for code in range(32, 127)] + list("\u00c1\u00c9\u00cd\u00d3\u00da\u00d1\u00dc\u00e1\u00e9\u00ed\u00f3\u00fa\u00f1\u00fc\u00a1\u00bf\u00d8\u00f8\u00a9\u0141\u0142")
LEVELS = 6
MARGIN = 16


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Bake a TrueType font into anti-aliased rectangle runs for the coal mine overlay.")
    parser.add_argument("--font", type=Path, default=Path("assets/fonts/special-elite/SpecialElite-Regular.ttf"))
    parser.add_argument("--out", type=Path, default=Path("crates/tickora-app/assets/type.bin"))
    return parser.parse_args(argv)


def glyph_runs(font, character, size):
    advance = round(font.getlength(character))
    canvas = Image.new("L", (advance + 2 * MARGIN, 2 * size + 2 * MARGIN), 0)
    ImageDraw.Draw(canvas).text((MARGIN, MARGIN), character, font=font, fill=255)
    pixels = canvas.load()
    open_runs = {}
    done = []
    for y in range(canvas.height):
        row = []
        x = 0
        while x < canvas.width:
            level = round(pixels[x, y] * LEVELS / 255)
            start = x
            x += 1
            while x < canvas.width and round(pixels[x, y] * LEVELS / 255) == level:
                x += 1
            if level:
                row.append((start, x - start, level))
        current = {}
        for key in row:
            run = open_runs.pop(key, None)
            current[key] = [run[0], run[1] + 1] if run else [y, 1]
        done.extend((key, run) for key, run in open_runs.items())
        open_runs = current
    done.extend(open_runs.items())
    runs = [(x - MARGIN, top - MARGIN, width, height, round(level * 255 / LEVELS)) for (x, width, level), (top, height) in done]
    runs.sort(key=lambda run: (run[1], run[0]))
    return advance, runs


def bake(path):
    data = bytearray(b"TKTY")
    data.append(len(SIZES))
    for size in SIZES:
        font = ImageFont.truetype(str(path), size)
        ascent, descent = font.getmetrics()
        cap = font.getbbox("H")
        data += struct.pack("<HBBBH", size, ascent + descent, cap[1], cap[3] - cap[1], len(CHARACTERS))
        for character in CHARACTERS:
            advance, runs = glyph_runs(font, character, size)
            data += struct.pack("<IBH", ord(character), advance, len(runs))
            for x, y, width, height, alpha in runs:
                data += struct.pack("<BhBBB", x + MARGIN, y, width, height, alpha)
    return bytes(data)


def main(argv=None):
    args = parse_args(argv)
    data = bake(args.font)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_bytes(data)
    print(f"{len(data)} bytes, {len(SIZES)} sizes, {len(CHARACTERS)} characters -> {args.out}")


if __name__ == "__main__":
    sys.exit(main())
