import argparse
import json
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage

SIZE = (1920, 1080)
LUMA = np.array([0.299, 0.587, 0.114])

OURS = {
    "lamp": (952, 352),
    "floor_pool": (780, 800, 1180, 1040),
    "wall_left": (250, 840, 430, 1070),
    "wall_left_rim": (300, 550, 470, 640),
    "wall_right": (1400, 560, 1680, 1000),
    "bulb": (925, 335, 980, 368),
    "air_middle": (780, 610, 1140, 720),
    "far_end": (850, 470, 1050, 590),
}
THEIRS = {
    "lamp": (818, 305),
    "floor_pool": (770, 950, 850, 1070),
    "wall_left": (590, 540, 730, 900),
    "wall_left_rim": (590, 470, 730, 560),
    "wall_right": (1580, 620, 1800, 1000),
    "bulb": (795, 290, 842, 322),
    "air_middle": (880, 400, 1000, 520),
    "far_end": (960, 440, 1060, 600),
    "arm": (900, 860, 1200, 1080),
}
RING_RADII = (100, 150)
RING_HALF_WIDTH = 6

ARM_OUTLINE = [(0, 800), (110, 790), (380, 640), (450, 610), (500, 555), (650, 550), (670, 640), (705, 700), (720, 820), (720, 1080), (0, 1080)]
ARM_BELOW = 30
ARM_OPENING = 9
LEFT_WALL = [(0, 470), (745, 470), (745, 790), (420, 1080), (0, 1080)]
RIGHT_WALL = [(1205, 470), (1920, 470), (1920, 1080), (1560, 1080), (1225, 790)]
FLOOR = [(745, 790), (1225, 790), (1560, 1080), (420, 1080)]
CONE = [(952, 362), (1420, 470), (1420, 800), (480, 800), (480, 560)]
FAR_END = [(835, 455), (1065, 455), (1065, 600), (835, 600)]
FAR_POINT = (957, 548)

WALL_LEVEL = 0.8
WALL_KNEE = 95.0
WALL_DETAIL = 0.24
WALL_FOOT_DARK = 0.38
POOL_GAIN = (1.78, 1.34, 1.06)
POOL_CENTRE = (960, 930)
POOL_REACH = (330.0, 190.0)
BULB_PEAK = (255.0, 244.0, 214.0)
BULB_RADIUS = 11.0
GLOW_NEAR = (58.0, 60.0)
GLOW_WIDE = (31.0, 250.0)
GLOW_COLOUR = (1.0, 0.97, 1.0)
AIR_KEPT = 0.62
AIR_TINT = 0.55
AIR_COLOUR = (36.0, 35.0, 41.0)
AIR_NEAR = (20.0, 260.0)
AIR_EDGE_BLUR = 26.0
FAR_KEPT = 0.22
FAR_PEAK = (190.0, 120.0, 55.0)
FAR_RADIUS = 9.0
SHADOW_FROM = 12.0
SHADOW_TO = 62.0
SHADOW_SATURATION = 0.2
SHADOW_TINT = (0.94, 1.0, 1.1)
ARM_BASE = 12.0
ARM_TURN = 0.4
ARM_FORM = 66.0
ARM_FORM_DEPTH = 13.0
ARM_WEAVE = 9.0
ARM_TINT = (1.04, 1.0, 0.93)


def loaded(path: Path) -> np.ndarray:
    with Image.open(path) as image:
        return np.asarray(image.convert("RGB").resize(SIZE, Image.LANCZOS)).astype(np.float64)


def luma(picture: np.ndarray) -> np.ndarray:
    return picture @ LUMA


def filled(outline: list[tuple[int, int]]) -> np.ndarray:
    canvas = Image.new("L", SIZE, 0)
    ImageDraw.Draw(canvas).polygon(outline, fill=255)
    return np.asarray(canvas).astype(np.float64) / 255.0


def soft(mask: np.ndarray, sigma: float) -> np.ndarray:
    return ndimage.gaussian_filter(mask, sigma)


def arm_of(picture: np.ndarray) -> np.ndarray:
    dark = (luma(picture) < ARM_BELOW) & (filled(ARM_OUTLINE) > 0.5)
    opened = ndimage.binary_opening(dark, iterations=ARM_OPENING)
    labels, count = ndimage.label(opened)
    if count == 0:
        return np.zeros(dark.shape)
    sizes = ndimage.sum(opened, labels, range(1, count + 1))
    largest = labels == (int(np.argmax(sizes)) + 1)
    return ndimage.binary_dilation(largest, iterations=3).astype(np.float64)


