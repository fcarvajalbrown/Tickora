import csv
import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "port_box3d"))
import port_box3d


def convert(text):
    return port_box3d.convert_source(text)[0]


class CommentTest(unittest.TestCase):
    def test_every_kind_of_comment_goes(self):
        source = "//! module\n/// doc\npub fn a() {} // tail\n/* one /* nested */ still */\nfn b() { /* in */ let x = 1; }\n"
        self.assertEqual(convert(source), "pub fn a() {}\nfn b() {  let x = 1; }\n")

    def test_comment_marks_inside_text_stay(self):
        source = 'const URL: &str = "https://box2d.org /* x */";\nconst RAW: &str = r#"a // "b"#;\nconst QUOTE: char = \'"\';\nconst SLASH: char = \'/\';\n'
        self.assertEqual(convert(source), source)

    def test_lifetimes_are_not_characters(self):
        source = "fn a<'a>(x: &'a str) -> &'a str { x } // 'b'\n"
        self.assertEqual(convert(source), "fn a<'a>(x: &'a str) -> &'a str { x }\n")

    def test_an_open_block_comment_is_an_error(self):
        with self.assertRaises(port_box3d.PortError):
            convert("fn a() {} /* never closed")


class NumberTest(unittest.TestCase):
    def test_types_and_literals(self):
        self.assertEqual(
            convert("fn half(x: f32) -> f32 { 0.5 * x + 1.0f32 + 2_f32 + 1.0e5 }\n"),
            "use crate::real::Real;\nfn half(x: Real) -> Real { fix!(0.5) * x + fix!(1.0) + fix!(2.0) + fix!(1.0e5) }\n",
        )

    def test_ranges_tuple_fields_and_whole_numbers_stay(self):
        source = "fn a(p: ((i32, i32), i32)) -> i32 { for _ in 0..3 {} for _ in 0..=4 {} p.0.1 + 0x1e5 + 7u32 as i32 }\n"
        self.assertEqual(convert(source), source)

    def test_named_float_values(self):
        self.assertIn("Real::MAX, -Real::MAX, Real::EPSILON", convert("const A: [f32; 3] = [f32::MAX, -f32::MAX, f32::EPSILON];\n"))
        self.assertIn("= fix!(3.14159265359);", convert("const PI: f32 = core::f32::consts::PI;\n"))

    def test_tiny_thresholds_become_zero(self):
        self.assertIn("if x > Real::ZERO {}", convert("fn a(x: f32) { if x > 1000.0 * f32::MIN_POSITIVE {} }\n"))
        self.assertIn("if x <= Real::ZERO {}", convert("fn a(x: f32) { if x < 1000.0 * f32::MIN_POSITIVE {} }\n"))

    def test_casts_take_the_whole_operand(self):
        cases = {
            "count as f32": "Real::from_int(count as i64)",
            "(a + 1) as f32": "Real::from_int((a + 1) as i64)",
            "h.rows[i] as f32": "Real::from_int(h.rows[i] as i64)",
            "h.len() as f32": "Real::from_int(h.len() as i64)",
            "u16::MAX as f32": "Real::from_int(u16::MAX as i64)",
            "2.0 * i as f32": "fix!(2.0) * Real::from_int(i as i64)",
        }
        for source, expected in cases.items():
            with self.subTest(source=source):
                self.assertIn(f"x = {expected};", convert(f"fn a() {{ x = {source}; }}\n"))

    def test_floor_to_whole_number(self):
        self.assertIn("(x / y).floor_to_int();", convert("fn a(x: f32) { (x / y).floor() as i32; }\n"))

    def test_what_a_person_must_look_at_is_reported(self):
        warnings = port_box3d.convert_source("fn a(x: f32) -> bool { unsafe {} x.is_nan() || x < 1e-10 }\n")[1]
        self.assertEqual(warnings, ["unsafe is left for a person", "is_nan is left for a person", "literal 1e-10 is zero in fixed point"])


class ConfigurationTest(unittest.TestCase):
    def test_tests_and_double_precision_go(self):
        source = (
            "use a::b;\n#[cfg(test)]\nmod tests { fn t() {} }\n"
            '#[cfg(feature = "double-precision")]\n#[derive(Clone)]\npub struct Pos { x: f64 }\n'
            '#[cfg(not(feature = "double-precision"))]\npub type Pos = Vec3;\n'
            '#[cfg(feature = "double-precision")]\nconst Z: Pos = Pos { x: 0.0 };\nfn last() {}\n'
        )
        converted = convert(source)
        self.assertEqual(" ".join(converted.split()), "use a::b; pub type Pos = Vec3; fn last() {}")

    def test_a_block_that_starts_with_a_use_goes(self):
        source = 'fn a() {\n    #[cfg(feature = "double-precision")]\n    {\n        use b::c;\n    }\n    #[cfg(not(feature = "double-precision"))]\n    {\n        d()\n    }\n}\n'
        self.assertEqual(" ".join(convert(source).split()), "fn a() { { d() } }")

    def test_recording_calls_go_and_the_code_around_them_stays(self):
        source = (
            "fn a(w: &mut World) {\n    crate::recording::with_recording(w, |rec| {\n        rec.write(1);\n    });\n    b(w);\n"
            "    if c {\n        crate::recording::capture::rec(w, |rec, id| rec.write(id));\n        d(w);\n    }\n"
            "    let kept = crate::recording::other(w);\n}\n"
        )
        self.assertEqual(" ".join(convert(source).split()), "fn a(w: &mut World) { b(w); if c { d(w); } let kept = crate::recording::other(w); }")


