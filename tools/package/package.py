import argparse
import gzip
import hashlib
import io
import json
import os
import re
import struct
import subprocess
import sys
import tarfile
import tomllib
import zipfile
from pathlib import Path

ENGINE = Path(__file__).resolve().parents[2]
LICENCE_FILE = re.compile(r"(un)?licen[sc]e|copying|copyright|notice", re.IGNORECASE)
APACHE = ENGINE / "assets/fonts/special-elite/LICENSE.txt"
FONT_NOTES = {"special-elite": "Special Elite by Brian J. Bonislawsky, Astigmatic (http://www.astigmatic.com), Apache License 2.0. The game holds it as pictures of its letters, drawn from the original file."}
ZIP_TIME = (1980, 1, 1, 0, 0, 0)
WINDOWS_PROGRAM = 2
PICTURES = ("png", "jpg", "jpeg")
SOUNDS = ("wav", "ogg", "oga", "mp3", "flac", "json")
MODELS = ("glb", "gltf", "bin", *PICTURES)
ASSET_ENDINGS = {"meshes": MODELS, "textures": (*PICTURES, "json"), "materials": (*PICTURES, "json"), "normals": PICTURES, "gobos": PICTURES, "audio": SOUNDS, "music": ("music.json",), "trees": ("tree",)}
ASSET_TABLES = ("manifest.json", "layout.csv")
PROJECT_ENDINGS = {"levels": (".level.json", ".tkc", ".light.tkp", ".rhai", ".graph.json"), "scripts": (".rhai",), "graphs": (".graph.json",), "kinds": (".kind.json",), "items": (".item.json",), "meters": (".meter.json",), "languages": (".json",), "fonts": (".ttf", ".otf", ".txt")}
PROJECT_FILE = "tickora.json"
CONSOLE_MARK = b"tickora developer console"
LIGHT_BOX = "light_box"
LIGHT_ENDING = ".light.tkp"
NAMED_ASSET = re.compile(rf"(?:{'|'.join(ASSET_ENDINGS)})/.+\.[a-z0-9]+")
NOT_IN_A_FOLDER_NAME = re.compile(r'[<>:"/\\|?*\x00-\x1f\x7f-\x9f]')
ENGINE_SOURCE = "https://github.com/fcarvajalbrown/Tickora"
RULE = "\n" + "-" * 78 + "\n"


class PackageError(Exception):
    pass


def run(command, **options):
    done = subprocess.run([str(part) for part in command], stdout=subprocess.PIPE, encoding="utf-8", **options)
    if done.returncode:
        raise PackageError(f"{' '.join(map(str, command[:3]))} failed with exit code {done.returncode}")
    return done.stdout


def host_target():
    return re.search(r"^host: (\S+)$", run(["rustc", "-vV"]), re.MULTILINE)[1]


def platform(target):
    for name in ("windows", "linux"):
        if name in target:
            return name
    raise PackageError(f"only Windows and Linux are packaged, not {target}")


def slug(text):
    return re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")


def read_metadata(manifest, target, features):
    command = ["cargo", "metadata", "--format-version", "1", "--manifest-path", manifest, "--filter-platform", target]
    return json.loads(run(command + (["--features", ",".join(features)] if features else [])))


def bins(package):
    return [item["name"] for item in package["targets"] if "bin" in item["kind"]]


def keeps_the_console(folder):
    project = folder / PROJECT_FILE
    return project.is_file() and json.loads(project.read_text(encoding="utf-8")).get("console") is True


def check_console(name, data, is_kept):
    if not is_kept and CONSOLE_MARK in data:
        raise PackageError(f"{name} holds the developer console, which {PROJECT_FILE} does not ask for")


