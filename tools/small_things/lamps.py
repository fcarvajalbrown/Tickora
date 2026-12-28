import numpy as np

import baking
import field
import glb
import material_file
import scan_import
import surface_bake

BRASS, CHIMNEY = "Lantern_01", "Lantern_01_glass"
CHIMNEY_AT = (0.012, 0.485, 0.555, 0.725)
FLAME_CM = 9.4
FEWEST = 24
CORD_TO = 0.84
LAMP_BASE = "lightbulb_01_base"
FILAMENT = 0.049
GLASS_AT = (0.03, 0.64, 0.03, 0.47)
HOT_SKIN = 0.0006
SHADE, INSIDE, SOCKET, CORD = (0.52, 0.70), (0.72, 0.86), (0.885, 0.935), (0.95, 0.995)


def lathe(profile, sections, across, down, closed=False):
    profile = np.asarray(profile, dtype=float)
    around = np.linspace(0, 2 * np.pi, sections + 1)
    along = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(profile, axis=0), axis=1))])
    along /= along[-1]
    tangent = np.gradient(profile, axis=0)
    out = glb.unit(np.stack([tangent[:, 1], -tangent[:, 0]], axis=-1))
    rows = np.zeros((len(profile), sections + 1, 8))
    rows[..., 0], rows[..., 1], rows[..., 2] = profile[:, :1] * np.cos(around), profile[:, 1:], profile[:, :1] * np.sin(around)
    rows[..., 3], rows[..., 4], rows[..., 5] = out[:, :1] * np.cos(around), out[:, 1:], out[:, :1] * np.sin(around)
    rows[..., 6] = across[0] + (across[1] - across[0]) * np.linspace(0, 1, sections + 1)
    rows[..., 7] = (down[0] + (down[1] - down[0]) * along)[:, None]
    a, b, c, d = rows[:-1, :-1], rows[:-1, 1:], rows[1:, 1:], rows[1:, :-1]
    found = np.concatenate([np.stack(three, axis=2).reshape(-1, 3, 8) for three in ((a, b, c), (a, c, d))])
    flat = np.cross(found[:, 1, :3] - found[:, 0, :3], found[:, 2, :3] - found[:, 0, :3])
    found = found[np.linalg.norm(flat, axis=1) > 1e-12]
    flat = np.cross(found[:, 1, :3] - found[:, 0, :3], found[:, 2, :3] - found[:, 0, :3])
    wrong = (flat * found[..., 3:6].mean(axis=1)).sum(axis=-1) < 0
    found[wrong] = found[wrong][:, ::-1]
    return found


def tube(path, thick, sections, across, down):
    path = np.asarray(path, dtype=float)
    rows = np.zeros((len(path), sections + 1, 8))
    around = np.linspace(0, 2 * np.pi, sections + 1)
    along = glb.unit(np.gradient(path, axis=0))
    side = glb.unit(np.cross(along, np.array([0.31, 0.2, 0.93])))
    lift = np.cross(along, side)
    out = side[:, None] * np.cos(around)[None, :, None] + lift[:, None] * np.sin(around)[None, :, None]
    rows[..., :3], rows[..., 3:6] = path[:, None] + thick * out, out
    rows[..., 6] = np.linspace(across[0], across[1], len(path))[:, None]
    rows[..., 7] = np.linspace(down[0], down[1], sections + 1)[None]
    a, b, c, d = rows[:-1, :-1], rows[:-1, 1:], rows[1:, 1:], rows[1:, :-1]
    found = np.concatenate([np.stack(three, axis=2).reshape(-1, 3, 8) for three in ((a, b, c), (a, c, d))])
    flat = np.cross(found[:, 1, :3] - found[:, 0, :3], found[:, 2, :3] - found[:, 0, :3])
    wrong = (flat * found[..., 3:6].mean(axis=1)).sum(axis=-1) < 0
    found[wrong] = found[wrong][:, ::-1]
    return found


def outline(corners, rings):
    points = corners[..., :3].reshape(-1, 3)
    heights = np.linspace(points[:, 1].min(), points[:, 1].max(), rings)
    radii = np.hypot(points[:, 0], points[:, 2])
    near = (heights[1] - heights[0]) * 0.35
    return [(radii[np.abs(points[:, 1] - height) < near].max(), height) for height in heights]


