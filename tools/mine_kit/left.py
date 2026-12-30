import math
import sys
from pathlib import Path

import numpy as np
from scipy.interpolate import LinearNDInterpolator, NearestNDInterpolator
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components
from scipy.spatial import cKDTree

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import debris
import forms
import glb
import grime
import litter
import road
import shapes
import things_sheet
import walls
import wood

SEED = 1301
START = "look_things_"
SHEET = things_sheet.NAME
TIMBER = wood.TIMBER
BUCKET = road.SCAN + "bucket"
FAR = 2
CASTER_BEHIND_CM = 4.5
COAL_DUST = np.array([0.16, 0.15, 0.14])
CANVAS = (0.5, 0.46, 0.39)
SACK = (0.42, 0.37, 0.29)
WEBBING = (0.2, 0.17, 0.12)
LINING = (0.34, 0.3, 0.23)
LEATHER = (0.33, 0.25, 0.18)
DARK_LEATHER = (0.24, 0.19, 0.15)
TIN = (0.75, 0.73, 0.68)
OLD_IRON = (0.3, 0.25, 0.21)
ROPE = (0.42, 0.34, 0.23)
STRAW = (0.62, 0.52, 0.33)
SAWDUST = (0.62, 0.5, 0.36)
END_PALE = (0.78, 0.72, 0.62)
BLOTS_CM = (6.0, 11.0, 23.0, 40.0)
SHADE = (0.1, 0.09, 0.08)
SHADE_SLIM = 0.84
SCAN_TRIANGLES = {"saw": (420, 170, 60), "axe": (460, 170, 60)}
CHAIN_IRON = (0.17, 0.14, 0.12)
SAW_LEVEL = 8.6
SAW_HIGH_CM = 15.5
SAW_STEEL = (0.5, 0.47, 0.44)
AXE_HELVE = (0.62, 0.56, 0.5)
FOOT_CM = 9.0
WELD_CM = 0.05
WALING_POST_AT = 0.4
WALING_POST_SUNK_CM = 8.0
WALING_POST_LET_IN_CM = 2.0
SAMPLE_CM = 2.0
STALKS_REACH_CM = 34.5
POSTS = "look_set_"
POSTS_WITHIN_CM = 45.0
POSTS_UP_TO_CM = 200.0
POST_CELL_CM = 3.0
HIDDEN_SHARE = 0.5
LOW_BEYOND_REACH_CM = 3.0
RESTS_WITHIN_CM = 2.5
TOUCHES_WITHIN_CM = 3.0
SUNK_AT_MOST_CM = 9.0
USED_START = START + "used_"
USED_SHADE = (0.72, 0.7, 0.68)
USED_TIN = np.array([0.55, 0.52, 0.48])
HEAPS = {"lime": (0.72, 0.7, 0.64), "sawdust": SAWDUST}
VESSEL_TRIANGLES = {"bucket": (520, 170), "can": (210, 80), "lantern": (640,)}
LANTERN_CM = ((5.6, 0.0), (5.9, 5.0), (3.8, 7.0), (4.3, 13.0), (3.3, 19.0), (4.6, 21.0), (1.2, 26.0))
VESSELS = {"bucket": (0.74, 17.5, 37.0), "can": (1.0, 6.2, 15.0), "lantern": (1.0, 6.1, 27.0)}


def solid(corners):
    return corners if shapes.volume(corners) >= 0.0 else flipped(corners)


def flipped(corners):
    turned = corners[:, ::-1].copy()
    turned[..., 3:6] *= -1.0
    return turned


def swept(path_cm, ring_of, crease=50.0, shut=False, helper=(1.0, 0.0, 0.0)):
    path = np.asarray(path_cm, dtype=float) / shapes.METRE
    ahead = np.roll(path, -1, axis=0) - np.roll(path, 1, axis=0) if shut else np.gradient(path, axis=0)
    ahead = glb.unit(ahead)
    across = np.broadcast_to(np.asarray(helper, dtype=float), path.shape)
    across = glb.unit(across - (across * ahead).sum(axis=1, keepdims=True) * ahead)
    lift = np.cross(ahead, across)
    rings = np.stack([path[row] + (np.asarray(ring_of(row / max(len(path) - (0 if shut else 1), 1))) / shapes.METRE) @ np.stack([across[row], lift[row]]) for row in range(len(path))])
    pairs = list(zip(rings, np.roll(rings, -1, axis=0) if shut else rings[1:]))
    points = [shapes.quads(near, far) for near, far in pairs]
    if not shut:
        points += [shapes.fan(rings[0], rings[0].mean(axis=0))[:, ::-1], shapes.fan(rings[-1], rings[-1].mean(axis=0))]
    points = np.concatenate(points)
    return solid(shapes.skinned(points, shapes.box_uv(points, 1.0), crease))


def round_ring(across_cm, lift_cm, sides):
    angles = np.arange(sides) / sides * 2.0 * math.pi
    return np.stack([across_cm * np.cos(angles), lift_cm * np.sin(angles)], axis=-1)


def tube(path_cm, thick_cm, sides, shut=False, helper=(0.31, 0.22, 0.93)):
    return swept(path_cm, lambda part: round_ring(thick_cm, thick_cm, sides), 60.0, shut, helper)


def strap(path_cm, wide_cm, thick_cm, helper):
    half = np.array([[-wide_cm, -thick_cm], [wide_cm, -thick_cm], [wide_cm, thick_cm], [-wide_cm, thick_cm]]) / 2.0
    return swept(path_cm, lambda part: half, 30.0, False, helper)


def moved(corners, at_cm, turn=None):
    return shapes.moved(corners, turn, np.asarray(at_cm, dtype=float) / shapes.METRE)


def turned(x=0.0, y=0.0, z=0.0):
    return shapes.turn("y", y) @ shapes.turn("z", z) @ shapes.turn("x", x)


def smooth_noise(rng, points, sizes_cm=BLOTS_CM):
    return np.clip(grime.blotches(rng, points, sizes_cm), -1.6, 1.6)


def skin(rng, corners, cell, color, shine=0.3, dirt=0.45, dust=0.35, ground=None, uv=None):
    corners = np.asarray(corners)[..., :8].copy()
    if uv is None and cell in things_sheet.ACROSS_CM:
        start = rng.uniform(0.0, 40.0, 2)
        corners[..., 6:8] = things_sheet.folded(shapes.box_uv(corners[..., :3], 1.0) * shapes.METRE + start, cell)
    elif uv is not None:
        corners[..., 6:8] = uv
    points, up = corners[..., :3], corners[..., 4]
    tint = np.broadcast_to(np.asarray(color, dtype=float), (*points.shape[:2], 3)).copy()
    spots = smooth_noise(rng, points)
    tint *= (1.0 - dirt * walls.eased(spots, -0.7, 1.1))[..., None]
    lying = dust * walls.eased(up + 0.2 * spots, 0.35, 0.95)
    tint += (COAL_DUST - tint) * lying[..., None]
    gloss = np.full(points.shape[:2], float(shine)) * (1.0 - 0.8 * lying)
    if ground is not None:
        above = points[..., 1] * shapes.METRE - ground + 2.5 * spots
        tint *= (0.32 + 0.68 * walls.eased(above, 0.0, FOOT_CM))[..., None]
    return np.concatenate([corners, np.clip(tint, 0.02, 1.0), np.clip(gloss, 0.05, 1.0)[..., None]], axis=-1)


def shadow_of(found, rng, corners):
    corners = np.asarray(corners)[..., :8]
    uv = things_sheet.placed(np.full((*corners.shape[:2], 2), 0.5), "metal")
    put(found, SHEET, skin(rng, corners, "metal", SHADE, 0.1, 0.2, 0.0, None, uv))


def slim(corners, share=SHADE_SLIM):
    made = np.asarray(corners).copy()
    middle = made[..., :3].reshape(-1, 3).mean(axis=0)
    made[..., :3] = middle + (made[..., :3] - middle) * share
    return made


def timber(corners, key, style="old", shade=1.0, grain=None):
    made = wood.toned(corners, [SEED % 997, *key], style, grain)
    made[..., 11] = np.clip(made[..., 11] * shade, 0.03, 1.0)
    return made


def put(found, name, corners):
    if len(corners):
        found.setdefault(name, []).append(corners)


def cut_log(rng, long_cm, thick_cm, sides, rows, ragged=0.03):
    made = wood.log(rng, long_cm, thick_cm, sides, rows)
    made = moved(made, [0.0, -long_cm / 2.0, 0.0])
    body, ends = made[: -2 * sides], made[-2 * sides:].copy()
    middles = np.repeat([ends[:sides, :, :3].reshape(-1, 3).mean(axis=0), ends[sides:, :, :3].reshape(-1, 3).mean(axis=0)], sides, axis=0)[:, None]
    away = ends[..., :3] - middles
    spin = rng.uniform(0.0, 2.0 * math.pi)
    angle = np.arctan2(away[..., 2], away[..., 0]) + spin
    out = np.hypot(away[..., 0], away[..., 2])
    out = np.where(out > 0.2 * out.max(), 1.0, 0.0)
    ends[..., 6:8] = np.stack([out * np.cos(angle), out * np.sin(angle)], axis=-1)
    slope = rng.uniform(-ragged, ragged, 2)
    for part in (body, ends):
        near = np.abs(part[..., 1]) > (long_cm / 2.0 - 0.5) / shapes.METRE
        part[..., 1] += np.where(near, slope[0] * part[..., 0] * 6.0 + slope[1] * part[..., 2] * 6.0, 0.0)
    ends[..., 3:6] = shapes.flat_normals(ends[..., :3])[:, None, :]
    return body, ends


def put_log(found, rng, key, long_cm, thick_cm, at_cm, turn, sides, rows=1, style="new", cell="sawn", shade=1.0, pale=END_PALE):
    body, ends = (moved(part, at_cm, turn) for part in cut_log(rng, long_cm, thick_cm, sides, rows))
    if style is None:
        shadow_of(found, rng, slim(np.concatenate([body[..., :8], ends[..., :8]])))
        return
    put(found, TIMBER, timber(body, key, style, shade))
    uv = things_sheet.disc(ends[..., 6], ends[..., 7], 1.0, cell)
    put(found, SHEET, skin(rng, ends, cell, np.array(pale) * rng.uniform(0.7, 1.05), 0.1, 0.4, 0.0, None, uv))


def ribbon_sheet(points_cm, towards):
    points = np.asarray(points_cm, dtype=float)
    return road.sheet(points, np.zeros((*points.shape[:2], 2)), np.zeros((*points.shape[:2], 0)), towards)


