import sys
from pathlib import Path

import numpy as np
from PIL import Image

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import surface_bake
import walls

NAME = "things_sheet"
SEED = 1213
CELL = 512
WIDE, HIGH = 4, 2
PAD = 6.0 / CELL
CELLS = {
    "cloth": (0.0, 0.0, 1.0, 1.0), "leather": (1.0, 0.0, 1.0, 1.0), "axe": (2.0, 0.0, 1.0, 1.0), "saw": (3.0, 0.0, 1.0, 1.0),
    "metal": (0.0, 1.0, 1.0, 1.0), "straw": (1.0, 1.0, 1.0, 0.5), "dust": (1.0, 1.5, 1.0, 0.5), "sawn": (2.0, 1.0, 1.0, 1.0), "sawn_bark": (3.0, 1.0, 1.0, 1.0),
}
ACROSS_CM = {"cloth": (45.0, 45.0), "leather": (32.0, 32.0), "metal": (30.0, 30.0), "straw": (60.0, 30.0), "dust": (50.0, 25.0)}
LUMA = np.array([0.2126, 0.7152, 0.0722])
DISC = 0.94


def placed(uv, cell):
    left, top, wide, high = CELLS[cell]
    pad = PAD / np.array([wide, high])
    inside = np.clip(uv, 0.0, 1.0) * (1.0 - 2.0 * pad) + pad
    return (np.array([left, top]) + inside * np.array([wide, high])) / np.array([WIDE, HIGH])


def folded(uv_cm, cell):
    part = np.asarray(uv_cm, dtype=float) / np.array(ACROSS_CM[cell])
    return placed(1.0 - np.abs(np.mod(part, 2.0) - 1.0), cell)


def disc(across, along, reach, cell):
    return placed(0.5 + 0.5 * DISC * np.stack([across, along], axis=-1) / max(reach, 1e-6), cell)


def linear(color):
    return np.asarray(color, dtype=np.float64) ** surface_bake.DECODE


def to_mean(color, mean, saturation, hue=(1.0, 1.0, 1.0)):
    light = linear(color)
    grey = (light @ LUMA)[..., None]
    light = (grey + (light - grey) * saturation) * np.array(hue)
    return light * mean / max(float((light @ LUMA).mean()), 1e-6)


def slopes(height, steep):
    across = (np.roll(height, -1, axis=1) - np.roll(height, 1, axis=1)) * steep
    down = (np.roll(height, -1, axis=0) - np.roll(height, 1, axis=0)) * steep
    lie = np.stack([-across, down, np.ones_like(height)], axis=-1)
    return lie / np.linalg.norm(lie, axis=-1, keepdims=True) * 0.5 + 0.5


def opened(path, mode, size, box=None):
    with Image.open(path) as found:
        return np.asarray(found.convert(mode).resize(size, Image.Resampling.BOX, box=box), dtype=np.float64) / 255.0


def noise(rng, shape, cells):
    small = Image.fromarray(rng.uniform(0.0, 1.0, (cells[0] + 1, cells[1] + 1)).astype(np.float32))
    return np.asarray(small.resize((shape[1], shape[0]), Image.Resampling.BICUBIC), dtype=np.float64)


def cloth(told, surfaces):
    folder = surfaces / told["folder"]
    share = told["share"]
    with Image.open(surface_bake.needed(folder, "Displacement")) as found:
        box = (0, 0, found.width * share, found.height * share)
    color = opened(surface_bake.needed(folder, "Color"), "RGB", (CELL, CELL), box)
    height = opened(surface_bake.needed(folder, "Displacement"), "L", (CELL, CELL), box)
    rng = np.random.default_rng([SEED, 1])
    worn = 0.72 + 0.4 * noise(rng, (CELL, CELL), (7, 7)) + 0.16 * noise(rng, (CELL, CELL), (40, 40)) - 0.12
    weave = np.clip(1.0 + told["weave"] * (height - height.mean()) / max(float(height.std()), 1e-6), 0.3, 1.8)
    light = (linear(color) @ LUMA)[..., None] * (worn * weave)[..., None]
    light = light * told["mean"] / float(light.mean()) * np.array(told["hue"])
    return light, np.full((CELL, CELL), 0.95), slopes(height, told["steep"])


def leather(told, surfaces):
    folder = surfaces / told["folder"]
    color = surface_bake.picture(folder, "Color", "RGB", CELL)
    rng = np.random.default_rng([SEED, 2])
    rubbed = walls.eased(noise(rng, (CELL, CELL), (9, 9)) * 0.7 + noise(rng, (CELL, CELL), (60, 60)) * 0.3, 0.15, 1.0)
    crack = np.abs(noise(rng, (CELL, CELL), (90, 26)) - 0.5)
    crack = 1.0 - walls.eased(crack, 0.0, 0.05)
    light = to_mean(color, told["mean"], 0.0, told["hue"]) * (0.75 + 0.9 * rubbed)[..., None] * (1.0 - 0.6 * crack)[..., None]
    rough = np.clip(0.62 - 0.22 * rubbed + 0.25 * crack, 0.0, 1.0)
    lie = surface_bake.bumps(surface_bake.needed(folder, "NormalGL"), CELL)
    return light, rough, blend(lie, slopes(-crack, 1.2))


