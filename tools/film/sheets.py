import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

SMALL = (96, 54)
RATE = 48_000
LABEL = 22
GAP = 6
BACK = (58, 58, 62)
INK = (238, 238, 238)
FAINT = (150, 150, 156)
MARK = (90, 220, 255)
NEAR = [-1.0, -0.5, -0.2, -0.1, -0.067, -0.033, 0.0, 0.033, 0.067, 0.1, 0.133, 0.2, 0.3, 0.5, 1.0, 2.0]


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Turn a film into what a reader of pictures needs: sheets of frames in time with the second under each frame, close sheets around the moments of change, and a picture of its sound with a list of the loud moments.")
    parser.add_argument("film", type=Path)
    parser.add_argument("--every", type=float, default=1.0, help="seconds between the frames of the plain sheets")
    parser.add_argument("--moments", default="", help="seconds to look at closely, such as 12.5,34; without it the largest changes are found")
    parser.add_argument("--find", type=int, default=6, help="how many changes to find")
    parser.add_argument("--columns", type=int, default=5)
    parser.add_argument("--rows", type=int, default=6)
    parser.add_argument("--width", type=int, default=384)
    parser.add_argument("--loud", type=int, default=20, help="how many loud moments to list")
    return parser.parse_args(argv)


def told_by_ffprobe(film):
    done = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_type,width,height,r_frame_rate,nb_frames", "-of", "json", str(film)], capture_output=True, text=True, check=True)
    video = next(stream for stream in json.loads(done.stdout)["streams"] if stream["codec_type"] == "video")
    top, bottom = map(int, video["r_frame_rate"].split("/"))
    return video["width"], video["height"], top / bottom


def small_frames(film):
    width, height = SMALL
    done = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-i", str(film), "-vf", f"scale={width}:{height}:flags=area", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True)
    return np.frombuffer(done.stdout, np.uint8).reshape(-1, height, width, 3)


def frames_at(film, numbers, width, height):
    wanted = sorted(set(numbers))
    chosen = "+".join(f"eq(n\\,{number})" for number in wanted)
    done = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-i", str(film), "-vf", f"select='{chosen}',scale={width}:{height}", "-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True)
    pictures = np.frombuffer(done.stdout, np.uint8).reshape(-1, height, width, 3)
    return dict(zip(wanted, map(Image.fromarray, pictures)))


def colour_shares(frames):
    bins = 24
    shares = np.empty((len(frames), 3 * bins))
    for index, frame in enumerate(frames):
        for channel in range(3):
            counts = np.bincount((frame[:, :, channel].ravel().astype(int) * bins) // 256, minlength=bins)
            shares[index, channel * bins:(channel + 1) * bins] = np.cumsum(counts) / counts.sum()
    return shares


def changes(frames, rate):
    shares = colour_shares(frames)
    reach = max(2, round(rate * 0.12))
    steps = np.zeros(len(frames))
    for index in range(reach, len(frames) - reach):
        steps[index] = np.abs(shares[index + reach - 1] - shares[index - reach]).mean() * 100
    return steps


def sharpest(frames, near, reach):
    first, last = max(1, near - reach), min(len(frames) - 1, near + reach)
    steps = [np.abs(frames[index].astype(int) - frames[index - 1]).mean() for index in range(first, last + 1)]
    return first + int(np.argmax(steps))


def largest(curve, count, apart, least=0.0):
    left = curve.astype(float).copy()
    found = []
    while len(found) < count and left.max() > least:
        at = int(left.argmax())
        found.append(at)
        left[max(0, at - apart):at + apart + 1] = -np.inf
    return sorted(found)


def lay_out(pictures, labels, columns, out, title, size, marked=()):
    width, height = size
    rows = (len(pictures) + columns - 1) // columns
    sheet = Image.new("RGB", (columns * (width + GAP) + GAP, LABEL + rows * (height + LABEL + GAP) + GAP), BACK)
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(15)
    draw.text((GAP, 3), title, fill=INK, font=font)
    for index, (picture, label) in enumerate(zip(pictures, labels)):
        x = GAP + index % columns * (width + GAP)
        y = LABEL + GAP + index // columns * (height + LABEL + GAP)
        sheet.paste(picture, (x, y))
        draw.text((x + 2, y + height + 2), label, fill=MARK if index in marked else INK, font=font)
    sheet.save(out)
    print(out)


def sound_of(film):
    done = subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-i", str(film), "-map", "0:a", "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True)
    return np.frombuffer(done.stdout, np.float32).reshape(-1, 2)


