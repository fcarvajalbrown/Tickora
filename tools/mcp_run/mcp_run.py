import argparse
import json
import subprocess
from pathlib import Path

MONSTER = 1
A_SECOND = 60


def steps_until(entries, tick):
    now = 0
    calls = []
    for entry in entries:
        if entry["at"] >= tick:
            break
        if entry["at"] > now:
            calls.append({"ticks": entry["at"] - now})
        calls.append({"ticks": 1, "inputs": entry["inputs"]})
        now = entry["at"] + 1
    if tick > now:
        calls.append({"ticks": tick - now})
    return calls


class Server:
    def __init__(self, program, host, folder):
        self.process = subprocess.Popen([program, "--host", host], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8")
        self.number = 0
        hello = {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "mcp_run", "version": "1"}}
        self.ask("initialize", hello)
        self.send({"method": "notifications/initialized"})

    def send(self, message):
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.process.stdin.flush()

    def ask(self, method, params):
        self.number += 1
        self.send({"id": self.number, "method": method, "params": params})
        answer = json.loads(self.process.stdout.readline())
        if "error" in answer or answer["result"].get("isError"):
            raise SystemExit(json.dumps(answer))
        return answer["result"]

    def call(self, name, /, **arguments):
        answer = self.ask("tools/call", {"name": name, "arguments": arguments})
        return json.loads(next(part["text"] for part in answer["content"] if part["type"] == "text"))

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=30)


def play(server, scenario, tick):
    server.call("tickora_reset", seed=scenario["seed"], start=scenario.get("start", "surface"))
    for step in steps_until(scenario["inputs"], tick):
        last = server.call("tickora_step", **step)
    told = {"step": last, "monster": server.call("tickora_get_entity", index=MONSTER, generation=0), "player": server.call("tickora_get_entity", index=0, generation=0)}
    told["screenshot"] = server.call("tickora_screenshot", width=1280, height=720, path=f"run-{tick}.png")
    told["listen"] = server.call("tickora_listen", **{"from": max(0, tick - A_SECOND), "to": tick})
    told["export"] = server.call("tickora_export_scenario", path=f"run-{tick}.json")
    told["proof"] = server.call("tickora_run_scenario", path=f"run-{tick}.json")
    return told


def main():
    parser = argparse.ArgumentParser(description="Play a scenario's inputs through the tool server to a tick, and print what the server answers there: monster, picture, last second of sound and proof")
    parser.add_argument("server", type=Path)
    parser.add_argument("scenario", type=Path)
    parser.add_argument("tick", type=int)
    parser.add_argument("--host", default="mine")
    parser.add_argument("--out", type=Path, default=Path("work/mcp_run"))
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    server = Server(str(args.server.resolve()), args.host, args.out)
    try:
        told = play(server, json.loads(args.scenario.read_text(encoding="utf-8")), args.tick)
    finally:
        server.close()
    print(json.dumps(told, indent=1))


if __name__ == "__main__":
    main()
