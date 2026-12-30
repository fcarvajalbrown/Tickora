import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import checks
import seen

DOTS_A_CM = 34
WIDE_CM, HIGH_CM = 11.0, 8.0
LEFT_CM, TOP_CM = -7.0, 4.0
ACROSS = (-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0)


def cut_at(corners, across):
    lines = []
    for face in corners:
        ends = []
        for start, end in ((0, 1), (1, 2), (2, 0)):
            one, other = face[start], face[end]
            if (one[0] < across) != (other[0] < across):
                ends.append(one[1:] + (other[1:] - one[1:]) * (across - one[0]) / (other[0] - one[0]))
        if len(ends) == 2:
            lines.append(ends)
    return lines


def drawn(corners, bar, across):
    picture = Image.new("RGB", (int(WIDE_CM * DOTS_A_CM), int(HIGH_CM * DOTS_A_CM)), "white")
    pen = ImageDraw.Draw(picture)
    dot = lambda at: ((at[0] - LEFT_CM) * DOTS_A_CM, (TOP_CM - at[1]) * DOTS_A_CM)
    turns = np.linspace(0.0, 2.0 * np.pi, 40)
    pen.polygon([dot((bar.half[0] * np.cos(turn), bar.half[1] * np.sin(turn))) for turn in turns], fill=(225, 120, 90))
    for one, other in cut_at(corners, across):
        pen.line([dot(one), dot(other)], fill=(0, 0, 0), width=2)
    pen.text((4, 4), f"{across:+.1f} cm", fill=(0, 0, 0))
    return picture


def main():
    parser = argparse.ArgumentParser(description="Draw the hand on the can cut across the bar at eight places from the little finger to the thumb, with the bar in it, one row for each folder that holds a hand_carry.glb. It shows where flesh goes into the bar and where a finger stands off it.")
    parser.add_argument("out", type=Path)
    parser.add_argument("folders", type=Path, nargs="+")
    args = parser.parse_args()
    bar = checks.Bar(checks.can_in_the_hand())
    rows = [[drawn(bar.seen(seen.triangles(folder / "hand_carry.glb")[checks.FLESH]), bar, across) for across in ACROSS] for folder in args.folders]
    wide, high = rows[0][0].size
    sheet = Image.new("RGB", (wide * len(ACROSS), high * len(rows)))
    for row, pictures in enumerate(rows):
        for column, picture in enumerate(pictures):
            sheet.paste(picture, (column * wide, row * high))
    sheet.save(args.out, quality=92)


if __name__ == "__main__":
    main()
