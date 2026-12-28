"""Run a test program only when it belongs to one of the parts in TICKORA_TEST_PARTS.

Cargo starts it as the runner of its test programs.
usage: run_part.py PROGRAM [ARGUMENT ...]
"""

import os
import re
import subprocess
import sys
from pathlib import Path

PARTS = {
    "dream": {
        "tickora-mine-mcp/dream",
        "tickora-mine-mcp/through",
        "tickora-mine/cost",
        "tickora-mine/drawing",
        "tickora-mine/events",
    },
    "scenarios": {"tickora-mine-mcp/scenario", "tickora-editor/look", "tickora-mcp/scenario"},
    "editor": {
        "tickora-editor/select",
        "tickora-mine-mcp/playtest",
        "coal-mine/graphics",
        "tickora-mine/tickora_mine",
        "tickora-level/sample",
    },
    "renderer": {
        "tickora-render/tickora_render",
        "tickora-render/frame_cost",
        "tickora-render/inspect",
        "tickora-render/many_renderers",
        "tickora-render/shared_device",
        "tickora-render/ssao",
        "tickora-render/stains",
    },
}
REST = "rest"
TEST_PROGRAM = re.compile(r"(.+)-[0-9a-f]{16}")


def part_of(name):
    return next((part for part, names in PARTS.items() if name in names), REST)


def wanted_parts(text):
    parts = text.split()
    if not parts or not set(parts) <= {*PARTS, REST}:
        sys.exit(f"TICKORA_TEST_PARTS is {text!r}, and the parts are {', '.join([*PARTS, REST])}")
    return parts


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    parts = wanted_parts(os.environ.get("TICKORA_TEST_PARTS", ""))
    if found := TEST_PROGRAM.fullmatch(Path(sys.argv[1]).stem):
        name = f"{os.environ['CARGO_PKG_NAME']}/{found[1]}"
        if (part := part_of(name)) not in parts:
            print(f"{name} runs in the part {part}", flush=True)
            return 0
    environment = {k: v for k, v in os.environ.items() if not (k.startswith("CARGO_TARGET_") and k.endswith("_RUNNER"))}
    code = subprocess.run(sys.argv[1:], env=environment).returncode
    if 0 <= code < 256:
        return code
    print(f"{sys.argv[1]} ended with {code} ({code & 0xFFFFFFFF:#010x})", file=sys.stderr, flush=True)
    return 1


if __name__ == "__main__":
    sys.exit(main())
