import json
import math
import zlib

import numpy as np

FACES = {"up": 1.0, "down": -1.0}
WITHIN = math.cos(math.radians(45.0))
TURNED_AWAY = 0.17
DEEP_M = 0.16
LIFT_M = 0.0015
LIFT_EACH_M = 0.0003
TRIES = 30
MEMBERS = {"name", "material", "on", "faces", "height", "each_square_metre", "near", "one_for_each", "apart", "width", "ratio", "turn", "opacity", "cell", "order", "hangs"}
CLUSTER_M = 0.09


def unit(vectors):
    return vectors / np.maximum(np.linalg.norm(vectors, axis=-1, keepdims=True), 1e-12)


def rules_of(path):
    told = json.loads(path.read_text(encoding="utf-8"))
    for rule in told["rules"]:
        unknown = set(rule) - MEMBERS
        if unknown:
            raise ValueError(f"{path.name}, rule {rule.get('name')!r}: unknown members {sorted(unknown)}")
    return told["rules"]


def soup(points, normals, names):
    face = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
    return {"points": points, "normals": normals, "names": np.asarray(names), "face": unit(face), "size": np.linalg.norm(face, axis=1) / 2.0}


def axes(facing, turn=0.0):
    facing = unit(np.asarray(facing, dtype=float))
    above = np.array([1.0, 0.0, 0.0]) if abs(facing[2]) > 0.9 else np.array([0.0, 0.0, 1.0])
    up = unit(above - facing * (above @ facing))
    right = np.cross(up, facing)
    c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
    return right * c + up * s, up * c - right * s, facing


def fitting(scene, rule):
    fit = np.isin(scene["names"], rule["on"]) if "on" in rule else np.ones(len(scene["names"]), dtype=bool)
    faces = rule.get("faces", "any")
    if faces in FACES:
        fit &= scene["face"][:, 2] * FACES[faces] > WITHIN
    elif faces == "side":
        fit &= np.abs(scene["face"][:, 2]) < WITHIN
    return fit


def spot(scene, at, rng):
    a, b = rng.random(2)
    a, b = (1.0 - a, 1.0 - b) if a + b > 1.0 else (a, b)
    weights = np.array([1.0 - a - b, a, b])
    return weights @ scene["points"][at], unit(weights @ scene["normals"][at])


def stain(rule, rng, centre, facing, cells):
    width = rng.uniform(*rule["width"]) / 100.0
    height = width * rule.get("ratio", 1.0)
    turn = rng.uniform(*rule.get("turn", (0.0, 360.0)))
    if rule.get("hangs"):
        centre = centre - axes(facing, turn)[1] * height * 0.42
    return {
        "material": rule["material"], "on": rule.get("on"), "centre": centre, "facing": facing, "turn": turn, "width": width, "height": height,
        "opacity": rng.uniform(*rule.get("opacity", (1.0, 1.0))), "cell": rule.get("cell", int(rng.integers(cells))), "order": rule.get("order", 0),
    }


def spread(scene, rule, rng, cells):
    fit = np.flatnonzero(fitting(scene, rule))
    heights = scene["points"][fit][..., 2] * 100.0
    low, high = rule.get("height", (-math.inf, math.inf))
    fit = fit[(heights.max(axis=1) >= low) & (heights.min(axis=1) <= high)]
    if not len(fit):
        return []
    shares = scene["size"][fit]
    middles = scene["points"][fit][..., 2].mean(axis=1) * 100.0
    wanted = max(1, round(rule["each_square_metre"] * float(shares[(middles >= low) & (middles <= high)].sum())))
    apart = rule.get("apart", sum(rule["width"]) / 4.0) / 100.0
    found = []
    for at in rng.choice(fit, wanted * TRIES, p=shares / shares.sum()):
        centre, facing = spot(scene, at, rng)
        if not low <= centre[2] * 100.0 <= high:
            continue
        if any(np.linalg.norm(centre - other["at"]) < apart for other in found):
            continue
        found.append({**stain(rule, rng, centre, facing, cells), "at": centre})
        if len(found) == wanted:
            break
    return found


