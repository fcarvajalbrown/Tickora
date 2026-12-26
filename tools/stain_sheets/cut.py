import numpy as np
from PIL import Image
from scipy import ndimage

LUMA = np.array([0.2126, 0.7152, 0.0722])
DARKEST = 0.02
TURNS = {90: Image.Transpose.ROTATE_90, 180: Image.Transpose.ROTATE_180, 270: Image.Transpose.ROTATE_270}


def linear(values):
    values = np.asarray(values, dtype=np.float64)
    return np.where(values <= 0.04045, values / 12.92, ((values + 0.055) / 1.055) ** 2.4)


def encoded(light):
    light = np.clip(light, 0.0, 1.0)
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * light ** (1.0 / 2.4) - 0.055)


def ramp(low, high, values):
    share = np.clip((values - low) / (high - low), 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


def soft(values, pixels):
    return ndimage.gaussian_filter(values, pixels, mode="nearest") if pixels > 0 else values


def window_of(wide, high, crop, aspect):
    left, top, right, bottom = crop[0] * wide, crop[1] * high, crop[2] * wide, crop[3] * high
    across, down = right - left, bottom - top
    if across > down * aspect:
        spare = (across - down * aspect) / 2.0
        left, right = left + spare, right - spare
    else:
        spare = (down - across / aspect) / 2.0
        top, bottom = top + spare, bottom - spare
    return left, top, right, bottom


def photograph(path, size, crop=(0.0, 0.0, 1.0, 1.0), turn=0):
    wide, high = size
    with Image.open(path) as opened:
        share = min(crop[2] - crop[0], crop[3] - crop[1])
        opened.draft("RGB", (int(max(size) / share), int(max(size) / share)))
        picture = opened.convert("RGB")
    if turn:
        picture = picture.transpose(TURNS[turn])
    box = window_of(*picture.size, crop, wide / high)
    if box[2] - box[0] < wide * 0.99 or box[3] - box[1] < high * 0.99:
        raise SystemExit(f"{path}: the part cut out is {box[2] - box[0]:.0f} by {box[3] - box[1]:.0f} pixels, fewer than the {wide} by {high} asked for")
    return linear(np.asarray(picture.resize(size, Image.Resampling.BOX, box=box), dtype=np.float64) / 255.0)


def split(taken):
    alpha = taken.max(axis=-1)
    colour = 1.0 - taken / np.maximum(alpha, 1e-6)[..., None]
    return np.clip(colour, 0.0, 1.0), alpha


def darker(light, clean=0.8, keep=(0.12, 0.4), warm=False):
    ratio = np.clip(light / np.maximum(np.quantile(light, clean, axis=(0, 1)), 1e-4), DARKEST, 1.0)
    spread = max(light.shape[:2]) / 96.0
    mask = ramp(*keep, soft(1.0 - ratio.min(axis=-1), spread))
    if warm:
        mask = mask * ramp(0.06, 0.22, soft(ratio[..., 0] - ratio[..., 2], spread))
    return split((1.0 - ratio) * mask[..., None])


def lines(light, keep=(0.3, 0.65), reach=0.06):
    grey = light @ LUMA
    step = 4 if min(grey.shape) >= 256 else 1
    small = grey[::step, ::step]
    window = max(3, int(max(small.shape) * reach) | 1)
    around = ndimage.zoom(ndimage.median_filter(small, window, mode="nearest"), [grey.shape[0] / small.shape[0], grey.shape[1] / small.shape[1]], order=1)
    dark = np.clip(1.0 - grey / np.maximum(around, 1e-4), 0.0, 1.0 - DARKEST)
    near = soft(ramp(*keep, dark), max(grey.shape) / 128.0)
    alpha = ramp(*keep, dark) * ramp(0.06, 0.2, near)
    return np.zeros_like(light), alpha


def patch(light, keep=(0.35, 0.75), paint=None, clean=0.5):
    seen = np.log(light + 0.01)
    if paint is None:
        wall = np.quantile(seen, clean, axis=(0, 1))
    else:
        row, column = int(paint[1] * (len(seen) - 1)), int(paint[0] * (len(seen[0]) - 1))
        reach = max(2, len(seen) // 40)
        wall = np.median(seen[max(0, row - reach):row + reach, max(0, column - reach):column + reach].reshape(-1, 3), axis=0)
    apart = np.linalg.norm(seen - wall, axis=-1)
    fine = max(light.shape[:2]) / 512.0
    alpha = ramp(*keep, soft(apart, fine))
    solid = ndimage.binary_opening(alpha > 0.5, iterations=max(1, round(fine * 2)))
    grown = soft(ndimage.binary_dilation(solid, iterations=max(1, round(fine * 3))).astype(np.float64), fine)
    return light, alpha * grown


def paler(light, keep=(0.12, 0.45), clean=0.5):
    grey = light @ LUMA
    ratio = grey / np.maximum(np.quantile(grey, clean), 1e-4) - 1.0
    return light, ramp(*keep, soft(ratio, max(grey.shape) / 256.0))


def shape(path, size):
    with Image.open(path) as opened:
        picture = opened.convert("RGBA")
    solid = picture.getchannel("A").point(lambda value: 255 if value > 24 else 0).getbbox()
    if solid is None or picture.getchannel("A").getextrema()[0] > 24:
        raise SystemExit(f"{path}: has no clear background to cut along")
    picture = picture.crop(solid)
    side = max(picture.width / size[0], picture.height / size[1])
    fitted = picture.getchannel("A").resize((max(1, int(picture.width / side)), max(1, int(picture.height / side))), Image.Resampling.LANCZOS)
    alpha = Image.new("L", size)
    alpha.paste(fitted, ((size[0] - fitted.width) // 2, (size[1] - fitted.height) // 2))
    return np.asarray(alpha, dtype=np.float64) / 255.0
