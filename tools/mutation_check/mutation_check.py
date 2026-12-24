import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE_FOLDERS = ("src", "tests")
SOURCE_ENDINGS = (".rs", ".txt")


class MutationError(Exception):
    pass


def mutate(text, change):
    found = text.count(change["old"])
    if found != 1:
        raise MutationError(f"{change['name']}: the old text is in {change['file']} {found} times, not once")
    if change["old"] == change["new"]:
        raise MutationError(f"{change['name']}: changes nothing")
    return text.replace(change["old"], change["new"])


def read_changes(path):
    changes = json.loads(path.read_text(encoding="utf-8"))
    names = [change["name"] for change in changes]
    twice = sorted({name for name in names if names.count(name) > 1})
    if twice:
        raise MutationError(f"names used twice: {', '.join(twice)}")
    return changes


def workspace_manifest(text, package):
    text = re.sub(r"members = \[.*?\]", f'members = ["{package}"]', text, count=1, flags=re.DOTALL)
    return "[workspace]" + text.split("[workspace]", 1)[1]


def copy_package(crate, copy):
    target = copy / crate.name
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(crate, target, copy_function=shutil.copyfile)
    manifest = (crate.parents[1] / "Cargo.toml").read_text(encoding="utf-8")
    (copy / "Cargo.toml").write_text(workspace_manifest(manifest, crate.name), encoding="utf-8", newline="\n")
    return target


def content_hash(crate, change):
    digest = hashlib.sha256(json.dumps(change, sort_keys=True).encode())
    for folder in SOURCE_FOLDERS:
        for path in sorted(path for path in (crate / folder).rglob("*") if path.suffix in SOURCE_ENDINGS):
            digest.update(path.relative_to(crate).as_posix().encode() + b"\0" + path.read_bytes())
    return digest.hexdigest()


def run_tests(copy, jobs, timeout):
    environment = {**os.environ, "CARGO_TARGET_DIR": str(copy / "target")}
    command = ["cargo", "test", "--offline", "--tests", "-j", str(jobs)]
    build = subprocess.run([*command, "--no-run"], cwd=copy, env=environment, capture_output=True, text=True, encoding="utf-8")
    if build.returncode != 0:
        return "does not compile", build.stderr
    try:
        tests = subprocess.run([*command, "--no-fail-fast"], cwd=copy, env=environment, capture_output=True, text=True, encoding="utf-8", timeout=timeout)
    except subprocess.TimeoutExpired:
        return "caught", "timeout"
    failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", tests.stdout, re.MULTILINE)))
    return ("missed", "") if tests.returncode == 0 else ("caught", ", ".join(failed))


def check(crate, changes, copy, jobs, timeout):
    saved = copy.with_suffix(".json")
    results = json.loads(saved.read_text(encoding="utf-8")) if saved.exists() else {}
    package = copy_package(crate, copy)
    state, detail = run_tests(copy, jobs, timeout)
    if state != "missed":
        raise MutationError(f"the tests do not pass on the unchanged code: {detail}")
    problems = 0
    keys = [content_hash(package, change) for change in changes]
    for change, key in zip(changes, keys):
        if key not in results:
            path = package / change["file"]
            original = path.read_text(encoding="utf-8")
            path.write_text(mutate(original, change), encoding="utf-8", newline="\n")
            results[key] = run_tests(copy, jobs, timeout)
            path.write_text(original, encoding="utf-8", newline="\n")
            if results[key][0] == "does not compile":
                raise MutationError(f"{change['name']}: does not compile\n{results[key][1]}")
            saved.write_text(json.dumps(results), encoding="utf-8")
        state, detail = results[key]
        problems += state != "caught"
        print(f"{state}: {change['name']}" + (f" ({detail})" if detail else ""), flush=True)
    print(f"{len(changes) - problems} of {len(changes)} changes caught")
    return problems


def main(argv=None):
    parser = argparse.ArgumentParser(description="Make one wrong change at a time in a copy of a crate and report the ones its tests do not notice.")
    parser.add_argument("crate", type=Path, help="crate folder, with the changes in tests/mutations.json")
    parser.add_argument("--only", default="", help="run the changes whose name holds this text")
    parser.add_argument("--copy", type=Path, default=ROOT / "target" / "mutation_check", help="folder for the copy, its build and the saved results")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--timeout", type=int, default=120, help="seconds for one test run; longer counts as caught")
    args = parser.parse_args(argv)
    crate = args.crate.resolve()
    try:
        changes = read_changes(crate / "tests" / "mutations.json")
        for change in changes:
            mutate((crate / change["file"]).read_text(encoding="utf-8"), change)
        chosen = [change for change in changes if args.only in change["name"]]
        return 1 if check(crate, chosen, args.copy.resolve(), args.jobs, args.timeout) else 0
    except MutationError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
