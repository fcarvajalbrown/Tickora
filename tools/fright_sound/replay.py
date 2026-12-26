import argparse
import json
import subprocess
from pathlib import Path


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Replay a saved session in a packaged game without a window or a sound, and write the mix the player heard as a WAV with the list of every sound that started.")
    parser.add_argument("program", type=Path, help="the game's -mcp program, of the same build the session was played on")
    parser.add_argument("session", type=Path, help="a copy of the .tkil, with its .txt beside it")
    return parser.parse_args(argv)


class Game:
    def __init__(self, program, folder):
        self.process = subprocess.Popen([str(program.resolve())], cwd=folder, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
        self.asked = 0
        self.ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "replay", "version": "1"}})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def send(self, message):
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()

    def ask(self, method, params):
        self.asked += 1
        self.send({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params})
        for line in self.process.stdout:
            answer = json.loads(line)
            if answer.get("id") == self.asked:
                return answer
        raise SystemExit("the game ended before it answered")

    def call(self, tool, **arguments):
        result = self.ask("tools/call", {"name": tool, "arguments": arguments})["result"]
        if result.get("isError"):
            raise SystemExit(result["content"][0]["text"])
        return result["structuredContent"]

    def close(self):
        self.process.stdin.close()
        self.process.wait()


def main(argv=None):
    args = parse_args(argv)
    game = Game(args.program, args.session.resolve().parent)
    try:
        loaded = game.call("tickora_load_session", path=args.session.name)
        print(f"{loaded['tick']} ticks, the same as recorded: {loaded['matches_recorded']}")
        heard = game.call("tickora_listen", path=args.session.with_suffix(".wav").name)
        args.session.with_suffix(".json").write_text(json.dumps(heard), encoding="utf-8")
    finally:
        game.close()


if __name__ == "__main__":
    main()
