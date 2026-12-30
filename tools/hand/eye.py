import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "near_things"))
sys.path.insert(0, str(HERE.parent / "scan_import"))
import glb
import preview
import seen as measured

ROOT = HERE.parent.parent
GEN = ROOT / "assets" / "gen"
SLEEVE = "hand_sleeve"
FLAME_CM = (25.0, 0.0, -1.5)
BARE_FLAME_FROM_FLAME_CM = (-13.0, 19.0, 27.0)
LANTERN_MIDDLE_CM = np.array([25.0, 0.0, 0.0])
SCENES = {"lamp": (49.0, -33.0, -10.0, 36.0), "fist": (69.0, -21.5, 2.0, 16.0), "carried": (57.0, 19.0, -19.0, 24.0), "poured": (66.0, 19.4, 1.3, 24.0)}
WAYS = ("as_made", "plain_colour", "flat_relief", "round_corners")


def from_the_game(cm):
    x, y, z = cm
    return np.array([x, z, y]) / 100.0


def moved(corners, turn, by_cm=(0.0, 0.0, 0.0), size=1.0):
    rows = corners.copy()
    place = rows[..., [0, 2, 1]] * 100.0
    facing = rows[..., [3, 5, 4]]
    rows[..., :3] = (turn(place * size) + np.array(by_cm))[..., [0, 2, 1]] / 100.0
    rows[..., 3:6] = turn(facing)[..., [0, 2, 1]]
    return rows


def scene(name, arms, meshes, near):
    lamp_arm = [(part, moved(corners, lambda at: at, measured.LAMP_REST)) for part, corners in preview.corners_of(arms / "hand_lamp.glb")]
    if name in ("lamp", "fist"):
        turn = lambda at: measured.yawed(at, measured.LANTERN_TURNS)
        brass = [(part, moved(moved(corners, lambda at: at, -LANTERN_MIDDLE_CM), turn, LANTERN_MIDDLE_CM + measured.LAMP_REST)) for part, corners in preview.corners_of(meshes / "hand_lantern.glb")]
        return lamp_arm + brass
    if name == "carried":
        turn, by = lambda at: measured.yawed(measured.leaned(at, measured.CAN_LEANS), measured.CAN_TURNS), measured.CAN_REST
    else:
        turn, by = lambda at: measured.tipped(measured.leaned(at, measured.CAN_LEANS_POURED), measured.CAN_POURS), measured.CAN_REST + measured.CAN_AT_THE_FILLER
    arm = [(part, moved(corners, turn, by)) for part, corners in preview.corners_of(arms / "hand_carry.glb")]
    in_the_hand = lambda at: measured.yawed(at, measured.CAN_YAW)
    can = [(part, moved(moved(moved(corners, lambda at: at, -measured.CAN_HANDLE), in_the_hand, size=measured.CAN_SCALE), turn, by)) for part, corners in preview.corners_of(near / "near_can.glb")]
    return arm + can + lamp_arm


def rounded(corners):
    rows = corners.reshape(-1, corners.shape[-1]).copy()
    for part in np.unique(np.round(rows[:, 7], 4)):
        ring = np.abs(rows[:, 7] - part) < 5e-5
        middle = rows[ring, :3].mean(axis=0)
        rows[ring, 3:6] = glb.unit(rows[ring, :3] - middle)
    return rows.reshape(corners.shape)


def shrunk(picture, side):
    step = max(len(picture) // side, 1)
    high, wide = len(picture) // step, picture.shape[1] // step
    return picture[: high * step, : wide * step].reshape(high, step, wide, step, 3).mean(axis=(1, 3))


def changed_by(way, side):
    def changed(name, colour, bumps, corners):
        colour, bumps = shrunk(colour, side), glb.unit(shrunk(bumps, side))
        if name != SLEEVE:
            return colour, bumps, corners
        if way == "plain_colour":
            colour = np.broadcast_to(colour.mean(axis=(0, 1)), colour.shape)
        if way == "flat_relief":
            bumps = np.broadcast_to(np.array([0.0, 0.0, 1.0]), bumps.shape)
        if way == "round_corners":
            corners = rounded(corners)
        return colour, bumps, corners

    return changed


def seen(parts, folders, way, size, toward_cm, angle, power, side):
    eye = np.zeros(3)
    light = from_the_game(np.array(measured.LAMP_REST) + FLAME_CM + BARE_FLAME_FROM_FLAME_CM)
    return preview.drawn(parts, folders, eye, from_the_game(toward_cm), angle, light, size, power, changed_by(way, side))


def main():
    parser = argparse.ArgumentParser(description="Draw what the player holds from his own eye by the light the game gives the hand, without Blender and without the game: the arm with the lantern, its fist, the can carried and the can poured. A way other than as_made changes one thing about the sleeve, so that the cause of what is seen can be told: its colour picture made plain, its relief picture made flat, or the corners of its mesh turned to face straight out of the arm.")
    parser.add_argument("out", type=Path)
    parser.add_argument("--scenes", nargs="+", default=["lamp"], choices=sorted(SCENES))
    parser.add_argument("--meshes", type=Path, default=GEN / "hand" / "meshes")
    parser.add_argument("--arms", type=Path, help="folder of the two held arms, when they are not with the other meshes")
    parser.add_argument("--near", type=Path, default=GEN / "near" / "meshes")
    parser.add_argument("--pictures", type=Path, nargs="+", default=[GEN / "hand", GEN / "near"])
    parser.add_argument("--ways", nargs="+", default=["as_made"], choices=WAYS)
    parser.add_argument("--size", type=int, default=900)
    parser.add_argument("--texels", type=int, default=1024, help="side of each picture as the card would draw it at this distance")
    parser.add_argument("--power", type=float, default=1.2)
    args = parser.parse_args()
    sheet = Image.new("RGB", (args.size * len(args.ways), args.size * len(args.scenes)))
    for row, name in enumerate(args.scenes):
        parts = scene(name, args.arms or args.meshes, args.meshes, args.near)
        *toward, angle = SCENES[name]
        first = None
        for column, way in enumerate(args.ways):
            drawn = seen(parts, args.pictures, way, args.size, toward, angle, args.power, args.texels)
            sheet.paste(drawn, (column * args.size, row * args.size))
            light = np.asarray(drawn.convert("L"), float)
            first = light if first is None else first
            print(f"eye: {name} {way} differs from {args.ways[0]} by {np.abs(light - first).mean():.2f} of 255 a pixel")
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out, quality=92)


if __name__ == "__main__":
    main()
