import json
import sys
import unittest
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter, label

ROOT = Path(__file__).resolve().parents[2]
for tool in ("scan_import", "mine_kit"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import debris
import forms
import glb
import lay
import left
import litter
import mine_kit
import road
import rock
import scan_import
import shapes
import timber
import track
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
    helve = left.strap([[0.0, -28.0, 0.0], [0.0, 42.0, 0.0]], 5.0, 4.0, (1.0, 0.0, 0.0))
    head = left.strap([[0.0, 37.0, -4.0], [0.0, 37.0, 18.0]], 10.0, 4.0, (0.0, 1.0, 0.0))
    made.known["left", "saw"] = left.strap([[0.0, 0.0, -8.7], [0.0, 0.0, 54.6]], 16.0, 2.0, (0.0, 1.0, 0.0))
    made.known["left", "axe"] = np.concatenate([helve, head])
    return made


def centimetres(made):
    return np.concatenate([corners[..., :3].reshape(-1, 3) for corners in made.values()]) * 100.0


def without_scanned_poles(name):
    parts = name.split("_")
    return parts[1] not in ("set", "quoin", "shale", "rock") or "_".join(parts[2:-1]) in OWN_WOOD


WOODS = ("wood_grey", "wood_limed", "wood_brown", "wood_black")
GLOSS_OF_ROUGH_WOOD = 0.03


def light_of(entry):
    return float(np.mean((np.array(entry["tone"]) / 255.0) ** 2.2))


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

    def test_every_edge_where_a_road_turns_off_is_broken_or_is_brick(self):
        seen = lay.walls_by_side(self.mine)
        corners = lay.outer_corners(self.mine, seen)
        self.assertGreater(len(corners), 60)
        placed = {}
        for tile, pieces in self.table["tiles"].items():
            row, column = map(int, tile.split(","))
            for name, north, east, _, yaw in pieces:
                if name.startswith("look_joint_out"):
                    placed[round(north - 300.0 * row), round(east + 300.0 * column), yaw] = name
        for ((row, column), corner), faces in corners.items():
            down, right = lay.CORNERS[corner]
            at = (round(-300.0 * row - 150.0 * down), round(300.0 * column + 150.0 * right), (corner * 90.0 + 180.0) % 360.0)
            rocky = any(lay.of_loose_rock(SPEC, name) for _, name in faces)
            self.assertEqual(at in placed, rocky, (row, column, corner))
            self.assertEqual(self.mine.grid[row + down][column + right], lay.ROCK)

    def test_no_group_of_things_stands_in_a_hollow_of_the_game(self):
        self.assertEqual(lay.in_hollows(self.mine), [])
        for row, column, side in SPEC["left"]["hollows"]["walls"]:
            self.assertTrue(self.mine.rock_sides((row, column))[side], (row, column, side))
            self.assertTrue(self.mine.straight((row, column)), (row, column, side))

    def test_something_stands_in_every_corner_of_rock_and_on_every_line_where_one_rock_goes_on_as_another(self):
        seen = lay.walls_by_side(self.mine)
        ways = {"in": 0, "line": 0}
        for (tile, side), here in seen.items():
            right = (side + 1) % 4
            beside = (tile[0] + lay.SIDES[right][0], tile[1] + lay.SIDES[right][1])
            corner = [-lay.CORNERS[side][0] * lay.HALF_CM, lay.CORNERS[side][1] * lay.HALF_CM]
            joints = [piece for piece in self.table["tiles"][f"{tile[0]},{tile[1]}"] if piece[0].startswith(("look_joint_in", "look_joint_line")) and piece[1:3] == corner and piece[4] == (side * 90.0 + 180.0) % 360.0]
            there = seen.get((tile, right)) or seen.get((beside, side))
            rocky = there is not None and any(lay.of_loose_rock(SPEC, name) for name in (here, there))
            meets = (tile, right) in seen or there is not None and lay.family(SPEC, here) != lay.family(SPEC, there)
            self.assertEqual(len(joints), int(rocky and meets), (tile, side))
            for joint in joints:
                ways[joint[0].split("_")[2]] += 1
        self.assertGreater(ways["in"], 20)
        self.assertGreater(ways["line"], 10)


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

    def test_every_face_of_every_piece_looks_the_way_it_is_lit_and_no_closed_part_is_inside_out(self):
        for (name, level), made in self.made.items():
            for material, corners in made.items():
                points = corners[..., :3]
                faces = np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0])
                self.assertGreater((faces * corners[..., 3:6].mean(axis=1)).sum(axis=1).min(), -1e-9, (name, level, material))
                for island in scan_import.islands(corners):
                    if shapes.volume(island) < -forms.INSIDE_OUT_M3:
                        self.assertGreater(shapes.open_edges(island), 0, (name, level, material))

    def test_the_logs_on_a_cap_are_shut_on_every_side(self):
        for (name, level), made in self.made.items():
            if name.startswith("look_packing"):
                self.assertEqual(shapes.open_edges(np.concatenate(list(made.values()))), 0, (name, level))

    def test_a_cable_ends_in_a_box_at_both_ends_of_its_wall(self):
        for name in (name for name in self.names if name.startswith("look_line")):
            points = centimetres(self.made[name, 0])
            for way, named in ((-1.0, "start"), (1.0, "stop")):
                before_a_joint = named in name.split("_")[2]
                self.assertLess(abs((way * points[:, 2]).max() - (road.LINE_BEFORE_A_JOINT_CM + road.LINE_BOX_CM[1] / 2.0 if before_a_joint else rock.HALF)), 0.1, name)
                end = points[way * points[:, 2] > (way * points[:, 2]).max() - 0.01]
                self.assertGreater(np.ptp(end[:, 1]), 10.0, name)
                self.assertLess(end[:, 0].min(), 0.0, name)
                self.assertGreater(end[:, 0].max(), road.LINE_OUT_CM, name)

    def test_a_cable_box_has_a_lid_screws_and_a_gland_and_is_rusty(self):
        for name in (name for name in self.names if name.startswith("look_line")):
            iron = self.made[name, 0][road.RUSTY]
            self.assertGreater(iron[..., 8].std(), 0.02, name)
            sizes = sorted(np.ptp(island[..., :3].reshape(-1, 3), axis=0).max() * 100.0 for island in scan_import.islands(iron))
            self.assertGreaterEqual(sum(size < 1.3 for size in sizes), 4, name)

    def test_lost_plaster_has_a_broken_edge_with_depth(self):
        for name in ("look_wall_brick_a", "look_wall_brick_wet_e"):
            points, normals = (self.made[name, 0]["look_brick" if name[-3] == "k" else "look_brick_damp"][..., part] for part in (slice(0, 3), slice(3, 6)))
            edge = (np.abs(shapes.flat_normals(points)[:, 0]) < 0.97) & (points[..., 1].min(axis=1) > 0.25) & (np.ptp(points[..., 0], axis=1) > 0.01)
            self.assertGreater(edge.sum(), 40, name)
            self.assertGreater(np.quantile(np.ptp(points[edge][..., 0], axis=1), 0.75) * 100.0, 1.2, name)

    def test_plaster_is_lost_in_two_or_three_pieces_that_no_two_walls_share(self):
        up, along = np.mgrid[1.5:239.0:3.0, -148.5:150.0:3.0]
        points = np.stack([np.zeros_like(up), up, along], axis=-1)
        for kind in ("brick", "brick_wet"):
            found = []
            for index in range(SPEC["walls"]["pieces"]):
                key = self.kit.rock().wall_key(kind, index)
                self.assertIn(len(rock.plaster_spots(key)), (2, 3), (kind, index))
                lost = rock.plaster_losses(key, points, rock.inside_of(points)) > 0.0
                self.assertTrue(0.03 < lost.mean() < 0.3, (kind, index, lost.mean()))
                self.assertFalse(lost[:, [0, -1]].any() or lost[-8:].any(), (kind, index))
                for other in found:
                    self.assertLess((lost & other).sum() / (lost | other).sum(), 0.75, (kind, index))
                found.append(lost)

    def test_rubble_and_fallen_bricks_lie_in_the_joint_of_a_brick_wall_and_the_floor(self):
        for name in ("look_wall_brick_a", "look_wall_brick_wet_e", "look_wall_brick_oiled_b"):
            far = self.made[name, 2]
            self.assertNotIn("look_floor_brick", far, name)
            foot = self.made[name, 0]["look_floor_brick"]
            points = foot[..., :3].reshape(-1, 3) * shapes.METRE
            self.assertLess(points[:, 0].max(), RULES["solid_reach_from_wall_cm"], name)
            self.assertLess(points[points[:, 0] > RULES["wall_reach_cm"], 1].max(), mine_kit.RUBBLE_BELOW_CM, name)
            self.assertGreater(len(scan_import.islands(foot)), 20, name)
            in_the_joint = points[(points[:, 0] < 1.0) & (np.abs(points[:, 2]) < 120.0)]
            self.assertGreater(in_the_joint[:, 1].min(), 9.0, name)

    def test_the_handle_of_a_pick_is_of_the_grey_wood_of_the_kit(self):
        handle = road.handle_of_wood(wood.log(np.random.default_rng(3), 80.0, 4.0, 8), [1])
        self.assertLess(handle[..., 11].max(), 0.55)
        self.assertGreater((handle[..., 8] / handle[..., 9]).min(), 3.0)

    def test_crumbs_of_plaster_lie_on_the_ground_below_and_out_of_the_way(self):
        for index in range(SPEC["walls"]["pieces"]):
            for level in range(2):
                made = rock.plaster_crumbs(SPEC["walls"]["kinds"]["brick"], self.kit.rock().wall_key("brick", index), level)
                points = made[..., :3].reshape(-1, 3) * shapes.METRE
                self.assertGreater(len(scan_import.islands(made)), (9, 2)[level], index)
                self.assertLess(points[:, 0].max(), RULES["solid_reach_from_wall_cm"], index)
                self.assertLess(points[:, 1].max(), mine_kit.RUBBLE_BELOW_CM, index)

    def test_no_cable_runs_into_the_broken_edge_of_a_block_of_rock(self):
        for name in (name for name in self.names if name.startswith("look_joint_out")):
            points = centimetres(self.made[name, 0])
            high = SPEC["line"]["high_cm"]
            beside = points[np.abs(points[:, 1] - high) < 30.0]
            self.assertGreater(beside[:, [0, 2]].min(), road.LINE_BEFORE_A_JOINT_CM + road.LINE_BOX_CM[1] / 2.0 - rock.HALF - 0.5, name)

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
                self.assertEqual(corners.shape[-1], 8 if material.startswith(road.SCAN) and not name.startswith(left.START) else 12, (name, material))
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

    def test_a_floor_meets_its_neighbour_at_every_distance(self):
        met = 0
        for (name, level), made in self.made.items():
            sides = name.split("_")[-3] if name.startswith("look_floor") else ""
            if level == 2 or len(sides) != 4 or set(sides) - {"0", "1"}:
                continue
            points, coarse = centimetres(made), centimetres(self.made[name, 2])
            for rock_there, (axis, sign) in zip(sides, ((0, 1), (2, 1), (0, -1), (2, -1))):
                if rock_there == "1":
                    continue
                here = points[np.abs(points[:, axis] - sign * rock.HALF) < 0.01]
                there = coarse[np.abs(coarse[:, axis] - sign * rock.HALF) < 0.01]
                along, first = np.unique(np.round(there[:, 2 - axis], 2), return_index=True)
                line = np.interp(here[:, 2 - axis], along, there[first, 1])
                self.assertLess(np.abs(here[:, 1] - line).max(), 0.005, (name, level, axis, sign))
                met += 1
        self.assertGreater(met, 100)


