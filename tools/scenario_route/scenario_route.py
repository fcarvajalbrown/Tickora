import argparse
import json
import math
from pathlib import Path

CM_A_TICK = 4
EYES_CM = 165
FULL_TURN = 36_000


def nearest_turn(wanted, now):
    return (wanted - now + FULL_TURN // 2) % FULL_TURN - FULL_TURN // 2


class Walk:
    def __init__(self, at, yaw, tick):
        self.at = at
        self.yaw = yaw
        self.pitch = 0
        self.tick = tick
        self.inputs = []

    def press(self, *inputs):
        self.inputs.append({"at": self.tick, "inputs": list(inputs)})
        self.tick += 1

    def turned(self, to, up=0.0):
        away = [to[0] - self.at[0], to[1] - self.at[1]]
        yaw = nearest_turn(round(math.degrees(math.atan2(away[1], away[0])) * 100), self.yaw)
        pitch = round(math.degrees(math.atan2(up, math.hypot(*away))) * 100) - self.pitch
        self.yaw += yaw
        self.pitch += pitch
        return {"type": "look", "yaw": yaw, "pitch": pitch}

    def go(self, *to):
        ticks = round(math.dist(self.at, to) / CM_A_TICK)
        self.press(self.turned(to), {"type": "move", "forward": 1, "right": 0})
        self.tick += ticks - 1
        self.press({"type": "move", "forward": 0, "right": 0})
        self.at = to

    def look_at(self, x, y, z):
        self.press(self.turned((x, y), z - EYES_CM))

    def use(self):
        self.press({"type": "use"})

    def wait(self, ticks):
        self.tick += ticks


def walked(route):
    walk = Walk(route["start"], route["yaw"], route["wait"])
    for name, *values in route["steps"]:
        getattr(walk, name)(*values)
    return walk


def written(scenario):
    members = []
    for name, value in scenario.items():
        if isinstance(value, list):
            lines = ",\n".join("    " + json.dumps(one, ensure_ascii=False) for one in value)
            members.append(f'  "{name}": [\n{lines}\n  ]')
        else:
            members.append(f'  "{name}": {json.dumps(value, ensure_ascii=False)}')
    return "{\n" + ",\n".join(members) + "\n}\n"


def main():
    parser = argparse.ArgumentParser(description="Write the inputs of a scenario from a route of places in cm.")
    parser.add_argument("route", type=Path, help='{"start": [x, y], "yaw": 15000, "wait": 60, "steps": [["go", x, y], ["look_at", x, y, z], ["use"], ["wait", ticks]]}')
    parser.add_argument("scenario", type=Path, help="gets the inputs of the route; every other line of it stays")
    args = parser.parse_args()
    walk = walked(json.loads(args.route.read_text(encoding="utf-8")))
    scenario = json.loads(args.scenario.read_text(encoding="utf-8"))
    scenario["inputs"] = walk.inputs
    args.scenario.write_text(written(scenario), encoding="utf-8", newline="\n")
    print(f"{len(walk.inputs)} inputs, the last at tick {walk.inputs[-1]['at']}")


if __name__ == "__main__":
    main()
