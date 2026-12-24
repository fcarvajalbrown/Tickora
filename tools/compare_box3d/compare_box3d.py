import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

TOOL = Path(__file__).resolve().parent
ROOT = TOOL.parents[1]
sys.path[:0] = [str(TOOL), str(ROOT / "tools" / "port_box3d")]
import cases
import port_box3d

SOURCE_NAME = "fixed3d"
EXAMPLE = "compare_box3d"
FLAGS = ("-O2", "-std=gnu17", "-ffp-contract=off", "-fwrapv", "-w")
RELEASE_FLAG = "-DNDEBUG"
QUICK = {
    "distance": 6000,
    "cast": 6000,
    "toi": 3000,
    "hull": 3000,
    "manifold": 12000,
    "triangle": 6000,
    "level": 300,
    "world-boxes": 40,
    "world-balls": 40,
    "world-capsules": 40,
    "world-mixed": 40,
    "world-joints": 200,
    "world-mesh": 40,
    "world-field": 40,
}
FULL_TIMES = 10
BATCH = 3000
WORLD_BATCH = 25
LIMIT_FILE = "solver.c"
LIMIT_CHANGES = tuple(
    (
        f"b3Dot( {speed}, {speed} ) > {limit}Squared",
        f"(unsigned __int128)( ( b3DotRaw( {speed}, {speed} ) + 32768 ) >> 16 ) > (unsigned __int128)( ( (__int128){limit} * {limit} + 32768 ) >> 16 )",
    )
    for speed, limit in (("v", "maxLinearSpeed"), ("w", "maxAngularSpeed"))
)
STORED = (
    (1, "distance", range(12)),
    (1, "cast", range(12)),
    (1, "toi", range(12)),
    (1, "hull", range(12)),
    (1, "manifold", (*range(24), 2991, 5363, 30369)),
    (101, "manifold", (4554,)),
    (1, "triangle", (*range(8), 121, 159, 859, 884, 1626, 3919)),
    (1, "level", range(8)),
    (1, "world-mixed", range(3)),
    (1, "world-joints", range(8)),
    (1, "world-mesh", (3, 6, 9, 11, 14)),
    (1, "world-field", (0, 16)),
)
STORE = ROOT / "crates" / "tickora-solver" / "tests"
CAPSULE_LOW = cases.raw(0.15)
FLOOR_EDGE = cases.raw(cases.FLOOR_HALF)
AXES = ("x", "y", "z")
EQUAL, DIFFERENT, NOT_RUN = range(3)


class Missing(Exception):
    pass


def vector(name):
    return [f"{name}.{axis}" for axis in AXES]


def turn(name):
    return [*vector(name), f"{name}.w"]


def matrix(name):
    return [f"{name}.{column}.{axis}" for column in AXES for axis in AXES]


def cache_names():
    return ["cache.metric", "cache.count", *(f"cache.{side}{place}" for side in "ab" for place in range(4))]


SAT_NAMES = ["sat.separation", "sat.type", "sat.a", "sat.b"]
MASS_NAMES = ["mass", *vector("center"), *matrix("inertia")]


def body_names(body):
    facts = [*MASS_NAMES, *vector("position"), *turn("rotation"), *vector("speed"), *vector("spin"), "awake"]
    return [f"body {body} {fact}" for fact in facts]


def contact_names(contact):
    facts = ["body", "shape a", "shape b", "manifold", *vector("normal"), *vector("friction"), *vector("rolling")]
    facts += ["twist", *vector("anchor a"), *vector("anchor b"), "separation", "push", "feature", "triangle"]
    return [f"contact point {contact} {fact}" for fact in facts]


FACTS_OF_BODY = len(body_names(0))
FACTS_OF_CONTACT = len(contact_names(0))


def distance_names(_):
    facts = [*vector("point a"), *vector("point b"), *vector("normal"), "distance", "rounds", *cache_names()]
    return [f"call {call} {fact}" for call in (1, 2) for fact in facts]


def cast_names(_):
    return ["hit", "fraction", *vector("normal"), *vector("point"), "rounds"]


def toi_names(_):
    return ["state", "fraction", "distance", *vector("point"), *vector("normal"), "distance rounds", "push back rounds", "root rounds", "fallback"]


def hull_names(values):
    if len(values) < 4:
        return ["made"]
    corners, edges, faces = values[1:4]
    names = ["made", "corners", "edges", "faces", "area", "volume", "inner radius", *vector("center"), *matrix("inertia"), *vector("low"), *vector("high")]
    names += [name for corner in range(corners) for name in (*vector(f"corner {corner}"), f"corner {corner} edge")]
    names += [f"edge {edge} {fact}" for edge in range(edges) for fact in ("next", "twin", "origin", "face")]
    names += [name for face in range(faces) for name in (f"face {face} edge", *vector(f"face {face} normal"), f"face {face} offset")]
    return [*names, *(f"mass data {name}" for name in MASS_NAMES), "hash"]


