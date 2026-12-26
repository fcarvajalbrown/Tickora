import argparse
import json
from pathlib import Path

import numpy as np
import soundfile
from scipy import signal

from measure import loudness, stereo, true_peak

TICKS_PER_SECOND = 60


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Cut a stretch of a recorded mix twice: as it was, and with one fright made again. The old sounds of the fright are taken out exactly, the room is turned down before the new hit, and the hit is laid over it. A plan in JSON names the files, times and levels.")
    parser.add_argument("plan", type=Path)
    parser.add_argument("--folder", type=Path, required=True, help="where the files named in the plan are")
    parser.add_argument("--as-it-was", type=Path, required=True)
    parser.add_argument("--made-again", type=Path, required=True)
    return parser.parse_args(argv)


def db(value):
    return 10 ** (value / 20)


def starts(listing, removed):
    events = [event for event in json.loads(Path(listing).read_text(encoding="utf-8"))["sounds"] if event["event"] == "start"]
    return [event for event in events if any(event["sound"] == sound and first <= event["tick"] <= last for sound, first, last in removed)]


def take_out(mix, rate, events, folder):
    left = mix.copy()
    for event in events:
        name = event["sound"]
        takes = sorted(Path(folder).glob(f"{name}.wav")) or sorted(Path(folder).glob(f"{name}_*.wav"))
        sound, own_rate = stereo(takes[event["take"]])
        positions = np.arange(0, len(sound) - 1, event["pitch"] * own_rate / rate)
        mono = np.interp(positions, np.arange(len(sound)), sound[:, 0])
        first = event["tick"] * rate // TICKS_PER_SECOND
        length = min(len(mono), len(left) - first)
        gains = [event["gain"] * db(gain) if gain is not None else 0.0 for gain in event["gain_db"]]
        left[first:first + length] -= mono[:length, None] * np.array(gains)
    return left


def cut(audio, rate, piece):
    first = int(piece["from"] * rate)
    part = audio[first:first + int(piece["seconds"] * rate)].mean(axis=1)
    part = part[np.arange(0, len(part) - 1, piece.get("pitch", 1.0)).astype(int)]
    part = part / np.abs(part).max()
    drive = piece.get("drive", 0.0)
    if drive:
        part = np.tanh(part * db(drive)) / np.tanh(db(drive))
    time = np.arange(len(part)) / rate
    rough = piece.get("rough_hz")
    if rough:
        part = part * (1 - piece["rough_depth"] * (0.5 + 0.5 * np.sin(2 * np.pi * rough * time)))
    if "highpass" in piece:
        part = signal.sosfilt(signal.butter(2, piece["highpass"], "high", fs=rate, output="sos"), part)
    rise = np.clip(time / piece.get("rise_s", 0.001), 0, 1)
    fall = np.clip((time[-1] - time) / piece.get("fall_s", 0.05), 0, 1)
    return part * rise * fall * db(piece["gain_db"])


def drop(piece, rate):
    time = np.arange(int(piece["seconds"] * rate)) / rate
    pitch = piece["to_hz"] + (piece["from_hz"] - piece["to_hz"]) * np.exp(-time / 0.06)
    return np.sin(2 * np.pi * np.cumsum(pitch) / rate) * np.exp(-time / piece["decay_s"]) * np.clip(time / 0.002, 0, 1) * db(piece["gain_db"])


def lay(track, sound, rate, piece):
    late = piece.get("other_ear_ms", 0.0)
    pan = piece.get("pan", 0.0)
    angle = (pan + 1) * np.pi / 4
    for channel, gain in enumerate((np.cos(angle), np.sin(angle))):
        far = (channel == 0) == (pan > 0) and pan != 0
        first = int((piece["at"] + (late / 1000 if far else 0.0)) * rate)
        end = min(len(track), first + len(sound))
        track[first:end, channel] += sound[:end - first] * gain * 2 ** 0.5


def room(dry, rate, tail):
    dice = np.random.default_rng(tail["seed"])
    length = int(tail["seconds"] * rate)
    fade = 10 ** (-3 * np.arange(length) / length)
    late = int(tail["late_ms"] / 1000 * rate)
    wet = np.zeros_like(dry)
    for channel in range(2):
        answer = np.concatenate([np.zeros(late), dice.standard_normal(length) * fade])
        answer /= np.sqrt((answer ** 2).sum())
        wet[:, channel] = signal.fftconvolve(dry[:, channel], answer)[: len(dry)]
    return signal.sosfilt(signal.butter(2, tail["lowpass"], fs=rate, output="sos"), wet, axis=0) * db(tail["gain_db"])


def turned_down(length, rate, quiet):
    points = [(0, 0), (quiet["from"], 0), (quiet["from"] + quiet["fall_s"], quiet["by_db"]), (quiet["until"], quiet["by_db"]), (quiet["until"] + quiet["rise_s"], 0), (length / rate, 0)]
    return db(np.interp(np.arange(length) / rate, *zip(*points)))[:, None]


def under(audio, ceiling_db):
    ceiling = db(ceiling_db)
    knee = ceiling * 0.7
    over = np.abs(audio) > knee
    soft = np.sign(audio) * (knee + (ceiling - knee) * np.tanh((np.abs(audio) - knee) / (ceiling - knee)))
    return np.where(over, soft, audio)


def main(argv=None):
    args = parse_args(argv)
    plan = json.loads(args.plan.read_text(encoding="utf-8"))
    here = args.folder
    mix, rate = stereo(here / plan["mix"])
    first, last = (int(edge * rate) for edge in plan["stretch"])
    bed = take_out(mix, rate, starts(here / plan["listing"], plan["remove"]), here / plan["sounds"])[first:last]
    bed = bed * turned_down(len(bed), rate, plan["quiet"])
    hit = np.zeros_like(bed)
    for piece in plan["hit"]:
        sound = drop(piece, rate) if "from_hz" in piece else cut(stereo(here / piece["file"])[0], rate, piece)
        lay(hit, sound, rate, piece)
    hit += room(hit, rate, plan["tail"])
    _, loud = loudness(hit, rate, 0.05)
    hit *= db(plan["hit_lufs"] - loud.max())
    after = np.zeros_like(bed)
    for piece in plan.get("after", []):
        lay(after, cut(stereo(here / piece["file"])[0], rate, piece), rate, piece)
    for path, audio in ((args.as_it_was, mix[first:last]), (args.made_again, under(bed + hit + after, plan["ceiling_db"]))):
        soundfile.write(str(path), audio, rate, subtype="PCM_24")
        print(f"{path.name}: true peak {true_peak(audio):.1f} dBTP")


if __name__ == "__main__":
    main()
