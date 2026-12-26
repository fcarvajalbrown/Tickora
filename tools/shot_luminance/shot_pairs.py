import json
from pathlib import Path
from typing import NamedTuple

import numpy as np
from PIL import Image, ImageDraw, ImageOps
from scipy import ndimage
from shot_luminance import CELL_SIZE, LABEL_HEIGHT, measure

ROOT = Path(__file__).resolve().parents[2]
PAIRS = ROOT / "specs" / "mine" / "look" / "shot_pairs.json"
IGNORED_FOLDERS = {"work", "target"}
PICTURE_ENDINGS = (".png", ".jpg", ".jpeg")
WHITE_FROM = 248
REBLUR_PIXELS = 11
BACKGROUND = (60, 0, 60)
NUMBERS_HELP_THE_EYE = "These numbers only help the eye. Judge the pictures side by side first."


class Measure(NamedTuple):
    key: str
    label: str
    close_within: float
    above: str
    below: str


MEASURES = (
    Measure("middle", "middle brightness, 0 to 255", 5, "brighter", "darker"),
    Measure("black", "nearly black, % of picture", 5, "points more black", "points less black"),
    Measure("white", "nearly white, % of picture", 0.5, "points more white", "points less white"),
    Measure("contrast", "contrast, 0 to 255", 10, "more contrast", "less contrast"),
    Measure("sharpness", "sharpness, 0 to 100", 5, "sharper", "softer"),
    Measure("warmth", "warmth, -100 to 100", 5, "warmer", "cooler"),
)


class Pair(NamedTuple):
    name: str
    ours_name: str
    theirs_name: str
    ours: Path | None
    theirs: Path | None

    def missing(self) -> list[str]:
        gaps = []
        if self.ours is None:
            gaps.append(f"ours, {self.ours_name}")
        if self.theirs is None:
            gaps.append(f"theirs, {self.theirs_name}")
        return gaps


def find_picture(folder: Path, name: str) -> Path | None:
    candidates = (folder / f"{name}{ending}" for ending in PICTURE_ENDINGS)
    return next((path for path in candidates if path.is_file()), None)


def read_pairs(path: Path, ours: Path, theirs: Path) -> list[Pair]:
    rows = json.loads(path.read_text(encoding="utf-8"))["pairs"]
    return [
        Pair(
            row["name"],
            row["ours"],
            row["theirs"],
            find_picture(ours, row["ours"]),
            find_picture(theirs, row["theirs"]),
        )
        for row in rows
    ]


def grey_at_height(path: Path, height: int) -> np.ndarray:
    with Image.open(path) as image:
        grey = image.convert("RGB").convert("L")
    if grey.height != height:
        width = max(1, round(grey.width * height / grey.height))
        grey = grey.resize((width, height), Image.Resampling.LANCZOS)
    return np.asarray(grey, dtype=np.float32)


def sharpness(grey: np.ndarray) -> float:
    blur = []
    for axis in (0, 1):
        softened = ndimage.uniform_filter1d(grey, REBLUR_PIXELS, axis=axis)
        edges = np.abs(ndimage.sobel(grey, axis=axis))[2:-1, 2:-1]
        softened_edges = np.abs(ndimage.sobel(softened, axis=axis))[2:-1, 2:-1]
        total = float(edges.sum(dtype=np.float64))
        lost = float(np.maximum(0, edges - softened_edges).sum(dtype=np.float64))
        blur.append((total - lost) / total if total > 0 else 1.0)
    return 100 * (1 - max(blur))


def white_share(path: Path) -> float:
    with Image.open(path) as image:
        counts = image.convert("RGB").convert("L").histogram()
    return 100 * sum(counts[WHITE_FROM:]) / sum(counts)


def picture_height(path: Path) -> int:
    with Image.open(path) as image:
        return image.height


def pair_values(path: Path, height: int) -> dict[str, float]:
    values = measure(path)
    red, blue = values["red"], values["blue"]
    return {
        "middle": values["median"],
        "black": values["black_pct"],
        "white": round(white_share(path), 1),
        "contrast": values["p95"] - values["p5"],
        "sharpness": round(sharpness(grey_at_height(path, height)), 1),
        "warmth": round(100 * (red - blue) / max(red + blue, 1), 1),
    }


def in_words(kind: Measure, ours: float, theirs: float) -> str:
    difference = round(ours - theirs, 1)
    if difference == 0:
        return "the same"
    distance = f"{abs(difference):g} {kind.above if difference > 0 else kind.below}"
    if abs(difference) <= kind.close_within:
        return f"close, ours is {distance}"
    return f"ours is {distance}"


def pair_table(pair: Pair) -> str:
    title = f"{pair.name}: ours {pair.ours_name}, theirs {pair.theirs_name}"
    if pair.missing():
        return "\n".join([title, *(f"  missing: {gap}" for gap in pair.missing())])
    height = min(picture_height(pair.ours), picture_height(pair.theirs))
    ours = pair_values(pair.ours, height)
    theirs = pair_values(pair.theirs, height)
    width = max(len(kind.label) for kind in MEASURES)
    lines = [title, f"  {'':<{width}} {'ours':>7} {'theirs':>7}"]
    for kind in MEASURES:
        mine, other = ours[kind.key], theirs[kind.key]
        lines.append(
            f"  {kind.label:<{width}} {mine:>7g} {other:>7g}  {in_words(kind, mine, other)}"
        )
    return "\n".join(lines)


def report(pairs: list[Pair]) -> str:
    complete = sum(not pair.missing() for pair in pairs)
    return "\n\n".join(
        [
            *(pair_table(pair) for pair in pairs),
            f"{complete} of {len(pairs)} pairs complete. {NUMBERS_HELP_THE_EYE}",
        ]
    )


def cells(path: Path | None) -> list[Image.Image]:
    if path is None:
        empty = Image.new("RGB", CELL_SIZE, BACKGROUND)
        ImageDraw.Draw(empty).text((16, 16), "missing", fill=(255, 255, 255))
        return [empty, empty]
    with Image.open(path) as image:
        colour = ImageOps.pad(
            image.convert("RGB"), CELL_SIZE, Image.Resampling.LANCZOS, color=BACKGROUND
        )
    return [colour, colour.convert("L").convert("RGB")]


def pair_sheet(pairs: list[Pair]) -> Image.Image:
    width, height = CELL_SIZE
    out = Image.new("RGB", (4 * width, len(pairs) * (height + LABEL_HEIGHT)), BACKGROUND)
    draw = ImageDraw.Draw(out)
    for row, pair in enumerate(pairs):
        top = row * (height + LABEL_HEIGHT)
        ours, ours_grey = cells(pair.ours)
        theirs, theirs_grey = cells(pair.theirs)
        columns = (
            (f"{pair.name} - ours, {pair.ours_name}", ours),
            (f"theirs, {pair.theirs_name}", theirs),
            ("ours in grey", ours_grey),
            ("theirs in grey", theirs_grey),
        )
        for column, (label, cell) in enumerate(columns):
            draw.text((column * width + 4, top + 3), label, fill=(255, 255, 255))
            out.paste(cell, (column * width, top + LABEL_HEIGHT))
    return out


def would_enter_the_repository(path: Path) -> bool:
    resolved = path.resolve()
    if not resolved.is_relative_to(ROOT):
        return False
    return resolved.relative_to(ROOT).parts[0] not in IGNORED_FOLDERS
