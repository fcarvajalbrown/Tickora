import json
import sys
import unittest
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter

ROOT = Path(__file__).resolve().parents[2]
for tool in ("scan_import", "mine_kit"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import glb
import lay
import mine_kit
import road
import rock
import shapes
import timber
import walls
import wood

SPEC = json.loads((ROOT / "specs/mine/look/kit.json").read_text(encoding="utf-8"))
RULES = SPEC["rules"]
OWN_WOOD = ("squared", "cribbed")


def field(seed):
    return walls.relief(gaussian_filter(np.random.default_rng(seed).normal(size=(256, 256)), 6.0, mode="wrap"))


def pole(seed):
    rows, angles = 24, np.arange(8) / 8.0 * 2.0 * np.pi
    uneven = np.random.default_rng(seed).uniform(0.11, 0.13, (rows + 1, 8))
    points = np.stack([uneven * np.sin(angles), np.linspace(0.0, 3.6, rows + 1)[:, None].repeat(8, axis=1), uneven * np.cos(angles)], axis=-1)
    whole = np.concatenate([shapes.quads(low, high) for low, high in zip(points, points[1:])])
    return shapes.skinned(whole, whole[..., :2], 60.0)


def kit():
    made = mine_kit.Kit(SPEC, ROOT, None, lambda corners, count: corners)
    made.known = {"heights": {"coal": field(3), "shale": field(4), "floor": field(5)}, "poles": timber.Store([pole(seed) for seed in range(3)], "pole", lambda corners, count: corners)}
    for at, name in enumerate(SPEC["scans"]):
        made.known["scan", name] = shapes.moved(pole(10 + at)[:8], np.eye(3) * 0.25)
    return made


def centimetres(made):
    return np.concatenate([corners[..., :3].reshape(-1, 3) for corners in made.values()]) * 100.0


def without_scanned_poles(name):
    parts = name.split("_")
    return parts[1] not in ("set", "quoin", "shale", "rock") or "_".join(parts[2:-1]) in OWN_WOOD


class LaidTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.mine = lay.Mine(SPEC, ROOT)
        cls.table = lay.laid(SPEC, ROOT)

    def test_the_stored_table_is_what_the_rule_gives(self):
        self.assertEqual((ROOT / SPEC["laid"]).read_text(encoding="utf-8"), lay.text(self.table))

    def test_the_rule_gives_the_same_bytes_twice(self):
        self.assertEqual(lay.text(lay.laid(SPEC, ROOT)), lay.text(self.table))

    def test_every_tile_under_ground_has_a_floor_a_roof_and_a_wall_at_each_side_of_rock(self):
        self.assertEqual(len(self.table["tiles"]), 166)
        for tile in self.mine.tiles:
            names = [piece[0] for piece in self.table["tiles"][f"{tile[0]},{tile[1]}"]]
            self.assertEqual(sum(name.startswith("look_floor") for name in names), 1, tile)
            self.assertEqual(sum(name.startswith("look_roof") and "step" not in name for name in names), 1, tile)
            lower = sum(name.startswith(("look_wall", "look_rock")) and "_top_" not in name for name in names)
            self.assertEqual(lower, sum(self.mine.rock_sides(tile)), tile)

    def test_no_two_of_ten_sets_in_a_row_are_alike(self):
        self.assertEqual(lay.alike_in_a_row(SPEC, ROOT), [])

    def test_every_place_has_ten_sets_to_choose_from(self):
        for place, told in SPEC["place"].items():
            self.assertGreaterEqual(len(set(lay.combos(SPEC, told["sets"]))), RULES["unlike_in_a_row"], place)

    def test_sets_stand_where_the_game_puts_them(self):
        for tile in self.mine.tiles:
            sets = [piece for piece in self.table["tiles"][f"{tile[0]},{tile[1]}"] if piece[0].startswith("look_set")]
            if not self.mine.straight(tile):
                self.assertEqual(sets, [], tile)
                continue
            skipped = self.mine.lamp(tile) or self.mine.cell(tile) in lay.WEAK
            along = sorted(piece[1] + piece[2] for piece in sets)
            close = self.mine.letter(tile) in SPEC["timber"]["close_in"]
            self.assertTrue(set(along) <= ({-100.0, 100.0} if skipped else {-100.0, 0.0, 100.0}), tile)
            self.assertEqual(len(set(along)), len(along), tile)
            if close:
                self.assertEqual(len(along), 2 if skipped else 3, tile)

    def test_loose_places_stand_fewer_sets_and_not_the_same_number_everywhere(self):
        counts = set()
        for tile in self.mine.tiles:
            if self.mine.straight(tile) and self.mine.letter(tile) not in SPEC["timber"]["close_in"]:
                counts.add(sum(piece[0].startswith("look_set") for piece in self.table["tiles"][f"{tile[0]},{tile[1]}"]))
        self.assertTrue({1, 2, 3} <= counts, counts)

    def test_walls_on_opposite_sides_and_next_to_each_other_differ(self):
        for tile in self.mine.tiles:
            pieces = {piece[4]: piece[0] for piece in self.table["tiles"][f"{tile[0]},{tile[1]}"] if piece[0].startswith("look_wall") and "_top_" not in piece[0]}
            for yaw, name in pieces.items():
                self.assertNotEqual(name, pieces.get((yaw + 180.0) % 360.0, ""), tile)

    def test_a_turned_shape_fits_its_tile(self):
        for tile in self.mine.tiles:
            sides, corners, yaw = lay.fitted(self.mine.rock_sides(tile), self.mine.rock_corners(tile))
            quarter = int(yaw // 90)
            self.assertEqual(lay.turned(sides, quarter), self.mine.rock_sides(tile))
            self.assertEqual(lay.turned(corners, quarter), self.mine.rock_corners(tile))

    def test_a_roof_is_never_lower_than_the_free_height(self):
        fits = SPEC["roofs"]["fits"]
        for tile in self.mine.tiles:
            fit, level = lay.roof_level(self.mine, tile)
            self.assertGreaterEqual(level + fits[fit]["lowest_cm"], RULES["free_height_cm"], tile)


class PiecesTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.kit = kit()
        cls.names = [name for name in mine_kit.wanted(SPEC, ROOT) if without_scanned_poles(name)]
        cls.made = {(name, level): cls.kit.piece(name, level) for name in cls.names for level in range(3)}

    def test_every_piece_stays_within_its_triangles(self):
        for (name, level), made in self.made.items():
            self.assertLessEqual(mine_kit.count(made), mine_kit.budget(SPEC, name)[level], (name, level))

    def test_nothing_stands_in_the_way(self):
        for (name, level), made in self.made.items():
            self.assertEqual(mine_kit.in_the_way(SPEC, name, made), "", (name, level))

    def test_the_same_input_gives_the_same_bytes(self):
        again = kit()
        for name in self.names[::9]:
            self.assertEqual(glb.written(name, again.piece(name, 0)), glb.written(name, self.made[name, 0]), name)

    def test_every_pole_of_the_lagging_ends_behind_a_stake_at_every_distance(self):
        stakes = len(wood.POLE_STAKES_CM)
        for index in range(SPEC["lagging"]["variants"]):
            counts = []
            for level in range(3):
                made, _ = wood.pole_lagging(SPEC, "poles", index, level)
                poles, standing = made[:-stakes], made[-stakes:]
                at = [float(stake[..., 2].mean()) * 100.0 for stake in standing]
                self.assertTrue(all(abs(found - wanted) < 4.0 for found, wanted in zip(at, wood.POLE_STAKES_CM)), (index, level, at))
                for pole in poles:
                    for end, inward in ((float(pole[..., 2].min()) * 100.0, 1.0), (float(pole[..., 2].max()) * 100.0, -1.0)):
                        held = [stake for stake in at if 0.0 < (stake - end) * inward < 16.0]
                        self.assertTrue(held, (index, level, end, at))
                counts.append(len(poles))
            self.assertEqual(counts[0], counts[1], index)
            self.assertGreater(counts[0], 6, index)

    def test_every_piece_carries_its_paint(self):
        for (name, level), made in self.made.items():
            for material, corners in made.items():
                self.assertEqual(corners.shape[-1], 8 if material.startswith(road.SCAN) else 12, (name, material))
                self.assertTrue(np.isfinite(corners).all(), (name, material))

    def test_a_wall_ends_flat_on_its_plane_so_that_any_wall_joins_it(self):
        for (name, level), made in self.made.items():
            if not name.startswith("look_wall") or "boards" in name or "_top_" in name:
                continue
            points = centimetres(made)
            ends = points[np.abs(np.abs(points[:, 2]) - rock.HALF) < 0.01]
            self.assertTrue(len(ends) and np.abs(ends[:, 0]).max() < 0.01, name)

    def edge(self, tile, start, side):
        piece = next(piece for piece in self.table["tiles"][f"{tile[0]},{tile[1]}"] if piece[0].startswith(start) and "step" not in piece[0])
        whole = self.made[piece[0], 0]
        points = centimetres({road.SEAM: whole[road.SEAM]} if piece[0].startswith("look_roof_boards") else whole)
        turn = np.radians(piece[4])
        north = points[:, 0] * np.cos(turn) - points[:, 2] * np.sin(turn)
        east = points[:, 0] * np.sin(turn) + points[:, 2] * np.cos(turn)
        row, column = lay.SIDES[side]
        out, across = (-row * north + column * east), (north if row == 0 else east)
        at = (np.abs(out - rock.HALF) < 0.01) & (np.abs(across) < rock.HALF + 0.01)
        found, first = np.unique(np.round(across[at], 2), return_index=True)
        return found, points[at, 1][first], piece[3]

    def test_floors_and_roofs_meet_their_neighbours_whatever_piece_lies_there(self):
        self.table = lay.laid(SPEC, ROOT)
        mine = lay.Mine(SPEC, ROOT)
        met = 0
        for tile in mine.tiles:
            for side in (0, 1):
                other = (tile[0] + lay.SIDES[side][0], tile[1] + lay.SIDES[side][1])
                if other not in mine.tiles:
                    continue
                for start in ("look_floor", "look_roof"):
                    here, there = self.edge(tile, start, side), self.edge(other, start, (side + 2) % 4)
                    if start == "look_roof" and (here[2] != there[2] or mine.place(tile)["roof"] != mine.place(other)["roof"]):
                        continue
                    if start == "look_floor" and mine.place(tile)["floor"] != mine.place(other)["floor"]:
                        continue
                    self.assertEqual(here[0].tolist(), there[0].tolist(), (tile, other, start))
                    self.assertLess(np.abs(here[1] - there[1]).max(), 0.05, (tile, other, start))
                    met += 1
        self.assertGreater(met, 150)


if __name__ == "__main__":
    unittest.main()