def contact_call_names(values, extra):
    names = ["usable"]
    for call in (1, 2):
        if len(names) >= len(values):
            break
        points = values[len(names)]
        facts = ["points"] + ([*vector("normal"), *extra] if points > 0 else [])
        for point in range(points):
            place = f"point {point}"
            facts += [*vector(place), f"{place} separation", *(f"{place} {part}" for part in ("owner 1", "index 1", "owner 2", "index 2"))]
        names += [f"call {call} {fact}" for fact in (*facts, *cache_names(), *SAT_NAMES)]
    return names


def manifold_names(values):
    return contact_call_names(values, [])


def triangle_names(values):
    return contact_call_names(values, [*vector("triangle normal"), "squared distance", "feature"])


def level_names(values):
    if values[0] == 1:
        return ["kind", "corners", "triangles", "nodes", "height", "dropped", "area", "hash"]
    return ["kind", "columns", "rows", "lowest", "highest", "step", *vector("low"), *vector("high"), "hash"]


NAMES = {
    "distance": distance_names,
    "cast": cast_names,
    "toi": toi_names,
    "hull": hull_names,
    "manifold": manifold_names,
    "triangle": triangle_names,
    "level": level_names,
}


def ticks_of(case):
    return case[11]


def bodies_of(case):
    return case[12]


def world_names(case):
    ticks = [f"state after tick {tick}" for tick in range(1, ticks_of(case) + 1)]
    return ["masses", *ticks, *(name for body in range(bodies_of(case)) for name in body_names(body))]


def trace_names(case, values):
    count = bodies_of(case)
    contacts = (len(values) - count * FACTS_OF_BODY) // FACTS_OF_CONTACT
    names = [name for body in range(count) for name in body_names(body)]
    return names + [name for contact in range(contacts) for name in contact_names(contact)]


def first_difference(left, right):
    for place, (one, two) in enumerate(zip(left, right)):
        if one != two:
            return place
    return None if len(left) == len(right) else min(len(left), len(right))


def describe(names, left, right):
    place = first_difference(left, right)
    if place is None:
        return "no difference"
    name = names[place] if place < len(names) else f"value {place}"
    one = left[place] if place < len(left) else "nothing"
    two = right[place] if place < len(right) else "nothing"
    others = sum(one != two for one, two in zip(left, right)) + abs(len(left) - len(right))
    return f"{name}: C {one}, Rust {two} ({others} of {max(len(left), len(right))} values differ)"


def main_checkout():
    command = ["git", "-C", str(ROOT), "rev-parse", "--path-format=absolute", "--git-common-dir"]
    try:
        found = subprocess.run(command, capture_output=True, text=True)
    except OSError:
        return ROOT
    return Path(found.stdout.strip()).parent if found.returncode == 0 else ROOT


def find_sources(given):
    reference = given.parent if given else port_box3d.frozen_sources()
    folder = given or (reference / SOURCE_NAME if reference else None)
    if folder is None or not (folder / "src" / "physics_world.c").is_file():
        raise Missing(f"the C sources of fixed3d are missing: {folder or 'no work/reference/fixed3d here or in a folder above'}")
    wanted = json.loads(port_box3d.RECORD.read_text(encoding="utf-8"))[SOURCE_NAME]
    found = port_box3d.tree_hash(folder)
    if any(wanted[key] != found[key] for key in found):
        raise Missing(f"the C sources in {folder} are not the frozen ones of tools/port_box3d/sources.json")
    return folder


def find_compiler(given, checkout):
    if given:
        found = shutil.which(given)
        if found is None:
            raise Missing(f"the C compiler {given} is missing")
        return found
    kept = checkout / "work" / "toolchain" / "w64devkit" / "bin" / "gcc.exe"
    found = str(kept) if kept.is_file() else shutil.which("gcc") or shutil.which("clang")
    if found is None:
        raise Missing(f"no C compiler: neither {kept} nor gcc or clang on the path; name one with --cc")
    return found


def run_checked(command, what, **settings):
    done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace", **settings)
    if done.returncode != 0:
        raise Missing(f"{what} failed\n{done.stderr[-4000:]}")
    return done.stdout


def widen_limit(text):
    for old, new in LIMIT_CHANGES:
        if text.count(old) != 1:
            raise Missing(f"{LIMIT_FILE} of the C holds {old!r} {text.count(old)} times, not once")
        text = text.replace(old, new)
    return text


