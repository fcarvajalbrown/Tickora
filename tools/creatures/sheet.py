import argparse
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

CREATURES = (
    ("stooper", "A. The Stooper", "Too tall for the mine. It has no eyes and holds itself up by the roof timbers."),
    ("hide", "B. The Hide", "A living, flayed skin. It crawls on the roof and hangs across the way."),
    ("mare", "C. The Blind Mare", "A starved pit horse. From afar it is only a horse."),
)
ROWS = (
    ("even_side", "Side, even light"),
    ("even_front", "Front, even light"),
    ("lamp_far", "Lantern: far, 10 m"),
    ("lamp_middle", "Lantern: moving, 5 m"),
    ("lamp_search", "Lantern: searching, 4 m"),
    ("lamp_caught", "The moment it catches you"),
)
NOW = ("even_side", "even_front", "lamp_far", "lamp_middle", "lamp_caught")
WIDE, HIGH, GAP, LABEL, HEAD, SMALL = 640, 360, 10, 26, 78, 372
PAPER, INK, FAINT = (28, 28, 31), (238, 236, 230), (176, 172, 164)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Lay the three creatures out side by side with the present one small below them.")
    parser.add_argument("shots", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--font", type=Path, required=True)
    args = parser.parse_args(argv)
    title, plain = ImageFont.truetype(str(args.font), 30), ImageFont.truetype(str(args.font), 16)
    small = round(SMALL * HIGH / WIDE)
    width = 3 * WIDE + 4 * GAP
    height = HEAD + len(ROWS) * (HIGH + LABEL) + 3 * GAP + LABEL + small + LABEL
    sheet = Image.new("RGB", (width, height), PAPER)
    draw = ImageDraw.Draw(sheet)

    def place(name, x, y, size):
        with Image.open(args.shots / f"{name}.png") as picture:
            sheet.paste(picture.convert("RGB").resize(size, Image.LANCZOS), (x, y))

    for column, (name, label, line) in enumerate(CREATURES):
        x = GAP + column * (WIDE + GAP)
        draw.text((x, 8), label, font=title, fill=INK)
        draw.text((x, 48), line, font=plain, fill=FAINT)
        for row, (view, caption) in enumerate(ROWS):
            y = HEAD + row * (HIGH + LABEL)
            draw.text((x, y + 3), caption, font=plain, fill=INK)
            place(f"{name}_{view}", x, y + LABEL, (WIDE, HIGH))
    y = HEAD + len(ROWS) * (HIGH + LABEL) + 2 * GAP
    draw.text((GAP, y), "For comparison, the present creature, turned down: side, front, far, moving, caught", font=plain, fill=INK)
    for column, view in enumerate(NOW):
        place(f"now_{view}", GAP + column * (SMALL + GAP), y + LABEL, (SMALL, small))
    args.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(args.out)
    print(args.out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
