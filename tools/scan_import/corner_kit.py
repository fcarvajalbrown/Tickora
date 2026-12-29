import argparse
import json
import sys
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
for tool in ("surface_bake", "scan_import"):
    sys.path.insert(0, str(TOOLS / tool))
import numpy as np

import glb
import grime
import jack
import scan_import
import shale
import shapes
import shell
import surface_bake
import timber
import walls

GAME = ("assets", "crates")
SHELL = {"floor": shell.floor, "roof": shell.roof}
ROCK = (*SHELL, "shale")


def listed(spec):
    found = {name: ("floor", None, index, spec["floor"]["triangles"]) for index, name in enumerate(spec["floor"]["pieces"])}
    found |= {name: ("roof", None, index, spec["roof"]["triangles"]) for index, name in enumerate(spec["roof"]["pieces"])}
    for group, entry in spec["shale"]["groups"].items():
        found |= {name: ("shale", group, index, entry["triangles"]) for index, name in enumerate(entry["pieces"])}
    for kind in ("timber", "jack"):
        found |= {name: (kind, None, index, piece["triangles"]) for index, (name, piece) in enumerate(spec[kind]["pieces"].items())}
    return found


def safe_folder(root, out):
    out = out.resolve()
    for part in GAME:
        folder = (root / part).resolve()
        if out == folder or folder in out.parents or out in folder.parents:
            raise ValueError(f"{out} would put files among those of the game; choose a folder under work")
    return out


def names_of_the_game(root):
    return {path.stem for path in (root / "assets").rglob("*.glb")}


class Kit:
    def __init__(self, spec, sources, shrink=scan_import.reduced):
        self.spec, self.sources, self.shrink = spec, sources, shrink
        self.known = {}

    def once(self, key, make):
        if key not in self.known:
            self.known[key] = make()
        return self.known[key]

    def height(self, picture):
        rock = self.spec["pictures"][picture]["rock"]
        return self.once(("height", rock), lambda: walls.relief(surface_bake.picture(self.sources / rock, "Displacement", "L", walls.FIELD_SIZE)))

    def shell_field(self, kind, level):
        entry = self.spec[kind]
        return self.once((kind, level), lambda: shell.field(entry, self.height(entry["picture"]), level))

    def poles(self):
        entry = self.spec["timber"]
        return self.once("poles", lambda: timber.Store(scan_import.islands(glb.Source(self.sources / entry["source"]).corners(entry["part"])), entry["picture"], self.shrink))

    def piece(self, name, level):
        kind, group, index, _ = listed(self.spec)[name]
        entry = self.spec[kind]
        if kind in SHELL:
            place = self.once((kind, "place"), lambda: shell.place_of_border(self.shell_field(kind, 0)))
            return SHELL[kind](entry, entry["pieces"][name], self.shell_field(kind, level), place, level)
        if kind == "shale":
            return shale.build(entry, group, index, self.once("shale", lambda: shale.field(self.height("roof_shale"))), level)
        if kind == "timber":
            return timber.build(entry, entry["pieces"][name], self.poles(), level)
        return jack.build(level)


def heaviest(spec):
    placed = spec["placed"]
    known = {name: piece[3] for name, piece in listed(spec).items()} | {name: piece["triangles"] for name, piece in spec["asked"].items()}
    found = {}
    for tile, names in placed["tiles"].items():
        away = (placed["from_row"] - int(tile.split(",")[0])) * walls.TILE_CM
        level = next(index for index, most in enumerate(placed["levels_cm"]) if away <= most)
        found[tile] = level, sum(known[name.split()[0]][level] for name in names) + 2 * sum(count[level] for count in placed["others"].values())
    return found


def slopes(corners):
    points = np.unique(np.round(corners[..., [0, 2, 1]].reshape(-1, 3), shapes.SAME_POINT), axis=0)
    columns = np.unique(points[:, 0])
    return np.diff(points[:, 2].reshape(len(columns), -1), axis=0) / (columns[1] - columns[0])


def joints(made):
    along = np.stack([slopes(one) for one in made])
    quarter = along.shape[1] // 4
    at_joint = along[:, None, -1] - along[None, :, 0]
    inside = np.diff(along[:, quarter:-quarter], axis=1)
    return tuple(float(np.sqrt(np.mean(turns ** 2))) for turns in (at_joint, inside))


