import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "mcp_run"))
import mcp_run


class StepsUntil(unittest.TestCase):
    def ticks(self, entries, tick):
        return [call["ticks"] for call in mcp_run.steps_until(entries, tick)]

    def test_inputs_fall_on_their_own_ticks_and_the_run_ends_on_the_asked_one(self):
        entries = [{"at": 0, "inputs": [1]}, {"at": 1, "inputs": [2]}, {"at": 10, "inputs": [3]}]
        self.assertEqual(self.ticks(entries, 20), [1, 1, 8, 1, 9])
        self.assertEqual(sum(self.ticks(entries, 20)), 20)

    def test_inputs_from_the_asked_tick_on_are_left_out(self):
        entries = [{"at": 0, "inputs": [1]}, {"at": 10, "inputs": [3]}]
        self.assertEqual(self.ticks(entries, 10), [1, 9])


if __name__ == "__main__":
    unittest.main()
