import importlib.util
import subprocess
import sys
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


SEEN = """
import ctypes, os
if hasattr(os, "sched_getaffinity"):
    print(len(os.sched_getaffinity(0)))
else:
    kernel = ctypes.windll.kernel32
    kernel.GetCurrentProcess.restype = ctypes.c_void_p
    mine, all_of_them = ctypes.c_size_t(), ctypes.c_size_t()
    process = ctypes.c_void_p(kernel.GetCurrentProcess())
    kernel.GetProcessAffinityMask(process, ctypes.byref(mine), ctypes.byref(all_of_them))
    print(mine.value.bit_count())
"""


def record(jobs, seconds, build="mine"):
    return dict(COMPUTER, build=build, jobs=jobs, seconds=seconds, disk_gb=2.5)


class BuildTimes(unittest.TestCase):
    def test_jobs_are_a_quarter_half_and_all_threads(self):
        self.assertEqual(build_times.default_jobs(12), [3, 6, 12])
        self.assertEqual(build_times.default_jobs(2), [1, 2])

    def test_a_second_start_only_times_what_is_missing(self):
        done = [record(6, 100), record(12, 60), record(6, 101)]
        left = build_times.missing(done, "abc", "1.96.0", ["mine"], [(None, 6), (None, 12)], 2)
        self.assertEqual(left, [("mine", (None, 12))])

    def test_another_commit_is_timed_again(self):
        left = build_times.missing([record(6, 100)], "new", "1.96.0", ["mine"], [(None, 6)], 1)
        self.assertEqual(left, [("mine", (None, 6))])

    def test_the_table_gives_the_median_and_the_range(self):
        text = build_times.table([record(12, 60), record(12, 90), record(12, 61)])
        self.assertIn("| The coal mine | all | 12 | 1 min 01 s | 1 min 00 s to 1 min 30 s | 3 | 2.5 GB |", text)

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

    def test_a_smaller_processor_gets_whole_cores(self):
        groups = [[0, 1], [2, 3], [4, 5]]
        self.assertEqual(build_times.processors(build_times.shape("2x2"), groups), [0, 1, 2, 3])
        self.assertEqual(build_times.processors(build_times.shape("3x1"), groups), [0, 2, 4])
        with self.assertRaises(SystemExit):
            build_times.processors((4, 1), groups)
        self.assertEqual(build_times.numbers("0-1,6"), [0, 1, 6])

    def test_a_shape_is_timed_beside_all_cores_with_the_same_jobs(self):
        shaped = dict(record(4, 300), shape="2 cores, 4 threads")
        used = ("2 cores, 4 threads", 4)
        left = build_times.missing([shaped], "abc", "1.96.0", ["mine"], [used, (None, 4)], 1)
        self.assertEqual(left, [("mine", (None, 4))])
        text = build_times.table([shaped, record(4, 200)])
        self.assertIn("| The coal mine | 2 cores, 4 threads | 4 | 5 min 00 s |", text)
        self.assertIn("| The coal mine | all | 4 | 3 min 20 s |", text)

    def test_a_program_started_by_it_sees_only_the_chosen_processors(self):
        groups = build_times.siblings()
        everything = sorted(processor for group in groups for processor in group)
        build_times.keep_to(groups[0])
        try:
            seen = subprocess.run([sys.executable, "-c", SEEN], capture_output=True, text=True, check=True).stdout
        finally:
            build_times.keep_to(everything)
        self.assertEqual(int(seen), len(groups[0]))

    def test_the_computer_is_described(self):
        busy = build_times.busy_percent(0.2)
        self.assertTrue(0 <= busy <= 100, busy)
        self.assertIn(build_times.on_battery(), (True, False))


if __name__ == "__main__":
    unittest.main()
