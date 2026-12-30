import math
import sys
from pathlib import Path

import numpy as np

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import", "mine_kit"):
    sys.path.insert(0, str(TOOLS / tool))
import debris
import glb
import grime
import jack
import rock
import scan_import
import shapes
import things_sheet
import timber
import walls

SEED = 401
TIMBER = "look_timber"
TIMBER_LIMED = "look_timber_limed"
AROUND_M = 0.6
ALONG_M = 0.7
SAWN_M = 0.6
FLAT = 2.2
STYLES = {
    "old": {"grey": (0.5, 1.0), "bark": 0.0, "shade": (0.3, 0.8), "smoke": (0.6, 0.95), "damp": 0.9},
    "new": {"grey": (0.4, 0.75), "bark": 0.0, "shade": (0.5, 0.85), "smoke": (0.2, 0.45), "damp": 0.9},
    "bark": {"grey": (0.3, 0.7), "bark": 0.8, "shade": (0.28, 0.68), "smoke": (0.5, 0.85), "damp": 0.9},
    "sawn": {"grey": (0.5, 1.0), "bark": 0.0, "shade": (0.28, 0.75), "smoke": (0.5, 0.85), "damp": 0.9},
    "limed": {"grey": (0.56, 0.72), "bark": 0.0, "shade": (0.7, 0.95), "smoke": (0.25, 0.5), "damp": 0.9},
    "tarred": {"grey": (0.3, 0.6), "bark": 1.0, "shade": (0.45, 0.7), "smoke": (0.2, 0.4), "damp": 0.9},
}
KIND_STYLE = {"new": "new", "round_logs": "bark", "squared": "sawn"}
POST_OUT_CM = timber.FOOT_OUT_CM
FREE_CM = timber.FREE_CM
REACH_CM = timber.REACH_CM
BOARD_THICK_CM = 2.6
LAG_STAKE_CM = 7.0
LAG_STAKE_SUNK_CM = 12.0
POLE_STAKES_CM = (-146.0, -100.0, 0.0, 100.0, 146.0)
POLE_PAST_CM = (5.0, 9.0)
POLE_PAST_EDGE_CM = (2.5, 4.4)
POLE_SLIP_DEG = (1.5, 3.0)
POLE_STAKE_LEAN_DEG = 1.2
END_FACES = 0.8
FOOT_DIRT_CM = (7.0, 18.0)
FOOT_DIRT = 0.86
END_SHADE = 0.45
END_TONE = np.array([0.08, 0.075, 0.07])
END_TONES = (0.55, 1.0)
END_SOILED = 0.4
END_SHINE = 0.1
FRESH_SHADE = 0.42
FRESH_BLOTS = 0.35
END_BLOTS_CM = (3.0, 5.0, 9.0)
DIRT_FROM_CM = (18.0, 42.0)
DIRT_TO_CM = (70.0, 135.0)
DIRT_BLACK = 0.92
DIRT_SHADE = 0.72
HANDLED_CM = (92.0, 128.0)
HANDLED_FADE_CM = 22.0
HANDLED_BROWN = 0.3
HANDLED_SHADE = 0.22
END_BLACK = 0.8
OWN_THICK = ("sound", "leaning", "bent_cap", "split_post", "new", "cribbed", "boarded")
THIN_POST_CM = (14.0, 21.5)
POST_SPREAD_CM = 4.5
CAP_THICK_CM = (16.0, 21.0)
EDGE_WEAR = (0.17, 0.42)
CAP_SOOT_FROM_CM = (176.0, 192.0)
CAP_SOOT = (0.65, 0.9)
CAP_SOOT_UNDER = 0.4
CAP_SOOT_SHADE = 0.62
CAP_UNDER_SHADE = 0.55
JOINT_CM = (18.0, 46.0)
JOINT_FROM_CM = 100.0
JOINT_SHADE = 0.45
JOINT_BLACK = 0.7
HEAD_SOOT_FROM_CM = (166.0, 184.0)
HEAD_SOOT_TO_CM = 212.0
HEAD_SOOT_SHADE = 0.55
BARK_EVEN = 0.45
CALM_CM = (61.0, 97.0, 149.0, 211.0)
CALM = 0.07
STANDING_SHADE = 0.88
TEETH = 4
CHOP_LEAN = (0.08, 0.3)
CHOP_RAGGED = 0.04
HEWN_FROM_CM = 120.0
HEWN_REACH_CM = 9.0
HEWN_LEAN = (0.05, 0.16)
HEWN_RAGGED = 0.06
HEWN_TAPER = 0.06
HEWN_LYING = 0.7
SPLIT_CM = (2.5, 6.0)
SAWN_SPLIT_CM = (1.5, 3.0)
FOOT_DAMP_CM = (24.0, 48.0)
FOOT_DAMP_SHADE = 0.72
OWN_TONE = 0.5
OWN_ROUND_TONE = 0.25
EDGE_WIDE_CM = 1.4
EDGE_WIDE = 0.2
EDGE_LONG_CM = 6.0
EDGE_PALE_FROM = (-1.0, 0.0)
EDGE_PALE_CM = (13.0, 29.0, 53.0)
EDGE_PALE = 0.45
EDGE_LIGHTER = 0.9
STANDS_AT_LEAST_CM = 60.0
POST_HALF_MOST_CM = 20.0
HEAD_FROM_CM = 150.0
HEAD_FITTED_CM = 13.0
HEAD_SLOPE = 0.7
HEAD_FLAT = 0.7
HEAD_DROP_CM = 2.5
HEAD_LOWEST_CM = -8.0
HEAD_HEWN_CM = 0.5
HEAD_IN_THE_SEAT_CM = 0.5
HEAD_CHIP_CM = 2.0
HEAD_CHIP_WIDE = 0.5
SEAT_CM = 2.6
SEAT_PAST_THE_POST_CM = 1.5
SEAT_SLOPE = 0.5
SEATS_FROM_LEVEL = 2
PROP_FOOT_CM = 28.0
GRAIN_TURN = 0.07
GRAIN_SCALE = (0.86, 1.12)
LOG_WORN_CM = 2.2
LOG_WORN = 0.8
HEAD_DRAWN_IN = 0.12
SAWN_HEAD_CM = 3.5
FOOT_FROM_CM = 10.0
FOOT_SUNK_CM = 10.0
FOOT_STRETCHED_CM = 24.0
WEDGE_CM = ((15.0, 19.0), (3.6, 5.2), (8.0, 11.0))
WEDGE_OUT_CM = (3.0, 6.0)
WEDGE_BOTH = 0.45
WEDGES_FROM_LEVEL = 2


def frame_of(points):
    middle = points.reshape(-1, 3).mean(axis=0)
    _, sizes, axes = np.linalg.svd(points.reshape(-1, 3) - middle, full_matrices=False)
    return middle, axes, sizes / math.sqrt(max(len(points.reshape(-1, 3)), 1))


def round_uv(points, middle, axes):
    local = (points - middle) @ axes.T
    angle = np.arctan2(local[..., 2], local[..., 1]) / (2.0 * math.pi) % 1.0
    angle = np.where(np.ptp(angle, axis=1, keepdims=True) > 0.5, np.where(angle < 0.5, angle + 1.0, angle), angle)
    out = float(np.hypot(local[..., 1], local[..., 2]).mean())
    turns = max(1, round(2.0 * math.pi * out / AROUND_M))
    return np.stack([angle * turns, local[..., 0] / ALONG_M], axis=-1)