def as_few(island, count):
    while True:
        try:
            return scan_import.reduced(island, count)
        except ValueError:
            count = int(count * 1.3) + 1


def by_island(corners, count):
    whole = scan_import.islands(corners)
    sizes = np.array([float(np.linalg.norm(np.cross(island[:, 1, :3] - island[:, 0, :3], island[:, 2, :3] - island[:, 0, :3]), axis=1).sum()) for island in whole])
    shares = np.maximum(count * sizes ** 0.5 / (sizes ** 0.5).sum(), FEWEST).astype(int)
    return np.concatenate([as_few(island, share) for island, share in zip(whole, shares)])


def lantern(entry, sources, out):
    source = glb.Source(sources / entry["model"])
    body = by_island(source.corners(BRASS), entry["triangles"])
    glass = lathe(outline(source.corners(CHIMNEY), 8), 14, CHIMNEY_AT[:2], CHIMNEY_AT[3:1:-1])
    size = entry["size"]
    pictures, _, _ = source.pictures("Lantern_01_brass")
    color = baking.picture(pictures["color"], "RGB", size).astype(float)
    surface = baking.picture(pictures["surface"], "RGB", size).astype(float)
    bumps = surface_bake.bumps(pictures["bumps"], size) * 2.0 - 1.0
    left, right, top, bottom = (round(value * size) for value in CHIMNEY_AT)
    rows, columns = slice(top - 5, bottom + 5), slice(0, right + 5)
    down, across = np.meshgrid(np.arange(rows.start, rows.stop), np.arange(columns.start, columns.stop), indexing="ij")
    turn = 2 * np.pi * (across - left) / (right - left)
    low, high = (glass[..., 1].min() * 100, glass[..., 1].max() * 100)
    height = low + (high - low) * np.clip((bottom - down) / (bottom - top), 0, 1)
    points = np.stack([3.4 * np.cos(turn), 3.4 * np.sin(turn), height], axis=-1)
    streaks = field.cloud(points * np.array([1.0, 1.0, 0.35]), 1.1, 17)
    fine = field.cloud(points, 0.35, 23)
    soot = np.clip((height - FLAME_CM - 0.6) / 2.6 + 0.9 * (streaks - 0.45), 0.0, 1.0)
    spots = np.clip((fine - 0.66) * 7.0, 0.0, 1.0)
    color[rows, columns] = baking.mixed(np.broadcast_to(np.array([0.36, 0.29, 0.20]), (*soot.shape, 3)), np.broadcast_to(np.array([0.05, 0.04, 0.035]), (*soot.shape, 3)), np.clip(soot + 0.5 * spots, 0, 1))
    surface[rows, columns] = np.stack([np.ones_like(soot), 0.16 + 0.6 * soot + 0.25 * spots, np.zeros_like(soot)], axis=-1)
    bumps[rows, columns] = np.array([0.0, 0.0, 1.0])
    core = np.exp(-(((height - FLAME_CM) / 1.15) ** 2))
    round_it = np.exp(-(((height - FLAME_CM) / 2.6) ** 2))
    clear = (1.0 - 0.85 * soot) * (1.0 - 0.6 * spots) * (0.75 + 0.5 * streaks)
    glow = np.zeros((size, size, 3))
    glow[rows, columns] = (core[..., None] * np.array([1.0, 0.86, 0.60]) + round_it[..., None] * np.array([0.72, 0.42, 0.18]) + np.array([0.16, 0.075, 0.03])) * clear[..., None]
    baking.put(out, entry["material"], color, surface[..., 0], surface[..., 1], surface[..., 2] * entry["metal"], glb.unit(bumps), {"glow": [1.0, 0.72, 0.42], "glow_strength": entry["glow"]}, glow)
    baking.put_mesh(out, "save_lantern", entry["material"], np.concatenate([body, glass]))


def turned_over(corners):
    turned = corners.copy()
    turned[..., 1] = FILAMENT - corners[..., 1]
    turned[..., 2] = -corners[..., 2]
    turned[..., 4:6] = -corners[..., 4:6]
    turned[..., 7] = corners[..., 7] * 0.5
    return turned


