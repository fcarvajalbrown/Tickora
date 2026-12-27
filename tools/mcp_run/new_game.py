import argparse
import json
import tempfile
import time
import zipfile
import tarfile
from pathlib import Path

from mcp_run import Server

FUSE = {"label": "spare fuse", "text": "It may still work.", "model": "meshes/flask.glb"}
DREAD = {"label": "Dread", "moves": [{"while": "in_the_dark", "by": 0.5}]}


def shown(name, answer):
    text = json.dumps(answer)
    print(f"{name}: {text[:600]}{'...' if len(text) > 600 else ''}", flush=True)
    return answer


def edit_and_pack(server, name, jobs):
    shown("new project", server.call("tickora_new_project", name=name))
    shown("item", server.call("tickora_set_item", name="spare_fuse", set=FUSE))
    shown("meter", server.call("tickora_set_meter", name="dread", set=DREAD))
    placed = server.call("tickora_place_object", kind="item", at=[300, 300, 80], set={"item": "spare_fuse"})
    shown("place", placed)
    shown("save", server.call("tickora_save_project"))
    began = time.monotonic()
    while True:
        packed = server.call("tickora_package", jobs=jobs, wait_seconds=50)
        if packed["state"] == "done":
            shown(f"package after {time.monotonic() - began:.0f} s", packed)
            return packed["archive"], placed["object"]["id"]


def unpack(archive, folder):
    opened = zipfile.ZipFile(archive) if archive.endswith(".zip") else tarfile.open(archive)
    with opened:
        opened.extractall(folder)
    return next(path for path in Path(folder).iterdir() if path.is_dir())


def play(game, name, placed):
    level = json.loads((game / "tickora.json").read_text(encoding="utf-8"))["first_level"]
    for file, wanted in {level: placed, "items/spare_fuse.item.json": "spare fuse", "meters/dread.meter.json": "Dread"}.items():
        if wanted not in (game / file).read_text(encoding="utf-8"):
            raise SystemExit(f"{file} in the package does not hold {wanted}")
    program = next(path for path in game.iterdir() if path.stem == f"{name}-mcp")
    server = Server(str(program), name, game)
    try:
        shown("play", server.call("tickora_step", ticks=120))
        listed = server.call("tickora_list_components")
        shown("components", listed)
        picture = server.call("tickora_screenshot", width=640, height=360, path="played.png")
        shown("picture", picture)
    finally:
        server.close()


def main():
    parser = argparse.ArgumentParser(description="Walk the whole path of an agent through a built tool server: a new game, an item, a meter, a placed thing, saved, packed, unpacked and played by the server in the package. Needs Rust; the build takes minutes.")
    parser.add_argument("server", type=Path, help="a built tickora-mcp")
    parser.add_argument("--name", default="drowned-chapel")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        server = Server(str(args.server.resolve()), "arena", folder)
        try:
            archive, placed = edit_and_pack(server, args.name, args.jobs)
        finally:
            server.close()
        with tempfile.TemporaryDirectory() as unpacked:
            play(unpack(archive, unpacked), args.name, placed)
    print("the whole path worked")


if __name__ == "__main__":
    main()