def build_reference(sources, compiler, build, jobs, asserts, wide_limit=False):
    environment = {**os.environ, "PATH": f"{Path(compiler).parent}{os.pathsep}{os.environ.get('PATH', '')}"}
    version = run_checked([compiler, "--version"], "asking the C compiler for its version", env=environment).splitlines()[0]
    program = TOOL / "reference.c"
    flags = FLAGS if asserts else (*FLAGS, RELEASE_FLAG)
    fixed = sources / "extern" / "fixed"
    recipe = json.dumps([version, flags, port_box3d.tree_hash(sources / "src"), port_box3d.tree_hash(sources / "include"), port_box3d.tree_hash(fixed)])
    changes = json.dumps(LIMIT_CHANGES) if wide_limit else ""
    digest = hashlib.sha256(recipe.encode() + program.read_bytes() + changes.encode()).hexdigest()[:16]
    folder = build / f"c-{digest}"
    result = folder / f"reference{'.exe' if os.name == 'nt' else ''}"
    if result.is_file():
        return result, version
    folder.mkdir(parents=True, exist_ok=True)
    includes = [f"-I{sources / 'include'}", f"-I{fixed / 'include'}", f"-I{sources / 'src'}"]
    plumbing = ["-include", str(sources / "include" / "box3d" / "fixed_plumbing.h")]
    units = [(path, []) for path in sorted((sources / "src").glob("*.c"))]
    units += [(path, plumbing) for path in sorted((fixed / "src").glob("*.c"))]
    units.append((program, []))
    if wide_limit:
        changed = folder / LIMIT_FILE
        changed.write_text(widen_limit((sources / "src" / LIMIT_FILE).read_text(encoding="utf-8")), encoding="utf-8", newline="\n")
        units = [(changed if path == sources / "src" / LIMIT_FILE else path, extra) for path, extra in units]

    def compile_one(unit):
        path, extra = unit
        target = folder / f"{path.stem}.o"
        run_checked([compiler, *flags, *includes, *extra, "-c", str(path), "-o", str(target)], f"compiling {path.name}", env=environment)
        return str(target)

    with ThreadPoolExecutor(jobs) as pool:
        objects = list(pool.map(compile_one, units))
    libraries = ["-lwinmm"] if os.name == "nt" else ["-lm", "-lpthread"]
    unfinished = folder / f"unfinished{result.suffix}"
    run_checked([compiler, "-static", *objects, *libraries, "-o", str(unfinished)], "linking the C program", env=environment)
    unfinished.replace(result)
    return result, version


def build_port(checkout, jobs, debug):
    environment = {**os.environ, "CARGO_INCREMENTAL": "0"}
    target = Path(environment.setdefault("CARGO_TARGET_DIR", str(checkout / "target" / "solver")))
    tools = checkout / "work" / "toolchain" / "bin"
    if os.name == "nt" and tools.is_dir():
        environment["RUSTUP_TOOLCHAIN"] = "stable-x86_64-pc-windows-gnu"
        environment["PATH"] = f"{tools}{os.pathsep}{environment['PATH']}"
    command = ["cargo", "build", "--offline", "-p", "tickora-solver", "--example", EXAMPLE, "-j", str(jobs)]
    run_checked(command + ([] if debug else ["--release"]), "building the Rust program", cwd=ROOT, env=environment)
    folder = target / ("debug" if debug else "release") / "examples"
    return folder / f"{EXAMPLE}{'.exe' if os.name == 'nt' else ''}"


def write_cases(path, batch):
    lines = [str(len(batch)), *(" ".join(map(str, case)) for case in batch)]
    path.write_text("\n".join(lines) + "\n", encoding="ascii", newline="\n")


def read_results(path):
    lines = path.read_text(encoding="ascii").split("\n")[:-1]
    return [[int(word) for word in line.split()] for line in lines]


def run_program(program, cases_path, results_path, timeout):
    results_path.unlink(missing_ok=True)
    try:
        done = subprocess.run([*program, str(cases_path), str(results_path)], capture_output=True, text=True, errors="replace", timeout=timeout)
        end = None if done.returncode == 0 else f"stopped with code {done.returncode}: {(done.stdout + done.stderr).strip()[-500:]}"
    except subprocess.TimeoutExpired:
        end = f"ran longer than {timeout} seconds"
    return read_results(results_path) if results_path.is_file() else [], end