def frozen_source():
    reference = port_box3d.frozen_sources()
    return reference / "box3d-rust-0.4.1" / "src" if reference else None


@unittest.skipUnless(frozen_source(), "the frozen sources are not on this machine")
class FrozenSourceTest(unittest.TestCase):
    def test_no_module_keeps_a_comment_or_a_float_type(self):
        files = [path for path in frozen_source().rglob("*.rs") if "recording" not in path.parts and "_tests" not in path.as_posix()]
        self.assertGreater(len(files), 150)
        for path in files:
            tokens = port_box3d.tokenize(convert(path.read_text(encoding="utf-8")))
            with self.subTest(path=path.name):
                self.assertFalse(any(port_box3d.is_comment(token) for token in tokens))
                self.assertNotIn(("ident", "f32"), tokens)


class ImportTest(unittest.TestCase):
    def test_import_writes_modules_and_the_unchecked_table(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            source = folder / "rust"
            (source / "joint").mkdir(parents=True)
            (source / "joint" / "weld.rs").write_text(
                "/// (b3GetWeldSpring)\npub fn get_spring(x: f32) -> f32 { x }\nimpl Weld { pub fn new() -> Self { Weld } }\n", encoding="utf-8"
            )
            reference = folder / "c"
            (reference / "src").mkdir(parents=True)
            (reference / "src" / "weld.c").write_text("b3Fixed b3GetWeldSpring( b3Fixed x )\n", encoding="utf-8")
            port_box3d.import_modules(source, reference, folder / "out", folder / "ported", ["joint/weld"], False)
            with (folder / "ported" / "joint.csv").open(encoding="utf-8", newline="") as handle:
                rows = list(csv.reader(handle))
            self.assertEqual(
                rows,
                [
                    ["function", "c_function", "test", "status"],
                    ["joint/weld::Weld::new", "", "", "unchecked"],
                    ["joint/weld::get_spring", "b3GetWeldSpring", "", "unchecked"],
                ],
            )
            self.assertNotIn("//", (folder / "out" / "joint" / "weld.rs").read_text(encoding="utf-8"))
            with self.assertRaises(port_box3d.PortError):
                port_box3d.import_modules(source, reference, folder / "out", folder / "ported", ["joint/weld"], False)

    def test_a_checked_row_survives_a_second_import(self):
        with tempfile.TemporaryDirectory() as folder:
            table = Path(folder) / "distance.csv"
            port_box3d.merge_table(table, [["a", "b3A", "", "unchecked"]])
            table.write_text(table.read_text(encoding="utf-8").replace("unchecked", "same"), encoding="utf-8", newline="\n")
            port_box3d.merge_table(table, [["a", "b3A", "", "unchecked"], ["b", "", "", "unchecked"]])
            self.assertEqual(table.read_text(encoding="utf-8"), "function,c_function,test,status\na,b3A,,same\nb,,,unchecked\n")


class TableTest(unittest.TestCase):
    def check(self, rows, tests="fn all() { near(a.speed()); }\n"):
        with tempfile.TemporaryDirectory() as folder:
            crate = Path(folder)
            for name in ("src", "tests", "ported"):
                (crate / name).mkdir()
            (crate / "src" / "distance.rs").write_text("pub fn near() {}\nfn far() {}\nimpl Body { pub fn speed() {} }\n", encoding="utf-8")
            (crate / "tests" / "all.rs").write_text(tests, encoding="utf-8")
            port_box3d.merge_table(crate / "ported" / "distance.csv", rows)
            return port_box3d.check_tables(crate)

    def test_a_complete_table_has_no_problems(self):
        rows = [["distance::near", "b3Near", "tests/all.rs", "same"], ["distance::far", "", "", "retyped"], ["distance::Body::speed", "", "tests/all.rs", "rewritten"]]
        self.assertEqual(self.check(rows), [])

    def test_missing_wrong_and_forgotten_entries_are_named(self):
        rows = [["distance::near", "b3Near", "", "same"], ["distance::far", "", "tests/all.rs", "done"], ["distance::gone", "", "", "same"]]
        self.assertEqual(
            sorted(self.check(rows)),
            [
                "distance::Body::speed: no row in distance.csv",
                "distance::far: status 'done'",
                "distance::far: tests/all.rs does not call it",
                "distance::gone: in distance.csv but not in the code",
                "distance::near: called in tests/all.rs, but its test is empty",
            ],
        )

    def test_a_call_through_the_module_counts(self):
        rows = [["distance::near", "b3Near", "", "same"], ["distance::far", "", "", "same"], ["distance::Body::speed", "", "", "same"]]
        tests = "fn near() { distance::near(); other::far(); }\n"
        self.assertEqual(self.check(rows, tests), ["distance::near: called in tests/all.rs, but its test is empty"])

    def crate_and_frozen_source(self, folder, rows):
        texts = {
            "frozen": "/// (b3Near)\npub fn near(\n    a: i32,\n) -> i32 {\n    a // kept\n}\nfn half(x: f32) -> f32 { 0.5 * x }\nfn far() -> i32 { 1 }\nfn open() {}\n",
            "src": "pub fn near(a: i32) -> i32 { a }\nfn half(x: Real) -> Real {\n    fix!(0.5) * x\n}\nfn far() -> i32 { 2 }\nfn open() { far(); }\nfn new() {}\n",
        }
        for name, text in texts.items():
            (folder / name).mkdir()
            (folder / name / "distance.rs").write_text(text, encoding="utf-8")
        (folder / "tests").mkdir()
        port_box3d.merge_table(folder / "ported" / "distance.csv", [[f"distance::{name}", "", "", status] for name, status in rows.items()])
        return folder, folder / "frozen"

    def test_a_status_that_the_texts_contradict_is_named_and_corrected(self):
        right = {"near": "same", "half": "retyped", "far": "rewritten", "open": "unchecked", "new": "rewritten"}
        wrong = {"near": "retyped", "half": "rewritten", "far": "same", "open": "unchecked", "new": "same"}
        with tempfile.TemporaryDirectory() as folder:
            crate, frozen = self.crate_and_frozen_source(Path(folder), wrong)
            self.assertEqual(port_box3d.check_tables(crate), [])
            self.assertEqual(
                sorted(port_box3d.check_tables(crate, frozen)),
                sorted(f"distance::{name}: {wrong[name]}, but its text is {right[name]}" for name in ("near", "half", "far", "new")),
            )
            self.assertEqual(port_box3d.correct_statuses(crate, frozen), 4)
            self.assertEqual(port_box3d.check_tables(crate, frozen), [])
            rows = port_box3d.read_table(crate / "ported" / "distance.csv")
            self.assertEqual({row[0].partition("::")[2]: row[3] for row in rows}, right)

    def test_the_tables_of_the_solver_are_complete(self):
        self.assertEqual(port_box3d.check_tables(ROOT / "crates" / "tickora-solver", frozen_source()), [])

    def test_the_solver_has_no_comments_floats_or_unsafe_code(self):
        source = ROOT / "crates" / "tickora-solver" / "src"
        found = []
        for path in sorted(source.rglob("*.rs")):
            name = path.relative_to(source).as_posix()
            for token in port_box3d.tokenize(path.read_text(encoding="utf-8")):
                if port_box3d.is_comment(token) or token[1] == "unsafe" or (token[1] in ("f32", "f64") and name != "real.rs"):
                    found.append(f"{name}: {token[1]}")
        self.assertEqual(found, [])


class FreezeTest(unittest.TestCase):
    def test_hash_ignores_line_endings_and_git(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            for name, content in (("a", b"x\ny\n"), ("b", b"x\r\ny\r\n")):
                (folder / name / ".git").mkdir(parents=True)
                (folder / name / "file.c").write_bytes(content)
                (folder / name / ".git" / "HEAD").write_text(name, encoding="utf-8")
            first = port_box3d.tree_hash(folder / "a")
            self.assertEqual(first, port_box3d.tree_hash(folder / "b"))
            line = f"{hashlib.sha256(b'x' + bytes([10]) + b'y' + bytes([10])).hexdigest()}  file.c\n"
            self.assertEqual(first, {"files": 1, "sha256": hashlib.sha256(line.encode()).hexdigest()})

    def test_record_names_both_sources(self):
        record = json.loads(port_box3d.RECORD.read_text(encoding="utf-8"))
        self.assertEqual(sorted(record), ["box3d-rust-0.4.1", "fixed3d"])
        self.assertTrue(record["fixed3d"]["commit"].startswith("044edcb"))

    def test_a_changed_source_is_not_frozen(self):
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            (folder / "source").mkdir()
            (folder / "source" / "file.c").write_text("changed", encoding="utf-8")
            with self.assertRaises(port_box3d.PortError):
                port_box3d.freeze([("fixed3d", folder / "source")], folder / "reference")


if __name__ == "__main__":
    unittest.main()