def grain_of_its_own(uv, seed, place):
    own = np.random.default_rng([SEED, 109, *seed, *place])
    across, along = uv[..., 0], uv[..., 1] * own.uniform(*GRAIN_SCALE)
    across = across + own.uniform(-GRAIN_TURN, GRAIN_TURN) * along
    ways = own.choice((-1.0, 1.0), 2)
    return np.stack([ways[0] * across, ways[1] * along], axis=-1) + own.uniform(0.0, 1.0, 2)


def island_tone(rng, style, points, normals, along_cm):
    told = STYLES[style]
    grey = rng.uniform(*told["grey"])
    base = rng.uniform(*told["shade"])
    one, two, three = (np.clip(grime.blotches(rng, points, CALM_CM), -1.6, 1.6) for _ in range(3))
    up = points[..., 1] * shapes.METRE
    under = walls.eased(-normals[..., 1], -0.3, 0.8)
    deep = rng.uniform(*told["smoke"]) if told["smoke"][1] else 0.0
    dust = 0.25 * walls.eased(normals[..., 1], 0.3, 0.9)
    black, light, patch = np.zeros_like(up), 1.0 + CALM * one, walls.eased(2.0 * (grey - 0.5) + CALM * two, -0.6, 0.6)
    if along_cm is None:
        own = np.random.default_rng([SEED, 83, *rng.integers(0, 2**31, 2).tolist()])
        damp = told["damp"] * (1.0 - walls.eased(up + 4.0 * three, *FOOT_DAMP_CM))
        dirt = 1.0 - walls.eased(up + 6.0 * three, own.uniform(*DIRT_FROM_CM), own.uniform(*DIRT_TO_CM))
        head = deep * walls.eased(up + 4.0 * two, own.uniform(*HEAD_SOOT_FROM_CM), HEAD_SOOT_TO_CM)
        handled = 1.0 - walls.eased(np.abs(up + 5.0 * two - own.uniform(*HANDLED_CM)), 0.3 * HANDLED_FADE_CM, HANDLED_FADE_CM)
        patch = patch * (1.0 - HANDLED_BROWN * handled)
        light = STANDING_SHADE * light * (1.0 - np.maximum(FOOT_DAMP_SHADE * damp, DIRT_SHADE * dirt)) * (1.0 - HEAD_SOOT_SHADE * head) * (1.0 - HANDLED_SHADE * handled)
        black = np.maximum(np.maximum(0.85 * damp, DIRT_BLACK * dirt), 0.9 * head)
    else:
        damp = told["damp"] * (1.0 - walls.eased(up + 4.0 * three, 4.0, 30.0))
        roof = walls.eased(up, *CAP_SOOT_FROM_CM)
        smoke = np.maximum(deep * walls.eased(up, 120.0, 200.0), roof * rng.uniform(*CAP_SOOT)) * (1.0 - CAP_SOOT_UNDER + CAP_SOOT_UNDER * under)
        half = float(np.abs(along_cm).max())
        joint = (1.0 - walls.eased(half - np.abs(along_cm) + 3.0 * two, *JOINT_CM)) * (half > JOINT_FROM_CM)
        light = light * (1.0 - CAP_SOOT_SHADE * smoke) * (1.0 - FOOT_DAMP_SHADE * damp) * (1.0 - (1.0 - CAP_UNDER_SHADE) * roof * under) * (1.0 - JOINT_SHADE * joint)
        black = np.maximum(np.maximum(0.9 * smoke, 0.85 * damp), JOINT_BLACK * joint)
    if told["bark"]:
        black = np.maximum(black, told["bark"] * BARK_EVEN)
    return np.clip(np.stack([0.75 * patch, 0.75 * (1.0 - patch), black, base * light + dust * 0.4], axis=-1), 0.03, 1.0)


def toned(corners, seed, style="old", grain=None):
    corners = np.asarray(corners)[..., :8]
    if not len(corners):
        return np.zeros((0, 3, 12))
    labels = scan_import.labelled(corners)
    made = np.empty((len(corners), 3, 12))
    made[..., :8] = corners
    for label in np.unique(labels):
        at = np.flatnonzero(labels == label)
        points, normals = corners[at, :, :3], corners[at, :, 3:6]
        middle, axes, sizes = frame_of(points)
        place = (np.round(middle * 20.0) + 1000.0).astype(int).tolist()
        rng = np.random.default_rng([SEED, *seed, *place])
        flat = sizes[1] > FLAT * max(sizes[2], 1e-6) or grain is not None
        if flat:
            made[at, :, 6:8] = shapes.grain_uv(points, axes[0] if grain is None else grain, SAWN_M)
        else:
            made[at, :, 6:8] = round_uv(points, middle, axes)
        made[at, :, 6:8] = grain_of_its_own(made[at, :, 6:8], seed, place)
        made[at, :, 8:] = island_tone(rng, style, points, normals, None if abs(axes[0][1]) > 0.7 else (points - middle) @ axes[0] * shapes.METRE)
        ends = np.abs(normals @ glb.unit(np.asarray(axes[0] if grain is None else grain, dtype=float))) > END_FACES
        lids = np.abs(shapes.flat_normals(points) @ glb.unit(np.asarray(axes[0] if grain is None else grain, dtype=float))) > shapes.END_GRAIN
        made[at[lids], :, 6:8] = shapes.grain_uv(points[lids], axes[0] if grain is None else grain, SAWN_M)
        made[at, :, 10] = np.where(ends, np.maximum(made[at, :, 10], END_BLACK), made[at, :, 10])
        made[at, :, 11] = np.where(ends, made[at, :, 11] * END_SHADE, made[at, :, 11])
        own = np.random.default_rng([SEED, 107, *seed, *place])
        reach = OWN_TONE if flat else OWN_ROUND_TONE
        made[at, :, 11] = np.clip(made[at, :, 11] * math.exp(own.uniform(-reach, reach)), 0.03, 1.0)
        if flat:
            made[at] = with_worn_edges(own, made[at], 2.0 * sizes[2] * shapes.METRE)
    return made


def with_worn_edges(rng, corners, thick_cm):
    points = corners[..., :3] * shapes.METRE
    long = np.linalg.norm(points - np.roll(points, 1, axis=1), axis=-1).max(axis=1)
    wide = np.linalg.norm(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]), axis=1) / np.maximum(long, 1e-6)
    edge = (wide < max(EDGE_WIDE_CM, EDGE_WIDE * thick_cm)) & (long > EDGE_LONG_CM)
    pale = walls.eased(grime.blotches(rng, corners[..., :3], EDGE_PALE_CM), *EDGE_PALE_FROM) * edge[:, None]
    corners[..., 10] *= 1.0 - 0.8 * pale
    corners[..., 11] = np.clip(np.maximum(corners[..., 11] * (1.0 + EDGE_LIGHTER * pale), EDGE_PALE * pale), 0.03, 1.0)
    return corners


def painted(made, key, style, store_picture, thin=False):
    tinted = grime.painted(made, scan_import.labelled, key, timber.FRESH, timber.IRON, thin)
    found = {name: corners for name, corners in tinted.items() if name != store_picture}
    if store_picture in made:
        found[TIMBER_LIMED if style == "limed" else TIMBER] = toned(made[store_picture], key, style)
    return found