def describe(manifest, metadata):
    game = next(p for p in metadata["packages"] if Path(p["manifest_path"]).resolve() == manifest)
    options = (game["metadata"] or {}).get("tickora", {})
    if game["name"] not in bins(game):
        raise PackageError(f"{game['name']} has no program with its own name")
    server = options.get("server", f"{game['name']}-mcp")
    owner = next((p for p in metadata["packages"] if p["source"] is None and server in bins(p)), None)
    if owner is None:
        raise PackageError(f"no program named {server} for the tool server")
    folder = manifest.parent
    credits = folder / options.get("credits", "assets/CREDITS.md")
    if not credits.is_file():
        raise PackageError(f"no credits at {credits}")
    title = options.get("title", game["name"].replace("-", " ").title())
    return {
        "name": game["name"],
        "version": game["version"],
        "title": title,
        "players_folder": options.get("folder", title),
        "id": game["id"],
        "server": server,
        "server_package": owner["name"],
        "server_id": owner["id"],
        "host": options.get("host"),
        "credits": credits,
        "assets": folder / "assets" if (folder / "assets").is_dir() else None,
        "also": options.get("also", []),
        "project": project_files(folder),
        "console": keeps_the_console(folder),
        "folder": folder,
        "engine": next(p["version"] for p in metadata["packages"] if p["name"] == "tickora-core"),
    }


def hidden(name):
    return any(part.startswith(".") for part in name.split("/"))


def is_game_asset(name):
    inside, _, rest = name.partition("/")
    if hidden(name):
        return False
    if not rest:
        return name in ASSET_TABLES or bool(LICENCE_FILE.match(name))
    return name.lower().endswith(tuple(f".{ending}" for ending in ASSET_ENDINGS.get(inside, ()))) or bool(LICENCE_FILE.match(Path(name).name))


def asset_files(folder, credits=None, also=()):
    found = {p.relative_to(folder).as_posix(): p for p in sorted(folder.rglob("*")) if p.is_file() and p != credits}
    asked = {p.relative_to(folder).as_posix() for pattern in also for p in folder.glob(pattern) if p.is_file()}
    kept = {name: path for name, path in found.items() if name in asked or is_game_asset(name)}
    return kept, sorted(found.keys() - kept.keys())


def is_project_file(name):
    inside, _, rest = name.partition("/")
    return name == PROJECT_FILE or (bool(rest) and not hidden(name) and rest.endswith(PROJECT_ENDINGS.get(inside, ("/",))))


def project_files(folder):
    files = [folder / PROJECT_FILE, *(file for inside, endings in PROJECT_ENDINGS.items() for ending in endings for file in sorted((folder / inside).rglob(f"*{ending}")))]
    names = {p.relative_to(folder).as_posix(): p for p in files if p.is_file()}
    return {name: path for name, path in names.items() if is_project_file(name)}


def texts_in(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, (dict, list)):
        for inner in value.values() if isinstance(value, dict) else value:
            yield from texts_in(inner)


def names_other_files(name):
    return name.endswith(".json") and (is_project_file(name) or name.startswith("assets/music/"))


def missing_files(files):
    missing = []
    for name, data in sorted(files.items()):
        if not names_other_files(name):
            continue
        try:
            said = json.loads(data)
        except ValueError as error:
            raise PackageError(f"{name} cannot be read: {error}") from error
        named = {f"assets/{text}" for text in texts_in(said) if NAMED_ASSET.fullmatch(text)}
        if name == PROJECT_FILE and said.get("first_level"):
            named.add(said["first_level"])
        missing += [f"{wanted}, named in {name}" for wanted in sorted(named - files.keys())]
    return missing


def has_light(project):
    return any(name.endswith(LIGHT_ENDING) or (name.endswith((".level.json", ".kind.json")) and f'"{LIGHT_BOX}"'.encode() in path.read_bytes()) for name, path in project.items())


