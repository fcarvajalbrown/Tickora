import argparse
import json
import math
import subprocess
import sys
from pathlib import Path

TICKS_PER_SECOND = 60
MOST_LOOK = 36_000


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Play a game without a window from a list of what a person does, with looks that ease in and out and steps that go where they are sent, and write the run as a scenario that film.py can film.")
    parser.add_argument("program", type=Path, help="the game's program that answers a coding agent and runs scenarios")
    parser.add_argument("acts", type=Path, help="JSON with host, seed, start and acts; docs/design/film.md lists the acts")
    parser.add_argument("--out", type=Path, required=True, help="the scenario to write")
    return parser.parse_args(argv)


class Game:
    def __init__(self, program, host):
        self.process = subprocess.Popen([str(program), "--host", host], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        self.asked = 0
        self.ask("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "film", "version": "1"}})

    def ask(self, method, params):
        self.asked += 1
        self.process.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.asked, "method": method, "params": params}) + "\n")
        self.process.stdin.flush()
        line = self.process.stdout.readline()
        if not line:
            raise SystemExit("the game's program ended before it answered")
        reply = json.loads(line)
        if "error" in reply:
            raise SystemExit(f"the game refused {params}: {reply['error']['message']}")
        return reply["result"]

    def call(self, tool, **arguments):
        result = self.ask("tools/call", {"name": tool, "arguments": arguments})
        if result.get("isError"):
            raise SystemExit(f"the game refused {tool} {arguments}: {result['content']}")
        return result["structuredContent"]

    def fields(self, index):
        components = self.call("tickora_get_entity", index=index, generation=0)["components"]
        return {f"{part['name']}.{name}": value for part in components for name, value in part["fields"].items()}

    def close(self):
        self.process.stdin.close()
        self.process.wait()


def eased(share):
    return share * share * share * (share * (share * 6 - 15) + 10)


def nearest_turn(degrees):
    return (degrees + 180) % 360 - 180


