import argparse
from pathlib import Path

import numpy as np
from PIL import Image

HALF_SIZE = (960, 540)
LUMA = (0.2126, 0.7152, 0.0722)
GROUND_AHEAD = (slice(400, 525), slice(400, 530))
FAR_WALL = (slice(80, 270), slice(350, 610))
OWN_BLACK_PERCENTILE = 1
SEEN_STEPS = 10


def measure(picture: Image.Image) -> dict[str, float]:
    light = np.asarray(picture.convert("RGB").resize(HALF_SIZE, Image.BOX)).astype(float) @ LUMA
    own_black = np.percentile(light, OWN_BLACK_PERCENTILE)
    return {
        "mean": light.mean(),
        "median": np.median(light),
        "p95": np.percentile(light, 95),
        "max": light.max(),
        "below4": 100 * (light < 4).mean(),
        "below8": 100 * (light < 8).mean(),
        "seen": 100 * (light > own_black + SEEN_STEPS).mean(),
        "ground": light[GROUND_AHEAD].mean(),
        "far": light[FAR_WALL].mean(),
    }


def table(folders: list[Path]) -> str:
    paths = sorted((path for folder in folders for path in folder.glob("*.png")), key=lambda path: (path.name, path.parent.name))
    lines = []
    for path in paths:
        with Image.open(path) as picture:
            values = measure(picture)
        if not lines:
            lines.append(" " * 40 + "".join(name.rjust(8) for name in values))
        lines.append(f"{path.stem} {path.parent.name}".ljust(40) + "".join(f"{value:8.1f}" for value in values.values()))
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(
        description="Say how bright each picture of the mine is: the share below 4 and 8 of 255, the share seen more than 10 steps above the picture's own black, and the ground and the far wall ahead."
    )
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--jpg", type=Path, help="also keep every picture as a small file here, in a folder of the same name")
    arguments = parser.parse_args(argv)
    print(table(arguments.folders))
    if arguments.jpg:
        for folder in arguments.folders:
            kept = arguments.jpg / folder.name
            kept.mkdir(parents=True, exist_ok=True)
            for path in sorted(folder.glob("*.png")):
                with Image.open(path) as picture:
                    picture.convert("RGB").save(kept / f"{path.stem}.jpg", quality=92, subsampling=0)


if __name__ == "__main__":
    main()