def check_light(game):
    if not has_light(game["project"]):
        return
    command = ["cargo", "run", "-q", "--release", "--locked", "--manifest-path", ENGINE / "Cargo.toml", "-p", "tickora-level", "--bin", "bake_light", "--", "--check", game["folder"]]
    done = subprocess.run([str(part) for part in command], capture_output=True, encoding="utf-8")
    if done.returncode:
        raise PackageError(done.stderr.strip() or "the baked light could not be checked")


def size_table(files, archive_size):
    groups = {}
    for name, data in files.items():
        parts = name.split("/")
        group = name if len(parts) == 1 else "/".join(parts[:2 if parts[0] == "assets" and len(parts) > 2 else 1])
        groups[group] = groups.get(group, 0) + len(data)
    whole = sum(groups.values())
    rows = [("archive", archive_size), ("unpacked", whole), *sorted(groups.items(), key=lambda row: (-row[1], row[0]))]
    return "\n".join(f"{size / 1e6:9.2f} MB  {name}" for name, size in rows)


def revision(folder):
    git = ["git", "-C", str(folder)]
    found = subprocess.run(git + ["rev-parse", "--short=12", "HEAD"], capture_output=True, encoding="utf-8")
    if found.returncode:
        return "unknown"
    changed = run(git + ["status", "--porcelain", "--untracked-files=no"]).strip()
    return found.stdout.strip() + ("-changed" if changed else "")


def cargo_home():
    return Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo")


def private_folders(game):
    folders = [(Path.home(), "/home"), (cargo_home(), "/cargo"), (ENGINE, "/engine")]
    return folders if game["folder"].is_relative_to(ENGINE) else [*folders, (game["folder"], "/game")]


def rust_flags(game, target):
    flags = [f"--remap-path-prefix={folder}={name}" for folder, name in private_folders(game)]
    if target.endswith("windows-msvc"):
        flags += ["-Ctarget-feature=+crt-static", "-Clink-arg=/Brepro"]
    elif target.endswith("windows-gnu"):
        flags.append("-Clink-arg=-Wl,--no-insert-timestamp")
    return flags


def cargo_build(arguments, game, target, build_folder, jobs):
    environment = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(rust_flags(game, target)), "TICKORA_CONSOLE": "on" if game.get("console") else "off"}
    command = ["cargo", "build", "--release", "--locked", "--target", target, "--target-dir", build_folder, "--config", "profile.release.strip=true", "--message-format", "json-render-diagnostics"]
    said = run(command + (["-j", jobs] if jobs else []) + arguments, env=environment)
    messages = [json.loads(line) for line in said.splitlines() if line.startswith("{")]
    return {m["target"]["name"]: Path(m["executable"]) for m in messages if m.get("reason") == "compiler-artifact" and m.get("executable")}


def find_leaks(data, folders):
    data = data.lower()
    spellings = {text for folder in folders for text in (str(folder), folder.as_posix())}
    return sorted(text for text in spellings if len(text) > 3 and text.lower().encode() in data)


def with_subsystem(program, subsystem):
    data = bytearray(program)
    header = struct.unpack_from("<I", data, 0x3C)[0]
    if data[:2] != b"MZ" or data[header:header + 4] != b"PE\0\0":
        raise PackageError("the built program is not a Windows program")
    struct.pack_into("<H", data, header + 24 + 68, subsystem)
    return bytes(data)


def linked_crates(metadata, roots):
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    waiting, seen = list(roots), set()
    while waiting:
        crate = waiting.pop()
        if crate in seen:
            continue
        seen.add(crate)
        waiting += [d["pkg"] for d in nodes[crate]["deps"] if any(kind["kind"] is None for kind in d["dep_kinds"])]
    others = [packages[crate] for crate in seen if packages[crate]["source"] and not packages[crate]["name"].startswith("tickora-")]
    return sorted(others, key=lambda p: (p["name"], p["version"]))


