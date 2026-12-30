import argparse
import json
import math
import struct
import sys
from pathlib import Path

SIDES = ((-1, 0), (0, 1), (1, 0), (0, -1))
CORNERS = ((-1, 1), (1, 1), (1, -1), (-1, -1))
ROCK = "#"
LAMP = "o"
LINE = "look_line_"
WEAK = "wP"
GOLDEN = 0.6180339887
HALF_CM = 150.0
POST_OUT_CM = 131.0
CAP_TOP_CM = 215.0
LAMP_CM = 220.0
UNLIKE_ROUND_A_TILE = (0, 1, 2, 1)
LETTERS = "abcdefghijklmnopqrstuvwxyz"


def letter(index):
    return LETTERS[index]


def chance(*key):
    value = 0x9E3779B97F4A7C15
    for part in key:
        value = ((value ^ (int(part) + 0x9E3779B97F4A7C15)) * 0xBF58476D1CE4E5B9) & 0xFFFFFFFFFFFFFFFF
        value ^= value >> 29
    return value


def blocks(path):
    found, block = [], []
    for line in path.read_text(encoding="utf-8").splitlines():
        if line.strip():
            block.append(line)
        elif block:
            found.append(block)
            block = []
    return found + ([block] if block else [])


class Mine:
    def __init__(self, spec, root):
        self.spec = spec
        self.grid = blocks(root / spec["layout"])[0]
        self.map = blocks(root / spec["map"])[0]
        self.told = {place["letter"]: place for place in json.loads((root / spec["places"]).read_text(encoding="utf-8"))["places"]}
        self.tiles = [(row, column) for row in range(1, 21) for column in range(len(self.grid[row])) if self.open((row, column)) and self.letter((row, column)) in spec["place"]]
        self.runs = {letter_: sorted(tile for tile in self.tiles if self.letter(tile) == letter_) for letter_ in spec["place"]}

    def cell(self, tile):
        row, column = tile
        inside = 0 <= row < len(self.grid) and 0 <= column < len(self.grid[row])
        return self.grid[row][column] if inside else ROCK

    def open(self, tile):
        return self.cell(tile) != ROCK

    def letter(self, tile):
        row, column = tile
        return self.map[row][column] if 0 <= row < len(self.map) and 0 <= column < len(self.map[row]) else ROCK

    def rock_sides(self, tile):
        return tuple(not self.open((tile[0] + row, tile[1] + column)) for row, column in SIDES)

    def rock_corners(self, tile):
        sides = self.rock_sides(tile)
        corners = []
        for index, (row, column) in enumerate(CORNERS):
            beside = sides[index] or sides[(index + 1) % 4]
            corners.append(not beside and not self.open((tile[0] + row, tile[1] + column)))
        return tuple(corners)

    def straight(self, tile):
        return self.rock_sides(tile) in ((False, True, False, True), (True, False, True, False))

    def lamp(self, tile):
        return self.cell(tile) == LAMP

    def place(self, tile):
        return self.spec["place"][self.letter(tile)]


def turned(values, quarter):
    return tuple(values[(index - quarter) % 4] for index in range(4))


def fitted(sides, corners):
    found = min((turned(sides, -quarter), turned(corners, -quarter), quarter) for quarter in range(4))
    return found[0], found[1], found[2] * 90.0


def key_of(sides, corners):
    return "".join(str(int(value)) for value in sides) + "_" + "".join(str(int(value)) for value in corners)


def shapes_of(mine):
    return sorted({key_of(*fitted(mine.rock_sides(tile), mine.rock_corners(tile))[:2]) for tile in mine.tiles})


def variants(spec, key):
    counts = spec["floors"]["variants"]
    return counts.get(key.split("_")[0], counts["other"])


