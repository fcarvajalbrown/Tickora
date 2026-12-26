import contextlib
import ctypes
import importlib.util
import io
import json
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path

PATH = Path(__file__).resolve().parents[2] / "tools" / "build" / "night_builds.py"
SPEC = importlib.util.spec_from_file_location("night_builds", PATH)
night_builds = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(night_builds)

HOUR = 3600
HEAD = "a" * 40


class FakeRun:
    def __init__(self, computer, name, log):
        self.computer, self.name, self.log = computer, name, log
        self.begun = computer.clock
        self.seconds, self.result, self.text = computer.work.get(name, (60, 0, ""))

    def code(self):
        if self.computer.clock - self.begun < self.seconds:
            return None
        self.log.write_text(self.text, encoding="utf-8")
        return self.result

    def end(self):
        self.log.write_text("half", encoding="utf-8")
        self.computer.ended.append((self.name, self.computer.clock))

    def close(self):
        self.computer.closed.append(self.name)
        return 120.0, 3.0


class FakeComputer:
    def __init__(self):
        self.clock = 0
        self.work, self.games, self.touched, self.builds = {}, [], [], []
        self.started, self.ended, self.closed = [], [], []
        self.disk, self.memory = 50, 20
        self.branch, self.changed, self.known = "side", "", True
        self.unreadable, self.filled_until, self.asked = False, 0, []

    def now(self):
        return self.clock

    def sleep(self, seconds):
        self.clock += seconds
        if self.clock > 48 * HOUR:
            raise AssertionError("the night never ends")

    def idle_seconds(self):
        return min([self.clock - at for at in self.touched if at <= self.clock], default=10 * HOUR)

    def full_screen(self):
        return self.clock < self.filled_until

    def programs(self):
        if self.unreadable:
            raise OSError("no list")
        spans = self.games + self.builds
        return [("explorer.exe", "C:\\Windows\\explorer.exe")] + [program for program, start, end in spans if start <= self.clock < end]

    def free_disk(self, folder):
        return self.disk

    def free_memory(self):
        return self.memory

    def git(self, folder, *arguments):
        self.asked.append(arguments[0])
        if arguments[0] == "branch":
            return self.branch
        if arguments[0] == "rev-parse":
            return HEAD if self.known else None
        return self.changed if arguments[0] == "diff" else ""

    def start(self, command, folder, environment, log, free_threads, memory_gb):
        self.most = memory_gb
        name = command[-1]
        self.started.append((name, self.clock))
        if self.work.get(name) == "absent":
            raise OSError("not found")
        return FakeRun(self, name, log)


def step(name, *needs, **more):
    return {"name": name, "tree": "side", "command": f"cargo {name}", "guess_minutes": 1, "limit_minutes": 30, "disk_gb": 8, "memory_gb": 6, "needs": list(needs), **more}