def licence_texts(crate):
    folder = Path(crate["manifest_path"]).parent
    files = sorted(p for p in folder.rglob("*") if p.is_file() and LICENCE_FILE.match(p.name) and p.suffix.lower() not in (".rs", ".html"))
    texts = [(p.relative_to(folder).as_posix(), p.read_text(encoding="utf-8", errors="replace")) for p in files]
    if any("/" not in name for name, _ in texts):
        return texts
    if "Apache-2.0" not in (crate["license"] or ""):
        raise PackageError(f"{crate['name']} {crate['version']} ships no licence text; find one before giving the game away")
    return [("Apache-2.0", APACHE.read_text(encoding="utf-8")), *texts]


def crate_notices(crates):
    numbers, texts, rows = {}, [], []
    for crate in crates:
        used = []
        for _, text in licence_texts(crate):
            text = text.replace("\r\n", "\n").strip()
            key = re.sub(r"\s+", " ", text)
            if key not in numbers:
                numbers[key] = len(texts) + 1
                texts.append(text)
            if numbers[key] not in used:
                used.append(numbers[key])
        authors = f"\n  by {', '.join(crate['authors'])}" if crate["authors"] else ""
        source = crate["repository"] or f"https://crates.io/crates/{crate['name']}"
        rows.append(f"{crate['name']} {crate['version']}: {crate['license']}{authors}\n  {source}\n  texts {', '.join(map(str, used))}")
    head = "The programs in this folder contain these Rust crates. Each one names the numbers of its licence texts, which follow the list. Where a crate offers a choice of licences, all its texts are here."
    return "\n\n".join([head, *rows]) + "\n" + "".join(f"{RULE}Text {number}\n\n{text}\n" for number, text in enumerate(texts, 1))


def toolchain_notices(target):
    documents = Path(run(["rustc", "--print", "sysroot"]).strip()) / "share/doc"
    library = documents / "rust/COPYRIGHT-library.html"
    if not library.is_file():
        raise PackageError(f"the Rust toolchain has no notices for its standard library at {library}")
    files = {"rust/COPYRIGHT-library.html": library.read_bytes()}
    files |= {f"rust/licenses/{p.name}": p.read_bytes() for p in sorted((documents / "rust/licenses").glob("*.txt"))}
    if target.endswith("windows-gnu"):
        files |= {f"gcc/{name}": (documents / name).read_bytes() for name in ("README.txt", "COPYING.RUNTIME", "COPYING3")}
    return files


def font_notices():
    files = {}
    for name, note in FONT_NOTES.items():
        text = (ENGINE / "assets/fonts" / name / "LICENSE.txt").read_text(encoding="utf-8")
        files[f"fonts/{name}.txt"] = f"{note}\n{RULE}\n{text}".encode()
    return files


def data_folder(game, system):
    name = NOT_IN_A_FOLDER_NAME.sub("", game["players_folder"]).rstrip(". ").lstrip() or game["name"]
    return f"%LOCALAPPDATA%\\{name}" if system == "windows" else f"~/.local/share/{name}"


