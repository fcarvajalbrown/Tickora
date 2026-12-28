import argparse
import json
import shutil
import sys
from pathlib import Path

import numpy as np
from PIL import Image

LOWEST_AND_HIGHEST = (2.0, 99.0)


def blurred(values, wide):
    if wide <= 0.0:
        return np.full_like(values, values.mean())
    tall, broad = values.shape
    down = np.fft.fftfreq(tall)[:, None]
    across = np.fft.rfftfreq(broad)[None, :]
    keep = np.exp(-2.0 * (np.pi * wide * broad) ** 2 * (down**2 + across**2))
    return np.fft.irfft2(np.fft.rfft2(values) * keep, s=values.shape)


def height(source, size, wide):
    picture = Image.open(source)
    grey = picture if picture.mode in ("I;16", "F") else picture.convert("L")
    values = np.asarray(grey.convert("F").resize((size, size), Image.Resampling.BOX), dtype=np.float64)
    left = values - blurred(values, wide)
    low, high = np.percentile(left, LOWEST_AND_HIGHEST)
    stretched = np.clip((left - low) / max(high - low, 1e-9), 0.0, 1.0)
    return Image.fromarray(np.round(stretched * 255.0).astype(np.uint8), "L")


def raised(kit, name, picture, depth):
    path = kit / "materials" / f"{name}.material.json"
    members = json.loads(path.read_text(encoding="utf-8"))
    members |= {"height_picture": f"heights/{picture}.png", "depth": depth}
    lines = ",\n".join(f"  {json.dumps(member)}: {json.dumps(value)}" for member, value in members.items())
    path.unlink()
    path.write_text(f"{{\n{lines}\n}}\n", encoding="utf-8", newline="\n")


def main(argv=None):
    parser = argparse.ArgumentParser(
        description="Copy a folder of made pictures and give some of its materials a height picture, so that their joints and chips move as the eye moves. "
        "The list names, for each height picture, the displacement picture it comes from, its size in pixels, the share of the picture's width that is taken out as shape the mesh already has (0 takes out nothing), and the depth in cm of each material that uses it. White is high.",
    )
    parser.add_argument("--list", type=Path, required=True)
    parser.add_argument("--sources", type=Path, required=True, help="folder the paths in the list start from")
    parser.add_argument("--kit", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args(argv)
    if args.out.exists():
        raise SystemExit(f"{args.out} is there already")
    shutil.copytree(args.kit, args.out)
    (args.out / "heights").mkdir()
    for name, told in json.loads(args.list.read_text(encoding="utf-8")).items():
        height(args.sources / told["from"], told["size"], told["shape_share"]).save(args.out / "heights" / f"{name}.png")
        for material, depth in told["depth"].items():
            raised(args.out, material, name, depth)
        print(f"{name}: {', '.join(told['depth'])}", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
