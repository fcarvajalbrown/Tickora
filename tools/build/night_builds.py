import argparse
import ctypes
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from build_times import clock

PLAN = HERE / "night_builds.json"
GB = 2**30
WATCH_SECONDS = 2
WAIT_SECONDS = 10
ERRORS_KEPT = 8
ERROR = re.compile(r"^(error(\[E\d+\])?:|Diff in |test .* \.\.\. FAILED|FAIL: |ERROR: |[A-Za-z.]*Error: )|panicked at|didn't exit successfully")
COUNTS = re.compile(r"^test result: .*?(\d+) passed; (\d+) failed; (\d+) ignored", re.MULTILINE)
PYTHON_COUNT = re.compile(r"^Ran (\d+) tests?", re.MULTILINE)
PLAIN = re.compile(r"[\w./:=-]+")

SUSPENDED = 0x4
BELOW_NORMAL = 0x4000
NO_WINDOW = 0x08000000
JOB_AFFINITY, JOB_PRIORITY, JOB_MEMORY, JOB_ENDS_WITH_US = 0x10, 0x20, 0x200, 0x2000
ACCOUNTING, EXTENDED_LIMITS = 1, 9
FULL_SCREEN = (2, 3, 4)
STAY_AWAKE, AS_BEFORE = 0x80000001, 0x80000000


class Fields(ctypes.Structure):
    def __init__(self, **values):
        super().__init__(**values)
        if hasattr(self, "size"):
            self.size = ctypes.sizeof(self)


class LastInput(Fields):
    _fields_ = [("size", ctypes.c_uint32), ("tick", ctypes.c_uint32)]


class Memory(Fields):
    _fields_ = [("size", ctypes.c_uint32), ("load", ctypes.c_uint32)] + [
        (name, ctypes.c_uint64) for name in ("ram", "free_ram", "commit", "free_commit", "space", "free_space", "extended")
    ]


class Program(Fields):
    _fields_ = [
        ("size", ctypes.c_uint32),
        ("usage", ctypes.c_uint32),
        ("id", ctypes.c_uint32),
        ("heap", ctypes.c_size_t),
        ("module", ctypes.c_uint32),
        ("threads", ctypes.c_uint32),
        ("parent", ctypes.c_uint32),
        ("priority", ctypes.c_int32),
        ("flags", ctypes.c_uint32),
        ("name", ctypes.c_wchar * 260),
    ]


class Accounting(Fields):
    _fields_ = [(name, ctypes.c_int64) for name in ("user", "kernel", "period_user", "period_kernel")] + [
        (name, ctypes.c_uint32) for name in ("faults", "processes", "active", "ended")
    ]


class Limits(Fields):
    _fields_ = [
        ("process_time", ctypes.c_int64),
        ("job_time", ctypes.c_int64),
        ("flags", ctypes.c_uint32),
        ("least_set", ctypes.c_size_t),
        ("largest_set", ctypes.c_size_t),
        ("processes", ctypes.c_uint32),
        ("affinity", ctypes.c_size_t),
        ("priority", ctypes.c_uint32),
        ("scheduling", ctypes.c_uint32),
        ("transfers", ctypes.c_uint64 * 6),
        ("process_memory", ctypes.c_size_t),
        ("job_memory", ctypes.c_size_t),
        ("peak_process_memory", ctypes.c_size_t),
        ("peak_job_memory", ctypes.c_size_t),
    ]


def windows():
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    for name in ("CreateJobObjectW", "CreateToolhelp32Snapshot", "OpenProcess"):
        getattr(kernel, name).restype = ctypes.c_void_p
    return kernel


def checked(answer):
    if not answer:
        raise ctypes.WinError(ctypes.get_last_error())
    return answer