class Person:
    def __init__(self, game, player):
        self.game = game
        self.player = player
        self.tick = 0
        self.pitch = 0
        self.batches = []
        self.told = []
        self.walking = (0, 0)

    def step(self, inputs):
        if inputs:
            self.batches.append({"at": self.tick, "inputs": inputs})
        self.game.call("tickora_step", ticks=1, inputs=inputs)
        self.tick += 1

    def place(self):
        fields = self.game.fields(self.player)
        return fields["listener.x"], fields["listener.y"], fields["listener.z"], fields["listener.yaw"]

    def move(self, forward, right):
        if self.walking == (forward, right):
            return []
        self.walking = (forward, right)
        return [{"type": "move", "forward": forward, "right": right}]

    def look(self, yaw, pitch):
        parts = [round(yaw * 100), round(pitch * 100)]
        self.pitch += parts[1] / 100
        return [{"type": "look", "yaw": parts[0], "pitch": parts[1]}] if any(parts) else []

    def turn(self, yaw, pitch, seconds):
        ticks = max(1, round(seconds * TICKS_PER_SECOND))
        done = [0, 0]
        for tick in range(1, ticks + 1):
            share = eased(tick / ticks)
            now = [round(yaw * share, 2), round(pitch * share, 2)]
            self.step(self.look(now[0] - done[0], now[1] - done[1]))
            done = now

    def toward(self, target):
        x, y, z, yaw = self.place()
        across = math.hypot(target[0] - x, target[1] - y)
        heading = math.degrees(math.atan2(target[1] - y, target[0] - x))
        pitch = math.degrees(math.atan2(target[2] - z, across)) if len(target) > 2 else None
        return nearest_turn(heading - yaw), pitch, across

    def face(self, target, seconds):
        if isinstance(target, dict):
            at = self.game.fields(target["entity"])
            target = [at["location.x"], at["location.y"], at["location.z"] + target.get("up", 100)]
        yaw, pitch, _ = self.toward(target)
        rise = pitch - self.pitch if pitch is not None else 0
        self.turn(yaw, rise, seconds or 0.35 + (abs(yaw) + abs(rise)) / 130)

    def walk_to(self, target, within, pitch, at_most):
        yaw, _, _ = self.toward(target)
        if abs(yaw) > 50:
            self.step(self.move(0, 0))
            self.turn(yaw * 0.75, 0, 0.3 + abs(yaw) / 170)
        speed = 0.0
        for _ in range(round(at_most * TICKS_PER_SECOND)):
            yaw, _, across = self.toward(target)
            if across <= within:
                return
            wanted = max(-3.0, min(3.0, yaw * 0.09)) if across > 25 else 0.0
            speed += max(-0.25, min(0.25, wanted - speed))
            sway = 0.035 * math.sin(self.tick / 23) + 0.02 * math.sin(self.tick / 9.1)
            rise = max(-0.7, min(0.7, (pitch - self.pitch) * 0.05))
            self.step(self.move(1, 0) + self.look(speed + sway, rise + sway * 0.6))
        raise SystemExit(f"tick {self.tick}: {target} was not reached in {at_most} s, the player stands at {self.place()}")

    def wait(self, seconds):
        for _ in range(round(seconds * TICKS_PER_SECOND)):
            drift = 0.03 * math.sin(self.tick / 31) + 0.02 * math.sin(self.tick / 12.7)
            self.step(self.look(drift, drift * 0.5) if self.tick % 2 else [])

    def until(self, asked):
        for _ in range(round(asked["at_most"] * TICKS_PER_SECOND)):
            value = self.game.fields(asked["entity"]).get(asked.get("field"))
            if "is" in asked and value == asked["is"]:
                return
            if "below" in asked and value is not None and value < asked["below"]:
                return
            if "near" in asked and self.distance_to(asked["entity"]) < asked["near"]:
                return
            if "beyond" in asked and self.distance_to(asked["entity"]) > asked["beyond"]:
                return
            self.wait(1 / TICKS_PER_SECOND)
        print(f"tick {self.tick}: {asked} did not come in {asked['at_most']} s", file=sys.stderr)

    def distance_to(self, entity):
        x, y, _, _ = self.place()
        other = self.game.fields(entity)
        return math.hypot(other["location.x"] - x, other["location.y"] - y)

    def do(self, act):
        began = self.tick
        if "walk_to" in act:
            if act.get("run"):
                self.step([{"type": "run", "on": True}])
            self.walk_to(act["walk_to"], act.get("within", 35), act.get("pitch", -4), act.get("at_most", 40))
            if act.get("run"):
                self.step([{"type": "run", "on": False}])
            if not act.get("goes_on"):
                self.step(self.move(0, 0))
        elif "face" in act:
            self.face(act["face"], act.get("seconds"))
        elif "turn" in act:
            self.turn(act["turn"][0], act["turn"][1], act.get("seconds", 0.8))
        elif "wait" in act:
            self.wait(act["wait"])
        elif "press" in act:
            self.step([{"type": act["press"]} if isinstance(act["press"], str) else act["press"]])
        elif "step" in act:
            self.step(self.move(*act["step"]))
            self.wait(act["seconds"])
            self.step(self.move(0, 0))
        elif "until" in act:
            self.until(act["until"])
        else:
            raise SystemExit(f"unknown act {act}")
        self.told.append((began, act))


def main(argv=None):
    args = parse_args(argv)
    asked = json.loads(args.acts.read_text(encoding="utf-8"))
    game = Game(args.program, asked["host"])
    game.call("tickora_reset", seed=asked["seed"], **({"start": asked["start"]} if "start" in asked else {}))
    person = Person(game, asked.get("player", 0))
    for act in asked["acts"]:
        person.do(act)
    state = game.call("tickora_state_hash")["state_hash"]
    game.close()
    scenario = {key: asked[key] for key in ("name", "host", "seed", "start") if key in asked}
    scenario |= {"inputs": person.batches, "run_to": person.tick, "expect": [{"at": person.tick, "state_hash": str(state)}]}
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(scenario, separators=(",", ":")) + "\n", encoding="utf-8", newline="\n")
    for began, act in person.told:
        print(f"{began / TICKS_PER_SECOND:7.2f} s  {json.dumps(act)}")
    print(f"{args.out}: {person.tick / TICKS_PER_SECOND:.1f} s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
