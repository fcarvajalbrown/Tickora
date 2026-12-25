import argparse
from collections import deque
from pathlib import Path

SOLID = "#LGWkhxrRDX"
LANDING_OF = "L"
ENGINE = "G"
CAN = "F"
START = "t"


def read(path):
    return [list(line) for line in Path(path).read_text(encoding="utf-8").splitlines() if line]


def find(rows, symbol):
    return [(r, c) for r, row in enumerate(rows) for c, cell in enumerate(row) if cell == symbol]


def is_open(rows, tile):
    return 0 <= tile[0] < 21 and 0 <= tile[1] < len(rows[0]) and rows[tile[0]][tile[1]] not in SOLID


def around(tile):
    r, c = tile
    return [(r - 1, c), (r, c + 1), (r + 1, c), (r, c - 1)]


def distances(rows, tile):
    queue = deque(near for near in around(tile) if is_open(rows, near)) if not is_open(rows, tile) else deque([tile])
    found = dict.fromkeys(queue, 0)
    while queue:
        here = queue.popleft()
        for near in around(here):
            if is_open(rows, near) and near not in found:
                found[near] = found[here] + 1
                queue.append(near)
    return found


def beside(rows, found, tile):
    if is_open(rows, tile):
        return found.get(tile, 999)
    return min((found[near] for near in around(tile) if near in found), default=999)


def journeys(rows):
    engine, lift, start = (find(rows, symbol)[0] for symbol in (ENGINE, LANDING_OF, START))
    from_engine = distances(rows, engine)
    from_start = distances(rows, start)
    cans = find(rows, CAN)
    fuel = min(beside(rows, from_start, can) + beside(rows, from_engine, can) for can in cans)
    return {
        "start to can to generator": fuel,
        "generator to lift": beside(rows, from_engine, lift),
        "start to lift": beside(rows, from_start, lift),
    }


def main():
    parser = argparse.ArgumentParser(description="What each rock tile of the mine would save if it could be dug out.")
    parser.add_argument("layout")
    parser.add_argument("--best", type=int, default=12)
    options = parser.parse_args()
    rows = read(options.layout)
    now = journeys(rows)
    print("now", now)
    results = []
    for r in range(1, 20):
        for c in range(1, len(rows[0]) - 1):
            across = is_open(rows, (r, c - 1)) and is_open(rows, (r, c + 1))
            along = is_open(rows, (r - 1, c)) and is_open(rows, (r + 1, c))
            if rows[r][c] in "#W" and (across or along):
                before = rows[r][c]
                rows[r][c] = "."
                saved = {name: now[name] - steps for name, steps in journeys(rows).items()}
                rows[r][c] = before
                results.append((sum(saved.values()), (r, c), before, saved))
    for total, tile, before, saved in sorted(results, reverse=True)[: options.best]:
        print(tile, before, total, saved)


if __name__ == "__main__":
    main()