def style_of(spec, kind, index):
    name = f"{kind}_{chr(ord('a') + index)}"
    for style, names in spec["timber"].get("styles", {}).items():
        if name in names:
            return style
    return KIND_STYLE.get(kind, "old")


def chopped(made, rng, long_cm, thick_cm):
    cut = rng.spawn(1)[0]
    across, up, deep = np.moveaxis(made[..., :3] * shapes.METRE, -1, 0)
    turn, out = np.arctan2(across, deep), np.hypot(across, deep)
    moved_cm = np.zeros_like(up)
    for end, way in ((0.0, 1.0), (long_cm, -1.0)):
        towards, wave = cut.uniform(0.0, 2.0 * math.pi, 2)
        lean = cut.uniform(*CHOP_LEAN) * (out * np.cos(turn - towards) + thick_cm / 2.0)
        ragged = CHOP_RAGGED * 2.0 * out * (1.0 + np.sin(3.0 * turn + wave))
        moved_cm += np.where(np.abs(up - end) < 0.01, way * np.maximum(lean + ragged, 0.0), 0.0)
    made[..., 1] += moved_cm / shapes.METRE
    return made


def log(rng, long_cm, thick_cm, sides, rows=1, worn_cm=0.0):
    bumps = rng.uniform(0.9, 1.1, (rows + 1, sides))
    bend = rng.uniform(-0.012, 0.012, 2)

    def radius(out, up, angles):
        row = int(round(up / (long_cm / shapes.METRE) * rows))
        return out * bumps[row]

    out, long = thick_cm / 2.0 / shapes.METRE, long_cm / shapes.METRE
    profile = [(out, long * row / rows) for row in range(rows + 1)]
    if worn_cm:
        worn = worn_cm / shapes.METRE
        profile = [(LOG_WORN * out, 0.0), (out, worn), *profile[1:-1], (out, long - worn), (LOG_WORN * out, long)]
    made = shapes.lathe(profile, sides, 1.0, 70.0, radius)
    made = chopped(made, rng, long_cm, thick_cm)
    part = made[..., 1] / (long_cm / shapes.METRE)
    made[..., 0] += bend[0] * np.sin(math.pi * part)
    made[..., 2] += bend[1] * np.sin(math.pi * part)
    made[..., 3:6] = shapes.smooth_normals(made[..., :3], 70.0)
    return made


def lying(corners, along, at_cm, yaw=0.0, long_cm=0.0):
    turn = shapes.turn("z", -90.0) if along == "x" else shapes.turn("x", 90.0)
    made = shapes.moved(shapes.moved(corners, None, (0.0, -long_cm / 2.0 / shapes.METRE, 0.0)), shapes.turn("y", yaw) @ turn)
    return shapes.moved(made, None, np.array(at_cm, dtype=float) / shapes.METRE)


def prism(long_cm, wide_cm, deep_cm, rows=1):
    made = shapes.moved(shapes.lathe([(math.sqrt(0.5), long_cm / shapes.METRE * row / rows) for row in range(rows + 1)], 4, 1.0, 30.0), shapes.turn("y", 45.0))
    made[..., 0] *= wide_cm / shapes.METRE
    made[..., 2] *= deep_cm / shapes.METRE
    flat = shapes.flat_normals(made[..., :3])
    made[..., 3:6] = flat[:, None, :]
    return made


def outward(triangles, middle):
    triangles = np.asarray(triangles)
    wrong = (np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0]) * (triangles.mean(axis=1) - middle)).sum(axis=1) < 0.0
    return np.where(wrong[:, None, None], triangles[:, ::-1], triangles)


def upward(triangles, way):
    triangles = np.asarray(triangles)
    wrong = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])[:, 1] * way < 0.0
    return np.where(wrong[:, None, None], triangles[:, ::-1], triangles)


def torn_end(rng, ring, way, split_cm, wide_way):
    ring = ring if wide_way else np.roll(ring, -2, axis=0)
    share = np.linspace(0.0, 1.0, TEETH + 1)
    share[1:-1] += rng.uniform(-0.2, 0.2, TEETH - 1) / TEETH
    middle = TEETH // 2
    first = rng.uniform(0.3, 1.0, TEETH + 1)
    edges, sides = [], []
    for left, right, high in ((0, 7, first), (3, 4, np.clip(first + rng.uniform(-0.15, 0.15, TEETH + 1), 0.25, 1.0))):
        for near, far in ((middle - 1, middle), (middle + 1, middle)):
            reach = share if near < middle else 1.0 - share
            high[middle] = min(high[middle], 0.9 * high[near] * reach[far] / reach[near])
        edge = ring[left] + (ring[right] - ring[left]) * share[:, None]
        edge[:, 1] += way * high * split_cm / shapes.METRE
        edges.append(edge)
        sides += [(ring[left], edge[at], edge[at + 1]) for at in range(middle)]
        sides += [(ring[right], edge[at], edge[at + 1]) for at in range(middle, TEETH)]
        sides.append((ring[left], edge[middle], ring[right]))
    front, back = edges
    for corners, at in (((0, 1, 2, 3), 0), ((7, 6, 5, 4), TEETH)):
        a, b, c, d = (ring[corner] for corner in corners)
        sides += [(a, b, front[at]), (b, back[at], front[at]), (b, c, back[at]), (c, d, back[at])]
    faces = [triangle for at in range(TEETH) for triangle in ((front[at], front[at + 1], back[at + 1]), (front[at], back[at + 1], back[at]))]
    return np.concatenate([outward(sides, ring.mean(axis=0)), upward(faces, way)])


def worn(rng, long_cm, wide_cm, deep_cm, rows, edges_cm, ragged_cm=0.0, twist_deg=0.0, split_cm=(0.0, 0.0)):
    half_wide, half_deep = wide_cm / 2.0, deep_cm / 2.0
    signs = ((1.0, 1.0), (1.0, -1.0), (-1.0, -1.0), (-1.0, 1.0))
    wear = np.clip(1.0 + 0.5 * np.cumsum(rng.uniform(-1.0, 1.0, (rows + 1, 4)), axis=0), 0.35, 2.4)
    chipped = rng.uniform(size=(rows + 1, 4)) < 0.12
    wear = np.where(chipped, wear * rng.uniform(1.8, 3.0, (rows + 1, 4)), wear)
    wander = np.cumsum(rng.uniform(-0.25, 0.25, (rows + 1, 2)), axis=0) * min(edges_cm) if min(edges_cm) > 0.0 else np.zeros((rows + 1, 2))
    rings = []
    for row in range(rows + 1):
        part = row / rows
        ring = []
        for corner, (side, front) in enumerate(signs):
            cut = min(edges_cm[corner] * wear[row, corner], 0.45 * min(wide_cm, deep_cm))
            first = (side * half_wide, front * (half_deep - cut)) if corner % 2 else (side * (half_wide - cut), front * half_deep)
            second = (side * (half_wide - cut), front * half_deep) if corner % 2 else (side * half_wide, front * (half_deep - cut))
            ring += [first, second] if edges_cm[corner] > 0.0 else [(side * half_wide, front * half_deep)]
        ring = np.asarray(ring) + wander[row]
        angle = math.radians(twist_deg * (part - 0.5))
        across = ring[:, 0] * math.cos(angle) - ring[:, 1] * math.sin(angle)
        deep = ring[:, 0] * math.sin(angle) + ring[:, 1] * math.cos(angle)
        up = np.full(len(ring), long_cm * part)
        split = split_cm[0] if row == 0 else split_cm[1] if row == rows else 0.0
        if split:
            up += split * (1.0 if row == 0 else -1.0)
        elif ragged_cm and row in (0, rows):
            up += rng.uniform(0.0, ragged_cm, len(ring)) * (1.0 if row == 0 else -1.0)
        rings.append(np.stack([across, up, deep], axis=-1) / shapes.METRE)
    ends = []
    for at, way, split in ((0, -1.0, split_cm[0]), (-1, 1.0, split_cm[1])):
        lid = shapes.fan(rings[at], np.array([0.0, rings[at][:, 1].mean(), 0.0]))
        ends.append(torn_end(rng.spawn(1)[0], rings[at], way, split, wide_cm >= deep_cm) if split else lid if way > 0.0 else lid[:, ::-1])
    points = np.concatenate([shapes.quads(lower, upper) for lower, upper in zip(rings, rings[1:])] + ends)
    flat = shapes.flat_normals(points)
    return np.concatenate([points, np.broadcast_to(flat[:, None, :], points.shape), np.zeros((*points.shape[:2], 2))], axis=-1)


