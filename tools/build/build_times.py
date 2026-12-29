import argparse
import ctypes
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RECORDS = ROOT / "docs" / "build-times"
TABLE = ROOT / "docs" / "build-times.md"
MARK = "made-by-build-times.txt"
BUILDS = {
    "mine": ("The coal mine", ["build", "--release", "-p", "coal-mine"]),
    "editor": ("The editor", ["build", "--release", "-p", "tickora-editor"]),
    "tests": ("Everything, with its tests", ["test", "--workspace", "--no-run"]),
}
NEEDED_GB = 12
BUSY_LIMIT = 15.0


def output(command):
    return subprocess.run(command, capture_output=True, text=True, check=True, cwd=ROOT).stdout.strip()


def windows_machine():
    query = (
        "$c=@(Get-CimInstance Win32_Processor);$s=Get-CimInstance Win32_ComputerSystem;"
        "@{cpu=$c[0].Name;cores=($c|Measure-Object NumberOfCores -Sum).Sum;"
        "threads=($c|Measure-Object NumberOfLogicalProcessors -Sum).Sum;ram=$s.TotalPhysicalMemory}|ConvertTo-Json"
    )
    found = json.loads(output(["powershell", "-NoProfile", "-Command", query]))
    return found["cpu"], found["cores"], found["threads"], found["ram"]


def linux_machine():
    blocks = Path("/proc/cpuinfo").read_text().strip().split("\n\n")
    rows = [dict(map(str.strip, line.split(":", 1)) for line in block.splitlines() if ":" in line) for block in blocks]
    cores = {(row.get("physical id", "0"), row.get("core id", str(at))) for at, row in enumerate(rows)}
    ram = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES")
    return rows[0].get("model name", platform.machine()), len(cores), os.cpu_count(), ram


def machine():
    cpu, cores, threads, ram = windows_machine() if os.name == "nt" else linux_machine()
    return {
        "cpu": " ".join(cpu.split()),
        "cores": int(cores),
        "threads": int(threads),
        "ram_gb": round(ram / 2**30),
        "os": f"{platform.system()} {platform.release()}",
        "rust": output(["rustc", "--version"]).split()[1],
        "host": next(l.split()[1] for l in output(["rustc", "-vV"]).splitlines() if l.startswith("host:")),
    }


def processor_ticks():
    if os.name == "nt":
        idle, kernel, user = ctypes.c_uint64(), ctypes.c_uint64(), ctypes.c_uint64()
        ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
        return idle.value, kernel.value + user.value
    fields = [int(field) for field in Path("/proc/stat").read_text().splitlines()[0].split()[1:9]]
    return fields[3] + fields[4], sum(fields)


def busy_percent(seconds=5):
    idle, total = processor_ticks()
    time.sleep(seconds)
    idle_after, total_after = processor_ticks()
    return round(100 * (1 - (idle_after - idle) / max(1, total_after - total)), 1)


def on_battery():
    if os.name == "nt":
        status = (ctypes.c_ubyte * 12)()
        ctypes.windll.kernel32.GetSystemPowerStatus(ctypes.byref(status))
        return status[0] == 0
    mains = [p / "online" for p in Path("/sys/class/power_supply").glob("*") if (p / "online").exists()]
    return bool(mains) and all(p.read_text().strip() == "0" for p in mains)


def power_plan():
    if os.name != "nt":
        return "unknown"
    found = re.search(r"\((.+)\)", output(["powercfg", "/getactivescheme"]))
    return found.group(1) if found else "unknown"


