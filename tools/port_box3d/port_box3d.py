import argparse
import csv
import hashlib
import json
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RECORD = Path(__file__).resolve().parent / "sources.json"
CSV_HEADER = ["function", "c_function", "test", "status"]
STATUSES = ("unchecked", "same", "retyped", "rewritten")
OPENERS = "([{"
CLOSERS = ")]}"

TOKEN = re.compile(
    r"""
    (?P<space>\s+)
  | (?P<line_comment>//[^\n]*)
  | (?P<block_comment>/\*)
  | (?P<raw_string>b?r(?P<hashes>\#*)".*?"(?P=hashes))
  | (?P<string>b?"(?:\\.|[^"\\])*")
  | (?P<char>b?'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])')
  | (?P<lifetime>'[A-Za-z_]\w*)
  | (?P<radix>0[xob][0-9a-fA-F_]+(?:[iu](?:8|16|32|64|128|size))?)
  | (?P<float>\d[\d_]*(?:\.\d[\d_]*(?:[eE][+-]?\d+)?(?:_?f(?:32|64))?|[eE][+-]?\d+(?:_?f(?:32|64))?|_?f(?:32|64)|\.(?![.\w])))
  | (?P<int>\d\w*)
  | (?P<ident>(?:r\#)?[A-Za-z_]\w*)
  | (?P<punct>::|->|=>|==|!=|<=|>=|&&|\|\||\.\.=|\.\.|[+\-*/]=|.)
    """,
    re.VERBOSE | re.DOTALL,
)

DOUBLE_PRECISION_TEST = re.compile(r'\bcfg!\(feature = "double-precision"\)')
FLOOR_CAST = re.compile(r"\.floor\(\)\s+as\s+i32\b")
FLOAT_PATHS = {
    "EPSILON": "Real::EPSILON",
    "MIN_POSITIVE": "Real::EPSILON",
    "MAX": "Real::MAX",
    "INFINITY": "Real::MAX",
    "MIN": "Real::MIN",
    "NEG_INFINITY": "Real::MIN",
}
LEFTOVERS = {"f64", "unsafe", "is_nan", "is_infinite", "is_finite", "to_bits", "from_bits", "f32"}


class PortError(Exception):
    pass


def tokenize(text):
    tokens = []
    position = 0
    while position < len(text):
        match = TOKEN.match(text, position)
        kind = match.lastgroup if match.lastgroup != "hashes" else "raw_string"
        value = match.group(0)
        if kind == "block_comment":
            value = text[position:block_comment_end(text, position)]
        elif kind == "float" and tokens and tokens[-1] == ("punct", "."):
            value = re.match(r"\d+", value).group(0)
            kind = "int"
        elif kind == "raw_string" and not re.match(r"b?r", value):
            raise PortError(f"bad raw string at {position}")
        tokens.append((kind, value))
        position += len(value)
    return tokens


def block_comment_end(text, start):
    depth = 0
    for match in re.finditer(r"/\*|\*/", text[start:]):
        depth += 1 if match.group(0) == "/*" else -1
        if depth == 0:
            return start + match.end()
    raise PortError("block comment is never closed")


def is_comment(token):
    return token[0] in ("line_comment", "block_comment")


def render(tokens):
    return "".join(value for _, value in tokens)


def strip_comments(text):
    marked = []
    for kind, value in tokenize(text):
        marked.append("\0" if kind in ("line_comment", "block_comment") else value)
    lines = []
    for line in "".join(marked).split("\n"):
        had_comment = "\0" in line
        line = line.replace("\0", "").rstrip()
        if had_comment and not line:
            continue
        if not line and (not lines or not lines[-1]):
            continue
        lines.append(line)
    return "\n".join(lines).strip("\n") + "\n"


def next_solid(tokens, index):
    while index < len(tokens) and (tokens[index][0] == "space" or is_comment(tokens[index])):
        index += 1
    return index


def previous_solid(tokens, index):
    while index >= 0 and (tokens[index][0] == "space" or is_comment(tokens[index])):
        index -= 1
    return index


