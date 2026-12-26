import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "mutation_check"))
import mutation_check

CRATE = ROOT / "crates" / "tickora-solver"


class MutationTest(unittest.TestCase):
    def test_the_old_text_must_be_there_once(self):
        change = {"name": "sign", "file": "a.rs", "old": "+", "new": "-"}
        self.assertEqual(mutation_check.mutate("a + b", change), "a - b")
        for text in ("a b", "a + b + c"):
            with self.assertRaises(mutation_check.MutationError):
                mutation_check.mutate(text, change)

    def test_the_changes_of_the_solver_still_fit_its_code(self):
        changes = mutation_check.read_changes(CRATE / "tests" / "mutations.json")
        self.assertGreater(len(changes), 40)
        for change in changes:
            with self.subTest(change=change["name"]):
                mutation_check.mutate((CRATE / change["file"]).read_text(encoding="utf-8"), change)

    def test_a_copy_is_a_workspace_of_one_crate(self):
        with tempfile.TemporaryDirectory() as folder:
            target = mutation_check.copy_package(CRATE, Path(folder))
            manifest = (Path(folder) / "Cargo.toml").read_text(encoding="utf-8")
            self.assertIn('members = ["tickora-solver"]', manifest)
            self.assertNotIn("crates/coal-mine", manifest)
            self.assertTrue((target / "src" / "lib.rs").exists())

    def test_a_saved_verdict_ends_with_the_code_or_the_data_it_was_made_with(self):
        change = {"name": "sign", "file": "src/lib.rs", "old": "+", "new": "-"}
        with tempfile.TemporaryDirectory() as folder:
            crate = Path(folder)
            files = [crate / name for name in ("src/lib.rs", "src/table.txt", "tests/box3d.rs", "tests/common/cases.txt")]
            for file in files:
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text("before", encoding="utf-8")
            seen = {mutation_check.content_hash(crate, change)}
            self.assertEqual(seen, {mutation_check.content_hash(crate, change)})
            for file in files:
                file.write_text("after", encoding="utf-8")
                seen.add(mutation_check.content_hash(crate, change))
            self.assertEqual(len(seen), len(files) + 1)
            (crate / "tests" / "mutations.json").write_text("[]", encoding="utf-8")
            self.assertIn(mutation_check.content_hash(crate, change), seen)


if __name__ == "__main__":
    unittest.main()
