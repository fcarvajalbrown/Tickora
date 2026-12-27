import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "mcp"))
import hold_talk


class StartWithoutACopy(unittest.TestCase):
    def test_a_fresh_clone_says_in_the_client_what_to_run(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = Path(scratch)
            (folder / "tools" / "mcp").mkdir(parents=True)
            shutil.copy(ROOT / "tools" / "mcp" / "start.py", folder / "tools" / "mcp")
            entry = json.loads((ROOT / ".mcp.json").read_text(encoding="utf-8"))
            entry["mcpServers"]["tickora"]["command"] = sys.executable
            (folder / ".mcp.json").write_text(json.dumps(entry), encoding="utf-8")
            with self.assertRaises(hold_talk.TalkError) as refused:
                list(hold_talk.talk(folder))
        self.assertIn("python tools/mcp/install.py", str(refused.exception))

    def test_the_entry_starts_a_script_that_is_there(self):
        entry = json.loads((ROOT / ".mcp.json").read_text(encoding="utf-8"))["mcpServers"]["tickora"]
        self.assertEqual(entry["command"], "python")
        self.assertTrue((ROOT / entry["args"][-1]).is_file())


if __name__ == "__main__":
    unittest.main()
