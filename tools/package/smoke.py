import argparse
import json
import os
import re
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

WINDOWS = sys.platform == "win32"
KEPT = ("SystemRoot", "ComSpec", "TEMP", "TMP", "TICKORA_ADAPTER", "VK_DRIVER_FILES", "VK_ICD_FILENAMES", "LD_LIBRARY_PATH", "XDG_RUNTIME_DIR")
STEPS = 120
WINDOWS_PROGRAM = 2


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


def snapshot(folder):
    return {p.relative_to(folder).as_posix(): p.stat().st_size for p in folder.rglob("*") if p.is_file()}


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
        self.programs = [self.game / f"{self.about['game']}{end}" for end in ((".exe", ".com") if WINDOWS else ("",))]

    def run(self, program, *arguments, wanted=0, said=None):
        done = subprocess.run([str(program), *map(str, arguments)], cwd=self.elsewhere, env=self.environment, input=said, capture_output=True, encoding="utf-8", timeout=600)
        check(done.returncode == wanted, f"{program.name} {' '.join(map(str, arguments))} ended with {done.returncode}, not {wanted}\n{done.stdout}\n{done.stderr}")
        return done

    def files(self):
        for name in ("README.txt", "CREDITS.md", "licences/crates.txt", "licences/tickora/LICENSE", "licences/tickora/LICENSE-SMALL-STUDIO.md", "licences/rust/COPYRIGHT-library.html", "licences/fonts/special-elite.txt"):
            check((self.game / name).is_file(), f"{name} is missing")
        if WINDOWS:
            check(subsystem(self.programs[0]) == WINDOWS_PROGRAM, "the game would open a console window")
        else:
            linked = self.run(Path("/usr/bin/ldd"), self.programs[0]).stdout
            check("not found" not in linked, linked)
            check("libasound" in linked, "the Linux game was built without sound")
        return f"{len(snapshot(self.game))} files"

    def help(self):
        for program in self.programs:
            check("--replay" in self.run(program, "--help").stdout, f"{program.name} --help printed nothing")
            wrong = self.run(program, "--nonsense", wanted=2).stderr
            check("--nonsense" in wrong, f"{program.name} did not say what was wrong")
        return "printed"

    def doctor(self):
        report = json.loads(self.run(self.server, "doctor", "--json").stdout)
        check(report["package"]["passed"], str(report["package"]))
        command = Path(report["register"]["command"])
        check(command.is_file() and command.samefile(self.server), f"doctor registers {command}")
        return report["adapter"]["name"]

    def measure(self, seconds):
        said = self.run(self.programs[-1], "--headless", "--mute", "--measure", seconds, "--windowed-size", "640x360").stdout
        median = re.search(r"^median_ms: (\S+)$", said, re.MULTILINE)
        check(median, said)
        return f"median {median[1]} ms at 640x360"

    def session(self):
        calls = [("tickora_step", {"ticks": STEPS}), ("tickora_save_log", {"path": "smoke.tkil"})]
        hello = {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "smoke", "version": "1"}}
        messages = [{"id": 0, "method": "initialize", "params": hello}, {"method": "notifications/initialized"}]
        messages += [{"id": number, "method": "tools/call", "params": {"name": name, "arguments": arguments}} for number, (name, arguments) in enumerate(calls, 1)]
        said = "".join(json.dumps({"jsonrpc": "2.0", **message}) + "\n" for message in messages)
        host = ("--host", self.about["host"]) if "host" in self.about else ()
        answers = [json.loads(line) for line in self.run(self.server, *host, said=said).stdout.splitlines()]
        for answer in answers:
            check("error" not in answer and not answer["result"].get("isError"), json.dumps(answer))
        return self.elsewhere / "smoke.tkil"

    def replay(self):
        session = self.session()
        for program in self.programs:
            said = self.run(program, "--replay", session.name).stdout.splitlines()
            check(said[0].endswith(f"ticks: {STEPS}") and said[-1] == "match", "\n".join(said))
        root = self.home if WINDOWS else self.home / ".local/share"
        kept = root / ("Tickora" if WINDOWS else "tickora") / self.about["game"] / "sessions"
        kept.mkdir(parents=True)
        for file in (session, session.with_suffix(".txt")):
            file.rename(kept / file.name)
        self.run(self.programs[-1], "--replay", session.name)
        self.run(self.programs[-1], "--replay", "none.tkil", wanted=2)
        return f"{STEPS} ticks match, by path and from the player's folder"


def main(argv=None):
    parser = argparse.ArgumentParser(description="Unpack a packaged game into a temporary folder and run its programs from another one, with no window and no sound.")
    parser.add_argument("archive", type=Path)
    parser.add_argument("--seconds", type=float, default=2.0, help="how long to measure")
    args = parser.parse_args(argv)
    with tempfile.TemporaryDirectory(prefix="tickora-smoke-") as folder:
        smoke = Smoke(args.archive, Path(folder))
        before = snapshot(smoke.game)
        steps = {"files": smoke.files, "help": smoke.help, "doctor": smoke.doctor, "measure": lambda: smoke.measure(args.seconds), "replay": smoke.replay}
        try:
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