def readme(game, system, about, help_text):
    windows = system == "windows"
    program = f"{game['name']}.exe" if windows else f"./{game['name']}"
    typed = f".\\{game['name']}" if windows else f"./{game['name']}"
    server = f".\\{game['server']}" if windows else f"./{game['server']}"
    data = data_folder(game, system)
    needs = "64-bit Windows 10 or newer and a graphics card with a DirectX 12 driver" if windows else "64-bit Linux with X11 or Wayland, a graphics card with a Vulkan driver, ALSA (the package libasound2 or alsa-lib) and libudev (the package libudev1 or systemd-libs)"
    command = {"type": "stdio", "command": f"{'C:/path/to' if windows else '/path/to'}/{game['name']}-{game['version']}/{game['server']}{'.exe' if windows else ''}", "args": ["--host", game["host"]] if game["host"] else []}
    registration = json.dumps({"mcpServers": {game["name"]: command}}, indent=2)
    terminal = f"Typed in a terminal, the answer to an option shows in a small window. To read it in the terminal, send it on: \"{typed} --help | more\"." if windows else "All options work in a terminal."
    console = "\nThis game has the developer console of its makers. The key left of 1 opens it, and \"help\" in it lists the commands.\n" if game.get("console") else ""
    beside = "\nKeep the folder \"assets\" beside the programs.\n" if game["assets"] else ""
    more = "".join(f", \"{inside}\"" for inside in ("fonts", "graphs", "items", "kinds", "languages", "meters", "scripts") if any(name.startswith(f"{inside}/") for name in game["project"] or {}))
    beside = f"\nKeep the folders \"assets\"{more} and \"levels\" and the file tickora.json beside the programs.\n" if game["project"] else beside
    return f"""{game['title']}

Version {game['version']}, made with Tickora {game['engine']}, revision {about['revision']}.

START

Unpack the whole archive, then open {program}.
It needs {needs}.
{beside}
CONTROLS AND OPTIONS

{help_text.strip()}

{terminal}
{console}
YOUR FILES

Settings, saved sessions and log.txt are in {data}
--data FOLDER puts them somewhere else. Deleting the folder forgets them.
If the game does not start, log.txt says why.

A saved session can be played again without a window, to check that it ends the same:

  {typed} --replay <name>.tkil

THE TOOL SERVER

{game['server']} lets a coding agent play the game without a window: step it, look at a picture, read what it sounds like. It is an MCP server that talks over stdin and stdout. Check it first:

  {server} doctor

This also prints its registration with the right path. In a client that reads a JSON file it is:

{registration}

The server reads and writes files only inside the folder the client starts it in.

CREDITS AND NOTICES

CREDITS.md names the makers of the sounds and pictures.
Made with Tickora, copyright Felipe Carvajal Brown: {ENGINE_SOURCE}, version {game['engine']}. The engine's licences are in "licences/tickora".
The folder "licences" has the notices of the Rust crates, the Rust standard library and the font inside the programs.
"""


def zip_bytes(files, top):
    out = io.BytesIO()
    with zipfile.ZipFile(out, "w") as archive:
        for name, (data, runnable) in sorted(files.items()):
            entry = zipfile.ZipInfo(f"{top}/{name}", ZIP_TIME)
            entry.create_system = 3
            entry.external_attr = (0o100755 if runnable else 0o100644) << 16
            archive.writestr(entry, data, zipfile.ZIP_DEFLATED, 9)
    return out.getvalue()


def tar_bytes(files, top):
    out = io.BytesIO()
    with gzip.GzipFile(filename="", fileobj=out, mode="wb", compresslevel=9, mtime=0) as packed:
        with tarfile.open(fileobj=packed, mode="w", format=tarfile.PAX_FORMAT) as archive:
            for name, (data, runnable) in sorted(files.items()):
                entry = tarfile.TarInfo(f"{top}/{name}")
                entry.size, entry.mode = len(data), 0o755 if runnable else 0o644
                archive.addfile(entry, io.BytesIO(data))
    return out.getvalue()


def built_programs(game, target, features, build_folder, jobs, manifest):
    system = platform(target)
    choose = ["--manifest-path", manifest, "-p", game["name"], "-p", game["server_package"], "--bin", game["name"], "--bin", game["server"]]
    choose += ["--features", ",".join(f"{game['name']}/{feature}" for feature in features)] if features else []
    made = cargo_build(choose, game, target, build_folder, jobs)
    ending = ".exe" if system == "windows" else ""
    programs = {name + ending: made[name].read_bytes() for name in (game["name"], game["server"])}
    if system == "windows":
        programs[f"{game['name']}.exe"] = with_subsystem(programs[f"{game['name']}.exe"], WINDOWS_PROGRAM)
    for name, data in programs.items():
        check_console(name, data, game.get("console"))
        leaks = find_leaks(data, [folder for folder, _ in private_folders(game)])
        if leaks:
            raise PackageError(f"{name} holds folder names of this computer: {', '.join(leaks)}")
    return programs, run([made[game["name"]], "--help"], env={**os.environ, "CARGO_MANIFEST_DIR": str(game["folder"])})


