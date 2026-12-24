import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
GIT = shutil.which("git")
BASH = next((folder / "bin" / "bash.exe" for folder in Path(GIT or ROOT).resolve().parents if (folder / "bin" / "bash.exe").exists()), None)


@unittest.skipUnless(os.name == "nt" and BASH, "needs Git Bash on Windows")
class LinuxCheckTest(unittest.TestCase):
    def run_script(self, script, *arguments):
        with tempfile.TemporaryDirectory() as folder:
            stub = Path(folder) / "wsl"
            stub.write_text('#!/bin/sh\necho "wsl $*"\n', encoding="utf-8", newline="\n")
            environment = {key: value for key, value in os.environ.items() if key != "WSL_DISTRO_NAME"}
            command = 'export PATH="$(cygpath "$1"):$PATH"; script="$2"; shift 2; exec bash "$script" "$@"'
            return subprocess.run([str(BASH), "-c", command, "bash", folder, script.as_posix(), *arguments], capture_output=True, text=True, encoding="utf-8", env=environment)

    def git(self, folder, *arguments):
        identity = ["-c", "user.name=test", "-c", "user.email=test@localhost", "-c", "commit.gpgsign=false"]
        return subprocess.run([GIT, *identity, "-C", str(folder), *arguments], capture_output=True, text=True, check=True).stdout.strip()

    def test_head_means_the_worktree_the_script_is_in(self):
        with tempfile.TemporaryDirectory() as folder:
            main, tree = Path(folder) / "main", Path(folder) / "tree"
            (main / "tools" / "build").mkdir(parents=True)
            shutil.copy(ROOT / "tools" / "build" / "linux-check.sh", main / "tools" / "build")
            self.git(main, "init", "-q")
            self.git(main, "add", ".")
            self.git(main, "commit", "-q", "-m", "one")
            self.git(main, "worktree", "add", "-q", "-b", "side", str(tree))
            self.git(tree, "commit", "-q", "--allow-empty", "-m", "two")
            head = self.git(tree, "rev-parse", "HEAD")
            self.assertNotEqual(head, self.git(main, "rev-parse", "HEAD"))
            script = tree / "tools" / "build" / "linux-check.sh"

            result = self.run_script(script, "HEAD", "test", "--workspace")
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn(f"HEAD is {head}", result.stdout)
            self.assertRegex(result.stdout, rf"wsl .*/tree/tools/build/linux-check.sh --from .*/main {head} test --workspace")

            result = self.run_script(script, "no-such-branch", "test")
            self.assertNotEqual(result.returncode, 0)
            self.assertNotIn("wsl ", result.stdout)


if __name__ == "__main__":
    unittest.main()
