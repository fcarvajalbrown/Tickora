import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


PATCH_EDGE = 0.03


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Bake ambientCG maps into PSX albedo textures: colour times occlusion and height shading, tinted, with patches of a second tint where another colour map is bright, alpha from the opacity map, downsized to one power-of-two size. Materials listed under normal_maps also get their OpenGL normal map downsized as vectors into the normal_out folder.")
    parser.add_argument("--spec", type=Path, required=True)
    parser.add_argument("--root", type=Path, default=Path("."))
    return parser.parse_args(argv)


def find_map(folder, suffix):
    found = sorted(folder.glob(f"*_{suffix}.*"))
    return found[0] if found else None


def grey(path, size):
    return np.asarray(Image.open(path).convert("L").resize((size, size), Image.Resampling.LANCZOS), dtype=np.float32) / 255.0


def patch_mask(folder, patch, size):
    source = find_map(folder.parent / patch["asset"], "Color")
    if source is None:
        raise SystemExit(f"{folder}: patch asset has no colour map")
    level = np.roll(grey(source, size), tuple(patch.get("shift", (0, 0))), axis=(0, 1))
    broad = level
    for axis in (0, 1):
        broad = sum(np.roll(broad, step, axis=axis) for step in range(-4, 5)) / 9.0
    mixed = level * 0.35 + broad * 0.65
    edge = np.quantile(mixed, 1.0 - float(patch["cover"]))
    return np.clip((mixed - edge) / PATCH_EDGE + 0.5, 0.0, 1.0)


def bake(folder, entry, size):
    colour_path = find_map(folder, "Color")
    if colour_path is None:
        raise SystemExit(f"{folder}: no colour map")
    rgb = np.asarray(Image.open(colour_path).convert("RGB").resize((size, size), Image.Resampling.LANCZOS), dtype=np.float32) / 255.0
    shade = np.ones((size, size), dtype=np.float32)
    ao_path = find_map(folder, "AmbientOcclusion")
    if ao_path is not None and entry.get("ao", 0.0) > 0.0:
        shade *= 1.0 - entry["ao"] * (1.0 - grey(ao_path, size))
    height_path = find_map(folder, "Displacement")
    if height_path is not None and entry.get("height_shade", 0.0) > 0.0:
        height = grey(height_path, size)
        span = max(float(height.max() - height.min()), 1e-6)
        shade *= 1.0 - entry["height_shade"] * (1.0 - (height - height.min()) / span)
    if "grime" in entry:
        dirt = find_map(folder.parent / entry["grime"]["asset"], "Color")
        if dirt is None:
            raise SystemExit(f"{folder}: grime asset has no colour map")
        blotch = grey(dirt, size)
        span = max(float(blotch.max() - blotch.min()), 1e-6)
        shade *= 1.0 - entry["grime"]["strength"] * (1.0 - (blotch - blotch.min()) / span)
    contrast = float(entry.get("contrast", 1.0))
    if contrast != 1.0:
        rgb = rgb.mean(axis=(0, 1)) + (rgb - rgb.mean(axis=(0, 1))) * contrast
    saturation = float(entry.get("saturation", 1.0))
    if saturation != 1.0:
        luma = rgb @ np.asarray([0.2126, 0.7152, 0.0722], dtype=np.float32)
        rgb = luma[..., None] + (rgb - luma[..., None]) * saturation
    tint = np.tile(np.asarray(entry.get("tint", [1, 1, 1]), dtype=np.float32), (size, size, 1))
    for patch in entry.get("patches", []):
        mask = patch_mask(folder, patch, size)[..., None]
        tint = tint * (1.0 - mask) + np.asarray(patch["tint"], dtype=np.float32) * mask
    rgb = np.clip(rgb * shade[..., None] * tint, 0.0, 1.0)
    pixels = (rgb * 255.0 + 0.5).astype(np.uint8)
    if entry.get("alpha", False):
        opacity_path = find_map(folder, "Opacity")
        if opacity_path is None:
            raise SystemExit(f"{folder}: alpha asked but no opacity map")
        alpha = (grey(opacity_path, size) >= 0.5).astype(np.uint8) * 255
        return Image.fromarray(np.dstack([pixels, alpha]), "RGBA")
    return Image.fromarray(pixels, "RGB")


def bake_normal(folder, size):
    path = find_map(folder, "NormalGL")
    if path is None:
        raise SystemExit(f"{folder}: no OpenGL normal map")
    source = np.asarray(Image.open(path).convert("RGB"), dtype=np.float64) / 255.0 * 2.0 - 1.0
    height, width = source.shape[:2]
    if height % size or width % size:
        raise SystemExit(f"{path}: {width}x{height} does not divide into {size} texel blocks")
    blocks = source.reshape(size, height // size, size, width // size, 3).mean(axis=(1, 3))
    length = np.linalg.norm(blocks, axis=2, keepdims=True)
    unit = np.where(length > 1e-6, blocks / np.maximum(length, 1e-6), [0.0, 0.0, 1.0])
    return Image.fromarray(np.floor((unit * 0.5 + 0.5) * 255.0 + 0.5).astype(np.uint8), "RGB")


def main(argv=None):
    args = parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    out = args.root / spec["out"]
    out.mkdir(parents=True, exist_ok=True)
    for name, entry in sorted(spec["materials"].items()):
        if entry.get("generated", False):
            continue
        image = bake(args.root / spec["source_root"] / entry["asset"], entry, int(spec["size"]))
        image.save(out / f"{name}.png", optimize=False)
        print(f"{name}: {entry['asset']} -> {out / (name + '.png')}")
    for name in spec.get("normal_maps", []):
        normals = args.root / spec["normal_out"]
        normals.mkdir(parents=True, exist_ok=True)
        entry = spec["materials"][name]
        bake_normal(args.root / spec["source_root"] / entry["asset"], int(spec["size"])).save(normals / f"{name}.png", optimize=False)
        print(f"{name}: {entry['asset']} -> {normals / (name + '.png')}")
    table = {}
    for name, entry in spec["materials"].items():
        table[name] = {"tile_m": float(entry["tile_m"]), "alpha": bool(entry.get("alpha", False))}
        if "opacity" in entry:
            table[name]["opacity"] = float(entry["opacity"])
    (out / "materials.json").write_text(json.dumps(table, indent=1, sort_keys=True) + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__":
    main()