def metal(told, surfaces):
    folder = surfaces / told["folder"]
    color = surface_bake.picture(folder, "Color", "RGB", CELL)
    rough = surface_bake.picture(folder, "Roughness", "L", CELL)
    light = to_mean(color, told["mean"], told["saturation"])
    return light, np.clip(0.35 + 0.55 * rough, 0.0, 1.0), surface_bake.bumps(surface_bake.needed(folder, "NormalGL"), CELL)


def blend(first, second):
    lie = (np.asarray(first) * 2.0 - 1.0) + (np.asarray(second) * 2.0 - 1.0) * np.array([1.0, 1.0, 0.0])
    return lie / np.linalg.norm(lie, axis=-1, keepdims=True) * 0.5 + 0.5


def strewn(rng, shape, count, long, thick, lean, tones):
    from PIL import ImageDraw

    scale = 3
    high, wide = shape[0] * scale, shape[1] * scale
    color, height = Image.new("RGB", (wide, high), (26, 22, 16)), Image.new("L", (wide, high), 10)
    pens = ImageDraw.Draw(color), ImageDraw.Draw(height)
    for order in range(count):
        part = order / count
        turn = rng.normal(0.0, lean)
        reach = rng.uniform(*long) * scale / 2.0
        middle = np.array([rng.uniform(0.0, wide), rng.uniform(0.0, high)])
        ahead = np.array([np.cos(turn), np.sin(turn)]) * reach
        ends = [tuple(middle - ahead), tuple(middle + ahead)]
        tone = np.array(tones[int(rng.integers(len(tones)))]) * (0.3 + 0.75 * part) * rng.uniform(0.7, 1.2)
        broad = max(1, round(rng.uniform(*thick) * scale))
        pens[0].line(ends, fill=tuple(int(value) for value in np.clip(tone * 0.6, 0, 255)), width=broad + 2)
        pens[0].line(ends, fill=tuple(int(value) for value in np.clip(tone, 0, 255)), width=broad)
        pens[1].line(ends, fill=int(30 + 200 * part), width=broad)
    size = (shape[1], shape[0])
    return tuple(np.asarray(image.resize(size, Image.Resampling.BOX), dtype=np.float64) / 255.0 for image in (color, height))


