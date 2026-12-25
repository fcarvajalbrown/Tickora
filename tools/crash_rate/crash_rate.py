import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import subprocess
import time


def run_once(command, environment, limit):
    try:
        done = subprocess.run(command, env=environment, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=limit, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    except subprocess.TimeoutExpired:
        return "timeout", ""
    if done.returncode == 0:
        return "ok", ""
    return f"{done.returncode & 0xFFFFFFFF:#010x}", done.stdout.decode(errors="replace")[-600:]


def main():
    parser = argparse.ArgumentParser(description="Run a built test program again and again and count how it ends.")
    parser.add_argument("--runs", type=int, default=40)
    parser.add_argument("--seconds", type=float, default=60.0, help="start no new run after this long")
    parser.add_argument("--at-once", type=int, default=1, help="how many copies run side by side")
    parser.add_argument("--limit", type=float, default=120.0, help="seconds before one run counts as hung")
    parser.add_argument("--set", action="append", default=[], metavar="NAME=VALUE")
    parser.add_argument("--label", default="")
    parser.add_argument("--log", type=pathlib.Path, help="file that gets one JSON line for each run")
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- program arguments")
    arguments = parser.parse_args()
    command = arguments.command[1:] if arguments.command[:1] == ["--"] else arguments.command
    if not command:
        parser.error("give the program after --")
    environment = os.environ | dict(pair.split("=", 1) for pair in arguments.set)
    started = time.monotonic()
    ends, tails = collections.Counter(), {}

    def worker(number):
        if time.monotonic() - started > arguments.seconds:
            return
        end, tail = run_once(command, environment, arguments.limit)
        ends[end] += 1
        tails.setdefault(end, tail)
        if arguments.log:
            with arguments.log.open("a", encoding="utf-8") as log:
                log.write(json.dumps({"label": arguments.label, "run": number, "end": end}) + "\n")

    with concurrent.futures.ThreadPoolExecutor(arguments.at_once) as pool:
        list(pool.map(worker, range(arguments.runs)))
    total = sum(ends.values())
    print(f"{arguments.label or command[0]}: {total} runs, {total - ends['ok']} bad, {dict(ends)}, {time.monotonic() - started:.0f} s")
    for end, tail in tails.items():
        if tail:
            print(f"  first {end}: {tail.strip()[-300:]}")


if __name__ == "__main__":
    main()