class BrokenEdgesTest(unittest.TestCase):
    MOST_STRETCH = 1.48

    @classmethod
    def setUpClass(cls):
        cls.rock = kit().rock()
        cls.names = [name for name in mine_kit.wanted(SPEC, ROOT)]

    def test_the_measures_know_a_stretched_picture_and_a_straight_edge(self):
        flat = np.array([[[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]])
        corners = np.concatenate([flat, np.zeros((1, 3, 3)), np.array([[[0.0, 0.0], [0.0, -1.0], [1.0, 0.0]]]) / 3.0], axis=-1)
        self.assertAlmostEqual(float(forms.stretch(corners, rock.TILE)[0]), 1.0, places=6)
        corners[..., 7] /= 4.0
        self.assertAlmostEqual(float(forms.stretch(corners, rock.TILE)[0]), 4.0, places=6)
        self.assertAlmostEqual(forms.straight_run([[0.0, 0.0], [10.0, 0.1], [20.0, 0.0], [30.0, 9.0]], 0.5), 20.0, places=6)

    def test_no_picture_on_a_roof_or_on_the_face_between_two_roofs_is_drawn_out(self):
        for name in self.names:
            parts = name.split("_")
            if parts[1] != "roof" or parts[2] == "boards":
                continue
            for level in range(3):
                made = rock.step(self.rock, float(parts[3]), "ab".index(parts[4]), level) if parts[2] == "step" else rock.roof(self.rock, *parts[2:6], level)
                for corners in ([made[road.SEAM]] if parts[2] == "step" else made.values()):
                    self.assertLess(forms.stretch(corners, rock.TILE).max(), self.MOST_STRETCH, (name, level))

    def test_no_large_part_of_a_roof_lies_on_one_level(self):
        for name in self.names:
            parts = name.split("_")
            if parts[1] != "roof" or parts[2] not in ("shale", "coal"):
                continue
            corners = next(iter(rock.roof(self.rock, *parts[2:6], 0).values()))
            points = corners[..., :3] * shapes.METRE
            size = np.linalg.norm(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]), axis=1)
            level = np.ptp(points[..., 1], axis=1) < 0.05
            self.assertLess(size[level].sum() / size.sum(), 0.04, name)

    def test_the_lower_edge_between_two_roofs_is_hidden_behind_a_log_from_wall_to_wall(self):
        for height in SPEC["roofs"]["steps_cm"]:
            for index in range(2):
                for level in range(3):
                    made = rock.step(self.rock, float(height), index, level)
                    edge, log = (made[name][..., :3].reshape(-1, 3) * shapes.METRE for name in (road.SEAM, wood.TIMBER))
                    front = edge[(edge[:, 0] > 0.0) & (edge[:, 1] < 3.0)]
                    self.assertGreater(len(front), 0, (height, index, level))
                    self.assertGreater(front[:, 1].min(), log[:, 1].min() + 2.0, (height, index, level))
                    self.assertLess(front[:, 0].max(), log[:, 0].max() - 3.0, (height, index, level))
                    self.assertGreater(np.ptp(log[:, 2]), 290.0, (height, index, level))
                    self.assertGreater(log[:, 1].min(), -14.0, (height, index, level))

    def test_no_slab_hangs_from_a_roof_beside_its_open_edge_like_a_loose_sheet(self):
        for name in (name for name in self.names if name.startswith("look_roof_shale_open_0101")):
            corners = next(iter(rock.roof(self.rock, *name.split("_")[2:6], 0).values()))
            beside = np.abs(corners[..., 0]) * shapes.METRE > rock.HALF - 35.0
            self.assertGreater(corners[..., 1][beside].min() * shapes.METRE, -7.0, name)

    def test_a_dark_broken_under_face_reaches_back_below_the_lower_roof(self):
        for height in (80, 150):
            for index in range(2):
                corners = rock.step(self.rock, float(height), index, 0)[road.SEAM]
                points = corners[..., :3] * shapes.METRE
                under = (shapes.flat_normals(points)[:, 1] < -0.8) & (points[..., 0].min(axis=1) < -15.0)
                self.assertGreater(under.sum(), 40, (height, index))
                self.assertLess(corners[under][..., 11].max(), 0.4, (height, index))

    def test_no_lone_face_of_a_wall_is_lit_as_if_it_were_turned_away(self):
        flat = np.array([[[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]]])
        corners = np.concatenate([flat, np.broadcast_to([1.0, 0.0, 0.0], (1, 3, 3)), np.zeros((1, 3, 6))], axis=-1)
        turned = rock.broken_flat(corners, rock.WALL_CREASE_DEG[0])[..., 3:6]
        self.assertGreater(turned[..., 0].min(), 0.6)
        self.assertGreater(turned[..., 1].min(), 0.6)

    def test_no_picture_on_a_wall_a_heap_or_a_fallen_stone_is_drawn_out(self):
        for name in self.names:
            parts = name.split("_")
            for level in range(3):
                if parts[1] == "wall" and parts[2] != "boards":
                    kind = "_".join(parts[2:-2] if parts[-2] == "top" else parts[2:-1])
                    make = self.rock.wall_top if parts[-2] == "top" else self.rock.wall
                    made = make(kind, rock.LETTERS.index(parts[-1]), level)
                elif parts[1] in ("heap", "fall"):
                    made = rock.heap(self.rock, rock.LETTERS.index(parts[2]), level, parts[1] == "fall")
                elif parts[1:3] == ["litter", "stones"]:
                    made = litter.stones(SPEC["litter"]["stones"], rock.LETTERS.index(parts[3]), level)
                elif parts[1:3] in (["litter", "alcove"], ["litter", "weak"]):
                    made = {material: corners for material, corners in litter.piece(SPEC, self.rock, ROOT, name, level).items() if material != wood.TIMBER}
                else:
                    continue
                for corners in made.values():
                    self.assertLess(forms.stretch(corners, rock.TILE).max(), self.MOST_STRETCH, (name, level))

    def lumps(self, corners):
        labels = scan_import.labelled(corners)
        whole = np.bincount(labels).argmax()
        return [corners[labels == label][..., :3].reshape(-1, 3) * shapes.METRE for label in np.unique(labels) if label != whole]

    def test_a_picture_is_laid_true_on_a_face_that_leans_half_way(self):
        points = np.array([[[0.0, 0.0, 0.0], [-0.1, 0.1, 0.0], [0.0, 0.0, 0.1]]])
        points = np.concatenate([points, np.array([[[0.0, 0.0, 0.0], [0.1, 0.1, 0.0], [0.0, 0.0, 0.1]]])])
        uv = np.stack([points[..., 2], 1.0 - points[..., 1]], axis=-1) * shapes.METRE / rock.TILE
        corners = np.concatenate([points, np.zeros_like(points), uv], axis=-1)
        self.assertGreater(forms.stretch(corners, rock.TILE).min(), 1.4)
        many = np.repeat(corners, forms.LEAST_FACES, axis=0)
        self.assertLess(forms.stretch(forms.relaid(many, 0, rock.TILE), rock.TILE).max(), 1.01)

    def test_loose_rock_lies_at_the_foot_of_walls_uneven_and_never_in_the_way(self):
        table = lay.laid(SPEC, ROOT)
        clear = RULES["clear_half_width_cm"]
        empty = []
        for name in (name for name in self.names if name.startswith("look_floor")):
            _, _, kind, key, corner, letter = name.split("_")
            bare = lay.kept_bare(table, name)
            corners = next(iter(rock.floor(self.rock, kind, f"{key}_{corner}", rock.LETTERS.index(letter), 0, bare=bare).values()))
            lumps = self.lumps(corners)
            for side, (axis, sign) in enumerate(((0, 1), (2, 1), (0, -1), (2, -1))):
                along = [lump[:, 2 - axis].mean() for lump in lumps if (sign * lump[:, axis]).min() > clear]
                if key[side] == "1" and side not in bare:
                    self.assertGreater(len(along), 3, (name, side))
                    empty.append(int((np.histogram(along, bins=12, range=(-rock.HALF, rock.HALF))[0] == 0).sum()))
                if side in bare:
                    self.assertEqual([at for at in along if abs(at) < clear], [], (name, side))
            for lump in lumps:
                self.assertGreater(np.abs(lump[:, [0, 2]]).max(axis=1).min(), clear, name)
        self.assertGreater(min(empty), 0)
        self.assertGreater(np.mean(empty), 4.0)

    def test_what_people_left_has_no_loose_rock_before_it(self):
        table = lay.laid(SPEC, ROOT)
        for row, column, side in SPEC["left"]["places"].values():
            floor = next(piece for piece in table["tiles"][f"{row},{column}"] if piece[0].startswith("look_floor"))
            self.assertIn((side - int(floor[4] // 90)) % 4, lay.kept_bare(table, floor[0]), (row, column))

    def test_the_wall_that_casts_the_shadow_never_stands_before_the_wall_that_is_seen(self):
        far = len(SPEC["levels"]) - 1
        for name in (name for name in self.names if name.startswith("look_wall") and "boards" not in name and "_top_" not in name):
            kind, index = "_".join(name.split("_")[2:-1]), rock.LETTERS.index(name[-1])
            near, casting = (next(iter(self.rock.wall(kind, index, level).values()))[..., :3] * shapes.METRE for level in (0, far))
            seen = np.unique(near.reshape(-1, 3), axis=0)
            seen = seen[np.abs(seen[:, 2]) < rock.HALF - 40.0]
            low, high = casting.min(axis=1), casting.max(axis=1)
            over = ((seen[:, None, 1:] >= low[None, :, 1:]) & (seen[:, None, 1:] <= high[None, :, 1:])).all(axis=-1)
            before = np.where(over, high[None, :, 0], -np.inf).max(axis=1) - seen[:, 0]
            self.assertLess(before.max(), 0.05, name)

    def test_an_alcove_is_a_deep_hollow_in_the_kits_own_rock_that_meets_any_wall(self):
        for name in SPEC["litter"]["alcoves"]:
            for level, least in enumerate((1500, 500, 250)):
                made = litter.piece(SPEC, self.rock, ROOT, f"look_litter_{name}", level)
                points = centimetres(made)
                self.assertGreater(mine_kit.count(made), least, (name, level))
                self.assertLess(points[:, 0].min(), -85.0, (name, level))
                self.assertLess(points[:, 0].max(), RULES["solid_reach_from_wall_cm"], (name, level))
                ends = points[np.abs(np.abs(points[:, 2]) - rock.HALF) < 0.01]
                self.assertTrue(len(ends) and np.abs(ends[:, 0]).max() < 0.01, (name, level))
                hollow = points[points[:, 0] < -40.0]
                self.assertLess(np.abs(hollow[:, 2]).max(), 125.0, (name, level))
                self.assertLess(hollow[:, 1].max(), 115.0, (name, level))

    def test_the_line_between_coal_and_stone_is_level_and_broken_in_small_steps(self):
        for name, kind in SPEC["walls"]["kinds"].items():
            if "calm_cm" not in kind:
                continue
            for index in range(SPEC["walls"]["pieces"]):
                _, points, lines, _ = self.rock.wall_points(name, index, 0)
                self.assertLess(np.abs(lines[0] - kind["coal_top_cm"]).max(), 2.5, (name, index))
                self.assertGreater(len(np.unique(lines[0].round(2))), 5, (name, index))
                self.assertGreater((np.diff(lines[0]) == 0.0).mean(), 0.2, (name, index))
                self.assertLess(np.abs(points[..., 1] - lines[0]).max(axis=1).min(), 1e-6, (name, index))

    def test_what_stands_where_two_walls_meet_keeps_out_of_the_way(self):
        for name in (name for name in self.names if name.startswith("look_joint")):
            way, kind, index = name.split("_")[2], "_".join(name.split("_")[3:-1]), rock.LETTERS.index(name[-1])
            for level in range(3):
                made = self.rock.joint(way, kind, index, level)
                self.assertEqual(wood.TIMBER in made, way == "line" or way == "in" and index == 0, (name, level))
                points = np.concatenate([corners[..., :3].reshape(-1, 3) for corners in made.values()]) * shapes.METRE
                self.assertLess(points[points[:, 1] > 30.0][:, [0, 2]].max(initial=0.0), 34.0, (name, level))
                for material, corners in made.items():
                    if material != wood.TIMBER:
                        self.assertLess(forms.stretch(corners, rock.TILE).max(), self.MOST_STRETCH, (name, level))

    def test_the_edge_of_a_block_of_rock_is_broken_in_chips_of_every_size_with_no_level_joint(self):
        for name in (name for name in self.names if name.startswith("look_joint_out")):
            kind, index = "_".join(name.split("_")[3:-1]), rock.LETTERS.index(name[-1])
            key = [10, list(SPEC["walls"]["kinds"]).index(kind), index, rock.JOINT_WAYS.index("out")]
            points, lost = rock.bitten(key, *rock.edge_grid(key, 0))
            outline = points[:, [3, 4]].mean(axis=1)[:, [0, 1]]
            self.assertLess(forms.straight_run(outline, 1.0), 85.0, name)
            self.assertGreater(np.ptp(points[..., 1], axis=1)[1:-1].min(), 1.0, name)
            tall = np.diff(points[:, 0, 1])
            self.assertGreater(tall.max() / tall.min(), 2.5, name)
            self.assertGreater(lost.max(), 5.0, name)
            self.assertLess(points[:, [0, -1]][..., [0, 2]].min(axis=-1).max(), -20.0, name)

    def test_every_face_of_a_broken_edge_looks_the_same_way_out(self):
        for index in range(2):
            for level in range(3):
                key = [10, 0, index, rock.JOINT_WAYS.index("out")]
                points = rock.bitten(key, *rock.edge_grid(key, level))[0]
                normals = rock.outward_from_the_edge(points)
                corners = rock.in_quads(np.concatenate([points, normals], axis=-1))[..., :3]
                sides = {(tuple(face[at]), tuple(face[(at + 1) % 3])) for face in corners for at in range(3)}
                self.assertEqual(len(sides), corners.shape[0] * 3, (index, level))
                faces = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
                self.assertGreater(faces[:, [0, 2]].sum(), 0.0, (index, level))

    def test_the_mouth_of_an_alcove_stands_behind_two_props_and_a_log(self):
        for name in SPEC["litter"]["alcoves"]:
            for level in range(3):
                made = litter.piece(SPEC, self.rock, ROOT, f"look_litter_{name}", level)
                wooden = made[wood.TIMBER][..., :3].reshape(-1, 3) * shapes.METRE
                for side in (-1.0, 1.0):
                    prop = wooden[(wooden[:, 2] * side > 90.0) & (wooden[:, 1] < 60.0)]
                    self.assertLess(prop[:, 1].min(), 0.0, (name, level))
                    self.assertLess(prop[:, 2].min() if side > 0.0 else -prop[:, 2].max(), 102.0, (name, level))
                    self.assertGreater(prop[:, 2].max() if side > 0.0 else -prop[:, 2].min(), 108.0, (name, level))
                log = wooden[np.abs(wooden[:, 2]) > 119.0]
                self.assertTrue(80.0 < log[:, 1].min() < 95.0 and log[:, 1].max() > 98.0, (name, level))

    def test_where_a_picture_changes_side_the_rock_is_dark_like_a_crack(self):
        flat = np.array([[[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 1.0]], [[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 1.0]]])
        corners = np.concatenate([flat, np.zeros((2, 3, 5)), np.ones((2, 3, 4))], axis=-1)
        made = forms.cracked(corners.copy(), np.array([0, 1]))
        self.assertEqual(made[0, :, 11].tolist(), [forms.SEAM_SHADE, 1.0, 1.0])
        self.assertEqual(forms.cracked(corners.copy(), np.array([0, 0]))[..., 11].min(), 1.0)

    def test_a_heap_is_low_with_separate_stones_and_its_slabs_are_sunk_and_askew(self):
        for index in range(SPEC["falls"]["heap"]["variants"]):
            made = rock.heap(self.rock, index, 0)
            corners = made[SPEC["floors"]["material"]]
            labels = scan_import.labelled(corners)
            whole = np.bincount(labels).argmax()
            ground = np.unique(corners[labels == whole][..., :3].reshape(-1, 3) * shapes.METRE, axis=0)
            self.assertLess(ground[:, 1].max(), 78.0, index)
            self.assertGreaterEqual(len(np.unique(labels)) - 1, 20, index)
            slabs = made[road.SEAM]
            self.assertGreater(len(scan_import.islands(slabs)), 3, index)
            for slab in scan_import.islands(slabs):
                points = np.unique(slab[..., :3].reshape(-1, 3) * shapes.METRE, axis=0)
                near = np.hypot(points[:, None, 0] - ground[None, :, 0], points[:, None, 2] - ground[None, :, 2]).argmin(axis=1)
                self.assertGreater((points[:, 1] < ground[near, 1]).mean(), 0.2, index)
                size = np.linalg.norm(np.cross(slab[:, 1, :3] - slab[:, 0, :3], slab[:, 2, :3] - slab[:, 0, :3]), axis=1)
                level = np.abs(shapes.flat_normals(slab[..., :3])[:, 1]) > 0.999
                self.assertLess(size[level].sum() / size.sum(), 0.2, index)


class CalmWallsTest(unittest.TestCase):
    KINDS = [name for name, kind in SPEC["walls"]["kinds"].items() if kind["material"] == road.SEAM]

    @classmethod
    def setUpClass(cls):
        cls.rock = kit().rock()

    def test_all_rock_is_one_scan_with_a_weak_relief_and_darker_than_sandstone(self):
        materials = SPEC["materials"]
        for layers in (road.SEAM, "look_shale", "look_fault"):
            for name in materials["layers"][layers]["layers"]:
                entry = materials["one"][name]
                self.assertEqual(entry["picture"], "kit_stone", name)
                self.assertLessEqual(entry["bumps"], 1.1, name)
                self.assertLess(np.mean(entry["tone"]), 82.0, name)

    def test_the_face_above_the_seam_is_nearly_flat(self):
        rocky = [name for name, kind in SPEC["walls"]["kinds"].items() if kind.get("paint") in rock.BED_PAINTS]
        self.assertEqual(len(rocky), 7)
        for kind in rocky:
            for index in range(SPEC["walls"]["pieces"]):
                _, points, lines, _ = self.rock.wall_points(kind, index, 0)
                above = points[points[..., 1].min(axis=1) > lines[0].max() + 8.0]
                self.assertGreater(len(above), 3, (kind, index))
                bend = np.abs(np.diff(above[:, 5:-5, 0], 2, axis=1))
                self.assertLess(np.quantile(bend, 0.95), 1.2, (kind, index))

    def test_the_rows_of_a_wall_stay_in_order_where_the_coal_is_cut_back(self):
        for kind in self.KINDS:
            for index in range(SPEC["walls"]["pieces"]):
                for level in range(3):
                    points = self.rock.wall_points(kind, index, level)[1]
                    self.assertGreater(np.diff(points[..., 1], axis=0).min(), 0.3, (kind, index, level))


class LostLimeTest(unittest.TestCase):
    PIECES = SPEC["walls"]["pieces"]

    def lost(self, index):
        up, along = np.mgrid[1.5:200.0:3.0, -148.5:150.0:3.0]
        key = kit().rock().wall_key("limewash", index)
        return up, along, rock.losses(key, up, along, rock.walls.eased(rock.HALF - np.abs(along), 0.0, 40.0))

    def test_lime_is_lost_in_few_large_pieces_that_rise_from_the_floor(self):
        for index in range(self.PIECES):
            up, _, loss = self.lost(index)
            parts, count = label(loss > 0.0)
            sizes = np.bincount(parts.ravel())[1:]
            self.assertGreater(sizes.max() / sizes.sum(), 0.8, (index, count))
            self.assertTrue((parts[0] == sizes.argmax() + 1).mean() > 0.9, index)
            self.assertLess((loss[(up > 60.0) & (up < 190.0)] > 0.0).mean(), 0.5, index)

    def test_no_two_walls_lose_their_lime_alike_and_all_meet_at_their_edges(self):
        found = [np.maximum(self.lost(index)[2], -25.0) for index in range(self.PIECES)]
        for one in range(self.PIECES):
            np.testing.assert_allclose(found[one][:, 0], found[0][:, 0], atol=1.5)
            for other in range(one):
                self.assertGreater(((found[one] > 0.0) != (found[other] > 0.0)).mean(), 0.02, (one, other))

    def test_the_picture_of_the_lime_holds_no_loss_of_its_own(self):
        self.assertEqual(SPEC["materials"]["one"]["lime_flaked"]["picture"], "kit_lime")
        self.assertNotIn("flaked", SPEC["pictures"])

    def test_the_edge_of_the_lime_is_cut_into_the_wall_and_has_a_thickness(self):
        made = kit().rock()
        for index in range(self.PIECES):
            corners = made.wall("limewash", index, 0)["look_lime"]
            key = made.wall_key("limewash", index)
            points = corners[..., :3] * shapes.METRE
            loss = rock.losses(key, points[..., 1], points[..., 2], rock.inside_of(points))
            self.assertLess(np.minimum(loss.max(axis=1), -loss.min(axis=1)).max(), 5.0, index)
            self.assertGreater(rock.lost_depth({"material": "look_lime"}, key, points).max(), 0.8, index)


class LivedInRockTest(unittest.TestCase):
    def shades(self, index):
        up, along = np.mgrid[238.0:2.0:-4.0, -148.0:149.0:4.0]
        points = np.stack([np.zeros_like(up), up, along], axis=-1)
        return up, along, rock.Lived([1, 3, index], points, rock.walls.eased(150.0 - np.abs(along), 0.0, 40.0))

    def test_nothing_dark_lies_on_a_wall_like_a_cloud(self):
        for index in range(8):
            up, _, lived = self.shades(index)
            chest = (up > 60.0) & (up < 190.0)
            self.assertGreater(np.quantile(lived.shade[chest], 0.05), 0.25, index)
            self.assertGreater((lived.shade[chest] > 0.7).mean(), 0.15, index)
            self.assertLess(lived.shade[up < 8.0].mean(), 0.8 * lived.shade[chest].mean(), index)

    def test_coal_is_a_seam_with_a_sharp_edge_and_none_of_it_lies_in_the_shale(self):
        made = kit().rock()
        for name in CalmWallsTest.KINDS:
            for index in range(8):
                kind, points, lines, inside = made.wall_points(name, index, 0)
                normals = np.broadcast_to([1.0, 0.0, 0.0], points.shape)
                coal = rock.seam_paint(kind, made.wall_key(name, index), points, normals, lines, inside)[..., 0]
                up = points[..., 1]
                self.assertGreater(coal[up < lines[0] - 0.01].min(), 0.6, (name, index))
                self.assertLess(coal[up > lines[0] + 2.6].max(), 0.01, (name, index))

    def test_soot_on_old_plaster_is_thin_and_the_oiled_brick_keeps_its_own(self):
        up, along = np.mgrid[238.0:2.0:-4.0, -148.0:149.0:4.0]
        points = np.stack([np.zeros_like(up), up, along], axis=-1)
        normals = np.broadcast_to([1.0, 0.0, 0.0], points.shape)
        kinds = SPEC["walls"]["kinds"]
        for name in ("brick", "brick_wet"):
            for index in range(8):
                paint = rock.brick_paint(kinds[name], [1, 7, index], points, normals, None, np.ones_like(up))
                self.assertLess(paint[..., 2].max(), 0.45, (name, index))
        self.assertNotIn("soot", kinds["brick_oiled"])

    def test_walls_meet_with_the_same_marks_at_their_edges(self):
        edges = [self.shades(index)[2].shade[:, 0] for index in range(8)]
        for other in edges[1:]:
            np.testing.assert_allclose(other, edges[0], atol=0.12)

    def test_water_runs_down_and_damp_rises(self):
        for index in range(8):
            up, _, lived = self.shades(index)
            self.assertGreater(lived.damp[up < 8.0].mean(), 0.9, index)
            self.assertLess(lived.damp[up > 190.0].mean(), 0.05, index)
            self.assertGreaterEqual(lived.run[up > 200.0].sum(), lived.run[(up > 20.0) & (up < 58.0)].sum() - 1e-6, index)

    def test_the_boards_of_a_weak_roof_are_the_kits(self):
        made = litter.failing_set(0)
        self.assertGreater(len(made), 5 * 60)
        self.assertEqual(made.shape[-1], 12)

    def test_every_prop_of_a_failing_set_holds_its_beam_and_every_loose_slab_hangs_in_the_roof(self):
        for level in range(3):
            made = litter.loose(ROOT, level)
            parts = [island[..., :3].reshape(-1, 3) * shapes.METRE for island in scan_import.islands(made[wood.TIMBER])]
            beams = np.concatenate([part for part in parts if np.ptp(part[:, 2]) > 100.0])
            for part in parts:
                if np.ptp(part[:, 1]) < 80.0 or np.ptp(part[:, 2]) > 100.0:
                    continue
                if part[:, 1].max() < 130.0:
                    self.assertTrue(any(other[:, 1].min() < part[:, 1].max() - 3.0 and np.linalg.norm(other[other[:, 1] < 104.0][:, [0, 2]].mean(axis=0) - part[part[:, 1] > 85.0][:, [0, 2]].mean(axis=0)) < 14.0 for other in parts if other[:, 1].min() > 60.0 and other[:, 1].min() < 100.0), level)
                    continue
                head = part[part[:, 1] > part[:, 1].max() - 4.0].mean(axis=0)
                self.assertGreater(part[:, 1].max(), beams[:, 1].min(), level)
                self.assertTrue(beams[:, 0].min() < head[0] < beams[:, 0].max(), level)
            for part in (island[..., :3].reshape(-1, 3) * shapes.METRE for island in scan_import.islands(made[litter.STONE])):
                self.assertTrue(part[:, 1].min() < 30.0 or part[:, 1].max() > 245.0, level)


class OldMaterialsTest(unittest.TestCase):
    def test_old_wood_is_more_grey_than_brown_and_darkest_at_its_foot(self):
        grey, brown, foot, chest = [], [], [], []
        for seed in range(12):
            painted = wood.toned(pole(1), [91, seed], "old")
            up = painted[..., 1] * shapes.METRE
            high, low = (up > 138.0) & (up < 160.0), up < 14.0
            grey.append(painted[..., 8][high].mean())
            brown.append(painted[..., 9][high].mean())
            foot.append(painted[..., 11][low].mean())
            chest.append(painted[..., 11][high].mean())
        self.assertGreater(np.mean(grey), 2.0 * np.mean(brown))
        self.assertLess(np.mean(foot), 0.55 * np.mean(chest))
        tone = SPEC["materials"]["one"]["wood_grey"]["tone"]
        self.assertGreater(tone[2], tone[0])

    def test_rust_of_a_pipe_is_dark_and_its_joints_are_worn_to_bare_iron(self):
        self.assertLess(max(SPEC["materials"]["one"]["pipe_rust"]["tone"]), 50)
        plain = litter.rusty(pole(1), [1])
        worn = litter.rusty(pole(1), [1], litter.BARE_PART)
        self.assertGreater((worn[..., 10] / worn[..., 8]).max(), 1.3)
        self.assertLess((plain[..., 10] / plain[..., 8]).max(), 1.05)

    def test_the_foot_of_a_heap_is_ragged_and_its_sides_run_out_under_the_floor(self):
        made = kit().rock()
        for index in range(SPEC["falls"]["heap"]["variants"]):
            corners = rock.heap(made, index, 0)[SPEC["floors"]["material"]]
            labels = scan_import.labelled(corners)
            ground = corners[labels == np.bincount(labels).argmax()][..., :3].reshape(-1, 3) * shapes.METRE
            side = ground[np.abs(ground[:, 2]) > rock.HEAP_CM[2] / 2.0 - 0.1]
            self.assertLess(side[:, 1].max(), 0.0, index)
            out = [ground[(np.abs(ground[:, 2] - along) < 0.1) & (ground[:, 1] > 1.0)][:, 0].max() for along in np.unique(ground[:, 2].round(2)) if abs(along) < 60.0]
            self.assertGreater(np.ptp(out), 6.0, index)

    def test_loose_stones_lie_over_the_ends_of_the_torn_track(self):
        corners = track.piece(SPEC, "look_rail_wreck", 0)[SPEC["rail"]["material"]]
        middles = [island[..., 0].mean() * shapes.METRE for island in scan_import.islands(corners)]
        near = sum(along < -75.0 for along in middles)
        self.assertGreater(len(middles), 40)
        self.assertGreater(near, 12)


class WornWoodTest(unittest.TestCase):
    def test_soot_and_damp_on_wood_keep_the_grain_of_the_wood(self):
        one = SPEC["materials"]["one"]
        layers = SPEC["materials"]["layers"][wood.TIMBER]["layers"]
        self.assertEqual({one[name]["picture"] for name in layers}, {"kit_wood"})
        self.assertEqual({one[name]["bumps"] for name in layers}, {1.9})

    def test_a_post_is_black_with_damp_up_to_the_knee_in_every_style(self):
        for style in wood.STYLES:
            low, above = [], []
            for seed in range(8):
                painted = wood.toned(pole(1), [93, seed], style)
                up = painted[..., 1] * shapes.METRE
                low.append(painted[..., 11][(up > 14.0) & (up < 24.0)].mean())
                above.append(painted[..., 11][(up > 138.0) & (up < 160.0)].mean())
            self.assertLess(np.mean(low), 0.4 * np.mean(above), style)

    def test_no_cloud_of_light_or_dark_lies_across_wood_between_its_joints(self):
        lying = shapes.moved(pole(1), shapes.turn("x", 90.0), (0.0, 2.05, -1.8))
        for style in wood.STYLES:
            for seed in range(6):
                beam, post = wood.toned(lying, [94, seed], style), wood.toned(pole(2), [94, seed], style)
                side = (np.abs(beam[..., 4]) < 0.3) & (np.abs(beam[..., 2]) < 1.2)
                self.assertLess(np.log(beam[..., 11][side]).std(), 0.16, (style, seed))
                up = post[..., 1] * shapes.METRE
                self.assertLess(np.log(post[..., 11][(up > 138.0) & (up < 160.0)]).std(), 0.16, (style, seed))

    def test_a_beam_is_dark_at_its_joints_and_below_and_pale_between(self):
        lying = shapes.moved(pole(1), shapes.turn("x", 90.0), (0.0, 2.05, -1.8))
        for seed in range(6):
            beam = wood.toned(lying, [94, seed], "old")
            body = np.abs(shapes.flat_normals(beam[..., :3])[:, 2]) < 0.5
            along, facing, shade = np.abs(beam[body][..., 2]), beam[body][..., 4], beam[body][..., 11]
            self.assertLess(shade[along > 1.66].mean(), 0.75 * shade[along < 1.2].mean(), seed)
            self.assertLess(shade[(along < 1.2) & (facing < -0.7)].mean(), 0.75 * shade[(along < 1.2) & (np.abs(facing) < 0.4)].mean(), seed)

    def test_the_picture_of_wood_keeps_its_grain_and_loses_its_clouds(self):
        size = 256
        down, across = np.mgrid[0:size, 0:size] / size
        cloud, grain = 0.3 * np.sin(2.0 * np.pi * down), 0.1 * np.sin(64.0 * np.pi * across)
        made = np.log(mine_kit.calmed(np.exp(cloud + grain - 1.0)[..., None].repeat(3, axis=2), {"pixels": 12.0, "share": 0.65})[..., 0])
        self.assertLess(np.ptp(made.mean(axis=1)), 0.5 * np.ptp(cloud))
        self.assertGreater(np.ptp(made.mean(axis=0)), 0.95 * np.ptp(grain))

    def test_no_two_boards_have_one_tone_and_their_edges_are_pale_in_places(self):
        tones, edges = [], []
        for index in range(4):
            for island in scan_import.islands(wood.boards_wall(SPEC, index, 0)[wood.TIMBER]):
                if len(island) < 40:
                    continue
                points = island[..., :3] * shapes.METRE
                long = np.linalg.norm(points - np.roll(points, 1, axis=1), axis=-1).max(axis=1)
                wide = np.linalg.norm(np.cross(points[:, 1] - points[:, 0], points[:, 2] - points[:, 0]), axis=1) / long
                chest = (points[..., 1].mean(axis=1) > 80.0) & (long > 20.0)
                tones.append(island[chest & (wide > 5.0)][..., 11].mean())
                edges.append(island[chest & (wide < 1.4)][..., 11] / tones[-1])
        self.assertGreater(np.std(np.log(tones)), 0.25)
        edges = np.concatenate(edges)
        self.assertGreater((edges > 1.5).mean(), 0.12)
        self.assertGreater((edges < 1.2).mean(), 0.15)

    def test_the_ends_of_the_logs_on_a_cap_are_round_near_the_eye(self):
        for height in SPEC["timber"]["packing"]["heights_cm"]:
            corners = np.concatenate(list(wood.packing(SPEC, float(height), 0, 0).values()))
            ends = corners[np.abs(shapes.flat_normals(corners[..., :3])[:, 0]) > 0.45]
            around = [len(np.unique(island[..., :3].reshape(-1, 3).round(4), axis=0)) for island in scan_import.islands(ends) if len(island) > 3]
            self.assertGreater(len(around), 10, height)
            self.assertGreaterEqual(np.median(around), 16, height)


class JoinedTimberTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.poles = kit().poles()
        names = [name for name in mine_kit.wanted(SPEC, ROOT) if name.startswith("look_set_") and "broken" not in name]
        cls.sets = {(name, level): wood.timber_set(SPEC, cls.poles, "_".join(name.split("_")[2:-1]), rock.LETTERS.index(name[-1]), level) for name in names for level in range(3)}

    @staticmethod
    def wooden(made):
        return np.concatenate([corners for name, corners in made.items() if name in (wood.TIMBER, wood.TIMBER_LIMED)])

    def test_every_post_goes_deep_into_the_ground_at_every_distance(self):
        for (name, level), made in self.sets.items():
            posts = [post for post in wood.posts_and_beams(self.wooden(made))[0] if post.foot < 10.0]
            self.assertTrue(posts or "cribbed" in name, name)
            for post in posts:
                self.assertLess(post.foot, -8.0, (name, level))

    def test_a_collar_of_dirt_lies_round_every_post_keeps_out_of_the_way_and_throws_no_shadow(self):
        for (name, level), made in self.sets.items():
            posts = [post for post in wood.posts_and_beams(self.wooden(made))[0] if post.foot < 10.0]
            self.assertEqual(debris.COLLAR in made, bool(posts) and level < 2, (name, level))
            if debris.COLLAR not in made:
                continue
            points = made[debris.COLLAR][..., :3].reshape(-1, 3) * shapes.METRE
            self.assertGreater(np.abs(points[:, 2]).min(), RULES["clear_half_width_cm"], (name, level))
            self.assertLess(points[:, 1].max(), 24.0, (name, level))
            for post in posts:
                near = np.linalg.norm(points[:, [0, 2]] - post.base[0], axis=1) < post.base[1] + 20.0
                self.assertGreater(near.sum(), 30, (name, level))
            self.assertLessEqual(len(made[debris.COLLAR]) + 24 * len(posts), SPEC["timber"]["feet"]["triangles"][level], (name, level))

    def test_the_head_of_a_post_falls_away_from_its_beam_and_is_not_cut_level(self):
        for (name, level), made in self.sets.items():
            if level:
                continue
            posts, beams = wood.posts_and_beams(self.wooden(made))
            for post in posts:
                beam = wood.beam_over(post, beams)
                if beam is None:
                    continue
                points = self.wooden(made)[post.at][..., :3].reshape(-1, 3) * shapes.METRE
                beside = np.abs(beam.away(points[:, 0], points[:, 2])) > beam.half + 2.0
                self.assertLess(points[beside, 1].max(initial=0.0), post.top - 1.0, (name, level))

    def test_a_beam_lies_on_its_posts_with_a_flat_seat(self):
        for (name, level), made in self.sets.items():
            if level or without_scanned_poles(name) or "split_post" in name:
                continue
            whole = self.wooden(made)
            posts, beams = wood.posts_and_beams(whole)
            for (at, _), seat in wood.seats_of(posts, beams).items():
                beam = whole[beams[at].at]
                points = beam[..., :3].reshape(-1, 3) * shapes.METRE
                over = points[seat.side * points[:, 2] > seat.inner + wood.SEAT_CM / wood.SEAT_SLOPE]
                low = over[:, 1].min()
                self.assertGreater((over[:, 1] < low + 0.05).sum(), 6, name)

    def test_nothing_new_hangs_over_the_way(self):
        for (name, level), made in self.sets.items():
            self.assertEqual(mine_kit.in_the_way(SPEC, name, made), "", (name, level))


class WoodAndLitterTest(unittest.TestCase):
    def test_a_post_is_dark_with_coal_at_its_foot_and_bare_wood_above_the_hip(self):
        post = pole(1)
        for seed in range(6):
            for style in ("old", "new", "limed", "sawn"):
                painted = wood.toned(post, [91, seed], style)
                up = painted[..., 1] * shapes.METRE
                foot, chest = up < 14.0, (up > 138.0) & (up < 160.0)
                self.assertGreater(painted[..., 10][foot].mean(), 0.75, (seed, style))
                self.assertLess(painted[..., 11][foot].mean(), 0.6 * painted[..., 11][chest].mean(), (seed, style))

    def test_two_posts_of_one_form_carry_the_picture_of_wood_at_places_of_their_own(self):
        post = pole(1)
        places = []
        for seed in range(12):
            made = wood.toned(post, [91, seed], "old")
            side = np.abs(shapes.flat_normals(made[..., :3])[:, 1]) < 0.3
            places.append(made[side][0, 0, 6:8] % 1.0)
        apart = [np.linalg.norm(one - two) for at, one in enumerate(places) for two in places[:at]]
        self.assertGreater(np.median(apart), 0.25)

    def test_corner_posts_beside_each_other_are_not_alike(self):
        for tile, pieces in lay.laid(SPEC, ROOT)["tiles"].items():
            posts = [piece for piece in pieces if piece[0].startswith("look_quoin_")]
            for at, one in enumerate(posts):
                for two in posts[:at]:
                    beside = one[1] == two[1] or one[2] == two[2]
                    self.assertFalse(beside and one[0] == two[0], tile)

    def test_a_mark_healed_in_a_picture_is_gone_and_the_rest_stays(self):
        picture = np.full((100, 100, 3), 0.5)
        picture[48:52, 40:60] = 0.0
        made = mine_kit.healed(picture, [[0.5, 0.5, 0.2, 0.1, 0.25]])
        self.assertGreater(made.min(), 0.45)
        np.testing.assert_allclose(mine_kit.healed(picture, []), picture)

    def test_plaster_and_mud_have_a_grain_finer_than_their_scans(self):
        for name in ("kit_lime", "kit_mud"):
            told = SPEC["pictures"]["plain"][name]["grit"]
            flat = np.full((256, 256, 3), 0.5)
            color, bumps = mine_kit.gritted(flat, np.broadcast_to([0.5, 0.5, 1.0], flat.shape), told, 256)
            self.assertGreater(np.abs(np.diff(color[..., 0], axis=1)).mean(), 0.02, name)
            self.assertGreater(np.abs(bumps[..., 0] - 0.5).mean(), 0.01, name)

    def test_a_split_board_is_shut_and_has_no_straight_edge_across_its_end(self):
        for seed in range(12):
            for wide, thick in ((16.0, 2.6), (2.6, 16.0)):
                for rows in (1, 2):
                    made = wood.board(np.random.default_rng(seed), 120.0, wide, thick, rows, (4.0, 5.0))
                    self.assertEqual(shapes.open_edges(made), 0, (seed, wide, rows))
                    self.assertGreater(shapes.volume(made), 0.0, (seed, wide, rows))
                    points = made[..., :3].reshape(-1, 3) * shapes.METRE
                    broad = 0 if wide > thick else 2
                    for end in (points[points[:, 1] > 115.0 + 0.01], points[points[:, 1] < 4.0 - 0.01]):
                        front = end[end[:, 2 - broad] > end[:, 2 - broad].mean()]
                        edge = np.unique(np.round(front[:, [broad, 1]], 3), axis=0)
                        self.assertGreaterEqual(len(edge), 5, (seed, wide, rows))
                        self.assertLess(forms.straight_run(edge, 0.2), 0.8 * 16.0, (seed, wide, rows))

    def test_a_short_log_is_not_cut_square(self):
        for seed in range(12):
            made = wood.log(np.random.default_rng(seed), 50.0, 12.0, 8)
            self.assertEqual(shapes.open_edges(made), 0, seed)
            self.assertGreater(shapes.volume(made), 0.0, seed)
            points = np.unique(np.round(made[..., :3].reshape(-1, 3) * shapes.METRE, 3), axis=0)
            for end in (points[points[:, 1] < 25.0], points[points[:, 1] > 25.0]):
                self.assertGreater(np.ptp(end[:, 1]), 0.7, seed)
                self.assertLess(np.ptp(end[:, 1]), 6.0, seed)

    def test_the_ends_of_a_cap_are_hewn_and_its_middle_and_every_post_stay(self):
        lying = shapes.moved(pole(1), shapes.turn("x", 90.0), (0.0, 2.05, -1.8))
        standing = shapes.moved(pole(2), None, (3.0, 0.0, 0.0))
        for corners, upright in ((lying, False), (standing, True)):
            made = wood.hewn({"pole": corners, timber.IRON: corners[:2]}, ("pole", timber.FRESH), [1, 2, 3])
            np.testing.assert_array_equal(made[timber.IRON], corners[:2])
            axis = 1 if upright else 2
            before, after = corners[..., :3].reshape(-1, 3) * shapes.METRE, made["pole"][..., :3].reshape(-1, 3) * shapes.METRE
            along = before[:, axis] - before[:, axis].min()
            middle = (along > 20.0) & (along < 340.0)
            np.testing.assert_allclose(after[middle], before[middle], atol=1e-9)
            for end, stays in ((along < 0.1, upright), (along > 359.9, upright)):
                if stays:
                    np.testing.assert_allclose(after[end], before[end], atol=1e-9)
                else:
                    self.assertGreater(np.ptp(after[end][:, axis]), 0.7)
                    self.assertLess(np.abs(after[end] - before[end]).max(), 9.0)

    def test_no_wood_gives_back_as_much_light_as_the_palest_rock(self):
        one = SPEC["materials"]["one"]
        rock_light = min(light_of(one[name]) for name in ("stone_shale", "stone_fault"))
        shade = np.mean([wood.toned(pole(1), [91, seed], "old")[..., 11].mean() for seed in range(12)])
        for name in WOODS:
            self.assertLess(shade * light_of(one[name]), 0.75 * rock_light, name)

    def test_the_grain_of_wood_is_not_drowned_by_its_gloss(self):
        shade = np.mean([wood.toned(pole(1), [91, seed], "old")[..., 11].mean() for seed in range(12)])
        for name in WOODS[:3]:
            entry = SPEC["materials"]["one"][name]
            self.assertLess(GLOSS_OF_ROUGH_WOOD * entry["shine"], 0.5 * shade * light_of(entry), name)

    def test_a_sawn_end_carries_its_picture_undistorted(self):
        for corners in (wood.log(np.random.default_rng(3), 200.0, 18.0, 9), wood.prism(200.0, 16.0, 16.0)):
            made = wood.toned(corners, [91, 2], "old")
            lids = np.abs(shapes.flat_normals(made[..., :3])[:, 1]) > 0.93
            self.assertGreater(int(lids.sum()), 3)
            self.assertLess(forms.stretch(made[lids], 100.0 * wood.SAWN_M).max(), 1.2)

    def test_no_slab_lies_in_a_post(self):
        rng = np.random.default_rng(5)
        for _ in range(400):
            along = litter.between_posts(rng, rng.uniform(-90.0, 90.0), 40.0)
            self.assertGreaterEqual(min(abs(along - post) for post in litter.POSTS_CM), litter.CLEAR_OF_A_POST_CM + 13.9)

    def test_water_is_seen_where_it_is_heard(self):
        table = lay.laid(SPEC, ROOT)
        for tile in SPEC["floors"]["standing"]["tiles"]:
            self.assertTrue(table["tiles"][tile][0][0].startswith("look_floor_drain_"), tile)

    def test_grain_runs_along_a_post_at_the_scale_it_has_across_it(self):
        post = wood.toned(pole(1), [91, 1], "old")
        side = post[np.abs(shapes.flat_normals(post[..., :3])[:, 1]) < 0.3]
        up, turned = np.ptp(side[..., 1], axis=1), np.ptp(side[..., 7], axis=1)
        along = np.median(turned / up)
        around = np.hypot(np.ptp(side[..., 0], axis=1), np.ptp(side[..., 2], axis=1))
        across = np.median((np.ptp(side[..., 6], axis=1) / np.maximum(around, 1e-9))[around > 0.02])
        self.assertTrue(0.5 < along / across < 1.6, (along, across))

    def test_the_picture_of_wood_is_quiet_and_split_along_its_grain(self):
        entry = SPEC["pictures"]["plain"]["kit_wood"]
        dark = mine_kit.streaks(entry["streaks"], 256)
        self.assertLess(np.quantile(dark, 0.95) - np.quantile(dark, 0.05), 0.4)
        self.assertLess(entry["grain"], 1.5)
        depth = mine_kit.splits(entry["splits"], 512)
        self.assertTrue(0.0005 < (depth > 0.3).mean() < 0.05, (depth > 0.3).mean())
        self.assertGreater(int((depth > 0.0).any(axis=1).sum()), 200)
        brown = np.array(SPEC["materials"]["one"]["wood_brown"]["tone"], dtype=float)
        self.assertLess(brown.max() / brown.min(), 1.5)

    def test_the_picture_of_the_rock_keeps_its_shape_and_only_its_pale_veins_are_darker(self):
        for name, entry in SPEC["pictures"]["rock"].items():
            self.assertNotIn("bent", entry, name)
        size = 256
        picture = np.full((size, size, 3), 0.2)
        picture[100:102] = 0.8
        made = mine_kit.without_veins(picture, SPEC["pictures"]["rock"]["wall_coal"]["veins"], size)
        self.assertLess(made[100:102].max(), 0.6)
        np.testing.assert_allclose(made[:80], picture[:80], atol=0.01)
        np.testing.assert_allclose(made[122:], picture[122:], atol=0.01)


class TrackTest(unittest.TestCase):
    NAMES = (*lay.rails(SPEC), "look_rail_wreck")

    def test_no_piece_of_the_track_stands_higher_than_the_rail_did(self):
        for name in self.NAMES:
            for level in range(len(SPEC["levels"])):
                made = track.piece(SPEC, name, level)
                self.assertLessEqual(track.highest_cm(made), SPEC["rail"]["most_high_cm"] + 0.05, (name, level))
                self.assertLessEqual(mine_kit.count(made), SPEC["rail"]["triangles"][level], (name, level))

    def test_a_rail_is_dark_rust_and_worn_bare_over_its_whole_head_with_an_uneven_edge(self):
        for name in lay.rails(SPEC)[:SPEC["rail"]["straight"]]:
            iron = track.piece(SPEC, name, 0)[track.IRON]
            points = iron[..., :3] * shapes.METRE
            aside = np.abs(np.abs(points[..., 2]) - SPEC["rail"]["gauge_cm"] / 2.0)
            head = (iron[..., 4] > 0.97) & (aside < 1.6) & (points[..., 1] > 8.0)
            middle, edge = head & (aside < track.WORN_WHOLE_CM + 0.01), head & (aside > 1.2)
            self.assertGreater((iron[middle][..., 11] > 0.4).mean(), 0.6, name)
            self.assertTrue(0.25 < iron[edge][..., 11].mean() < 0.6, name)
            self.assertGreater(iron[edge][..., 11].std(), 0.04, name)
            side = (np.abs(iron[..., 4]) < 0.3) & (points[..., 1] > 4.0)
            self.assertLess(iron[side][..., 11].max(), 0.2, name)
            contrast = iron[middle][..., 8:11].mean() / iron[side][..., 8:11].mean()
            self.assertTrue(1.3 < contrast < 4.0, (name, contrast))
            head = points[(points[..., 1] > 8.0) & (points[..., 2] > 0.0)]
            self.assertTrue(3.4 < np.ptp(head[:, 2]) < 4.0, name)
            foot = points[(points[..., 1] < 4.0) & (points[..., 2] > 0.0)]
            self.assertGreater(np.ptp(foot[:, 2]), 6.0, name)

    def test_the_rust_of_a_rail_has_no_stripes_across_it(self):
        for name in lay.rails(SPEC)[:SPEC["rail"]["straight"]]:
            iron = track.piece(SPEC, name, 0)[track.IRON]
            points = iron[..., :3] * shapes.METRE
            side = (np.abs(iron[..., 4]) < 0.3).all(axis=1) & (np.ptp(points[..., 0], axis=1) > 10.0)
            light = iron[side][..., 8:11].mean(axis=-1)
            across = np.abs(points[side][:, :, None, 1] - points[side][:, None, :, 1]) < 0.2
            unlike = np.abs(np.log(light[:, :, None] / light[:, None, :]))[across]
            self.assertLess(np.quantile(unlike, 0.95), 0.2, name)

    def test_the_torn_rails_are_straight_up_to_where_they_are_torn_and_coal_lies_by_the_tub(self):
        made = track.piece(SPEC, "look_rail_wreck", 0)
        points = made[track.IRON][..., :3].reshape(-1, 3) * shapes.METRE
        held = points[(points[:, 0] > -100.0) & (points[:, 0] < -50.0) & (points[:, 2] > 0.0) & (points[:, 1] > 6.5)]
        self.assertLess(np.abs(held[:, 2].max() - SPEC["rail"]["gauge_cm"] / 2.0 - 1.85), 1.0)
        ground = made[SPEC["rail"]["material"]]
        coal = [island for island in scan_import.islands(ground) if island[..., 9].min() > 0.94 and len(island) < 12]
        self.assertGreater(len(coal), 90)
        self.assertLess(max(island[..., 1].max() for island in coal) * shapes.METRE, 7.5)

    def test_two_straight_pieces_are_not_alike_and_some_sleeper_is_not_whole(self):
        counts = {name: len(track.piece(SPEC, name, 0)[wood.TIMBER]) for name in lay.rails(SPEC)[:SPEC["rail"]["straight"]]}
        self.assertGreater(len(set(counts.values())), 1, counts)

    def test_the_ground_of_any_two_pieces_meets_at_the_joint(self):
        told = SPEC["rail"]
        for name in lay.rails(SPEC)[:told["straight"]]:
            ground = track.piece(SPEC, name, 0)[told["material"]]
            for end in (-1.5, 1.5):
                at = np.abs(ground[..., 0] - end) < 1e-6
                near = at & (np.abs(ground[..., 2]) < 0.4)
                across = np.abs(ground[..., 2][near]) * shapes.METRE
                self.assertLess(np.abs(ground[..., 1][near] * shapes.METRE - told["high_cm"] - track.banked(told, across)).max(), 0.05, (name, end))

    def test_rails_lie_half_in_the_dirt_and_are_no_metal_that_turns_black(self):
        told = SPEC["rail"]
        self.assertIn(track.IRON, SPEC["materials"]["one"])
        for name in lay.rails(SPEC)[:told["straight"]]:
            ground = track.piece(SPEC, name, 0)[told["material"]].reshape(-1, 12)
            beside = np.abs(np.abs(ground[:, 2]) * shapes.METRE - told["gauge_cm"] / 2.0) < 4.0
            high = np.median(ground[beside, 1]) * shapes.METRE
            foot = told["top_cm"] - 0.2
            self.assertTrue(0.3 < (high - foot) / told["rail_cm"] < 0.75, (name, high))

    def test_the_torn_track_begins_under_the_ground_and_its_rails_keep_a_worn_line(self):
        told = SPEC["rail"]
        made = track.piece(SPEC, "look_rail_wreck", 0)
        points = made[track.IRON][..., :3].reshape(-1, 3) * shapes.METRE
        start = points[points[:, 0] < -track.HALF + 0.5]
        self.assertTrue(len(start))
        self.assertLess(start[:, 1].max(), -2.0)
        shine = made[track.IRON][..., 11]
        self.assertGreater(shine.max(), 0.25)


class LeftTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.kit = kit()
        cls.table = lay.laid(SPEC, ROOT)
        cls.names = sorted(SPEC["left"]["places"])
        cls.reach = RULES["solid_reach_from_wall_cm"]

    def made(self, name, level):
        return left.piece(self.kit, self.table, name, level), left.site_of(self.kit, self.table, name)

    def test_no_group_stands_further_than_35_cm_from_its_wall_at_any_distance(self):
        self.assertEqual(self.reach, 35)
        for name in self.names:
            for level in range(len(SPEC["levels"])):
                made, site = self.made(name, level)
                self.assertEqual(left.faults(site, made, self.reach, False), [], (name, level))

    def test_every_part_of_a_group_rests_on_the_ground_hangs_on_the_wall_or_touches_a_part_that_does(self):
        for name in self.names:
            made, site = self.made(name, 0)
            self.assertEqual(left.faults(site, made, self.reach), [], name)

    def test_a_part_lifted_off_the_ground_and_one_pulled_into_the_way_are_named(self):
        made, site = self.made("look_things_small_f_a", 0)
        lifted = {name: corners.copy() for name, corners in made.items()}
        lifted[left.BUCKET][..., 1] += 0.2
        self.assertTrue(any("floats" in fault for fault in left.faults(site, lifted, self.reach)))
        pulled = {name: corners.copy() for name, corners in made.items()}
        pulled[left.BUCKET][..., 0] += 0.3
        self.assertTrue(any("from the wall" in fault for fault in left.faults(site, pulled, self.reach)))

    def test_every_group_casts_a_shadow_from_a_few_triangles_and_is_drawn_in_few_materials(self):
        far = len(SPEC["levels"]) - 1
        for name in self.names:
            most = mine_kit.budget(SPEC, name)
            counts = [mine_kit.count(self.made(name, level)[0]) for level in range(far + 1)]
            self.assertTrue(0 < counts[far] <= most[far], (name, counts))
            self.assertTrue(counts[far] < counts[1] < counts[0], (name, counts))
            self.assertLessEqual(len(self.made(name, 0)[0]), 4, name)
            self.assertLessEqual(len(self.made(name, far)[0]), 2, name)

    def test_each_road_of_the_trial_has_one_own_thing_and_no_two_groups_share_a_wall(self):
        places = SPEC["left"]["places"]
        walls_taken = [tuple(place) for place in places.values()]
        self.assertEqual(len(set(walls_taken)), len(walls_taken))
        mine = lay.Mine(SPEC, ROOT)
        own = [mine.letter((row, column)) for name, (row, column, side) in places.items() if "_own_" in name]
        self.assertEqual(sorted(own), sorted(set(own)))
        for name, (row, column, side) in places.items():
            self.assertTrue(mine.rock_sides((row, column))[side], name)
            self.assertIn(mine.letter((row, column)), name.split("_")[3], name)

    def test_something_a_person_left_is_seen_from_every_tile(self):
        mine = lay.Mine(SPEC, ROOT)
        self.assertEqual(lay.bare(mine), [])
        without = lay.bare(mine, ("look_things_own", "look_things_small"))
        self.assertGreater(len(without), 100)
        for tile in ((13, 9), (3, 6), (3, 8), (13, 2)):
            self.assertIn(tile, without)

    def test_used_groups_are_small_all_different_and_stand_apart(self):
        used, places = SPEC["left"]["used"], SPEC["left"]["places"]
        self.assertEqual(sorted(used), sorted(name for name in places if name.startswith(left.USED_START)))
        clear = {}
        for name, parts in used.items():
            self.assertTrue(3 <= len(parts) <= 6, (name, len(parts)))
            clear[name] = json.dumps(sorted((left.kind_of(told), told[left.kind_of(told)]) for told in parts), default=str)
        self.assertEqual(len(set(clear.values())), len(clear))
        mine = lay.Mine(SPEC, ROOT)
        for name in used:
            row, column, side = places[name]
            self.assertNotIn(mine.cell((row, column)), lay.WEAK, name)
            for other, (beside, across, _) in places.items():
                if other != name:
                    self.assertGreaterEqual(abs(beside - row) + abs(across - column), 2, (name, other))
        taken = {(row, column) for row, column, _ in places.values()}
        self.assertLess(len(taken), len(mine.tiles) / 4)

    def test_used_groups_throw_their_shadow_from_a_handful_of_triangles(self):
        far = len(SPEC["levels"]) - 1
        self.assertLessEqual(SPEC["left"]["triangles"]["used"][far], 90)
        for name in SPEC["left"]["used"]:
            made, _ = self.made(name, far)
            self.assertEqual(list(made), [left.SHEET], name)


class MadeTest(unittest.TestCase):
    def test_a_tile_without_a_floor_or_with_two_is_named(self):
        table = lay.laid(SPEC, ROOT)
        self.assertEqual(lay.incomplete(SPEC, ROOT, table), [])
        key = next(iter(table["tiles"]))
        floor = table["tiles"][key].pop(0)
        self.assertEqual(len(lay.incomplete(SPEC, ROOT, table)), 1)
        table["tiles"][key] += [floor, floor]
        self.assertEqual(len(lay.incomplete(SPEC, ROOT, table)), 1)

    def test_a_missing_file_a_material_without_a_file_and_one_without_stains_are_named(self):
        import tempfile

        table = {"tiles": {"1,8": [["look_rail_wreck", 0.0, 0.0, 0.0, 0.0]]}, "fallen": {}}
        with tempfile.TemporaryDirectory() as folder:
            made = Path(folder)
            (made / "meshes").mkdir()
            (made / "materials").mkdir()
            pieces = {"look_floor_coal": np.zeros((1, 3, 12)), "iron": np.zeros((1, 3, 12)), "look_timber": np.zeros((1, 3, 12))}
            for ending in SPEC["levels"][:-1]:
                (made / "meshes" / f"look_rail_wreck{ending}.glb").write_bytes(glb.written("look_rail_wreck" + ending, pieces))
            (made / "materials" / "look_timber.material.json").write_text("{}", encoding="utf-8")
            marks = made / "rules.json"
            marks.write_text(json.dumps({"rules": [{"on": ["look_timber"]}]}), encoding="utf-8")
            spec = {**SPEC, "rail": {**SPEC["rail"], "straight": 0}}
            found = [line for line in lay.not_made(spec, table, made, marks) if "look_rail_wreck" in line]
        self.assertEqual(sum("is not in" in line for line in found), 1, found)
        self.assertEqual(sum("has no file" in line for line in found), 1, found)
        self.assertEqual(sum("no stain rule" in line for line in found), 1, found)


if __name__ == "__main__":
    unittest.main()
