import argparse
import sys
from pathlib import Path

import numpy as np
import soundfile
from scipy import signal

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "audio_listen"))
from listen import k_weight, true_peak

BANDS = {"under_80": (20, 80), "80_300": (80, 300), "300_2k": (300, 2000), "2k_5k": (2000, 5000), "over_5k": (5000, 20000)}
QUIET_LUFS = -40.0


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Measure a fright in a recorded mix: how far the hit stands above what came before, how fast it arrives, what it is made of, where it sits and how quiet it was before it.")
    parser.add_argument("wav", type=Path)
    parser.add_argument("hits", nargs="+", help="name=seconds, the moment each hit starts")
    parser.add_argument("--span", type=float, default=1.5, help="seconds after the start that belong to the hit")
    return parser.parse_args(argv)


def stereo(path):
    audio, rate = soundfile.read(str(path), always_2d=True)
    return (np.repeat(audio, 2, axis=1) if audio.shape[1] == 1 else audio), rate


def loudness(audio, rate, window_s, hop_s=0.005):
    energy = np.concatenate([[0.0], np.cumsum((k_weight(audio, rate) ** 2).sum(axis=1))])
    window, hop = int(window_s * rate), int(hop_s * rate)
    starts = np.arange(0, len(audio) - window + 1, hop)
    return starts / rate, -0.691 + 10 * np.log10(np.maximum((energy[starts + window] - energy[starts]) / window, 1e-10))


def mean_lufs(values):
    return float(10 * np.log10(np.mean(10 ** (values / 10)))) if len(values) else float("-inf")


def band_db(audio, rate, low, high):
    freqs, power = signal.welch(audio.mean(axis=1), rate, nperseg=min(4096, len(audio)))
    return float(10 * np.log10(power[(freqs >= low) & (freqs < high)].sum() * (freqs[1] - freqs[0]) + 1e-12))


def roughness(audio, rate):
    outline = np.abs(signal.hilbert(audio.mean(axis=1)))
    outline = signal.decimate(signal.decimate(outline, 8), 8)
    freqs, power = signal.welch(outline - outline.mean(), rate / 64, nperseg=min(len(outline), 512))
    return float(100 * power[(freqs >= 30) & (freqs <= 150)].sum() / power[freqs >= 1].sum())


def measure(audio, rate, at, span=1.5):
    short_t, short = loudness(audio, rate, 0.05)
    long_t, long = loudness(audio, rate, 0.4)
    fine_t, fine = loudness(audio, rate, 0.02, 0.002)
    first = int(at * rate)
    hit = audio[first:first + int(span * rate)]
    before = audio[max(0, first - rate):first]
    within = short[(short_t >= at) & (short_t <= at + span)]
    earlier = short[(short_t >= at - 3) & (short_t <= at - 0.05)]
    rise = fine[(fine_t >= at) & (fine_t <= at + 0.5)]
    quiet = short[short_t <= at - 0.05][::-1] >= QUIET_LUFS
    bands = {name: band_db(hit[: rate // 2], rate, *edges) for name, edges in BANDS.items()}
    return {
        "before_10s_lufs": mean_lufs(long[(long_t >= at - 10) & (long_t <= at - 0.4)]),
        "before_1s_lufs": mean_lufs(short[(short_t >= at - 1) & (short_t <= at - 0.05)]),
        "loudest_in_3s_before_lufs": float(earlier.max()),
        "hit_lufs": float(within.max()),
        "jump_over_1s_before": float(within.max()) - mean_lufs(short[(short_t >= at - 1) & (short_t <= at - 0.05)]),
        "jump_over_loudest_before": float(within.max() - earlier.max()),
        "ms_to_3_lu_of_full": float(np.argmax(rise >= rise.max() - 3) * 2),
        "quiet_before_s": float((np.argmax(quiet) if quiet.any() else len(quiet)) * 0.005),
        "true_peak_dbtp": true_peak(hit),
        "left_right_correlation": float(np.corrcoef(hit[:, 0], hit[:, 1])[0, 1]),
        "roughness_percent": roughness(hit[int(0.05 * rate):int(0.45 * rate)], rate),
        "new_in_2k_5k_db": bands["2k_5k"] - band_db(before, rate, *BANDS["2k_5k"]),
        **{f"{name}_db": value for name, value in bands.items()},
    }


def main(argv=None):
    args = parse_args(argv)
    audio, rate = stereo(args.wav)
    hits = [(name, float(at)) for name, at in (hit.split("=") for hit in args.hits)]
    results = {name: measure(audio, rate, at, args.span) for name, at in hits}
    print(f"{'':26s}" + "".join(f"{name:>14s}" for name, _ in hits))
    for key in next(iter(results.values())):
        print(f"{key:26s}" + "".join(f"{results[name][key]:14.1f}" for name, _ in hits))


if __name__ == "__main__":
    main()
