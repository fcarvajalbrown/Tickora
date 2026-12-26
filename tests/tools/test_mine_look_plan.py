import json
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LOOK = ROOT / "specs" / "mine" / "look"
sys.path.insert(0, str(ROOT / "tools" / "look_budget"))
import look_budget

ROCK = "#"
NEXT = {"north": (-1, 0), "east": (0, 1), "south": (1, 0), "west": (0, -1)}
BOTH = ("north", "south")
SURFACE_FROM = 21
SOLID = set("LGkxrD#")
WEAK_ROOFS = "wP"
GRID_CODE = ROOT / "crates" / "tickora-mine" / "src" / "grid.rs"
WALKED_THROUGH = {"puddle", "runs in a gutter"}
MOST_IN_VIEW = 520_000
LIGHTS = {"lit", "lamp", "glow", "torch", "dark", "new"}
TILE_CM = 300
MOST_TRIANGLES = 20_000


def read(name):
    return json.loads((LOOK / name).read_text(encoding="utf-8"))


def rows(path):
    return path.read_text(encoding="utf-8").split()


def step(tile, side):
    down, right = NEXT[side]
    return tile[0] + down, tile[1] + right


def joined(tiles):
    waiting = [next(iter(tiles))]
    found = set(waiting)
    while waiting:
        at = waiting.pop()
        for side in NEXT:
            beside = step(at, side)
            if beside in tiles and beside not in found:
                found.add(beside)
                waiting.append(beside)
    return len(found) == len(tiles)


class MineLookPlanTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        plan = read("places.json")
        cls.places = plan["places"]
        cls.layout = rows(ROOT / plan["layout"])
        cls.map = rows(ROOT / plan["map"])
        cls.sets = read("sets.json")
        cls.views = read("views.json")["views"]
        cls.assets = read("assets.json")
        cls.by_id = {place["id"]: place for place in cls.places}

    def cell(self, tile):
        return self.layout[tile[0]][tile[1]]

    def tiles_of(self, letter):
        return [
            (row, column)
            for row, line in enumerate(self.map)
            for column, cell in enumerate(line)
            if cell == letter
        ]

    def underground(self):
        return [place for place in self.places if self.tiles_of(place["letter"])[0][0] < SURFACE_FROM]

    def test_the_map_of_places_has_the_shape_of_the_layout(self):
        shape = [[cell == ROCK for cell in line] for line in self.layout]
        self.assertEqual([[cell == ROCK for cell in line] for line in self.map], shape)

    def test_every_tile_is_in_a_place_and_every_place_is_one_joined_piece(self):
        letters = [place["letter"] for place in self.places]
        self.assertEqual(len(set(letters)), len(letters))
        self.assertEqual(set("".join(self.map)) - {ROCK}, set(letters))
        for place in self.places:
            self.assertTrue(joined(set(self.tiles_of(place["letter"]))), place["id"])

    def test_no_two_places_share_a_name_a_purpose_or_a_landmark(self):
        for key in ("id", "name", "purpose"):
            values = [place[key] for place in self.places]
            self.assertEqual(len(set(values)), len(values), key)
        for key in ("what", "asset"):
            values = [place["landmark"][key] for place in self.places]
            self.assertEqual(len(set(values)), len(values), key)

    def test_no_two_galleries_have_the_same_wall_and_timber(self):
        looks = {}
        for place in self.underground():
            look = (place["wall"], tuple(sorted(place["sets"])))
            self.assertNotIn(look, looks, f"{place['id']} looks like {looks.get(look)}")
            looks[look] = place["id"]

    def test_galleries_that_touch_have_different_walls(self):
        of = {tile: place for place in self.underground() for tile in self.tiles_of(place["letter"])}
        for tile, place in of.items():
            for side in ("east", "south"):
                other = of.get(step(tile, side), place)
                if other is not place:
                    self.assertNotEqual(place["wall"], other["wall"], f"{place['id']} and {other['id']}")

    def test_lamps_and_cans_stay_where_the_rules_have_them(self):
        for place in self.places:
            for key, sign in (("lamps", "o"), ("fuel", "F")):
                there = [list(tile) for tile in self.tiles_of(place["letter"]) if self.cell(tile) == sign]
                self.assertEqual(sorted(place[key]), sorted(there), f"{place['id']} {key}")

    def test_a_landmark_stands_in_its_own_place(self):
        for place in self.places:
            self.assertIn(tuple(place["landmark"]["tile"]), self.tiles_of(place["letter"]), place["id"])

    def test_a_gallery_landmark_leaves_the_way_free(self):
        reach = self.sets["rules"]["solid_reach_from_wall_cm"]
        for place in self.underground():
            mark = place["landmark"]
            tile = tuple(mark["tile"])
            side = mark["side"]
            if side == "middle":
                self.assertIn(self.cell(tile), SOLID, place["id"])
            elif side != "roof":
                for wall in BOTH if side == "both" else (side,):
                    self.assertEqual(self.cell(step(tile, wall)), ROCK, f"{place['id']} {wall}")
                self.assertLessEqual(mark["out_cm"], reach, place["id"])

    def test_what_hangs_from_the_roof_stays_above_the_head(self):
        for place in self.underground():
            mark = place["landmark"]
            if mark["side"] == "roof":
                lowest = place["roof_cm"][1] - mark["high_cm"]
                self.assertGreaterEqual(lowest, self.sets["rules"]["free_height_cm"], place["id"])

    def test_every_width_and_roof_goes_from_small_to_large(self):
        for place in self.underground():
            for key in ("seen_width_cm", "roof_cm"):
                self.assertLessEqual(*place[key], f"{place['id']} {key}")

    def test_water_to_step_in_lies_where_the_rules_have_it(self):
        listed = re.search(r"WET_TILES[^=]*= \[(.*?)\];", GRID_CODE.read_text(encoding="utf-8")).group(1)
        wet = {(int(row), int(column)) for row, column in re.findall(r"\((\d+), (\d+)\)", listed)}
        self.assertEqual(len(wet), 6)
        there = {place["id"] for place in self.underground() if wet & set(self.tiles_of(place["letter"]))}
        self.assertEqual({place["id"] for place in self.underground() if place["water"] in WALKED_THROUGH}, there)

    def test_a_recess_does_not_break_into_another_gallery(self):
        for place in self.underground():
            mark = place["landmark"]
            tile = tuple(mark["tile"])
            left = mark["into_rock_cm"]
            while left > 0:
                tile = step(tile, mark["side"])
                self.assertEqual(self.cell(tile), ROCK, place["id"])
                left -= TILE_CM

    def test_timber_leaves_room_to_walk_and_for_the_creature_to_pass(self):
        rules = self.sets["rules"]
        for place in self.underground():
            if place["cap_underside_cm"] is not None:
                self.assertGreaterEqual(place["cap_underside_cm"], rules["free_height_cm"], place["id"])
            self.assertGreaterEqual(place["seen_width_cm"][0], 2 * rules["clear_half_width_cm"], place["id"])
            for kind in place["sets"]:
                self.assertIn(kind, {*self.sets["kinds"], "none"}, place["id"])

    def test_every_wall_set_and_landmark_is_on_the_list_of_assets_once(self):
        names = [asset["name"] for asset in self.assets["assets"]] + self.assets["ready"]
        self.assertEqual(len(set(names)), len(names))
        needed = {place["landmark"]["asset"] for place in self.places}
        needed |= {"look_wall_" + place["wall"] for place in self.places}
        needed |= {"look_set_" + kind for place in self.places for kind in place["sets"] if kind != "none"}
        self.assertEqual(needed, set(names))

    def test_assets_get_simpler_with_distance_and_sets_have_their_variants(self):
        listed = {asset["name"]: asset for asset in self.assets["assets"]}
        for name, asset in listed.items():
            near, middle, far = asset["triangles"]
            self.assertTrue(MOST_TRIANGLES >= near > middle > far > 0, name)
        for kind, facts in self.sets["kinds"].items():
            self.assertEqual(listed["look_set_" + kind]["variants"], facts["variants"], kind)

    def test_no_view_is_heavier_than_the_plan_says(self):
        mine = look_budget.Mine(ROOT)
        views = look_budget.views(mine)
        self.assertGreater(len(views), 1_000)
        self.assertLess(max(view["seen"] for view in views), MOST_IN_VIEW)

    def test_savings_never_make_a_frame_slower_or_less_than_nothing(self):
        budget = look_budget.read(ROOT, "budget.json")
        for moment, drawn in (("usual", 750_000), ("slowest", 2_250_000)):
            planned = look_budget.times(budget, moment, drawn)
            left = look_budget.saved(budget, moment, planned)
            for where in planned:
                for had, less in zip(planned[where], left[where]):
                    self.assertTrue(0.0 < less <= had, (moment, where))
            in_turn, at_once = look_budget.frame(planned)
            self.assertTrue(all(both < one for one, both in zip(in_turn, at_once)), moment)

    def test_ten_cameras_stand_on_open_floor_in_ten_places(self):
        self.assertEqual(len(self.views), 10)
        self.assertEqual(len({view["name"] for view in self.views}), 10)
        self.assertEqual(len({view["place"] for view in self.views}), 10)
        for view in self.views:
            tile = round(view["row"]), round(view["column"])
            self.assertNotIn(self.cell(tile), SOLID, view["name"])
            self.assertIn(tile, self.tiles_of(self.by_id[view["place"]]["letter"]), view["name"])
            self.assertIn(view["light"], LIGHTS, view["name"])

    def test_no_camera_looks_at_a_wall(self):
        ahead = {0: "north", 90: "east", 180: "south", 270: "west"}
        for view in self.views:
            tile = round(view["row"]), round(view["column"])
            self.assertNotEqual(self.cell(step(tile, ahead[view["yaw"]])), ROCK, view["name"])

    def test_the_proposed_crib_leaves_the_mine_joined_whatever_roof_falls(self):
        self.assertEqual([place["id"] for place in self.places if place["grid"] != "same"], ["pillars"])
        crib = tuple(self.by_id["pillars"]["landmark"]["tile"])
        floor = {
            (row, column)
            for row in range(SURFACE_FROM)
            for column, cell in enumerate(self.layout[row])
            if cell not in SOLID
        }
        weak = [tile for tile in floor if self.cell(tile) in WEAK_ROOFS]
        self.assertEqual(len(weak), 7)
        for fallen in range(1 << len(weak)):
            gone = {tile for index, tile in enumerate(weak) if fallen >> index & 1}
            self.assertTrue(joined(floor - gone - {crib}), sorted(gone))


if __name__ == "__main__":
    unittest.main()
