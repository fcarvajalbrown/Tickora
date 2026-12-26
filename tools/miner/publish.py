import argparse
import shutil
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def smaller(source, target, size):
    picture = Image.open(source).convert("RGB")
    if picture.width > size:
        picture = picture.resize((size, size), Image.LANCZOS)
    if source.stem.endswith("_normal"):
        values = np.asarray(picture, np.float32) / 127.5 - 1.0
        values /= np.maximum(np.linalg.norm(values, axis=2, keepdims=True), 1e-6)
        picture = Image.fromarray(np.clip((values + 1.0) * 127.5 + 0.5, 0, 255).astype(np.uint8))
    picture.save(target, optimize=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Copy the judged miner from work/miner/made to assets/gen/miner, with its pictures at the given size.")
    parser.add_argument("made", type=Path)
    parser.add_argument("assets", type=Path)
    parser.add_argument("--size", type=int, default=1024)
    args = parser.parse_args(argv)
    args.assets.mkdir(parents=True, exist_ok=True)
    for source in sorted(args.made.glob("miner_*")):
        target = args.assets / source.name
        if source.suffix == ".png":
            smaller(source, target, args.size)
        elif source.suffix in (".glb", ".json"):
            shutil.copyfile(source, target)
        print(target)
    return 0


if __name__ == "__main__":
    sys.exit(main())