class Job:
    def __init__(self, free_threads, memory_gb):
        self.kernel = windows()
        self.handle = ctypes.c_void_p(checked(self.kernel.CreateJobObjectW(None, None)))
        threads = max(1, os.cpu_count() - free_threads)
        limits = Limits(
            flags=JOB_AFFINITY | JOB_PRIORITY | JOB_MEMORY | JOB_ENDS_WITH_US,
            affinity=(1 << threads) - 1,
            priority=BELOW_NORMAL,
            job_memory=int(memory_gb * GB),
        )
        checked(self.kernel.SetInformationJobObject(self.handle, EXTENDED_LIMITS, ctypes.byref(limits), ctypes.sizeof(limits)))

    def take(self, process):
        handle = ctypes.c_void_p(int(process._handle))
        checked(self.kernel.AssignProcessToJobObject(self.handle, handle))
        if status := ctypes.WinDLL("ntdll").NtResumeProcess(handle):
            raise OSError(f"the program could not be let go: {status & 0xFFFFFFFF:#x}")

    def told(self, kind, answer):
        checked(self.kernel.QueryInformationJobObject(self.handle, kind, ctypes.byref(answer), ctypes.sizeof(answer), None))
        return answer

    def used(self):
        times = self.told(ACCOUNTING, Accounting())
        return (times.user + times.kernel) / 10_000_000, self.told(EXTENDED_LIMITS, Limits()).peak_job_memory / GB

    def end(self):
        checked(self.kernel.TerminateJobObject(self.handle, 1))

    def close(self):
        self.kernel.CloseHandle(self.handle)


class Running:
    def __init__(self, command, folder, environment, log, free_threads, memory_gb):
        self.job = Job(free_threads, memory_gb)
        self.out = log.open("xb")
        try:
            program = shutil.which(command[0], path=environment["PATH"]) or command[0]
            self.process = subprocess.Popen(
                [program, *command[1:]],
                cwd=folder,
                env=environment,
                stdin=subprocess.DEVNULL,
                stdout=self.out,
                stderr=subprocess.STDOUT,
                creationflags=SUSPENDED | BELOW_NORMAL | NO_WINDOW,
            )
            try:
                self.job.take(self.process)
            except OSError:
                self.process.kill()
                raise
        except OSError:
            self.out.close()
            self.job.close()
            raise

    def code(self):
        return self.process.poll()

    def end(self):
        self.job.end()
        self.process.wait(timeout=30)

    def close(self):
        try:
            return self.job.used()
        finally:
            self.job.close()
            self.out.close()


def seconds_since(tick, now):
    passed = (now - tick) & 0xFFFFFFFF
    return passed / 1000 if passed < 2**31 else 0


class Computer:
    def now(self):
        return time.monotonic()

    def sleep(self, seconds):
        time.sleep(seconds)

    def idle_seconds(self):
        last = LastInput()
        if not ctypes.WinDLL("user32").GetLastInputInfo(ctypes.byref(last)):
            return 0
        return seconds_since(last.tick, ctypes.WinDLL("kernel32").GetTickCount())

    def full_screen(self):
        state = ctypes.c_int()
        return ctypes.WinDLL("shell32").SHQueryUserNotificationState(ctypes.byref(state)) == 0 and state.value in FULL_SCREEN

    def programs(self):
        kernel = windows()
        snapshot = kernel.CreateToolhelp32Snapshot(2, 0)
        if snapshot in (None, ctypes.c_void_p(-1).value):
            raise ctypes.WinError(ctypes.get_last_error())
        snapshot, found, program = ctypes.c_void_p(snapshot), [], Program()
        try:
            more = checked(kernel.Process32FirstW(snapshot, ctypes.byref(program)))
            while more:
                found.append((program.name, self.path_of(kernel, program.id)))
                more = kernel.Process32NextW(snapshot, ctypes.byref(program))
        finally:
            kernel.CloseHandle(snapshot)
        return found

    def path_of(self, kernel, number):
        handle = kernel.OpenProcess(0x1000, False, number)
        if not handle:
            return ""
        text, length = ctypes.create_unicode_buffer(32768), ctypes.c_uint32(32768)
        try:
            return text.value if kernel.QueryFullProcessImageNameW(ctypes.c_void_p(handle), 0, text, ctypes.byref(length)) else ""
        finally:
            kernel.CloseHandle(ctypes.c_void_p(handle))

    def free_disk(self, folder):
        while not folder.exists():
            folder = folder.parent
        return shutil.disk_usage(folder).free / GB

    def free_memory(self):
        memory = Memory()
        checked(windows().GlobalMemoryStatusEx(ctypes.byref(memory)))
        return min(memory.free_ram, memory.free_commit) / GB

    def git(self, folder, *arguments):
        done = subprocess.run(["git", "--no-optional-locks", "-C", str(folder), *arguments], capture_output=True, text=True, encoding="utf-8", errors="replace")
        return done.stdout.strip() if done.returncode == 0 else None

    def start(self, *what):
        return Running(*what)

    def stay_awake(self, on):
        ctypes.WinDLL("kernel32").SetThreadExecutionState(ctypes.c_uint32(STAY_AWAKE if on else AS_BEFORE))