def board(rng, long_cm, wide_cm, thick_cm, rows=1, split_cm=(0.0, 0.0)):
    wide_cm = wide_cm * rng.uniform(0.9, 1.1)
    if rows < 2 and not any(split_cm):
        made = prism(long_cm, wide_cm, thick_cm, rows)
    else:
        edge = [rng.uniform(*EDGE_WEAR) * min(wide_cm, thick_cm) ** 0.6 for _ in range(4)]
        made = worn(rng, long_cm, wide_cm, thick_cm, rows, edge, rng.uniform(0.0, 2.2), rng.uniform(-3.0, 3.0), split_cm)
    part = made[..., 1] / (long_cm / shapes.METRE)
    made[..., 2] += rng.uniform(-0.012, 0.012) * np.sin(math.pi * part)
    made[..., 0] += rng.uniform(-0.01, 0.01) * part
    return made


def thick(posts, cap_cm):
    class Thick:
        def __enter__(self):
            self.kept = (timber.POST_THICK_CM, timber.cap, timber.PROP_FOOT_CM)
            timber.PROP_FOOT_CM = PROP_FOOT_CM
            old = timber.cap
            timber.POST_THICK_CM = posts
            timber.cap = lambda *given, **named: old(*given, **{**named, "thick": cap_cm})

        def __exit__(self, *problem):
            timber.POST_THICK_CM, timber.cap, timber.PROP_FOOT_CM = self.kept

    return Thick()


def new(store, rng, piece, count, level):
    return timber.sound(store, rng, piece, count, level)


def round_logs(store, rng, piece, count, level):
    with thick((25.0, 30.0), 24.0):
        made, parts = timber.frame(store, rng, piece, count, level, rng.uniform(-2.0, 2.0), lean_deg=rng.choice((-1.0, 1.0)) * rng.uniform(2.0, 4.5))
        return timber.joined(made, *timber.built(parts))


