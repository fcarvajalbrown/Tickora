import argparse
import hashlib
import json
import os
import sys
import zlib
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

HERE = Path(__file__).resolve().parent
for folder in (HERE, HERE.parent / "cc0_textures"):
    sys.path.insert(0, str(folder))
import cut
import draw
import fetch_texture_ninja

MAKERS = hashlib.sha256(b"".join((HERE / name).read_bytes().replace(b"\r\n", b"\n") for name in ("cut.py", "draw.py", "stain_sheets.py"))).hexdigest()
LEVELS = 4.0 / 3.0
MEGABYTE = 1_000_000
WALLS = {"coal": ((34, 34, 38), 1.0), "coal by a lamp": ((34, 34, 38), 8.0), "shale by a lamp": ((74, 72, 70), 4.0), "wood by a lamp": ((92, 78, 62), 2.0), "brick": ((112, 74, 60), 1.0), "lime": ((168, 164, 150), 1.0)}
GROUND_CM = 300.0
FLAT = (128, 128, 255)
CUTS = {"darker": cut.darker, "lines": cut.lines, "patch": cut.patch, "paler": cut.paler}


def written(path, save):
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(f"{path.name}.part")
    with open(part, "wb") as handle:
        save(handle)
    os.replace(part, path)
    return path


def saved(values, mode, path):
    levels = np.floor(np.clip(values, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)
    return written(path, lambda handle: Image.fromarray(levels, mode).save(handle, format="PNG", compress_level=6))


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()[:16]


def sheet_size(kind, largest):
    share = min(1.0, largest / max(kind["sheet"]))
    return tuple(int(side * share) for side in kind["sheet"])


def cell_size(kind, largest):
    return tuple(side // count for side, count in zip(sheet_size(kind, largest), kind["cells"]))


def gap(spec, cell):
    return max(1, min(cell) // spec["gap_share"])


def inner_size(spec, kind, largest):
    cell = cell_size(kind, largest)
    room = gap(spec, cell)
    return cell[0] - 2 * room, cell[1] - 2 * room


def edge(shape, rng, open_side=None, fade=0.16):
    high, wide = shape
    x = (np.arange(wide) + 0.5) / wide
    y = (np.arange(high) + 0.5) / high
    rough = (draw.noise(shape, rng, 6, 4) - 0.5) * fade
    kept = np.ones(shape)
    for side, away in (("left", x[None, :]), ("right", 1.0 - x[None, :]), ("top", y[:, None]), ("bottom", 1.0 - y[:, None])):
        if side != open_side:
            kept = kept * cut.ramp(0.0, fade, away + rough * np.minimum(1.0, away / fade))
    return kept


def wandered(alpha, rng, told):
    high, wide = alpha.shape
    down, across = np.mgrid[0:high, 0:wide].astype(np.float64)
    across += (draw.noise(alpha.shape, rng, 2, 3) - 0.5) * 2.0 * told["aside"] * wide
    moved = ndimage.map_coordinates(alpha, [down, across], order=1, mode="nearest")
    broad = cut.soft(moved, told["soft"] * wide)
    held = broad * (told["crisp"] * moved + 1.0 - told["crisp"])
    faded = 1.0 - told["gone"] * cut.ramp(0.35, 0.75, draw.noise(alpha.shape, rng, 3, 3))
    return np.clip(held * faded * edge(alpha.shape, rng, None, 0.1), 0.0, 1.0)


def filled(colour, alpha):
    weight = np.where(alpha > 0.02, alpha, 0.0)
    if weight.sum() <= 0.0:
        return colour
    out = np.broadcast_to((colour * weight[..., None]).sum(axis=(0, 1)) / weight.sum(), colour.shape).copy()
    for reach in (32.0, 8.0, 2.0):
        near = cut.soft(weight, reach)
        spread = np.stack([cut.soft(colour[..., channel] * weight, reach) for channel in range(3)], axis=-1)
        trust = np.clip(near / 0.02, 0.0, 1.0)[..., None]
        out = out * (1.0 - trust) + spread / np.maximum(near, 1e-6)[..., None] * trust
    return np.where(alpha[..., None] > 0.02, colour, out)


def like(colour, alpha, wanted):
    middle = (colour * alpha[..., None]).sum(axis=(0, 1)) / max(alpha.sum(), 1e-6)
    grey = (colour @ cut.LUMA) / max(float(middle @ cut.LUMA), 1e-6)
    return np.clip(np.clip(grey, 0.35, 1.8)[..., None] * wanted, 0.0, 1.0)


def calmed(colour, toward, share, light):
    wanted = cut.linear(np.asarray(toward) / 255.0)
    return np.clip(light * (colour * (1.0 - share) + (colour @ cut.LUMA)[..., None] / float(wanted @ cut.LUMA) * wanted * share), 0.0, 1.0)


def piece(root, spec, name, index, largest):
    kind = spec["kinds"][name]
    entry = {**kind.get("each", {}), **kind["pieces"][index]}
    size = inner_size(spec, kind, largest)
    shape = (size[1], size[0])
    rng = np.random.default_rng([spec["seed"], zlib.crc32(name.encode()), index])
    options = entry.get("options", {})
    height = tone = None
    if "draw" in entry:
        made = draw.KINDS[entry["draw"]](shape, rng, **options)
        alpha, height, tone = made["alpha"], made.get("height"), made.get("tone")
        colour = np.zeros((*shape, 3))
    elif entry["cut"] == "shape":
        alpha = cut.shape(root / spec["source_root"] / entry["from"], size)
        colour = np.zeros((*shape, 3))
    else:
        light = cut.photograph(root / spec["source_root"] / entry["from"], size, tuple(entry.get("crop", (0, 0, 1, 1))), entry.get("turn", 0))
        colour, alpha = CUTS[entry["cut"]](light, **options)
    if entry.get("fill"):
        alpha = np.clip(alpha / max(float(np.quantile(alpha, 0.98)), 0.05), 0.0, 1.0)
    if "draw" not in entry and entry["cut"] != "shape":
        alpha = alpha * edge(shape, rng, entry.get("open"), entry.get("fade", 0.16))
    alpha = np.clip(alpha * kind.get("gain", 1.0), 0.0, 1.0)
    if "wander" in entry:
        alpha = wandered(alpha, rng, entry["wander"])
    if "calm" in kind and "color" not in kind:
        colour = calmed(colour, *kind["calm"])
    if "color" in kind:
        wanted = cut.linear(np.asarray(kind["color"]) / 255.0)
        colour = like(colour, alpha, wanted) if entry.get("cut") == "patch" else np.broadcast_to(wanted, (*shape, 3))
    if tone is not None:
        colour = np.clip(colour * tone[..., None], 0.0, 1.0)
    if kind.get("bumps_cm") and height is None:
        raised = 1.0 if entry.get("cut") == "paler" else -1.0
        grain = cut.soft(colour @ cut.LUMA, 1.0) - cut.soft(colour @ cut.LUMA, 8.0)
        height = raised * cut.soft(alpha, max(shape) / 400.0) + np.clip(grain, -0.2, 0.2) * alpha
    if alpha.max() < 0.1:
        raise SystemExit(f"{name}, piece {index}: nothing of the stain is left. Change its crop or its limits")
    return filled(np.asarray(colour, dtype=np.float64), alpha), alpha, height


def key_of(root, spec, name, index, largest):
    kind = spec["kinds"][name]
    entry = {**kind.get("each", {}), **kind["pieces"][index]}
    source = (root / spec["source_root"] / entry["from"]).stat().st_size if "from" in entry else 0
    return digest([MAKERS, name, index, entry, kind.get("color"), kind.get("calm"), kind.get("gain"), kind.get("bumps_cm"), inner_size(spec, kind, largest), spec["seed"], source])


def kept_piece(root, spec, name, index, largest):
    path = root / spec["pieces"] / f"{name}_{index}_{key_of(root, spec, name, index, largest)}.npz"
    if not path.exists():
        colour, alpha, height = piece(root, spec, name, index, largest)
        parts = {"colour": cut.encoded(colour).astype(np.float32), "alpha": alpha.astype(np.float32)}
        if height is not None:
            parts["height"] = height.astype(np.float32)
        written(path, lambda handle: np.savez(handle, **parts))
        print(f"{name} {index}: made", flush=True)
    with np.load(path) as stored:
        return {part: stored[part] for part in stored.files}


def normals(height, deep_pixels):
    down, across = np.gradient(height * deep_pixels)
    vectors = np.stack([-across, down, np.ones_like(height)], axis=-1)
    return vectors / np.linalg.norm(vectors, axis=-1, keepdims=True) * 0.5 + 0.5


def material_text(kind, name):
    members = {"format": "tickora-material", "version": 0, "drawn": "decal", "color_picture": f"textures/marks/{name}.png"}
    if "rough" in kind:
        members["rough"] = kind["rough"]
    if kind.get("bumps_cm"):
        members["bumps_picture"] = f"normals/marks/{name}.png"
    members.update(paints=kind["paints"], opacity=kind["opacity"], cells=kind["cells"])
    return "{\n" + ",\n".join(f"  {json.dumps(member)}: {json.dumps(value)}" for member, value in members.items()) + "\n}\n"


def sheet(root, spec, name, largest, out, again=False):
    kind = spec["kinds"][name]
    keys = [key_of(root, spec, name, index, largest) for index in range(len(kind["pieces"]))]
    state = digest([keys, kind, sheet_size(kind, largest), spec["gap_share"]])
    stamp = root / spec["pieces"] / f"{name}_{largest}.done"
    picture = out / "textures" / "marks" / f"{name}.png"
    if not again and picture.exists() and stamp.exists() and stamp.read_text(encoding="utf-8") == f"{state} {out.resolve()}":
        return False
    wide, high = sheet_size(kind, largest)
    cell = cell_size(kind, largest)
    room = gap(spec, cell)
    colour, bent = np.zeros((high, wide, 4)), np.empty((high, wide, 3))
    bent[:] = np.asarray(FLAT) / 255.0
    deep = kind.get("bumps_cm", 0.0) * cell[0] / float(np.mean(kind["width_cm"]))
    for index in range(len(kind["pieces"])):
        parts = kept_piece(root, spec, name, index, largest)
        left, top = index % kind["cells"][0] * cell[0], index // kind["cells"][0] * cell[1]
        inside = (slice(top + room, top + cell[1] - room), slice(left + room, left + cell[0] - room))
        whole = (slice(top, top + cell[1]), slice(left, left + cell[0]))
        colour[whole][..., :3] = np.pad(parts["colour"], ((room, room), (room, room), (0, 0)), mode="edge")
        colour[inside][..., 3] = parts["alpha"]
        if deep:
            bent[inside] = normals(parts["height"], deep)
    if deep:
        saved(bent, "RGB", out / "normals" / "marks" / f"{name}.png")
    saved(colour, "RGBA", picture)
    written(out / "materials" / "marks" / f"{name}.material.json", lambda handle: handle.write(material_text(kind, name).encode()))
    written(stamp, lambda handle: handle.write(f"{state} {out.resolve()}".encode()))
    return True


def picture_of(ground, colour, shape, across_cm):
    if ground is None:
        return np.broadcast_to(colour, (*shape, 3))
    side = max(8, round(shape[1] / across_cm * GROUND_CM))
    with Image.open(next(Path(ground).glob("*Color*"))) as opened:
        light = cut.linear(np.asarray(opened.convert("RGB").resize((side, side), Image.Resampling.BOX), dtype=np.float64) / 255.0)
    light = light * (colour / np.maximum(light.mean(axis=(0, 1)), 1e-6))
    return np.tile(light, (shape[0] // side + 1, shape[1] // side + 1, 1))[:shape[0], :shape[1]]


def shown(spec, name, largest, out, path, grounds=None):
    kind = spec["kinds"][name]
    with Image.open(out / "textures" / "marks" / f"{name}.png") as opened:
        opened.thumbnail((768, 768))
        stain = np.asarray(opened.convert("RGBA"), dtype=np.float64) / 255.0
    light, alpha = cut.linear(stain[..., :3]), stain[..., 3:] * kind["opacity"]
    across = float(np.mean(kind["width_cm"])) * kind["cells"][0]
    rows = []
    for wall, (colour, lamp) in WALLS.items():
        ground = picture_of((grounds or {}).get(wall.split()[0]), cut.linear(np.asarray(colour) / 255.0), alpha.shape[:2], across)
        rows.append(lamp * (ground * (1.0 - alpha * (1.0 - light)) if kind["paints"] == "darkens" else ground * (1.0 - alpha) + light * alpha))
    board = np.concatenate([np.concatenate(rows[start:start + 3], axis=1) for start in range(0, len(rows), 3)])
    return saved(cut.encoded(board), "RGB", path)


def sources(spec):
    return sorted({entry["from"] for kind in spec["kinds"].values() for entry in kind["pieces"] if "from" in entry})


def chosen(spec, only):
    return {**spec, "kinds": {name: kind for name, kind in spec["kinds"].items() if not only or name in only}}


def missing(root, spec):
    return [name for name in sources(spec) if not (root / spec["source_root"] / name).exists()]


def fetch(root, spec, download=fetch_texture_ninja.fetch):
    manifest = root / spec["manifest"]
    rows = json.loads(manifest.read_text(encoding="utf-8")) if manifest.exists() else []
    known = {row["asset"]: row["sha256"] for row in rows}
    for name in sources(spec):
        if name in known and (root / spec["source_root"] / name).exists():
            continue
        record = download(name.removeprefix("texture_ninja/"), root / spec["source_root"])
        if known.get(name, record["sha256"]) != record["sha256"]:
            raise SystemExit(f"{name}: sha256 {record['sha256']} does not match the manifest {known[name]}")
        fetch_texture_ninja.merge_manifest(manifest, [record])
        print(f"{name}: sha256 {record['sha256'][:12]}", flush=True)


def texels(spec, name, largest):
    kind = spec["kinds"][name]
    wide, high = sheet_size(kind, largest)
    return wide * high * (2 if kind.get("bumps_cm") else 1)


def budget(spec, largests):
    lines = ["| Largest side | Sheets | Variants | Plain RGBA, MB | BC7, MB |", "| ---: | ---: | ---: | ---: | ---: |"]
    kinds = spec["kinds"]
    sheets = sum(2 if kind.get("bumps_cm") else 1 for kind in kinds.values())
    for largest in largests:
        total = sum(texels(spec, name, largest) for name in kinds) * LEVELS / MEGABYTE
        lines.append(f"| {largest} | {sheets} | {sum(len(kind['pieces']) for kind in kinds.values())} | {total * 4:.0f} | {total:.0f} |")
    return "\n".join(lines)


def table(spec):
    lines = ["| Kind | Variants | From photographs | Width, cm | Paints | Bumps | Pixels a cm |", "| --- | ---: | ---: | --- | --- | --- | ---: |"]
    for name, kind in spec["kinds"].items():
        low, high = kind["width_cm"]
        photographs = sum("from" in entry for entry in kind["pieces"])
        lines.append(f"| {name} | {len(kind['pieces'])} | {photographs} | {low} to {high} | {kind['paints']} | {'yes' if kind.get('bumps_cm') else 'no'} | {cell_size(kind, max(kind['sheet']))[0] / ((low + high) / 2.0):.0f} |")
    return "\n".join(lines)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Make the sheets of stains a game needs: cut out of CC0 photographs or drawn by formula, laid out in cells with room between them, each with its material file. Every piece is kept as soon as it is made, so the same command goes on where it stopped.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/stains.json"))
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--out", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--largest", type=int, default=2048, help="no sheet has a side longer than this")
    parser.add_argument("--only", nargs="*", help="names of the kinds to make")
    parser.add_argument("--again", action="store_true", help="lay out sheets that are already there once more")
    parser.add_argument("--look", action="store_true", help="also show each sheet on six walls, plain and in a lamp's light, under look/ beside the sheets")
    parser.add_argument("--ground", action="append", default=[], help="NAME=FOLDER: show that wall with the colour picture in the folder, 3 m wide, in place of one flat colour; may be given more than once")
    parser.add_argument("--sources", action="store_true", help="only name the photographs that are not fetched yet")
    parser.add_argument("--fetch", action="store_true", help="only fetch those photographs and note them in the manifest, one after another")
    parser.add_argument("--budget", action="store_true", help="only say what the sheets hold and how much memory they take on the graphics card")
    args = parser.parse_args(argv)
    spec = json.loads((args.root / args.spec).read_text(encoding="utf-8"))
    if args.budget:
        print(f"{table(spec)}\n\n{budget(spec, (2048, 1024, 512))}")
        return 0
    if args.sources:
        absent = missing(args.root, spec)
        print(f"{len(sources(spec))} photographs, {len(absent)} missing: {' '.join(absent) or 'none'}")
        return 0
    if args.fetch:
        fetch(args.root, chosen(spec, args.only))
        return 0
    out = args.out or args.root / spec["out"]
    for name in args.only or spec["kinds"]:
        absent = [entry["from"] for entry in spec["kinds"][name]["pieces"] if "from" in entry and not (args.root / spec["source_root"] / entry["from"]).exists()]
        if absent:
            print(f"{name}: left out, not fetched yet: {' '.join(absent)}", flush=True)
            continue
        fresh = sheet(args.root, spec, name, args.largest, out, args.again)
        print(f"{name}: {'made' if fresh else 'already there'}, {(out / 'textures' / 'marks' / f'{name}.png').stat().st_size / MEGABYTE:.1f} MB", flush=True)
        if args.look:
            shown(spec, name, args.largest, out, out / "look" / f"{name}.png", dict(one.split("=", 1) for one in args.ground))
    return 0


if __name__ == "__main__":
    sys.exit(main())
