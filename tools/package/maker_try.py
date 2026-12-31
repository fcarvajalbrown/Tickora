import json
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import smoke

FROM_THE_GUIDE = [
    {"id": "door-aaaa", "kind": "door", "name": "Door", "at": [800, 300, 0], "turn": [0, 180, 0], "set": {"model": "meshes/door_leaf.glb", "leaves": "both", "width": 172, "height": 212, "locked": True, "key": "key-aaaa", "open_sound": "audio/door_open.wav", "shut_sound": "audio/door_close.wav"}},
    {"id": "key-aaaa", "kind": "key", "name": "Door key", "at": [650, 650, 5], "set": {"model": "meshes/things/key.glb", "label": "door key"}},
    {"id": "exit-aaaa", "kind": "exit", "name": "Way out", "at": [1140, 300, 100]},
    {"id": "creature-aaaa", "kind": "creature", "name": "Sleeper", "at": [120, 680, 0], "turn": [0, -45, 0], "set": {"asleep": True, "alert_sound": "audio/creature_alert.wav", "breath_sound": "audio/creature_breath.wav", "step_sound": "audio/creature_step_1.wav", "step_sound_2": "audio/creature_step_2.wav", "step_sound_3": "audio/creature_step_3.wav"}},
    {"id": "trigger-aaaa", "kind": "trigger", "name": "Around the key", "at": [650, 650, 100], "set": {"size": [300, 300, 200]}, "on": [{"when": "entered", "run": "darkness", "once": True}]},
]
SCRIPT = 'fn darkness(me, who) {\n    object("Light").put_out();\n    say("Something woke up.");\n}\n'


class Try:
    def __init__(self, archive, folder):
        self.smoke = smoke.Smoke(archive, Path(folder))
        self.game = self.smoke.game
        self.levels = self.game / "levels"
        self.wrong = []

    def play(self, label, *arguments, wanted_zero=None):
        before = smoke.snapshot(self.game)
        done = subprocess.run([str(self.smoke.program), *arguments], cwd=self.game, env=self.smoke.environment, capture_output=True, encoding="utf-8", errors="replace", timeout=900)
        made = sorted(set(smoke.snapshot(self.game)) - set(before))
        print(f"\n== {label}\n   {' '.join(arguments)}\n   exit {done.returncode}; new files in the game folder: {made}\n   stdout: {done.stdout[-2500:]!r}\n   stderr: {done.stderr[-2500:]!r}", flush=True)
        text = done.stdout + done.stderr
        if "panicked" in text or "RUST_BACKTRACE" in text:
            self.wrong.append(f"{label}: the program panicked")
        if wanted_zero is True and done.returncode != 0:
            self.wrong.append(f"{label}: ended with {done.returncode}")
        if wanted_zero is False and done.returncode == 0:
            self.wrong.append(f"{label}: went on as if nothing were wrong")
        return done

    def level(self, name):
        return json.loads((self.levels / f"{name}.level.json").read_text(encoding="utf-8"))

    def write(self, name, level):
        (self.levels / f"{name}.level.json").write_text(json.dumps(level, indent=2), encoding="utf-8")

    def run(self):
        headless = ("--headless", "--mute", "--ticks", "600")
        print(f"levels in the package: {sorted(p.name for p in self.levels.iterdir())}")
        self.play("the packaged game as it came", *headless, wanted_zero=True)

        copied = self.level("small_room")
        copied["name"] = "Flooded room"
        self.write("flooded_room", copied)
        (self.levels / "flooded_room.rhai").write_text((self.levels / "small_room.rhai").read_text(encoding="utf-8"), encoding="utf-8")
        self.play("a copy of a finished level under a new name", *headless, "--start", "flooded_room", wanted_zero=True)

        chapel = self.level("empty_room")
        chapel["name"] = "Chapel"
        chapel["objects"] += FROM_THE_GUIDE
        self.write("chapel", chapel)
        (self.levels / "chapel.rhai").write_text(SCRIPT, encoding="utf-8")
        self.play("the empty room with the guide's door, key, creature, way out and trigger", *headless, "--start", "chapel", wanted_zero=True)
        self.play("the same level drawn and timed", "--headless", "--mute", "--measure", "2", "--windowed-size", "640x360", "--start", "chapel", wanted_zero=True)

        project = json.loads((self.game / "tickora.json").read_text(encoding="utf-8"))
        project["first_level"] = "levels/chapel.level.json"
        project["name"] = "Drowned Chapel"
        (self.game / "tickora.json").write_text(json.dumps(project, indent=2), encoding="utf-8")
        self.play("the game now begins in the new level, by tickora.json alone", *headless, wanted_zero=True)

        (self.levels / "chapel.rhai").write_text("fn darkness(me, who) {\n    object(\"Light\").put_out(;\n}\n", encoding="utf-8")
        self.play("a script with a mistake in it", *headless, "--start", "chapel")
        (self.levels / "chapel.rhai").write_text("fn darkness(me, who) {\n    object(\"No such lamp\").put_out();\n}\n", encoding="utf-8")
        self.play("a script that names an object that is not there", *headless, "--start", "chapel")
        (self.levels / "chapel.rhai").write_text(SCRIPT, encoding="utf-8")

        whole = (self.levels / "chapel.level.json").read_text(encoding="utf-8")
        (self.levels / "chapel.level.json").write_text(whole[: len(whole) // 2], encoding="utf-8")
        self.play("a level file cut in half", *headless, "--start", "chapel", wanted_zero=False)

        unknown = json.loads(whole)
        unknown["objects"].append({"id": "waterfall-aaaa", "kind": "waterfall", "at": [100, 100, 0]})
        self.write("chapel", unknown)
        self.play("a level with a kind of object the engine does not have", *headless, "--start", "chapel")

        lost = json.loads(whole)
        lost["objects"] = [it for it in lost["objects"] if it["kind"] != "start"]
        self.write("chapel", lost)
        self.play("a level without a start", *headless, "--start", "chapel")

        missing = json.loads(whole)
        for it in missing["objects"]:
            if it["kind"] == "door":
                it["set"]["model"] = "meshes/no_such_door.glb"
                it["set"]["key"] = "key-zzzz"
        self.write("chapel", missing)
        self.play("a door whose model and key are not there", *headless, "--start", "chapel")

        self.play("a level that is not there", *headless, "--start", "nowhere", wanted_zero=False)
        return self.wrong


def main():
    with tempfile.TemporaryDirectory(prefix="tickora-maker-") as folder:
        wrong = Try(Path(sys.argv[1]), folder).run()
    print("\n".join(["", "WRONG:", *wrong]) if wrong else "\nnothing went wrong")
    return 1 if wrong else 0


if __name__ == "__main__":
    sys.exit(main())