def closing_index(tokens, index):
    depth = 0
    for cursor in range(index, len(tokens)):
        kind, value = tokens[cursor]
        if kind == "punct" and value in OPENERS:
            depth += 1
        elif kind == "punct" and value in CLOSERS:
            depth -= 1
            if depth == 0:
                return cursor
    raise PortError("bracket is never closed")


def opening_index(tokens, index):
    depth = 0
    for cursor in range(index, -1, -1):
        kind, value = tokens[cursor]
        if kind == "punct" and value in CLOSERS:
            depth += 1
        elif kind == "punct" and value in OPENERS:
            depth -= 1
            if depth == 0:
                return cursor
    raise PortError("bracket is never opened")


def item_end(tokens, index):
    index = next_solid(tokens, index)
    while tokens[index][1] == "#":
        index = next_solid(tokens, closing_index(tokens, next_solid(tokens, index + 1)) + 1)
    words = []
    for kind, value in tokens[index:]:
        if value in OPENERS and value != "(":
            break
        if kind == "ident" and value not in ("pub", "crate", "super"):
            words.append(value)
        if len(words) == 2:
            break
    needs_semicolon = bool(words) and words[0] in ("let", "static", "type", "use") or (
        bool(words) and words[0] == "const" and words[1:2] != ["fn"]
    )
    while index < len(tokens):
        kind, value = tokens[index]
        if kind == "punct" and value in OPENERS:
            end = closing_index(tokens, index)
            if value == "{" and not needs_semicolon:
                return end + 1
            index = end
        elif kind == "punct" and value == ";":
            return index + 1
        index += 1
    raise PortError("item has no end")


def apply_configuration(tokens):
    output = []
    index = 0
    while index < len(tokens):
        if tokens[index][1] == "#":
            bracket = next_solid(tokens, index + 1)
            if bracket < len(tokens) and tokens[bracket][1] == "[":
                end = closing_index(tokens, bracket)
                attribute = re.sub(r"\s+", "", render(tokens[bracket + 1:end]))
                if attribute in ("cfg(test)", 'cfg(feature="double-precision")'):
                    while output and is_comment_or_space(output[-1]):
                        output.pop()
                    if output:
                        output.append(("space", "\n\n"))
                    index = next_solid(tokens, item_end(tokens, end + 1))
                    continue
                if attribute == 'cfg(not(feature="double-precision"))':
                    index = next_solid(tokens, end + 1)
                    continue
        output.append(tokens[index])
        index += 1
    return output


def drop_recording(tokens):
    output = []
    index = 0
    while index < len(tokens):
        if tokens[index] == ("ident", "crate"):
            before = previous_solid(output, len(output) - 1)
            path = render(tokens[index:index + 7])
            starts_statement = before >= 0 and output[before][1] in ("{", "}", ";")
            if starts_statement and re.match(r"crate::recording::(with_recording|capture::rec)\b", path):
                while output and output[-1][0] == "space":
                    output.pop()
                index = item_end_at_semicolon(tokens, index)
                continue
        output.append(tokens[index])
        index += 1
    return output


def item_end_at_semicolon(tokens, index):
    while index < len(tokens):
        if tokens[index][1] in OPENERS and tokens[index][0] == "punct":
            index = closing_index(tokens, index)
        elif tokens[index] == ("punct", ";"):
            return index + 1
        index += 1
    raise PortError("statement has no end")


def is_comment_or_space(token):
    return token[0] == "space" or is_comment(token)


def cast_operand_start(tokens, index):
    index = previous_solid(tokens, index)
    while True:
        kind, value = tokens[index]
        if kind == "punct" and value in (")", "]"):
            index = opening_index(tokens, index)
            before = previous_solid(tokens, index - 1)
            if before >= 0 and (tokens[before][0] == "ident" or tokens[before][1] in (")", "]")):
                if tokens[before][1] in ("return", "if", "while", "match", "in", "as", "let"):
                    return index
                index = before
                continue
        elif kind not in ("ident", "int", "radix"):
            raise PortError(f"cannot find what is cast before {render(tokens[index:index + 8])!r}")
        before = previous_solid(tokens, index - 1)
        if before >= 0 and tokens[before][1] in (".", "::"):
            index = previous_solid(tokens, before - 1)
            continue
        return index


def literal_raw(text):
    value = float(re.sub(r"_?f(32|64)$", "", text).replace("_", ""))
    return int(value * 65536.0 + 0.5)


