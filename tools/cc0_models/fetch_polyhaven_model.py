import argparse
import hashlib
import json
import sys
import urllib.request
from pathlib import Path, PurePosixPath

FILES = "https://api.polyhaven.com/files/{asset}"
INFO = "https://api.polyhaven.com/info/{asset}"
PAGE = "https://polyhaven.com/a/{asset}"
HOST = "https://dl.polyhaven.org/"
USER_AGENT = "asset-fetch"
MODEL = 2


def request(url):
    return urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": USER_AGENT}), timeout=120)


def ask(url):
    with request(url) as answer:
        return json.load(answer)


def keep(target, url, md5):
    if target.exists():
        if hashlib.md5(target.read_bytes()).hexdigest() != md5:
            raise ValueError(f"{target} is not the file the site describes; delete it to fetch it again")
        return
    with request(url) as answer:
        data = answer.read()
    if hashlib.md5(data).hexdigest() != md5:
        raise ValueError(f"{url} did not arrive as the site describes it")
    target.parent.mkdir(parents=True, exist_ok=True)
    part = target.with_name(target.name + ".part")
    part.write_bytes(data)
    part.replace(target)


def parts(asset, files, resolution):
    entry = files.get("gltf", {}).get(resolution, {}).get("gltf")
    if not entry:
        raise KeyError(f"{asset} has no {resolution} glTF")
    return {f"{asset}.gltf": entry, **entry.get("include", {})}


def safe(name):
    path = PurePosixPath(name)
    if path.is_absolute() or ".." in path.parts or "\\" in name or ":" in name:
        raise ValueError(f"{name!r} would leave the folder")
    return Path(*path.parts)


def fetch(asset, resolution, dest):
    info = ask(INFO.format(asset=asset))
    if info.get("type") != MODEL:
        raise KeyError(f"{asset} is not a Poly Haven model")
    wanted = parts(asset, ask(FILES.format(asset=asset)), resolution)
    folder = dest / asset
    names = {}
    for name, part in sorted(wanted.items()):
        if not part["url"].startswith(HOST):
            raise ValueError(f"{part['url']} is not on {HOST}")
        target = folder / safe(name)
        keep(target, part["url"], part["md5"])
        names[name] = hashlib.sha256(target.read_bytes()).hexdigest()
    record = {"asset": asset, "attribute": f"polyhaven-{resolution}-gltf", "page": PAGE.format(asset=asset), "licence": "CC0 1.0",
              "author": ", ".join(sorted(info.get("authors", {}))), "polycount": info.get("polycount"),
              "size_mm": info.get("dimensions"), "files": names}
    (folder / "source.json").write_text(json.dumps(record, indent=1) + "\n", encoding="utf-8", newline="\n")
    return record


def describe(asset):
    info, files = ask(INFO.format(asset=asset)), ask(FILES.format(asset=asset))
    sizes = {resolution: round(sum(part["size"] for part in parts(asset, files, resolution).values()) / 1e6, 1) for resolution in files.get("gltf", {})}
    return {"asset": asset, "polycount": info.get("polycount"), "size_cm": [round(value / 10) for value in info.get("dimensions", [])],
            "author": ", ".join(sorted(info.get("authors", {}))), "megabytes": sizes, "lods": info.get("lods")}


def main(argv=None):
    parser = argparse.ArgumentParser(description="Download CC0 models from Poly Haven as glTF, one folder per model, checked against the site's MD5 and recorded with page, author and SHA-256 in source.json. With --list, only say what each model weighs.")
    parser.add_argument("assets", nargs="+")
    parser.add_argument("--dest", type=Path, default=Path("work/models-in"))
    parser.add_argument("--resolution", default="1k")
    parser.add_argument("--list", action="store_true")
    args = parser.parse_args(argv)
    for asset in args.assets:
        if args.list:
            print(json.dumps(describe(asset)), flush=True)
        else:
            print(f"{asset}: {len(fetch(asset, args.resolution, args.dest)['files'])} files", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
