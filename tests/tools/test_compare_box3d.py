import contextlib
import io
import sys
import tempfile
import unittest
import unittest.mock
from argparse import Namespace
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "compare_box3d"))
import cases
import compare_box3d

STAND_IN = """
import sys, time
kind, source, target = sys.argv[1:]
lines = open(source).read().split("\\n")[1:-1]
with open(target, "w", newline="\\n") as out:
    for line in lines:
        words = line.split()
        if words[1] == "2" and kind == "stops":
            out.flush()
            print("broken", file=sys.stderr)
            sys.exit(7)
        if words[1] == "2" and kind == "hangs":
            out.flush()
            time.sleep(60)
        changed = "9" if words[1] == "2" and kind == "differs" else "5"
        out.write(("0" if kind == "refuses" else changed) + "\\n")
        out.flush()
"""


def quiet(function, *arguments):
    said = io.StringIO()
    with contextlib.redirect_stdout(said), contextlib.redirect_stderr(said):
        result = function(*arguments)
    return result, said.getvalue()


class CasesTest(unittest.TestCase):
    def test_a_seed_gives_the_same_whole_numbers_again(self):
        for suite in cases.MAKERS:
            for index in range(20):
                with self.subTest(suite=suite, index=index):
                    case = cases.make(3, suite, index)
                    self.assertTrue(all(type(value) is int for value in case))
                    self.assertEqual(case, cases.make(3, suite, index))
            self.assertNotEqual(cases.make(3, suite, 0), cases.make(4, suite, 0))

    def test_turns_are_of_length_one(self):
        dice = cases.Dice(1, "turns", 0)
        for _ in range(200):
            length = sum((value / cases.ONE) ** 2 for value in dice.turn())
            self.assertAlmostEqual(length, 1.0, delta=1e-4)

    def test_a_trace_changes_only_the_tick(self):
        case = cases.make(1, "world-joints", 0)
        traced = cases.with_trace(case, 7)
        self.assertEqual(case[1], cases.NO_TRACE)
        self.assertEqual(traced[1], 7)
        self.assertEqual(traced[2:], case[2:])

    def test_a_capsule_pile_has_a_floor_and_thirty_capsules(self):
        case = cases.make(1, "capsule-piles", 0)
        self.assertEqual(compare_box3d.ticks_of(case), 600)
        self.assertEqual(compare_box3d.bodies_of(case), 31)


class DifferenceTest(unittest.TestCase):
    def test_the_first_difference_is_named(self):
        same = [1, 2, 3, 4, 5, 6, 7, 8, 9]
        self.assertIsNone(compare_box3d.first_difference(same, list(same)))
        other = [1, 2, 3, 4, 0, 6, 7, 8, 0]
        said = compare_box3d.describe(compare_box3d.cast_names(same), same, other)
        self.assertEqual(said, "normal.z: C 5, Rust 0 (2 of 9 values differ)")

    def test_a_shorter_result_differs_at_its_end(self):
        self.assertEqual(compare_box3d.first_difference([1, 2], [1, 2, 3]), 2)
        self.assertIn("C nothing, Rust 3", compare_box3d.describe([], [1, 2], [1, 2, 3]))

    def test_names_follow_the_counts_in_a_result(self):
        body = 7 + 3 + 9 + 6 + 4 * 4 + 6 * 4 + 4 * 5 + 13 + 1
        self.assertEqual(len(compare_box3d.hull_names([1, 4, 6, 4])), body)
        first = [1, 2, *[0] * 3, *[0] * 16, *[0] * 14]
        values = [*first, 0, *[0] * 14]
        names = compare_box3d.manifold_names(values)
        self.assertEqual(len(names), len(values))
        self.assertEqual(names[len(first)], "call 2 points")

    def test_a_world_is_named_by_tick_and_a_trace_by_contact(self):
        case = cases.make(1, "capsule-piles", 0)
        names = compare_box3d.world_names(case)
        self.assertEqual(names[0], "masses")
        self.assertEqual(names[600], "state after tick 600")
        self.assertEqual(len(names), 601 + 31 * 27)
        traced = compare_box3d.trace_names(case, [0] * (31 * 27 + 2 * 24))
        self.assertEqual(traced[-1], "contact point 1 triangle")

    def test_low_capsules_on_the_floor_and_beside_it_are_told_apart(self):
        case = cases.make(1, "capsule-piles", 0)
        states = [[0] * 27 for _ in range(31)]
        for state in states:
            state[14] = cases.raw(0.2)
        states[4][14] = cases.raw(0.1)
        states[9][13:15] = [cases.raw(25.0), cases.raw(-30.0)]
        values = [0] * 601 + [value for state in states for value in state]
        self.assertEqual(compare_box3d.low_capsules(case, values), (1, 1))


