import argparse
import hashlib
import json
import os
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
VIEWS = ROOT / "specs" / "mine" / "look" / "views.json"
MINE = ROOT / "target" / "release" / "examples" / ("mine_shot.exe" if os.name == "nt" else "mine_shot")
MADE_BY = "made_by.txt"
UNFINISHED = "unfinished"


def orders(plan: dict, size: str = "size") -> dict[str, list[str]]:
    size = "x".join(str(side) for side in plan[size])
    creature = [str(part) for part in plan["creature_away"]]
    found = {}
    for view in plan["views"] + plan["pair_views"]:
        place = [str(view[key]) for key in ("row", "column", "yaw", "pitch")]
        found[view["name"]] = ["--size", size, view["name"], *place, view["light"], *creature]
    return found


def maker(mine: Path, wanted: dict[str, list[str]]) -> str:
    program = hashlib.sha256(mine.read_bytes()).hexdigest()
    cameras = hashlib.sha256(json.dumps(wanted).encode()).hexdigest()
    return f"mine_shot {program}\ncameras {cameras}\n"


def draw(
    mine: Path, out: Path, plan: dict, size: str = "size", adapter: str = "hardware"
) -> list[str]:
    if not mine.is_file():
        raise SystemExit(
            f"{mine} is not there: cargo build --release -p tickora-mine --example mine_shot"
        )
    wanted = orders(plan, size)
    made_by = maker(mine, wanted)
    out.mkdir(parents=True, exist_ok=True)
    note = out / MADE_BY
    if note.exists() and note.read_text(encoding="utf-8") != made_by:
        raise SystemExit(f"{out} holds pictures of another build or other cameras: name a new folder")
    note.write_text(made_by, encoding="utf-8")
    unfinished = out / UNFINISHED
    unfinished.mkdir(exist_ok=True)
    env = dict(os.environ, TICKORA_ADAPTER=adapter)
    drawn = []
    for name, order in wanted.items():
        picture = f"{name}.png"
        if (out / picture).exists():
            continue
        result = subprocess.run([str(mine), "--out", str(unfinished), *order], env=env)
        if result.returncode != 0:
            raise SystemExit(f"{name} was not drawn, mine_shot ended with {result.returncode}")
        os.replace(unfinished / picture, out / picture)
        drawn.append(name)
    unfinished.rmdir()
    return drawn


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Draw every fixed view of the mine into a folder, one after another and without a window. The same command goes on where it stopped."
    )
    parser.add_argument("out", type=Path)
    parser.add_argument("--mine", type=Path, default=MINE, help="the mine_shot program of another branch")
    parser.add_argument("--small", action="store_true", help="960x540 in place of 1920x1080")
    parser.add_argument(
        "--adapter",
        choices=("hardware", "software"),
        default="hardware",
        help="software draws without a graphics card, as the build computers do",
    )
    arguments = parser.parse_args()
    plan = json.loads(VIEWS.read_text(encoding="utf-8"))
    size = "small_size" if arguments.small else "size"
    drawn = draw(arguments.mine.resolve(), arguments.out.resolve(), plan, size, arguments.adapter)
    print(f"{len(drawn)} drawn, {len(orders(plan))} in {arguments.out}")


if __name__ == "__main__":
    main()
