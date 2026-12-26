import importlib.util
import os
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / "tools" / "build" / "run_part.py"
SPEC = importlib.util.spec_from_file_location("run_part", SCRIPT)
run_part = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(run_part)

DREAM = "dream-0123456789abcdef"


class RunPartTest(unittest.TestCase):
    def run_script(self, parts, *command):
        environment = {**os.environ, "TICKORA_TEST_PARTS": parts, "CARGO_PKG_NAME": "tickora-mine-mcp"}
        return subprocess.run([sys.executable, str(SCRIPT), *command], capture_output=True, text=True, env=environment)

    def test_a_program_of_another_part_is_named_and_not_started(self):
        run = self.run_script("rest scenarios", DREAM)
        self.assertEqual(run.returncode, 0, run.stderr)
        self.assertIn("tickora-mine-mcp/dream runs in the part dream", run.stdout)

    def test_a_program_of_this_part_is_started(self):
        self.assertNotEqual(self.run_script("dream", DREAM).returncode, 0)

    def test_the_exit_code_of_the_program_is_kept(self):
        for code in (0, 101):
            run = self.run_script("rest", sys.executable, "-c", f"raise SystemExit({code})")
            self.assertEqual(run.returncode, code, run.stderr)

    def test_an_unknown_or_missing_part_is_a_failure(self):
        for parts in ("", "drem", "rest drem"):
            self.assertNotEqual(self.run_script(parts, DREAM).returncode, 0, parts)

    def test_a_program_nobody_listed_is_in_the_rest(self):
        self.assertEqual(run_part.part_of("tickora-new/written_tomorrow"), "rest")

    def test_every_listed_program_exists(self):
        for name in set().union(*run_part.PARTS.values()):
            package, program = name.split("/")
            folder = ROOT / "crates" / package
            own = program == package.replace("-", "_") and (folder / "src" / "lib.rs").is_file()
            self.assertTrue(own or (folder / "tests" / f"{program}.rs").is_file(), name)

    def test_the_workflow_runs_every_part_once_on_each_system(self):
        text = (ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
        for system in ("windows-latest", "ubuntu-latest"):
            rows = re.findall(rf"- os: {system}\n\s+parts: (.+)", text)
            self.assertEqual(sorted(" ".join(rows).split()), sorted([*run_part.PARTS, run_part.REST]), system)


if __name__ == "__main__":
    unittest.main()
