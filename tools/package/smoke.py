import argparse
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

WINDOWS = sys.platform == "win32"
SYSTEM = "windows" if WINDOWS else "linux"
KEPT = ("SystemRoot", "ComSpec", "TEMP", "TMP", "TICKORA_ADAPTER", "VK_DRIVER_FILES", "VK_ICD_FILENAMES", "LD_LIBRARY_PATH", "XDG_RUNTIME_DIR")
STEPS = 120
KIT = "assets/gen/"
WINDOWS_PROGRAM = 2
TOP_FILES = {"README.txt", "CREDITS.md", "package.json", "tickora.json"}
FOLDER_ENDINGS = {
    "assets": (".glb", ".gltf", ".bin", ".png", ".jpg", ".jpeg", ".wav", ".ogg", ".oga", ".mp3", ".flac", ".json", "layout.csv", "license", "license.txt", "license.md"),
    "levels": (".level.json", ".tkc", ".rhai", ".graph.json"),
    "scripts": (".rhai",),
    "graphs": (".graph.json",),
    "kinds": (".kind.json",),
    "items": (".item.json",),
    "meters": (".meter.json",),
    "languages": (".json",),
    "licences": ("",),
}
NOT_ON_A_NEW_WINDOWS = (b"vcruntime140", b"msvcp140", b"libgcc_s", b"libstdc++", b"libwinpthread")


class SmokeError(Exception):
    pass


def check(right, message):
    if not right:
        raise SmokeError(message)


def unpack(archive, folder):
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as packed:
            packed.extractall(folder)
    else:
        with tarfile.open(archive) as packed:
            packed.extractall(folder, filter="data")
    found = list(folder.iterdir())
    check(len(found) == 1, f"the archive holds {len(found)} folders at the top, not one")
    return found[0]


def player_environment(home):
    kept = {name: os.environ[name] for name in KEPT if name in os.environ}
    if WINDOWS:
        return kept | {"PATH": str(Path(os.environ["SystemRoot"]) / "System32"), "LOCALAPPDATA": str(home), "USERPROFILE": str(home)}
    return kept | {"PATH": "/usr/bin:/bin", "HOME": str(home)}


def subsystem(program):
    data = program.read_bytes()
    return struct.unpack_from("<H", data, struct.unpack_from("<I", data, 0x3C)[0] + 24 + 68)[0]


def extra_libraries(data):
    data = data.lower()
    return [name.decode() for name in NOT_ON_A_NEW_WINDOWS if re.search(re.escape(name) + rb"[\w.-]*\.dll", data)]


def snapshot(folder):
    return {p.relative_to(folder).as_posix(): p.stat().st_size for p in folder.rglob("*") if p.is_file()}


def stray_files(names, programs, also=()):
    strays = []
    for name in names:
        inside, _, rest = name.partition("/")
        known = name.lower().endswith(FOLDER_ENDINGS.get(inside, ())) if rest else name in TOP_FILES or name in programs
        hidden = any(part.startswith(".") for part in name.split("/"))
        if name not in also and (hidden or not known):
            strays.append(name)
    return sorted(strays)


def scenario_calls(scenario, log):
    restart = {name: scenario[name] for name in ("seed", "start") if name in scenario}
    calls, tick, waiting = [("tickora_reset", restart)], 0, None
    for batch in [*scenario.get("inputs", []), {"at": scenario["run_to"], "inputs": None}]:
        if batch["at"] > tick:
            calls.append(("tickora_step", {"ticks": batch["at"] - tick, **({"inputs": waiting} if waiting else {})}))
        tick, waiting = batch["at"], batch["inputs"]
    return [*calls, ("tickora_save_log", {"path": log})]


def check_the_kit(promised, names, said):
    if not promised:
        return "no kit"
    there = sum(name.startswith(KIT) for name in names)
    check(there == promised, f"the kit has {there} of its {promised} files")
    counted = re.search(r"^kit: (\d+) of (\d+) pieces$", said, re.MULTILINE)
    check(counted, "the game did not find its kit")
    check(counted[1] == counted[2], f"the game found {counted[1]} of the {counted[2]} pieces of its kit")
    return f"kit {counted[1]} pieces"


def makers_tools(start):
    tools = [name for name in ("cargo", "rustc") if shutil.which(name)]
    return tools + [str(folder) for folder in (start, *start.parents) if (folder / "Cargo.toml").is_file()]


