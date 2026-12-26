import argparse
import math
import statistics
from pathlib import Path

import look_budget

ROWS, COLUMNS = 6, 10
WIDTH, HEIGHT = 1920, 1080
EYE_CM = 170.0
ROOF_CM = 230.0
LAMP_CM = 190.0
LAMPS_LIT = 9
EDGE_SHARE = 0.55
WHOLE_QUAD = 4.0
FOCAL = WIDTH / 2 / math.tan(math.radians(look_budget.HALF_VIEW_DEG))
MATERIALS = {"wall": 4, "roof": 1, "floor": 1, "bank": 1, "set": 2, "things": 1, "stains": 2, "landmark": 4, "lamp": 2}
THINGS_IN_A_TILE = 8
LOADS = ("lamps", "reached", "quads", "tiles", "draws", "shared", "seen", "lantern", "lamp")


def hit(mine, eye, yaw, across, up):
    ahead, right = math.cos(yaw), math.sin(yaw)
    step = (-ahead + across * right, right + across * ahead)
    row, column = round(eye[0]), round(eye[1])
    level = up * look_budget.TILE_CM
    flat = (ROOF_CM - EYE_CM if up > 0 else -EYE_CM) / level if up else math.inf
    while True:
        sides = []
        for place, along, way in ((row, step[0], 0), (column, step[1], 1)):
            if along:
                edge = place + (0.5 if along > 0 else -0.5)
                sides.append(((edge - eye[way]) / along, way, along > 0))
        reach, way, forward = min(sides)
        if reach >= flat:
            return flat, "flat"
        turn = 1 if forward else -1
        row, column = (row + turn, column) if way == 0 else (row, column + turn)
        if not (0 <= row < len(mine.layout) and 0 <= column < len(mine.layout[0])) or mine.rock((row, column)):
            return reach, ("wall", way)


def shaded_for_one(triangle_cm2, distance_cm, slant):
    side = math.sqrt(2 * triangle_cm2) * FOCAL / distance_cm
    wide, high = side * max(slant, 0.01), side
    edge = wide + high + math.hypot(wide, high)
    return min(WHOLE_QUAD, 1 + EDGE_SHARE * edge / (wide * high / 2))


def picture(mine, eye, yaw, lamps):
    turned = math.radians(yaw)
    reached, shaded = [], []
    for column in range(COLUMNS):
        across = (2 * (column + 0.5) / COLUMNS - 1) * WIDTH / 2 / FOCAL
        for row in range(ROWS):
            up = (1 - 2 * (row + 0.5) / ROWS) * HEIGHT / 2 / FOCAL
            depth, kind = hit(mine, eye, turned, across, up)
            step = (-math.cos(turned) + across * math.sin(turned), math.sin(turned) + across * math.cos(turned))
            at = (eye[0] + step[0] * depth, eye[1] + step[1] * depth)
            high = EYE_CM + up * depth * look_budget.TILE_CM
            long = math.sqrt(1 + across * across + up * up)
            distance = depth * long * look_budget.TILE_CM
            detail = look_budget.level(distance, mine.levels)
            detail = len(mine.levels) - 1 if detail is None else detail
            if kind == "flat":
                part = "roof" if up > 0 else "floor"
                each = look_budget.TILE_CM**2 / mine.budget["tile_triangles"][part][detail]
                slant = abs(up) / long
            else:
                each = look_budget.TILE_CM * ROOF_CM / mine.triangles["look_wall_shale_low"][detail]
                slant = abs(step[kind[1]]) / long
            shaded.append(shaded_for_one(each, depth * look_budget.TILE_CM, slant))
            reached.append(sum(math.hypot(math.dist(at, lamp) * look_budget.TILE_CM, high - LAMP_CM) < look_budget.LAMP_REACH_CM for lamp in lamps))
    return statistics.mean(reached), statistics.mean(shaded)


def draws(mine, eye, tiles):
    alone, shared = 0, set()
    for tile in tiles:
        detail = look_budget.level(math.dist(eye, tile) * look_budget.TILE_CM, mine.levels)
        place = mine.places[mine.map[tile[0]][tile[1]]]
        faces = sum(mine.rock((tile[0] + down, tile[1] + right)) for down, right in look_budget.SIDES)
        number = tile[0] * 31 + tile[1] * 17
        variants = mine.budget["shared_variants"]
        parts = [("wall", place["wall"], (number + face) % 12) for face in range(faces)]
        parts += [("bank", "", (number + face) % variants["bank"]) for face in range(faces)]
        parts += [("roof", "", number % variants["roof"]), ("floor", "", number % variants["floor"])]
        parts += [("set", place["sets"][at % len(place["sets"])], at % 2) for at in range(mine.sets(tile))]
        if detail < 2:
            parts += [("things", place["id"], at) for at in range(THINGS_IN_A_TILE)]
        parts += [("landmark", tile, 0)] if tile in mine.landmarks else []
        parts += [("lamp", "", 0)] if mine.layout[tile[0]][tile[1]] == look_budget.LAMP else []
        parts += [("stains", tile, 0)]
        alone += sum(MATERIALS[kind] for kind, _, _ in parts)
        shared |= {(kind, name, variant, detail, layer) for kind, name, variant in parts for layer in range(MATERIALS[kind])}
    return alone, len(shared)


def loads(mine, every):
    found, sights = [], {}
    for view in look_budget.views(mine)[::every]:
        eye, yaw = view["eye"], view["yaw"]
        if eye not in sights:
            sights[eye] = mine.in_sight(eye)
        sight = sights[eye]
        lamps = sorted((tile for tile in sight if mine.layout[tile[0]][tile[1]] == look_budget.LAMP), key=lambda tile: math.dist(eye, tile))[:LAMPS_LIT]
        shown = [tile for tile in sight if look_budget.looks_at(eye, tile, yaw)]
        reached, quads = picture(mine, eye, yaw, lamps)
        alone, shared = draws(mine, eye, shown)
        found.append({**view, "lamps": len(lamps), "reached": reached, "quads": quads, "tiles": len(shown), "draws": alone, "shared": shared})
    return found


def main():
    parser = argparse.ArgumentParser(description="Counts what each pass of a frame of the planned mine has to do: lamps, lamps that reach a pixel, pixels shaded for one seen, draws and triangles.")
    parser.add_argument("--root", type=Path, default=look_budget.ROOT)
    parser.add_argument("--every", type=int, default=3, help="look at one view of so many")
    args = parser.parse_args()
    mine = look_budget.Mine(args.root)
    found = loads(mine, args.every)
    print(f"{len(found)} views")
    print(f"{'':10}{'median':>12}{'95 of 100':>12}{'most':>12}")
    for load in LOADS:
        values = sorted(view[load] for view in found)
        shown = [values[len(values) // 2], values[len(values) * 95 // 100], values[-1]]
        print(f"{load:10}" + "".join(f"{value:12,.2f}" if isinstance(value, float) else f"{value:12,}" for value in shown))


if __name__ == "__main__":
    main()