def read_plan(path, main, threads):
    plan = json.loads(path.read_text(encoding="utf-8"))
    words = {"main": main.as_posix(), "jobs": str(max(1, threads - plan["free_threads"]))}
    words["python"] = plan["python"].format(**words)
    plan["path"] = plan["path"].format(**words)
    plan["environment"] = {name: value.format(**words) for name, value in plan["environment"].items()}
    for tree in plan["trees"].values():
        tree["folder"], tree["target"] = main / tree["folder"], main / tree["target"]
    known = set()
    for step in plan["steps"]:
        step["command"] = [word.format(**words) for word in step["command"].split()]
        step["tree"] = plan["trees"][step["tree"]]
        if step["name"] in known:
            raise ValueError(f"two steps are called {step['name']}")
        if late := set(step["needs"]) - known:
            raise ValueError(f"{step['name']} waits for {', '.join(sorted(late))}, which does not come before it")
        known.add(step["name"])
    return plan


def first_errors(text):
    kept, previous = [], False
    for line in text.splitlines():
        previous = bool(ERROR.search(line)) or (previous and line.lstrip().startswith("-->"))
        if previous:
            kept.append(line.strip()[:300])
        if len(kept) == ERRORS_KEPT:
            return kept
    return kept or [line.strip()[:300] for line in text.splitlines() if line.strip()][-ERRORS_KEPT:]


def counted(text):
    rust = [sum(map(int, column)) for column in zip(*COUNTS.findall(text))]
    if rust:
        return "{} passed, {} failed, {} ignored".format(*rust)
    python = PYTHON_COUNT.findall(text)
    return f"{python[-1]} tests run" if python else ""


def ran_no_test(command, text):
    asked = "unittest" in command or ("test" in command and "--no-run" not in command)
    run = sum(int(passed) + int(failed) for passed, failed, _ in COUNTS.findall(text)) + sum(map(int, PYTHON_COUNT.findall(text)))
    return asked and not run


