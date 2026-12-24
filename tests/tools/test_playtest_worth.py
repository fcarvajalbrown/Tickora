import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "playtest"))

import worth


def run(bot, variant, seed, won, **counts):
    return {
        "bot": bot,
        "variant": variant,
        "seed": seed,
        "won": won,
        "result": "escaped" if won else "caught",
        "counts": counts,
    }


def read(runs):
    with tempfile.TemporaryDirectory() as folder:
        text = "".join(json.dumps(line) + "\n" for line in runs)
        (Path(folder) / "runs.jsonl").write_text(text + '{"half": ', encoding="utf-8")
        return worth.read([folder])


class WorthTest(unittest.TestCase):
    def test_only_seeds_played_both_ways_count(self):
        runs = read(
            [run("human", "all", seed, seed < 6) for seed in range(12)]
            + [run("human", "no-props", seed, seed < 2) for seed in range(10)]
        )
        count, value, low, high = worth.paired(runs["human", "all"], runs["human", "no-props"])
        self.assertEqual(count, 10)
        self.assertAlmostEqual(value, 40)
        self.assertAlmostEqual(high - value, value - low)
        self.assertAlmostEqual(high, 40 + 100 * worth.Z95 * (4 - 1.6) ** 0.5 / 10)

    def test_a_tool_without_other_versions_gets_no_row(self):
        runs = read([run("human", "all", 1, True), run("human", "without-lumps", 1, False)])
        rows = worth.worth(runs)
        self.assertEqual(len(rows), 3)
        self.assertIn("| human | lumps | 100.0% | - | 0.0% | - | +100.0", rows[2])

    def test_futures_are_compared_within_a_seed(self):
        played = {worth.WITH: 4, f"{worth.WITH}, won": 3, worth.WITHOUT: 4, f"{worth.WITHOUT}, won": 1}
        runs = read([run("try-props", "all", seed, True, **played) for seed in range(3)])
        self.assertIn("| 3 | 75.0% of 12 | 25.0% of 12 | +50.0 (+50.0 to +50.0) |", worth.futures(runs)[2])

    def test_seconds_hunted_are_compared_seed_by_seed(self):
        runs = read(
            [run("human", "all", seed, True, hunts=1, **{"hunted ticks": 60 * seed}) for seed in range(4)]
            + [run("human", "no-lumps", seed, True, hunts=2, **{"hunted ticks": 60 * seed + 120}) for seed in range(4)]
        )
        self.assertIn("| 1.00 and 2.00 | 1.5 and 3.5 | -2.0 (-2.0 to -2.0) | 0 and 0 |", worth.chases(runs)[2])


if __name__ == "__main__":
    unittest.main()
