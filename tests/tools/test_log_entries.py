import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools" / "log_entries"))

import log_entries

LOG = """# Log

All open.

| Question | Taken |
| --- | --- |
| Jump | 46 cm |
| Speed | 240 |

- **Lamp:** 40 s of light,
  then it is wound.
- **Lamp:** 40 s of light, then it is wound.
"""


class LogEntriesTest(unittest.TestCase):
    def test_rows_and_points_are_entries_and_table_heads_are_not(self):
        self.assertEqual(
            log_entries.entries_of(LOG),
            [
                "All open.",
                "| Jump | 46 cm |",
                "| Speed | 240 |",
                "- **Lamp:** 40 s of light, then it is wound.",
                "- **Lamp:** 40 s of light, then it is wound.",
            ],
        )

    def test_an_exact_double_is_found_with_its_count(self):
        doubles = log_entries.doubles_in(log_entries.entries_of(LOG))
        self.assertEqual(doubles, {"- **Lamp:** 40 s of light, then it is wound.": 2})

    def test_removing_a_double_loses_nothing_and_rewording_an_entry_shows(self):
        before = log_entries.entries_of(LOG)
        self.assertEqual(log_entries.lost_and_new(before, before[:-1]), ([], []))
        reworded = ["| Jump | 50 cm |" if entry.startswith("| Jump") else entry for entry in before]
        self.assertEqual(
            log_entries.lost_and_new(before, reworded), (["| Jump | 46 cm |"], ["| Jump | 50 cm |"])
        )


if __name__ == "__main__":
    unittest.main()
