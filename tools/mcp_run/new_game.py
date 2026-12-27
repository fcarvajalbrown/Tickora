import argparse
import json
import tarfile
import tempfile
import time
import zipfile
from pathlib import Path

from mcp_run import Server

FUSE = {"label": "spare fuse", "text": "It may still work.", "model": "meshes/flask.glb"}
DREAD = {"label": "Dread", "moves": [{"while": "always", "by": 0.5}]}
ROOM = "small_room"
AT_THE_FEET = [150, 400, 5]
LOOK_DOWN = {"type": "look", "yaw": 0, "pitch": -8900}


def shown(name, answer):
    text = json.dumps(answer)
    print(f"{name}: {text[:600]}{'...' if len(text) > 600 else ''}", flush=True)
    return answer


def edit_and_pack(server, name, jobs):
    shown("new project", server.call("tickora_new_project", name=name))
    shown("item", server.call("tickora_set_item", name="spare_fuse", set=FUSE))
    shown("meter", server.call("tickora_set_meter", name="dread", set=DREAD))
    placed = server.call("tickora_place_object", level=f"levels/{ROOM}.level.json", kind="item", at=AT_THE_FEET, set={"item": "spare_fuse"})
    shown("place", placed)
    shown("save", server.call("tickora_save_project"))
    began = time.monotonic()
    while True:
        packed = server.call("tickora_package", jobs=jobs, wait_seconds=50)
        if packed["state"] == "done":
            shown(f"package after {time.monotonic() - began:.0f} s", packed)
            return packed["archive"]


def unpack(archive, folder):
    opened = zipfile.ZipFile(archive) if archive.endswith(".zip") else tarfile.open(archive)
    with opened:
        opened.extractall(folder)
    return next(path for path in Path(folder).iterdir() if path.is_dir())


def player(server):
    parts = server.call("tickora_get_entity", index=0, generation=0)["components"]
    return shown("player", [part for part in parts if part["name"] in ("pack", "meters")])


def play(game, name):
    program = next(path for path in game.iterdir() if path.stem == f"{name}-mcp")
    server = Server(str(program), name, game)
    try:
        shown("start", server.call("tickora_reset", seed=1, start=ROOM))
        server.call("tickora_step", ticks=60)
        server.call("tickora_step", inputs=[LOOK_DOWN])
        shown("picture", server.call("tickora_screenshot", width=640, height=360, path="played.png"))
        server.call("tickora_step", inputs=[{"type": "use"}])
        server.call("tickora_step", ticks=60)
        told = json.dumps(player(server))
    finally:
        server.close()
    for wanted in ("spare_fuse", "dread"):
        if wanted not in told:
            raise SystemExit(f"the player does not have {wanted}")


def main():
    parser = argparse.ArgumentParser(description="Walk the whole path of an agent through a built tool server: a new game, an item, a meter, a placed thing, saved, packed, unpacked and played by the server in the package, until the player carries the item. Needs Rust; the build takes minutes.")
    parser.add_argument("server", type=Path, help="a built tickora-mcp")
    parser.add_argument("--name", default="drowned-chapel")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        server = Server(str(args.server.resolve()), "arena", folder)
        try:
            archive = edit_and_pack(server, args.name, args.jobs)
        finally:
            server.close()
        with tempfile.TemporaryDirectory() as unpacked:
            play(unpack(archive, unpacked), args.name)
    print("the whole path worked")


if __name__ == "__main__":
    main()
