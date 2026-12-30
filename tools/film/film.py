import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time
import wave
from pathlib import Path

TICKS_PER_SECOND = 60
NO_OVERLAY = 'unexpected key "overlay"'
HERE = Path(__file__).resolve().parent


def parse_args(argv=None):
    parser = argparse.ArgumentParser(description="Film a game without a window: run a scenario, draw a picture for every second tick, render the sound of the same run and join both into one MP4. Run the same command again to go on after a stop.")
    parser.add_argument("program", type=Path, help="the game's program that runs scenarios")
    parser.add_argument("scenario", type=Path)
    parser.add_argument("--out", type=Path, required=True, help="the film to write, ending in .mp4")
    parser.add_argument("--every", type=int, default=2, help="ticks from one picture to the next; 2 gives 30 pictures a second")
    parser.add_argument("--size", default="960x540")
    parser.add_argument("--part", type=int, default=300, help="pictures drawn before they are joined and deleted")
    parser.add_argument("--quality", type=int, default=20, help="x264 constant rate factor, lower is better")
    parser.add_argument("--keep-free", type=float, default=10.0, metavar="GB", help="stop when the disk has less free space than this")
    parser.add_argument("--stop-if-file", type=Path, help="stop before the next part when this file is there")
    parser.add_argument("--stop-if-running", action="append", default=[], metavar="NAME", help="stop before the next part when a program of this name runs")
    parser.add_argument("--sheets", action="store_true", help="make the sheets for an agent when the film is done")
    return parser.parse_args(argv)


def run_ffmpeg(*arguments):
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-y", *map(str, arguments)], check=True)


def play(program, scenario, *options):
    command = [str(program), "scenario", *options, str(scenario)]
    done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", errors="replace")
    return done.returncode, done.stdout + done.stderr


def fingerprint(args, scenario):
    program = args.program.stat()
    told = [scenario["inputs"], scenario["run_to"], scenario["seed"], scenario.get("start"), args.every, args.size, args.part, args.quality, program.st_size, program.st_mtime_ns]
    return hashlib.sha256(json.dumps(told).encode()).hexdigest()


def reason_to_stop(args):
    free = shutil.disk_usage(args.out.parent).free / 1e9
    if free < args.keep_free:
        return f"{free:.1f} GB are free on the disk, under {args.keep_free}"
    if args.stop_if_file and args.stop_if_file.exists():
        return f"{args.stop_if_file} is there"
    if args.stop_if_running:
        running = subprocess.run(["tasklist"] if os.name == "nt" else ["ps", "-A"], capture_output=True, text=True, errors="replace").stdout.lower()
        for name in args.stop_if_running:
            if name.lower() in running:
                return f"{name} is running"
    return None


def asked_for(scenario, ticks, size, overlay):
    width, height = map(int, size.split("x"))
    more = {"overlay": True} if overlay else {}
    expect = [{"at": tick, "screenshot": f"frames/{tick:07d}", "viewport": "perspective", "width": width, "height": height, **more} for tick in ticks]
    return {**scenario, "run_to": max(ticks), "inputs": [batch for batch in scenario["inputs"] if batch["at"] < max(ticks)], "expect": expect}


def is_whole(picture):
    with picture.open("rb") as file:
        file.seek(-12, os.SEEK_END)
        return file.read()[4:8] == b"IEND"


def picture_of(work, tick):
    found = sorted((work / "frames" / f"{tick:07d}").glob("*.png"))
    return found[0] if found and found[0].stat().st_size > 12 and is_whole(found[0]) else None


def draw_part(args, scenario, work, ticks, state):
    missing = [tick for tick in ticks if picture_of(work, tick) is None]
    if not missing:
        return
    file = work / "part.json"
    file.write_text(json.dumps(asked_for(scenario, missing, args.size, state["overlay"])), encoding="utf-8")
    code, said = play(args.program, file, "--record")
    if code and state["overlay"] and NO_OVERLAY in said:
        print("this program is older than the overlay key: the film is without the game's text", flush=True)
        state["overlay"] = False
        return draw_part(args, scenario, work, ticks, state)
    if code:
        raise SystemExit(f"the game's program stopped with {code}:\n{said[-2000:]}")