def run_both(programs, batch, folder, timeout):
    cases_path = folder / "cases.txt"
    write_cases(cases_path, batch)
    with ThreadPoolExecutor(2) as pool:
        runs = [pool.submit(run_program, program, cases_path, folder / f"{side}.txt", timeout) for side, program in zip(("c", "rust"), programs)]
        return [run.result() for run in runs]


def trace_world(programs, case, tick, folder, timeout):
    traced = cases.with_trace(case, tick)
    (left, left_end), (right, right_end) = run_both(programs, [traced], folder, timeout)
    if left_end or right_end:
        return f"trace stopped: C {left_end}, Rust {right_end}"
    return describe(trace_names(case, left[0]), left[0], right[0])


def explain_world(programs, case, left, right, folder, timeout):
    place = first_difference(left, right)
    if place is None or place > ticks_of(case):
        return []
    ticks = [0] if place == 0 else [place - 1, place]
    return [f"after tick {tick}: {trace_world(programs, case, tick, folder, timeout)}" for tick in ticks]


def names_of(suite, case, values):
    return NAMES[suite](values) if suite in NAMES else world_names(case)


def is_refusal(suite, left, right, place):
    return suite == "hull" and len(left) == place < len(right) and right[place] == [0]


def low_capsules(case, values):
    count = bodies_of(case)
    states = values[-count * FACTS_OF_BODY:]
    first = len(MASS_NAMES)
    places = [states[body * FACTS_OF_BODY + first : body * FACTS_OF_BODY + first + 3] for body in range(1, count)]
    low = [(x, z) for x, y, z in places if y < CAPSULE_LOW]
    sunk = sum(abs(x) <= FLOOR_EDGE and abs(z) <= FLOOR_EDGE for x, z in low)
    return sunk, len(low) - sunk


class Report:
    def __init__(self, suite):
        self.suite = suite
        self.done = 0
        self.different = []
        self.limited = []
        self.stopped = []
        self.refused = []
        self.sunk = {"C": [0, 0], "Rust": [0, 0]}


def equal_with_wide_limit(programs, wide_limit, case, folder, timeout):
    (left, left_end), (right, right_end) = run_both((wide_limit, programs[1]), [case], folder, timeout)
    return not left_end and not right_end and left == right


def compare_suite(programs, suite, indices, options, folder, wide_limit=None):
    report = Report(suite)
    size = WORLD_BATCH if suite in cases.WORLDS else BATCH
    waiting = list(indices)
    while waiting:
        chosen, waiting = waiting[:size], waiting[size:]
        batch = [cases.make(options.seed, suite, index) for index in chosen]
        (left, left_end), (right, right_end) = run_both(programs, batch, folder, options.timeout)
        both = min(len(left), len(right))
        for index, case, one, two in zip(chosen, batch, left, right):
            report.done += 1
            if suite == "capsule-piles":
                for side, values in (("C", one), ("Rust", two)):
                    report.sunk[side] = [total + more for total, more in zip(report.sunk[side], low_capsules(case, values))]
            if one == two:
                continue
            if wide_limit and suite in cases.WORLDS and equal_with_wide_limit(programs, wide_limit, case, folder, options.timeout):
                report.limited.append(index)
            else:
                if len(report.different) < options.show:
                    print(f"  {suite} case {index}: {describe(names_of(suite, case, one), one, two)}")
                    if suite in cases.WORLDS:
                        for line in explain_world(programs, case, one, two, folder, options.timeout):
                            print(f"    {line}")
                    sys.stdout.flush()
                report.different.append(index)
        if left_end or right_end:
            if both == len(chosen):
                raise Missing(f"a program failed after its last case: C {left_end}, Rust {right_end}")
            index = chosen[both]
            sides = [f"{name} {end}" for name, results, end in (("C", left, left_end), ("Rust", right, right_end)) if len(results) == both]
            refused = is_refusal(suite, left, right, both)
            (report.refused if refused else report.stopped).append(index)
            print(f"  {suite} case {index}: {'; '.join(sides)}{', where Rust gives no hull' if refused else ''}", flush=True)
            waiting = chosen[both + 1:] + waiting
    return report


def summary(report):
    line = f"{report.suite}: {report.done} compared, {len(report.different)} differ"
    if report.limited:
        line += f", {len(report.limited)} equal only when the speed limit of the C cannot wrap"
    if report.refused:
        line += f", {len(report.refused)} stopped the C where Rust gives no hull"
    if report.stopped:
        line += f", {len(report.stopped)} stopped a program"
    if report.suite == "capsule-piles":
        line += "".join(f"; {side}: {sunk} capsules sank, {off} rolled off the floor" for side, (sunk, off) in report.sunk.items())
    return line


