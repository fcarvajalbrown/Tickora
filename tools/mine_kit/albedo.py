import argparse
import json
import sys
from pathlib import Path

import numpy
from PIL import Image

REAL = {
    "coal walls under ground, from and to": (0.01, 0.10),
    "coal walls, the figure mine lighting is reckoned with": (0.04, 0.04),
}
REAL_FROM = "Martell and Sammarco, NIOSH, Luminance Measurement for Underground Mine Lighting"


def linear(picture: Path) -> numpy.ndarray:
    with Image.open(picture) as opened:
        told = numpy.asarray(opened.convert("RGB"), dtype=numpy.float64) / 255.0
    low = told / 12.92
    high = ((told + 0.055) / 1.055) ** 2.4
    return numpy.where(told <= 0.04045, low, high)


def luma(colour) -> float:
    return float(0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2])


def measured(picture: Path, tint=(1.0, 1.0, 1.0)) -> dict:
    light = linear(picture) * numpy.asarray(tint)
    grey = light @ numpy.asarray([0.2126, 0.7152, 0.0722])
    return {
        "mean": float(grey.mean()),
        "dark_tenth": float(numpy.quantile(grey, 0.1)),
        "light_tenth": float(numpy.quantile(grey, 0.9)),
    }


def of_kit(kit: Path) -> dict:
    found = {}
    for file in sorted((kit / "materials").glob("*.material.json")):
        told = json.loads(file.read_text(encoding="utf-8"))
        tint = told.get("color", [1.0, 1.0, 1.0])
        picture = told.get("color_picture")
        name = file.name.removesuffix(".material.json")
        if picture and (kit / picture).is_file():
            found[name] = measured(kit / picture, tint)
        else:
            found[name] = {"mean": luma(tint), "dark_tenth": luma(tint), "light_tenth": luma(tint)}
    return found


def of_pictures(folder: Path) -> dict:
    return {file.stem: measured(file) for file in sorted(folder.glob("*.png"))}


def main(argv=None):
    parser = argparse.ArgumentParser(description="How much light each surface gives back, as a share of what falls on it: the mean of its colour picture times its tint, in linear light, with the darkest and lightest tenth. Today's pictures and the kit's, beside what real coal walls give back.")
    parser.add_argument("--kit", type=Path, help="the folder the kit was made into")
    parser.add_argument("--today", type=Path, help="the folder of today's colour pictures")
    parser.add_argument("--json", type=Path, help="write the numbers here as well")
    args = parser.parse_args(argv)
    tables = {}
    if args.today:
        tables["today"] = of_pictures(args.today)
    if args.kit:
        tables["kit"] = of_kit(args.kit)
    if not tables:
        parser.error("name --kit, --today or both")
    for title, table in tables.items():
        print(f"{title}: mean, darkest tenth, lightest tenth")
        for name, one in sorted(table.items(), key=lambda item: item[1]["mean"]):
            print(f"  {name:24} {one['mean']:.3f}  {one['dark_tenth']:.3f}  {one['light_tenth']:.3f}")
    print(f"real surfaces, from and to ({REAL_FROM})")
    for name, (low, high) in REAL.items():
        print(f"  {name}: {low:.2f} to {high:.2f}")
    if args.json:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(json.dumps({**tables, "real": REAL, "real_from": REAL_FROM}, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