def loudness(film):
    done = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-nostdin", "-i", str(film), "-map", "0:a", "-af", "ebur128=peak=true", "-f", "null", "-"], capture_output=True, text=True, errors="replace")
    summary = done.stderr[done.stderr.rindex("Summary:"):]
    return {line.split(":")[0].strip(): line.split(":")[1].strip() for line in summary.splitlines() if ":" in line and line.split(":")[1].strip()}


def levels(sound, hop):
    count = len(sound) // hop
    power = (sound[: count * hop].astype(np.float64) ** 2).mean(axis=1).reshape(count, hop).mean(axis=1)
    return 10 * np.log10(power + 1e-10)


def spectrum(sound, columns, rows):
    window = 4096
    mono = sound.mean(axis=1)
    centres = np.linspace(0, max(1, len(mono) - window), columns).astype(int)
    padded = np.concatenate([mono, np.zeros(window)])
    shape = np.hanning(window)
    freqs = np.fft.rfftfreq(window, 1 / RATE)
    edges = np.geomspace(40, 16_000, rows + 1)
    places = np.searchsorted(freqs, edges)
    picture = np.empty((rows, columns))
    for column, start in enumerate(centres):
        power = np.abs(np.fft.rfft(padded[start:start + window] * shape)) ** 2
        total = np.concatenate([[0], np.cumsum(power)])
        for row in range(rows):
            low, high = places[row], max(places[row] + 1, places[row + 1])
            picture[row, column] = (total[high] - total[low]) / (high - low)
    return 10 * np.log10(picture[::-1] + 1e-9), edges


def heat(values):
    stops = np.array([[8, 8, 14], [58, 20, 90], [150, 44, 100], [226, 96, 52], [250, 190, 80], [255, 252, 220]], float)
    low, high = np.percentile(values, 5), np.percentile(values, 99.7)
    place = np.clip((values - low) / max(high - low, 1), 0, 1) * (len(stops) - 1)
    under = np.minimum(place.astype(int), len(stops) - 2)
    share = (place - under)[..., None]
    return (stops[under] * (1 - share) + stops[under + 1] * share).astype(np.uint8)


