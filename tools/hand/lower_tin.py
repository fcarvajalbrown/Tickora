import argparse
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "near_things"))
sys.path.insert(0, str(HERE.parent / "scan_import"))
sys.path.insert(0, str(HERE))
import glb
import tin
from resleeve import MESHES, to_the_file

NAME, MATERIAL = "hand_lamp_lower_tin", "hand_shutter"
LANTERN_AT = np.array([0.25, 0.0, -0.125])
OUT_M, SPAN_M = 0.07, (-0.025, 0.088)
WALL = ((0.0, 0.0022), (0.005, 0.0), (0.053, 0.0014), (0.113, 0.0))
STEPS = 12
RODS_AT, ROD_M, ROD_OUT_M, ROD_SPAN_M = (138.0, 214.0), 0.0017, 0.0719, (-0.014, 0.088)
CLAMPS_M, CLAMP_WIDE_M, CLAMP_HIGH_M, CLAMP_OUT_M = (-0.012, 0.046), 0.011, 0.006, (0.0695, 0.0748)
PICTURE_SHIFTS = 0.37
STEEL_IN_THE_PICTURE = (0.966, 0.0285)


def around(degrees):
    out, beside = tin.around(degrees)
    return out, beside, np.array([0.0, 0.0, 1.0])


def corner(place, facing, across, up):
    return np.concatenate([place, facing, [across, 1.0 - up]])


def quad(a, b, c, d):
    return [np.array([a, b, c]), np.array([a, c, d])]


def wall():
    ups, lips = (np.array(part) for part in zip(*WALL))
    slopes = np.gradient(lips, ups)
    grid = []
    for step in range(STEPS + 1):
        share = step / STEPS
        out, _, above = around(tin.ARC[0] + (tin.ARC[1] - tin.ARC[0]) * share)
        column = []
        for up, lip, slope in zip(ups, lips, slopes):
            place = out * (OUT_M + lip) + above * (SPAN_M[0] + up)
            facing = out - above * slope
            column.append(corner(place, facing / np.linalg.norm(facing), 1.0 - share * (1.0 - PICTURE_SHIFTS), up / ups[-1]))
        grid.append(column)
    return [face for step in range(STEPS) for row in range(len(WALL) - 1) for face in quad(grid[step][row], grid[step + 1][row], grid[step + 1][row + 1], grid[step][row + 1])]


def rod(degrees):
    out, beside, above = around(degrees)
    faces = []
    turns = np.radians((-90.0, -30.0, 30.0, 90.0))
    ring = [(out * np.cos(turn) + beside * np.sin(turn)) for turn in turns]
    low, high = ROD_SPAN_M
    across, up = STEEL_IN_THE_PICTURE
    at = lambda way, height: corner(out * ROD_OUT_M + way * ROD_M + above * height, way, across, up)
    for one, other in zip(ring, ring[1:]):
        faces += quad(at(one, low), at(other, low), at(other, high), at(one, high))
    for foot in CLAMPS_M:
        faces += clamp(out, beside, above, foot)
    return faces


def clamp(out, beside, above, foot):
    near, far = CLAMP_OUT_M
    half = CLAMP_WIDE_M / 2.0
    across, up = STEEL_IN_THE_PICTURE
    place = lambda reach, aside, height: out * reach + beside * aside + above * (foot + height)
    plate = lambda facing, *places: quad(*(corner(at, facing, across, up) for at in places))
    faces = plate(out, place(far, -half, 0.0), place(far, half, 0.0), place(far, half, CLAMP_HIGH_M), place(far, -half, CLAMP_HIGH_M))
    faces += plate(above, place(far, -half, CLAMP_HIGH_M), place(far, half, CLAMP_HIGH_M), place(near, half, CLAMP_HIGH_M), place(near, -half, CLAMP_HIGH_M))
    return faces


def lower_tin():
    faces = np.array(wall() + [face for degrees in RODS_AT for face in rod(degrees)])
    edges = faces[:, 1:, :3] - faces[:, :1, :3]
    turned_in = (np.cross(edges[:, 0], edges[:, 1]) * faces[..., 3:6].sum(axis=1)).sum(axis=1) < 0.0
    faces[turned_in] = faces[turned_in][:, ::-1]
    faces[..., :3], faces[..., 3:6] = to_the_file(faces[..., :3] + LANTERN_AT), to_the_file(faces[..., 3:6])
    return faces


def main():
    parser = argparse.ArgumentParser(description="Make the lower tin of the player's lantern without Blender: the part that stays where it is and covers the lamp's foot when the shutter slides up out of it, with the two rods the shutter runs on. It wears the picture of the shutter.")
    parser.add_argument("--out", type=Path, default=MESHES)
    args = parser.parse_args()
    faces = lower_tin()
    (args.out / f"{NAME}.glb").write_bytes(glb.written(NAME, {MATERIAL: faces}))
    print("lower tin:", len(faces), "triangles")


if __name__ == "__main__":
    main()