def distances(centre: tuple[int, int]) -> np.ndarray:
    ys, xs = np.mgrid[0 : SIZE[1], 0 : SIZE[0]]
    return np.hypot(xs - centre[0], ys - centre[1])


def scaled(picture: np.ndarray, gain: np.ndarray) -> np.ndarray:
    return picture * gain[..., None]


def walls(picture: np.ndarray, arm: np.ndarray) -> np.ndarray:
    mask = np.clip(filled(LEFT_WALL) + filled(RIGHT_WALL), 0, 1) * (1 - arm)
    grey = luma(picture)
    wide = ndimage.gaussian_filter(grey * mask, 38) / np.maximum(ndimage.gaussian_filter(mask, 38), 1e-3)
    level = WALL_KNEE * np.tanh(wide / WALL_KNEE) * WALL_LEVEL
    ys = np.mgrid[0 : SIZE[1], 0 : SIZE[0]][0]
    foot = 1 - WALL_FOOT_DARK * np.clip((ys - 560) / 520, 0, 1) ** 1.5
    wanted = np.maximum(level * foot + (grey - wide) * WALL_DETAIL, 0)
    gain = wanted / np.maximum(grey, 1.0)
    lit = np.clip((wide - 14) / 22, 0, 1)
    weight = soft(mask, 2) * lit
    return scaled(picture, 1 + weight * (gain - 1))


def floor_pool(picture: np.ndarray, arm: np.ndarray) -> np.ndarray:
    ys, xs = np.mgrid[0 : SIZE[1], 0 : SIZE[0]]
    spread = np.exp(-(((xs - POOL_CENTRE[0]) / POOL_REACH[0]) ** 2 + ((ys - POOL_CENTRE[1]) / POOL_REACH[1]) ** 2))
    weight = soft(filled(FLOOR), 14) * (1 - arm) * spread
    out = picture.copy()
    for channel, gain in enumerate(POOL_GAIN):
        out[..., channel] *= 1 + weight * (gain - 1)
    return out


def air(picture: np.ndarray, arm: np.ndarray) -> np.ndarray:
    cone = filled(CONE)
    band = soft(np.abs(ndimage.sobel(cone, 0)) + np.abs(ndimage.sobel(cone, 1)) > 0.5, 18)
    band = np.clip(band * 6, 0, 1) * (1 - arm)
    blurred = np.stack([ndimage.gaussian_filter(picture[..., c], AIR_EDGE_BLUR) for c in range(3)], axis=-1)
    out = picture + band[..., None] * (blurred - picture)
    region = soft(cone, AIR_EDGE_BLUR) * (1 - arm) * (1 - soft(filled(FLOOR), 20) * 0.7)
    grey = luma(out)
    veil = np.clip(np.minimum(grey, 50.0), 0, None)
    thinned = out - (region * (1 - AIR_KEPT) * veil / np.maximum(grey, 1.0))[..., None] * out
    cool = np.array(AIR_COLOUR) / (np.array(AIR_COLOUR) @ LUMA)
    kept = luma(thinned)
    tint = region * np.clip(1 - (kept - 30) / 60, 0, 1) * AIR_TINT
    thinned = thinned + tint[..., None] * (kept[..., None] * cool - thinned)
    near = AIR_NEAR[0] * np.exp(-distances(OURS["lamp"]) / AIR_NEAR[1]) * region
    return thinned + near[..., None] * cool


def far_end(picture: np.ndarray) -> np.ndarray:
    region = soft(filled(FAR_END), 30)
    out = scaled(picture, 1 - region * (1 - FAR_KEPT))
    point = np.exp(-((distances(FAR_POINT) / FAR_RADIUS) ** 2))
    halo = 0.12 * np.exp(-distances(FAR_POINT) / 40.0) * region
    return out + (point + halo)[..., None] * np.array(FAR_PEAK)


def lamp(picture: np.ndarray, arm: np.ndarray) -> np.ndarray:
    away = distances(OURS["lamp"])
    ys = np.mgrid[0 : SIZE[1], 0 : SIZE[0]][0]
    upper = np.clip((OURS["lamp"][1] + 120 - ys) / 240, 0.25, 1)
    glow = (GLOW_NEAR[0] * np.exp(-away / GLOW_NEAR[1]) + GLOW_WIDE[0] * np.exp(-((away / GLOW_WIDE[1]) ** 2))) * upper
    out = picture + (glow * (1 - arm))[..., None] * np.array(GLOW_COLOUR)
    core = np.exp(-((away / BULB_RADIUS) ** 2))
    return out + core[..., None] * (np.array(BULB_PEAK) - out)