def convert_numbers(tokens, warnings):
    tokens = [token for token in tokens]
    output = []
    index = 0
    while index < len(tokens):
        kind, value = tokens[index]
        if kind == "float":
            if value.endswith("f64"):
                warnings.append(f"64-bit float literal {value}")
            if literal_raw(value) == 0 and float(re.sub(r"_?f(32|64)$", "", value).replace("_", "")) != 0.0:
                warnings.append(f"literal {value} is zero in fixed point")
            literal = re.sub(r"_?f(32|64)$", "", value).replace("_", "")
            if re.fullmatch(r"\d+", literal):
                literal += ".0"
            elif literal.endswith("."):
                literal += "0"
            output.append(("code", f"fix!({literal})"))
        elif kind == "ident" and value == "f32":
            index = convert_float_name(tokens, index, output)
            continue
        else:
            if kind == "ident" and value in LEFTOVERS:
                warnings.append(f"{value} is left for a person")
            output.append((kind, value))
        index += 1
    return output


def convert_float_name(tokens, index, output):
    before = previous_solid(output, len(output) - 1)
    if before >= 0 and output[before] == ("ident", "as"):
        end = previous_solid(output, before - 1)
        start = cast_operand_start(output, end)
        operand = render(output[start:end + 1])
        del output[start:]
        output.append(("code", f"Real::from_int({operand} as i64)"))
        return index + 1
    path = re.match(r"f32\s*::\s*(?:consts\s*::\s*)?(\w+)", render(tokens[index:index + 6]))
    if path and path.group(1) == "PI":
        while output and output[-1][1] in ("::", "std", "core"):
            output.pop()
        output.append(("code", "fix!(3.14159265359)"))
        return skip_path(tokens, index)
    if path and path.group(1) in FLOAT_PATHS:
        if path.group(1) == "MIN_POSITIVE" and collapse_tiny_threshold(output):
            return skip_path(tokens, index)
        output.append(("code", FLOAT_PATHS[path.group(1)]))
        return skip_path(tokens, index)
    output.append(("code", "Real"))
    return index + 1


def skip_path(tokens, index):
    index += 1
    while index + 1 < len(tokens) and tokens[index][1] == "::" and tokens[index + 1][0] == "ident":
        index += 2
    return index


def collapse_tiny_threshold(output):
    star = previous_solid(output, len(output) - 1)
    factor = previous_solid(output, star - 1)
    if star < 0 or factor < 0 or output[star][1] != "*" or output[factor] != ("code", "fix!(1000.0)"):
        return False
    comparison = previous_solid(output, factor - 1)
    del output[factor:]
    if comparison >= 0 and output[comparison] == ("punct", "<"):
        output[comparison] = ("punct", "<=")
    output.append(("code", "Real::ZERO"))
    return True


def add_import(text):
    if not re.search(r"\bReal\b", text) or re.search(r"\bstruct Real\b|use crate::real::Real;", text):
        return text
    lines = text.split("\n")
    index = 0
    while index < len(lines) and (lines[index].startswith("#![") or not lines[index]):
        index += 1
    return "\n".join(lines[:index] + ["use crate::real::Real;"] + lines[index:])


def convert_source(text):
    warnings = []
    tokens = drop_recording(apply_configuration(tokenize(DOUBLE_PRECISION_TEST.sub("false", text))))
    tokens = convert_numbers(tokens, warnings)
    converted = add_import(strip_comments(FLOOR_CAST.sub(".floor_to_int()", render(tokens))))
    if any(is_comment(token) for token in tokenize(converted)):
        raise PortError("a comment survived")
    return converted, warnings


def normalise_name(name):
    return name.lower().replace("_", "")


def c_function_names(directory):
    names = {}
    for folder in ("extern/fixed", "include", "src"):
        for path in sorted((directory / folder).rglob("*")):
            if path.suffix not in (".c", ".h"):
                continue
            for name in re.findall(r"\b((?:b3|fix)[A-Z]\w*)\s*\(", path.read_text(encoding="utf-8")):
                prefix = "b3" if name.startswith("b3") else "fix"
                names[normalise_name(name[len(prefix):])] = name
    return names


