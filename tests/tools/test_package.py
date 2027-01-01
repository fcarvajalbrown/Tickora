import io
import json
import re
import struct
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
import zipfile
from pathlib import Path
from unittest import mock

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


GAME = {"name": "well", "version": "1.2.0", "title": "The Well", "players_folder": "The Well", "server": "well-mcp", "host": None, "assets": None, "project": {}, "engine": "0.7.0"}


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

    def test_old_light_stops_the_package_with_the_words_of_the_baker(self):
        level = self.write("levels/hall.level.json", '{"objects": [{"kind": "mesh"}]}')
        game = {"folder": self.folder, "project": {"levels/hall.level.json": level}}
        said = subprocess.CompletedProcess([], 1, "", "levels/hall.light.tkp is older than the level. Bake the light again.\n")
        with mock.patch.object(package.subprocess, "run", return_value=said) as run:
            package.check_light(game)
            run.assert_not_called()
            level.write_text('{"objects": [{"kind": "light_box"}]}', encoding="utf-8")
            with self.assertRaisesRegex(package.PackageError, "^levels/hall.light.tkp is older than the level. Bake the light again.$"):
                package.check_light(game)
            self.assertEqual(run.call_args.args[0][-2:], ["--check", str(self.folder)])
            run.return_value = subprocess.CompletedProcess([], 0, "", "")
            package.check_light(game)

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
        for system, program, folder in (("windows", "well.exe", "%LOCALAPPDATA%\\The Well\n"), ("linux", "./well", "~/.local/share/The Well\n")):
            text = package.readme(GAME, system, {"revision": "abc"}, "Keys: W walk")
            for wanted in ("The Well", "Keys: W walk", program, folder, "well-mcp doctor", "copyright Felipe Carvajal Brown", package.ENGINE_SOURCE):
                self.assertIn(wanted, text)
            self.assertNotIn("well.com", text)
            self.assertEqual("well --help | more" in text, system == "windows")
            registration = text[text.index("{\n"):text.index("\n}\n") + 2]
            server = json.loads(registration)["mcpServers"]["well"]
            self.assertIn("/well-1.2.0/well-mcp", server["command"])
            self.assertEqual(server["args"], [])

    def test_the_console_stays_out_unless_the_project_asks_for_it_and_is_then_told(self):
        self.assertFalse(package.keeps_the_console(self.folder))
        for text, wanted in (("{}", False), ('{"console": false}', False), ('{"console": true}', True)):
            self.write("tickora.json", text)
            self.assertEqual(package.keeps_the_console(self.folder), wanted)
        told = lambda is_kept: package.readme(GAME | {"console": is_kept}, "windows", {"revision": "abc"}, "")
        self.assertIn("developer console", told(True))
        self.assertNotIn("developer console", told(False))
        source = (Path(package.__file__).parents[2] / "crates/tickora-core/src/console.rs").read_bytes()
        self.assertIn(package.CONSOLE_MARK, source)
        package.check_console("well.exe", source, True)
        package.check_console("well.exe", b"a game", False)
        with self.assertRaisesRegex(package.PackageError, "developer console"):
            package.check_console("well.exe", source, False)

    def test_the_folder_of_the_player_has_the_title_without_what_a_folder_cannot_hold(self):
        for title, wanted in (("El Chifl\u00f3n del Diablo", "El Chifl\u00f3n del Diablo"), ("Well: The Return?", "Well The Return"), (" The Well... ", "The Well"), ("..", "well")):
            self.assertEqual(package.data_folder(GAME | {"players_folder": title}, "windows"), f"%LOCALAPPDATA%\\{wanted}")

    def test_the_folder_of_the_player_stays_when_the_title_changes(self):
        manifest = self.folder.resolve() / "Cargo.toml"
        self.write("assets/CREDITS.md", "x")
        for options, wanted in (({"title": "The Well"}, "The Well"), ({"title": "The Deep Well", "folder": "The Well"}, "The Well"), ({}, "Well")):
            crate = {"name": "well", "version": "1.2.0", "id": "well", "source": None, "manifest_path": str(manifest), "metadata": {"tickora": options}, "targets": [{"name": name, "kind": ["bin"]} for name in ("well", "well-mcp")]}
            game = package.describe(manifest, {"packages": [crate, {"name": "tickora-core", "version": "0.7.0", "source": None, "manifest_path": "core/Cargo.toml", "targets": []}]})
            self.assertEqual(package.data_folder(game, "windows"), f"%LOCALAPPDATA%\\{wanted}")

    def test_the_levels_of_a_game_go_with_it_and_the_readme_says_so(self):
        self.assertEqual(package.project_files(self.folder), {})
        for name in ("tickora.json", "levels/hall.level.json", "levels/deep/well.level.json", "levels/hall.tkc", "levels/hall.light.tkp", "levels/hall.rhai", "levels/hall.graph.json", "scripts/doors.rhai", "graphs/doors.graph.json", "scripts/tool.py", "kinds/iron_door.kind.json", "items/fuse.item.json", "meters/air.meter.json", "languages/es.json", "fonts/House.ttf", "fonts/OFL.txt", "fonts/House.fnt", "levels/notes.txt", "work/old.level.json"):
            self.write(name, "{}")
        found = package.project_files(self.folder)
        self.assertEqual(list(found), ["tickora.json", "levels/deep/well.level.json", "levels/hall.level.json", "levels/hall.tkc", "levels/hall.light.tkp", "levels/hall.rhai", "levels/hall.graph.json", "scripts/doors.rhai", "graphs/doors.graph.json", "kinds/iron_door.kind.json", "items/fuse.item.json", "meters/air.meter.json", "languages/es.json", "fonts/House.ttf", "fonts/OFL.txt"])
        readme = lambda project: package.readme(GAME | {"project": project}, "linux", {"revision": "abc"}, "")
        self.assertIn('"levels"', readme(found))
        self.assertIn('"scripts"', readme(found))
        self.assertNotIn('"scripts"', readme({"levels/hall.level.json": None}))
        self.assertNotIn('"levels"', readme({}))

    def test_only_assets_the_engine_reads_go_with_a_game(self):
        kept = ["audio/deep/drip.OGG", "audio/manifest.json", "manifest.json", "materials/rock.material.json", "meshes/bell.bin", "meshes/bell.gltf", "meshes/LICENSE.txt", "music/deep/well.music.json", "normals/rock.png"]
        asked = "voices/words.csv"
        left = ["CREDITS.md.bak", "audio/mix.py", "gobos/bars.xcf", "meshes/.old/bell.glb", "meshes/bell.blend", "music/plans.json", "notes.txt", "plans/map.png"]
        for name in [*kept, asked, *left, "CREDITS.md"]:
            self.write(f"assets/{name}", "x")
        assets = self.folder / "assets"
        found, out = package.asset_files(assets, assets / "CREDITS.md", ["voices/*.csv"])
        self.assertEqual(sorted(found), sorted([*kept, asked]))
        self.assertEqual(out, sorted(left))
        names = [f"assets/{name}" for name in found]
        self.assertEqual(smoke.stray_files(names, set()), [f"assets/{asked}"])
        self.assertEqual(smoke.stray_files(names, set(), [f"assets/{asked}"]), [])

    def test_a_file_a_level_or_an_item_names_and_the_game_lacks_is_told(self):
        level = {"world": {"music": "music/lost.music.json"}, "objects": [{"set": {"mesh": "meshes/wall.glb", "words": "audio/ is a folder", "open_sound": "audio/creak.wav"}}]}
        files = {
            "tickora.json": {"first_level": "levels/hall.level.json"},
            "levels/well.level.json": level,
            "items/fuse.item.json": {"model": "meshes/fuse.glb"},
            "assets/music/well.music.json": {"layers": [{"sound": "audio/low.ogg"}, {"sound": "audio/drums.ogg"}]},
        }
        files = {name: json.dumps(said).encode() for name, said in files.items()} | {"assets/meshes/wall.glb": b"", "assets/audio/low.ogg": b""}
        self.assertEqual(package.missing_files(files), [
            "assets/audio/drums.ogg, named in assets/music/well.music.json",
            "assets/meshes/fuse.glb, named in items/fuse.item.json",
            "assets/audio/creak.wav, named in levels/well.level.json",
            "assets/music/lost.music.json, named in levels/well.level.json",
            "levels/hall.level.json, named in tickora.json",
        ])
        with self.assertRaises(package.PackageError):
            package.missing_files({"levels/well.level.json": b"{"})

    def test_the_starter_has_all_it_names_and_nothing_that_stays_home(self):
        folder = REPO / "templates" / "starter"
        assets, left_out = package.asset_files(folder / "assets", folder / "assets/CREDITS.md")
        project = package.project_files(folder)
        files = {f"assets/{name}": path.read_bytes() for name, path in assets.items()} | {name: path.read_bytes() for name, path in project.items()}
        self.assertEqual(left_out, [])
        self.assertEqual(package.missing_files(files), [])
        self.assertEqual(smoke.stray_files(files, set()), [])
        for inside in ("levels", "items", "assets/meshes", "assets/textures", "assets/normals", "assets/audio"):
            self.assertTrue(any(name.startswith(f"{inside}/") for name in files), inside)
        for ending in (".level.json", ".tkc", ".rhai"):
            here = {p.relative_to(folder).as_posix() for p in (folder / "levels").rglob(f"*{ending}")}
            self.assertTrue(here and here <= files.keys(), ending)

    def test_what_does_not_belong_in_a_finished_game_is_found(self):
        right = ["README.txt", "well.exe", "well-mcp.exe", "levels/a.level.json", "scripts/a.rhai", "licences/rust/COPYRIGHT-library.html"]
        wrong = [".git/config", "Cargo.toml", "assets/meshes/a.py", "levels/.a.level.json", "levels/notes.md", "other.exe", "well.com", "scenarios/win.json", "src/main.rs", "tools/a.py"]
        self.assertEqual(smoke.stray_files([*wrong, *right], {"well.exe", "well-mcp.exe"}), sorted(wrong))

    def test_libraries_a_new_windows_lacks_are_found(self):
        self.assertEqual(smoke.extra_libraries(b"\0KERNEL32.dll\0ucrtbase.dll\0vcruntime140\0"), [])
        self.assertEqual(smoke.extra_libraries(b"\0VCRUNTIME140_1.dll\0libgcc_s_seh-1.dll\0"), ["vcruntime140", "libgcc_s"])

    def test_a_scenario_becomes_calls_of_the_tool_server(self):
        walk, stop = [{"type": "move"}], [{"type": "stop"}]
        scenario = {"seed": 4, "start": "hall", "inputs": [{"at": 0, "inputs": walk}, {"at": 9, "inputs": stop}], "run_to": 20}
        self.assertEqual(smoke.scenario_calls(scenario, "a.tkil"), [
            ("tickora_reset", {"seed": 4, "start": "hall"}),
            ("tickora_step", {"ticks": 9, "inputs": walk}),
            ("tickora_step", {"ticks": 11, "inputs": stop}),
            ("tickora_save_log", {"path": "a.tkil"}),
        ])
        late = smoke.scenario_calls({"seed": 4, "inputs": [{"at": 5, "inputs": walk}], "run_to": 6}, "a.tkil")
        self.assertEqual(late[1:3], [("tickora_step", {"ticks": 5}), ("tickora_step", {"ticks": 1, "inputs": walk})])

    def test_every_font_baked_into_a_game_has_its_notice(self):
        baker = (REPO / "tools/font_bake/bake_font.py").read_text(encoding="utf-8")
        baked = set(re.findall(r"assets/fonts/([a-z-]+)", baker))
        self.assertTrue(baked)
        self.assertEqual({f"fonts/{name}.txt" for name in baked}, set(package.font_notices()))

    def test_the_sizes_name_the_largest_first(self):
        files = {"assets/audio/a.wav": bytes(3_000_000), "assets/manifest.json": b"", "levels/a.level.json": bytes(10_000), "well.exe": bytes(9_000_000)}
        rows = [line.split(" MB  ") for line in package.size_table(files, 5_000_000).splitlines()]
        self.assertEqual([name for _, name in rows], ["archive", "unpacked", "well.exe", "assets/audio", "levels", "assets"])
        self.assertEqual(float(rows[1][0]), 12.01)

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

    def test_no_library_of_a_game_holds_the_folder_it_was_built_in(self):
        waiting = [REPO / "templates/starter", REPO / "crates/coal-mine"]
        known = set()
        while waiting:
            crate = waiting.pop().resolve()
            if crate in known:
                continue
            known.add(crate)
            wanted = tomllib.loads((crate / "Cargo.toml").read_text(encoding="utf-8")).get("dependencies", {})
            wanted = [it for it in wanted.values() if isinstance(it, dict) and "path" in it and not it.get("optional")]
            waiting += [crate / it["path"] for it in wanted]
            for source in (crate / "src").rglob("*.rs"):
                if source.name == "main.rs":
                    continue
                code = source.read_text(encoding="utf-8").split("#[cfg(test)]")[0]
                self.assertNotIn('env!("CARGO_MANIFEST_DIR")', code, source)
        self.assertIn(REPO / "crates/tickora-new", known)

    def test_a_folder_without_a_game_is_an_error(self):
        with self.assertRaises(package.PackageError):
            package.package(self.folder)


if __name__ == "__main__":
    unittest.main()
