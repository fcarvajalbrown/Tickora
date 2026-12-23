import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
for tool in ("interior_kit", "meshkit"):
    sys.path.insert(0, str(ROOT / "tools" / tool))
import build_interior
import meshkit
import parts
import surface

SPEC = ROOT / "specs" / "mine" / "surface" / "kit"
OUT = ROOT / "assets" / "gen" / "surface"

parts.BUILDERS["surface"] = surface.build
meshkit.PALETTE.update(surface.PALETTE)


def assembled(rows, pieces):
    placed = []
    for row in rows:
        turn = meshkit.rotation_z(meshkit.math.radians(row["yaw"]))
        for group in pieces[row["piece"]].values():
            placed.append((row["piece"], {name: triangles @ turn.T + row["at"] for name, triangles in group.merged().items()}))
    return placed


def built_pieces():
    return {name: parts.build_piece(spec) for name, spec in build_interior.load_pieces(SPEC).items()}


def placed_rows():
    return [row for row in build_interior.placement_rows(build_interior.load(SPEC, "placements"), {})]


def main(argv=None):
    parser = argparse.ArgumentParser(description="Build the mine's surface kit: one GLB per piece, manifest.json and layout.csv in world centimetres.")
    parser.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args(argv)
    meshes, rows = build_interior.build(SPEC, args.out)
    counts = {}
    for entry in meshes.values():
        counts[entry["piece"]] = counts.get(entry["piece"], 0) + entry["triangles"]
    uses = {name: sum(row["piece"] == name for row in rows) for name in counts}
    for name in sorted(counts, key=lambda piece: -counts[piece] * uses[piece]):
        print(f"{name:18s} {counts[name]:5d} tris x {uses[name]:3d} = {counts[name] * uses[name]:6d}")
    print(f"{len(meshes)} meshes, {sum(uses.values())} placed pieces, {sum(counts[name] * uses[name] for name in counts)} tris placed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