def join_part(args, work, ticks, part):
    rate = f"{TICKS_PER_SECOND}/{args.every}"
    folder = work / "row"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir()
    for index, tick in enumerate(ticks):
        picture_of(work, tick).rename(folder / f"{index:05d}.png")
    making = part.with_suffix(".making.mp4")
    run_ffmpeg("-framerate", rate, "-i", folder / "%05d.png", "-c:v", "libx264", "-preset", "slow", "-crf", args.quality, "-aq-mode", "3", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-vf", "scale=out_color_matrix=bt709", making)
    making.replace(part)
    shutil.rmtree(folder)
    shutil.rmtree(work / "frames")


def render_sound(args, scenario, work):
    sound = work / "sound.m4a"
    if sound.exists() and (work / "hearing.json").exists():
        return
    file = work / "sound.json"
    file.write_text(json.dumps({**scenario, "expect": [{"at": 0, "entities": {"min": 0}}]}), encoding="utf-8")
    code, said = play(args.program, file, "--wav", str(work / "making.wav"), "--listen", "--json")
    if code:
        raise SystemExit(f"the sound could not be rendered, {code}:\n{said[-2000:]}")
    print(f"sound: {wav_seconds(work / 'making.wav'):.2f} s", flush=True)
    report = said[said.index('[{"file"'):]
    heard = json.JSONDecoder().raw_decode(report)[0][0]["hearing"]
    (work / "hearing.json").write_text(json.dumps(heard, indent=1), encoding="utf-8")
    run_ffmpeg("-i", work / "making.wav", "-c:a", "aac", "-b:a", "192k", work / "making.m4a")
    (work / "making.m4a").replace(sound)
    (work / "making.wav").unlink()


def wav_seconds(path):
    with wave.open(str(path)) as sound:
        return sound.getnframes() / sound.getframerate()


def join_film(args, work, parts):
    listed = work / "parts.txt"
    listed.write_text("".join(f"file '{part.name}'\n" for part in parts), encoding="utf-8")
    making = args.out.with_suffix(".making.mp4")
    run_ffmpeg("-f", "concat", "-safe", "0", "-i", listed, "-i", work / "sound.m4a", "-map", "0:v", "-map", "1:a", "-c", "copy", "-movflags", "+faststart", making)
    making.replace(args.out)


def clear(work):
    for made in [*work.glob("part_*.mp4"), work / "sound.m4a", work / "parts.txt", work / "part.json", work / "sound.json"]:
        made.unlink(missing_ok=True)


def probe(film):
    told = subprocess.run(["ffprobe", "-v", "error", "-count_packets", "-show_entries", "stream=codec_name,codec_type,nb_read_packets,duration,width,height", "-of", "json", str(film)], capture_output=True, text=True, check=True)
    return {stream["codec_type"]: stream for stream in json.loads(told.stdout)["streams"]}


def make_sheets(args):
    if not args.sheets:
        return 0
    return subprocess.run([sys.executable, str(HERE / "sheets.py"), str(args.out)]).returncode


def main(argv=None):
    args = parse_args(argv)
    args.out = args.out.resolve()
    args.program = args.program.resolve()
    args.out.parent.mkdir(parents=True, exist_ok=True)
    scenario = json.loads(args.scenario.read_text(encoding="utf-8"))
    scenario.setdefault("inputs", [])
    work = args.out.with_suffix(".parts")
    mark = work / "made-from.txt"
    print_of = fingerprint(args, scenario)
    if work.exists() and (not mark.exists() or mark.read_text() != print_of):
        shutil.rmtree(work)
    work.mkdir(exist_ok=True)
    mark.write_text(print_of)

    began = time.monotonic()
    if args.out.exists() and (work / "film.txt").exists():
        print(f"{args.out} is already made from this scenario and program")
        return make_sheets(args)
    (work / "film.txt").unlink(missing_ok=True)
    render_sound(args, scenario, work)
    ticks = list(range(0, scenario["run_to"], args.every))
    state = {"overlay": True}
    parts = []
    for number, first in enumerate(range(0, len(ticks), args.part)):
        part = work / f"part_{number:04d}.mp4"
        parts.append(part)
        if part.exists():
            continue
        reason = reason_to_stop(args)
        if reason:
            print(f"stopped before part {number}: {reason}. The same command goes on from here.")
            return 3
        of_part = ticks[first:first + args.part]
        draw_part(args, scenario, work, of_part, state)
        join_part(args, work, of_part, part)
        print(f"{min(first + args.part, len(ticks))} of {len(ticks)} pictures, {time.monotonic() - began:.0f} s", flush=True)
    join_film(args, work, parts)
    streams = probe(args.out)
    drawn = int(streams["video"]["nb_read_packets"])
    print(f"{args.out}: {drawn} pictures, {float(streams['video']['duration']):.2f} s of picture, {float(streams['audio']['duration']):.2f} s of sound, {time.monotonic() - began:.0f} s to make")
    if drawn != len(ticks):
        print(f"{len(ticks)} pictures were asked for", file=sys.stderr)
        return 1
    (work / "film.txt").write_text("done")
    clear(work)
    return make_sheets(args)


if __name__ == "__main__":
    sys.exit(main())