def walk_functions(tokens):
    depth = 0
    owners = []
    comment = ""
    for index, (kind, value) in enumerate(tokens):
        if is_comment((kind, value)):
            comment += value
        elif kind == "punct" and value == "{":
            depth += 1
        elif kind == "punct" and value == "}":
            depth -= 1
            comment = ""
            while owners and owners[-1][0] >= depth:
                owners.pop()
        elif kind == "punct" and value == ";":
            comment = ""
        elif kind == "ident" and value in ("impl", "trait") and (not owners or owners[-1][0] < depth):
            header = render(tokens[index:index + 40]).split("{")[0]
            header = re.sub(r"\bwhere\b.*", "", header, flags=re.DOTALL)
            target = re.findall(r"[A-Z]\w*", header.split(" for ")[-1])
            if previous_solid(tokens, index - 1) < 0 or tokens[previous_solid(tokens, index - 1)][1] in ("}", ";", "]", "{"):
                owners.append((depth, target[0] if target else ""))
        elif kind == "ident" and value == "fn":
            name_index = next_solid(tokens, index + 1)
            if tokens[name_index][0] != "ident":
                continue
            name = tokens[name_index][1]
            owner = owners[-1][1] + "::" if owners and owners[-1][1] else ""
            yield index, owner + name, comment
            comment = ""


def list_functions(text, c_names):
    rows = []
    for _, name, comment in walk_functions(apply_configuration(tokenize(text))):
        named = re.findall(r"\bb3[A-Z]\w*", comment)
        fallback = c_names.get(normalise_name(name.rpartition("::")[2]), "")
        matching = [item for item in named if c_names.get(normalise_name(item[2:]))]
        rows.append([name, fallback or (matching[0] if matching else ""), "", "unchecked"])
    return rows


def function_texts(text):
    tokens = apply_configuration(tokenize(text))
    texts = {}
    for index, name, _ in walk_functions(tokens):
        texts.setdefault(name, []).append(bare_text(tokens[index:item_end(tokens, index)]))
    return texts


def bare_text(tokens):
    values = []
    for token in tokens:
        if is_comment_or_space(token):
            continue
        if token[1] in CLOSERS and values and values[-1] == ",":
            values.pop()
        values.append(token[1])
    return tuple(values)


def module_files(source, module):
    single = source / f"{module}.rs"
    if single.is_file():
        return [single]
    folder = source / module
    if folder.is_dir():
        return sorted(folder.rglob("*.rs"))
    path = source / module
    if path.with_suffix(".rs").is_file():
        return [path.with_suffix(".rs")]
    raise PortError(f"no module {module} in {source}")


def import_modules(source, c_source, out, ported, modules, force):
    c_names = c_function_names(c_source)
    for module in modules:
        rows = []
        for path in module_files(source, module):
            relative = path.relative_to(source)
            target = out / relative
            if target.exists() and not force:
                raise PortError(f"{target} exists; pass --force to replace it")
            text = path.read_text(encoding="utf-8")
            converted, warnings = convert_source(text)
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(converted, encoding="utf-8", newline="\n")
            rows += [[f"{relative.with_suffix('').as_posix()}::{row[0]}", *row[1:]] for row in list_functions(text, c_names)]
            print(f"{relative.as_posix()}: {len(converted.splitlines())} lines")
            for warning in sorted(set(warnings)):
                print(f"  {warning}")
        table = ported / f"{module.split('/')[0]}.csv"
        merge_table(table, rows)


def merge_table(path, rows):
    known = {}
    if path.exists():
        with path.open(encoding="utf-8", newline="") as handle:
            known = {row[0]: row for row in list(csv.reader(handle))[1:]}
    for row in rows:
        known.setdefault(row[0], row)
    path.parent.mkdir(parents=True, exist_ok=True)
    write_table(path, [known[name] for name in sorted(known)])


def write_table(path, rows):
    with path.open("w", encoding="utf-8", newline="") as handle:
        writer = csv.writer(handle, lineterminator="\n")
        writer.writerow(CSV_HEADER)
        writer.writerows(rows)


def read_table(path):
    with path.open(encoding="utf-8", newline="") as handle:
        return list(csv.reader(handle))[1:]


