import importlib.util
import tempfile
import unittest
from pathlib import Path

PATH = Path(__file__).resolve().parents[2] / "tools" / "build" / "build_times.py"
SPEC = importlib.util.spec_from_file_location("build_times", PATH)
build_times = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(build_times)

COMPUTER = {
    "cpu": "Test Six",
    "cores": 6,
    "threads": 12,
    "ram_gb": 32,
    "os": "Windows 10",
    "rust": "1.96.0",
    "host": "x86_64-pc-windows-gnu",
    "commit": "abc",
}


def record(jobs, seconds, build="mine"):
    return dict(COMPUTER, build=build, jobs=jobs, seconds=seconds, disk_gb=2.5)


class BuildTimes(unittest.TestCase):
    def test_jobs_are_a_quarter_half_and_all_threads(self):
        self.assertEqual(build_times.default_jobs(12), [3, 6, 12])
        self.assertEqual(build_times.default_jobs(2), [1, 2])

    def test_a_second_start_only_times_what_is_missing(self):
        done = [record(6, 100), record(12, 60), record(6, 101)]
        left = build_times.missing(done, "abc", "1.96.0", ["mine"], [6, 12], 2)
        self.assertEqual(left, [("mine", 12)])

    def test_another_commit_is_timed_again(self):
        left = build_times.missing([record(6, 100)], "new", "1.96.0", ["mine"], [6], 1)
        self.assertEqual(left, [("mine", 6)])

    def test_the_table_gives_the_median_and_the_range(self):
        text = build_times.table([record(12, 60), record(12, 90), record(12, 61)])
        self.assertIn("| The coal mine | 12 | 1 min 01 s | 1 min 00 s to 1 min 30 s | 3 | 2.5 GB |", text)

    def test_two_computers_get_a_part_each(self):
        text = build_times.table([record(12, 60), dict(record(8, 80), cpu="Test Laptop")])
        self.assertEqual(text.count("\n## "), 2)

    def test_a_folder_of_someone_else_is_kept(self):
        with tempfile.TemporaryDirectory() as folder:
            kept = Path(folder) / "kept.txt"
            kept.write_text("mine")
            with self.assertRaises(SystemExit):
                build_times.empty(Path(folder))
            self.assertTrue(kept.exists())

    def test_the_computer_is_described(self):
        busy = build_times.busy_percent(0.2)
        self.assertTrue(0 <= busy <= 100, busy)
        self.assertIn(build_times.on_battery(), (True, False))


if __name__ == "__main__":
    unittest.main()
