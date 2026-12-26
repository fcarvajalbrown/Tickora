import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("cc0_textures", "surface_bake"):
    sys.path.insert(0, str(TOOLS / tool))
import material_file
import psx_bake

DECODE = 2.2
LUMA = np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
COLOUR_QUALITY, BUMP_QUALITY = 90, 94
LEVELS = 4.0 / 3.0
MEGABYTE = 1_000_000
ROLES = ("Color", "AmbientOcclusion", "Displacement", "Roughness", "NormalGL")
BYTES = {"plain": {"color": 4, "surface": 4, "bumps": 4}, "packed": {"color": 1, "surface": 1, "bumps": 1}}


def needed(folder, role):
    path = psx_bake.find_map(folder, role)
    if path is None:
        raise SystemExit(f"{folder}: no {role} map")
    return path


def picture(folder, role, mode, size):
    path = needed(folder, role)
    with Image.open(path) as opened:
        if min(opened.size) < size:
            raise SystemExit(f"{path} is {opened.size[0]} pixels wide, fewer than the {size} asked for; fetch a larger one")
        found = opened.convert(mode)
        if found.size != (size, size):
            found = found.resize((size, size), Image.Resampling.BOX)
        return np.asarray(found, dtype=np.float32) / 255.0


def bumps(path, size):
    with Image.open(path) as opened:
        channels = [Image.fromarray(channel) for channel in np.moveaxis(np.asarray(opened.convert("RGB"), dtype=np.float32) / 127.5 - 1.0, -1, 0)]
    vectors = np.stack([np.asarray(channel.resize((size, size), Image.Resampling.BOX)) for channel in channels], axis=-1)
    return vectors / np.maximum(np.linalg.norm(vectors, axis=-1, keepdims=True), 1e-6) * 0.5 + 0.5


def enlarged(mask, size):
    side = len(mask)
    wrapped = np.tile(mask, (3, 3)).astype(np.float32)
    scale = size // side
    grown = Image.fromarray(wrapped).resize((side * 3 * scale, side * 3 * scale), Image.Resampling.BICUBIC, reducing_gap=None)
    return np.clip(np.asarray(grown)[size:2 * size, size:2 * size], 0.0, 1.0)


def stretched(level):
    low, high = float(level.min()), float(level.max())
    return (level - low) / max(high - low, 1e-6)


def coloured(root, folder, look, size, drawn_at):
    rgb = picture(folder, "Color", "RGB", size)
    shade = np.ones((size, size), dtype=np.float32)
    if look.get("ao", 0.0) > 0.0:
        shade *= 1.0 - look["ao"] * (1.0 - picture(folder, "AmbientOcclusion", "L", size))
    if look.get("height_shade", 0.0) > 0.0:
        shade *= 1.0 - look["height_shade"] * (1.0 - stretched(picture(folder, "Displacement", "L", size)))
    if "grime" in look:
        blotch = picture(root / look["grime"]["asset"], "Color", "L", size)
        shade *= 1.0 - look["grime"]["strength"] * (1.0 - stretched(blotch))
    middle = rgb.mean(axis=(0, 1))
    rgb = middle + (rgb - middle) * float(look.get("contrast", 1.0))
    grey = (rgb @ LUMA)[..., None]
    rgb = grey + (rgb - grey) * float(look.get("saturation", 1.0))
    tint = np.broadcast_to(np.asarray(look.get("tint", (1, 1, 1)), dtype=np.float32), (size, size, 3))
    for patch in look.get("patches", []):
        mask = enlarged(psx_bake.patch_mask(folder, patch, drawn_at), size)[..., None]
        tint = tint * (1.0 - mask) + np.asarray(patch["tint"], dtype=np.float32) * mask
    return np.clip(rgb * shade[..., None] * tint, 0.0, 1.0)


def as_bright_as(rgb, wanted):
    light = rgb ** DECODE
    for _ in range(4):
        light = np.clip(light * (wanted / np.maximum(light.mean(axis=(0, 1)), 1e-6)), 0.0, 1.0)
    return light ** (1.0 / DECODE)


def mean_light(path):
    with Image.open(path) as opened:
        return (np.asarray(opened.convert("RGB"), dtype=np.float32) / 255.0) ** DECODE


def surface(rough, metal=1.0):
    white = np.ones_like(rough)
    return np.stack([white, rough, white * metal], axis=-1)