def calls_of(text):
    return {
        "methods": set(re.findall(r"\.(\w+)\(", text)),
        "paths": set(re.findall(r"\b(\w+)::(\w+)\(", text)),
        "names": set(re.findall(r"(?<![\w.:])(\w+)\(|\.map\((\w+)\)", text)),
        "helpers": set(re.findall(r"\bfn (\w+)\(", text)),
    }


def called_in(tests, function):
    file, _, inner = function.partition("::")
    owner, _, name = inner.rpartition("::")
    if owner:
        return {path for path, calls in tests.items() if name in calls["methods"] or (owner, name) in calls["paths"]}
    module = file.split("/")[0]
    by_name = {(name, ""), ("", name)}
    return {
        path
        for path, calls in tests.items()
        if (module, name) in calls["paths"] or (by_name & calls["names"] and name not in calls["helpers"])
    }


def frozen_sources():
    for folder in (ROOT, *ROOT.parents):
        reference = folder / "work" / "reference"
        if (reference / "box3d-rust-0.4.1" / "src").is_dir():
            return reference
    return None


def texts_of_module(source, module):
    paths = [source / f"{module}.rs", *sorted((source / module).rglob("*.rs"))]
    return {path.relative_to(source).with_suffix("").as_posix(): path.read_text(encoding="utf-8") for path in paths if path.is_file()}


def measured_statuses(crate_source, frozen_source, module):
    frozen = {"same": {}, "retyped": {}}
    for text in texts_of_module(frozen_source, module).values():
        for status, version in (("same", text), ("retyped", convert_source(text)[0])):
            for name, bodies in function_texts(version).items():
                frozen[status].setdefault(name, set()).update(bodies)
    statuses = {}
    for file, text in texts_of_module(crate_source, module).items():
        for name, bodies in function_texts(text).items():
            fitting = [status for status in ("same", "retyped") if set(bodies) <= frozen[status].get(name, set())]
            statuses[f"{file}::{name}"] = fitting[0] if fitting else "rewritten"
    return statuses


def correct_statuses(crate, frozen_source):
    changed = 0
    for table in sorted((crate / "ported").glob("*.csv")):
        measured = measured_statuses(crate / "src", frozen_source, table.stem)
        rows = read_table(table)
        for row in rows:
            status = measured.get(row[0], row[3])
            if row[3] != "unchecked" and row[3] != status:
                row[3] = status
                changed += 1
        write_table(table, rows)
    return changed


def check_tables(crate, frozen_source=None):
    source = crate / "src"
    expected = {}
    for path in sorted(source.rglob("*.rs")):
        relative = path.relative_to(source).with_suffix("")
        names = {f"{relative.as_posix()}::{row[0]}" for row in list_functions(path.read_text(encoding="utf-8"), {})}
        expected.setdefault(relative.parts[0], set()).update(names)
    tests = {path.relative_to(crate).as_posix(): calls_of(path.read_text(encoding="utf-8")) for path in sorted((crate / "tests").glob("*.rs"))}
    problems = []
    for module, names in sorted(expected.items()):
        table = crate / "ported" / f"{module}.csv"
        rows = read_table(table) if table.exists() else []
        measured = measured_statuses(source, frozen_source, module) if frozen_source else {}
        listed = [row[0] for row in rows]
        problems += [f"{name}: no row in {table.name}" for name in sorted(names - set(listed))]
        problems += [f"{name}: in {table.name} but not in the code" for name in sorted(set(listed) - names)]
        problems += [f"{name}: two rows in {table.name}" for name in sorted({name for name in listed if listed.count(name) > 1})]
        for function, c_function, test, status in rows:
            called = called_in(tests, function)
            if status not in STATUSES:
                problems.append(f"{function}: status {status!r}")
            elif status != "unchecked" and measured.get(function, status) != status:
                problems.append(f"{function}: {status}, but its text is {measured[function]}")
            if test and test not in called:
                problems.append(f"{function}: {test} does not call it")
            if not test and called and function.count("::") == 1:
                problems.append(f"{function}: called in {sorted(called)[0]}, but its test is empty")
    return problems


