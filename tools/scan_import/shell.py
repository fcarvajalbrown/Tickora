import numpy as np
from scipy.ndimage import gaussian_filter1d

import glb
import shapes
import walls

LEVEL_FADE_CM = 40.0
STEEP = 0.6
CALM_COLUMNS = 0.8
OPEN_WANDER_CM = 10.0
WARP_CM = 9.0
BORDER_PLATE_CM = (14.0, 34.0)
FOOT_WANDER_CM = 11.0
SPOT_FADE_CM = 24.0
BREAK_CM = 7.0
EDGE_FADE_CM = 5.0
STRATA = 2.0
BREAK_CREASE = 48.0


def stations(bands, level):
    knots = bands["knots_cm"]
    parts = zip(knots, knots[1:], bands["rows"][level])
    outer = np.concatenate([np.linspace(near, far, count + 1)[1:] for near, far, count in parts])
    return np.concatenate([-outer[::-1], np.linspace(-knots[0], knots[0], bands["middle"][level] + 1), outer])


def triangle_count(spec, level):
    return 2 * spec["columns"][level] * (len(stations(spec["bands"], level)) - 1)


def field(spec, height, level):
    return walls.depth_field(spec, height, walls.TILE_CM / spec["columns"][level])


def place_of_border(finest):
    return walls.border_place(finest, 0.0, walls.TILE_CM, 0.0)


def ground(spec, index, field, place, level, facing):
    columns = spec["columns"][level]
    spacing = walls.TILE_CM / columns
    along, across = np.meshgrid((np.arange(-1, columns + 2) - columns / 2.0) * spacing, stations(spec["bands"], level) * facing)
    inside = np.abs(walls.TILE_CM / 2.0 - np.abs(along))
    shared = (along + place[0], across + place[1])
    own = walls.posed(walls.pose(index, 0.0, walls.TILE_CM), along, across + walls.TILE_CM / 2.0)
    calm = gaussian_filter1d(field, CALM_COLUMNS * len(field) / columns, axis=1, mode="wrap")
    near_border, far_from_it = walls.sampled(calm, *shared), walls.sampled(field, *own)
    left, right = walls.cuts(near_border[:, 1:-1], far_from_it[:, 1:-1], spacing)
    column = np.arange(-1, columns + 2)[None, :]
    beyond = np.minimum(column - left[:, None], right[:, None] - column)
    part = np.clip((1.0 - beyond) / 2.0, 0.0, 1.0)
    window = walls.eased(inside, 0.0, LEVEL_FADE_CM)
    alike = walls.CUT_FROM_COLUMN * spacing
    own_part = walls.eased(inside, alike, alike + walls.FADE_CM)
    relief = near_border * part + far_from_it * (1.0 - part) - walls.CREVICE_CM * (beyond == 0)
    relief -= near_border[:, 1:2] * (1.0 - window)
    relief += spec["form_cm"] * walls.form(spec["seed"] + index, along, across + walls.WALL_CM / 2.0) * own_part
    return {"along": along, "across": across, "alike": alike, "own_part": own_part, "relief": relief, "beyond": beyond, "shared": shared, "own": own}


def whole(made, height, picture):
    points = np.stack([made["along"], height, made["across"]], axis=-1)
    normals = glb.unit(np.cross(np.gradient(points, axis=0), np.gradient(points, axis=1)))
    corners, (uv,), _ = walls.woven(points[:, 1:-1], normals[:, 1:-1], made["beyond"][:, 1:-1], [{"shared": made["shared"], "own": made["own"]}])
    return {picture: np.concatenate([corners, uv], axis=-1).reshape(-1, 3, 8)}


def floor(spec, piece, field, place, level):
    made = ground(spec, piece["index"], field, place, level, 1.0)
    away = np.abs(made["across"])
    wander = FOOT_WANDER_CM * walls.form(spec["seed"] + 50 + piece["index"], made["along"] * 2.0, made["across"] * 0.5) * made["own_part"]
    toe = np.clip(away - wander, None, spec["bands"]["knots_cm"][-1])
    start, end = piece["raised"]
    raised = start + (end - start) * walls.eased(made["along"], -walls.TILE_CM / 2.0, walls.TILE_CM / 2.0)
    rise = np.interp(toe, spec["bands"]["knots_cm"], spec["rise_cm"]) * raised
    edge = spec["bands"]["knots_cm"][0]
    rough = spec["trodden"] + (1.0 - spec["trodden"]) * walls.eased(away, spec["trodden_to_cm"], edge)
    relief = made["relief"] * rough
    relief = np.where(away < edge, np.minimum(relief, spec["most_in_middle_cm"]), relief)
    height = rise + relief
    return whole(made, np.where(away > edge, np.maximum(height, 0.0), height), spec["picture"])


