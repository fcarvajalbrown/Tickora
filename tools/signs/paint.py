import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("cc0_textures", "meshkit", "signs"):
    sys.path.insert(0, str(TOOLS / tool))
import lettering
import psx_bake
import surface

OVERSAMPLE = 4
BLACK_PAINT = (27, 27, 29)
WHITE_PAINT = (206, 208, 204)
OCHRE = (186, 160, 96)
RED_PAINT = (126, 44, 34)


def noise(rng, height, width, rows, columns):
    lattice = rng.random((rows, columns))
    y, x = np.arange(height) * rows / height, np.arange(width) * columns / width
    y0, x0 = y.astype(int), x.astype(int)
    fy, fx = (y - y0)[:, None], (x - x0)[None, :]
    fy, fx = fy * fy * (3 - 2 * fy), fx * fx * (3 - 2 * fx)
    y1, x1 = (y0 + 1) % rows, (x0 + 1) % columns
    top = lattice[y0][:, x0] * (1 - fx) + lattice[y0][:, x1] * fx
    low = lattice[y1][:, x0] * (1 - fx) + lattice[y1][:, x1] * fx
    return top * (1 - fy) + low * fy


def layered(rng, height, width, rows, columns, octaves=3):
    total, weight, field = 0.0, 1.0, np.zeros((height, width))
    for octave in range(octaves):
        field += weight * noise(rng, height, width, min(rows << octave, height), min(columns << octave, width))
        total += weight
        weight *= 0.55
    return field / total


def step(field, low, high):
    t = np.clip((field - low) / (high - low), 0.0, 1.0)
    return t * t * (3 - 2 * t)


def mix(a, b, amount):
    return a + (np.asarray(b, dtype=float) - a) * np.asarray(amount)[..., None]


class Pen:
    def __init__(self, width, height, metres_wide, metres_high, ground):
        self.size = (width, height)
        self.scale = (width * OVERSAMPLE / metres_wide, height * OVERSAMPLE / metres_high)
        self.high = metres_high
        self.image = Image.new("RGB", (width * OVERSAMPLE, height * OVERSAMPLE), ground)
        self.canvas = ImageDraw.Draw(self.image)

    def at(self, point):
        return (round(point[0] * self.scale[0]), round((self.high - point[1]) * self.scale[1]))

    def polygon(self, points, ink):
        self.canvas.polygon([self.at(point) for point in points], fill=ink)

    def line(self, points, thick, ink):
        self.canvas.line([self.at(point) for point in points], fill=ink, width=max(1, round(thick * self.scale[0])), joint="curve")
        for point in points:
            self.oval(point, thick / 2, ink)

    def oval(self, centre, radius, ink):
        x, y = self.at(centre)
        rx, ry = round(radius * self.scale[0]), round(radius * self.scale[1])
        self.canvas.ellipse([x - rx, y - ry, x + rx, y + ry], fill=ink)

    def pixels(self):
        return np.asarray(self.image.reduce(OVERSAMPLE), dtype=float)