def beside(scene, rule, rng, cells, anchors):
    fit = np.flatnonzero(fitting(scene, rule))
    found = []
    for anchor in anchors.get(rule["near"]["kind"], []):
        away = np.linalg.norm(scene["points"][fit].mean(axis=1) - anchor, axis=1)
        if not len(away) or away.min() > rule["near"]["within"] / 100.0:
            continue
        at = fit[int(away.argmin())]
        facing = unit(scene["normals"][at].mean(axis=0))
        centre = np.asarray(anchor) - facing * float((np.asarray(anchor) - scene["points"][at].mean(axis=0)) @ facing)
        found.append({**stain(rule, rng, centre, facing, cells), "at": centre})
    return found


def reach(stain):
    return math.hypot(stain["width"], stain["height"], 2.0 * DEEP_M) / 2.0


def layered(found):
    for index, one in enumerate(found):
        under = [other["layer"] for other in found[:index] if np.linalg.norm(one["centre"] - other["centre"]) < reach(one) + reach(other)]
        one["layer"] = 1 + max(under, default=-1)
    return found


def placed(scene, rules, cells, anchors, seed=0):
    found = []
    for rule in rules:
        rng = np.random.default_rng([seed, zlib.crc32(rule["name"].encode())])
        make = beside if rule.get("one_for_each") else spread
        given = (scene, rule, rng, cells[rule["material"]]) + ((anchors,) if make is beside else ())
        made = make(*given)
        print(f"{rule['name']}: {len(made)} stains", flush=True)
        found += made
    return layered(sorted(found, key=lambda one: one["order"]))


def clipped(ring, axis, limit, above):
    side = (ring[:, axis] - limit) * (1.0 if above else -1.0)
    kept = []
    for index in range(len(ring)):
        here, there, a, b = ring[index], ring[(index + 1) % len(ring)], side[index], side[(index + 1) % len(ring)]
        if a >= 0.0:
            kept.append(here)
        if (a >= 0.0) != (b >= 0.0):
            kept.append(here + (there - here) * (a / (a - b)))
    return np.array(kept).reshape(-1, ring.shape[1])


def cut(scene, stain):
    right, up, facing = axes(stain["facing"], stain["turn"])
    fit = scene["face"] @ facing > TURNED_AWAY
    if stain["on"]:
        fit &= np.isin(scene["names"], stain["on"])
    away = scene["points"] - stain["centre"]
    local = np.stack([away @ right / stain["width"] + 0.5, away @ up / stain["height"] + 0.5, away @ facing / DEEP_M], axis=-1)
    limits = ((0, 0.0, 1.0), (1, 0.0, 1.0), (2, -1.0, 1.0))
    for axis, low, high in limits:
        fit &= (local[..., axis].max(axis=1) > low) & (local[..., axis].min(axis=1) < high)
    lift = LIFT_M + LIFT_EACH_M * stain.get("layer", 0)
    corners, places = [], []
    for at in np.flatnonzero(fit):
        ring = np.concatenate([local[at], scene["points"][at] + scene["normals"][at] * lift], axis=1)
        for axis, low, high in limits:
            for limit, above in ((low, True), (high, False)):
                if len(ring):
                    ring = clipped(ring, axis, limit, above)
        for index in range(1, len(ring) - 1):
            fan = ring[[0, index, index + 1]]
            corners.append(fan[:, 3:6])
            places.append(fan[:, :2])
    return np.array(corners).reshape(-1, 3, 3), np.array(places).reshape(-1, 3, 2)


def in_cell(places, cell, cells):
    column, row = cell % cells[0], cell // cells[0]
    return np.stack([(column + places[..., 0]) / cells[0], 1.0 - (row + 1.0 - places[..., 1]) / cells[1]], axis=-1)


def clusters(points):
    middles = []
    for point in points:
        if all(np.linalg.norm(point - middle) > CLUSTER_M for middle in middles):
            middles.append(point)
    return middles