def straw(told):
    color, height = strewn(np.random.default_rng([SEED, 3]), (CELL // 2, CELL), 1500, (60.0, 260.0), (1.4, 3.6), 0.34, ((196, 164, 96), (170, 140, 82), (208, 182, 122), (132, 108, 66)))
    return to_mean(color, told["mean"], 0.8), np.full(height.shape, 0.85), slopes(height, 2.4)


def dust(told):
    color, height = strewn(np.random.default_rng([SEED, 4]), (CELL // 2, CELL), 9000, (3.0, 14.0), (1.0, 3.2), 1.6, ((214, 176, 122), (190, 148, 98), (228, 198, 150), (160, 124, 82)))
    return to_mean(color, told["mean"], 0.75), np.full(height.shape, 0.95), slopes(height, 1.6)


def sawn(told, surfaces):
    folder = surfaces / told["folder"]
    color, mask = (np.asarray(surface_bake.picture(folder, role, mode, 1024), dtype=np.float64) for role, mode in (("Color", "RGB"), ("Opacity", "L")))
    lie = surface_bake.bumps(surface_bake.needed(folder, "NormalGL"), 1024)
    rough = np.asarray(surface_bake.picture(folder, "Roughness", "L", 1024), dtype=np.float64)
    inside = mask > 0.5
    down, across = np.nonzero(inside)
    middle = np.array([across.mean(), down.mean()])
    turns = np.linspace(-np.pi, np.pi, 361)
    steps = np.arange(0.0, 700.0)
    rays = middle[:, None, None] + np.stack([np.cos(turns)[:, None] * steps, np.sin(turns)[:, None] * steps])
    seen = np.clip(np.round(rays), 0, 1023).astype(int)
    reach = np.where(inside[seen[1], seen[0]], steps, 0.0).max(axis=1) - 4.0
    line = np.linspace(-1.0, 1.0, CELL)
    x, y = np.meshgrid(line, line)
    out, angle = np.hypot(x, y) / DISC, np.arctan2(y, x)
    far = np.clip(out, 0.0, 0.99) * np.interp(angle, turns, reach)
    at = np.clip(np.round([middle[1] + far * np.sin(angle), middle[0] + far * np.cos(angle)]), 0, 1023).astype(int)
    light = to_mean(color[at[0], at[1]], told["mean"], told["saturation"])
    rng = np.random.default_rng([SEED, 5, len(told["folder"]), ord(told["folder"][-1])])
    height = year_rings(told, rng, out, angle)
    light = light * (1.0 + height)[..., None]
    return light * told["mean"] / max(float((light[out < 1.0] @ LUMA).mean()), 1e-6), np.maximum(rough[at[0], at[1]], 0.85), blend(lie[at[0], at[1]], slopes(height, told["rings"]["steep"]))


def year_rings(told, rng, out, angle):
    rings = told["rings"]
    aside = 0.07 * np.cos(angle - rng.uniform(0.0, 2.0 * np.pi)) + 0.03 * np.sin(3.0 * angle + rng.uniform(0.0, 2.0 * np.pi)) + 0.05 * (noise(rng, out.shape, (9, 9)) - 0.5) + 0.02 * (noise(rng, out.shape, (40, 40)) - 0.5)
    place = (out + aside * out) ** rings["closer_outside"] * rings["count"]
    late = np.mod(place, 1.0) ** 1.6
    depth = -rings["dark"] * late * (0.6 + 0.4 * np.sin(1.7 * np.floor(place) + 1.0))
    crack = np.zeros_like(out)
    for order in range(rings["cracks"]):
        turn = 2.0 * np.pi * (order + rng.uniform(-0.3, 0.3)) / rings["cracks"]
        from_middle, broad = (0.0 if order < 2 else rng.uniform(0.25, 0.7)), rng.uniform(0.02, 0.055)
        jagged = np.cumsum(rng.normal(0.0, 1.0, 40)) * 0.022
        bent = angle - turn - np.interp(out, np.linspace(0.0, 1.0, 40), jagged)
        away = np.abs((bent + np.pi) % (2.0 * np.pi) - np.pi) * np.maximum(out, 0.05)
        wide = broad * walls.eased(out, from_middle - 0.02, 1.0) + 0.004
        crack = np.maximum(crack, (1.0 - walls.eased(away, 0.5 * wide, wide)) * walls.eased(out, from_middle, from_middle + 0.08))
    rim = 0.6 * walls.eased(out, 0.84, 1.0)
    return (1.0 + depth) * (1.0 - 0.88 * crack) * (1.0 - rim) - 1.0


def without_mark(values, told):
    if "mark" not in told:
        return values
    left, top, right, low, aside = (round(value * CELL) for value in told["mark"])
    values = values.copy()
    part = np.sin(np.pi * np.linspace(0.0, 1.0, right - left))[None, :, None] ** 0.3
    values[top:low, left:right] = values[top:low, left:right] * (1.0 - part) + values[top:low, left - aside:right - aside] * part
    return values


def scanned(told, sources):
    folder = sources / told["folder"]
    kinds = {kind: next((folder / "textures").glob(f"*_{kind}_*.jpg")) for kind in ("diff", "arm", "nor_gl")}
    color = without_mark(opened(kinds["diff"], "RGB", (CELL, CELL)), told)
    rng = np.random.default_rng([SEED, 6, len(told["folder"])])
    light = to_mean(color, told["mean"], told["saturation"])
    light = np.minimum(light, told["most"])
    coal = walls.eased(noise(rng, (CELL, CELL), (12, 12)) * 0.6 + noise(rng, (CELL, CELL), (70, 70)) * 0.4, 0.3, 0.75)
    rough = opened(kinds["arm"], "RGB", (CELL, CELL))[..., 1]
    return light * (1.0 - 0.6 * coal)[..., None], np.clip(rough + 0.25 * coal, 0.35, 1.0), without_mark(surface_bake.bumps(kinds["nor_gl"], CELL), told)


def drawn(spec, sources, surfaces):
    told = spec["left"]["sheet"]
    return {
        "cloth": cloth(told["cloth"], surfaces), "leather": leather(told["leather"], surfaces), "metal": metal(told["metal"], surfaces),
        "straw": straw(told["straw"]), "dust": dust(told["dust"]), "sawn": sawn(told["sawn"], surfaces), "sawn_bark": sawn(told["sawn_bark"], surfaces),
        "axe": scanned(told["axe"], sources), "saw": scanned(told["saw"], sources),
    }


def put(spec, sources, surfaces, out):
    color, rough, lie = np.zeros((HIGH * CELL, WIDE * CELL, 3)), np.ones((HIGH * CELL, WIDE * CELL)), np.zeros((HIGH * CELL, WIDE * CELL, 3)) + 0.5
    for cell, (light, dull, slope) in drawn(spec, sources, surfaces).items():
        left, top, wide, high = (round(value * CELL) for value in CELLS[cell])
        part = (slice(top, top + high), slice(left, left + wide))
        color[part], rough[part], lie[part] = np.clip(light, 0.0, 1.0) ** (1.0 / surface_bake.DECODE), dull, slope
    half = rough.reshape(HIGH * CELL // 2, 2, WIDE * CELL // 2, 2).mean(axis=(1, 3))
    quality = spec["left"]["sheet"]["quality"]
    surface_bake.saved(color, out / "textures" / f"{NAME}.jpg", quality["color"])
    surface_bake.saved(surface_bake.surface(half, 0.0), out / "textures" / f"{NAME}_surface.jpg", quality["surface"])
    surface_bake.saved(lie, out / "normals" / f"{NAME}.jpg", quality["bumps"])


def members():
    return {"color": [1.0, 1.0, 1.0], "color_picture": f"textures/{NAME}.jpg", "rough": 1.0, "surface_picture": f"textures/{NAME}_surface.jpg", "bumps_picture": f"normals/{NAME}.jpg"}