def grain(rng, height, width, boards, vertical):
    along, across = (height, width) if vertical else (width, height)
    streaks = layered(rng, across, along, across // 3, 6, 2)
    tone = np.repeat(rng.random(boards), -(-across // boards))[:across, None]
    field = 0.72 + 0.26 * streaks + 0.16 * tone
    edge = np.arange(across) * boards % across < boards
    field[edge] *= 0.45
    return field.T if vertical else field


def painted_lettering(entry, rng):
    width, height = entry["size"]
    wide, high = surface.LETTERED["width"], surface.LETTERED["height"]
    pen = Pen(width, height, wide, high, (0, 0, 0))
    ink = (255, 255, 255)
    cap, body, gap = entry["cap_m"], entry["letter_width"], entry["letter_gap"]
    small = cap * entry["small_cap"]
    spans = [lettering.text_width("CHIFLON", cap, body, gap), lettering.text_width("DEL", small, body, gap), lettering.text_width("DIABLO", cap, body, gap)]
    space = entry["word_gap_m"]
    left = (wide - sum(spans) - 2 * space) / 2
    base = entry["base_m"]
    lettering.draw(pen, "CHIFLON", left, base, cap, body, gap, ink, (0, 0, 0))
    lettering.draw(pen, "DEL", left + spans[0] + space, base + (cap - small) * 0.32, small, body, gap, ink, (0, 0, 0))
    lettering.draw(pen, "DIABLO", left + spans[0] + spans[1] + 2 * space, base, cap, body, gap, ink, (0, 0, 0))
    paint = pen.pixels()[..., 0] / 255.0
    boards = grain(rng, height, width, 34, True)
    worn = step(layered(rng, height, width, 5, 40), 0.60, 0.74)
    bare = np.array((74, 72, 70), dtype=float)
    colour = mix(np.broadcast_to(np.array(BLACK_PAINT, dtype=float), (height, width, 3)), bare, worn * 0.55)
    kept = paint * (1.0 - 0.55 * step(layered(rng, height, width, 9, 60), 0.62, 0.78))
    colour = mix(colour, WHITE_PAINT, kept)
    drip = step(noise(rng, height, width, 3, 128), 0.80, 0.95) * step(noise(rng, height, width, 6, 32), 0.5, 0.8)
    colour = mix(colour, (112, 112, 110), drip * 0.35 * (1 - paint))
    damp = np.linspace(0.0, 1.0, height)[:, None] ** 6
    return colour * boards[..., None] * (1.0 - 0.35 * damp)[..., None]


def cart_picture(pen, x, z, long, tall):
    wood, iron, light = (104, 74, 58), (34, 32, 32), (150, 140, 126)
    slant = long * 0.09
    pen.polygon([(x, z + tall), (x + long, z + tall), (x + long - slant, z + 0.2), (x + slant, z + 0.2)], wood)
    for index in range(1, 5):
        level = z + 0.2 + (tall - 0.2) * index / 5
        inset = slant * (1 - (level - z - 0.2) / (tall - 0.2))
        pen.line([(x + inset, level), (x + long - inset, level)], 0.014, (60, 42, 36))
    for side in (0, 1):
        top = x + long * side
        foot = x + slant + (long - 2 * slant) * side
        pen.line([(top, z + tall), (foot, z + 0.2)], 0.045, light)
        for index in range(5):
            t = index / 4
            pen.oval((top + (foot - top) * t, z + tall + (0.2 - tall) * t), 0.011, iron)
    pen.line([(x - 0.03, z + tall), (x + long + 0.03, z + tall)], 0.045, light)
    pen.line([(x + slant, z + 0.19), (x + long - slant, z + 0.19)], 0.05, iron)
    for index in range(7):
        t = (index + 0.5) / 7
        pen.oval((x + long * t, z + tall + 0.035 + 0.018 * (index % 3)), 0.07, (26, 25, 27))
    for part in (0.28, 0.72):
        centre = (x + long * part, z + 0.11)
        pen.oval(centre, 0.105, light)
        pen.oval(centre, 0.078, (44, 42, 44))
        pen.line([(centre[0] - 0.08, centre[1]), (centre[0] + 0.08, centre[1])], 0.016, light)
        pen.line([(centre[0], centre[1] - 0.07), (centre[0], centre[1] + 0.07)], 0.016, light)
        pen.oval(centre, 0.022, light)


def miner_picture(pen, x, z, reach, lean, stride):
    skin, shade, cloth, fold, hair, sash = (178, 116, 82), (132, 78, 56), (150, 160, 166), (92, 100, 110), (30, 24, 22), (196, 190, 176)
    hip, neck = (x, z + 0.55), (x + lean, z + 0.93)
    for way, tone in ((-1, fold), (1, cloth)):
        foot = (x + way * stride, z + 0.05)
        knee = ((hip[0] + foot[0]) / 2 + 0.06, z + 0.30)
        pen.line([hip, knee], 0.135, tone)
        pen.line([knee, foot], 0.095, tone)
        pen.line([(foot[0] - 0.02, z + 0.035), (foot[0] + 0.09, z + 0.03)], 0.05, shade)
    pen.line([neck, (hip[0] + 0.02, hip[1] + 0.06)], 0.19, skin)
    pen.line([(neck[0] - 0.06, neck[1] - 0.03), (hip[0] - 0.05, hip[1] + 0.10)], 0.05, shade)
    pen.line([(hip[0] - 0.08, hip[1] + 0.03), (hip[0] + 0.09, hip[1] + 0.05)], 0.065, sash)
    for drop, tone in ((0.05, shade), (0.0, skin)):
        elbow = (neck[0] + (reach - neck[0]) * 0.5, neck[1] - 0.14 - drop)
        hand = (reach, neck[1] - 0.07 - drop)
        pen.line([(neck[0] + 0.02, neck[1] - 0.05 - drop), elbow, hand], 0.062, tone)
        pen.oval(hand, 0.038, tone)
    head = (neck[0] + 0.075, neck[1] + 0.115)
    pen.oval(head, 0.082, skin)
    pen.oval((head[0] - 0.025, head[1] + 0.03), 0.078, hair)
    pen.oval((head[0] + 0.045, head[1] - 0.008), 0.05, skin)


def painted_facade(entry, rng):
    width, height = entry["size"]
    f = surface.FACADE
    wide, high = f["width"], f["height"]
    concrete, panel = (92, 86, 74), (44, 50, 54)
    pen = Pen(width, height, wide, high, OCHRE)
    pen.polygon(lettering.box(0, f["title"][1], wide, high), concrete)
    spring = f["floor"] + f["spring"]
    arch = [f["arch_half"], f["rise"], spring, f["arch_centre"], 0.0]
    pen.polygon(surface.arch_points(arch[0] + f["ring"], arch[1] + f["ring"], *arch[2:]), RED_PAINT)
    pen.polygon(surface.arch_points(*arch), (30, 26, 24))
    left, right = f["post"], wide - f["post"]
    low, top = f["sign"]
    pen.polygon(lettering.box(left, low, right, top), panel)
    for index in range(1, 5):
        level = low + (top - low) * index / 5
        pen.line([(left, level), (right, level)], 0.012, (30, 34, 38))
    ground = low + 0.17
    pen.polygon(lettering.box(left, low, right, ground), (36, 33, 32))
    for index in range(14):
        x = left + (right - left) * (index + 0.5) / 14
        pen.polygon(lettering.box(x - 0.05, ground - 0.07, x + 0.06, ground - 0.02), (78, 66, 58))
    pen.line([(left, ground), (right, ground)], 0.022, (128, 124, 120))
    cart_picture(pen, left + 1.24, ground, 1.12, 0.86)
    cart_picture(pen, left + 2.68, ground, 1.12, 0.86)
    miner_picture(pen, left + 0.42, ground, left + 0.98, 0.20, 0.17)
    miner_picture(pen, left + 0.80, ground, left + 1.27, 0.24, 0.19)
    name = "CHIFLON DEL DIABLO"
    cap = entry["cap_m"]
    body, gap, space = entry["letter_width"], entry["letter_gap"], entry["word_gap_m"]
    words = name.split()
    spans = [lettering.text_width(word, cap, body, gap) for word in words]
    x = (wide - sum(spans) - space * (len(words) - 1)) / 2
    base = f["title"][0] + (f["title"][1] - f["title"][0] - cap) / 2
    for word, span in zip(words, spans):
        lettering.draw(pen, word, x, base, cap, body, gap, (32, 30, 32), OCHRE)
        x += span + space
    colour = pen.pixels()
    rows = high - (np.arange(height) + 0.5) * high / height
    plaster = 0.80 + 0.30 * layered(rng, height, width, 24, 16, 4)
    colour = colour * plaster[..., None]
    flaked = step(layered(rng, height, width, 26, 18, 3), 0.63, 0.70) * step(-rows[:, None] + 0 * plaster, -3.4, -1.6)
    colour = mix(colour, (124, 112, 92), flaked * 0.8)
    soot = step(layered(rng, height, width, 5, 24), 0.42, 0.78) * step(rows[:, None] + 0 * plaster, 4.6, 6.3)
    colour = mix(colour, (34, 32, 29), soot * 0.85)
    runs = step(noise(rng, height, width, 4, 96), 0.68, 0.98) * step(noise(rng, height, width, 5, 14), 0.35, 0.8)
    colour = mix(colour, (70, 54, 38), runs * 0.5)
    damp = step(-rows[:, None] + 0.5 * layered(rng, height, width, 12, 12), -1.0, 0.1)
    return mix(colour, (34, 31, 28), damp * 0.85)


def painted_board(entry, rng):
    width, height = entry["size"]
    wide, high = surface.BOARD["width"], surface.BOARD["height"]
    colour = np.array((98, 86, 70), dtype=float) * grain(rng, height, width, 7, False)[..., None]
    colour = colour * (0.75 + 0.45 * layered(rng, height, width, 5, 9))[..., None]
    pen = Pen(width, height, wide, high, (0, 0, 0))
    for _, _, e, z in surface.hooks():
        pen.oval((e, z + 0.105), 0.058, (255, 255, 255))
    colour = mix(colour, (204, 198, 180), pen.pixels()[..., 0] / 255.0 * 0.92)
    for number, (_, _, e, z) in enumerate(surface.hooks(), start=1):
        x, y = round(e * width / wide), round((high - z - 0.105) * height / high)
        cells = lettering.digit_cells(f"{number:02d}")
        for column, row in cells:
            top, left = y - 5 + 2 * row, x - 7 + 2 * column
            colour[top:top + 2, left:left + 2] = (30, 28, 28)
    return colour


def painted_ledger(entry, rng):
    width, height = entry["size"]
    colour = np.array((188, 174, 138), dtype=float) * (0.78 + 0.34 * layered(rng, height, width, 6, 6))[..., None]
    lines = range(10, height - 6, 7)
    for y in lines:
        colour[y] = colour[y] * 0.80
    for page in range(2):
        left = page * width // 2
        for x in (left + 14, left + 44):
            colour[6:-4, x] = colour[6:-4, x] * (0.95, 0.68, 0.62)
        for row, y in enumerate(lines):
            if page and row > 8:
                break
            for start, end in ((left + 5, left + 11), (left + 17, left + 24 + int(rng.integers(6, 17))), (left + 47, left + 47 + int(rng.integers(5, 13)))):
                for x in range(start, end):
                    if rng.random() < 0.8:
                        lift = int(rng.integers(1, 5))
                        colour[y - lift:y - lift + 2, x] = (52, 46, 48)
    colour[:, width // 2 - 2:width // 2 + 2] *= 0.6
    colour[:3], colour[-3:] = colour[:3] * 0.75, colour[-3:] * 0.75
    return colour


def painted_ember(entry, rng):
    width, height = entry["size"]
    lump = layered(rng, height, width, 6, 6, 4)
    crack = 1.0 - np.minimum(np.abs(layered(rng, height, width, 5, 5, 3) - 0.5) / 0.09, 1.0)
    heat = crack * step(layered(rng, height, width, 3, 3, 2), 0.36, 0.62)
    colour = np.array((70, 66, 64), dtype=float) * (0.35 + 1.1 * lump)[..., None]
    colour = mix(colour, (176, 34, 10), step(heat, 0.1, 0.55))
    return mix(colour, (255, 142, 44), step(heat, 0.62, 1.0))


def painted_pane(entry, rng):
    width, height = entry["size"]
    count = entry["panes"]
    tints = np.array(entry["tints"], dtype=float)
    chosen = rng.integers(0, len(tints), (count, count))
    side = width // count
    colour = tints[np.repeat(np.repeat(chosen, side, axis=0), side, axis=1)]
    dust = 0.62 + 0.62 * layered(rng, height, width, 10, 10, 3)
    x, y = np.meshgrid(np.arange(width) % side, np.arange(height) % side)
    rim = np.minimum(np.minimum(x, side - 1 - x), np.minimum(y, side - 1 - y)) / (side / 2)
    return colour * (dust * (0.55 + 0.45 * step(rim, 0.0, 0.45)))[..., None]


def cc0_base(entry, cc0):
    return np.asarray(psx_bake.bake(cc0 / entry["asset"], entry, entry["size"][0]), dtype=float)


def baked_boards(entry, rng, cc0):
    base = cc0_base(entry, cc0).transpose(1, 0, 2)
    height, width = base.shape[:2]
    count = entry["boards"]
    out = np.zeros_like(base)
    edges = [round(height * index / count) for index in range(count + 1)]
    for top, low in zip(edges, edges[1:]):
        source = np.roll(np.roll(base, int(rng.integers(0, height)), axis=0), int(rng.integers(0, width)), axis=1)
        out[top:low] = source[top:low] * (1.0 + entry["tone"] * (rng.random() - 0.5))
        out[top] *= entry["joint"]
        out[top + 1] *= (1.0 + entry["joint"]) / 2
        seam = int(rng.integers(0, width))
        out[top:low, seam] *= entry["joint"]
        for offset in (-3, 3):
            for row in (top + (low - top) // 4, low - (low - top) // 4):
                out[row, (seam + offset) % width] *= 0.35
    return out * (1.0 - entry["dirt"] * step(layered(rng, height, width, 4, 5), 0.45, 0.8))[..., None]


def baked_brick(entry, rng, cc0):
    base = cc0_base(entry, cc0)
    height, width = base.shape[:2]
    soot = step(layered(rng, height, width, 3, 5, 3), 0.34, 0.66)
    runs = step(noise(rng, height, width, 2, 40), 0.45, 0.95) * step(noise(rng, height, width, 3, 8), 0.3, 0.8)
    colour = mix(base, base * 0.16 + 9.0, np.clip(entry["soot"] * soot + 0.55 * runs, 0.0, 1.0))
    salt = step(layered(rng, height, width, 14, 14, 3), 0.68, 0.80)
    return mix(colour, (112, 108, 102), salt * 0.4)


def baked_mossy_brick(entry, rng, cc0):
    base = baked_brick(entry, rng, cc0)
    height, width = base.shape[:2]
    bays = list(surface.MOSS["floors"])
    bay = bays.index(entry["bay"])
    moss = np.random.default_rng(entry["moss_seed"])
    shown = slice(bay * width, (bay + 1) * width)
    fields = [layered(moss, height, width * len(bays), rows, columns, octaves)[:, shown] for rows, columns, octaves in ((2, 7, 3), (12, 24, 3), (6, 12, 2), (85, 170, 1))]
    reach, stain, patches, fleck = fields
    x = (np.arange(width) + 0.5) * surface.WALL_TILE / width
    z = (np.arange(height) + 0.5) * surface.WALL_TILE / height
    over = (z[:, None] - surface.MOSS["floors"][entry["bay"]] + surface.SLOPE * x[None, :]) % surface.WALL_TILE
    over = np.where(over > surface.WALL_TILE - 0.4, 0.0, over)
    limit = surface.MOSS["top"] * (0.35 + 0.9 * step(reach, 0.25, 0.75))
    start = step(np.broadcast_to(x + bay * surface.WALL_TILE, over.shape), 0.0, 1.1)
    cover = (1.0 - step(over / limit, 0.35, 1.0)) * (1.0 - step(over, surface.MOSS["top"] - 0.25, surface.MOSS["top"])) * start
    colour = mix(base, base * (0.34, 0.40, 0.24) + (6.0, 9.0, 3.0), cover * (0.55 + 0.45 * step(stain, 0.3, 0.6)))
    bright = step(fleck, 0.66, 0.86) * step(patches, 0.50, 0.66) * step(cover, 0.05, 0.4)
    return mix(colour, (74, 92, 38), bright * 0.75)


def baked_step(entry, rng, cc0):
    base = cc0_base(entry, cc0)
    height, width = base.shape[:2]
    metres = np.arange(width) * entry["tile_m"] / width
    ridge = (metres % entry["ridge_m"]) / entry["ridge_m"]
    along = metres % surface.TREAD
    shade = np.where(ridge < 0.34, 0.62, 1.0) * np.where(along > surface.TREAD - 0.035, 1.22, 1.0) * np.where(along < 0.03, 0.55, 1.0)
    wear = step(layered(rng, height, width, 5, 5, 3), 0.42, 0.72)[..., None]
    colour = base * (shade[None, :, None] * (1 - 0.45 * wear) + 0.45 * wear)
    return colour * (0.7 + 0.5 * layered(rng, height, width, 6, 4, 3))[..., None]


def baked_plain(entry, rng, cc0):
    base = cc0_base(entry, cc0)
    return base.transpose(1, 0, 2) if entry.get("turned", False) else base


PAINTED = {"lettered": painted_lettering, "facade": painted_facade, "lamp_board": painted_board, "ledger": painted_ledger, "ember": painted_ember, "pane": painted_pane}
BAKED = {"boards": baked_boards, "brick": baked_brick, "mossy_brick": baked_mossy_brick, "step": baked_step, "plain": baked_plain}


def paint(entry, cc0=None):
    rng = np.random.default_rng(entry["seed"])
    if entry["kind"] in PAINTED:
        colour = PAINTED[entry["kind"]](entry, rng)
    else:
        colour = BAKED[entry["kind"]](entry, rng, cc0)
    image = Image.fromarray(np.clip(np.floor(colour + 0.5), 0, 255).astype(np.uint8), "RGB")
    return image.quantize(entry["colours"], method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)


def build(spec, out, cc0=None):
    textures, normals = out / "textures", out / "normals"
    textures.mkdir(parents=True, exist_ok=True)
    normals.mkdir(parents=True, exist_ok=True)
    table = {}
    for name, entry in sorted(spec["materials"].items()):
        table[name] = {"specular": entry["specular"], "specular_power": entry["specular_power"], "size": entry["size"]}
        if entry["kind"] in BAKED and cc0 is None:
            continue
        paint(entry, cc0).save(textures / f"{name}.png", optimize=True)
        if "normal_size" in entry:
            normal = psx_bake.bake_normal(cc0 / entry["asset"], entry["normal_size"])
            normal.save(normals / f"{name}.png", optimize=True)
    (textures / "materials.json").write_text(json.dumps(table, indent=1, sort_keys=True) + "\n", encoding="utf-8", newline="\n")
    return table


def main(argv=None):
    parser = argparse.ArgumentParser(description="Paint the surface kit's textures: signs, boards, brick, treads and glass, as indexed PNGs. Painted kinds need no input; baked kinds read CC0 downloads from --cc0 and are left alone without it.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/surface/textures.json"))
    parser.add_argument("--out", type=Path, default=Path("assets/gen/surface"))
    parser.add_argument("--cc0", type=Path)
    args = parser.parse_args(argv)
    table = build(json.loads(args.spec.read_text(encoding="utf-8")), args.out, args.cc0)
    size = sum(path.stat().st_size for path in args.out.glob("textures/*.png"))
    print(f"{len(table)} materials, {size} bytes of textures -> {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
