import argparse
import json
import math
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TILE_CM = 300
UNDERGROUND_ROWS = 21
SOLID = set("LGkxrD#")
LAMP = "o"
WEAK_ROOFS = "wP"
SIDES = ((-1, 0), (0, 1), (1, 0), (0, -1))
HALF_VIEW_DEG = 40.0
LANTERN_REACH_CM = 1300
LAMP_REACH_CM = 520
MIB = 1024 * 1024
MIPS = 4 / 3
CORNER_BYTES = 48
INDEX_BYTES = 4


def read(root, name):
    return json.loads((root / "specs" / "mine" / "look" / name).read_text(encoding="utf-8"))


def rows(root, name):
    return (root / name).read_text(encoding="utf-8").split()


def level(distance_cm, levels_cm):
    return next((index for index, most in enumerate(levels_cm) if distance_cm <= most), None)


class Mine:
    def __init__(self, root):
        plan = read(root, "places.json")
        self.budget = read(root, "budget.json")
        assets = read(root, "assets.json")
        self.levels = assets["levels_cm"]
        self.triangles = {asset["name"]: asset["triangles"] for asset in assets["assets"]}
        self.layout = rows(root, plan["layout"])
        self.map = rows(root, plan["map"])
        self.places = {place["letter"]: place for place in plan["places"]}
        self.landmarks = {tuple(place["landmark"]["tile"]): place["landmark"]["asset"] for place in plan["places"]}
        self.floor = [
            (row, column)
            for row in range(UNDERGROUND_ROWS)
            for column, cell in enumerate(self.layout[row])
            if cell != "#"
        ]

    def rock(self, tile):
        return self.layout[tile[0]][tile[1]] == "#"

    def sets(self, tile):
        open_sides = [not self.rock((tile[0] + down, tile[1] + right)) for down, right in SIDES]
        if open_sides not in ([True, False, True, False], [False, True, False, True]):
            return 0
        return 2 if self.layout[tile[0]][tile[1]] in LAMP + WEAK_ROOFS else 3

    def tile_triangles(self, tile, at):
        place = self.places[self.map[tile[0]][tile[1]]]
        pieces = self.budget["tile_triangles"]
        faces = sum(self.rock((tile[0] + down, tile[1] + right)) for down, right in SIDES)
        kinds = [self.triangles["look_set_" + kind][at] for kind in place["sets"] if kind != "none"]
        found = faces * (self.triangles["look_wall_" + place["wall"]][at] + pieces["bank"][at])
        found += pieces["roof"][at] + pieces["floor"][at] + pieces["things"][at] + pieces["stains"][at]
        found += self.sets(tile) * max(kinds, default=0)
        landmark = self.landmarks.get(tile)
        if landmark:
            found += self.triangles.get(landmark, pieces["ready_landmark"])[at]
        return found

    def clear(self, eye, tile):
        def open_way(end):
            steps = max(1, math.ceil(math.dist(eye, end) * 15))
            return all(
                not self.rock((math.floor(eye[0] + (end[0] - eye[0]) * step / steps + 0.5), math.floor(eye[1] + (end[1] - eye[1]) * step / steps + 0.5)))
                for step in range(1, steps)
            )

        return any(open_way((tile[0] + down, tile[1] + right)) for down in (0, -0.48, 0.48) for right in (0, -0.48, 0.48))

    def in_sight(self, eye):
        return [tile for tile in self.floor if math.dist(eye, tile) * TILE_CM <= self.levels[-1] and self.clear(eye, tile)]

    def drawn(self, eye, tiles):
        return sum(self.tile_triangles(tile, level(math.dist(eye, tile) * TILE_CM, self.levels)) for tile in tiles)


def looks_at(eye, tile, yaw):
    corners = [(tile[0] + down - eye[0], tile[1] + right - eye[1]) for down in (-0.6, 0.6) for right in (-0.6, 0.6)]
    if math.dist(eye, tile) < 1.0:
        return True
    turns = [(math.degrees(math.atan2(right, -down)) - yaw + 180.0) % 360.0 - 180.0 for down, right in corners]
    return min(turns) <= HALF_VIEW_DEG and max(turns) >= -HALF_VIEW_DEG and min(abs(turn) for turn in turns) < 90.0


