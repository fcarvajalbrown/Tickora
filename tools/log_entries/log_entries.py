import argparse
import subprocess
import sys
from collections import Counter
from pathlib import Path


def is_rule_line(cells):
    return all(cell and set(cell) <= set("-: ") for cell in cells)


def cells_of(line):
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def entries_of(text):
    entries = []
    paragraph = []

    def close():
        if paragraph:
            entries.append(" ".join(paragraph))
            paragraph.clear()

    for line in text.splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("#"):
            close()
            continue
        if stripped.startswith("|"):
            close()
            if is_rule_line(cells_of(stripped)):
                entries.pop()
            else:
                entries.append(stripped)
            continue
        if stripped.startswith("- "):
            close()
        paragraph.append(stripped)
    close()
    return entries


def doubles_in(entries):
    return {entry: count for entry, count in Counter(entries).items() if count > 1}


def questions_asked_twice(entries):
    questions = Counter(cells_of(entry)[0] for entry in entries if entry.startswith("|"))
    return sorted(question for question, count in questions.items() if count > 1)


def lost_and_new(before, after):
    kept = Counter(before), Counter(after)
    lost = [entry for entry in kept[0] if entry not in kept[1]]
    new = [entry for entry in kept[1] if entry not in kept[0]]
    return lost, new


def text_at(revision, path):
    shown = subprocess.run(
        ["git", "show", f"{revision}:./{path.name}"],
        cwd=path.resolve().parent,
        capture_output=True,
        check=True,
    )
    return shown.stdout.decode("utf-8")


def main(arguments=None):
    parser = argparse.ArgumentParser(
        description="List exact doubles in a log and compare its entries with an older revision."
    )
    parser.add_argument("log", type=Path)
    parser.add_argument("--before", default="HEAD", metavar="REVISION")
    options = parser.parse_args(arguments)

    before = entries_of(text_at(options.before, options.log))
    after = entries_of(options.log.read_text(encoding="utf-8"))
    lost, new = lost_and_new(before, after)

    print(f"entries before: {len(before)}, different ones: {len(set(before))}")
    print(f"entries after: {len(after)}, different ones: {len(set(after))}")
    for entry, count in doubles_in(after).items():
        print(f"double, {count} times: {entry[:160]}")
    for question in questions_asked_twice(after):
        print(f"same first cell, compare by eye: {question[:160]}")
    for entry in lost:
        print(f"lost: {entry[:160]}")
    for entry in new:
        print(f"new: {entry[:160]}")
    print(f"lost: {len(lost)}, new: {len(new)}")
    return 1 if lost or new else 0


if __name__ == "__main__":
    sys.exit(main())
