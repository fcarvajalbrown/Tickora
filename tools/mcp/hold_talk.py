import argparse
import json
import shutil
import subprocess
import sys
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROTOCOL = "2025-11-25"
STEP = {"name": "tickora_step", "arguments": {"ticks": 60}}


class TalkError(Exception):
    pass


class Client:
    def __init__(self, folder, name, seconds):
        entry = json.loads((folder / ".mcp.json").read_text(encoding="utf-8"))["mcpServers"][name]
        program = shutil.which(entry["command"]) or entry["command"]
        self.server = subprocess.Popen([program, *entry["args"]], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, encoding="utf-8")
        self.limit = threading.Timer(seconds, self.server.kill)
        self.limit.start()
        self.asked = 0

    def send(self, message):
        self.server.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.server.stdin.flush()

    def ask(self, method, **params):
        self.asked += 1
        self.send({"id": self.asked, "method": method, "params": params})
        for line in self.server.stdout:
            answer = json.loads(line)
            if answer.get("id") == self.asked:
                break
        else:
            raise TalkError(f"the connection closed before an answer to {method}")
        if "error" in answer:
            raise TalkError(answer["error"]["message"])
        return answer["result"]

    def close(self):
        said = self.server.communicate()[1]
        self.limit.cancel()
        return self.server.returncode, said


def talk(folder, name="tickora", seconds=60):
    client = Client(folder, name, seconds)
    try:
        hello = client.ask("initialize", protocolVersion=PROTOCOL, capabilities={}, clientInfo={"name": "check", "version": "1"})
        yield f"open: {hello['serverInfo']['name']} {hello['serverInfo']['version']}, protocol {hello['protocolVersion']}"
        client.send({"method": "notifications/initialized"})
        tools = client.ask("tools/list")["tools"]
        yield f"tools: {len(tools)}, from {tools[0]['name']} to {tools[-1]['name']}"
        done = client.ask("tools/call", **STEP)
        if done.get("isError"):
            raise TalkError(done["content"][0]["text"])
        yield f"call {STEP['name']}: {json.dumps(done['structuredContent'])}"
    finally:
        code, _ = client.close()
    if code:
        raise TalkError(f"the server ended with {code}")
    yield "close: the server ended with 0"


def main():
    parser = argparse.ArgumentParser(description="Start the server of .mcp.json as a client does, list its tools, call one and close it.")
    parser.add_argument("--folder", type=Path, default=ROOT, help="folder with the .mcp.json, where a client would start")
    parser.add_argument("--server", default="tickora", help="name of the entry")
    options = parser.parse_args()
    try:
        for line in talk(options.folder.resolve(), options.server):
            print(line, flush=True)
    except (TalkError, OSError) as error:
        print(f"FAILED: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