class RunTest(unittest.TestCase):
    def setUp(self):
        self.folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.script = self.folder / "stand_in.py"
        self.script.write_text(STAND_IN, encoding="utf-8")
        self.enterContext(unittest.mock.patch.object(cases, "make", lambda seed, suite, index: [1, index]))

    def report(self, left, right, timeout=30, suite="cast"):
        programs = [[sys.executable, "-I", str(self.script), kind] for kind in (left, right)]
        options = Namespace(seed=1, timeout=timeout, show=3)
        return quiet(compare_box3d.compare_suite, programs, suite, range(5), options, self.folder)

    def test_equal_results_give_no_difference(self):
        report, said = self.report("same", "same")
        self.assertEqual((report.done, report.different, report.stopped, said), (5, [], [], ""))

    def test_a_difference_is_counted_and_said(self):
        report, said = self.report("same", "differs")
        self.assertEqual((report.done, report.different), (5, [2]))
        self.assertIn("cast case 2: hit: C 5, Rust 9", said)

    def test_a_program_that_stops_is_said_and_the_rest_still_runs(self):
        report, said = self.report("same", "stops")
        self.assertEqual((report.done, report.different, report.stopped), (4, [], [2]))
        self.assertIn("Rust stopped with code 7: broken", said)

    def test_a_program_that_hangs_is_said_and_the_rest_still_runs(self):
        report, said = self.report("hangs", "same", timeout=3)
        self.assertEqual((report.done, report.stopped), (4, [2]))
        self.assertIn("C ran longer than 3 seconds", said)

    def test_a_hull_only_the_c_stops_on_is_kept_apart(self):
        report, _ = self.report("stops", "refuses", suite="hull")
        self.assertEqual((report.refused, report.stopped), ([2], []))
        self.assertIn("1 stopped the C where Rust gives no hull", compare_box3d.summary(report))

    def test_a_world_is_kept_apart_when_only_the_speed_limit_differs(self):
        kinds = {kind: [sys.executable, "-I", str(self.script), kind] for kind in ("same", "differs", "stops")}
        options = Namespace(seed=1, timeout=30, show=3)
        programs = [kinds["differs"], kinds["same"]]
        report, said = quiet(compare_box3d.compare_suite, programs, "world-mixed", range(5), options, self.folder, kinds["same"])
        self.assertEqual((report.done, report.limited, report.different, said), (5, [2], [], ""))
        self.assertIn("0 differ, 1 equal only when the speed limit of the C cannot wrap", compare_box3d.summary(report))
        report, _ = quiet(compare_box3d.compare_suite, programs, "cast", range(5), options, self.folder, kinds["same"])
        self.assertEqual((report.limited, report.different), ([], [2]))
        for kind in ("differs", "stops"):
            self.assertFalse(compare_box3d.equal_with_wide_limit(programs, kinds[kind], [1, 2], self.folder, 30))

    def test_both_speed_limits_are_changed_or_none(self):
        text = "if ( b3Dot( v, v ) > maxLinearSpeedSquared )\nif ( b3Dot( w, w ) > maxAngularSpeedSquared && fast )"
        changed = compare_box3d.widen_limit(text)
        self.assertNotIn("b3Dot(", changed)
        self.assertEqual(changed.count("b3DotRaw("), 2)
        self.assertIn("&& fast )", changed)
        for other in (text.splitlines()[0], text + text):
            with self.assertRaisesRegex(compare_box3d.Missing, "not once"):
                compare_box3d.widen_limit(other)


class MissingTest(unittest.TestCase):
    def test_missing_sources_are_said(self):
        with tempfile.TemporaryDirectory() as folder:
            code, said = quiet(compare_box3d.main, ["cast", "--sources", folder])
        self.assertEqual(code, compare_box3d.NOT_RUN)
        self.assertIn("NOT COMPARED: the C sources of fixed3d are missing", said)

    def test_other_sources_than_the_frozen_ones_are_refused(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / "src").mkdir()
            (Path(folder) / "src" / "physics_world.c").write_text("", encoding="utf-8")
            with self.assertRaisesRegex(compare_box3d.Missing, "not the frozen ones"):
                compare_box3d.find_sources(Path(folder))

    def test_a_missing_compiler_is_said(self):
        with self.assertRaisesRegex(compare_box3d.Missing, "no-such-compiler is missing"):
            compare_box3d.find_compiler("no-such-compiler", ROOT)
        with tempfile.TemporaryDirectory() as folder, unittest.mock.patch("shutil.which", lambda name: None):
            with self.assertRaisesRegex(compare_box3d.Missing, "no C compiler"):
                compare_box3d.find_compiler(None, Path(folder))

    def test_an_unknown_suite_is_said(self):
        code, said = quiet(compare_box3d.main, ["marbles"])
        self.assertEqual(code, compare_box3d.NOT_RUN)
        self.assertIn("unknown suite marbles", said)


class StoredTest(unittest.TestCase):
    def test_the_stored_results_are_those_the_tool_would_write(self):
        lines = (compare_box3d.STORE / "box3d_results.txt").read_text(encoding="ascii").splitlines()
        wanted = compare_box3d.stored_names()
        self.assertEqual([line.split()[:3] for line in lines], [[str(part) for part in name] for name in wanted])
        count, *kept = (compare_box3d.STORE / "box3d_cases.txt").read_text(encoding="ascii").splitlines()
        self.assertEqual(int(count), len(wanted))
        self.assertEqual(kept, [" ".join(map(str, cases.make(*name))) for name in wanted])

    def test_the_hash_is_fnv_over_eight_bytes_a_value(self):
        self.assertEqual(compare_box3d.hash_of([]), 0xCBF29CE484222325)
        self.assertNotEqual(compare_box3d.hash_of([1, 0]), compare_box3d.hash_of([0, 1]))
        self.assertEqual(compare_box3d.hash_of([-1]), compare_box3d.hash_of([2**64 - 1]))


if __name__ == "__main__":
    unittest.main()