class Night:
    def __init__(self, plan, computer, folder, say=print):
        self.plan, self.computer, self.folder, self.say = plan, computer, folder, say
        self.steps = {step["name"]: step for step in plan["steps"]}
        self.file = folder / "results.jsonl"
        self.records = self.read()

    def read(self):
        found = []
        if self.file.exists():
            for line in self.file.read_text(encoding="utf-8", errors="replace").splitlines():
                try:
                    found.append(json.loads(line))
                except ValueError:
                    continue
        return found

    def write(self, record):
        self.records.append(record)
        with self.file.open("a", encoding="utf-8", newline="\n") as out:
            out.write("\n" + json.dumps(record) + "\n")
            out.flush()
            os.fsync(out.fileno())

    def latest(self, step):
        key = [step["name"], step["tree"]["head"], step["command"]]
        same = [r for r in self.records if [r["step"], r["head"], r["command"]] == key and r["state"] in ("passed", "failed")]
        return same[-1] if same else None

    def settled(self, step, again, forced):
        earlier = self.latest(step)
        return earlier if earlier and not forced and (earlier["state"] == "passed" or not again) else None

    def passed(self, step):
        record = self.latest(step)
        return bool(record) and record["state"] == "passed"

    def game(self):
        try:
            programs = self.computer.programs()
        except OSError:
            return "the list of programs cannot be read"
        for name, path in programs:
            place = path.replace("\\", "/").lower()
            if name.lower() in map(str.lower, self.plan["games"]) or any(part in place for part in self.plan["game_folders"]):
                return f"{name} runs"
        return None

    def obstacle(self):
        if game := self.game():
            return game
        if self.computer.idle_seconds() < self.plan["idle_minutes"] * 60:
            return f"mouse or keyboard was used in the last {self.plan['idle_minutes']} minutes"
        return None

    def other_build(self):
        try:
            names = {name.lower() for name, _ in self.computer.programs()}
        except OSError:
            return "the list of programs cannot be read"
        return next((f"another build runs ({name})" for name in self.plan["builders"] if name in names), None)

    def busy(self):
        if why := self.obstacle():
            return why
        return "a program fills the screen" if self.computer.full_screen() else self.other_build()

    def wait(self):
        shown = None
        while why := self.busy():
            if why != shown:
                self.say(f"{stamp()} waiting: {why}")
                shown = why
            self.computer.sleep(WAIT_SECONDS)

    def tree_problem(self, tree):
        git, folder = self.computer.git, tree["folder"]
        branch = git(folder, "branch", "--show-current")
        if branch != tree["branch"]:
            return f"{folder.name} is on {branch or 'no branch'}, expected {tree['branch']}"
        if git(folder, "rev-parse", "--verify", tree["head"] + "^{commit}") is None:
            return f"{folder.name} does not know the commit {tree['head'][:9]}"
        ignored = [f":(exclude){path}" for path in self.plan["ignored_changes"]]
        changed = git(folder, "diff", "--name-only", tree["head"], "--", ".", *ignored)
        added = git(folder, "ls-files", "--others", "--exclude-standard", "--", "*.rs", "*Cargo.toml")
        if changed is None or added is None:
            return f"git cannot compare {folder.name} with {tree['head'][:9]}"
        if files := (changed + "\n" + added).split():
            return f"{folder.name} differs from {tree['head'][:9]} in {files[0]}" + (f" and {len(files) - 1} more" if files[1:] else "")
        return None

    def short_of(self, step):
        disk, memory = self.computer.free_disk(step["tree"]["target"]), self.computer.free_memory()
        if disk < step["disk_gb"]:
            return f"needs {step['disk_gb']} GB of free disk, there are {disk:.1f}"
        if memory < step["memory_gb"]:
            return f"needs {step['memory_gb']} GB of free memory, there are {memory:.1f}"
        return None

    def low(self, step):
        if self.computer.free_disk(step["tree"]["target"]) < self.plan["floor_disk_gb"]:
            return f"stopped: less than {self.plan['floor_disk_gb']} GB of disk left"
        if self.computer.free_memory() < self.plan["floor_memory_gb"]:
            return f"stopped: less than {self.plan['floor_memory_gb']} GB of memory left"
        return None

    def environment(self, step):
        own = {**os.environ, **self.plan["environment"], "CARGO_TARGET_DIR": step["tree"]["target"].as_posix()}
        own["PATH"] = str(Path(self.plan["path"])) + os.pathsep + own.get("PATH", "")
        return own

    def new_log(self, step):
        folder, number = self.folder / "logs", 1
        folder.mkdir(parents=True, exist_ok=True)
        while (path := folder / f"{step['name']}-{number}.log").exists():
            number += 1
        return path

    def watch(self, step, running, start):
        while (code := running.code()) is None:
            why, state = self.obstacle(), "stopped"
            if not why and (why := self.low(step)):
                state = "not run"
            if not why and self.computer.now() - start > step["limit_minutes"] * 60:
                why, state = f"took longer than {step['limit_minutes']} minutes", "failed"
            if why:
                running.end()
                return state, why
            self.computer.sleep(WATCH_SECONDS)
        return ("passed", "") if code == 0 else ("failed", f"ended with {code}")

    def once(self, step):
        log, start = self.new_log(step), self.computer.now()
        disk = self.computer.free_disk(step["tree"]["target"])
        most = max(1, self.computer.free_memory() - self.plan["floor_memory_gb"])
        record = {"step": step["name"], "head": step["tree"]["head"], "command": step["command"], "at": stamp(), "log": str(log)}
        self.say(f"{stamp()} {step['name']}: started, at most {step['limit_minutes']} minutes")
        try:
            running = self.computer.start(step["command"], step["tree"]["folder"], self.environment(step), log, self.plan["free_threads"], most)
        except OSError as problem:
            return dict(record, state="failed", why=f"could not start: {problem}", errors=[], seconds=0)
        worked, peak = 0, 0
        try:
            state, why = self.watch(step, running, start)
        finally:
            worked, peak = running.close()
        seconds = max(self.computer.now() - start, 0.001)
        text = log.read_text(encoding="utf-8", errors="replace")
        if state == "passed" and ran_no_test(step["command"], text):
            state, why = "failed", "ran no test"
        if state == "failed" and peak > 0.9 * most:
            state, why = "not run", f"{why}, after it filled the {most:.1f} GB of memory it may take"
        if state in ("passed", "failed") and (moved := self.tree_problem(step["tree"])):
            state, why = "not run", f"does not count, during it {moved}"
        return dict(
            record,
            state=state,
            why=why or counted(text),
            errors=first_errors(text) if state == "failed" else [],
            tests=counted(text),
            seconds=round(seconds, 1),
            jobs=self.plan["environment"].get("CARGO_BUILD_JOBS"),
            cores_used=round(worked / seconds, 1),
            peak_memory_gb=round(peak, 1),
            disk_gb=round(disk - self.computer.free_disk(step["tree"]["target"]), 1),
        )

    def attempt(self, step):
        stops = 0
        while True:
            self.wait()
            if why := self.tree_problem(step["tree"]) or self.short_of(step):
                return {"step": step["name"], "state": "not run", "why": why}
            record = self.once(step)
            self.write(record)
            self.say(f"{stamp()} {step['name']}: {record['state']} after {clock(record['seconds'])}. {record['why']}")
            for line in record["errors"]:
                self.say(f"    {line}")
            if record["state"] != "stopped":
                return record
            stops += 1
            if stops == self.plan["most_stops"]:
                return dict(record, state="not run", why=f"stopped {stops} times, last because {record['why']}")

    def run(self, chosen, again=False, forced=False):
        outcome = {step["name"]: {"state": "not run", "why": "not reached"} for step in chosen}
        try:
            for step in chosen:
                if earlier := self.settled(step, again, forced):
                    outcome[step["name"]] = earlier
                    continue
                unmet = [name for name in step["needs"] if not self.passed(self.steps[name])]
                if unmet:
                    outcome[step["name"]] = {"state": "not run", "why": f"waits for {', '.join(unmet)}"}
                    continue
                outcome[step["name"]] = self.attempt(step)
                self.keep(outcome)
        finally:
            self.keep(outcome)
        return outcome

    def keep(self, outcome):
        (self.folder / "summary.txt").write_text(table(outcome), encoding="utf-8", newline="\n")