def siblings():
    if os.name == "nt":
        cores, threads = windows_machine()[1:3]
        each = max(1, threads // cores)
        return [list(range(core * each, (core + 1) * each)) for core in range(cores)]
    groups = set()
    for path in Path("/sys/devices/system/cpu").glob("cpu[0-9]*/topology/thread_siblings_list"):
        groups.add(path.read_text().strip())
    return sorted(numbers(group) for group in groups)


def numbers(text):
    found = []
    for part in text.split(","):
        first, _, last = part.partition("-")
        found += range(int(first), int(last or first) + 1)
    return found


def shape(text):
    cores, _, each = text.partition("x")
    return int(cores), int(each or 1)


def processors(wanted, groups):
    cores, each = wanted
    if cores < 1 or each < 1 or cores > len(groups) or each > min(map(len, groups)):
        sys.exit(f"This computer cannot be {cores} cores with {each} threads each.")
    return [processor for group in groups[:cores] for processor in group[:each]]


def keep_to(chosen):
    if os.name != "nt":
        os.sched_setaffinity(0, chosen)
        return
    kernel = ctypes.windll.kernel32
    kernel.GetCurrentProcess.restype = ctypes.c_void_p
    mask = ctypes.c_size_t(sum(1 << processor for processor in chosen))
    if not kernel.SetProcessAffinityMask(ctypes.c_void_p(kernel.GetCurrentProcess()), mask):
        sys.exit("Windows did not let this program choose its processors.")


def shape_name(cores, each):
    return f"{cores} cores, {cores * each} threads"


def default_jobs(threads):
    return sorted({max(1, threads // 4), max(1, threads // 2), threads})


def load(path):
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def configurations(options, computer, groups):
    everything = sorted(processor for group in groups for processor in group)
    if not options.shapes:
        jobs = [int(j) for j in options.jobs.split(",")] if options.jobs else default_jobs(computer["threads"])
        return {(None, count): everything for count in jobs}
    found = {}
    for text in options.shapes.split(","):
        chosen = processors(shape(text), groups)
        found[(shape_name(*shape(text)), len(chosen))] = chosen
    return found


def missing(records, commit, rust, builds, jobs, runs):
    left = []
    for run in range(1, runs + 1):
        for build in builds:
            for count in jobs:
                done = sum(
                    1
                    for r in records
                    if (r["commit"], r["rust"], r["build"], (r.get("shape"), r["jobs"])) == (commit, rust, build, count)
                )
                if done < run:
                    left.append((build, count))
    return left


def empty(folder):
    if folder.exists():
        if any(folder.iterdir()) and not (folder / MARK).exists():
            sys.exit(f"{folder} was not made by this script, so it stays. Name another with --folder.")
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    (folder / MARK).write_text("This folder is emptied before every timed build.\n", encoding="utf-8")


def timed_build(build, jobs, folder):
    empty(folder)
    environment = dict(os.environ, CARGO_TARGET_DIR=str(folder), CARGO_INCREMENTAL="0")
    log = folder / "build.log"
    with log.open("w", encoding="utf-8") as out:
        start = time.perf_counter()
        code = subprocess.run(
            ["cargo", *BUILDS[build][1], "--locked", "--offline", "-j", str(jobs)],
            cwd=ROOT,
            env=environment,
            stdout=out,
            stderr=subprocess.STDOUT,
        ).returncode
        seconds = time.perf_counter() - start
    if code:
        sys.exit("The build failed:\n" + "\n".join(log.read_text(encoding="utf-8", errors="replace").splitlines()[-20:]))
    size = sum(p.stat().st_size for p in folder.rglob("*") if p.is_file())
    return round(seconds, 1), round(size / 2**30, 1)


def clock(seconds):
    minutes, rest = divmod(round(seconds), 60)
    return f"{minutes} min {rest:02d} s"


def table(records):
    groups = {}
    for r in records:
        key = (r["cpu"], r["cores"], r["threads"], r["ram_gb"], r["os"], r["host"], r["rust"], r["commit"])
        used = (r.get("shape") or "", r["jobs"])
        groups.setdefault(key, {}).setdefault((r["build"], used), []).append(r)
    lines = [
        "# How long Tickora takes to build",
        "",
        "Clean builds: nothing compiled before, the crates already downloaded. The time is the median of the runs. "
        "`-j` is how many compilers may run at once. Where a processor is named, the build saw only that many of its "
        "cores and threads, with all of the memory and cache, so a real processor of that size is somewhat slower. "
        "Later builds only compile what changed.",
        "",
        "Measure your own computer with nothing else running. It goes on where it stopped:",
        "",
        "```",
        "python tools/build/build_times.py",
        "```",
    ]
    for key in sorted(groups):
        cpu, cores, threads, ram, system, host, rust, commit = key
        lines += [
            "",
            f"## {cpu}",
            "",
            f"{cores} cores, {threads} threads, {ram} GB of memory, {system}, Rust {rust} (`{host}`), commit `{commit}`.",
            "",
            "| Build | Processor | `-j` | Median | Fastest to slowest | Runs | Disk |",
            "| --- | --- | --- | --- | --- | --- | --- |",
        ]
        order = list(BUILDS)
        for build, (used, jobs) in sorted(groups[key], key=lambda k: (order.index(k[0]), k[1][1], k[1][0])):
            rows = groups[key][(build, (used, jobs))]
            times = [r["seconds"] for r in rows]
            lines.append(
                f"| {BUILDS[build][0]} | {used or 'all'} | {jobs} | {clock(statistics.median(times))} | "
                f"{clock(min(times))} to {clock(max(times))} | {len(times)} | {max(r['disk_gb'] for r in rows)} GB |"
            )
    return "\n".join(lines) + "\n"


def write_table():
    records = [r for path in sorted(RECORDS.glob("*.jsonl")) for r in load(path)]
    if records:
        TABLE.write_text(table(records), encoding="utf-8", newline="\n")


def main():
    parser = argparse.ArgumentParser(description="Time clean builds of Tickora at several numbers of cores.")
    parser.add_argument("--builds", default="mine,editor", help=f"of {','.join(BUILDS)}")
    parser.add_argument("--jobs", help="numbers for cargo -j; a quarter, half and all threads when left out")
    parser.add_argument("--shapes", help="processors to imitate, as cores x threads each: 2x2,4x2,6x1,6x2")
    parser.add_argument("--runs", type=int, default=3)
    parser.add_argument("--folder", type=Path, default=ROOT / "target" / "build-times")
    parser.add_argument("--anyway", action="store_true", help="measure although the computer is busy or on battery")
    parser.add_argument("--table", action="store_true", help="only write the table again")
    options = parser.parse_args()
    if options.table:
        write_table()
        return
    builds = options.builds.split(",")
    if unknown := [b for b in builds if b not in BUILDS]:
        parser.error(f"unknown build {unknown[0]}")
    computer = machine()
    groups = siblings()
    everything = sorted(processor for group in groups for processor in group)
    chosen = configurations(options, computer, groups)
    commit = output(["git", "rev-parse", "--short=9", "HEAD"])
    name = "".join(c if c.isalnum() else "-" for c in f"{computer['cpu']} {computer['host']}".lower())
    path = RECORDS / ("-".join(filter(None, name.split("-"))) + ".jsonl")
    RECORDS.mkdir(parents=True, exist_ok=True)
    left = missing(load(path), commit, computer["rust"], builds, list(chosen), options.runs)
    print(f"{computer['cpu']}, {computer['cores']} cores, {computer['threads']} threads: {len(left)} builds to time")
    subprocess.run(["cargo", "fetch", "--locked"], cwd=ROOT, check=True)
    plan = power_plan()
    for at, (build, used) in enumerate(left, 1):
        count = used[1]
        options.folder.parent.mkdir(parents=True, exist_ok=True)
        if shutil.disk_usage(options.folder.parent).free < NEEDED_GB * 2**30:
            sys.exit(f"A build needs {NEEDED_GB} GB of free disk.")
        busy, battery = busy_percent(), on_battery()
        if (busy > BUSY_LIMIT or battery) and not options.anyway:
            reason = "runs on battery" if battery else f"is {busy}% busy"
            sys.exit(f"The computer {reason}, so the time would be wrong. Run this again when it is free.")
        keep_to(chosen[used])
        try:
            seconds, disk = timed_build(build, count, options.folder)
        finally:
            keep_to(everything)
        record = dict(computer, commit=commit, build=build, jobs=count, seconds=seconds, disk_gb=disk)
        record.update(busy_before=busy, battery=battery, power_plan=plan)
        if used[0]:
            record["shape"] = used[0]
        with path.open("a", encoding="utf-8", newline="\n") as out:
            out.write(json.dumps(record) + "\n")
        write_table()
        print(f"{at} of {len(left)}: {BUILDS[build][0]}, {used[0] or 'all'}, -j {count}: {clock(seconds)}", flush=True)
    if (options.folder / MARK).exists():
        shutil.rmtree(options.folder)


if __name__ == "__main__":
    main()