def pear(glass, skin=0.0):
    points = glass[..., :3].reshape(-1, 3)
    heights, ring = np.unique(points[:, 1].round(4), return_inverse=True)
    radii = np.zeros(len(heights))
    np.maximum.at(radii, ring, np.hypot(points[:, 0], points[:, 2]))
    along = np.sin(np.linspace(-np.pi / 2, np.pi / 2, 15)) * 0.5 + 0.5
    wanted = heights[0] + (heights[-1] - heights[0]) * along
    return [(0.0, heights[0] - skin), *((np.interp(height, heights, radii) + skin, height) for height in wanted[1:])]


def hot_glass(size):
    down, across = np.meshgrid((np.arange(size) + 0.5) / size, (np.arange(size) + 0.5) / size, indexing="ij")
    belly = np.exp(-(((down - 0.58) / 0.34) ** 2))
    warm = np.array([1.0, 0.80, 0.52])
    return np.clip(baking.mixed(np.broadcast_to(warm * 0.22, (size, size, 3)), np.ones((size, size, 3)), belly), 0, 1)


def shade():
    outer = [(0.02, 0.098), (0.045, 0.094), (0.085, 0.076), (0.13, 0.043), (0.168, 0.004), (0.172, -0.002)]
    inner = [(0.170, -0.002), (0.166, 0.003), (0.128, 0.040), (0.083, 0.072), (0.043, 0.090), (0.019, 0.094)]
    return np.concatenate([lathe(outer[::-1], 20, (0.0, 1.0), SHADE[::-1]), lathe(inner[::-1], 20, (0.0, 1.0), INSIDE[::-1])])


def plate():
    top = [(0.104, 0.018), (0.101, 0.019), (0.084, 0.010), (0.075, 0.006), (0.0, 0.006)]
    under = [(0.0, 0.0), (0.073, 0.0), (0.086, 0.007), (0.102, 0.016), (0.104, 0.018)]
    stained = INSIDE[0] + 0.85 * (INSIDE[1] - INSIDE[0])
    return np.concatenate([lathe(top, 24, (0.0, 1.0), (INSIDE[0], stained)), lathe(under, 24, (0.0, 1.0), SHADE)])