def shadows(picture: np.ndarray) -> np.ndarray:
    grey = luma(picture)
    rise = np.clip((grey - SHADOW_FROM) / 10, 0, 1) * np.clip((SHADOW_TO - grey) / 24, 0, 1)
    neutral = grey[..., None] * np.array(SHADOW_TINT) / (np.array(SHADOW_TINT) @ LUMA)
    faded = neutral + (picture - neutral) * SHADOW_SATURATION
    return picture + rise[..., None] * (faded - picture)


def formed_arm(picture: np.ndarray, arm: np.ndarray, seed: int) -> np.ndarray:
    inside = arm > 0.5
    depth = ndimage.distance_transform_edt(inside)
    smooth = ndimage.gaussian_filter(arm, 14)
    down, across = np.gradient(smooth)
    length = np.maximum(np.hypot(down, across), 1e-6)
    ys, xs = np.mgrid[0 : SIZE[1], 0 : SIZE[0]]
    to_x, to_y = OURS["lamp"][0] - xs, OURS["lamp"][1] - ys
    reach = np.maximum(np.hypot(to_x, to_y), 1.0)
    facing = np.clip((-across / length) * (to_x / reach) + (-down / length) * (to_y / reach), 0, 1)
    wide = ndimage.gaussian_filter(arm, 44)
    wide_down, wide_across = np.gradient(wide)
    wide_length = np.maximum(np.hypot(wide_down, wide_across), 1e-6)
    turned = np.clip((-wide_across / wide_length) * (to_x / reach) + (-wide_down / wide_length) * (to_y / reach), -1, 1)
    form = facing * np.exp(-depth / ARM_FORM_DEPTH) + ARM_TURN * (0.5 + 0.5 * turned) * np.clip(1 - depth / 150, 0, 1)
    round_off = np.clip(depth / 60, 0, 1) * 4
    random = np.random.default_rng(seed)
    weave = ndimage.gaussian_filter(random.standard_normal(inside.shape), 1.6) * 2.5
    folds = ndimage.gaussian_filter(random.standard_normal(inside.shape), (5, 22)) * 30
    value = ARM_BASE + ARM_FORM * form + round_off + ARM_WEAVE * (weave + folds) * (0.3 + form)
    value = np.clip(value, 3, 150)
    old = luma(picture)
    kept = np.clip(picture - old[..., None], -20, 20) * 0.6
    painted = value[..., None] * np.array(ARM_TINT) + kept + (np.minimum(old, 24.0) * 0.8)[..., None]
    weight = ndimage.gaussian_filter(ndimage.binary_erosion(inside, iterations=2).astype(np.float64), 1.2)
    return picture + weight[..., None] * (painted - picture)


def painted(picture: np.ndarray, arm: np.ndarray, seed: int) -> np.ndarray:
    out = shadows(picture)
    out = walls(out, arm)
    out = air(out, arm)
    out = far_end(out)
    out = floor_pool(out, arm)
    out = lamp(out, arm)
    out = formed_arm(out, arm, seed)
    return np.clip(out, 0, 255)


def box_values(picture: np.ndarray, box: tuple[int, int, int, int]) -> dict[str, float]:
    cut = picture[box[1] : box[3], box[0] : box[2]]
    grey = luma(cut)
    red, green, blue = (float(cut[..., c].mean()) for c in range(3))
    return {
        "mean": round(float(grey.mean()), 1),
        "spread": round(float(grey.std()), 1),
        "peak": round(float(np.percentile(grey, 99.5)), 1),
        "rgb": [round(red), round(green), round(blue)],
    }


def ring(picture: np.ndarray, centre: tuple[int, int], radius: int) -> float:
    away = distances(centre)
    ys = np.mgrid[0 : SIZE[1], 0 : SIZE[0]][0]
    chosen = (np.abs(away - radius) <= RING_HALF_WIDTH) & (ys < centre[1])
    return round(float(luma(picture)[chosen].mean()), 1)


def ratio(picture: np.ndarray, low: float, high: float) -> float:
    grey = luma(picture)
    chosen = (grey >= low) & (grey < high)
    if not chosen.any():
        return 0.0
    return round(float(picture[..., 0][chosen].mean() / max(picture[..., 2][chosen].mean(), 1e-6)), 2)