def plate_levels(spec, piece, along, across, alike):
    rng = np.random.default_rng(spec["seed"] + 100 + piece["index"])
    columns, rows = spec["plates"]
    half = walls.TILE_CM / 2.0
    grid = np.stack(np.meshgrid((np.arange(columns) + 0.5) / columns * 2.0 - 1.0, (np.arange(rows) + 0.5) / rows * 2.0 - 1.0), axis=-1).reshape(-1, 2)
    sites = (grid + rng.uniform(-0.6, 0.6, grid.shape) / np.array([columns, rows])) * half
    steps = np.resize(np.array(spec["steps_cm"], dtype=float), len(sites))
    rng.shuffle(steps)
    warped = [value + WARP_CM * walls.form(spec["seed"] + 200 + piece["index"] * 2 + axis, along * 3.0, across * 3.0) for axis, value in enumerate((along, across))]
    away = np.sqrt(((np.stack(warped, axis=-1)[..., None, :] - sites) ** 2).sum(axis=-1))
    order = np.argsort(away, axis=-1)[..., :2]
    first, second = np.moveaxis(np.take_along_axis(away, order, axis=-1), -1, 0)
    kept = 0.5 + 0.5 * walls.eased(second - first, 0.0, BREAK_CM)
    levels = steps[order[..., 0]] * kept + steps[order[..., 1]] * (1.0 - kept)
    low, high = BORDER_PLATE_CM
    border = low + (high - low) * (walls.form(spec["seed"] + 300 + piece["index"], across * 4.0, across) + 1.0) / 2.0
    start = np.maximum(border, alike)
    return levels * walls.eased(half - np.abs(along), start, start + EDGE_FADE_CM)


def roof(spec, piece, field, place, level):
    made = ground(spec, piece["index"] + 4, field, place, level, -1.0)
    along = made["along"]
    plates = spec["level_cm"] - plate_levels(spec, piece, along, made["across"], made["alike"])
    height = plates - made["relief"]
    if "open_within_cm" in piece:
        limit = piece["open_within_cm"] + OPEN_WANDER_CM * walls.form(spec["seed"] + 500, made["across"] * 3.0, along)
        opened = 1.0 - walls.eased(np.abs(along), limit, limit + EDGE_FADE_CM)
        height += (np.clip(spec["highest_cm"] - 1.5 - made["relief"], spec["highest_cm"] - 2.5, None) - height) * opened
    for cap in spec["caps_cm"]:
        if cap == 0 and ("open_within_cm" in piece or "level_within_cm" in piece):
            continue
        low, high = spec["cap_half_cm"]
        half = low + (high - low) * (walls.form(spec["seed"] + 400 + 10 * piece["index"] + int(cap // 100), made["across"] * 3.0, along) + 1.0) / 2.0
        over = 1.0 - walls.eased(np.abs(along - cap), half - EDGE_FADE_CM, half)
        height += (np.clip(plates, *spec["over_caps_cm"]) - made["relief"] - height) * over
    if "level_within_cm" in piece:
        away = walls.eased(np.hypot(along, made["across"]), piece["level_within_cm"], piece["level_within_cm"] + SPOT_FADE_CM)
        height = spec["level_cm"] + (height - spec["level_cm"]) * away
    height = np.clip(height, spec["lowest_cm"], spec["highest_cm"])
    return {name: broken_edges(corners) for name, corners in whole(made, height, spec["picture"]).items()}


def broken_edges(corners):
    corners = corners.copy()
    rounded = shapes.smooth_normals(corners[..., :3], BREAK_CREASE)
    flat = glb.unit(np.cross(corners[:, 1, :3] - corners[:, 0, :3], corners[:, 2, :3] - corners[:, 0, :3]))
    steep = np.abs(flat[:, 1]) < STEEP
    sideways = np.abs(flat[:, 0]) >= np.abs(flat[:, 2])
    tile = walls.TILE_CM / 100.0
    for chosen, axis in ((steep & sideways, 2), (steep & ~sideways, 0)):
        corners[chosen, :, 6] = corners[chosen][:, :, axis] / tile
        corners[chosen, :, 7] = 1.0 - corners[chosen][:, :, 1] * STRATA / tile
        corners[chosen, :, 3:6] = rounded[chosen]
    return corners