def doubled(store, rng, piece, count, level):
    spare = timber.PACKS[level] * timber.WEDGE_TRIANGLES
    first, parts = timber.frame(store, rng, piece, count // 2, level, rng.uniform(-0.8, 0.8))
    other = {**piece, "index": piece["index"] + 1}
    with thick((14.0, 18.0), 16.0):
        second, more = timber.frame(store, rng, other, count // 2 - spare, level, rng.uniform(-1.5, 1.5), lean_deg=rng.uniform(-3.0, 3.0))
        beside = timber.carried(timber.joined(second, *timber.built(more)), None, (piece["apart_cm"], 0.0, 0.0))
    return timber.joined(first, *timber.built(parts), beside, timber.packing(40 + piece["index"], first, level, store.picture))


def crib(rng, side, top_cm, level):
    layer = (12.5, 25.0, top_cm + 3.0)[level]
    sides = (7, 4, 4)[level]
    made, up, across = [], -3.0, False
    while up + layer * 0.6 < top_cm:
        tall = min(layer * rng.uniform(0.9, 1.1), top_cm - up)
        if level == timber.FAR_LEVEL:
            made.append(shapes.moved(prism(tall, 56.0, 34.0), None, np.array([0.0, up, side * 133.0]) / shapes.METRE))
            break
        for place in ((-1.0, 1.0) if level == 0 or across else (0.0,)):
            if across:
                made.append(lying(log(rng, 35.0, tall, sides), "z", (place * rng.uniform(19.0, 27.0), up + tall / 2.0, side * 134.5), rng.uniform(-3.0, 3.0), 35.0))
            else:
                made.append(lying(log(rng, rng.uniform(62.0, 78.0), tall, sides), "x", (rng.uniform(-4.0, 4.0), up + tall / 2.0, side * (135.0 + place * 9.5)), rng.uniform(-4.0, 4.0), 70.0))
        up, across = up + tall * 0.93, not across
    return np.concatenate(made)


def cribbed(store, rng, piece, count, level):
    over = timber.cap(store, rng, timber.first_pole(piece) + 2, (560, 300, 40)[level], level, 0.0, rng.uniform(-1.0, 1.0))
    stacks = [crib(rng, side, timber.underside(over, side * 133.0), level) for side in (-1.0, 1.0)]
    return timber.joined(over, {store.picture: np.concatenate(stacks)})


def boards_along(rng, side, level, top_cm, far=100.0):
    made, up = [], rng.uniform(4.0, 30.0)
    if level == timber.FAR_LEVEL:
        one = shapes.moved(board(rng, far, top_cm - up - 14.0, BOARD_THICK_CM, 1), shapes.turn("z", -90.0))
        return [shapes.moved(one, None, np.array([-3.0, (top_cm + up) / 2.0 - 7.0, side * 147.5]) / shapes.METRE)]
    while up < top_cm - 12.0:
        wide = rng.uniform(13.0, 21.0)
        if rng.uniform() < 0.78 or level == timber.FAR_LEVEL:
            one = board(rng, far + rng.uniform(2.0, 9.0), wide, BOARD_THICK_CM, (2, 1, 1)[level])
            tilt = rng.uniform(-2.5, 2.5) + (rng.uniform(4.0, 11.0) * rng.choice((-1.0, 1.0)) if rng.uniform() < 0.12 else 0.0)
            one = shapes.moved(one, shapes.turn("z", -90.0 + tilt))
            made.append(shapes.moved(one, None, np.array([-3.0, up + wide / 2.0, side * (147.5 + rng.uniform(-1.0, 1.0))]) / shapes.METRE))
        up += wide + rng.uniform(0.4, 5.0) * (3.0 if level == timber.FAR_LEVEL else 1.0)
    return made


def boarded(store, rng, piece, count, level):
    spare = (0 if level == timber.FAR_LEVEL else 24) + timber.PACKS[level] * timber.WEDGE_TRIANGLES
    made, parts = timber.frame(store, rng, piece, count * 3 // 5, level, rng.uniform(-0.8, 0.8), spare=spare)
    boards = [one for side in (-1.0, 1.0) for one in boards_along(rng, side, level, 196.0)]
    top = timber.underside(made, 0.0) + 19.5
    for place in range((5, 3, 2)[level]):
        one = board(rng, 100.0 + rng.uniform(2.0, 9.0), BOARD_THICK_CM, rng.uniform(15.0, 24.0), 1)
        one = shapes.moved(one, shapes.turn("z", -90.0 + rng.uniform(-1.5, 1.5)) @ shapes.turn("y", rng.uniform(-5.0, 5.0)))
        boards.append(shapes.moved(one, None, np.array([-3.0, top + 1.3 + rng.uniform(0.0, 1.5), rng.uniform(-105.0, 105.0)]) / shapes.METRE))
    return timber.joined(made, *timber.built(parts), {store.picture: np.concatenate(boards)})


def squared(store, rng, piece, count, level):
    side_cm = rng.uniform(15.0, 18.0)
    rows = (3, 2, 1)[level]
    over_long = rng.uniform(298.0, 308.0)
    if level == 0:
        wide, deep = side_cm * rng.uniform(1.0, 1.15), side_cm * rng.uniform(1.0, 1.2)
        over = worn(rng, over_long, wide, deep, 9, [rng.uniform(*EDGE_WEAR) * side_cm ** 0.6 * 1.6 for _ in range(4)], rng.uniform(0.5, 3.0), rng.uniform(-3.0, 3.0), tuple(rng.spawn(1)[0].uniform(*SAWN_SPLIT_CM, 2)))
        over[..., 0] += rng.uniform(-0.025, 0.025) * np.sin(math.pi * over[..., 1] / (over_long / shapes.METRE))
    else:
        over = prism(over_long, side_cm * rng.uniform(1.0, 1.15), side_cm * rng.uniform(1.0, 1.2), rows)
    over = shapes.moved(over, shapes.turn("x", 90.0) @ shapes.turn("y", rng.uniform(-2.0, 2.0)), np.array([rng.uniform(-1.0, 1.0), FREE_CM + side_cm * 0.58, -over_long / 2.0]) / shapes.METRE)
    if level == 0:
        over_way = over[np.abs(over[..., 2]) < REACH_CM / shapes.METRE]
        over[..., 1] += max(0.0, (FREE_CM + 0.2) / shapes.METRE - float(over_way[..., 1].min()))
    wood, iron = [over], []
    for side in (-1.0, 1.0):
        lean = rng.uniform(-3.4, 3.4)
        post = board(rng, FREE_CM + 4.0, side_cm * rng.uniform(0.95, 1.08), side_cm * rng.uniform(0.95, 1.08), rows)
        post = shapes.moved(post, shapes.turn("z", lean) @ shapes.turn("y", rng.uniform(-6.0, 6.0)), np.array([0.0, -3.0, side * (POST_OUT_CM - 1.0)]) / shapes.METRE)
        wood.append(post)
        if level != timber.FAR_LEVEL:
            rng.choice((-1.0, 1.0))
            band = prism(side_cm * 2.3, 4.5, 0.5)
            band = shapes.moved(band, None, np.array([side_cm * 0.53, FREE_CM - side_cm * 0.9, side * (POST_OUT_CM - 1.0)]) / shapes.METRE)
            iron.append(band)
    made = {store.picture: np.concatenate(wood)}
    if iron:
        made[timber.IRON] = np.concatenate(iron)
    return made


KINDS = {"new": new, "round_logs": round_logs, "doubled": doubled, "cribbed": cribbed, "boarded": boarded, "squared": squared}
timber.KINDS.update(KINDS)


def piece_of(spec, kind, index):
    entry = spec["timber"]["kinds"][kind]
    piece = {"kind": kind, "index": index, "triangles": entry["triangles"]}
    for member in ("lean_deg", "bow_cm", "split_from_cm", "apart_cm"):
        if member in entry:
            piece[member] = entry[member][index]
    return piece


def hewn_log(points, middle, axes, rng):
    axis = axes[0] * np.sign(axes[0][np.abs(axes[0]).argmax()])
    along = (points - middle) @ axis
    aside = points - middle - along[..., None] * axis
    made = points.copy()
    for end, way in ((float(along.min()), 1.0), (float(along.max()), -1.0)):
        near = (along - end) * way < HEWN_REACH_CM
        lean, turn, first, second = rng.uniform(*HEWN_LEAN), *rng.uniform(0.0, 2.0 * math.pi, 3)
        part = np.clip(1.0 - (along - end) * way / HEWN_REACH_CM, 0.0, 1.0)
        out = aside - aside[near].mean(axis=0)
        one, two = out @ axes[1], out @ axes[2]
        far = np.hypot(one, two)
        reach = float(far[near].max())
        angle = np.arctan2(one, two)
        wave = 0.5 * (np.sin(2.0 * angle + first) + np.sin(5.0 * angle + second)) * np.minimum(far / reach, 1.0)
        back = lean * (one * math.cos(turn) + two * math.sin(turn) + reach) + HEWN_RAGGED * 2.0 * reach * (1.0 + wave)
        made += (way * part * back)[..., None] * axis - out * (HEWN_TAPER * part**2 * (1.0 + 0.5 * wave))[..., None]
    return made


def hewn(made, wooden, key):
    names = sorted(name for name in made if name in wooden)
    whole = np.concatenate([made[name] for name in names])
    labels = scan_import.labelled(whole)
    for label in np.unique(labels):
        at = np.flatnonzero(labels == label)
        points = whole[at, :, :3] * shapes.METRE
        middle, axes, _ = frame_of(points)
        if np.ptp((points - middle) @ axes[0]) < HEWN_FROM_CM or abs(axes[0][1]) > HEWN_LYING:
            continue
        place = (np.round(middle / 5.0) + 1000.0).astype(int).tolist()
        whole[at, :, :3] = hewn_log(points, middle, axes, np.random.default_rng([SEED, 97, *key, *place])) / shapes.METRE
    found, start = dict(made), 0
    for name in names:
        found[name] = whole[start:start + len(made[name])]
        start += len(made[name])
    return found


class Post:
    def __init__(self, at, points):
        self.at = at
        self.foot, self.top = float(points[..., 1].min()), float(points[..., 1].max())
        self.headed = self.top > HEAD_FROM_CM
        self.stands = self.foot < FOOT_FROM_CM
        self.head = self.section(points, points[..., 1] > self.top - HEAD_FITTED_CM)
        self.base = self.section(points, points[..., 1] < self.foot + FOOT_STRETCHED_CM)

    @staticmethod
    def section(points, chosen):
        flat = points[chosen][:, [0, 2]]
        low, high = flat.min(axis=0), flat.max(axis=0)
        return (low + high) / 2.0, float((high - low).mean()) / 2.0


class Beam:
    def __init__(self, at, points):
        self.at = at
        self.points = points.reshape(-1, 3)
        self.line = np.polyfit(self.points[:, 2], self.points[:, 0], 1)
        self.half = float(np.quantile(np.abs(self.away(self.points[:, 0], self.points[:, 2])), 0.9))
        self.ends = {side: float((side * self.points[:, 2]).max()) - 3.0 for side in (-1.0, 1.0)}

    def away(self, across, along):
        return across - np.polyval(self.line, along)

    def underside(self, along):
        near = np.abs(self.points[:, 2] - along) < 20.0
        return float(self.points[near if near.any() else slice(None), 1].min())


def posts_and_beams(corners):
    points, labels = corners[..., :3] * shapes.METRE, scan_import.labelled(corners)
    posts, beams = [], []
    for label in np.unique(labels):
        at = np.flatnonzero(labels == label)
        middle, axes, _ = frame_of(points[at])
        long = float(np.ptp((points[at] - middle) @ axes[0]))
        if abs(axes[0][1]) > HEWN_LYING and long > STANDS_AT_LEAST_CM:
            post = Post(at, points[at])
            posts += [post] if post.base[1] < POST_HALF_MOST_CM else []
        elif abs(axes[0][1]) <= HEWN_LYING and long > HEWN_FROM_CM:
            beams.append(Beam(at, points[at]))
    return posts, beams


def beam_over(post, beams):
    across, along = post.head[0]
    return min(beams, key=lambda beam: abs(beam.away(across, along))) if beams and post.headed else None


class Seat:
    def __init__(self, beam, posts):
        self.beam = beam
        self.side = 1.0 if posts[0].head[0][1] > 0.0 else -1.0
        self.high = min(beam.underside(post.head[0][1]) for post in posts) + SEAT_CM
        self.inner = min(self.side * post.head[0][1] - post.head[1] for post in posts) - SEAT_PAST_THE_POST_CM
        self.outer = self.inner - 2.0 * SEAT_CM / SEAT_SLOPE

    def over(self, points):
        return points[..., 1] - self.high + SEAT_SLOPE * np.maximum(self.inner - self.side * points[..., 2], 0.0)

    def cut(self, corners):
        for away in (self.inner, self.outer):
            below, above, *_ = rock.parted(corners, self.side * corners[..., 2] * shapes.METRE - away)
            corners = np.concatenate([below, above])
        kept, hewn, *_ = rock.parted(corners, -self.over(corners[..., :3] * shapes.METRE))
        hewn = hewn.copy()
        hewn[..., 1] -= np.minimum(self.over(hewn[..., :3] * shapes.METRE), 0.0) / shapes.METRE
        hewn = rock.with_area(hewn)
        hewn[..., 3:6] = shapes.flat_normals(hewn[..., :3])[:, None]
        return np.concatenate([kept, hewn])


def seats_of(posts, beams):
    groups = {}
    for post in posts:
        beam = beam_over(post, beams)
        if beam is not None:
            groups.setdefault((beams.index(beam), post.head[0][1] > 0.0), []).append(post)
    return {(at, side): Seat(beams[at], under) for (at, side), under in groups.items()}


def sunk_and_notched(points, post, beam, seat, turn):
    made = points.copy()
    across, up, along = np.moveaxis(points, -1, 0)
    if post.stands:
        made[..., 1] -= FOOT_SUNK_CM * (1.0 - walls.eased(up, post.foot + 1.0, post.foot + FOOT_STRETCHED_CM))
    if beam is None:
        return made
    side = 1.0 if post.head[0][1] > 0.0 else -1.0
    away = beam.away(across, along)
    beyond = np.maximum(np.abs(away) - (beam.half if seat is None else HEAD_FLAT * beam.half), 0.0)
    past_the_end = np.maximum(side * along - beam.ends[side], 0.0)
    uneven = HEAD_HEWN_CM * np.sin(0.9 * across + 0.6 * along + turn)
    if seat is None:
        rise = SAWN_HEAD_CM
    else:
        around = np.arctan2(across - post.head[0][0], along - post.head[0][1])
        off = np.abs((around - turn + math.pi) % (2.0 * math.pi) - math.pi)
        rise = seat.high + HEAD_IN_THE_SEAT_CM - post.top - HEAD_CHIP_CM * np.exp(-((off / HEAD_CHIP_WIDE) ** 2))
    lift = np.maximum(rise + uneven - np.minimum(HEAD_SLOPE * (beyond + past_the_end), HEAD_DROP_CM), HEAD_LOWEST_CM)
    share = walls.eased(up, post.top - HEAD_FITTED_CM, post.top - 0.5)
    made[..., 1] += share * lift
    made[..., 0] -= share * HEAD_DRAWN_IN * np.sign(away) * beyond
    return made


def wedges_under(rng, post, beam):
    along = post.head[0][1]
    first = rng.choice((-1.0, 1.0))
    made = []
    for way in (first, -first) if rng.uniform() < WEDGE_BOTH else (first,):
        long, high, wide = (rng.uniform(*span) for span in WEDGE_CM)
        out = max(post.head[1], beam.half) + rng.uniform(*WEDGE_OUT_CM) - long / 2.0
        one = shapes.moved(shapes.wedge((long, high, wide)), shapes.turn("y", (0.0 if way > 0.0 else 180.0) + rng.uniform(-7.0, 7.0)))
        at = (np.polyval(beam.line, along) + way * out, beam.underside(along) - 0.35 * high, along + rng.uniform(-2.5, 2.5))
        made.append(shapes.moved(one, None, np.array(at) / shapes.METRE))
    return made


def corners_known(corners):
    return {tuple(point) for point in np.round(corners[..., :3].reshape(-1, 3), shapes.SAME_POINT)}


def fitted(made, picture, key, level, sawn=False):
    whole = made[picture].copy()
    lids = made[timber.FRESH].copy() if timber.FRESH in made else np.zeros((0, 3, 8))
    of_lid = scan_import.labelled(lids) if len(lids) else np.zeros(0, dtype=int)
    lid_corners = {label: corners_known(lids[of_lid == label]) for label in np.unique(of_lid)}
    posts, beams = posts_and_beams(whole)
    seats = {} if sawn else seats_of(posts, beams)
    rng = np.random.default_rng([SEED, 131, *key])
    added = []
    for post in posts:
        own = np.random.default_rng(rng.integers(2**32))
        beam, turn = beam_over(post, beams), own.uniform(0.0, 2.0 * math.pi)
        seat = None if beam is None else seats.get((beams.index(beam), post.head[0][1] > 0.0))
        known = corners_known(whole[post.at])
        whole[post.at, :, :3] = sunk_and_notched(whole[post.at, :, :3] * shapes.METRE, post, beam, seat, turn) / shapes.METRE
        for label, corners in lid_corners.items():
            if corners & known:
                at = of_lid == label
                lids[at, :, :3] = sunk_and_notched(lids[at, :, :3] * shapes.METRE, post, beam, seat, turn) / shapes.METRE
                lids[at, :, 3:6] = shapes.flat_normals(lids[at, :, :3])[:, None]
        if beam is not None and level < WEDGES_FROM_LEVEL:
            added += wedges_under(own, post, beam)
    if level < SEATS_FROM_LEVEL:
        whole, lids = seated(whole, lids, of_lid, lid_corners, beams, seats)
    found = {**made, picture: np.concatenate([whole, *added])}
    if len(lids):
        found[timber.FRESH] = lids
    return found, posts


def seated(whole, lids, of_lid, lid_corners, beams, seats):
    left, left_lids, cut, cut_lids = np.ones(len(whole), dtype=bool), np.ones(len(lids), dtype=bool), [], []
    for order, beam in enumerate(beams):
        own = [seat for (at, _), seat in seats.items() if at == order]
        if not own:
            continue
        known = corners_known(whole[beam.at])
        ends = np.isin(of_lid, [label for label, corners in lid_corners.items() if corners & known])
        wood_of_it, ends_of_it = whole[beam.at], lids[ends]
        for seat in own:
            wood_of_it, ends_of_it = seat.cut(wood_of_it), seat.cut(ends_of_it)
        cut.append(wood_of_it)
        cut_lids.append(ends_of_it)
        left[beam.at] = False
        left_lids[ends] = False
    return np.concatenate([whole[left], *cut]), np.concatenate([lids[left_lids], *cut_lids])


def with_collars(made, posts, key, level, in_the_open=False):
    collars = debris.collars([97, *key], level, [post.base for post in posts if post.stands], in_the_open)
    return {**made, debris.COLLAR: collars} if len(collars) else made


def timber_set(spec, store, kind, index, level):
    piece = piece_of(spec, kind, index)
    key = [spec["timber"]["seed"], list(timber.KINDS).index(kind), index]
    if spec["timber_by"] != "layers":
        return timber.build({"seed": spec["timber"]["seed"]}, piece, store, level)
    count = piece["triangles"][level] - timber.NAILS[level] * timber.NAIL_TRIANGLES
    if kind in OWN_THICK:
        own = np.random.default_rng([SEED, 29, *key])
        thin = own.uniform(*THIN_POST_CM)
        with thick((thin, thin + POST_SPREAD_CM), own.uniform(*CAP_THICK_CM)):
            made = timber.KINDS[kind](store, np.random.default_rng(key), piece, count, level)
    else:
        made = timber.KINDS[kind](store, np.random.default_rng(key), piece, count, level)
    if timber.NAILS[level] and store.picture in made and kind != "squared":
        made = timber.joined(made, timber.nails(made[store.picture], key))
    if kind != "squared":
        made = hewn(made, (store.picture, timber.FRESH), key)
    made, posts = fitted(made, store.picture, key, level, kind == "squared")
    made = painted(made, key, style_of(spec, kind, index), store.picture, kind == "bent_cap")
    if timber.FRESH in made:
        ends = made[timber.FRESH]
        in_dirt = 1.0 - walls.eased(ends[..., 1] * shapes.METRE, *FOOT_DIRT_CM)
        blots = np.clip(grime.blotches(np.random.default_rng([SEED, 89, *key]), ends[..., :3], END_BLOTS_CM), -1.0, 1.0)
        ends[..., 8:11] *= (FRESH_SHADE * (1.0 + FRESH_BLOTS * blots) * (1.0 - FOOT_DIRT * in_dirt))[..., None]
    return with_collars(made, posts, key, level)


def ringed(rng, fan):
    made = fan.copy()
    away = fan[..., :3] - fan[..., :3].reshape(-1, 3).mean(axis=0)
    _, _, axes = np.linalg.svd(away.reshape(-1, 3), full_matrices=False)
    one, two = away @ axes[0], away @ axes[1]
    turn, out = np.arctan2(two, one) + rng.uniform(0.0, 2.0 * math.pi), np.hypot(one, two)
    rim = np.where(out > 0.3 * out.max(), 1.0, 0.0)
    made[..., 6:8] = things_sheet.disc(rim * np.cos(turn), rim * np.sin(turn), 1.0, "sawn")
    soiled = 1.0 - END_SOILED * walls.eased(np.sin(turn + 2.0), -0.5, 1.0) * rim
    made[..., 8:11] = END_TONE * rng.uniform(*END_TONES) * soiled[..., None]
    made[..., 11] = END_SHINE
    return made


def packing(spec, height, index, level):
    rng = np.random.default_rng([SEED, 11, int(height), index])
    sides, worn_cm = (9, 4, 3)[level], (LOG_WORN_CM, 0.0, 0.0)[level]
    made, up, across = [], -1.5, False
    layers = max(1, round(height / 12.5))
    tall = height / layers
    for layer in range(layers):
        count = (7, 4, 2)[level] if not across else (3, 2, 2)[level]
        for place in range(count):
            if across:
                long = rng.uniform(232.0, 262.0)
                made.append(lying(log(rng, long, tall, sides, 1, worn_cm), "z", ((place - (count - 1) / 2.0) * rng.uniform(9.0, 13.0), up + tall / 2.0, rng.uniform(-12.0, 12.0)), rng.uniform(-3.0, 3.0), long))
            else:
                out = (place + 0.5 + rng.uniform(-0.25, 0.25)) / count * 220.0 - 110.0
                long = rng.uniform(34.0, 52.0)
                round_cm = tall * rng.uniform(0.82, 1.05)
                made.append(lying(log(rng, long, round_cm, sides, 1, worn_cm), "x", (rng.uniform(-5.0, 5.0), up + round_cm / 2.0, out), rng.uniform(-24.0, 24.0), long))
        up, across = up + tall * 0.95, not across
    wood = toned(np.concatenate(made), [11, int(height), index], "old")
    if level:
        return {TIMBER: wood}
    lid = np.arange(len(wood)) % len(made[0]) >= len(made[0]) - 2 * sides
    fans = wood[lid].reshape(-1, sides, 3, wood.shape[-1])
    return {TIMBER: wood[~lid], things_sheet.NAME: np.concatenate([ringed(rng, fan) for fan in fans])}


def quoin(spec, store, index, level):
    rng = np.random.default_rng([SEED, 13, index])
    key = [13, index]
    post = timber.standing(store, rng, 40 + index, 0.0, 236.0, rng.uniform(17.0, 22.0), (360, 150, 0)[level], level, lean_cm=rng.uniform(-7.0, 7.0), out_cm=0.0, head_out_cm=rng.uniform(-6.0, 6.0))
    post, posts = fitted(post, store.picture, key, level)
    found = {TIMBER: toned(post[store.picture], key, "old")}
    if timber.FRESH in post:
        found |= {name: corners for name, corners in grime.painted({timber.FRESH: post[timber.FRESH]}, scan_import.labelled, [1, 0, index], timber.FRESH, timber.IRON).items()}
    return with_collars(found, posts, key, level, True)


def boards_wall(spec, index, level):
    rng = np.random.default_rng([SEED, 17, index])
    made, along = [], -150.0
    rows = (3, 2, 1)[level]
    while along < 150.0:
        wide = min(rng.uniform(15.0, 25.0), 150.0 - along)
        gap = rng.uniform(0.3, 2.4)
        lost = rng.uniform() < 0.07 and -120.0 < along < 110.0 and level != timber.FAR_LEVEL
        if not lost and wide > 2.0:
            short = rng.uniform(0.0, 26.0) if rng.uniform() < 0.3 else 0.0
            one = board(rng, 252.0 - short, BOARD_THICK_CM, wide - gap, rows)
            one = shapes.moved(one, shapes.turn("x", rng.uniform(-1.3, 1.3)) @ shapes.turn("z", rng.uniform(-0.8, 0.2)), np.array([2.5 + rng.uniform(-0.8, 1.6), -2.0, along + wide / 2.0]) / shapes.METRE)
            made.append(one)
        along += wide
    for up in (rng.uniform(48.0, 70.0), rng.uniform(150.0, 178.0)):
        rail = board(rng, 301.0, 4.0, rng.uniform(9.0, 13.0), 1)
        rail = shapes.moved(rail, shapes.turn("x", 90.0 + rng.uniform(-1.0, 1.0)), np.array([5.6, up, -150.5]) / shapes.METRE)
        made.append(rail)
    wood = toned(np.concatenate(made), [17, index], "sawn")
    back = np.array([[-7.0, -4.0, -150.0], [-7.0, 252.0, -150.0], [-7.0, 252.0, 150.0], [-7.0, -4.0, 150.0]]) / shapes.METRE
    dark = np.concatenate([back[[[0, 1, 2], [0, 2, 3]]], np.broadcast_to([1.0, 0.0, 0.0], (2, 3, 3)), np.zeros((2, 3, 2)), np.broadcast_to([0.03, 0.03, 1.0, 0.03], (2, 3, 4))], axis=-1)
    return {TIMBER: np.concatenate([wood, dark])}


def pole_runs(rng, told):
    runs, first = [], 0
    while first < len(POLE_STAKES_CM) - 1:
        last = min(first + int(rng.integers(1, 4)), len(POLE_STAKES_CM) - 1)
        lost, slipped = rng.uniform() < told["lost"] + told["broken"], rng.uniform() < told["slipped"]
        past = [rng.uniform(*(POLE_PAST_EDGE_CM if abs(POLE_STAKES_CM[stake]) > 140.0 else POLE_PAST_CM)) for stake in (first, last)]
        slip = rng.uniform(*POLE_SLIP_DEG) * rng.choice((-1.0, 1.0)) if slipped else 0.0
        if not lost:
            runs.append((POLE_STAKES_CM[first] - past[0], POLE_STAKES_CM[last] + past[1], rng.uniform(-1.2, 1.2), slip))
        first = last
    return runs


def pole_lagging(spec, style, index, level):
    told = spec["lagging"]["styles"][style]
    key = [SEED, 43, list(spec["lagging"]["styles"]).index(style), index]
    rng = np.random.default_rng(key)
    reach = spec["rules"]["wall_reach_cm"]
    far = level == timber.FAR_LEVEL
    made, up, top = [], rng.uniform(*told["foot_cm"]), rng.uniform(*told["top_cm"])
    rows = []
    while up < top:
        tall = rng.uniform(*told["wide_cm"])
        rows.append((up, tall, rng.uniform(0.0, 1.2), pole_runs(rng, told)))
        up += tall + rng.uniform(*told["gap_cm"])
    stakes = [(along, min(top + rng.uniform(6.0, 30.0), 214.0), LAG_STAKE_CM * rng.uniform(0.85, 1.1), rng.uniform(-POLE_STAKE_LEAN_DEG, POLE_STAKE_LEAN_DEG) * (abs(along) < 140.0)) for along in POLE_STAKES_CM]
    shape = np.random.default_rng([*key, 1])
    for up, tall, back, runs in rows[:: 2 if far else 1]:
        thick = tall * (1.6 if far else 0.8)
        for start, end, yaw, slip in runs:
            out = reach - LAG_STAKE_CM - thick / 2.0 - back - 1.0
            pole = lying(log(shape, end - start, thick, (8, 4, 3)[level]), "z", (0.0, 0.0, 0.0), yaw, end - start)
            made.append(shapes.moved(pole, shapes.turn("x", slip), np.array([out, up + tall / 2.0, (start + end) / 2.0]) / shapes.METRE))
    for along, tall, girth, lean in stakes:
        stake = log(shape, tall + LAG_STAKE_SUNK_CM - 2.0, girth, (8, 3, 3)[level])
        made.append(shapes.moved(stake, shapes.turn("x", lean), np.array([reach - LAG_STAKE_CM * 0.56, -LAG_STAKE_SUNK_CM, along]) / shapes.METRE))
    return made, told


def lagging_wall(spec, style, index, level):
    told = spec["lagging"]["styles"][style]
    if told.get("round"):
        return soiled_lagging(spec, *pole_lagging(spec, style, index, level), index)
    rng = np.random.default_rng([SEED, 43, list(spec["lagging"]["styles"]).index(style), index])
    reach = spec["rules"]["wall_reach_cm"]
    made, up = [], rng.uniform(*told["foot_cm"])
    top = rng.uniform(*told["top_cm"])
    far = level == timber.FAR_LEVEL
    while up < top:
        tall = rng.uniform(*told["wide_cm"]) * (2.0 if far else 1.0)
        start = -150.5
        while start < 150.0:
            long = min(float(rng.choice(told["long_cm"])), 150.5 - start)
            roll = rng.uniform()
            thick_cm = BOARD_THICK_CM * rng.uniform(0.8, 1.45)
            if roll >= told["lost"] and long > 20.0:
                short = rng.uniform(8.0, 0.45 * long) if roll > 1.0 - told["broken"] and not far else 0.0
                tilt = rng.uniform(-1.6, 1.6) + (rng.uniform(4.0, 9.0) * rng.choice((-1.0, 1.0)) if rng.uniform() < told["slipped"] and not far else 0.0)
                out = reach - LAG_STAKE_CM - thick_cm / 2.0 - rng.uniform(0.0, 1.2)
                low, high = rng.spawn(1)[0].uniform(*SPLIT_CM, 2)
                split = (low * (start > -149.0), high * (start + long - short < 149.0)) if level == 0 else (0.0, 0.0)
                one = board(rng, long - short + 3.0, thick_cm, tall, (2, 1, 1)[level], split)
                made.append(shapes.moved(one, shapes.turn("x", 90.0 + tilt), np.array([out, up + tall / 2.0, start - 1.5]) / shapes.METRE))
            start += long
        up += tall + rng.uniform(*told["gap_cm"]) * (2.0 if far else 1.0)
    stakes = sorted(rng.choice(3, 3 if far else rng.choice((2, 3)), replace=False))
    for place in stakes:
        tall = min(top + rng.uniform(6.0, 30.0), 214.0)
        stake = log(rng, tall + LAG_STAKE_SUNK_CM - 2.0, LAG_STAKE_CM * rng.uniform(0.85, 1.1), (6, 4, 3)[level])
        made.append(shapes.moved(stake, shapes.turn("x", rng.uniform(-3.0, 3.0)), np.array([reach - LAG_STAKE_CM * 0.56, -LAG_STAKE_SUNK_CM, (place - 1) * 100.0 + rng.uniform(-9.0, 9.0)]) / shapes.METRE))
    return soiled_lagging(spec, made, told, index)


def soiled_lagging(spec, made, told, index):
    boards = toned(np.concatenate(made), [43, index], told["wood"])
    height = boards[..., 1] * shapes.METRE
    coal = told["coal"] * (1.0 - walls.eased(height, 8.0, 75.0))
    boards[..., 10] = np.clip(np.maximum(boards[..., 10], coal), 0.03, 1.0)
    boards[..., 11] = np.clip(boards[..., 11] * told["shade"] * (1.0 - 0.7 * coal), 0.03, 1.0)
    boards[..., 0] = np.minimum(boards[..., 0], spec["rules"]["wall_reach_cm"] / shapes.METRE)
    boards[..., 1] = np.maximum(boards[..., 1], -LAG_STAKE_SUNK_CM / shapes.METRE)
    return {TIMBER: boards}


def dirty_jack(level):
    made = jack.build(level)
    found = {}
    rng = np.random.default_rng([SEED, 23])
    for name, corners in made.items():
        points = corners[..., :3]
        up = points[..., 1] * shapes.METRE
        blots = np.clip(grime.blotches(rng, points, (3.0, 5.0, 8.0, 13.0)), -1.6, 1.6)
        rust = walls.eased(blots + 0.4 * (1.0 - walls.eased(up, 0.0, 30.0)), 0.0, 1.0)
        clean = np.array([0.42, 0.4, 0.38])
        color = clean + (np.array([0.3, 0.17, 0.1]) - clean) * rust[..., None]
        color = color * (1.0 - 0.7 * (1.0 - walls.eased(up + 3.0 * blots, 0.0, 9.0)))[..., None]
        found[name] = np.concatenate([corners[..., :8], np.clip(color, 0.03, 1.0), np.clip(0.9 - 0.8 * rust, 0.1, 1.0)[..., None]], axis=-1)
    return found