def floor_of(mine, tile):
    sides, corners, yaw = fitted(mine.rock_sides(tile), mine.rock_corners(tile))
    key = key_of(sides, corners)
    standing = mine.spec["floors"].get("standing", {})
    wet = standing["floor"] if f"{tile[0]},{tile[1]}" in standing.get("tiles", []) else mine.place(tile)["floor"]
    index = (tile[0] + 3 * tile[1]) % variants(mine.spec, key)
    return [f"look_floor_{wet}_{key}_{letter(index)}", 0.0, 0.0, 0.0, yaw]


def roof_level(mine, tile):
    place, told = mine.place(tile), mine.told[mine.letter(tile)]
    fit = place["roof_fit"] if mine.straight(tile) else "open"
    fits = mine.spec["roofs"]["fits"]
    low, high = told["roof_cm"]
    if fit != "open":
        return fit, float(fits[fit]["level_cm"])
    low = max(low, CAP_TOP_CM + 7.0 - fits["open"]["lowest_cm"])
    high = max(high, low)
    if mine.lamp(tile):
        return fit, float(min(max(LAMP_CM, low), high))
    step = chance(tile[0] // 2, tile[1] // 2, ord(mine.letter(tile))) % 3
    return fit, low + (high - low) * step / 2.0


def roof_of(mine, tile):
    fit, level = roof_level(mine, tile)
    kind = mine.place(tile)["roof"]
    sides, _, yaw = fitted(mine.rock_sides(tile), (False,) * 4)
    key = "".join(str(int(value)) for value in sides)
    counts = mine.spec["roofs"]["variants"]
    along = tile[0] if not mine.rock_sides(tile)[0] else tile[1]
    index = (along + 2 * (tile[0] + tile[1])) % counts["run" if fit != "open" else "open"]
    return [f"look_roof_{kind}_{fit}_{key}_{'lamp' if mine.lamp(tile) else letter(index)}", 0.0, 0.0, level, yaw], level


def wall_kind(mine, tile):
    kinds = mine.place(tile)["walls"]
    run = mine.runs[mine.letter(tile)]
    return kinds[min(len(kinds) - 1, run.index(tile) * len(kinds) // len(run))]


def special(mine, tile, side):
    for kind, places in mine.spec["special"]["walls"].items():
        if [tile[0], tile[1], side] in places:
            return kind
    return None


def walls_of(mine, tile, level):
    entry = mine.spec["walls"]
    order = entry["order"]
    found = []
    for side, rock in enumerate(mine.rock_sides(tile)):
        if not rock:
            continue
        row, column = SIDES[side]
        at = [-row * HALF_CM, column * HALF_CM]
        yaw = (side * 90.0 + 180.0) % 360.0
        lagged = mine.spec.get("lagging", {}).get("place", {}).get(mine.letter(tile))
        lagged = lagged if lagged and mine.straight(tile) and chance(tile[0], tile[1], side, 43) % 100 < lagged["share"] else None
        kind = mine.spec["lagging"]["styles"][lagged["style"]].get("wall", wall_kind(mine, tile)) if lagged else wall_kind(mine, tile)
        index = (order["row"] * tile[0] + order["column"] * tile[1] + order["side"] * side) % entry["pieces"]
        dense = special(mine, tile, side)
        name = f"look_rock_{dense}_{letter(index % 2)}" if dense else f"look_wall_{kind}_{letter(index)}"
        found.append([name, *at, 0.0, yaw])
        if level > entry["upper"]["above_roof_cm"] and "made" not in entry["kinds"][kind]:
            found.append([f"look_wall_{kind}_top_{letter(index % 3)}", *at, float(entry["upper"]["from_cm"]), yaw])
        if lagged and not dense:
            found.append([f"look_lagging_{lagged['style']}_{letter(chance(tile[0], tile[1], side, 47) % mine.spec['lagging']['variants'])}", *at, 0.0, yaw])
        if side == line_side(mine, tile):
            found.append([f"look_line_{letter(chance(tile[0], tile[1], 53) % mine.spec['line']['variants'])}", *at, 0.0, yaw])
    return found


def line_side(mine, tile):
    told = mine.spec.get("line", {})
    if mine.letter(tile) not in told.get("places", ""):
        return None
    rock = mine.rock_sides(tile)
    return next((side for side in told["sides"] if rock[side]), None)


def nudged(mine, tile, step, yaw):
    told = mine.spec["timber"].get("nudge")
    if not told or mine.letter(tile) in told["not_in"]:
        return yaw
    roll = chance(tile[0], tile[1], step + 1, 67) % 2001 / 1000.0 - 1.0
    return round((yaw + roll * told["yaw_deg"]) % 360.0, 1)


def at_a_pool(mine, tile):
    told = mine.spec["timber"].get("pools")
    return bool(told) and mine.lamp(tile) and mine.letter(tile) not in told["not_in"]


def combos(spec, kinds):
    timber = spec["timber"]
    failed = [(kind, index, turn) for kind in kinds if kind in timber["failed"] for index in range(timber["kinds"][kind]["variants"]) for turn in (0, 1)]
    whole = [(kind, index, turn) for kind in kinds if kind not in timber["failed"] for index in range(timber["kinds"][kind]["variants"]) for turn in (0, 1)]
    spread = lambda rows: [row for _, row in sorted(((at * GOLDEN) % 1.0, row) for at, row in enumerate(rows))]
    failed, whole = spread(failed), spread(whole)
    if not whole:
        return failed
    every = timber["failed_every"]
    found, taken = [], 0
    for at, row in enumerate(whole):
        found.append(row)
        if taken < len(failed) and at % (every - 1) == every - 2:
            found.append(failed[taken])
            taken += 1
    return found + failed[taken:]


def stands(mine, tile):
    timber = mine.spec["timber"]
    ways = timber["stand"]["close" if mine.letter(tile) in timber["close_in"] else "loose"]
    return ways[chance(tile[0], tile[1], 37) % len(ways)]


def lines_of(mine):
    found = {}
    for tile in mine.tiles:
        if mine.straight(tile):
            north = not mine.rock_sides(tile)[0]
            found.setdefault(("column", tile[1]) if north else ("row", tile[0]), []).append(tile)
    return {line: sorted(tiles, key=lambda tile: -tile[0] if line[0] == "column" else tile[1]) for line, tiles in sorted(found.items())}


def all_sets(mine, levels):
    window = mine.spec["rules"]["unlike_in_a_row"] - 1
    spacing = mine.spec["timber"]["spacing_cm"]
    packing = mine.spec["timber"]["packing"]["heights_cm"]
    found = {tile: [] for tile in mine.tiles}
    for (way, _), tiles in lines_of(mine).items():
        north = way == "column"
        yaw = 0.0 if north else 90.0
        before, taken = [], {}
        for tile in tiles:
            place = mine.letter(tile)
            order = combos(mine.spec, mine.place(tile)["sets"])
            mended = combos(mine.spec, mine.spec["timber"]["pools"]["kinds"]) if at_a_pool(mine, tile) else None
            for step in stands(mine, tile) if mended is None else (-1, 1):
                if step == 0 and (mine.lamp(tile) or mine.cell(tile) in WEAK):
                    continue
                if mended is None:
                    at = taken.get(place, chance(ord(place), 3) % len(order))
                    while order[at % len(order)] in before[-window:] and at - taken.get(place, at) < len(order):
                        at += 1
                    taken[place] = at + 1
                    kind, index, turn = order[at % len(order)]
                else:
                    at = chance(tile[0], tile[1], step + 1, 41) % len(mended)
                    while mended[at % len(mended)] in before[-window:] and at < 3 * len(mended):
                        at += 1
                    kind, index, turn = mended[at % len(mended)]
                before.append((kind, index, turn))
                where = [step * spacing, 0.0] if north else [0.0, step * spacing]
                set_yaw = nudged(mine, tile, step, (yaw + 180.0 * turn) % 360.0)
                found[tile].append([f"look_set_{kind}_{letter(index)}", *where, 0.0, set_yaw])
                gap = levels[tile] - CAP_TOP_CM - 6.0
                fitting = [height for height in packing if height <= gap]
                if fitting:
                    pick = chance(tile[0], tile[1], step + 1, 13)
                    found[tile].append([f"look_packing_{fitting[-1]}_{letter(pick % 2)}", *where, CAP_TOP_CM, round((set_yaw + 180.0 * turn + 180.0 * (pick >> 1 & 1)) % 360.0, 1)])
    return found


def quoins_of(mine, tile):
    found = []
    count = mine.spec["timber"]["quoin"]["variants"]
    first = chance(tile[0], tile[1], 17)
    for index, rock in enumerate(mine.rock_corners(tile)):
        if not rock:
            continue
        row, column = CORNERS[index]
        found.append([f"look_quoin_{letter((first + UNLIKE_ROUND_A_TILE[index]) % count)}", -row * POST_OUT_CM, column * POST_OUT_CM, 0.0, (45.0 + 90.0 * index + 180.0) % 360.0])
    return found


def heaps_of(mine, tile):
    sides = mine.rock_sides(tile)
    if sum(sides) != 3:
        return []
    side = (sides.index(False) + 2) % 4
    row, column = SIDES[side]
    pick = chance(tile[0], tile[1], 19) % mine.spec["falls"]["heap"]["variants"]
    return [[f"look_heap_{letter(pick)}", -row * HALF_CM, column * HALF_CM, 0.0, (side * 90.0 + 180.0) % 360.0]]


def steps_of(mine, tile, level, levels):
    found = []
    heights = mine.spec["roofs"]["steps_cm"]
    for side, (row, column) in enumerate(SIDES):
        other = (tile[0] + row, tile[1] + column)
        drop = level - levels.get(other, level)
        if drop < 6.0:
            continue
        height = next((value for value in heights if value >= drop), heights[-1])
        pick = chance(tile[0], tile[1], side, 23) % 2
        found.append([f"look_roof_step_{height}_{letter(pick)}", -row * HALF_CM, column * HALF_CM, level - drop, (side * 90.0 + 180.0) % 360.0])
    return found


def rock_kind(name):
    return name.split("_", 2)[2].rsplit("_", 1)[0]


def family(spec, name):
    kind = spec["walls"]["kinds"][rock_kind(name)]
    return kind["material"], kind.get("coal_top_cm"), name.startswith("look_rock_")


def of_loose_rock(spec, name):
    kind = spec["walls"]["kinds"][rock_kind(name)]
    return "made" not in kind and kind["paint"] != "brick"


def walls_by_side(mine):
    return {(tile, side): name for tile in mine.tiles for side, name in named_walls(mine, tile)}


def named_walls(mine, tile):
    names = iter(piece[0] for piece in walls_of(mine, tile, 0.0) if piece[0].startswith(("look_wall_", "look_rock_")))
    return [(side, next(names)) for side, rock in enumerate(mine.rock_sides(tile)) if rock]


def outer_corners(mine, seen):
    found = {}
    for (tile, side), name in seen.items():
        for step in (1, 3):
            ahead = (side + step) % 4
            past = (tile[0] + SIDES[ahead][0], tile[1] + SIDES[ahead][1])
            if mine.open(past) and mine.open((past[0] + SIDES[side][0], past[1] + SIDES[side][1])):
                found.setdefault((past, side if step == 3 else (side + 3) % 4), []).append((tile, name))
    return found


def before_the_joints(tiles):
    places = {(key, tuple(piece[1:3])) for key, pieces in tiles.items() for piece in pieces if piece[0].startswith("look_joint_out_")}
    corners = set()
    for key, (ahead, right) in places:
        row, column = map(int, key.split(","))
        corners.add((round(ahead - row * 2.0 * HALF_CM), round(right + column * 2.0 * HALF_CM)))
    for key, pieces in tiles.items():
        row, column = map(int, key.split(","))
        for piece in pieces:
            if not piece[0].startswith(LINE):
                continue
            yaw = math.radians(piece[4])
            ends = ""
            for way, named in ((-1.0, "start"), (1.0, "stop")):
                ahead = piece[1] - way * HALF_CM * math.sin(yaw) - row * 2.0 * HALF_CM
                right = piece[2] + way * HALF_CM * math.cos(yaw) + column * 2.0 * HALF_CM
                ends += named if (round(ahead), round(right)) in corners else ""
            if ends:
                piece[0] = f"{LINE}{ends}_{piece[0].removeprefix(LINE)}"


def outer_joints(mine, seen):
    found = {}
    for (past, corner), faces in sorted(outer_corners(mine, seen).items()):
        rocks = [name for _, name in sorted(faces) if of_loose_rock(mine.spec, name)]
        if not rocks:
            continue
        tile = past if past in mine.tiles else min(faces)[0]
        row, column = CORNERS[corner]
        pick = (past[0] + past[1] + corner) % mine.spec["joints"]["variants"]
        at = [(tile[0] - past[0]) * 2.0 * HALF_CM - row * HALF_CM, (past[1] - tile[1]) * 2.0 * HALF_CM + column * HALF_CM]
        found.setdefault(tile, []).append([f"look_joint_out_{rock_kind(rocks[0])}_{letter(pick)}", *at, 0.0, (corner * 90.0 + 180.0) % 360.0])
    return found


def joints_of(mine, tile, seen):
    found = []
    for side in range(4):
        here = seen.get((tile, side))
        if here is None:
            continue
        right = (side + 1) % 4
        way, there = "in", seen.get((tile, right))
        if there is None:
            beside = (tile[0] + SIDES[right][0], tile[1] + SIDES[right][1])
            way, there = "line", seen.get((beside, side))
            if there is None or family(mine.spec, here) == family(mine.spec, there):
                continue
        rocks = [name for name in (here, there) if of_loose_rock(mine.spec, name)]
        if not rocks:
            continue
        row, column = CORNERS[side]
        pick = (tile[0] + tile[1] + side) % mine.spec["joints"]["variants"]
        found.append([f"look_joint_{way}_{rock_kind(rocks[0])}_{letter(pick)}", -row * HALF_CM, column * HALF_CM, 0.0, (side * 90.0 + 180.0) % 360.0])
    return found


def plates_of(mine, tile):
    if not mine.place(tile).get("plates") or not mine.straight(tile):
        return []
    found = []
    sides = mine.rock_sides(tile)
    for side in (index for index, rock in enumerate(sides) if rock):
        pick = chance(tile[0], tile[1], side, 29)
        if pick % 3 == 0:
            continue
        row, column = SIDES[side]
        along = (50.0, -50.0)[pick >> 2 & 1]
        at = [-row * HALF_CM + (along if row == 0 else 0.0), column * HALF_CM + (along if column == 0 else 0.0)]
        name = f"look_shale_lean_{letter((pick >> 3) % 3)}" if pick % 3 == 1 else f"look_shale_fallen_{letter((pick >> 3) % 2)}"
        found.append([name, *at, 0.0, (side * 90.0 + 180.0) % 360.0])
    return found


def seen_from(mine, tile, reach):
    found = {tile}
    for row, column in SIDES:
        for step in range(1, reach + 1):
            ahead = (tile[0] + row * step, tile[1] + column * step)
            if not mine.open(ahead):
                break
            found.add(ahead)
            beside = [(ahead[0] + column, ahead[1] + row), (ahead[0] - column, ahead[1] - row)]
            found.update(other for other in beside if step < reach and mine.open(other))
    return found


def bare(mine, starts=("",)):
    told = mine.spec["left"]
    used = {(row, column) for name, (row, column, _) in told["places"].items() if name.startswith(tuple(starts))}
    used |= {tuple(tile) for tile in told["seen_elsewhere"]}
    return [tile for tile in mine.tiles if not used & seen_from(mine, tile, told["seen_within_tiles"])]


def left_on(spec, tile):
    found = []
    for name, (row, column, side) in spec.get("left", {}).get("places", {}).items():
        if (row, column) == tile:
            ahead, right = SIDES[side]
            found.append([name, -ahead * HALF_CM, right * HALF_CM, 0.0, (side * 90.0 + 180.0) % 360.0])
    return found


def in_hollows(mine):
    told = mine.spec["left"]
    return [name for name, place in told["places"].items() if place in told["hollows"]["walls"]]


def cleared(mine):
    told = mine.spec.get("left", {})
    found = {}
    for row, column, side in told.get("places", {}).values():
        found.setdefault((row, column), set()).add(side)
    for tile in mine.tiles:
        if mine.letter(tile) in told.get("cleared_roads", ""):
            found.setdefault(tile, set()).update(side for side, rock in enumerate(mine.rock_sides(tile)) if rock)
    return {f"{row},{column}": sorted(sides) for (row, column), sides in sorted(found.items()) if sides}


def kept_bare(table, name):
    found = set()
    for tile, sides in table["cleared"].items():
        for piece in table["tiles"][tile]:
            if piece[0] == name:
                found.update((side - int(piece[4] // 90)) % 4 for side in sides)
    return sorted(found)


def cable_yaw(mine, tile):
    north, east, south, west = (not mine.open((tile[0] + row, tile[1] + column)) for row, column in ((-1, 0), (0, 1), (1, 0), (0, -1)))
    if east and not (north and south and west):
        return 0.0
    if south:
        return 90.0
    if west:
        return 180.0
    return 270.0 if north else 0.0


def laid(spec, root):
    mine = Mine(spec, root)
    hung = spec["hung"]
    roofs = {tile: roof_of(mine, tile) for tile in mine.tiles}
    levels = {tile: level for tile, (_, level) in roofs.items()}
    sets = all_sets(mine, levels)
    tiles, fallen = {}, {}
    for tile in mine.tiles:
        roof, level = roofs[tile]
        pieces = [floor_of(mine, tile), roof, *walls_of(mine, tile, level), *sets[tile], *quoins_of(mine, tile), *heaps_of(mine, tile), *steps_of(mine, tile, level, levels), *plates_of(mine, tile)]
        tiles[f"{tile[0]},{tile[1]}"] = pieces + spec.get("dressed", {}).get("tiles", {}).get(f"{tile[0]},{tile[1]}", []) + left_on(spec, tile)
        if mine.cell(tile) in WEAK and mine.straight(tile):
            pick = chance(tile[0], tile[1], 31) % spec["falls"]["fall"]["variants"]
            fallen[f"{tile[0]},{tile[1]}"] = [[f"look_fall_{letter(pick)}", 0.0, 0.0, 0.0, 0.0 if not mine.rock_sides(tile)[0] else 90.0]]
    lamps = {}
    for tile in mine.tiles:
        key = f"{tile[0]},{tile[1]}"
        if not mine.lamp(tile) and key not in hung["more"]:
            continue
        lamps[key] = levels[tile] if levels[tile] <= hung["roof_up_to_cm"] else float(hung["level_cm"])
        if not any(piece[0] == hung["piece"] for piece in tiles[key]):
            tiles[key].append([hung["piece"], 0.0, 0.0, lamps[key] - hung["level_cm"], cable_yaw(mine, tile)])
    seen = walls_by_side(mine)
    outer = outer_joints(mine, seen)
    for tile in mine.tiles:
        tiles[f"{tile[0]},{tile[1]}"].extend(joints_of(mine, tile, seen) + outer.get(tile, []))
    before_the_joints(tiles)
    return {"format": "tickora-mine-laid", "version": 0, "frame": "x north, y east, z up, centimetres from the middle of the tile's floor; yaw in degrees from north to east", "levels": spec["levels"], "levels_cm": spec["levels_cm"], "tiles": tiles, "fallen": fallen, "lamps_cm": lamps, "cleared": cleared(mine)}


def text(table):
    lines = ["{"]
    for member in ("format", "version", "frame", "levels", "levels_cm", "lamps_cm", "cleared"):
        lines.append(f" {json.dumps(member)}: {json.dumps(table[member])},")
    for member in ("fallen", "tiles"):
        lines.append(f" {json.dumps(member)}: {{")
        rows = [f"  {json.dumps(tile)}: {json.dumps(pieces)}" for tile, pieces in table[member].items()]
        lines.append(",\n".join(rows))
        lines.append(" }," if member == "fallen" else " }")
    lines.append("}")
    return "\n".join(lines) + "\n"


def names(table):
    return sorted({piece[0] for member in ("tiles", "fallen") for pieces in table[member].values() for piece in pieces})


def rails(spec):
    told = spec["rail"]
    return [f"look_rail_{letter(index)}" for index in range(told["straight"])] + ["look_rail_curve", "look_rail_swerve"]


def stand_ins(spec):
    told = spec["litter"]
    stones = [f"look_litter_stones_{letter(index)}" for index in range(told["stones"]["variants"])]
    boards = [f"look_lagging_{told['boards']}_{letter(index)}" for index in range(told["boards_variants"])]
    return [*stones, *boards, *(f"look_litter_{pipe}" for pipe in told["pipes"]), "look_litter_weak", "look_litter_alcove_a", "look_litter_alcove_b"]


def rows_of_sets(spec, root):
    mine = Mine(spec, root)
    table = laid(spec, root)
    found = {}
    for tile in mine.tiles:
        if not mine.straight(tile):
            continue
        north = not mine.rock_sides(tile)[0]
        line = ("column", tile[1]) if north else ("row", tile[0])
        for name, x, y, _, yaw in table["tiles"][f"{tile[0]},{tile[1]}"]:
            if name.startswith("look_set_"):
                along = -tile[0] * 300.0 + x if north else tile[1] * 300.0 + y
                found.setdefault(line, []).append((along, name, (yaw + 90.0) % 360.0 >= 180.0 if north else yaw % 360.0 >= 180.0))
    return {line: [(name, flipped) for _, name, flipped in sorted(sets)] for line, sets in found.items()}


def alike_in_a_row(spec, root):
    window = spec["rules"]["unlike_in_a_row"]
    found = []
    for line, sets in rows_of_sets(spec, root).items():
        for start in range(len(sets)):
            near = sets[start:start + window]
            if len(set(near)) < len(near):
                found.append((line, start, near))
                break
    return found


def incomplete(spec, root, table):
    mine = Mine(spec, root)
    found = []
    for tile in mine.tiles:
        pieces = table["tiles"].get(f"{tile[0]},{tile[1]}", [])
        starts = lambda start: [piece for piece in pieces if piece[0].startswith(start)]
        if len(starts("look_floor_")) != 1:
            found.append(f"tile {tile[0]},{tile[1]} has {len(starts('look_floor_'))} floors")
        roofs = [piece for piece in starts("look_roof_") if not piece[0].startswith("look_roof_step_")]
        if len(roofs) != 1:
            found.append(f"tile {tile[0]},{tile[1]} has {len(roofs)} roofs")
        for side, rock in enumerate(mine.rock_sides(tile)):
            row, column = SIDES[side]
            at = [-row * HALF_CM, column * HALF_CM, 0.0]
            walls = [piece for piece in starts("look_wall_") + starts("look_rock_") if piece[1:4] == at]
            if rock and len(walls) != 1:
                found.append(f"tile {tile[0]},{tile[1]} has {len(walls)} walls on side {side}")
            if not rock and walls:
                found.append(f"tile {tile[0]},{tile[1]} has a wall on its open side {side}")
    return found


def materials_of(path):
    data = path.read_bytes()
    told = json.loads(data[20:20 + struct.unpack_from("<I", data, 12)[0]])
    called = [material["name"] for material in told.get("materials", [])]
    return {called[primitive["material"]] for mesh in told["meshes"] for primitive in mesh["primitives"]}


def not_made(spec, table, made, marks):
    found, drawn = [], {}
    for name in sorted({*names(table), *rails(spec), *stand_ins(spec)}):
        for ending in spec["levels"]:
            path = made / "meshes" / f"{name}{ending}.glb"
            if not path.exists():
                found.append(f"{name}{ending} is laid and is not in {made}")
                continue
            for material in materials_of(path):
                drawn.setdefault(material, name)
    shared = spec["pictures"]["shared"]
    for material, name in sorted(drawn.items()):
        if material not in shared and not (made / "materials" / f"{material}.material.json").exists():
            found.append(f"{name} is drawn in {material}, which has no file in {made / 'materials'}: it would be drawn in one colour without a picture")
    if marks is None:
        return found
    stained = {name for rule in json.loads(marks.read_text(encoding="utf-8"))["rules"] for name in rule["on"]}
    bare = spec["rules"]["bare"]["materials"]
    for material, name in sorted(drawn.items()):
        if material not in stained and material not in bare:
            found.append(f"{name} is drawn in {material}, which no stain rule of {marks} names and which is not listed as bare")
    return found


def main(argv=None):
    parser = argparse.ArgumentParser(description="Lay the pieces of the kit on the mine's map: for each tile under ground its floor, roof, walls, timber sets and the small pieces at corners, dead ends and changes of height, from the tile's shape, its neighbours, its place and its position. The same map gives the same table, byte for byte. It only says what is drawn; nothing the rules of the game read comes from it.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/kit.json"))
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--check", action="store_true", help="write nothing; fail if the stored table differs or two sets within ten are alike")
    parser.add_argument("--names", action="store_true", help="print the pieces the table asks for")
    parser.add_argument("--bare", action="store_true", help="write nothing; print each place and its tiles from which nothing a person left is seen")
    parser.add_argument("--made", type=Path, help="with --check: a made kit folder; fail if a piece the table names has no file there at some distance or a material has no file")
    parser.add_argument("--marks", type=Path, help="with --made: the mine's stain rules; fail if a material of a laid piece is named by no rule and is not listed as bare")
    args = parser.parse_args(argv)
    spec = json.loads((args.root / args.spec).read_text(encoding="utf-8"))
    if args.bare:
        mine = Mine(spec, args.root)
        found = bare(mine)
        for place in sorted({mine.letter(tile) for tile in found}):
            print(place, *(f"{row},{column}" for row, column in found if mine.letter((row, column)) == place))
        return 1 if found else 0
    table = laid(spec, args.root)
    made = text(table)
    path = args.root / spec["laid"]
    if args.names:
        print("\n".join(names(table)))
        return 0
    alike = alike_in_a_row(spec, args.root)
    for line, start, near in alike:
        print(f"{line[0]} {line[1]}: within {len(near)} sets from the {start + 1}th two are alike: {near}")
    wrong = incomplete(spec, args.root, table)
    wrong += [f"{name} stands in a hollow of the game" for name in in_hollows(Mine(spec, args.root))]
    if args.check and args.made:
        wrong += not_made(spec, table, args.made, args.marks)
    for line in wrong:
        print(line)
    if args.check:
        same = path.exists() and path.read_text(encoding="utf-8") == made
        if not same:
            print(f"{path} is not what the rule gives; run this tool without --check")
        return 0 if same and not alike and not wrong else 1
    path.write_text(made, encoding="utf-8", newline="\n")
    print(f"{len(table['tiles'])} tiles, {sum(len(pieces) for pieces in table['tiles'].values())} pieces placed, {len(names(table))} different")
    return 1 if alike or wrong else 0


if __name__ == "__main__":
    sys.exit(main())