class NightBuilds(unittest.TestCase):
    def setUp(self):
        self.held = tempfile.TemporaryDirectory()
        self.addCleanup(self.held.cleanup)
        self.root = Path(self.held.name)
        self.computer = FakeComputer()
        self.said = []

    def night(self, *steps):
        plan = json.loads(night_builds.PLAN.read_text(encoding="utf-8"))
        plan["trees"] = {"side": {"folder": "side", "target": "target/side", "branch": "side", "head": HEAD}}
        plan["steps"] = list(steps)
        path = self.root / "plan.json"
        path.write_text(json.dumps(plan), encoding="utf-8")
        return night_builds.Night(night_builds.read_plan(path, self.root, 12), self.computer, self.root, self.said.append)

    def run_night(self, *steps, **how):
        night = self.night(*steps)
        return night.run(night.plan["steps"], **how)

    def names(self):
        return [name for name, _ in self.computer.started]

    def states(self, outcome):
        return {name: record["state"] for name, record in outcome.items()}

    def test_steps_run_one_after_another(self):
        outcome = self.run_night(step("one"), step("two", "one"))
        self.assertEqual(self.states(outcome), {"one": "passed", "two": "passed"})
        self.assertGreaterEqual(self.computer.started[1][1], 60)
        self.assertEqual(self.computer.closed, ["one", "two"])

    def test_a_failure_stops_only_what_needs_it(self):
        self.computer.work["one"] = (60, 101, "Compiling\nerror[E0004]: not covered\n  --> src/a.rs:3:1\nmore\n")
        outcome = self.run_night(step("one"), step("two", "one"), step("three"))
        self.assertEqual(self.states(outcome), {"one": "failed", "two": "not run", "three": "passed"})
        self.assertEqual(outcome["one"]["errors"], ["error[E0004]: not covered", "--> src/a.rs:3:1"])
        self.assertEqual(outcome["two"]["why"], "waits for one")

    def test_a_game_stops_the_step_at_once_and_it_runs_again_later(self):
        game = ("HITMAN3.exe", "D:\\Other\\HITMAN3.exe")
        self.computer.games = [(game, 30, HOUR)]
        outcome = self.run_night(step("one"))
        self.assertLessEqual(self.computer.ended[0][1], 30 + night_builds.WATCH_SECONDS)
        self.assertEqual(self.names(), ["one", "one"])
        self.assertGreaterEqual(self.computer.started[1][1], HOUR)
        self.assertEqual(outcome["one"]["state"], "passed")

    def test_any_program_of_steam_counts_as_a_game(self):
        self.computer.games = [(("Any.exe", "D:\\SteamLibrary\\steamapps\\common\\Any\\Any.exe"), 0, HOUR)]
        self.run_night(step("one"))
        self.assertGreaterEqual(self.computer.started[0][1], HOUR)

    def test_a_game_from_elsewhere_played_with_a_controller_fills_the_screen(self):
        self.computer.filled_until = HOUR
        self.run_night(step("one"))
        self.assertGreaterEqual(self.computer.started[0][1], HOUR)

    def test_a_touched_mouse_stops_the_step_for_ten_minutes(self):
        self.computer.touched = [30]
        self.run_night(step("one"))
        self.assertLessEqual(self.computer.ended[0][1], 30 + night_builds.WATCH_SECONDS)
        self.assertGreaterEqual(self.computer.started[1][1], 630)

    def test_a_step_that_is_always_stopped_does_not_repeat_for_ever(self):
        self.computer.touched = [at + 20 for at in range(0, 40 * HOUR, 700)]
        self.computer.work["one"] = (HOUR // 3, 0, "")
        outcome = self.run_night(step("one"))
        self.assertEqual(outcome["one"]["state"], "not run")
        self.assertIn("stopped 6 times", outcome["one"]["why"])
        self.assertEqual(len(self.names()), 6)

    def test_input_newer_than_the_clock_is_not_a_long_rest(self):
        self.assertEqual(night_builds.seconds_since(1000, 4000), 3)
        self.assertEqual(night_builds.seconds_since(1000, 990), 0)
        self.assertEqual(night_builds.seconds_since(2**32 - 1000, 1000), 2)

    def test_nothing_starts_while_the_programs_cannot_be_read(self):
        self.computer.unreadable = True
        self.assertIsNotNone(self.night(step("one")).obstacle())

    def test_it_waits_for_a_build_of_someone_else(self):
        self.computer.builds = [(("rustc.exe", "C:\\rustc.exe"), 0, 300)]
        self.run_night(step("one"))
        self.assertGreaterEqual(self.computer.started[0][1], 300)
        self.assertEqual(self.computer.ended, [])

    def test_too_little_disk_or_memory_is_named(self):
        self.computer.disk = 7
        outcome = self.run_night(step("one"), step("small", disk_gb=6))
        self.assertEqual(outcome["one"]["why"], "needs 8 GB of free disk, there are 7.0")
        self.assertEqual(outcome["small"]["state"], "passed")
        self.computer.memory = 5
        self.assertIn("5.0", self.run_night(step("other", disk_gb=6))["other"]["why"])

    def test_a_step_that_eats_the_memory_is_stopped_and_not_counted(self):
        night = self.night(step("one"))
        sleep = self.computer.sleep

        def eat(seconds):
            sleep(seconds)
            self.computer.memory = 1

        self.computer.sleep = eat
        outcome = night.run(night.plan["steps"])
        self.assertEqual(outcome["one"]["state"], "not run")
        self.assertEqual(len(self.computer.ended), 1)
        self.assertIsNone(night.latest(night.plan["steps"][0]))

    def test_a_step_that_fills_its_share_of_memory_is_not_a_failure_of_the_code(self):
        self.computer.memory, self.computer.work["one"] = 5.2, (60, 101, "error: could not compile")
        outcome = self.run_night(step("one", memory_gb=3))
        self.assertAlmostEqual(self.computer.most, 3.2)
        self.assertEqual(outcome["one"]["state"], "not run")
        self.computer.memory = 20
        self.assertEqual(self.run_night(step("one"))["one"]["state"], "failed")

    @unittest.skipUnless(sys.platform == "win32", "Windows calls")
    def test_the_structures_have_the_sizes_windows_expects(self):
        kinds = (night_builds.LastInput, night_builds.Memory, night_builds.Program, night_builds.Accounting, night_builds.Limits)
        self.assertEqual([ctypes.sizeof(kind) for kind in kinds], [8, 64, 568, 48, 144])

    @unittest.skipUnless(sys.platform == "win32", "Windows calls")
    def test_ending_a_step_ends_the_programs_it_started(self):
        inner = "import time; print('up', flush=True); time.sleep(120)"
        outer = f"import subprocess, sys; subprocess.run([sys.executable, '-c', {inner!r}])"
        log = self.root / "real.log"
        running = night_builds.Running([sys.executable, "-c", outer], self.root, dict(os.environ), log, 4, 1)

        def active():
            return running.job.told(night_builds.ACCOUNTING, night_builds.Accounting()).active

        try:
            until = time.monotonic() + 30
            while "up" not in log.read_text(encoding="utf-8") and time.monotonic() < until:
                time.sleep(0.1)
            self.assertGreaterEqual(active(), 2)
            running.end()
            until = time.monotonic() + 5
            while active() and time.monotonic() < until:
                time.sleep(0.1)
            self.assertEqual(active(), 0)
        finally:
            running.close()
            until = time.monotonic() + 10
            while log.exists() and time.monotonic() < until:
                try:
                    log.unlink()
                except PermissionError:
                    time.sleep(0.1)

    def test_a_step_over_its_time_fails(self):
        self.computer.work["one"] = (HOUR, 0, "")
        outcome = self.run_night(step("one"))
        self.assertEqual((outcome["one"]["state"], outcome["one"]["why"]), ("failed", "took longer than 30 minutes"))
        self.assertEqual(len(self.computer.ended), 1)

    def test_a_second_start_goes_on_and_repeats_failures_only_when_asked(self):
        self.computer.work["two"] = (60, 1, "")
        steps = [step("one"), step("two"), step("three")]
        self.run_night(*steps)
        self.run_night(*steps)
        self.assertEqual(self.names(), ["one", "two", "three"])
        self.run_night(*steps, again=True)
        self.assertEqual(self.names()[3:], ["two"])

    def test_a_half_written_result_is_passed_over(self):
        (self.root / "results.jsonl").write_text('{"step": "one", "he', encoding="utf-8")
        self.run_night(step("one"))
        self.assertEqual(len(self.night(step("one")).records), 1)

    def test_other_code_is_not_built(self):
        self.computer.changed = "crates/a/src/lib.rs"
        self.assertIn("crates/a/src/lib.rs", self.run_night(step("one"))["one"]["why"])
        self.computer.changed, self.computer.branch = "", "other"
        self.assertIn("is on other, expected side", self.run_night(step("one"))["one"]["why"])
        self.computer.branch, self.computer.known = "side", False
        self.assertIn("does not know", self.run_night(step("one"))["one"]["why"])
        self.assertEqual(self.names(), [])

    def test_a_program_that_is_not_there_fails(self):
        self.computer.work["one"] = "absent"
        self.assertIn("could not start", self.run_night(step("one"))["one"]["why"])

    def test_tests_are_counted(self):
        text = "test result: ok. 3 passed; 0 failed; 1 ignored; 0 measured\ntest result: ok. 4 passed; 1 failed; 0 ignored;\n"
        self.assertEqual(night_builds.counted(text), "7 passed, 1 failed, 1 ignored")
        self.assertEqual(night_builds.counted("Ran 255 tests in 40.4s"), "255 tests run")

    def test_a_test_step_that_ran_no_test_fails(self):
        none = "test result: ok. 0 passed; 0 failed; 2 ignored; 0 measured\n"
        some = none + "test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured\n"
        for command, text, expected in (("cargo test x", none, "failed"), ("cargo test y", some, "passed"), ("cargo test --no-run z", "", "passed")):
            name = command.split()[-1]
            self.computer.work[name] = (60, 0, text)
            self.assertEqual(self.run_night(step(name, command=command))[name]["state"], expected, command)
        self.assertTrue(night_builds.ran_no_test(["python", "-m", "unittest"], "Ran 0 tests in 0.0s"))

    def test_the_list_can_be_pasted_in_powershell(self):
        night = self.night(step("one", command="{python} -I -m unittest discover -p test_*.py"))
        text = night_builds.listed(night.plan, night.plan["steps"])
        self.assertIn(" -I -m unittest discover -p 'test_*.py'", text)
        self.assertIn("$env:CARGO_BUILD_JOBS = 8", text)

    def test_the_rehearsal_starts_nothing(self):
        night = self.night(step("one"), step("two", "one"))
        text = night_builds.rehearsed(night, night.plan["steps"])
        self.assertIn("two: would run if one passed", text)
        self.assertEqual(self.computer.asked.count("branch"), 1)
        self.assertEqual(self.names(), [])

    def test_new_heads_are_taken_only_where_the_code_changed(self):
        night, path = self.night(step("one")), self.root / "plan.json"
        self.computer.git = lambda folder, *arguments: {"branch": "side", "rev-parse": "b" * 40, "diff": self.computer.changed}.get(arguments[0], "")
        with contextlib.redirect_stdout(io.StringIO()):
            night_builds.take_heads(path, night.plan, night)
            self.assertIn(HEAD, path.read_text(encoding="utf-8"))
            self.computer.changed = "crates/a.rs"
            night_builds.take_heads(path, night.plan, night)
        self.assertEqual(json.loads(path.read_text(encoding="utf-8"))["trees"]["side"]["head"], "b" * 40)

    def test_the_real_plan_can_be_read(self):
        plan = night_builds.read_plan(night_builds.PLAN, Path("C:/main"), 12)
        for one in plan["steps"]:
            self.assertGreater(one["limit_minutes"], one["guess_minutes"], one["name"])
            self.assertGreaterEqual(one["disk_gb"], plan["floor_disk_gb"], one["name"])
            self.assertRegex(one["tree"]["head"], r"^[0-9a-f]{40}$")
            cargo = "cargo" in one["command"] and "fmt" not in one["command"]
            self.assertTrue(not cargo or "--locked" in one["command"], one["name"])


if __name__ == "__main__":
    unittest.main()
