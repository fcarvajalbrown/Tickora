import argparse
import subprocess
import sys


def run(repo, *words, data=None):
    done = subprocess.run(["git", "-C", repo, *words], input=data, capture_output=True)
    if done.returncode:
        raise SystemExit(done.stderr.decode("utf-8", "replace"))
    return done.stdout


def kept_out(path, left_out):
    return any(path == name or path.startswith(name.rstrip("/") + "/") for name in left_out)


def changed_path(line):
    words = line.decode("utf-8", "replace").split(" ", 3 if line.startswith(b"M ") else 1)
    return words[-1].strip('"')


class Stream:
    def __init__(self, data):
        self.data = data
        self.at = 0

    def line(self):
        end = self.data.index(b"\n", self.at) + 1
        line = self.data[self.at:end]
        self.at = end
        return line

    def peek(self):
        end = self.data.find(b"\n", self.at)
        return self.data[self.at:end + 1] if end >= 0 else b""

    def block(self, header):
        size = int(header.split()[1])
        block = self.data[self.at:self.at + size]
        self.at += size
        return block


def filtered(data, left_out):
    stream = Stream(data)
    out = []
    moved = {}
    counts = {"kept": 0, "dropped": 0}
    while stream.at < len(data):
        line = stream.line()
        if line.startswith(b"commit "):
            commit(stream, line, left_out, out, moved, counts)
        elif line.startswith(b"from "):
            out.append(b"from " + follow(moved, line[5:].strip()) + b"\n")
        elif line.strip():
            out.append(line)
    return b"".join(out), counts


def follow(moved, name):
    while name in moved:
        name = moved[name]
    return name


def commit(stream, first, left_out, out, moved, counts):
    head = [first]
    mark = None
    parents = []
    changes = []
    lost = False
    while True:
        line = stream.peek()
        if line.startswith(b"mark "):
            mark = stream.line()[5:].strip()
            head.append(b"mark " + mark + b"\n")
        elif line.startswith((b"author ", b"committer ", b"encoding ", b"original-oid ")):
            head.append(stream.line())
        elif line.startswith(b"data "):
            header = stream.line()
            head.append(header + stream.block(header))
        elif line.startswith((b"from ", b"merge ")):
            parent = follow(moved, stream.line().split(b" ", 1)[1].strip())
            if parent not in parents:
                parents.append(parent)
        elif line.startswith((b"M ", b"D ")):
            line = stream.line()
            if kept_out(changed_path(line[:-1]), left_out):
                lost = True
            else:
                changes.append(line)
        elif line.startswith((b"R ", b"C ", b"N ", b"deleteall")):
            raise SystemExit("this line of the history is not understood: " + repr(line))
        else:
            break
    if mark and lost and not changes and len(parents) == 1:
        moved[mark] = parents[0]
        counts["dropped"] += 1
        return
    counts["kept"] += 1
    out.extend(head)
    for index, parent in enumerate(parents):
        out.append((b"from " if index == 0 else b"merge ") + parent + b"\n")
    out.extend(changes)
    out.append(b"\n")


def clean(repo, base, target, left_out):
    exported = run(
        repo, "-c", "core.quotepath=false", "fast-export", "--no-data", "--reference-excluded-parents",
        "--signed-tags=strip", "--reencode=yes", "--refspec=refs/clean/source:refs/heads/" + target,
        "refs/clean/source", "^" + base,
    )
    data, counts = filtered(exported, left_out)
    run(repo, "fast-import", "--quiet", "--force", data=data)
    return counts


def main():
    words = argparse.ArgumentParser(description="Make a branch with the same history, without some files")
    words.add_argument("source")
    words.add_argument("target")
    words.add_argument("--base", default="origin/main")
    words.add_argument("--without", action="append", required=True)
    words.add_argument("--repo", default=".")
    given = words.parse_args()
    if run(given.repo, "branch", "--list", given.target).strip():
        raise SystemExit("the branch " + given.target + " is there already")
    source = run(given.repo, "rev-parse", given.source + "^{commit}").decode().strip()
    run(given.repo, "update-ref", "refs/clean/source", source)
    try:
        counts = clean(given.repo, given.base, given.target, given.without)
    finally:
        run(given.repo, "update-ref", "-d", "refs/clean/source")
    print(f"{given.target}: {counts['kept']} commits kept, {counts['dropped']} left out")


if __name__ == "__main__":
    sys.exit(main())