def saved(values, path, quality=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    image = Image.fromarray(np.floor(np.clip(values, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8))
    if quality is None:
        image.save(path, optimize=False)
    else:
        image.save(path, quality=quality, subsampling=0, optimize=False)
    return path


def bake(root, spec, name, most, out):
    entry = {**spec["defaults"], **spec["materials"][name]}
    looks = json.loads((root / spec["looks"]).read_text(encoding="utf-8"))
    look = {**looks["materials"].get(name, {}), **entry.get("look", {})}
    size = min(int(entry["size"]), most)
    folder = root / spec["source_root"] / look["asset"]
    rgb = coloured(root / spec["source_root"], folder, look, size, int(looks["size"]))
    today = root / entry.get("like", f"{looks['out']}/{name}.png")
    if today.exists():
        rgb = as_bright_as(rgb, mean_light(today).mean(axis=(0, 1)))
    saved(rgb, out / "textures" / f"{name}.jpg", COLOUR_QUALITY)
    saved(surface(picture(folder, "Roughness", "L", size)), out / "textures" / f"{name}_surface.jpg", COLOUR_QUALITY)
    saved(bumps(needed(folder, "NormalGL"), size), out / "normals" / f"{name}.jpg", BUMP_QUALITY)
    if entry["height"]:
        saved(picture(folder, "Displacement", "L", size), out / "heights" / f"{name}.png")
    members = {"color_picture": f"textures/{name}.jpg", "surface_picture": f"textures/{name}_surface.jpg", "bumps_picture": f"normals/{name}.jpg", "rough": float(entry["rough"])}
    if entry["metal"]:
        members["metal"] = float(entry["metal"])
    material_file.write(out, name, members)
    return size


def share(out, name, source, like, rough):
    path = out / "materials" / f"{source}.material.json"
    if not path.exists():
        raise SystemExit(f"{name} uses the pictures of {source}, which are not made yet")
    known = json.loads(path.read_text(encoding="utf-8"))
    members = {member: known[member] for member in known if member not in ("format", "version")}
    wanted, there = (mean_light(picture).mean(axis=(0, 1)) for picture in (like, out / members["color_picture"]))
    members |= {"color": [round(float(part), 4) for part in wanted / np.maximum(there, 1e-6)], "rough": float(rough)}
    return material_file.write(out, name, members)


def fetched(root, spec):
    folder = root / spec["source_root"]
    looks = json.loads((root / spec["looks"]).read_text(encoding="utf-8"))["materials"]
    wanted = set()
    for name, entry in spec["materials"].items():
        look = {**looks.get(name, {}), **entry.get("look", {})}
        wanted |= {look["asset"], *(patch["asset"] for patch in look.get("patches", [])), *([look["grime"]["asset"]] if "grime" in look else [])}
    missing = sorted(asset for asset in wanted if any(psx_bake.find_map(folder / asset, role) is None for role in ROLES))
    return sorted(wanted), missing


def card_memory(sizes, packing):
    texels = sum(size * size for size in sizes)
    return texels * LEVELS * sum(BYTES[packing].values()) / MEGABYTE


def budget(spec, most):
    named = {name: int({**spec["defaults"], **entry}["size"]) for name, entry in {**spec["materials"], **spec.get("scans", {})}.items()}
    lines = ["| Largest picture | Sets | Plain RGBA, MB | BC7 and BC5, MB |", "| ---: | ---: | ---: | ---: |"]
    for largest in most:
        sizes = [min(size, largest) for size in named.values()]
        lines.append(f"| {largest} | {len(sizes)} | {card_memory(sizes, 'plain'):.0f} | {card_memory(sizes, 'packed'):.0f} |")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Remake a game's repeating surfaces from their CC0 sources at 1k or 2k: colour, a surface picture (roughness in green, metal in blue), normal map, height, and a material file for each. The looks (tint, contrast, patches) come from the psx_bake spec, and the average light of each colour picture stays that of today's small one. A material on the shared list gets no pictures of its own, only a file that tints those of another.")
    parser.add_argument("--spec", type=Path, required=True)
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--out", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--largest", type=int, default=2048, help="no picture is wider than this, such as 1024")
    parser.add_argument("--only", nargs="*", help="names of the materials to make")
    parser.add_argument("--again", action="store_true", help="also remake materials that are already there")
    parser.add_argument("--budget", action="store_true", help="only say how much memory the pictures take on the graphics card")
    parser.add_argument("--sources", action="store_true", help="only name the sources, and those not fetched yet")
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    if args.budget:
        print(budget(spec, (2048, 1024, 512)))
        return 0
    if args.sources:
        wanted, missing = fetched(args.root, spec)
        print(f"wanted: {' '.join(wanted)}\nmissing: {' '.join(missing) or 'none'}")
        return 0
    out = args.out or args.root / spec["out"] / str(args.largest)
    shared = spec.get("shared", {})
    asked = args.only or [*sorted(spec["materials"]), *sorted(shared)]
    for name in sorted(asked, key=lambda name: name in shared):
        if not args.again and (out / "materials" / f"{name}.material.json").exists():
            print(f"{name}: already there", flush=True)
            continue
        if name in shared:
            share(out, name, shared[name]["pictures_of"], args.root / shared[name]["like"], shared[name]["rough"])
            print(f"{name}: the pictures of {shared[name]['pictures_of']}", flush=True)
            continue
        print(f"{name}: {bake(args.root, spec, name, args.largest, out)} pixels", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
