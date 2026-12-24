import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
import paint
import plaques


def yarns(rng, across, along, count):
    wander = (paint.noise(rng, along, across, 9, 7) - 0.5) * 1.6
    place = (np.arange(across)[None, :] + 0.5) * count / across + wander
    index = np.floor(place).astype(int) % count
    round_yarn = np.sin(np.pi * (place % 1.0))
    thickness = 0.55 + 0.7 * rng.random(count)
    slubs = 0.8 + 0.4 * paint.noise(rng, along, across, 22, count)
    return np.clip(round_yarn * thickness[index] * slubs, 0.0, 1.0), index


def cloth(spec):
    rng = np.random.default_rng(spec["seed"])
    width, height = spec["size"]
    upright, column = yarns(rng, width, height, spec["yarns"][0])
    level, row = (field.T for field in yarns(rng, height, width, spec["yarns"][1]))
    over = (column + row) % 2 == 0
    weave = np.where(over, np.maximum(upright, 0.55 * level), np.maximum(level, 0.55 * upright))
    tone = paint.layered(rng, height, width, 6, 5, 4)
    colour = np.asarray(spec["jute"], dtype=float) * (0.42 + 0.48 * weave + 0.42 * tone)[..., None]
    down = np.arange(height)[:, None] / height
    blots = paint.layered(rng, height, width, 4, 4, 5)
    colour = paint.mix(colour, np.asarray(spec["damp"]) * (0.45 + 0.75 * weave)[..., None], 0.8 * paint.step(blots + 0.42 * down, 0.66, 0.76))
    dust = paint.layered(rng, height, width, 3, 7, 5)
    colour = paint.mix(colour, np.asarray(spec["coal"]) * (0.5 + 0.8 * weave)[..., None], 0.85 * paint.step(dust + 0.3 * down * down, 0.6, 0.85))
    pixels = np.clip(np.floor(colour + 0.5), 0, 255).astype(np.uint8)
    return Image.fromarray(pixels, "RGB").quantize(spec["colours"], method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Paint the coarse, stained weave of the mine's sacking from a JSON spec as one indexed PNG, and list it in the materials.json beside it; run it after psx_bake, which writes that table anew.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/dressing/sacking.json"))
    parser.add_argument("--root", type=Path, default=Path("."))
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    out = args.root / spec["out"]
    out.parent.mkdir(parents=True, exist_ok=True)
    cloth(spec).save(out, optimize=True)
    plaques.list_beside(out)
    print(f"{out.stat().st_size} bytes -> {out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