def hash_of(values):
    result = 0xCBF29CE484222325
    for value in values:
        for byte in (value & 0xFFFFFFFFFFFFFFFF).to_bytes(8, "little"):
            result = ((result ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return result


def stored_names():
    return [(seed, suite, index) for seed, suite, indices in STORED for index in indices]


def store_results(programs, folder, timeout):
    names = stored_names()
    batch = [cases.make(*name) for name in names]
    (left, left_end), _ = run_both(programs, batch, folder, timeout)
    if left_end:
        raise Missing(f"the C {left_end} on a case to store")
    write_cases(STORE / "box3d_cases.txt", batch)
    lines = [f"{seed} {suite} {index} {hash_of(values):016x}\n" for (seed, suite, index), values in zip(names, left)]
    (STORE / "box3d_results.txt").write_text("".join(lines), encoding="ascii", newline="\n")
    print(f"stored {len(batch)} cases in {STORE}")
    return EQUAL


def chosen_counts(options):
    known = [*QUICK, "capsule-piles"]
    for suite in options.suite:
        if suite not in known:
            raise Missing(f"unknown suite {suite}; there are {', '.join(known)}")
    suites = options.suite or list(QUICK)
    times = FULL_TIMES if options.full else 1
    return {suite: options.count or QUICK.get(suite, 8) * times for suite in suites}


def read_options(argv):
    parser = argparse.ArgumentParser(description="Give the frozen C of fixed3d and tickora-solver the same random cases and report where their results differ.")
    parser.add_argument("suite", nargs="*", help=f"{', '.join(QUICK)}, capsule-piles; all but the last when none is named")
    parser.add_argument("--full", action="store_true", help=f"{FULL_TIMES} times the cases of the quick run")
    parser.add_argument("--count", type=int, help="cases of each suite")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--case", type=int, help="run only this case of the one suite named")
    parser.add_argument("--tick", type=int, help="with --case and a world: compare bodies and contacts after this tick")
    parser.add_argument("--show", type=int, default=3, help="differences printed for each suite")
    parser.add_argument("--debug", action="store_true", help="use the debug build of the Rust program, which stops on overflow")
    parser.add_argument("--sources", type=Path, help="folder of fixed3d")
    parser.add_argument("--cc", help="C compiler")
    parser.add_argument("--build", type=Path, help="build folder; target/compare_box3d of the main checkout when left out")
    parser.add_argument("--jobs", type=int, default=3)
    parser.add_argument("--timeout", type=int, default=30, help="seconds for one batch of cases")
    parser.add_argument("--asserts", action="store_true", help="build the C with its asserts, which name the place where it stops")
    parser.add_argument("--store", action="store_true", help="write the cases of tests/box3d.rs with the results of the C")
    options = parser.parse_args(argv)
    if options.case is not None and len(options.suite) != 1:
        parser.error("--case needs exactly one suite")
    if options.tick is not None and (options.case is None or options.suite[0] not in cases.WORLDS):
        parser.error("--tick needs --case and a world suite")
    return options


def compare(options):
    counts = chosen_counts(options)
    checkout = main_checkout()
    sources = find_sources(options.sources)
    compiler = find_compiler(options.cc, checkout)
    build = (options.build or checkout / "target" / "compare_box3d").resolve()
    reference, version = build_reference(sources, compiler, build, options.jobs, options.asserts)
    print(f"C: {sources}, {version}")
    wide_limit, _ = build_reference(sources, compiler, build, options.jobs, options.asserts, wide_limit=True)
    port = build_port(checkout, options.jobs, options.debug)
    print(f"Rust: {port}", flush=True)
    programs = ([str(reference)], [str(port)])
    folder = build / f"run-{os.getpid()}"
    folder.mkdir()
    try:
        if options.store:
            return store_results(programs, folder, options.timeout)
        if options.tick is not None:
            case = cases.make(options.seed, options.suite[0], options.case)
            print(f"after tick {options.tick}: {trace_world(programs, case, options.tick, folder, options.timeout)}")
            return EQUAL
        reports = []
        for suite, count in counts.items():
            start = time.monotonic()
            indices = range(count) if options.case is None else [options.case]
            reports.append(compare_suite(programs, suite, indices, options, folder, [str(wide_limit)]))
            print(f"{summary(reports[-1])} ({time.monotonic() - start:.0f} s)", flush=True)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    return DIFFERENT if any(report.different or report.stopped for report in reports) else EQUAL


def main(argv=None):
    options = read_options(argv)
    try:
        return compare(options)
    except Missing as problem:
        print(f"NOT COMPARED: {problem}", file=sys.stderr)
        return NOT_RUN


if __name__ == "__main__":
    sys.exit(main())