def lamp_pictures(entry, sources, source):
    size = entry["size"]
    half = size // 2
    pictures, _, _ = source.pictures(LAMP_BASE)
    rust = baking.part_of(sources / entry["rust"], "Color").astype(float)
    down, across = np.meshgrid((np.arange(size) + 0.5) / size, (np.arange(size) + 0.5) / size, indexing="ij")
    turn = across * 2 * np.pi
    points = np.stack([9.0 * np.cos(turn), 9.0 * np.sin(turn), down * 60.0], axis=-1)
    wide, fine = field.cloud(points, 4.0, 3), field.cloud(points, 0.9, 13)
    orange = baking.tiled(rust, across * 3.0, down * 3.0)
    color = np.zeros((size, size, 3))
    rough, metal = np.full((size, size), 0.6), np.zeros((size, size))

    def band(at):
        return (down > at[0] - 0.012) & (down < at[1] + 0.012)

    def within(at):
        return np.clip((down - at[0]) / (at[1] - at[0]), 0, 1)

    rim = np.maximum(np.exp(-(1 - within(SHADE)) / 0.09), 0.8 * np.exp(-within(SHADE) / 0.06))
    chips = np.clip((wide * 0.6 + fine * 0.6 + 0.55 * rim - 0.80) * 8.0, 0, 1)
    enamel = np.array([0.105, 0.15, 0.13]) * (0.75 + 0.5 * fine[..., None])
    outside = baking.mixed(enamel, orange * 0.75, chips)
    chalk = np.array([0.70, 0.67, 0.58]) * (0.8 + 0.3 * wide[..., None])
    heat = np.clip(np.exp(-(1 - within(INSIDE)) / 0.25) * 0.9 + 0.8 * (wide - 0.4), 0, 0.85)
    inside_chips = np.clip((wide * 0.6 + fine * 0.6 + 0.55 * np.exp(-within(INSIDE) / 0.08) - 0.84) * 8.0, 0, 1)
    inside = baking.mixed(baking.mixed(chalk, np.broadcast_to(np.array([0.20, 0.13, 0.07]), chalk.shape), heat), orange * 0.8, inside_chips)
    for at, look, shine in ((SHADE, outside, 0.30 + 0.6 * chips), (INSIDE, inside, 0.42 + 0.5 * inside_chips)):
        color[band(at)], rough[band(at)] = look[band(at)], shine[band(at)]
    color[band(SOCKET)] = (np.array([0.075, 0.052, 0.04]) * (0.7 + 0.7 * fine[..., None]))[band(SOCKET)]
    rough[band(SOCKET)] = 0.42
    weave = 0.75 + 0.35 * np.sin(across * 900.0 + down * 700.0)
    color[band(CORD)] = (np.array([0.115, 0.09, 0.07]) * (weave * (0.6 + 0.8 * fine))[..., None])[band(CORD)]
    rough[band(CORD)] = 0.9

    bulb, shine = (baking.picture(pictures[role], "RGB", (size, half)).astype(float) for role in ("color", "surface"))
    glass = across[:half] < 0.675
    neck = 1 - np.clip((down[:half] - GLASS_AT[2]) / (GLASS_AT[3] - GLASS_AT[2]) / 0.45, 0, 1)
    dust = np.clip(0.55 * neck + 0.7 * (wide[:half] - 0.35) + 0.4 * (fine[:half] - 0.5), 0, 1)
    milk = np.array([0.46, 0.44, 0.39]) * (0.85 + 0.3 * fine[:half, :, None])
    color[:half] = np.where(glass[..., None], baking.mixed(milk, np.broadcast_to(np.array([0.13, 0.10, 0.075]), milk.shape), dust), bulb * 0.8)
    rough[:half] = np.where(glass, 0.14 + 0.5 * dust, np.clip(shine[..., 1] + 0.1, 0, 1))
    metal[:half] = np.where(glass, 0.0, shine[..., 2] * 0.7)
    height = np.where(down > 0.5, -0.8 * chips - 0.3 * fine, 0.0)
    bumps = baking.bumps_of(height, 1.5)
    return color, rough, metal, bumps


def hanging_lamp(entry, sources, out):
    source = glb.Source(sources / entry["model"])
    whole = [turned_over(island) for island in scan_import.islands(source.corners())]
    glass = whole[0]
    seen = [island for island in whole[1:] if island[..., 1].max() > glass[..., 1].max() + 0.01]
    screw = np.concatenate([as_few(island, entry["screw_triangles"]) for island in seen])
    bulb = lathe(pear(glass), 24, GLASS_AT[:2], GLASS_AT[3:1:-1])
    socket = lathe([(0.0165, 0.036), (0.0195, 0.038), (0.0195, 0.066), (0.016, 0.074), (0.009, 0.086), (0.0035, 0.09)], 12, (0.0, 1.0), SOCKET)
    line = tube([(0.0, 0.088, 0.0), (0.001, CORD_TO * 0.5, 0.001), (0.0, CORD_TO, 0.0)], 0.0035, 6, (0.0, 1.0), CORD)
    color, rough, metal, bumps = lamp_pictures(entry, sources, source)
    name = entry["material"]
    baking.put(out, name, color, np.ones_like(rough), rough, metal, bumps, {})
    baking.put_mesh(out, "hanging_lamp", name, np.concatenate([bulb, screw, socket, line, shade()]))
    baking.put_mesh(out, "enamel_plate", name, plate())
    lit = f"{name}_lit"
    surface_bake.saved(hot_glass(entry["glow_size"]), out / "textures" / f"{lit}.png", None)
    material_file.write(out, lit, {"color_picture": f"textures/{lit}.png", "glow": [1.0, 0.92, 0.72], "glow_strength": entry["glow"], "glow_picture": f"textures/{lit}.png"})
    baking.put_mesh(out, "hanging_lamp_glow", lit, lathe(pear(glass, HOT_SKIN), 24, (0.0, 1.0), (1.0, 0.0)))
