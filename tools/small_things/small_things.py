import argparse
import hashlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import key
import lamps
import paper

MAKERS = {"key": key.build, "note": paper.build, "save_lantern": lamps.lantern, "hanging_lamp": lamps.hanging_lamp}


def check(models, sources):
    for model in models:
        for name, wanted in model["files"].items():
            path = sources / model["asset"] / name
            if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != wanted:
                raise SystemExit(f"{path} is missing or not the file cc0_models.json lists; fetch it with tools/cc0_models/fetch_polyhaven_model.py")


def main(argv=None):
    parser = argparse.ArgumentParser(description="Make the small things a player meets at arm's length: a key and a note from nothing but CC0 surfaces, a lantern and a hanging lamp from CC0 models with fewer triangles and smaller pictures. Writes GLBs, pictures and material files, each into a folder things.")
    parser.add_argument("--spec", type=Path, required=True, help="things.json: triangles, picture size and sources of each thing")
    parser.add_argument("--sources", type=Path, required=True, help="folder with the downloaded models and surfaces, one folder each")
    parser.add_argument("--out", type=Path, required=True, help="assets folder of the game")
    parser.add_argument("--only", nargs="*", choices=sorted(MAKERS))
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    check(json.loads(args.spec.with_name("cc0_models.json").read_text(encoding="utf-8")), args.sources)
    for name, entry in spec.items():
        if not args.only or name in args.only:
            MAKERS[name](entry, args.sources, args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
