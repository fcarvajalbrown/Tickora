import json
import struct
import sys
import tempfile
import unittest
import zlib
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "film"))
import act
import film
import sheets


def tiny_png():
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"\0\0\0\0")) + chunk(b"IEND", b"")


SCENARIO = {"name": "a run", "seed": 1, "inputs": [{"at": 0, "inputs": [{"type": "lamp"}]}, {"at": 50, "inputs": []}], "run_to": 60, "expect": [{"at": 60, "state_hash": "1"}]}


class ScenarioOfAPart(unittest.TestCase):
    def test_a_part_asks_only_for_its_pictures_and_keeps_the_inputs_before_them(self):
        asked = film.asked_for(SCENARIO, [0, 2, 40], "320x180", True)
        self.assertEqual(asked["run_to"], 40)
        self.assertEqual([batch["at"] for batch in asked["inputs"]], [0])
        self.assertEqual([one["at"] for one in asked["expect"]], [0, 2, 40])
        self.assertEqual((asked["expect"][1]["width"], asked["expect"][1]["overlay"]), (320, True))
        self.assertNotIn("overlay", film.asked_for(SCENARIO, [0], "320x180", False)["expect"][0])
        self.assertEqual(SCENARIO["run_to"], 60)

    def test_only_a_whole_picture_counts_as_drawn(self):
        with tempfile.TemporaryDirectory() as folder:
            place = Path(folder) / "frames" / "0000004"
            place.mkdir(parents=True)
            self.assertIsNone(film.picture_of(Path(folder), 4))
            (place / "one.png").write_bytes(tiny_png()[:-6])
            self.assertIsNone(film.picture_of(Path(folder), 4))
            (place / "one.png").write_bytes(tiny_png())
            self.assertEqual(film.picture_of(Path(folder), 4), place / "one.png")


class Moments(unittest.TestCase):
    def test_a_change_of_light_is_found_at_its_picture_and_a_turn_of_the_head_is_not(self):
        noise = np.random.default_rng(1).integers(0, 90, (54, 96, 3), np.uint8)
        frames = np.stack([np.roll(noise, index * 3, axis=1) for index in range(120)])
        frames[70:, :, :, 2] //= 4
        curve = sheets.changes(frames, 30)
        near = sheets.largest(curve, 5, 45, 1.0)
        self.assertEqual(len(near), 1)
        still = frames.copy()
        still[:70], still[70:] = frames[0], frames[70]
        self.assertEqual(sheets.sharpest(still, near[0], 6), 70)

    def test_loud_moments_stand_apart(self):
        level = np.full(100, -50.0)
        level[[10, 12, 60]] = [-10, -11, -20]
        self.assertEqual(sheets.largest(level, 5, 6, -47), [10, 60])


class Looks(unittest.TestCase):
    def test_a_look_starts_and_ends_slowly(self):
        self.assertEqual((act.eased(0), act.eased(1), act.eased(0.5)), (0, 1, 0.5))
        self.assertLess(act.eased(0.1), 0.02)

    def test_a_turn_takes_the_short_way(self):
        self.assertEqual(act.nearest_turn(270), -90)
        self.assertEqual(act.nearest_turn(-350), 10)

    def test_a_turn_adds_up_to_what_was_asked(self):
        class Still:
            def call(self, tool, **arguments):
                return {}

        person = act.Person(Still(), 0)
        person.turn(33.33, -7.5, 0.9)
        looks = [one for batch in person.batches for one in batch["inputs"]]
        self.assertEqual((sum(one["yaw"] for one in looks), sum(one["pitch"] for one in looks)), (3333, -750))
        self.assertEqual(person.tick, 54)
        json.dumps(person.batches)


if __name__ == "__main__":
    unittest.main()