def table(outcome):
    lines = []
    for state in ("passed", "failed", "not run"):
        rows = [(name, record) for name, record in outcome.items() if record["state"] == state]
        lines.append(f"{state}: {len(rows)}")
        for name, record in rows:
            time_taken = clock(record["seconds"]) if "seconds" in record else "-"
            used = f"{record['cores_used']} cores, {record['peak_memory_gb']} GB" if "cores_used" in record else ""
            why = record["errors"][0] if record.get("errors") else record["why"]
            lines.append(f"  {name:<22} {time_taken:>12}  {used:<20} {why}".rstrip())
    return "\n".join(lines) + "\n"


def stamp():
    return time.strftime("%H:%M:%S")


def quoted(word):
    return word if PLAIN.fullmatch(word) else "'" + word.replace("'", "''") + "'"


def listed(plan, steps):
    lines = ["# Once in each PowerShell window:"]
    lines += [f"$env:{name} = {quoted(value)}" for name, value in plan["environment"].items()]
    lines.append(f"$env:PATH = {quoted(plan['path'] + ';')} + $env:PATH")
    for step in steps:
        after = f", after {', '.join(step['needs'])}" if step["needs"] else ""
        lines += [
            "",
            f"# {step['name']}: about {step['guess_minutes']} minutes, at most {step['limit_minutes']}, {step['disk_gb']} GB of disk, {step['memory_gb']} GB of memory{after}",
            f"Set-Location {quoted(step['tree']['folder'].as_posix())}",
            f"$env:CARGO_TARGET_DIR = {quoted(step['tree']['target'].as_posix())}",
            " ".join(map(quoted, step["command"])),
        ]
    lines += ["", f"# {len(steps)} steps, about {clock(60 * sum(step['guess_minutes'] for step in steps))}"]
    return "\n".join(lines)