class Smoke:
    def __init__(self, archive, folder):
        self.home = folder / "home"
        self.elsewhere = folder / "elsewhere"
        for made in (self.home, self.elsewhere):
            made.mkdir()
        unpacked = folder / "a player's folder ñ"
        unpacked.mkdir()
        self.game = unpack(archive, unpacked)
        self.about = json.loads((self.game / "package.json").read_text(encoding="utf-8"))
        self.environment = player_environment(self.home)
        ending = ".exe" if WINDOWS else ""
        self.server = next(p for p in self.game.iterdir() if p.name.endswith(f"-mcp{ending}"))
        self.program = self.game / f"{self.about['game']}{ending}"

    def run(self, program, *arguments, wanted=0, said=None):
        done = subprocess.run([str(program), *map(str, arguments)], cwd=self.elsewhere, env=self.environment, input=said, capture_output=True, encoding="utf-8", timeout=600)
        check(done.returncode == wanted, f"{program.name} {' '.join(map(str, arguments))} ended with {done.returncode}, not {wanted}\n{done.stdout}\n{done.stderr}")
        return done

    def files(self):
        for name in ("README.txt", "CREDITS.md", "licences/crates.txt", "licences/tickora/LICENSE", "licences/tickora/LICENSE-SMALL-STUDIO.md", "licences/rust/COPYRIGHT-library.html", "licences/fonts/special-elite.txt"):
            check((self.game / name).is_file(), f"{name} is missing")
        found = snapshot(self.game)
        programs = (self.program, self.server)
        strays = stray_files(found, {p.name for p in programs}, self.about.get("also", []))
        check(not strays, "\n".join(["these do not belong in a finished game:", *strays]))
        if WINDOWS:
            check(subsystem(self.program) == WINDOWS_PROGRAM, "the game would open a console window")
            for program in programs:
                needed = extra_libraries(program.read_bytes())
                check(not needed, f"{program.name} needs {', '.join(needed)}, which a new Windows does not have")
        else:
            linked = self.run(Path("/usr/bin/ldd"), self.program).stdout
            check("not found" not in linked, linked)
            check("libasound" in linked, "the Linux game was built without sound")
        return f"{len(found)} files, and nothing that does not belong"

    def help(self):
        check("--replay" in self.run(self.program, "--help").stdout, "--help printed nothing")
        wrong = self.run(self.program, "--nonsense", wanted=2).stderr
        check("--nonsense" in wrong, "the game did not say what was wrong")
        return "printed"

    def doctor(self):
        report = json.loads(self.run(self.server, "doctor", "--json").stdout)
        check(report["package"]["passed"], str(report["package"]))
        command = Path(report["register"]["command"])
        check(command.is_file() and command.samefile(self.server), f"doctor registers {command}")
        return report["adapter"]["name"]

    def measure(self, seconds):
        done = self.run(self.program, "--headless", "--mute", "--measure", seconds, "--windowed-size", "640x360")
        median = re.search(r"^median_ms: (\S+)$", done.stdout, re.MULTILINE)
        check(median, done.stdout)
        kit = check_the_kit(self.about.get("kit"), snapshot(self.game), done.stderr)
        return f"median {median[1]} ms at 640x360, {kit}"

    def call(self, calls, host=None):
        hello = {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "1"}}
        messages = [{"id": 0, "method": "initialize", "params": hello}, {"method": "notifications/initialized"}]
        messages += [{"id": number, "method": "tools/call", "params": {"name": name, "arguments": arguments}} for number, (name, arguments) in enumerate(calls, 1)]
        said = "".join(json.dumps({"jsonrpc": "2.0", **message}) + "\n" for message in messages)
        host = host or self.about.get("host")
        answers = [json.loads(line) for line in self.run(self.server, *(("--host", host) if host else ()), said=said).stdout.splitlines()]
        check(len(answers) == len(calls) + 1, f"{len(answers)} answers to {len(calls) + 1} calls")
        for answer in answers:
            check("error" not in answer and not answer["result"].get("isError"), json.dumps(answer))

    def replay(self):
        session = self.elsewhere / "smoke.tkil"
        self.call([("tickora_step", {"ticks": STEPS}), ("tickora_save_log", {"path": session.name})])
        said = self.run(self.program, "--replay", session.name).stdout.splitlines()
        check(said[0].endswith(f"ticks: {STEPS}") and said[-1] == "match", "\n".join(said))
        self.moved_in(session)
        self.run(self.program, "--replay", "none.tkil", wanted=2)
        return f"{STEPS} ticks match, by path and from the player's folder"

    def moved_in(self, session):
        root = self.home if WINDOWS else self.home / ".local/share"
        engine = root / ("Tickora" if WINDOWS else "tickora")
        old = engine / self.about["game"]
        (old / "sessions").mkdir(parents=True)
        (old / "settings.txt").write_text("volume=3\n", encoding="utf-8")
        for file in (session, session.with_suffix(".txt")):
            file.rename(old / "sessions" / file.name)
        others = {folder.name for folder in root.iterdir()}
        before = snapshot(old)
        self.run(self.program, "--replay", session.name)
        made = [folder for folder in root.iterdir() if folder.name not in others]
        check(len(made) == 1, f"the player's folder is not one but {[folder.name for folder in made]}")
        check(snapshot(made[0]) == before == snapshot(old), "what the player had is not in both folders")
        told = (self.game / "README.txt").read_text(encoding="utf-8")
        shown = f"%LOCALAPPDATA%\\{made[0].name}" if WINDOWS else f"~/.local/share/{made[0].name}"
        check(f"are in {shown}\n" in told, f"README.txt does not name {shown}")

    def record(self, scenarios, folder):
        kept = folder / self.about["game"]
        kept.mkdir(parents=True, exist_ok=True)
        for file in scenarios:
            scenario = json.loads(file.read_text(encoding="utf-8"))
            log = self.elsewhere / f"{SYSTEM}-{file.stem}.tkil"
            self.call(scenario_calls(scenario, log.name), scenario.get("host"))
            for made in (log, log.with_suffix(".txt")):
                (kept / made.name).write_bytes(made.read_bytes())
        return f"{len(scenarios)} scenarios"

    def compare(self, folder):
        found = sorted(folder.glob(f"**/{self.about['game']}/*.tkil"))
        check(found, f"no recording of {self.about['game']} in {folder}")
        told = [f"{len(found)} recordings"]
        for file in found:
            said = self.run(self.program, "--replay", file.resolve()).stdout.splitlines()
            check(said[-1] == "match" and not any("has changed" in line for line in said), "\n".join([file.name, *said]))
            state = next(line.split()[-1] for line in said if line.startswith("state_hash:"))
            told.append(f"  {file.stem}: {said[0].split()[-1]} ticks, state {state}, match")
        return "\n".join(told)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Unpack a packaged game into a temporary folder and run its programs from another one, with no window and no sound.")
    parser.add_argument("archive", type=Path)
    parser.add_argument("--seconds", type=float, default=2.0, help="how long to measure")
    parser.add_argument("--record", type=Path, nargs="+", default=[], metavar="SCENARIO", help="only play these scenario files with the packaged tool server and keep the sessions in the folder of --recordings")
    parser.add_argument("--recordings", type=Path, help="folder with sessions that the packaged game must replay to the same hashes")
    parser.add_argument("--clean", action="store_true", help="refuse a computer with Rust, or a folder inside a Rust project")
    args = parser.parse_args(argv)
    if args.record and not args.recordings:
        parser.error("--record needs --recordings, the folder to keep the sessions in")
    with tempfile.TemporaryDirectory(prefix="tickora-smoke-") as folder:
        try:
            tools = makers_tools(Path.cwd()) if args.clean else []
            check(not tools, f"this is not a player's computer: {', '.join(tools)}")
            smoke = Smoke(args.archive, Path(folder))
            before = snapshot(smoke.game)
            steps = {"files": smoke.files, "help": smoke.help, "doctor": smoke.doctor, "measure": lambda: smoke.measure(args.seconds), "replay": smoke.replay}
            if args.record:
                steps = {"recorded": lambda: smoke.record(args.record, args.recordings)}
            elif args.recordings:
                steps["recordings"] = lambda: smoke.compare(args.recordings)
            for name, step in steps.items():
                print(f"{name}: {step()}", flush=True)
            check(snapshot(smoke.game) == before, "the programs changed the folder they were unpacked in")
        except SmokeError as error:
            print(f"FAILED\n{error}", file=sys.stderr)
            return 1
    print("passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
