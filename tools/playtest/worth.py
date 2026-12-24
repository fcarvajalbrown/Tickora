import argparse
import json
import math
from collections import defaultdict
from pathlib import Path

Z95 = 1.959964
BASE = "all"
TOOLS = ("pickaxe", "props", "lumps")
WITH = "futures with the tool"
WITHOUT = "futures without the tool"


def read(folders):
    runs = defaultdict(dict)
    for folder in folders:
        with open(Path(folder) / "runs.jsonl", encoding="utf-8") as lines:
            for line in lines:
                if line.endswith("\n"):
                    run = json.loads(line)
                    runs[run["bot"], run["variant"]][run["seed"]] = run
    return runs


def paired(first, second):
    seeds = first.keys() & second.keys()
    gained = sum(first[s]["won"] and not second[s]["won"] for s in seeds)
    lost = sum(second[s]["won"] and not first[s]["won"] for s in seeds)
    count = len(seeds)
    if count == 0:
        return None
    value = (gained - lost) / count
    reach = Z95 * math.sqrt(max(gained + lost - (gained - lost) ** 2 / count, 0)) / count
    return count, 100 * value, 100 * (value - reach), 100 * (value + reach)


def points(result):
    if result is None:
        return "-"
    count, value, low, high = result
    return f"{value:+.1f} ({low:+.1f} to {high:+.1f}), {count}"


def rate(runs):
    return f"{100 * sum(run['won'] for run in runs.values()) / len(runs):.1f}%"


def worth(runs):
    rows = ["| Bot | Tool | Allowed | Forbidden | Absent | Allowed minus forbidden, seeds | Allowed minus absent, seeds |"]
    rows.append("| --- " * 7 + "|")
    for bot in sorted({bot for bot, _ in runs}):
        allowed = runs.get((bot, BASE), {})
        for tool in TOOLS:
            forbidden = runs.get((bot, f"no-{tool}"), {})
            absent = runs.get((bot, f"without-{tool}"), {})
            if not allowed or not (forbidden or absent):
                continue
            rates = " | ".join(rate(group) if group else "-" for group in (allowed, forbidden, absent))
            rows.append(
                f"| {bot} | {tool} | {rates} | {points(paired(allowed, forbidden))} | {points(paired(allowed, absent))} |"
            )
    return rows


def futures(runs):
    rows = ["| Bot | Seeds asked | Won with the tool | Won without | Difference, 95% interval by seed |"]
    rows.append("| --- " * 5 + "|")
    for (bot, variant), group in sorted(runs.items()):
        gaps = []
        wins = [0, 0, 0, 0]
        for run in group.values():
            counts = run["counts"]
            shares = []
            for index, name in enumerate((WITH, WITHOUT)):
                played, won = counts.get(name, 0), counts.get(f"{name}, won", 0)
                wins[2 * index] += played
                wins[2 * index + 1] += won
                shares.append(won / played if played else None)
            if None not in shares:
                gaps.append(shares[0] - shares[1])
        if len(gaps) < 2:
            continue
        mean = sum(gaps) / len(gaps)
        spread = math.sqrt(sum((gap - mean) ** 2 for gap in gaps) / (len(gaps) - 1))
        reach = Z95 * spread / math.sqrt(len(gaps))
        rows.append(
            f"| {bot}, {variant} | {len(gaps)} | {100 * wins[1] / wins[0]:.1f}% of {wins[0]} | "
            f"{100 * wins[3] / wins[2]:.1f}% of {wins[2]} | "
            f"{100 * mean:+.1f} ({100 * (mean - reach):+.1f} to {100 * (mean + reach):+.1f}) |"
        )
    return rows


def chases(runs):
    rows = ["| Bot | Tool | Hunts a run, allowed and forbidden | Seconds hunted a run | Difference in seconds | Dead ends | Out of time | Crushed |"]
    rows.append("| --- " * 8 + "|")
    for bot in sorted({bot for bot, _ in runs}):
        allowed = runs.get((bot, BASE), {})
        for tool in TOOLS:
            forbidden = runs.get((bot, f"no-{tool}"), {})
            seeds = sorted(allowed.keys() & forbidden.keys())
            if len(seeds) < 2:
                continue
            pair = ([allowed[s] for s in seeds], [forbidden[s] for s in seeds])
            hunted = [[run["counts"].get("hunted ticks", 0) / 60 for run in group] for group in pair]
            gaps = [first - second for first, second in zip(*hunted)]
            mean = sum(gaps) / len(gaps)
            spread = math.sqrt(sum((gap - mean) ** 2 for gap in gaps) / (len(gaps) - 1))
            reach = Z95 * spread / math.sqrt(len(gaps))
            cells = [
                " and ".join(f"{sum(r['counts'].get('hunts', 0) for r in g) / len(g):.2f}" for g in pair),
                " and ".join(f"{sum(group) / len(group):.1f}" for group in hunted),
                f"{mean:+.1f} ({mean - reach:+.1f} to {mean + reach:+.1f})",
            ]
            for end in ("dead end", "out of time", "crushed"):
                cells.append(" and ".join(str(sum(r["result"] == end for r in g)) for g in pair))
            rows.append(f"| {bot} | {tool} | " + " | ".join(cells) + " |")
    return rows


def counts(runs, skip=("ticks", "cm", "noises", "futures")):
    names = sorted({name for group in runs.values() for run in group.values() for name in run["counts"]})
    names = [name for name in names if not any(word in name for word in skip)]
    rows = ["| Bot | Count | Total | Share of runs |", "| --- | --- | --- | --- |"]
    for (bot, variant), group in sorted(runs.items()):
        ends = defaultdict(int)
        for run in group.values():
            ends[run["result"]] += 1
        ended = ", ".join(f"{result} {count}" for result, count in sorted(ends.items()))
        rows.append(f"| {bot}, {variant} | {ended} | {len(group)} | |")
        for name in names:
            values = [run["counts"].get(name, 0) for run in group.values()]
            if any(values):
                share = 100 * sum(value != 0 for value in values) / len(values)
                rows.append(f"| {bot}, {variant} | {name} | {sum(values)} | {share:.1f}% |")
    return rows


def main():
    parser = argparse.ArgumentParser(description="What each tool of the mine is worth to the bots.")
    parser.add_argument("folders", nargs="+", help="folders written by mine_bot playtest")
    parser.add_argument("--counts", action="store_true", help="also print what happened in the runs")
    options = parser.parse_args()
    runs = read(options.folders)
    rows = worth(runs) + [""] + futures(runs) + [""] + chases(runs)
    if options.counts:
        rows += [""] + counts(runs)
    print("\n".join(rows))


if __name__ == "__main__":
    main()