def rehearsed(night, steps, again=False, forced=False):
    lines = [f"now: {night.busy() or 'free to start'}"]
    problems = {tree["folder"]: night.tree_problem(tree) for tree in night.plan["trees"].values()}
    for step in steps:
        if earlier := night.settled(step, again, forced):
            lines.append(f"{step['name']}: {earlier['state']} earlier, left out")
        elif why := problems[step["tree"]["folder"]] or night.short_of(step):
            lines.append(f"{step['name']}: would not run, {why}")
        else:
            lines.append(f"{step['name']}: would run" + (f" if {', '.join(step['needs'])} passed" if step["needs"] else ""))
    return "\n".join(lines)


def take_heads(path, plan, night):
    text = path.read_text(encoding="utf-8")
    for name, tree in plan["trees"].items():
        if night.tree_problem(tree) is None:
            print(f"{name}: same code, stays at {tree['head'][:9]}")
            continue
        branch, head = (night.computer.git(tree["folder"], *question) for question in (("branch", "--show-current"), ("rev-parse", "HEAD")))
        if branch != tree["branch"]:
            sys.exit(f"{tree['folder']} is on {branch or 'no branch'}, expected {tree['branch']}")
        text = re.sub(rf'("{name}": \{{[^}}]*"head": ")[^"]*', rf"\g<1>{head}", text)
        print(f"{name}: {head[:9]}")
    path.write_text(text, encoding="utf-8", newline="\n")


def alone(path):
    import msvcrt

    held = path.open("a+b")
    held.seek(0)
    try:
        msvcrt.locking(held.fileno(), msvcrt.LK_NBLCK, 1)
    except OSError:
        sys.exit("The night of builds already runs in another window.")
    return held


def main_folder(computer):
    common = computer.git(HERE, "rev-parse", "--path-format=absolute", "--git-common-dir")
    return Path(common).parent


def main():
    parser = argparse.ArgumentParser(description="Run the first builds one at a time while nobody plays or uses the computer.")
    parser.add_argument("--list", action="store_true", help="print the steps as PowerShell commands")
    parser.add_argument("--dry-run", action="store_true", help="say what would run now, start no step")
    parser.add_argument("--only", help="names of steps with commas between; they run again even if they passed")
    parser.add_argument("--again", action="store_true", help="also run what failed before")
    parser.add_argument("--take-heads", action="store_true", help="expect from now on the commits the worktrees are at")
    parser.add_argument("--plan", type=Path, default=PLAN)
    options = parser.parse_args()
    sys.stdout.reconfigure(errors="replace")
    computer = Computer()
    main_tree = main_folder(computer)
    plan = read_plan(options.plan, main_tree, os.cpu_count())
    names = options.only.split(",") if options.only else [step["name"] for step in plan["steps"]]
    if unknown := set(names) - {step["name"] for step in plan["steps"]}:
        parser.error(f"no step is called {', '.join(sorted(unknown))}")
    chosen = [step for step in plan["steps"] if step["name"] in names]
    if options.list:
        print(listed(plan, chosen))
        return 0
    night = Night(plan, computer, main_tree / plan["results"], say=lambda line: print(line, flush=True))
    if options.take_heads:
        take_heads(options.plan, plan, night)
        return 0
    if options.dry_run:
        print(rehearsed(night, chosen, options.again, bool(options.only)))
        return 0
    night.folder.mkdir(parents=True, exist_ok=True)
    held = alone(night.folder / "running.lock")
    night.records = night.read()
    computer.stay_awake(True)
    try:
        if not night.game():
            print(rehearsed(night, chosen, options.again, bool(options.only)), flush=True)
        outcome = night.run(chosen, options.again, bool(options.only))
    except KeyboardInterrupt:
        print("Stopped by hand. The same command goes on from here.")
        return 1
    finally:
        computer.stay_awake(False)
        held.close()
    print(table(outcome) + f"Logs and results: {night.folder}")
    return 0 if all(record["state"] == "passed" for record in outcome.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