def measure(spec, kit, only):
    for kind in SHELL:
        names = [name for name, piece in listed(spec).items() if piece[0] == kind and "_end_" not in name]
        for level in range(len(spec["levels"])):
            joint, inside = joints([np.concatenate(list(kit.piece(name, level).values())) for name in names])
            print(f"{kind} level {level}: change of slope at a joint {joint:.3f}, between columns inside {inside:.3f}", flush=True)
    for name, (kind, _, _, budget) in listed(spec).items():
        if only and name not in only:
            continue
        for level, most in enumerate(budget):
            made = np.concatenate(list(kit.piece(name, level).values()))
            points = made[..., :3].reshape(-1, 3) * shapes.METRE
            size = " x ".join(f"{value:.0f}" for value in np.ptp(points, axis=0))
            loose = "sheet" if kind in SHELL else f"{shapes.open_edges(made)} open edges"
            print(f"{name}{spec['levels'][level]}: {len(made)} of {most} triangles, {size} cm, lowest {points[:, 1].min():.1f}, {loose}", flush=True)
    tiles = heaviest(spec)
    for tile, (level, count) in tiles.items():
        print(f"tile {tile}: {count:,} triangles at level {level}")
    print(f"corner: {sum(count for _, count in tiles.values()):,} triangles from the camera")


def put_pictures(spec, root, sources, out, largest, again, wanted):
    for name in wanted:
        entry = spec["pictures"][name]
        if "rock" not in entry or (not again and scan_import.material_there(out, name)):
            continue
        grid = next(spec[kind]["columns"][0] for kind in SHELL if spec[kind]["picture"] == name)
        given = {"rock": entry["rock"], "rock_like": entry["like"], "grid": [[grid]]}
        scan_import.put_rock(given, root, sources, out, "rock", min(entry["size"], largest), name)
        print(f"{name}: {min(entry['size'], largest)} pixels", flush=True)


def build(spec, root, sources, out, only=None, largest=2048, again=False, meshes_only=False, shrink=scan_import.reduced):
    out = safe_folder(root, out)
    pieces = listed(spec)
    chosen = [name for name in pieces if not only or name in only]
    taken = sorted({name + ending for name in chosen for ending in spec["levels"]} & names_of_the_game(root))
    if taken:
        raise ValueError(f"the game has files called {', '.join(taken)} already")
    kit = Kit(spec, sources, shrink)
    used = set()
    for name in chosen:
        kind = pieces[name][0]
        used |= {spec[kind]["picture"]} if kind in SHELL else set()
        for level, ending in enumerate(spec["levels"]):
            if again or not (out / "meshes" / f"{name}{ending}.glb").exists():
                made = kit.piece(name, level)
                scan_import.put_mesh(out, name + ending, grime.dusty_rock(kind, pieces[name][2], made) if kind in ROCK else made)
    if not meshes_only:
        put_pictures(spec, root, sources, out, largest, again, sorted(used))


def main(argv=None):
    parser = argparse.ArgumentParser(description="Make the pieces of the target corner that no scan gives whole: floor and roof from scanned rock, leaning and fallen shale, timber sets whole and crushed from scanned poles, the broken cap and a screw jack, each at three levels of detail. Writes plain GLBs, and the pictures no other tool makes, into a folder the game does not read. A run that is stopped goes on.")
    parser.add_argument("--spec", type=Path, default=Path("specs/mine/look/corner.json"))
    parser.add_argument("--root", type=Path, default=Path("."))
    parser.add_argument("--sources", type=Path, default=Path("work/models-in"))
    parser.add_argument("--out", type=Path, help="defaults to the folder in the spec")
    parser.add_argument("--only", nargs="*", help="names of the pieces to make")
    parser.add_argument("--largest", type=int, default=2048, help="no picture is wider than this, such as 1024")
    parser.add_argument("--meshes-only", action="store_true", help="leave the pictures for another run")
    parser.add_argument("--measure", action="store_true", help="write nothing; print triangles, sizes, joints and what the corner adds up to")
    parser.add_argument("--again", action="store_true", help="also remake what is already there")
    args = parser.parse_args(argv)
    spec = json.loads(args.spec.read_text(encoding="utf-8"))
    unknown = sorted(set(args.only or []) - set(listed(spec)))
    if unknown:
        parser.error(f"no piece is called {', '.join(unknown)}; there are {', '.join(listed(spec))}")
    if args.measure:
        measure(spec, Kit(spec, args.sources), args.only)
        return 0
    try:
        build(spec, args.root, args.sources, args.out or args.root / spec["out"], args.only, args.largest, args.again, args.meshes_only)
    except ValueError as problem:
        parser.error(str(problem))
    return 0


if __name__ == "__main__":
    sys.exit(main())