def views(mine):
    found = []
    for eye in mine.floor:
        if mine.layout[eye[0]][eye[1]] in SOLID:
            continue
        sight = mine.in_sight(eye)
        lamps = sorted((math.dist(eye, tile), tile) for tile in sight if mine.layout[tile[0]][tile[1]] == LAMP)
        by_lamp = 0
        if lamps:
            lamp = lamps[0][1]
            by_lamp = mine.drawn(eye, [tile for tile in sight if (math.dist(lamp, tile) - 0.5) * TILE_CM < LAMP_REACH_CM])
        for yaw in range(0, 360, 45):
            shown = [tile for tile in sight if looks_at(eye, tile, yaw)]
            by_lantern = mine.drawn(eye, [tile for tile in shown if math.dist(eye, tile) * TILE_CM <= LANTERN_REACH_CM])
            found.append({"seen": mine.drawn(eye, shown), "lantern": by_lantern, "lamp": by_lamp, "eye": eye, "yaw": yaw})
    return found


def pictures(budget):
    rows_of = []
    for group in budget["pictures"]:
        bytes_each = group["side"] ** 2 * group["bytes_a_pixel"] * MIPS
        plain = group["count"] * group["pictures"] * bytes_each
        packed = plain / group["packs_to"]
        rows_of.append((group["what"], plain / MIB, packed / MIB, group["kind"]))
    return rows_of


def meshes(root):
    budget = read(root, "budget.json")
    listed = sum(sum(asset["triangles"]) * asset["variants"] for asset in read(root, "assets.json")["assets"])
    listed += sum(sum(budget["tile_triangles"][part]) * variants for part, variants in budget["shared_variants"].items())
    joined = CORNER_BYTES / 2 + 3 * INDEX_BYTES
    apart = CORNER_BYTES * 3 + 3 * INDEX_BYTES
    return listed, listed * joined / MIB, listed * apart / MIB


def times(budget, moment, drawn):
    found = {"card": [0.0, 0.0], "processor": [0.0, 0.0]}
    for row in budget["time"]:
        if "for_each_million_drawn" in row:
            span = [each * drawn / 1_000_000 for each in row["for_each_million_drawn"]]
        else:
            again = row.get("times_shaded", {}).get(moment, [1.0, 1.0])
            span = [each * more for each, more in zip(row[moment], again)]
        found[row["where"]] = [had + new for had, new in zip(found[row["where"]], span)]
    return found


def saved(budget, moment, found):
    left = {where: list(span) for where, span in found.items()}
    for row in budget["saves"]:
        left[row["where"]] = [had - less for had, less in zip(left[row["where"]], row[moment])]
    return left


def frame(found):
    pairs = list(zip(found["card"], found["processor"]))
    return [sum(pair) for pair in pairs], [max(pair) for pair in pairs]


def tell(moment, what, found):
    in_turn, at_once = frame(found)
    parts = (("card", found["card"]), ("processor", found["processor"]), ("in turn", in_turn), ("at once", at_once))
    print(f"{moment}, {what}: " + ", ".join(f"{name} {low:.1f} to {high:.1f} ms" for name, (low, high) in parts))


def main():
    parser = argparse.ArgumentParser(description="Adds up triangles, picture memory and frame time of the planned mine from specs/mine/look.")
    parser.add_argument("--root", type=Path, default=ROOT)
    root = parser.parse_args().root
    mine = Mine(root)
    budget = mine.budget
    found = sorted(views(mine), key=lambda view: view["seen"])
    creature = budget["creature_triangles"]
    print(f"views {len(found)}")
    for name, view in (("median", found[len(found) // 2]), ("95 of 100", found[len(found) * 95 // 100]), ("heaviest", found[-1])):
        seen = view["seen"] + creature
        passes = 2 * seen + view["lantern"] + view["lamp"] + 2 * creature
        print(f"{name}: {seen:,} triangles in view, {passes:,} over all passes, at row {view['eye'][0]} column {view['eye'][1]} yaw {view['yaw']}")
    usual, heaviest = found[len(found) // 2], found[-1]
    drawn = {
        "usual": 2 * usual["seen"] + usual["lantern"],
        "slowest": 2 * heaviest["seen"] + heaviest["lantern"] + heaviest["lamp"] + 4 * creature,
    }
    for moment, triangles in drawn.items():
        spent = times(budget, moment, triangles)
        tell(moment, "as planned", spent)
        tell(moment, "with the savings", saved(budget, moment, spent))
    total = [0.0, 0.0]
    for what, plain, packed, kind in pictures(budget):
        total = [total[0] + plain, total[1] + packed]
        print(f"{what}: {plain:.0f} MiB plain, {packed:.0f} packed ({kind})")
    triangles, joined, apart = meshes(root)
    print(f"meshes: {triangles:,} triangles, {joined:.0f} to {apart:.0f} MiB")
    rest = sum(row["mib"] for row in budget["other_memory"])
    print(f"together: {total[0] + apart + rest:.0f} MiB plain, {total[1] + apart + rest:.0f} packed")


if __name__ == "__main__":
    main()