def measured(picture: np.ndarray, regions: dict, arm: np.ndarray | None) -> dict:
    grey = luma(picture)
    out = {name: box_values(picture, box) for name, box in regions.items() if name not in ("lamp", "arm")}
    out["ring"] = {str(radius): ring(picture, regions["lamp"], radius) for radius in RING_RADII}
    if arm is not None and arm.any():
        inside = arm > 0.5
        out["arm"] = {
            "mean": round(float(grey[inside].mean()), 1),
            "spread": round(float(grey[inside].std()), 1),
            "under_6_pct": round(float((grey[inside] < 6).mean() * 100), 1),
            "share_of_picture_pct": round(float(inside.mean() * 100), 1),
        }
    elif "arm" in regions:
        out["arm"] = box_values(picture, regions["arm"])
    floor = out["floor_pool"]["mean"]
    out["walls_over_floor"] = round((out["wall_left"]["mean"] + out["wall_right"]["mean"]) / 2 / max(floor, 1e-6), 2)
    out["picture"] = {
        "mean": round(float(grey.mean()), 1),
        "middle": round(float(np.median(grey)), 1),
        "under_4_pct": round(float((grey < 4).mean() * 100), 1),
        "from_10_to_40_pct": round(float(((grey >= 10) & (grey < 40)).mean() * 100), 1),
        "red_over_blue_dark": ratio(picture, 15, 40),
        "red_over_blue_lit": ratio(picture, 60, 256),
    }
    return out


def saved(picture: np.ndarray, path: Path) -> None:
    Image.fromarray(np.clip(picture, 0, 255).round().astype(np.uint8)).save(path)


def beside(pictures: list[np.ndarray], path: Path) -> None:
    half = (SIZE[0] // 2, SIZE[1] // 2)
    sheet = Image.new("RGB", (half[0] * len(pictures), half[1] * 2))
    for index, picture in enumerate(pictures):
        image = Image.fromarray(np.clip(picture, 0, 255).round().astype(np.uint8)).resize(half, Image.LANCZOS)
        sheet.paste(image, (index * half[0], 0))
        sheet.paste(image.convert("L").convert("RGB"), (index * half[0], half[1]))
    sheet.save(path)


def paint(arguments: argparse.Namespace) -> int:
    source = loaded(arguments.source)
    arm = arm_of(source)
    target = painted(source, arm, arguments.seed)
    arguments.out.parent.mkdir(parents=True, exist_ok=True)
    saved(target, arguments.out)
    mask_path = arguments.out.with_name(arguments.out.stem + "_arm.png")
    saved(arm * 255, mask_path)
    numbers = {"before": measured(source, OURS, arm), "target": measured(target, OURS, arm)}
    if arguments.reference:
        reference = loaded(arguments.reference)
        numbers["reference"] = measured(reference, THEIRS, None)
        beside([source, target, reference], arguments.out.with_name(arguments.out.stem + "_beside.png"))
    arguments.out.with_suffix(".json").write_text(json.dumps(numbers, indent=1) + "\n", encoding="utf-8")
    print(json.dumps(numbers, indent=1))
    return 0


def measure(arguments: argparse.Namespace) -> int:
    arm = None
    if arguments.arm:
        with Image.open(arguments.arm) as image:
            arm = np.asarray(image.convert("L").resize(SIZE)).astype(np.float64) / 255.0
    regions = THEIRS if arguments.reference else OURS
    numbers = {str(path): measured(loaded(path), regions, arm) for path in arguments.images}
    print(json.dumps(numbers, indent=1))
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="The painted target of the corner's view a, and its regions measured.")
    commands = parser.add_subparsers(dest="command", required=True)
    painting = commands.add_parser("paint", help="paint the target over a drawn view a")
    painting.add_argument("source", type=Path)
    painting.add_argument("--out", required=True, type=Path)
    painting.add_argument("--reference", type=Path)
    painting.add_argument("--seed", type=int, default=7)
    painting.set_defaults(run=paint)
    measuring = commands.add_parser("measure", help="the regions of view a in one or more pictures")
    measuring.add_argument("--arm", type=Path, help="the arm's mask written by paint")
    measuring.add_argument("--reference", action="store_true", help="the pictures are the reference, with its own regions")
    measuring.add_argument("images", nargs="+", type=Path)
    measuring.set_defaults(run=measure)
    arguments = parser.parse_args(argv)
    return arguments.run(arguments)


if __name__ == "__main__":
    sys.exit(main())
