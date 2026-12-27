import argparse
from pathlib import Path

import numpy as np
from PIL import Image


def halved(colours, weights):
    height, width = weights.shape
    blocks = (height // 2, 2, width // 2, 2)
    total = weights.reshape(blocks).sum(axis=(1, 3))
    summed = (colours * weights[..., None]).reshape(*blocks, 3).sum(axis=(1, 3))
    return summed / np.maximum(total, 1e-9)[..., None], np.minimum(total, 1.0)


def filled(colours, weights):
    if min(weights.shape) == 1 or weights.min() >= 1:
        return colours
    coarse = filled(*halved(colours, weights))
    around = coarse.repeat(2, axis=0).repeat(2, axis=1)
    covered = weights[..., None]
    return colours * covered + around * (1 - covered)


def shrunk(pixels, size, light=1.0):
    colours = np.asarray(pixels, dtype=np.float64)
    height, width = colours.shape[:2]
    if height != width or width % size or size & (size - 1):
        raise ValueError(f"a picture of {width}x{height} does not shrink evenly to {size}")
    weights = (colours.max(axis=2) > 0).astype(np.float64)
    step = width // size
    blocks = (size, step, size, step)
    total = weights.reshape(blocks).sum(axis=(1, 3))
    summed = colours.reshape(*blocks, 3).sum(axis=(1, 3))
    colours = summed / np.maximum(total, 1)[..., None]
    colours = filled(colours, (total > 0).astype(np.float64))
    return np.clip(np.rint(colours * light), 0, 255).astype(np.uint8)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Shrink the baked skin of a model and fill the empty parts between its pieces with the colours beside them, so that no black shows at the seams.")
    parser.add_argument("skin", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--light", type=float, default=1.0, help="makes the picture lighter, such as 1.5")
    parser.add_argument("--colours", type=int, default=0, help="keep only this many colours, up to 256, for a smaller file")
    options = parser.parse_args(argv)
    with Image.open(options.skin) as picture:
        made = Image.fromarray(shrunk(picture.convert("RGB"), options.size, options.light))
    if options.colours:
        made = made.quantize(options.colours, dither=Image.Dither.NONE)
    options.out.parent.mkdir(parents=True, exist_ok=True)
    made.save(options.out, optimize=True)
    print(f"{options.out}: {made.width}x{made.height}, {options.out.stat().st_size} bytes")


if __name__ == "__main__":
    main()
