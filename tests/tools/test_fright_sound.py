import json
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
import soundfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "fright_sound"))
from measure import measure
from remake import take_out, turned_down, under

RATE = 48000


def hum(seconds, level):
    time = np.arange(int(seconds * RATE)) / RATE
    return np.repeat((level * np.sin(2 * np.pi * 440 * time))[:, None], 2, axis=1)


class FrightSound(unittest.TestCase):
    def test_a_hit_twenty_db_over_the_bed_measures_as_twenty(self):
        audio = hum(6, 0.02)
        audio[4 * RATE:] *= 10
        found = measure(audio, RATE, 4.0)
        self.assertAlmostEqual(found["jump_over_1s_before"], 20, delta=0.5)
        self.assertAlmostEqual(found["jump_over_loudest_before"], 20, delta=0.5)
        self.assertLessEqual(found["ms_to_3_lu_of_full"], 20)

    def test_silence_before_the_hit_is_counted_in_seconds(self):
        audio = hum(6, 0.2)
        audio[2 * RATE:4 * RATE] = 0
        self.assertAlmostEqual(measure(audio, RATE, 4.0)["quiet_before_s"], 2.0, delta=0.12)

    def test_a_known_sound_is_taken_out_whole_at_its_own_rate(self):
        dice = np.random.default_rng(1)
        with tempfile.TemporaryDirectory() as folder:
            soundfile.write(str(Path(folder) / "knock.wav"), dice.uniform(-0.3, 0.3, 24000), 24000, subtype="PCM_24")
            stored, _ = soundfile.read(str(Path(folder) / "knock.wav"))
            played = np.interp(np.arange(0, len(stored) - 1, 0.5), np.arange(len(stored)), stored)
            bed = hum(3, 0.1)
            mix = bed.copy()
            mix[RATE:RATE + len(played)] += played[:, None] * 0.5
            event = {"sound": "knock", "take": 0, "tick": 60, "pitch": 1.0, "gain": 0.5, "gain_db": [0.0, 0.0]}
            left = take_out(mix, RATE, [event], folder)
        self.assertLess(np.abs(left - bed).max(), 1e-6)

    def test_the_room_goes_down_and_comes_back(self):
        gain = turned_down(10 * RATE, RATE, {"from": 2, "fall_s": 0.5, "by_db": -20, "until": 5, "rise_s": 1})[:, 0]
        self.assertAlmostEqual(gain[RATE], 1.0)
        self.assertAlmostEqual(gain[4 * RATE], 0.1)
        self.assertAlmostEqual(gain[8 * RATE], 1.0)

    def test_nothing_passes_the_ceiling(self):
        self.assertLessEqual(np.abs(under(hum(1, 3.0), -3.0)).max(), 10 ** (-3 / 20))

    def test_the_plan_names_all_it_needs(self):
        plan = json.loads((Path(__file__).resolve().parents[2] / "tools" / "fright_sound" / "plan.json").read_text(encoding="utf-8"))
        self.assertTrue({"mix", "listing", "sounds", "stretch", "remove", "quiet", "hit", "tail", "hit_lufs", "ceiling_db"} <= plan.keys())


if __name__ == "__main__":
    unittest.main()
