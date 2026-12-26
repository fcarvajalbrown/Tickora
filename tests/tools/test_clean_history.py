import pathlib
import subprocess
import sys
import tempfile
import unittest

TOOL = pathlib.Path(__file__).resolve().parents[2] / "tools" / "clean_history" / "clean_history.py"


class CleanHistory(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.repo = pathlib.Path(self.folder.name)
        self.git("init", "-q", "-b", "main")
        self.git("config", "user.name", "Test")
        self.git("config", "user.email", "test@example.com")
        self.git("config", "commit.gpgsign", "false")
        self.save("open.md", "first", "docs: first")
        self.git("switch", "-q", "-c", "work")
        self.save("plot/secret.md", "the end", "docs: only the secret")
        self.save("open.md", "second", "docs: second")
        self.git("switch", "-q", "-c", "side")
        self.save("side.md", "side", "docs: side")
        self.git("switch", "-q", "work")
        self.save("plot/other.md", "more", "docs: secret again")
        self.save("names with space.md", "x", "docs: a line\n\nM 100644 text in a message")
        self.git("merge", "-q", "--no-edit", "side")

    def git(self, *words):
        done = subprocess.run(["git", "-C", str(self.repo), *words], capture_output=True, text=True, check=True)
        return done.stdout

    def save(self, name, text, message):
        path = self.repo / name
        path.parent.mkdir(exist_ok=True)
        path.write_text(text, encoding="utf-8")
        self.git("add", "-A")
        self.git("commit", "-q", "-m", message)

    def clean(self, target):
        return subprocess.run(
            [sys.executable, "-I", str(TOOL), "work", target, "--base", "main", "--without", "plot", "--repo", str(self.repo)],
            capture_output=True, text=True,
        )

    def test_the_files_leave_every_commit_and_the_rest_stays(self):
        done = self.clean("clean")
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("4 commits kept, 2 left out", done.stdout)
        self.assertEqual(self.git("log", "--format=%h", "clean", "--", "plot"), "")
        self.assertEqual(self.git("diff", "--name-only", "clean", "work").split(), ["plot/other.md", "plot/secret.md"])
        self.assertEqual(self.git("merge-base", "clean", "main"), self.git("rev-parse", "main"))
        self.assertIn("M 100644 text in a message", self.git("log", "--format=%B", "clean"))
        self.assertEqual(len(self.git("log", "--merges", "--format=%h", "clean").split()), 1)

    def test_the_same_history_gives_the_same_commits(self):
        self.assertEqual(self.clean("one").returncode, 0)
        self.assertEqual(self.clean("two").returncode, 0)
        self.assertEqual(self.git("rev-parse", "one"), self.git("rev-parse", "two"))

    def test_a_branch_that_is_there_is_not_touched(self):
        before = self.git("rev-parse", "side")
        self.assertNotEqual(self.clean("side").returncode, 0)
        self.assertEqual(self.git("rev-parse", "side"), before)


if __name__ == "__main__":
    unittest.main()