def package(manifest, out=None, jobs=None):
    manifest = manifest.resolve()
    if manifest.is_dir():
        manifest /= "Cargo.toml"
    if not manifest.is_file():
        raise PackageError(f"no game at {manifest}")
    target = host_target()
    system = platform(target)
    known = tomllib.loads(manifest.read_text(encoding="utf-8")).get("features", {})
    features = [name for name in ("alsa", "controllers") if system == "linux" and name in known]
    metadata = read_metadata(manifest, target, features)
    game = describe(manifest, metadata)
    work = Path(metadata["target_directory"]) / "package"
    kept, left_out = asset_files(game["assets"], game["credits"], game["also"]) if game["assets"] else ({}, [])
    content = {f"assets/{name}": path.read_bytes() for name, path in kept.items()} | {name: path.read_bytes() for name, path in game["project"].items()}
    missing = missing_files(content)
    if missing:
        raise PackageError("the game names files it does not have:\n" + "\n".join(missing))
    check_light(game)
    programs, help_text = built_programs(game, target, features, work / "build", jobs, manifest)
    about = {"game": game["name"], "title": game["title"], "version": game["version"], "engine": game["engine"], "revision": revision(game["folder"]), "target": target}
    about |= {"host": game["host"]} if game["host"] else {}
    also = [f"assets/{name}" for name in kept if not is_game_asset(name)]
    about |= {"also": also} if also else {}
    texts = {
        "README.txt": readme(game, system, about, help_text).encode(),
        "CREDITS.md": game["credits"].read_bytes(),
        "package.json": (json.dumps(about, indent=1, ensure_ascii=False) + "\n").encode(),
        "licences/tickora/LICENSING.md": (ENGINE / "LICENSING.md").read_bytes(),
        "licences/tickora/LICENSE": (ENGINE / "LICENSE").read_bytes(),
        "licences/tickora/LICENSE-SMALL-STUDIO.md": (ENGINE / "LICENSE-SMALL-STUDIO.md").read_bytes(),
        "licences/crates.txt": crate_notices(linked_crates(metadata, [game["id"], game["server_id"]])).encode(),
    }
    texts |= {f"licences/{name}": data for name, data in (toolchain_notices(target) | font_notices()).items()}
    files = {name: (data, False) for name, data in (texts | content).items()} | {name: (data, True) for name, data in programs.items()}
    top = f"{game['name']}-{game['version']}"
    name = f"{top}-{system}-{target.split('-')[0]}"
    archive, data = (f"{name}.zip", zip_bytes(files, top)) if system == "windows" else (f"{name}.tar.gz", tar_bytes(files, top))
    out = out or work
    out.mkdir(parents=True, exist_ok=True)
    (out / archive).write_bytes(data)
    return out / archive, files, hashlib.sha256(data).hexdigest(), left_out


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Package a game made with Tickora for the system this runs on: one archive with the game, its tool server, a readme, credits and third-party notices.")
    parser.add_argument("game", type=Path, help="folder of the game, the one with its Cargo.toml")
    parser.add_argument("--out", type=Path, help="folder for the archive (default: package, inside the game's target folder)")
    parser.add_argument("--jobs", "-j", type=int, help="how many processes cargo may use")
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv)
    try:
        archive, files, digest, left_out = package(args.game, args.out, args.jobs)
    except (PackageError, OSError) as error:
        print(error, file=sys.stderr)
        return 1
    print(f"{archive}\n{len(files)} files\nsha256 {digest}\n{size_table({name: data for name, (data, _) in files.items()}, archive.stat().st_size)}")
    if left_out:
        print("left out of assets, because the engine does not read them:\n" + "\n".join(f"  {name}" for name in left_out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
