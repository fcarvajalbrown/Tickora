import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SERVER = ROOT / "work" / "mcp" / ("tickora-mine-mcp.exe" if os.name == "nt" else "tickora-mine-mcp")
MISSING = (
    "Tickora's tool server is not built in this folder yet. "
    'Run "python tools/mcp/install.py" once in the folder of the repository, then connect again.'
)
SERVER_ERROR = -32000


def refuse(asked, answers):
    for line in asked:
        try:
            number = json.loads(line).get("id")
        except (ValueError, AttributeError):
            continue
        if number is not None:
            error = {"code": SERVER_ERROR, "message": MISSING}
            print(json.dumps({"jsonrpc": "2.0", "id": number, "error": error}), file=answers, flush=True)


def main():
    if not SERVER.is_file():
        print(MISSING, file=sys.stderr, flush=True)
        if not sys.stdin.isatty():
            refuse(sys.stdin, sys.stdout)
        return 1
    command = [str(SERVER), *sys.argv[1:]]
    if os.name == "nt":
        return subprocess.run(command).returncode
    os.execv(command[0], command)


if __name__ == "__main__":
    sys.exit(main())
