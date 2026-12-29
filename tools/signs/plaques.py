import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lettering
import paint

INK = {"pale": (188, 184, 168), "ochre": (190, 142, 48)}
PAINT = (22, 23, 25)
RUST = (84, 50, 32)
COAL = (20, 19, 19)
WEATHERED = 0.92
MARGIN = 0.012
BORDER = 0.006


def fitted(pen, text, middle, base, height, width, ink):
    letters = 0.62
    gap = 0.16
    height = min(height, width / lettering.text_width(text, 1.0, letters, gap))
    left = middle - lettering.text_width(text, height, letters, gap) / 2
    lettering.draw(pen, text, left, base, height, letters, gap, ink, PAINT)


def arrow(pen, tip, tail, middle, ink):
    way = 1 if tip > tail else -1
    neck = tip - 0.055 * way
    pen.polygon([(tail, middle - 0.012), (neck, middle - 0.012), (neck, middle + 0.012), (tail, middle + 0.012)], ink)
    pen.polygon([(tip, middle), (neck, middle - 0.036), (neck, middle + 0.036)], ink)


def plaque(entry, size, metres, rng):
    wide, high = metres
    ink = INK[entry["ink"]]
    pen = paint.Pen(size[0], size[1], wide, high, PAINT)
    outer, inner = MARGIN, MARGIN + BORDER
    pen.polygon(lettering.box(outer, outer, wide - outer, high - outer), ink)
    pen.polygon(lettering.box(inner, inner, wide - inner, high - inner), PAINT)
    lines = entry["lines"]
    room = wide - 0.08
    if len(lines) == 2:
        fitted(pen, lines[0], wide / 2, 0.142, 0.068, room, ink)
        fitted(pen, lines[1], wide / 2, 0.042, 0.068, room, ink)
    else:
        fitted(pen, lines[0], wide / 2, 0.13, 0.075, room, ink)
    if "arrow" in entry:
        ends = (wide - 0.13, 0.13)
        tip, tail = ends if entry["arrow"] == "right" else ends[::-1]
        arrow(pen, tip, tail, 0.073, ink)
    colour = pen.pixels()
    height, width = colour.shape[:2]
    grime = paint.layered(rng, height, width, 5, 12, 4)
    fleck = paint.layered(rng, height, width, 28, 60, 2)
    colour = colour * (0.62 + 0.55 * grime)[..., None]
    edge = np.minimum.outer(np.minimum(np.arange(height), np.arange(height)[::-1]), np.minimum(np.arange(width), np.arange(width)[::-1]))
    chipped = paint.step(fleck + 0.2 * (1.0 - np.clip(edge / 14.0, 0.0, 1.0)), 0.64, 0.7)
    colour = paint.mix(colour, np.asarray(RUST) * 0.9, chipped * 0.85)
    return dirtied(colour, metres, rng)


def dirtied(colour, metres, rng):
    height, width = colour.shape[:2]
    down = np.linspace(0.0, 1.0, height)[:, None]
    across = np.linspace(0.0, metres[0], width)[None, :]
    rust = np.zeros((height, width))
    for nail in (0.03, metres[0] - 0.03):
        long = rng.uniform(0.5, 0.95)
        rust = np.maximum(rust, np.exp(-(((across - nail) / 0.012) ** 2)) * np.clip(1.0 - down / long, 0.0, 1.0))
    colour = paint.mix(colour, np.asarray(RUST), rust * 0.8)
    coal = paint.layered(rng, height, width, 3, 7, 4)
    lying = paint.step(coal + 0.25 * down, 0.45, 0.95)
    return paint.mix(colour * WEATHERED, np.asarray(COAL), 0.05 + 0.5 * lying)


def sheet(spec):
    rng = np.random.default_rng(spec["seed"])
    rows = [plaque(entry, spec["row_size"], spec["metres"], rng) for entry in spec["plaques"]]
    pixels = np.clip(np.floor(np.concatenate(rows) + 0.5), 0, 255).astype(np.uint8)
    return Image.fromarray(pixels, "RGB").quantize(spec["colours"], method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)


def list_beside(out):
    listed = out.parent / "materials.json"
    table = json.loads(listed.read_text(encoding="utf-8")) if listed.exists() else {}
    table[out.stem] = {"alpha": False}
    listed.write_text(json.dumps(table, indent=1, sort_keys=True) + "\n", encoding="utf-8", newline="\n")


def main(argv=None):
    parser = argparse.ArgumentParser(description="Paint the mine's black plaques from a JSON list, one above the other in one indexed PNG, and list it in the materials.json beside it; run it after psx_bake, which writes that table anew. Every plaque fills a whole row, so its texture is stretched to the row's size.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/dressing/plaques.json"))
    parser.add_argument("--root", type=Path, default=Path("."))
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    out = args.root / spec["out"]
    out.parent.mkdir(parents=True, exist_ok=True)
    sheet(spec).save(out, optimize=True)
    list_beside(out)
    print(f"{len(spec['plaques'])} plaques, {out.stat().st_size} bytes -> {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
