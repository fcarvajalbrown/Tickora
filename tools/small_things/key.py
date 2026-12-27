import numpy as np

import baking
import field
import glb
import scan_import

CELL = 0.07
LOW, HIGH = (-6.4, -2.4, -0.8), (6.0, 2.6, 0.8)
WIDE = 13.0
BOW = (-4.3, 0.0)


def shape(points):
    bow = field.ring(points, BOW, (1.45, 1.75), 0.34, 0.8)
    shank = field.rod(points, -2.75, 5.2, 0.38, 0.31)
    solid = field.smooth_union(bow, shank, 0.25)
    for at, thick in ((-2.35, 0.56), (-1.95, 0.48)):
        collar = field.rounded_box(np.stack([points[..., 0], np.linalg.norm(points[..., 1:], axis=-1), 0.0 * points[..., 0]], axis=-1), (at, 0.0, 0.0), (0.14, thick, 1.0), 0.09)
        solid = field.smooth_union(solid, collar, 0.08)
    bit = field.rounded_box(points, (3.85, 1.15, 0.0), (0.82, 1.05, 0.2), 0.05)
    for at, half in (((3.55, 2.05, 0.0), (0.13, 0.55, 1.0)), ((4.2, 1.35, 0.0), (0.62, 0.11, 1.0)), ((3.2, 1.0, 0.0), (0.2, 0.12, 1.0))):
        bit = field.carved(bit, field.rounded_box(points, at, half, 0.03), 0.05)
    return field.smooth_union(solid, bit, 0.1)


def eaten(points):
    pits = field.cloud(points, 0.5, 11)
    fine = field.cloud(points, 0.11, 31, 3)
    return shape(points) + 0.05 * np.maximum(pits - 0.5, 0.0) + 0.022 * (fine - 0.5) + 0.05 * np.maximum(fine - 0.66, 0.0)


def laid_out(corners):
    centre = corners[..., :3].mean(axis=1)
    middle = glb.unit(np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3]))
    above = np.where(np.abs(middle[:, 2]) > 0.05, middle[:, 2] > 0, centre[:, 2] > 0)
    across = (corners[..., 0] - LOW[0]) / WIDE + 0.02
    down = (corners[..., 1] - LOW[1]) / WIDE
    side = np.sign(corners[..., 3:6])[..., 1] * np.maximum(0.45 - np.abs(corners[..., 2]), 0.0) * 0.6 / WIDE
    corners[..., 6] = across
    corners[..., 7] = np.where(above[:, None], 0.04 + down + side, 0.94 - down - side)
    return corners


def low_mesh(count):
    points, faces = field.surface(shape, LOW, HIGH, CELL)
    corners = np.zeros((len(faces), 3, 8))
    corners[..., :3] = points[faces]
    corners = scan_import.reduced(corners, count)
    corners[..., 3:6] = field.slope(shape, corners[..., :3], 0.04)
    return laid_out(corners)


def build(entry, sources, out):
    corners = low_mesh(entry["triangles"])
    drawn_at = entry["size"] * 2
    columns, known = baking.texels(corners, drawn_at)
    points, flat = columns[..., :3], glb.unit(columns[..., 3:6])
    for _ in range(3):
        points = points - eaten(points)[..., None] * flat * 0.8
    normal = field.slope(eaten, points, 0.012)
    bumps = baking.tangent_space(normal, columns)
    hollow = np.clip(shape(points + normal * 0.25) / 0.25, 0.0, 1.0)
    edge = np.clip(1.0 + shape(points - normal * 0.16) / 0.16, 0.0, 1.0)
    blotch = field.cloud(points, 1.3, 71)
    grit = field.cloud(points, 0.22, 91)
    rust = np.clip((blotch * 0.75 + grit * 0.45 + 0.55 * (1.0 - hollow) - 0.62) * 5.0, 0.0, 1.0)
    held = np.exp(-(((points[..., 0] - BOW[0]) / 2.2) ** 2))
    worn = np.clip(edge * 1.6 + 0.55 * held * hollow - 0.45 + 0.7 * (grit - 0.5), 0.0, 1.0)
    rust = rust * (1.0 - 0.8 * worn)
    steel = baking.from_three_sides(baking.part_of(sources / entry["iron"], "Color"), points, flat, 9.0)
    orange = baking.from_three_sides(baking.part_of(sources / entry["rust"], "Color"), points, flat, 7.0)
    grey = steel.mean(axis=-1, keepdims=True)
    color = baking.mixed(grey * np.array([0.92, 0.9, 0.88]) * 0.95, orange * np.array([0.95, 0.85, 0.8]), rust)
    color = baking.mixed(color, np.broadcast_to(np.array([0.62, 0.59, 0.55]), color.shape) * (0.8 + 0.4 * grit[..., None]), worn * 0.75)
    color = color * (0.45 + 0.55 * hollow[..., None])
    rough = baking.mixed(baking.mixed(0.58 + 0.3 * (grit - 0.5), 0.9, rust), 0.36 + 0.3 * (grit - 0.4), worn)
    metal = np.clip(entry["metal"] * (1.0 - rust), 0.0, 1.0)
    size = entry["size"]
    small = [shrunk(baking.spread(values, known), size) for values in (color, hollow, rough, metal, bumps)]
    baking.put(out, entry["material"], small[0], small[1], small[2], small[3], glb.unit(small[4]), {})
    corners[..., 2] -= corners[..., 2].min()
    baking.put_mesh(out, "key", entry["material"], standing(corners / np.array([100.0] * 3 + [1.0] * 5)))


def shrunk(values, size):
    step = len(values) // size
    return values.reshape(size, step, size, step, *values.shape[2:]).mean(axis=(1, 3))


def standing(corners):
    turned = corners.copy()
    for start in (0, 3):
        turned[..., start + 1] = corners[..., start + 2]
        turned[..., start + 2] = -corners[..., start + 1]
    return turned