def tree_hash(directory):
    digest = hashlib.sha256()
    count = 0
    for path in sorted(directory.rglob("*"), key=lambda item: item.relative_to(directory).as_posix()):
        if not path.is_file() or ".git" in path.relative_to(directory).parts:
            continue
        content = path.read_bytes().replace(b"\r\n", b"\n")
        name = path.relative_to(directory).as_posix()
        digest.update(f"{hashlib.sha256(content).hexdigest()}  {name}\n".encode())
        count += 1
    return {"files": count, "sha256": digest.hexdigest()}


def freeze(pairs, reference):
    record = json.loads(RECORD.read_text(encoding="utf-8"))
    for name, source in pairs:
        if name not in record:
            raise PortError(f"{name} is not in {RECORD.name}")
        measured = tree_hash(source)
        expected = {key: record[name].get(key) for key in measured}
        if expected != measured:
            raise PortError(f"{name}: {source} has {measured}, the record says {expected}")
        target = reference / name
        if target.exists():
            raise PortError(f"{target} exists")
        shutil.copytree(source, target, ignore=shutil.ignore_patterns(".git"))
        print(f"{name}: {measured['files']} files, {measured['sha256']}")


def verify(reference):
    record = json.loads(RECORD.read_text(encoding="utf-8"))
    failed = 0
    for name, expected in record.items():
        measured = tree_hash(reference / name)
        same = all(expected[key] == measured[key] for key in measured)
        print(f"{name}: {'same' if same else f'differs, found {measured}'}")
        failed += not same
    return failed


def main(argv=None):
    parser = argparse.ArgumentParser(description="Freeze the sources of the solver port and turn box3d-rust modules into fixed-point Rust without comments.")
    commands = parser.add_subparsers(dest="command", required=True)
    command = commands.add_parser("hash", help="print the hash of a source folder")
    command.add_argument("folder", type=Path)
    command = commands.add_parser("freeze", help="copy the sources to the reference folder after checking their hashes")
    command.add_argument("--box3d-rust", type=Path, required=True)
    command.add_argument("--fixed3d", type=Path, required=True)
    command.add_argument("--reference", type=Path, required=True)
    command = commands.add_parser("verify", help="check the frozen copies against sources.json")
    command.add_argument("--reference", type=Path, required=True)
    command = commands.add_parser("import", help="convert modules and list their functions as unchecked")
    command.add_argument("modules", nargs="+", help="a module such as distance, or one file of it such as joint/weld")
    command.add_argument("--reference", type=Path, required=True)
    command.add_argument("--out", type=Path, default=ROOT / "crates" / "tickora-solver" / "src")
    command.add_argument("--ported", type=Path, default=ROOT / "crates" / "tickora-solver" / "ported")
    command.add_argument("--force", action="store_true")
    command = commands.add_parser("check", help="compare the ported tables with the functions, the tests and, where the frozen sources are found, the texts")
    command.add_argument("--crate", type=Path, default=ROOT / "crates" / "tickora-solver")
    command.add_argument("--reference", type=Path, default=frozen_sources())
    command.add_argument("--correct", action="store_true", help="first write the status that the texts give into every checked row")
    args = parser.parse_args(argv)
    try:
        if args.command == "hash":
            print(json.dumps(tree_hash(args.folder)))
        elif args.command == "freeze":
            freeze([("box3d-rust-0.4.1", args.box3d_rust), ("fixed3d", args.fixed3d)], args.reference)
        elif args.command == "verify":
            return 1 if verify(args.reference) else 0
        elif args.command == "check":
            frozen_source = args.reference / "box3d-rust-0.4.1" / "src" if args.reference else None
            if frozen_source and not frozen_source.is_dir():
                raise PortError(f"no {frozen_source}")
            if args.correct and not frozen_source:
                raise PortError("the frozen sources are not on this machine")
            if args.correct:
                print(f"{correct_statuses(args.crate, frozen_source)} statuses corrected")
            problems = check_tables(args.crate, frozen_source)
            if not frozen_source:
                print("statuses not compared: the frozen sources are not on this machine")
            print("\n".join([*problems, f"{len(problems)} problems"]))
            return 1 if problems else 0
        else:
            import_modules(args.reference / "box3d-rust-0.4.1" / "src", args.reference / "fixed3d", args.out, args.ported, args.modules, args.force)
    except PortError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