def picture_of_sound(film, sound, level, hop, loud, moments, seconds, size, out, title):
    left, across = 70, 1800
    strip, tall, low = round(across / 15 * size[1] / size[0]), 330, 200
    sheet = Image.new("RGB", (left + across + 20, LABEL + strip + tall + low + 100), BACK)
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(14)
    draw.text((GAP, 3), title, fill=INK, font=font)
    place = lambda second: left + second / seconds * across
    top = LABEL + 4
    rate = told_by_ffprobe(film)[2]
    middles = [(index + 0.5) * seconds / 15 for index in range(15)]
    shown = frames_at(film, [round(middle * rate) for middle in middles], across // 15 - 2, strip)
    for index, middle in enumerate(middles):
        sheet.paste(shown[round(middle * rate)], (left + index * across // 15 + 1, top))
    top += strip + 6
    values, edges = spectrum(sound, across, tall)
    sheet.paste(Image.fromarray(heat(values)), (left, top))
    for hertz in (100, 300, 1000, 3000, 10_000):
        y = top + tall - round(np.log(hertz / edges[0]) / np.log(edges[-1] / edges[0]) * tall)
        draw.text((8, y - 8), f"{hertz} Hz", fill=INK, font=font)
        draw.line((left - 6, y, left, y), fill=INK)
    top += tall + 30
    for db in (-60, -40, -20, 0):
        y = top + round(-db / 70 * low)
        draw.line((left, y, left + across, y), fill=(84, 84, 90))
        draw.text((8, y - 8), f"{db} dB", fill=INK, font=font)
    points = [(place(index * hop / RATE), top + min(low, -value / 70 * low)) for index, value in enumerate(level)]
    draw.line(points, fill=(120, 230, 140), width=1)
    for number, at in enumerate(loud, 1):
        x = place(at * hop / RATE)
        draw.line((x, top - 8, x, top), fill=INK)
        draw.text((x - 6, top - 26), str(number), fill=INK, font=font)
    for moment in moments:
        draw.line((place(moment), top, place(moment), top + low), fill=MARK)
    step = next(step for step in (1, 2, 5, 10, 20, 60) if seconds / step <= 32)
    for second in range(0, int(seconds) + 1, step):
        x = place(second)
        draw.line((x, top + low, x, top + low + 6), fill=INK)
        draw.text((x - 8, top + low + 8), str(second), fill=INK, font=font)
    draw.text((left, top + low + 26), "seconds. Numbers: loud moments, in the list. Blue lines: moments of change in the picture.", fill=FAINT, font=font)
    sheet.save(out)
    print(out)


def started_near(sounds, second, reach=0.2):
    return sorted({sound["sound"] for sound in sounds if sound["event"] == "start" and abs(sound["tick"] / 60 - second) <= reach})


def main(argv=None):
    args = parse_args(argv)
    film = args.film.resolve()
    stem = film.with_suffix("")
    for old in film.parent.glob(f"{film.stem}.sheet_*.png"):
        old.unlink()
    for old in film.parent.glob(f"{film.stem}.moment_*.png"):
        old.unlink()
    wide, tall, rate = told_by_ffprobe(film)
    size = (args.width, round(args.width * tall / wide))
    small = small_frames(film)
    seconds = len(small) / rate
    curve = changes(small, rate)
    if args.moments:
        moments = [round(float(text) * rate) for text in args.moments.split(",")]
    else:
        reach = round(rate * 0.2)
        moments = [sharpest(small, near, reach) for near in largest(curve, args.find, round(rate * 1.5), 1.0)]

    numbers = [min(len(small) - 1, round(index * args.every * rate)) for index in range(int(seconds / args.every) + 1)]
    pictures = frames_at(film, numbers, *size)
    each = args.columns * args.rows
    for page, first in enumerate(range(0, len(numbers), each), 1):
        shown = numbers[first:first + each]
        lay_out([pictures[number] for number in shown], [f"{number / rate:.1f} s" for number in shown], args.columns, Path(f"{stem}.sheet_{page:02d}.png"), f"{film.name}, a frame each {args.every:g} s", size)
    for page, moment in enumerate(moments, 1):
        shown = [min(len(small) - 1, max(0, moment + round(offset * rate))) for offset in NEAR]
        close = frames_at(film, shown, *size)
        labels = [f"{number / rate:.2f} s  ({(number - moment) / rate:+.2f})" for number in shown]
        lay_out([close[number] for number in shown], labels, 4, Path(f"{stem}.moment_{page:02d}.png"), f"{film.name}, close to {moment / rate:.2f} s", size, {NEAR.index(0.0)})

    sound = sound_of(film)
    hop = RATE // 20
    level = levels(sound, hop)
    loud = largest(level, args.loud, 14, float(np.median(level)) + 3)
    heard_file = film.with_suffix(".parts") / "hearing.json"
    sounds = json.loads(heard_file.read_text(encoding="utf-8"))["sounds"] if heard_file.exists() else []
    measured = loudness(film)
    title = f"{film.name}: {measured.get('I')} integrated, true peak {measured.get('Peak')}, range {measured.get('LRA')}"
    picture_of_sound(film, sound, level, hop, loud, [moment / rate for moment in moments], seconds, size, Path(f"{stem}.sound.png"), title)

    lines = [f"{film.name}: {len(small)} pictures, {rate:g} a second, {seconds:.2f} s, {wide}x{tall}", title, "", "Moments of change in the picture, by how far its colours move in a quarter of a second:"]
    lines += [f"  {page}. {moment / rate:7.2f} s  {curve[max(0, moment - 6):moment + 7].max():5.1f}  {', '.join(started_near(sounds, moment / rate))}" for page, moment in enumerate(moments, 1)]
    brightness = small.reshape(len(small), -1).mean(axis=1)
    black = brightness < 1.5
    lines += ["", f"Pictures that are black: {int(black.sum())} of {len(small)}. Mean brightness of 255: {brightness.mean():.1f}.", "", "Loud moments, in decibels of full scale over 50 ms, with the sounds that start there:"]
    lines += [f"  {number:2d}. {at * hop / RATE:7.2f} s  {level[at]:6.1f} dB  {', '.join(started_near(sounds, at * hop / RATE))}" for number, at in enumerate(loud, 1)]
    if sounds:
        starts = {}
        for one in sounds:
            if one["event"] == "start":
                starts.setdefault(one["sound"], []).append(one["tick"] / 60)
        lines += ["", "Every sound that starts, with its seconds:"]
        lines += [f"  {name}: {len(times)} times, {' '.join(f'{time:.1f}' for time in times[:40])}" for name, times in sorted(starts.items())]
    told = Path(f"{stem}.txt")
    told.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(told)
    return 0


if __name__ == "__main__":
    sys.exit(main())