class Site:
    def __init__(self, spec, piece_of, table, name):
        row, column, side = spec["left"]["places"][name]
        self.key = [row, column, side]
        yaw = side * 90.0 + 180.0
        at = np.array([150.0 * math.cos(math.radians(side * 90.0)), 150.0 * math.sin(math.radians(side * 90.0))])
        pieces = table["tiles"][f"{row},{column}"]
        floors = [self.beside(piece_of(piece[0], 0), piece, at, yaw) for piece in pieces if piece[0].startswith("look_floor_")]
        points = np.concatenate(floors).reshape(-1, 3)
        points = points[np.unique(points[:, [0, 2]].round(1), axis=0, return_index=True)[1]]
        self.near = NearestNDInterpolator(points[:, [0, 2]], points[:, 1])
        self.floor = LinearNDInterpolator(points[:, [0, 2]], points[:, 1])
        faces = [self.beside(piece_of(piece[0], 0), piece, at, yaw) for piece in pieces if piece[0].startswith(("look_wall_", "look_lagging_")) and "_top_" not in piece[0] and np.hypot(piece[1] - at[0], piece[2] - at[1]) < 1.0]
        wooden = lambda made: {name: corners for name, corners in made.items() if name != debris.COLLAR}
        sets = [self.beside(wooden(piece_of(piece[0], 0)), piece, at, yaw) for piece in pieces if piece[0].startswith(POSTS)]
        posts = self.strewn(np.concatenate(sets)) if sets else np.zeros((0, 3))
        posts = posts[(posts[:, 0] < POSTS_WITHIN_CM) & (posts[:, 1] < POSTS_UP_TO_CM)]
        self.faces = np.concatenate([self.strewn(np.concatenate(faces)), posts])
        self.posts = {}
        for out, up, along in posts:
            cell = (int(up // POST_CELL_CM), int(along // POST_CELL_CM))
            self.posts[cell] = max(self.posts.get(cell, -1e9), out)

    @staticmethod
    def beside(made, piece, at, yaw):
        points = np.concatenate([corners[..., :3] for corners in made.values()]) * shapes.METRE
        turn, back = math.radians(piece[4]), math.radians(yaw)
        north = points[..., 0] * math.cos(turn) - points[..., 2] * math.sin(turn) + piece[1] - at[0]
        east = points[..., 0] * math.sin(turn) + points[..., 2] * math.cos(turn) + piece[2] - at[1]
        return np.stack([north * math.cos(back) + east * math.sin(back), points[..., 1] + piece[3], -north * math.sin(back) + east * math.cos(back)], axis=-1)

    @staticmethod
    def strewn(faces):
        rng = np.random.default_rng([SEED, 1])
        share = rng.dirichlet((1.0, 1.0, 1.0), (len(faces), 60))
        return np.concatenate([faces.reshape(-1, 3), np.einsum("fsk,fkc->fsc", share, faces).reshape(-1, 3)])

    def ground(self, out, along):
        found = self.floor(out, along)
        return float(self.near(out, along) if np.isnan(found) else found)

    def grounds(self, points_cm):
        found = self.floor(points_cm[:, 0], points_cm[:, 2])
        return np.where(np.isnan(found), self.near(points_cm[:, 0], points_cm[:, 2]), found)

    def behind_a_post(self, points_cm):
        cells = zip((points_cm[:, 1] // POST_CELL_CM).astype(int), (points_cm[:, 2] // POST_CELL_CM).astype(int))
        return np.array([out <= self.posts.get(cell, -1e9) - 0.5 for out, cell in zip(points_cm[:, 0], cells)])

    def rests(self, corners, sunk_cm=0.6):
        points = corners[..., :3].reshape(-1, 3) * shapes.METRE
        low = points[points[:, 1] < points[:, 1].min() + 2.5]
        lift = max(self.ground(point[0], point[2]) - point[1] for point in low[:: max(1, len(low) // 24)])
        return moved(corners, [0.0, lift - sunk_cm, 0.0])

    def face(self, up, along, reach=4.0):
        near = (np.abs(self.faces[:, 1] - up) < reach) & (np.abs(self.faces[:, 2] - along) < reach)
        return float(np.quantile(self.faces[near, 0], 0.97)) if near.any() else 3.0


def chips(found, site, rng, key, middle, spread, count, style="new", long=(3.0, 11.0)):
    made = []
    for _ in range(count):
        out, along = np.clip(middle[0] + rng.normal() * spread[0], 9.0, 34.0), middle[1] + rng.normal() * spread[1]
        size = rng.uniform(*long)
        one = wood.prism(size, rng.uniform(1.2, 4.0), rng.uniform(0.4, 1.1))
        one = moved(one, [0.0, -size / 2.0, 0.0])
        one = moved(one, [out, site.ground(out, along) + 0.4, along], turned(90.0 + rng.uniform(-9.0, 9.0), rng.uniform(0.0, 180.0), rng.uniform(-10.0, 10.0)))
        made.append(one)
    if made:
        put(found, TIMBER, timber(np.concatenate(made), key, style, 1.3))


def heap(found, site, rng, middle, size_cm, high_cm, cell, color, level):
    around, rows = ((14, 5), (9, 3), (6, 2))[level]
    turns, parts = road.grid_of(np.linspace(0.0, 2.0 * math.pi, around + 1), np.linspace(0.0, 1.0, rows))
    wobble = 1.0 + 0.22 * np.sin(2.0 * turns + rng.uniform(0.0, 6.0)) + 0.13 * np.sin(5.0 * turns + rng.uniform(0.0, 6.0))
    out = middle[0] + size_cm[0] * parts * wobble * np.cos(turns)
    along = middle[1] + size_cm[1] * parts * wobble * np.sin(turns)
    ground = np.vectorize(site.ground)(out, along)
    points = np.stack([out, ground - 0.7 + (high_cm + 0.7) * (1.0 - parts) ** 0.8 * (1.0 + 0.2 * np.sin(3.0 * turns + 4.0 * parts)), along], axis=-1)
    made = ribbon_sheet(points, (0.0, 1.0, 0.0))
    edge = np.hypot((made[..., 0] * shapes.METRE - middle[0]) / size_cm[0], (made[..., 2] * shapes.METRE - middle[1]) / size_cm[1])
    toned = skin(rng, made, cell, color, 0.05, 0.35, 0.0)
    toned[..., 8:11] *= (1.0 - 0.75 * walls.eased(edge, 0.45, 1.05))[..., None]
    put(found, SHEET, toned)


def stalks(rng, count, place, long=(9.0, 26.0), drop=None, site=None):
    made = []
    for _ in range(count):
        at, ahead = place(rng)
        for _ in range(8):
            if site is None or not site.behind_a_post(np.array([[at[0] - 3.0, at[1], at[2]]]))[0]:
                break
            at, ahead = place(rng)
        size, wide = rng.uniform(*long), rng.uniform(0.25, 0.5)
        ahead = glb.unit(np.asarray(ahead, dtype=float))
        side = glb.unit(np.cross(ahead, rng.normal(size=3))) * wide
        bend = np.array([0.0, -size * (rng.uniform(0.05, 0.2) if drop is None else drop), 0.0])
        first, last = np.asarray(at) - ahead * size / 2.0, np.asarray(at) + ahead * size / 2.0 + bend
        middle = np.asarray(at, dtype=float)
        back = np.array([max(first[0], last[0]) + wide - STALKS_REACH_CM, 0.0, 0.0]).clip(0.0)
        first, middle, last = first - back, middle - back, last - back
        for near, far in ((first, middle), (middle, last)) if bend[1] else ((first, last),):
            one = np.array([[near - side, near + side, far + side], [near - side, far + side, far - side]]) / shapes.METRE
            made += [one, one[:, ::-1]]
    points = np.concatenate(made)
    normals = glb.unit(shapes.flat_normals(points) * 0.4 + np.array([0.0, 1.0, 0.0]))
    corners = np.concatenate([points, np.broadcast_to(normals[:, None], points.shape), np.zeros((*points.shape[:2], 2))], axis=-1)
    uv = things_sheet.folded(points[..., [0, 1]] * shapes.METRE * np.array([0.6, 0.3]) + rng.uniform(0.0, 40.0, 2), "straw")
    shade = np.repeat(rng.uniform(0.7, 1.7, count), len(points) // count)[:, None, None]
    return skin(rng, corners, "straw", np.array(STRAW) * shade, 0.05, 0.3, 0.0, None, uv)


def nail(rng, at_cm, long_cm=9.0):
    out, up, along = at_cm
    made = tube([[out - 3.0, up, along], [out + long_cm - 1.5, up + 0.6, along], [out + long_cm, up + 1.9, along]], 0.45, 5)
    return skin(rng, made, "metal", OLD_IRON, 0.4, 0.3, 0.1)


TOOL_STANDS = {"spade": turned(y=90.0), "pick": turned(y=90.0) @ turned(z=180.0), "sledge": turned(y=90.0) @ turned(z=180.0), "axe": turned(x=180.0), "saw": turned(x=90.0)}
TOOL_LIES = {"spade": turned(x=90.0), "sledge": turned(x=90.0), "axe": turned(x=90.0) @ turned(y=90.0), "saw": turned(z=90.0)}


def scan(kit, name, count):
    entry = kit.spec["left"]["scans"][name]
    whole = kit.once(("left", name), lambda: glb.Source(kit.sources / entry["file"]).corners(entry["part"]))
    return kit.once(("left", name, count), lambda: kit.shrink(whole, count))


def scanned(kit, rng, name, count, at_cm, turn, color, ground=None, size=1.0):
    corners = moved(scan(kit, name, count), [0.0, 0.0, 0.0])
    corners[..., :3] *= size
    corners = moved(corners, at_cm, turn)
    corners[..., 3:6] = glb.unit(corners[..., 3:6])
    return skin(rng, corners, name, color, 0.45, 0.4, 0.3, ground, things_sheet.placed(corners[..., 6:8] % 1.0, name))


def put_scan(found, kit, site, rng, name, level, at_cm, turn, color, rests=None):
    made = scanned(kit, rng, name, SCAN_TRIANGLES[name][level], at_cm, turn, color)
    if rests is not None:
        made = site.rests(made, rests)
    if level == FAR:
        shadow_of(found, rng, made)
    else:
        put(found, SHEET, made)
    return made


def stretcher(kit, site, rng, level):
    found = {}
    middle, half, long, foot = -75.0 * -1.0, 26.5, 197.0, 30.0
    lean = 5.2
    turn = turned(z=lean) @ turned(x=-1.6)
    base = np.array([foot, 0.0, middle])
    sides, rows = ((9, 7), (6, 3), (4, 1))[level]
    poles = []
    for side in (-1.0, 1.0):
        thick = [2.0, 2.35, 2.3, 2.35, 2.3, 2.3, 2.35, 1.95]
        profile = [(thick[round(row / rows * 7)] * rng.uniform(0.96, 1.04) / shapes.METRE, long * row / rows / shapes.METRE) for row in range(rows + 1)]
        poles.append(moved(shapes.lathe(profile, sides, 1.0, 60.0), [0.0, 0.0, side * half]))
    if level < FAR:
        for up in (13.5, 183.0):
            poles.append(moved(wood.prism(2.0 * half + 6.0, 3.6, 2.2), [0.0, up, -half - 3.0], turned(x=90.0)))
    poles = moved(np.concatenate(poles), [0.0, 0.0, 0.0], turn)
    ground = min(site.ground(foot, middle - half), site.ground(foot, middle + half))
    lift = ground - 0.8
    base[1] = lift
    put(found, TIMBER, timber(moved(poles, base), [*site.key, 1], "new", 1.1))
    across, up = ((13, 25), (6, 9), (3, 4))[level]
    v, u = road.grid_of(np.linspace(20.0, 178.0, up), np.linspace(-1.0, 1.0, across))
    part = (v - 20.0) / 158.0
    pull = 1.7 * np.abs(np.sin(math.pi * (v - 20.0) / 13.2)) ** 0.7 * (level == 0)
    z = u * (half - 1.0) - np.sign(u) * pull * np.abs(u) ** 6
    own = np.random.default_rng([SEED, 7])
    crease = smooth_noise(own, np.stack([u * 0.05, v / 100.0, u * 0.12], axis=-1), (9.0, 15.0, 27.0))
    belly = 8.5 * (1.0 - np.abs(u) ** 2.2) * np.sin(math.pi * np.clip(part, 0.0, 1.0) ** 1.15) ** 0.55
    folds = (0.75 * crease * (1.0 - u**4) + 0.5 * np.sin(v / 5.5 + 3.0 * np.abs(u)) * u**2) * (level < FAR)
    points = np.stack([-belly + folds + 1.2 - CASTER_BEHIND_CM * (level == FAR), v, z], axis=-1)
    made = ribbon_sheet(points, (1.0, 0.0, 0.0))
    flat = made[..., :3] * shapes.METRE
    uv = things_sheet.folded(np.stack([flat[..., 2] + 30.0, flat[..., 1]], axis=-1), "cloth")
    spots = smooth_noise(own, made[..., :3], (5.0, 9.0, 17.0, 31.0))
    lay = np.exp(-((flat[..., 2] / 15.0) ** 2)) * walls.eased(flat[..., 1] + 9.0 * spots, 48.0, 80.0) * (1.0 - walls.eased(flat[..., 1] + 9.0 * spots, 128.0, 160.0))
    hem = walls.eased(np.abs(flat[..., 2]), 20.0, 26.0)
    wet = np.exp(-(((flat[..., 2] + 7.0) / 9.0) ** 2) - ((flat[..., 1] - 96.0) / 17.0) ** 2) * walls.eased(spots, -0.9, 0.4)
    foul = 1.0 - walls.eased(flat[..., 1] + 10.0 * spots, 22.0, 62.0)
    tone = np.array(CANVAS) * ((1.0 - 0.45 * lay) * (1.0 - 0.45 * hem) * (1.0 - 0.6 * foul))[..., None]
    tone = tone * (1.0 - np.clip(wet, 0.0, 1.0)[..., None] * np.array([0.55, 0.7, 0.8]))
    canvas = skin(own, made, "cloth", tone, 0.05, 0.35, 0.0, None, uv)
    canvas[..., :8] = moved(moved(canvas[..., :8], [0.0, 0.0, 0.0], turn), base)
    put(found, SHEET, canvas)
    if level == FAR:
        return found
    loops = []
    if level == 0:
        for side in (-1.0, 1.0):
            for up in np.arange(20.0, 179.0, 13.2):
                rise = rng.uniform(-1.4, 1.4)
                angles = np.arange(5) / 5.0 * 2.0 * math.pi
                loops.append(tube(np.stack([2.75 * np.cos(angles), up + rise * np.sin(angles), side * half + 2.9 * np.sin(angles)], axis=-1), 0.42, 3, True))
        put(found, SHEET, skin(rng, moved(moved(np.concatenate(loops), [0.0, 0.0, 0.0], turn), base), "cloth", ROPE, 0.05, 0.4, 0.0))
    count = (9, 5)[level]
    line = np.linspace(-1.0, 1.0, count)
    tight = np.stack([3.0 - 2.6 * (1.0 - line**2), 137.0 + 5.0 * line, line * (half + 2.6)], axis=-1)
    straps = [strap(tight, 5.0, 0.5, (0.0, 1.0, 0.0))]
    fall = np.linspace(0.0, 1.0, count)
    loose = np.stack([3.4 + 2.2 * np.sin(math.pi * fall), 88.0 - 47.0 * fall, -half + 1.0 + 9.0 * np.sin(2.2 * fall)], axis=-1)
    straps.append(strap(loose, 5.0, 0.5, (0.0, 0.15, 1.0)))
    put(found, SHEET, skin(rng, moved(moved(np.concatenate(straps), [0.0, 0.0, 0.0], turn), base), "cloth", WEBBING, 0.1, 0.45, 0.1))
    if level == 0:
        frame = [[1.9, 137.0 + dy, 8.0 + dz] for dy, dz in ((-3.4, -2.0), (3.4, -2.0), (3.4, 2.4), (-3.4, 2.4))]
        put(found, SHEET, skin(rng, moved(moved(tube(frame, 0.4, 4, True), [0.0, 0.0, 0.0], turn), base), "metal", OLD_IRON, 0.6, 0.2, 0.1))
    return found


def timbermen(kit, site, rng, level):
    found = {}
    sides = (14, 8, 5)[level]
    for order, (long, thick, out, along, yaw, roll, cell) in enumerate(((23.0, 17.0, 20.0, 38.0, 84.0, 0.0, "sawn_bark"), (21.0, 14.5, 21.0, 55.5, 97.0, 0.0, "sawn"), (20.0, 13.0, 20.0, 46.5, 88.0, 13.5, "sawn"), (19.0, 15.0, 23.0, -58.0, 36.0, 0.0, "sawn_bark"))):
        up = site.ground(out, along) + thick / 2.0 - 0.8 + roll
        style = None if level == FAR else "bark" if cell == "sawn_bark" else "new"
        put_log(found, rng, [*site.key, 1, order], long, thick, [out, up, along], turned(y=yaw) @ turned(x=90.0), sides, 1, style, cell)
    high, along = 152.0, 6.0
    if level < FAR:
        put(found, SHEET, nail(rng, [site.face(high, along), high, along], 6.0))
    if level == 0:
        put(found, SHEET, nail(rng, [site.face(high + 3.0, -26.0), high + 3.0, -26.0], 6.0))
    out = max(site.face(high - 20.0, along, 9.0), site.face(high - 45.0, along, 6.0)) + 1.6
    put_scan(found, kit, site, rng, "saw", level, [out, high - 5.0, along - 1.5], turned(x=7.0) @ turned(x=90.0), SAW_STEEL)
    lean = 14.0
    axe = scanned(kit, rng, "axe", SCAN_TRIANGLES["axe"][level], [0.0, 0.0, 0.0], turned(z=lean) @ turned(x=6.0) @ turned(x=180.0), AXE_HELVE)
    low = axe[..., :3].reshape(-1, 3).min(axis=0) * shapes.METRE
    wall = site.face(62.0, -27.0, 8.0)
    put_scan(found, kit, site, rng, "axe", level, [wall + 0.6 - low[0], 0.0, -26.0], turned(z=lean) @ turned(x=6.0) @ turned(x=180.0), AXE_HELVE, 0.4)
    if level == 0:
        chips(found, site, rng, [*site.key, 2], (23.0, 40.0), (6.0, 26.0), 12)
        chips(found, site, rng, [*site.key, 3], (25.0, -20.0), (5.0, 26.0), 7, "new", (7.0, 24.0))
        heap(found, site, rng, (24.0, 22.0), (10.0, 17.0), 2.4, "dust", SAWDUST, level)
    return found


def bag(kit, site, rng, level):
    found = {}
    along, top = -52.0, 122.0
    peg_up = top + 27.0
    face = max(site.face(up, along, 12.0) for up in (95.0, 110.0, 122.0))
    if level < FAR:
        put(found, SHEET, nail(rng, [site.face(peg_up, along), peg_up, along], max(face + 5.0 - site.face(peg_up, along), 5.0)))
    around, rows = ((26, 15), (12, 6), (7, 4))[level]
    angles = np.arange(around) / around * 2.0 * math.pi
    rings = []
    own = np.random.default_rng([SEED, 11])
    for part in np.linspace(0.0, 1.0, rows):
        full = math.sin(math.pi * min(part * 0.86 + 0.14, 1.0)) ** 0.5
        wide = 16.5 * (0.8 + 0.24 * math.sin(math.pi * min(0.18 + part * 0.8, 1.0))) * (0.72 + 0.28 * min(part / 0.12, 1.0))
        deep = (1.5 + 5.4 * full * (1.0 - 0.72 * part)) * (0.45 + 0.55 * min(part / 0.1, 1.0))
        shape = np.sign(np.cos(angles)) * np.abs(np.cos(angles)) ** 0.75, np.sign(np.sin(angles)) * np.abs(np.sin(angles)) ** 0.75
        crease = 0.75 * np.sin(5.0 * angles + 5.0 * part) * part**0.6 + 0.55 * np.sin(9.0 * angles - 7.0 * part + 1.0)
        droop = -3.4 * (np.cos(angles) ** 2) * (1.0 - part) ** 2 + 2.6 * np.abs(np.cos(angles)) ** 3 * part**4 - 1.4 * np.sin(angles).clip(0.0) * part**4
        rings.append(np.stack([(deep + crease * (deep > 2.0) * 0.8) * shape[1], np.full(around, -37.0 * (1.0 - part)) + droop, (wide + 0.4 * crease) * shape[0]], axis=-1))
    rings = np.asarray(rings)
    points = np.concatenate([shapes.quads(low, high) for low, high in zip(rings, rings[1:])] + [shapes.fan(rings[0], rings[0].mean(axis=0))[:, ::-1], shapes.fan(rings[-1], rings[-1].mean(axis=0) - np.array([0.0, 2.0, 0.0]))]) / shapes.METRE
    body = solid(shapes.skinned(points, shapes.box_uv(points, 1.0), 55.0))
    behind = -float(body[..., 0].min()) * shapes.METRE
    place = [face + behind - 0.8, top, along]
    turn = turned(x=3.0, z=1.5)

    def hung(corners):
        return moved(corners, place, turn)

    if level == FAR:
        shadow_of(found, own, slim(hung(body)))
        shadow_of(found, rng, slim(charra(site, rng, 23.0, -40.0, level, 0.0)))
        return found
    spots = smooth_noise(own, body[..., :3], (4.0, 7.0, 13.0))
    greasy = 1.0 - 0.6 * (1.0 - walls.eased(body[..., 1] * shapes.METRE + 4.0 * spots, -37.0, -20.0))
    put(found, SHEET, skin(own, hung(body), "cloth", np.array(SACK) * greasy[..., None], 0.05, 0.5, 0.15))
    down, across = road.grid_of(np.linspace(0.0, 1.0, (7, 3)[level]), np.linspace(-1.0, 1.0, (9, 4)[level]))
    drop = 13.5 * down * (1.0 - 0.16 * across**4) + 1.6 * down * np.sin(2.4 * across + 0.7)
    reach = 1.9 + 4.7 * np.sin(np.clip(down * 1.25, 0.0, 1.0) * math.pi / 2.0) * (1.0 - 0.35 * across**2) + 0.5 * np.sin(7.0 * across) * down
    lid = ribbon_sheet(np.stack([reach, 0.8 - drop + 2.2 * np.abs(across) ** 3 * (1.0 - down), across * (15.2 + 0.7 * down)], axis=-1), (1.0, 0.0, 0.0))
    put(found, SHEET, skin(own, hung(lid), "cloth", np.array(SACK) * 1.18, 0.05, 0.4, 0.1))
    peg = np.array([0.6, peg_up - top + 0.9, 0.0])
    parts = np.linspace(0.0, 1.0, (7, 4)[level])[:, None]
    sling = [np.array([0.0, 1.0, side * 14.4]) * (1.0 - parts) + peg * parts + np.array([0.0, 1.0, 0.0]) * 1.4 * np.sin(math.pi * parts) * -1.0 for side in (-1.0, 1.0)]
    put(found, SHEET, skin(own, hung(np.concatenate([strap(line, 3.4, 0.35, (1.0, 0.0, 0.0)) for line in sling])), "cloth", WEBBING, 0.05, 0.4, 0.1))
    if level == 0:
        patch = ribbon_sheet([[[6.3, -25.0, 3.0], [6.6, -25.4, 11.0]], [[6.7, -17.0, 3.4], [6.2, -17.3, 10.6]]], (1.0, 0.0, 0.0))
        put(found, SHEET, skin(own, hung(patch), "cloth", LINING, 0.05, 0.4, 0.0))
    put(found, SHEET, charra(site, rng, 23.0, -40.0, level, 0.0))
    return found


def charra(site, rng, out, along, level, tilt):
    sides = (16, 9, 6)[level]
    dent = rng.uniform(0.0, 6.0)
    profile = [(4.4, 0.0), (4.9, 0.6), (4.8, 1.3), (4.75, 6.5), (4.8, 12.6), (4.95, 13.0), (4.4, 14.0), (2.3, 16.0), (1.9, 16.4), (1.9, 18.2), (2.2, 18.5), (2.1, 19.6)]
    if level == FAR:
        profile = [(4.4, 0.0), (4.9, 13.0), (2.0, 16.4), (2.1, 19.6)]
    shape = lambda far, up, angles: far * (1.0 - 0.13 * np.exp(-(((up * 100.0 - 7.0) / 3.0) ** 2)) * np.clip(np.cos(angles - dent), 0.0, 1.0) ** 4)
    body = shapes.lathe([(far / shapes.METRE, up / shapes.METRE) for far, up in profile], sides, 1.0, 38.0, shape)
    parts = [body]
    if level == 0:
        bow = np.linspace(0.0, math.pi, 8)
        parts.append(tube(np.stack([5.6 * np.sin(bow) * 0.5 + 2.0, 13.5 + 1.5 * np.sin(bow) - 5.0 * np.sin(bow) ** 2, 5.2 * np.cos(bow)], axis=-1), 0.22, 3))
    made = moved(np.concatenate(parts), [0.0, 0.0, 0.0], turned(y=rng.uniform(0.0, 360.0), z=tilt))
    made = site.rests(moved(made, [out, 0.0, along]), 0.5)
    return skin(rng, made, "metal", TIN, 0.8, 0.5, 0.5, site.ground(out, along))


def log_stack(kit, site, rng, level):
    found = {}
    sides, rows = ((12, 3), (8, 1), (4, 1))[level]
    near, far = 17.0, 143.0
    middle, long = (near + far) / 2.0, far - near
    ground = min(site.ground(12.0, near + 8.0), site.ground(26.0, far - 8.0), site.ground(26.0, near + 8.0))
    up = ground - 1.0
    for row in range(7):
        thick = 11.9 - 0.2 * row
        shift = 1.2 if row % 2 else -1.2
        for place in (0, 1):
            own = np.random.default_rng([SEED, 21, row, place])
            girth = thick * own.uniform(0.9, 1.07)
            slip = own.uniform(-4.0, 4.0)
            size = long + own.uniform(-13.0, 5.0)
            yaw = own.uniform(-0.9, 0.9)
            out = 10.2 + 11.7 * place + shift
            high = up + thick / 2.0
            if row == 6 and place == 1:
                yaw, slip, out = -4.6, 11.0, out - 3.0
            cell = "sawn_bark" if own.uniform() < 0.3 else "sawn"
            put_log(found, own, [*site.key, row, place], size, girth, [out, high, middle + slip], turned(y=yaw) @ turned(x=90.0) @ turned(y=own.uniform(0.0, 360.0)), sides, rows, "bark" if cell == "sawn_bark" or own.uniform() < 0.25 else "new", cell, 1.0)
        up += thick * 0.885
    for order, along in enumerate((38.0, 121.0)):
        tall = (96.0, 88.0)[order]
        stake = wood.log(rng, tall + 4.0, 5.2, (8, 5, 4)[level], (3, 1, 1)[level])
        stake = moved(stake, [31.2, site.ground(31.2, along) - 9.0, along], turned(z=(0.5, 0.2)[order], x=(1.5, -2.5)[order]))
        put(found, TIMBER, timber(stake, [*site.key, 40, order], "bark", 1.1))
    if level == 0:
        chips(found, site, rng, [*site.key, 50], (29.0, 80.0), (4.0, 34.0), 12)
        peels(found, site, rng, [*site.key, 51], ((30.6, 60.0, 34.0), (31.0, 104.0, 26.0)))
    return found


def peels(found, site, rng, key, places):
    made = []
    for out, along, long in places:
        yaw = rng.uniform(-4.0, 4.0)
        turns = np.linspace(-1.0, 1.0, 5)
        far, across = road.grid_of(np.linspace(-0.5, 0.5, 6), turns)
        curl = rng.uniform(1.6, 2.4)
        wide = 2.6 * (1.0 - 0.5 * np.abs(far * 2.0) ** 3)
        points = np.stack([wide * np.sin(across * curl) / math.sin(1.4), 1.0 + wide * (1.0 - np.cos(across * curl)) * 0.7 + 0.8 * np.sin(5.0 * far), far * long], axis=-1)
        one = ribbon_sheet(points, (0.0, 1.0, 0.0))
        one = moved(one, [out, site.ground(out, along) - 0.4, along], turned(y=yaw))
        made += [one, flipped(one)]
    put(found, TIMBER, timber(np.concatenate(made), key, "bark", 1.2, (0.0, 0.0, 1.0)))


def saw_place(kit, site, rng, level):
    found = {}
    sides, rows = ((14, 5), (8, 1), (5, 1))[level]
    out, high, thick = 18.5, 0.0, 16.5
    blocks = []
    for order, along in enumerate((44.0, 118.0)):
        tall = (21.0, 19.5)[order]
        ground = site.ground(out, along)
        one = wood.board(np.random.default_rng([SEED, 31, order]), 27.0, tall + 3.0, 15.0, (3, 1, 1)[level])
        one = moved(one, [out - 13.0, ground + tall / 2.0 - 1.5, along], turned(y=(4.0, -7.0)[order]) @ turned(z=-90.0))
        blocks.append(one)
        high = max(high, ground + tall)
    if level == FAR:
        shadow_of(found, rng, slim(np.concatenate(blocks), 0.92))
    else:
        put(found, TIMBER, timber(np.concatenate(blocks), [*site.key, 1], "sawn", 1.0))
    up = high + thick / 2.0 - 0.6
    cut = 88.0
    for order, (near, far) in enumerate(((20.0, cut - 0.6), (cut + 0.6, 144.0))):
        own = np.random.default_rng([SEED, 33])
        sag = (-1.1, 1.1)[order]
        put_log(found, own, [*site.key, 2, order], far - near, thick, [out, up, (near + far) / 2.0], turned(x=sag) @ turned(x=90.0), sides, rows, None if level == FAR else "bark", "sawn_bark")
    top = up + thick / 2.0
    foot = out + 1.0
    face = site.face(top + 12.0, cut - 14.0, 10.0)
    lean = math.degrees(math.asin(float(np.clip((foot - face - 0.8) / SAW_HIGH_CM, 0.17, 0.77))))
    turn = turned(z=lean) @ turned(x=SAW_LEVEL)
    lying = scanned(kit, rng, "saw", SCAN_TRIANGLES["saw"][level], [0.0, 0.0, 0.0], turn, SAW_STEEL)[..., :3].reshape(-1, 3) * shapes.METRE
    lowest = lying[lying[:, 1].argmin()]
    put_scan(found, kit, site, rng, "saw", level, [foot - lowest[0], top - 0.5 - lowest[1], cut - 41.0], turn, SAW_STEEL)
    put_log(found, rng, [*site.key, 7], 17.0, 15.5, [24.3, site.ground(24.3, 136.0) + 6.9, 136.0], turned(y=17.0) @ turned(x=90.0), sides, 1, None if level == FAR else "bark", "sawn_bark")
    if level == FAR:
        return found
    heap(found, site, rng, (22.0, cut), (11.5, 15.0), 4.5, "dust", SAWDUST, level)
    if level == 0:
        chips(found, site, rng, [*site.key, 5], (25.0, 84.0), (5.0, 26.0), 12)
        peels(found, site, rng, [*site.key, 6], ((30.0, 48.0, 30.0), (29.0, 112.0, 38.0), (30.8, 70.0, 22.0)))
    return found


def collar(rng, level):
    around, sides = ((24, 8), (14, 5), (9, 4))[level]
    slim = 0.8 if level == FAR else 1.0
    turns = np.arange(around) / around * 2.0 * math.pi
    down = 0.5 - 0.5 * np.cos(turns)
    z = np.sin(turns) * (13.6 + 4.0 * down)
    y = 24.0 * np.cos(turns)
    path = np.stack([np.zeros_like(z), y, z], axis=-1)

    def ring(part):
        low = 0.5 - 0.5 * math.cos(2.0 * math.pi * part)
        stuffed = 1.0 + 0.05 * math.sin(2.0 * math.pi * part * 5.0) + 0.03 * math.sin(2.0 * math.pi * part * 11.0 + 1.0)
        return round_ring((4.4 + 2.6 * low) * stuffed * slim, (3.1 + 3.0 * low) * stuffed * slim, sides)

    body = swept(path, ring, 60.0, True)
    parts = {"body": body}
    if level < FAR:
        inner = path * np.array([1.0, 0.86, 0.79]) + np.array([4.2, 0.0, 0.0])
        parts["roll"] = swept(inner, lambda part: round_ring(1.75, 1.75, (5, 3)[level]), 60.0, True)
    return parts


def hames(level):
    made, irons = [], []
    for side in (-1.0, 1.0):
        turns = np.radians(np.linspace(7.0, 163.0, (11, 6, 4)[level]))
        down = 0.5 - 0.5 * np.cos(turns)
        reach = 1.0 + (3.4 + 3.0 * down) / 22.0
        path = np.stack([3.0 + 1.6 * down, 24.0 * np.cos(turns) * reach, side * np.sin(turns) * (13.6 + 4.0 * down) * reach * 1.04 + side * 1.0], axis=-1)
        horn = np.array([[2.6, path[0, 1] + 9.0, side * 6.2], [2.8, path[0, 1] + 4.0, side * 3.9]])
        made.append(strap(np.concatenate([horn, path]), 3.4, 1.9, (1.0, 0.0, 0.0)))
        if level == 0:
            irons.append(moved(shapes.lathe([(0.3 / 100, 0.0), (1.5 / 100, 0.8 / 100), (1.6 / 100, 1.8 / 100), (0.7 / 100, 3.0 / 100)], 8, 1.0), [2.6, path[0, 1] + 8.6, side * 6.3]))
            hook = path[6] + np.array([1.6, 0.0, side * 0.8])
            bow = np.arange(8) / 8.0 * 2.0 * math.pi
            irons.append(tube(hook + np.stack([1.0 + 0.6 * np.cos(bow), -2.6 + 2.9 * np.cos(bow), 2.4 * np.sin(bow)], axis=-1), 0.45, 4, True))
    return np.concatenate(made), np.concatenate(irons) if irons else None


def bridle(level):
    lengths = (7, 4)[level]
    leathers, cups, irons = [], [], []
    part = np.linspace(0.0, 1.0, lengths)
    for side in (-1.0, 1.0):
        cheek = np.stack([1.2 + 1.8 * part, -1.5 - 41.0 * part, side * (1.4 + 7.4 * np.sin(math.pi / 2.0 * np.clip(part * 2.2, 0.0, 1.0)) - 2.2 * part**2)], axis=-1)
        leathers.append(strap(cheek, 2.3, 0.45, (0.25, 0.0, 1.0)))
        rows, columns = road.grid_of(np.linspace(-1.0, 1.0, (5, 3)[level]), np.linspace(-1.0, 1.0, (5, 3)[level]))
        wide, tall = columns * (1.0 - 0.18 * rows**2), rows * (1.0 - 0.18 * columns**2)
        cup = np.stack([4.4 + 1.7 * (1.0 - 0.5 * (columns**2 + rows**2)), -21.0 + 6.4 * tall, side * 9.4 + 5.4 * wide], axis=-1)
        one = ribbon_sheet(cup, (1.0, 0.0, 0.0))
        cups += [one, moved(flipped(one), [-0.35, 0.0, 0.0])]
        if level == 0:
            bow = np.arange(8) / 8.0 * 2.0 * math.pi
            irons.append(tube(np.stack([np.full(8, 3.4), -45.0 + 2.6 * np.cos(bow), side * 6.6 + 2.6 * np.sin(bow)], axis=-1), 0.4, 4, True))
    line = np.linspace(-1.0, 1.0, lengths)
    leathers.append(strap(np.stack([3.2 + 1.2 * (1.0 - line**2), -11.5 - 1.2 * (1.0 - line**2), 8.6 * line], axis=-1), 2.4, 0.45, (0.0, 1.0, 0.0)))
    leathers.append(strap(np.stack([3.6 + 2.0 * (1.0 - line**2), -36.0 - 2.6 * (1.0 - line**2), 7.0 * line], axis=-1), 2.8, 0.45, (0.0, 1.0, 0.0)))
    fall = np.linspace(0.0, 1.0, lengths + 2)
    leathers.append(strap(np.stack([3.6 + 0.8 * np.sin(5.0 * fall), -45.0 - 21.0 * np.sin(math.pi * fall), -6.6 + 13.2 * fall], axis=-1), 1.9, 0.4, (1.0, 0.0, 0.3)))
    return np.concatenate(leathers), np.concatenate(cups), np.concatenate(irons) if irons else None


def manger(kit, site, rng, level):
    found = {}
    near, far = 17.0, 83.0
    middle, long = (near + far) / 2.0, far - near
    rows = (5, 1, 1)[level]
    floor = site.ground(28.0, middle)
    low, top = floor + 41.0, floor + 66.0
    boards = []

    def plank(size, wide, thick, at_cm, turn, count=rows):
        one = moved(wood.board(rng, size, wide, thick, count), [0.0, -size / 2.0, 0.0])
        boards.append(moved(one, at_cm, turn))
        return boards[-1]

    along = turned(x=90.0)
    front = plank(long + 2.0, 2.7, 12.6, [31.4, top - 6.0, middle], turned(z=-7.0) @ along, (9, 1, 1)[level])
    if level == 0:
        edge = front[..., 1] > (top - 3.0) / shapes.METRE
        spot = front[..., 2] * shapes.METRE
        gnawed = 1.5 * (0.5 + 0.5 * np.sin(spot / 3.1) * np.sin(spot / 7.3 + 1.0)) + 1.6 * np.exp(-(((spot - middle - 9.0) / 9.0) ** 2))
        front[..., 1] = np.where(edge, front[..., 1] - gnawed / shapes.METRE, front[..., 1])
        front[..., 3:6] = shapes.flat_normals(front[..., :3])[:, None, :]
    plank(long, 2.6, 11.6, [30.2, top - 18.4, middle], turned(z=-6.0) @ along)
    if level < FAR:
        plank(long, 2.6, 24.0, [8.6, top - 9.0, middle], along)
        plank(long - 3.0, 21.0, 2.6, [19.0, low + 1.0, middle], along)
        for side, place in ((-1.0, near + 1.5), (1.0, far - 1.5)):
            plank(25.0, 23.0, 2.5, [19.0, (low + top) / 2.0 - 0.5, place], turned(), 1)
    for place in (near + 5.0, far - 5.0):
        tall = top - 7.0 - site.ground(27.5, place) + 3.0
        plank(tall, 6.2, 7.0, [27.0, site.ground(27.5, place) - 3.0 + tall / 2.0, place], turned(x=rng.uniform(-1.5, 1.5)), (3, 1, 1)[level])
    toned = timber(np.concatenate(boards), [*site.key, 1], "old", 1.15)
    rubbed = walls.eased(toned[..., 1] * shapes.METRE, top - 5.0, top - 0.5)
    toned[..., 11] = np.clip(toned[..., 11] * (1.0 + 0.9 * rubbed), 0.03, 1.0)
    toned[..., 10] *= 1.0 - 0.75 * rubbed
    put(found, TIMBER, toned)
    if level < FAR:
        x, z = road.grid_of(np.linspace(9.5, 30.6, (5, 3)[level]), np.linspace(near + 3.0, far - 3.0, (11, 5)[level]))
        lumps = smooth_noise(rng, np.stack([x, z, x], axis=-1) / shapes.METRE, (9.0, 16.0, 28.0))
        high = top - 7.0 + 5.0 * np.sin(math.pi * (z - near) / long) + 1.6 * lumps - 3.0 * np.abs((x - 20.0) / 11.0) ** 2
        hay = ribbon_sheet(np.stack([x, high, z], axis=-1), (0.0, 1.0, 0.0))
        put(found, SHEET, skin(rng, hay, "straw", STRAW, 0.05, 0.4, 0.0, None, things_sheet.folded(hay[..., [2, 0]] * shapes.METRE, "straw")))

        def over(own):
            z = own.uniform(near + 5.0, far - 5.0)
            if own.uniform() < 0.5:
                return [own.uniform(29.0, 33.0), top - 1.0 + own.uniform(-2.5, 2.0), z], [1.0, own.uniform(-1.6, -0.2), own.uniform(-1.4, 1.4)]
            return [own.uniform(13.0, 29.0), top - 1.0 + own.uniform(-3.0, 3.0), z], [own.uniform(-1.0, 1.0), own.uniform(-0.3, 0.5), own.uniform(-1.0, 1.0)]

        def under(own):
            out, z = own.uniform(12.0, 35.0), middle + own.normal() * 24.0
            return [out, site.ground(out, z) + own.uniform(0.3, 1.0), z], [own.uniform(-1.0, 1.0), 0.0, own.uniform(-1.0, 1.0)]

        put(found, SHEET, stalks(rng, (36, 14)[level], over, (9.0, 21.0)))
        if level == 0:
            put(found, SHEET, stalks(rng, 20, under, (7.0, 20.0), 0.0, site))
    hang(found, site, rng, level)
    return found


def hang(found, site, rng, level):
    along, up = 41.0, 142.0
    face = max(site.face(value, along, 14.0) for value in (122.0, 140.0, 158.0))
    turn = turned(x=-5.0, z=5.0)
    place = [face + 7.6, up, along]
    parts = collar(rng, level)
    own = np.random.default_rng([SEED, 41])
    body = parts["body"]
    inward = -(body[..., 3:6] * glb.unit(body[..., :3] * np.array([0.0, 1.0, 1.0]))).sum(axis=-1)
    lining = walls.eased(inward - 0.6 * body[..., 3], 0.3, 0.8)
    spots = smooth_noise(own, body[..., :3], (4.0, 7.0, 13.0))
    tone = np.array(LEATHER) * (1.0 - 0.35 * walls.eased(spots, -0.5, 1.0))[..., None]
    tone = tone + (np.array(DARK_LEATHER) * 0.7 - tone) * lining[..., None]
    path = np.stack([body[..., 1] * 60.0, np.arctan2(body[..., 2], body[..., 1]) * 20.0], axis=-1)
    put(found, SHEET, skin(own, moved(body, place, turn), "leather", tone, 0.75, 0.3, 0.45, None, things_sheet.folded(path + 100.0, "leather")))
    if "roll" in parts:
        put(found, SHEET, skin(own, moved(parts["roll"], place, turn), "leather", np.array(LEATHER) * 1.1, 0.7, 0.3, 0.3))
    arms, irons = hames(level)
    put(found, TIMBER, timber(moved(arms, place, turn), [*site.key, 5], "tarred", 1.5))
    if level == FAR:
        return
    if irons is not None:
        put(found, SHEET, skin(own, moved(irons, place, turn), "metal", (0.42, 0.34, 0.24), 0.7, 0.35, 0.2))
        thong = strap([[5.2, 24.5, -4.4], [6.0, 25.6, 0.0], [5.2, 24.3, 4.6], [5.8, 19.0, 6.4], [5.4, 14.5, 5.6]], 1.9, 0.4, (0.0, 1.0, 0.2))
        put(found, SHEET, skin(own, moved(thong, place, turn), "leather", DARK_LEATHER, 0.5, 0.3, 0.2))
    peg = up + 24.0 - 4.4
    stake = moved(wood.log(own, place[0] + 9.0, 3.0, (7, 4)[level]), [-1.0, peg, along - 1.0], turned(z=-84.0))
    put(found, TIMBER, timber(stake, [*site.key, 6], "old", 1.2))
    side, high = 73.0, 153.0
    face = max(site.face(value, side, 7.0) for value in (110.0, 128.0, 145.0))
    put(found, SHEET, nail(own, [site.face(high, side), high, side], face + 5.0 - site.face(high, side)))
    leathers, cups, rings = bridle(level)
    turn = turned(x=4.0, z=1.5)
    place = [face + 0.8, high + 0.8, side]
    put(found, SHEET, skin(own, moved(leathers, place, turn), "leather", DARK_LEATHER, 0.6, 0.3, 0.2))
    put(found, SHEET, skin(own, moved(cups, place, turn), "leather", np.array(LEATHER) * 0.75, 0.6, 0.4, 0.2))
    if rings is not None:
        put(found, SHEET, skin(own, moved(rings, place, turn), "metal", np.array(TIN) * 0.55, 0.7, 0.3, 0.1))


def watering(kit, site, rng, level):
    found = {}
    along, size, out = -62.0, 0.78, 20.5
    turn = turned(y=205.0)
    if level == FAR:
        tall = 27.0 * size
        pail = moved(shapes.lathe([(9.0 / shapes.METRE, 0.0), (10.5 / shapes.METRE, tall / shapes.METRE)], 7, 1.0, 60.0), [out, 0.0, along])
        shadow_of(found, rng, slim(site.rests(pail, 0.6), 0.9))
        return found
    pail = kit.scan("bucket", level).copy()
    pail[..., :3] *= size
    pail = site.rests(moved(pail, [out, 0.0, along], turn), 0.9)
    foot = float(pail[..., 1].min()) * shapes.METRE
    put(found, BUCKET, skin(rng, pail, "bucket", (0.25, 0.27, 0.3), 0.6, 0.5, 0.45, foot))
    high = float(pail[..., 1].max()) * shapes.METRE
    turns = np.arange(14) / 14.0 * 2.0 * math.pi
    disc = np.stack([out + 9.6 * np.cos(turns), np.full(14, foot + 0.62 * (high - foot)), along + 9.6 * np.sin(turns)], axis=-1) / shapes.METRE
    face = road.facing(np.concatenate([shapes.fan(disc, disc.mean(axis=0)), np.broadcast_to([0.0, 1.0, 0.0], (14, 3, 3)), np.zeros((14, 3, 2))], axis=-1), (0.0, 1.0, 0.0))
    if level == 0:
        put(found, SHEET, skin(rng, face, "metal", (0.035, 0.035, 0.032), 0.9, 0.0, 0.0, None, things_sheet.placed(np.full((*face.shape[:2], 2), 0.5), "metal")))
    put(found, SHEET, scoop(site, rng, level, out + 0.5, along + 36.0))

    def wet(own):
        far, z = own.uniform(10.0, 35.0), along - 24.0 + own.normal() * 30.0
        return [far, site.ground(far, z) + own.uniform(0.2, 0.9), z], [own.uniform(-1.0, 1.0), 0.0, own.uniform(-1.0, 1.0)]

    if level == 0:
        put(found, SHEET, stalks(rng, 34, wet, (7.0, 22.0), 0.0, site))
    return found


def scoop(site, rng, level, out, along):
    sides = (14, 8)[level]
    cup = shapes.lathe([(far / 100.0, up / 100.0) for far, up in ((4.2, 0.0), (4.9, 0.5), (5.6, 7.0), (5.9, 7.2), (5.5, 6.9), (4.6, 1.2), (0.4, 0.9))], sides, 1.0, 40.0)
    handle = strap([[5.4, 6.2, 0.0], [11.0, 8.6, 0.4], [20.0, 9.6, 0.8], [25.5, 8.4, 1.0], [27.0, 6.4, 1.0]], 2.0, 0.35, (0.0, 0.0, 1.0))
    made = moved(np.concatenate([cup, handle]), [0.0, 0.0, 0.0], turned(y=-62.0) @ turned(z=-15.7))
    made = site.rests(moved(made, [out, 0.0, along]), 0.5)
    return skin(rng, made, "metal", np.array(TIN) * 0.7, 0.7, 0.5, 0.4, site.ground(out, along))


def driver(kit, site, rng, level):
    found = {}
    along, high = 50.0, 150.0
    face = max(site.face(value, along, 12.0) for value in (100.0, 120.0, 140.0))
    turns = np.linspace(-math.pi, math.pi, 30)
    open_part = 0.5 - 0.5 * np.cos(turns + math.pi)
    lines = [np.stack([np.full(30, face + 2.2), high - 1.0 - 36.0 * open_part, along + 5.2 * np.sin(turns) * open_part**0.35], axis=-1)]
    hangs = np.linspace(0.0, 1.0, 8)
    lines.append(np.stack([np.full(8, face + 3.8), high - 1.0 - 24.0 * hangs, along + 1.6 + 2.4 * hangs], axis=-1))
    if level == FAR:
        shadow_of(found, rng, np.concatenate([tube(line[::4], 0.9, 3) for line in lines]))
        return found
    put(found, SHEET, nail(rng, [site.face(high, along), high, along], face + 5.5 - site.face(high, along)))
    if level == 0:
        links = np.concatenate([shapes.chain(line / shapes.METRE, 0.047, 0.027, 0.0052, 4, 3) for line in lines])
    else:
        links = np.concatenate([tube(line[::3], 1.0, 3) for line in lines])
    put(found, SHEET, skin(rng, links, "metal", CHAIN_IRON, 0.5, 0.35, 0.1))
    bent = horseshoe(level)
    wall = site.face(128.0, along + 23.0, 7.0)
    put(found, SHEET, nail(rng, [wall, 134.5, along + 23.0], 4.0))
    put(found, SHEET, skin(rng, moved(bent, [wall + 1.0, 127.4, along + 23.0], turned(x=-8.0)), "metal", OLD_IRON, 0.6, 0.3, 0.1))
    out, z = 25.0, along + 12.0
    shoe = site.rests(moved(bent, [out, 0.0, z], turned(y=38.0, z=84.0)), 0.3)
    put(found, SHEET, skin(rng, shoe, "metal", np.array(OLD_IRON) * 1.2, 0.6, 0.3, 0.3, site.ground(out, z)))

    def thin(own):
        out, z = own.uniform(12.0, 35.0), along + 14.0 + own.normal() * 26.0
        return [out, site.ground(out, z) + 0.4, z], [own.uniform(-1.0, 1.0), 0.0, own.uniform(-1.0, 1.0)]

    if level == 0:
        put(found, SHEET, stalks(rng, 14, thin, (6.0, 18.0), 0.0, site))
        out, z = 20.0, along - 20.0
        road.bottle(rng, found, [out, site.ground(out, z) + 3.3, z], 24.0, 1)
    return found


def horseshoe(level):
    turns = np.radians(np.linspace(-148.0, 148.0, (13, 8)[level]))
    path = np.stack([np.zeros_like(turns), 6.6 * np.cos(turns), 5.6 * np.sin(turns) * (1.0 - 0.12 * (np.abs(turns) > 2.0))], axis=-1)
    return strap(path, 1.1, 2.3, (1.0, 0.0, 0.0))


def fits_the_wall(site, posed, out):
    points = posed[..., :3].reshape(-1, 3) * shapes.METRE
    high = points[points[:, 1] > points[:, 1].min() + 0.9 * np.ptp(points[:, 1])]
    low = points[points[:, 1] < points[:, 1].min() + 0.15 * np.ptp(points[:, 1])]
    shift = out - low[:, 0].max()
    middle = high.mean(axis=0)
    return shift, high[:, 0].min() + shift - site.face(middle[1], middle[2], max(4.0, np.ptp(high[:, 2]) / 2.0))


def against_the_wall(site, corners, along, out, tilt):
    best = None
    for lean in np.arange(4.0, 34.0, 1.0):
        posed = moved(corners, [0.0, 0.0, along], turned(z=lean) @ turned(x=tilt))
        posed = moved(posed, [0.0, site.ground(out - 4.0, along) - posed[..., 1].min() * shapes.METRE, 0.0])
        shift, gap = fits_the_wall(site, posed, out)
        if best is None or abs(gap - 0.4) < best[0]:
            best = (abs(gap - 0.4), moved(posed, [shift, 0.0, 0.0]))
    return site.rests(best[1], 0.6)


def on_the_floor(site, corners, along, out, yaw):
    posed = moved(corners, [0.0, 0.0, 0.0], turned(y=yaw))
    points = posed[..., :3].reshape(-1, 3) * shapes.METRE
    middle = (points[:, 2].min() + points[:, 2].max()) / 2.0
    return site.rests(moved(posed, [out - points[:, 0].max(), 0.0, along - middle]), 0.9)


def stick(corners):
    points = corners[..., :3].reshape(-1, 3)
    middle = points.mean(axis=0)
    ahead = np.linalg.svd(points - middle, full_matrices=False)[2][0]
    far = (points - middle) @ ahead
    return tube(np.stack([middle + ahead * far.min(), middle + ahead * far.max()]) * shapes.METRE, 2.4, 3)


def used_tool(kit, site, rng, level, told, found, key):
    name = told["tool"]
    lies = "yaw" in told
    near = min(level, 1)
    if name in SCAN_TRIANGLES:
        whole = scan(kit, name, SCAN_TRIANGLES[name][near])
    else:
        whole = kit.scan(name, near)
    whole = moved(whole[..., :8], [0.0, 0.0, 0.0], (TOOL_LIES if lies else TOOL_STANDS)[name])
    out = told.get("out", 33.0)
    whole = on_the_floor(site, whole, told["along"], out, told["yaw"]) if lies else against_the_wall(site, whole, told["along"], out, told.get("tilt", 0.0))
    whole[..., 3:6] = glb.unit(whole[..., 3:6])
    if level == FAR:
        shadow_of(found, rng, stick(whole))
    elif name in SCAN_TRIANGLES:
        color = SAW_STEEL if name == "saw" else AXE_HELVE
        put(found, SHEET, skin(rng, whole, name, color, 0.4, 0.5, 0.4, site.ground(out - 4.0, told["along"]), things_sheet.placed(whole[..., 6:8] % 1.0, name)))
    else:
        put(found, road.SCAN + name, skin(rng, whole, name, USED_SHADE, 0.45, 0.5, 0.4, site.ground(out - 4.0, told["along"])))


def drum(site, out, along, wide_cm, high_cm):
    made = shapes.lathe([(wide_cm / shapes.METRE, 0.0), (wide_cm / shapes.METRE, high_cm / shapes.METRE)], 5, 1.0, 60.0)
    return site.rests(moved(made, [out, 0.0, along]), 0.6)


def used_vessel(kit, site, rng, level, told, found, key):
    name = told["vessel"]
    size, wide, high = VESSELS[name]
    along, out = told["along"], told.get("out", 33.5 - wide * size)
    if level == FAR:
        shadow_of(found, rng, drum(site, out, along, wide * size * 0.86, (wide * 1.7 if told.get("tipped") else high) * size))
        return
    if level >= len(VESSEL_TRIANGLES[name]):
        plain = shapes.lathe([(far / shapes.METRE, up / shapes.METRE) for far, up in LANTERN_CM], 7, 1.0, 40.0)
        put(found, SHEET, skin(rng, site.rests(moved(plain, [out, 0.0, along]), 0.9), "metal", OLD_IRON, 0.5, 0.4, 0.4))
        return
    whole = kit.once(("vessel", name, level), lambda: kit.shrink(kit.scan(name, 0)[..., :8], VESSEL_TRIANGLES[name][level])).copy()
    whole[..., :3] *= size
    turn = turned(y=told.get("yaw", 40.0)) @ (turned(x=90.0) if told.get("tipped") else np.eye(3))
    whole = moved(whole, [0.0, 0.0, 0.0], turn)
    points = whole[..., :3].reshape(-1, 3) * shapes.METRE
    middle = (points.min(axis=0) + points.max(axis=0)) / 2.0
    whole = site.rests(moved(whole, [out - middle[0], 0.0, along - middle[2]]), 0.9)
    whole[..., 3:6] = glb.unit(whole[..., 3:6])
    put(found, road.SCAN + name, skin(rng, whole, name, USED_SHADE, 0.45, 0.5, 0.5, float(whole[..., 1].min()) * shapes.METRE))


def used_tin(kit, site, rng, level, told, found, key):
    along, out = told["along"], told.get("out", 25.0 if told["tin"] == "flask" else 21.0)
    if level == FAR:
        return
    made = charra(site, rng, out, along, level, 0.0) if told["tin"] == "flask" else scoop(site, rng, level, out, along)
    made[..., 8:11] *= USED_TIN
    put(found, SHEET, made)


def used_bottle(kit, site, rng, level, told, found, key):
    if level == FAR:
        return
    along, out = told["along"], told.get("out", 22.0)
    road.bottle(rng, found, [out, site.ground(out, along) + 3.1, along], told.get("yaw", 20.0), level)


def used_coil(kit, site, rng, level, told, found, key):
    along, out = told["along"], told.get("out", 18.5)
    if level == FAR:
        shadow_of(found, rng, drum(site, out, along, 12.0, 4.0))
        return
    turns, count, sides = ((3.4, 58, 5), (3.4, 26, 3))[level]
    part = np.linspace(0.0, 1.0, count)
    angles = part * turns * 2.0 * math.pi + rng.uniform(0.0, 6.0)
    wide = 12.4 - 1.5 * part + 0.9 * np.sin(angles * 0.63)
    path = np.stack([out + wide * np.cos(angles), 1.0 + 4.6 * part + 0.5 * np.sin(angles * 1.7), along + wide * 1.12 * np.sin(angles)], axis=-1)
    path[:, 1] += [site.ground(point[0], point[2]) for point in path]
    put(found, SHEET, skin(rng, tube(path, 1.25, sides, False, (0.0, 1.0, 0.0)), "cloth", ROPE, 0.05, 0.55, 0.25))


def used_sack(kit, site, rng, level, told, found, key):
    along, out = told["along"], told.get("out", 20.0)
    wide, long, high = told.get("size", (12.0, 20.0, 8.0))
    around, rows = ((26, 8), (12, 5), (6, 2))[level]
    turns, parts = road.grid_of(np.linspace(0.0, 2.0 * math.pi, around + 1), np.linspace(0.0, 1.0, rows))
    start = rng.uniform(0.0, 6.0, 3)
    wobble = 1.0 + 0.1 * np.sin(2.0 * turns + start[0]) + 0.07 * np.sin(5.0 * turns + start[1])
    square = (np.abs(np.cos(turns)) ** 3.2 + np.abs(np.sin(turns)) ** 3.2) ** (-1.0 / 3.2)
    x = out + wide * parts * wobble * square * np.cos(turns) * 0.9
    z = along + long * parts * wobble * square * np.sin(turns) * 0.9
    folds = np.sin(7.0 * turns + 3.0 * parts + start[2]) * parts + 0.8 * np.sin(z / 2.9 + 0.3 * x + start[0]) * (1.0 - parts)
    up = high * (0.62 + 0.3 * folds * (level == 0)) * np.clip(1.0 - parts**5.0, 0.0, 1.0) ** 0.5 - 0.5 * parts
    ground = np.vectorize(site.ground)(x, z)
    made = ribbon_sheet(np.stack([x, ground + up, z], axis=-1), (0.0, 1.0, 0.0))
    if level == FAR:
        shadow_of(found, rng, slim(made))
        return
    put(found, SHEET, skin(rng, made, "cloth", np.array(SACK) * told.get("shade", 1.1), 0.05, 0.6, 0.45, site.ground(out, along)))


def used_heap(kit, site, rng, level, told, found, key):
    if level < FAR:
        heap(found, site, rng, (told.get("out", 23.0), told["along"]), told.get("size", (10.0, 15.0)), told.get("high", 2.6), "dust", HEAPS[told["heap"]], level)


def clear_of_posts(site, rng, place):
    for _ in range(12):
        made = place(rng)
        if site.behind_a_post(made[..., :3].reshape(-1, 3) * shapes.METRE).mean() < 0.1:
            break
    return made


def used_wedges(kit, site, rng, level, told, found, key):
    if level == FAR:
        return
    made = []
    for order in range(told["wedges"]):
        long, wide, thick = rng.uniform(13.0, 19.0), rng.uniform(4.5, 6.5), rng.uniform(3.2, 4.6)
        one = moved(wood.prism(long, wide, thick), [0.0, -long / 2.0, 0.0])
        one[..., 2] *= 0.56 - 0.44 * one[..., 1] / (long / 2.0 / shapes.METRE)
        one[..., 3:6] = shapes.flat_normals(one[..., :3])[:, None, :]
        middle = told["along"] + (order - (told["wedges"] - 1) / 2.0) * 9.0

        def place(own, one=one, middle=middle):
            turn = turned(y=own.uniform(0.0, 180.0)) @ turned(x=90.0)
            return site.rests(moved(one, [own.uniform(13.0, 25.0), 0.0, middle + own.uniform(-4.0, 4.0)], turn), 0.5)

        made.append(clear_of_posts(site, rng, place))
    put(found, TIMBER, timber(np.concatenate(made), key, "old", 1.25))


def used_box(kit, site, rng, level, told, found, key):
    along, out, long, wide, high = told["along"], told.get("out", 20.0), 40.0, 23.0, 21.0
    if level == FAR:
        one = moved(wood.prism(long * 0.86, wide * 0.86, high * 0.86), [0.0, high * 0.43, -long * 0.43], turned(x=90.0))
        shadow_of(found, rng, site.rests(moved(one, [out, 0.0, along]), 0.6))
        return
    boards = []
    rows = (0, 1) if level == 0 else (0,)
    tall = high / len(rows)
    for row in rows:
        up = tall * (row + 0.5)
        for side in (-1.0, 1.0):
            size = long + rng.uniform(-1.0, 1.0)
            boards.append(moved(wood.prism(size, 1.8, tall - 0.8), [side * (wide / 2.0 - 0.9), up, -size / 2.0], turned(x=90.0)))
            boards.append(moved(wood.prism(wide - 3.4, 1.8, tall - 0.8), [-(wide - 3.4) / 2.0, up, side * (long / 2.0 - 2.4)], turned(y=90.0) @ turned(x=90.0)))
    lid = high - 1.0 if told.get("upturned") else 1.0
    for side in (-1.0, 1.0) if level == 0 else (0.0,):
        broad = (wide - 4.4) / (2.0 if level == 0 else 1.0)
        boards.append(moved(wood.prism(long - 3.8, broad, 1.6), [side * (wide - 3.2) / 4.0, lid, -(long - 3.8) / 2.0], turned(x=90.0)))
    made = site.rests(moved(np.concatenate(boards), [out, 0.0, along], turned(y=told.get("yaw", 4.0))), 0.9)
    put(found, TIMBER, timber(made, key, "old", 1.05))


def used_log(kit, site, rng, level, told, found, key):
    long, thick, along, out = told["log"], told.get("thick", 11.0), told["along"], told.get("out", 19.0)
    sides = (16, 7, 4)[level]
    up = max(site.ground(out, along + part * long) for part in (-0.45, 0.0, 0.45)) + thick / 2.0 - 1.2 + told.get("up", 0.0)
    put_log(found, rng, key, long, thick, [out, up, along], turned(y=told.get("yaw", 2.0)) @ turned(x=90.0), sides, 1, None if level == FAR else told.get("style", "bark"), "sawn_bark", 0.9)


def used_pole(kit, site, rng, level, told, found, key):
    made = moved(wood.log(rng, told["pole"], told.get("thick", 7.0), (8, 5, 3)[level]), [0.0, 0.0, 0.0])
    made = against_the_wall(site, made[..., :8], told["along"], told.get("out", 31.0), told.get("tilt", 0.0))
    if level == FAR:
        shadow_of(found, rng, stick(made))
    else:
        put(found, TIMBER, timber(made, key, told.get("style", "bark"), 1.0))


def used_waling(kit, site, rng, level, told, found, key):
    if level == FAR:
        return
    long, thick, high = told["waling"], told.get("thick", 16.0), told["high"]
    sides = (14, 7)[level]
    out = max(site.face(up, along, 12.0) for up in (24.0, 70.0, high) for along in np.linspace(-long / 2.0, long / 2.0, 7)) + thick / 2.0
    made = [wood.lying(wood.log(rng, long, thick, sides, 3), "z", (out, high, 0.0), 0.0, long)]
    for along in (-WALING_POST_AT * long, WALING_POST_AT * long):
        foot = site.ground(out, along) - WALING_POST_SUNK_CM
        made.append(moved(wood.log(rng, high - thick / 2.0 + WALING_POST_LET_IN_CM - foot, 0.9 * thick, sides, 2), [out, foot, along]))
    put(found, TIMBER, timber(np.concatenate(made), key, "old", 1.0))


def used_plank(kit, site, rng, level, told, found, key):
    long, wide, thick = told["plank"], told.get("wide", 15.0), 2.6
    if level == 0:
        made = wood.board(rng, long, wide, thick, 2, (4.0, 9.0))
    else:
        made = wood.prism(long, wide, thick)
    if "tilt" in told:
        made = against_the_wall(site, moved(made[..., :8], [0.0, 0.0, 0.0], turned(y=90.0)), told["along"], told.get("out", 28.0), told["tilt"])
    else:
        made = on_the_floor(site, moved(made[..., :8], [0.0, 0.0, 0.0], turned(x=90.0)), told["along"], told.get("out", 31.0), told.get("yaw", 4.0))
    if level < FAR:
        put(found, TIMBER, timber(made, key, "old", 1.1))


def used_brush(kit, site, rng, level, told, found, key):
    if level == FAR:
        return
    along, out = told["along"], told.get("out", 20.0)
    foot = site.ground(out, along)
    handle = tube([[out + 3.0, foot + 2.0, along - 4.0], [out - 6.0, foot + 46.0, along + 7.0]], 1.3, (7, 4)[level])
    put(found, TIMBER, timber(handle, key, "old", 1.3))


def used_lumps(kit, site, rng, level, told, found, key):
    if level == FAR:
        return
    made = []
    for order in range(told["lumps"] if level == 0 else told["lumps"] // 3):
        size = rng.uniform(4.0, 9.5) * rng.uniform(0.7, 1.0, 3)
        lump = forms.lump(rng, size, (12, 7)[level])

        def place(own, lump=lump):
            along = told["along"] + np.clip(own.normal(), -1.6, 1.6) * told.get("spread", 14.0)
            return site.rests(moved(lump, [own.uniform(12.0, 29.0), 0.0, along]), 0.8)

        made.append(litter.toned(rng, clear_of_posts(site, rng, place), rng.uniform(0.3, 0.5)))
    put(found, litter.STONE, np.concatenate(made))


def used_chips(kit, site, rng, level, told, found, key):
    if level:
        return
    made = []
    for _ in range(told["chips"]):
        long = rng.uniform(4.0, 15.0)
        one = moved(wood.prism(long, rng.uniform(1.4, 4.0), rng.uniform(0.5, 1.2)), [0.0, -long / 2.0, 0.0])

        def place(own, one=one):
            along = told["along"] + np.clip(own.normal(), -1.6, 1.6) * told.get("spread", 16.0)
            return site.rests(moved(one, [own.uniform(12.0, 27.0), 0.0, along], turned(y=own.uniform(0.0, 180.0)) @ turned(x=90.0)), 0.4)

        made.append(clear_of_posts(site, rng, place))
    put(found, TIMBER, timber(np.concatenate(made), key, "old", 1.3))


USED = {
    "tool": used_tool, "vessel": used_vessel, "tin": used_tin, "bottle": used_bottle, "coil": used_coil, "sack": used_sack, "heap": used_heap, "wedges": used_wedges,
    "box": used_box, "log": used_log, "pole": used_pole, "waling": used_waling, "plank": used_plank, "brush": used_brush, "lumps": used_lumps, "chips": used_chips,
}


def kind_of(told):
    return next(kind for kind in USED if kind in told)


def used(kit, site, level, parts):
    found = {}
    for order, told in enumerate(parts):
        key = [*site.key, 61, order]
        USED[kind_of(told)](kit, site, np.random.default_rng([SEED, *key]), level, told, found, key)
    return found


MADE = {
    "look_things_own_a": stretcher, "look_things_small_a_a": timbermen, "look_things_small_a_b": bag,
    "look_things_own_r": log_stack, "look_things_small_r_a": saw_place,
    "look_things_own_f": manger, "look_things_small_f_a": watering, "look_things_small_f_b": driver,
}


def islands(triangles_cm):
    keys = np.round(triangles_cm.reshape(-1, 3) / WELD_CM).astype(np.int64)
    _, welded = np.unique(keys, axis=0, return_inverse=True)
    welded = welded.reshape(-1, 3)
    count = int(welded.max()) + 1
    pairs = np.concatenate([welded[:, [0, 1]], welded[:, [1, 2]]])
    joined = coo_matrix((np.ones(len(pairs)), (pairs[:, 0], pairs[:, 1])), shape=(count, count))
    return connected_components(joined, directed=False)[1][welded[:, 0]]


def strewn_over(triangles_cm, island):
    edges = np.linalg.norm(triangles_cm - np.roll(triangles_cm, 1, axis=1), axis=-1).max(axis=1)
    steps = np.clip(np.ceil(edges / SAMPLE_CM).astype(int), 1, 16)
    points, names = [], []
    for step in np.unique(steps):
        chosen = steps == step
        first, second = np.meshgrid(np.arange(step + 1), np.arange(step + 1), indexing="ij")
        inside = first + second <= step
        share = np.stack([first[inside], second[inside], step - first[inside] - second[inside]], axis=-1) / step
        points.append(np.einsum("sk,tkc->tsc", share, triangles_cm[chosen]).reshape(-1, 3))
        names.append(np.repeat(island[chosen], len(share)))
    return np.concatenate(points), np.concatenate(names)


def faults(site, made, reach_cm, floating=True):
    triangles = np.concatenate([corners[..., :3] for corners in made.values()]) * shapes.METRE
    if not len(triangles):
        return []
    corners = triangles.reshape(-1, 3)
    high = corners[:, 1] - site.grounds(corners)
    found = []
    beyond = (corners[:, 0] > reach_cm + 0.05) & (high > LOW_BEYOND_REACH_CM)
    if beyond.any():
        found.append(f"stands {high[beyond].max():.1f} cm high at {corners[beyond, 0].max():.1f} cm from the wall")
    if not floating:
        return found
    points, island = strewn_over(triangles, islands(triangles))
    above = points[:, 1] - site.grounds(points)
    names = np.unique(island)
    held = {}
    for name in names:
        own = points[island == name]
        high = above[island == name]
        hidden = site.behind_a_post(own).mean()
        if hidden > HIDDEN_SHARE:
            found.append(f"{hidden * 100.0:.0f}% of a part stands in a post at {own[:, 0].mean():.0f}, {own[:, 2].mean():.0f}, {own[:, 1].mean():.0f} high")
        if high.max() < -SUNK_AT_MOST_CM:
            found.append(f"a part lies {-high.max():.1f} cm under the ground at {own[:, 0].mean():.0f}, {own[:, 2].mean():.0f}")
        nearest = own[np.argsort(own[:, 0])[:4]]
        on_wall = any(point[0] <= site.face(point[1], point[2], 6.0) + 1.5 for point in nearest)
        held[name] = bool(high.min() <= RESTS_WITHIN_CM or on_wall)
    trees = {name: cKDTree(points[island == name]) for name in names}
    boxes = {name: (points[island == name].min(axis=0) - TOUCHES_WITHIN_CM, points[island == name].max(axis=0) + TOUCHES_WITHIN_CM) for name in names}
    waiting = [name for name in names if not held[name]]
    grown = True
    while grown and waiting:
        grown = False
        for name in list(waiting):
            low, high = boxes[name]
            for other in names:
                if not held[other] or (boxes[other][0] > high - TOUCHES_WITHIN_CM).any() or (boxes[other][1] < low + TOUCHES_WITHIN_CM).any():
                    continue
                if trees[name].query(trees[other].data, distance_upper_bound=TOUCHES_WITHIN_CM)[0].min() <= TOUCHES_WITHIN_CM:
                    held[name] = grown = True
                    waiting.remove(name)
                    break
    for name in waiting:
        own = points[island == name]
        found.append(f"a part floats {above[island == name].min():.1f} cm over the ground at {own[:, 0].mean():.0f}, {own[:, 2].mean():.0f}, {own[:, 1].mean():.0f} high")
    return found


def site_of(kit, table, name):
    return kit.once(("site", name), lambda: Site(kit.spec, kit.piece, table, name))


def piece(kit, table, name, level):
    parts = kit.spec["left"]["used"].get(name)
    if name not in MADE and parts is None:
        raise ValueError(f"no piece is called {name}")
    site = site_of(kit, table, name)
    if parts is not None:
        return road.joined(used(kit, site, level, parts))
    rng = np.random.default_rng([SEED, *site.key, level])
    return road.joined(MADE[name](kit, site, rng, level))
