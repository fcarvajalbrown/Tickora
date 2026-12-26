import io
import json
import struct
import sys
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools" / "package"))

import package
import smoke


def crate(folder, name="thing", licence="MIT", source="registry"):
    return {"id": name, "name": name, "version": "1.0.0", "license": licence, "authors": ["Ana"], "repository": None, "source": source, "manifest_path": str(folder / name / "Cargo.toml")}


def node(name, *uses):
    return {"id": name, "deps": [{"pkg": used, "dep_kinds": [{"kind": kind}]} for used, kind in uses]}


def windows_program(subsystem):
    data = bytearray(512)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 0x3C, 128)
    data[128:132] = b"PE\0\0"
    struct.pack_into("<H", data, 128 + 24 + 68, subsystem)
    return bytes(data)


GAME = {"name": "well", "version": "1.2.0", "title": "The Well", "server": "well-mcp", "host": None, "assets": None, "project": {}, "engine": "0.7.0"}


class PackageTests(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.folder = Path(scratch.name)

    def write(self, name, text):
        path = self.folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def test_only_the_subsystem_of_the_program_changes(self):
        changed = package.with_subsystem(windows_program(3), package.WINDOWS_PROGRAM)
        self.assertEqual(changed, windows_program(2))
        path = self.folder / "well.exe"
        path.write_bytes(changed)
        self.assertEqual(smoke.subsystem(path), 2)
        with self.assertRaises(package.PackageError):
            package.with_subsystem(b"\x7fELF" + bytes(200), 2)

    def test_folder_names_of_the_builder_are_found_in_any_spelling(self):
        folder = Path("C:/Users/Ana") if sys.platform == "win32" else Path("/home/ana")
        self.assertEqual(package.find_leaks(b"nothing here", [folder]), [])
        self.assertTrue(package.find_leaks(b"\0" + str(folder).lower().encode() + b"/x\0", [folder]))

    def test_notices_follow_what_is_linked_and_leave_out_our_own_crates(self):
        names = ["well", "used", "deep", "build-only", "tickora-core"]
        packages = [crate(self.folder, name, source=None if name == "well" else "registry") for name in names]
        nodes = [node("well", ("used", None), ("build-only", "build"), ("tickora-core", None)), node("used", ("deep", None)), node("deep"), node("build-only"), node("tickora-core")]
        found = package.linked_crates({"packages": packages, "resolve": {"nodes": nodes}}, ["well"])
        self.assertEqual([p["name"] for p in found], ["deep", "used"])

    def test_a_text_two_crates_share_is_written_once(self):
        self.write("one/LICENSE-MIT", "Copyright Ana\n\nPermission")
        self.write("two/license.txt", "Copyright Ana\r\n\r\nPermission\r\n")
        self.write("two/src/vendored/COPYING", "Another text")
        text = package.crate_notices([crate(self.folder, "one"), crate(self.folder, "two")])
        self.assertEqual(text.count("Permission"), 1)
        self.assertIn("Another text", text)
        self.assertIn("texts 1, 2", text)

    def test_a_crate_without_a_text_needs_one_we_have(self):
        text = package.crate_notices([crate(self.folder, "bare", "MIT OR Apache-2.0")])
        self.assertIn("Apache License", text)
        with self.assertRaises(package.PackageError):
            package.crate_notices([crate(self.folder, "bare", "MIT")])

    def test_the_readme_has_the_controls_and_the_registration(self):
        for system, program, folder in (("windows", "well.exe", "%LOCALAPPDATA%"), ("linux", "./well", "~/.local/share")):
            text = package.readme(GAME, system, {"revision": "abc"}, "Keys: W walk")
            for wanted in ("The Well", "Keys: W walk", program, folder, "well-mcp doctor", "copyright Felipe Carvajal Brown", package.ENGINE_SOURCE):
                self.assertIn(wanted, text)
            self.assertEqual("well.com, is only for terminals" in text, system == "windows")
            registration = text[text.index("{\n"):text.index("\n}\n") + 2]
            server = json.loads(registration)["mcpServers"]["well"]
            self.assertIn("/well-1.2.0/well-mcp", server["command"])
            self.assertEqual(server["args"], [])

    def test_the_levels_of_a_game_go_with_it_and_the_readme_says_so(self):
        self.assertEqual(package.project_files(self.folder), {})
        for name in ("tickora.json", "levels/hall.level.json", "levels/deep/well.level.json", "levels/hall.tkc", "levels/hall.rhai", "scripts/doors.rhai", "scripts/tool.py", "kinds/iron_door.kind.json", "items/fuse.item.json", "meters/air.meter.json", "languages/es.json", "levels/notes.txt", "work/old.level.json"):
            self.write(name, "{}")
        found = package.project_files(self.folder)
        self.assertEqual(list(found), ["tickora.json", "levels/deep/well.level.json", "levels/hall.level.json", "levels/hall.tkc", "levels/hall.rhai", "scripts/doors.rhai", "kinds/iron_door.kind.json", "items/fuse.item.json", "meters/air.meter.json", "languages/es.json"])
        readme = lambda project: package.readme(GAME | {"project": project}, "linux", {"revision": "abc"}, "")
        self.assertIn('"levels"', readme(found))
        self.assertIn('"scripts"', readme(found))
        self.assertNotIn('"scripts"', readme({"levels/hall.level.json": None}))
        self.assertNotIn('"levels"', readme({}))

    def test_archives_have_the_same_bytes_each_time_and_keep_what_can_run(self):
        files = {"b": (b"run", True), "a/c.txt": (b"read", False)}
        turned = dict(reversed(files.items()))
        for pack in (package.zip_bytes, package.tar_bytes):
            self.assertEqual(pack(files, "well-1"), pack(turned, "well-1"))
        with zipfile.ZipFile(io.BytesIO(package.zip_bytes(files, "well-1"))) as archive:
            self.assertEqual(archive.namelist(), ["well-1/a/c.txt", "well-1/b"])
        with tarfile.open(fileobj=io.BytesIO(package.tar_bytes(files, "well-1"))) as archive:
            self.assertEqual([entry.mode for entry in archive], [0o644, 0o755])

    def test_smoke_unpacks_one_folder_and_refuses_a_loose_archive(self):
        path = self.folder / "well.zip"
        path.write_bytes(package.zip_bytes({"b": (b"run", True)}, "well-1"))
        (self.folder / "out").mkdir()
        self.assertEqual(smoke.unpack(path, self.folder / "out").name, "well-1")
        with zipfile.ZipFile(path, "a") as archive:
            archive.writestr("loose.txt", "x")
        (self.folder / "again").mkdir()
        with self.assertRaises(smoke.SmokeError):
            smoke.unpack(path, self.folder / "again")

    def test_a_folder_without_a_game_is_an_error(self):
        with self.assertRaises(package.PackageError):
            package.package(self.folder)


if __name__ == "__main__":
    unittest.main()
