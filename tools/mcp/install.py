import argparse
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ENDING = ".exe" if os.name == "nt" else ""


def target_folder():
    given = os.environ.get("CARGO_TARGET_DIR")
    return Path(given) if given else ROOT / "target"


def main():
    parser = argparse.ArgumentParser(
        description="Build an MCP server of Tickora and copy it to work/mcp, where .mcp.json starts it."
    )
    parser.add_argument("--package", default="tickora-mine-mcp")
    parser.add_argument("--no-build", action="store_true", help="copy what is already built")
    parser.add_argument("--no-doctor", action="store_true", help="do not run the copy's doctor")
    options = parser.parse_args()

    if not options.no_build:
        build = ["cargo", "build", "--release", "-p", options.package]
        if subprocess.run(build, cwd=ROOT).returncode != 0:
            sys.exit("the build failed, so nothing was copied")

    name = options.package + ENDING
    built = target_folder() / "release" / name
    if not built.is_file():
        sys.exit(f"{built} is not there; build it first")
    folder = ROOT / "work" / "mcp"
    folder.mkdir(parents=True, exist_ok=True)
    copy = folder / name
    try:
        shutil.copy2(built, copy)
    except PermissionError:
        sys.exit(f"{copy} is in use: disconnect the server in the client, then run this again")
    print(f"copied to {copy}")

    if not options.no_doctor:
        sys.exit(subprocess.run([str(copy), "doctor"], cwd=ROOT).returncode)


if __name__ == "__main__":
    main()
