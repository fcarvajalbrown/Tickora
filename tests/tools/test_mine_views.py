import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "shot_luminance"))
import mine_views

LAYOUT = (ROOT / "specs" / "mine" / "layout.txt").read_text(encoding="utf-8").split()
TILE_CM = 300


class MineViewsTest(unittest.TestCase):
    def setUp(self):
        self.plan = json.loads(mine_views.VIEWS.read_text(encoding="utf-8"))
        self.by_name = {view["name"]: view for view in self.plan["views"] + self.plan["pair_views"]}
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.folder = Path(temporary.name)
        self.mine = self.folder / "mine_shot.exe"
        self.mine.write_bytes(b"one build")
        self.out = self.folder / "pass-0"
        self.asked = []
        self.adapters = set()
        self.fails_at = None

    def run_mine(self, command, env):
        self.adapters.add(env["TICKORA_ADAPTER"])
        name = command[5]
        self.asked.append(name)
        if name == self.fails_at:
            return subprocess.CompletedProcess(command, 1)
        (Path(command[2]) / f"{name}.png").write_bytes(name.encode())
        return subprocess.CompletedProcess(command, 0)

    def draw(self):
        with mock.patch.object(mine_views.subprocess, "run", self.run_mine):
            return mine_views.draw(self.mine, self.out, self.plan)

    def test_an_order_is_what_mine_shot_reads(self):
        self.assertEqual(
            mine_views.orders(self.plan)["09_pillars_dark"],
            ["--size", "1920x1080", "09_pillars_dark", "13.0", "14.6", "90", "-4", "dark", "10", "2"],
        )

    def test_the_small_size_and_the_adapter_are_passed_on(self):
        order = mine_views.orders(self.plan, "small_size")["01_lamp_room"]
        self.assertEqual(order[:2], ["--size", "960x540"])
        with mock.patch.object(mine_views.subprocess, "run", self.run_mine):
            mine_views.draw(self.mine, self.out, self.plan, "small_size", "software")
        self.assertEqual(self.adapters, {"software"})

    def test_the_dark_view_differs_from_its_twin_only_in_the_light(self):
        for key in ("place", "row", "column", "yaw", "pitch"):
            self.assertEqual(self.by_name["09_pillars_dark"][key], self.by_name["09_pillars"][key])

    def test_the_close_view_stands_two_metres_from_rock_to_the_east(self):
        view = self.by_name["04_crushed_gallery_close"]
        row, column = round(view["row"]), round(view["column"])
        self.assertEqual(view["yaw"], 90)
        self.assertEqual(LAYOUT[row][column + 1], "#")
        self.assertAlmostEqual((column + 0.5 - view["column"]) * TILE_CM, 200, delta=1)

    def test_the_creature_is_put_on_open_floor(self):
        row, column = self.plan["creature_away"]
        self.assertIn(LAYOUT[row][column], ".o")

    def test_it_goes_on_where_it_stopped(self):
        names = list(self.by_name)
        self.fails_at = names[3]
        with self.assertRaises(SystemExit):
            self.draw()
        self.fails_at = None
        self.asked.clear()
        self.assertEqual(self.draw(), names[3:])
        self.assertEqual(self.asked, names[3:])
        self.assertEqual({path.stem for path in self.out.glob("*.png")}, set(names))
        self.assertEqual(self.draw(), [])

    def test_a_folder_never_mixes_two_builds(self):
        self.draw()
        self.mine.write_bytes(b"another build")
        with self.assertRaises(SystemExit):
            self.draw()


if __name__ == "__main__":
    unittest.main()
