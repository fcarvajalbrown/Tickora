# Playtests by bots

`mine_bot playtest` plays the mine without pictures over many seeds, on up to six threads, and writes one report. The method and the reasons are in `research/bot-playtests.md`.

```
cargo run --release -p tickora-mine-mcp --example mine_bot -- playtest work/playtests/today --bots careful,human,hurried --seeds 2000
```

| Option | Meaning | Default |
| --- | --- | --- |
| `--bots` | Any of `straight`, `careless`, `careful`, `human`, `hurried`, `dawdler` | `careful,human,hurried` |
| `--tools` | `all`, or tools to forbid: `no-wind`, `no-run`, `no-crank`, `no-cans`, `no-pickaxe`, `no-props`, `no-lumps`, `no-wind+no-run`. `no-cans` never fetches fuel, so only the crank can win. `without-pickaxe` plays a mine that has no pickaxe, weak walls or store at all, and `without-props` one with no loose props or propped roofs; `without-lumps` has no piles of coal. Several, with commas, play the same seeds in each version and are compared | `all` |
| `--seeds` | A number, or a range such as `100..300` | `2000` |
| `--threads` | 1 to 6 | 6 |

- **It saves every run as it ends** in `runs.jsonl`. After a stop, the same command plays only what is missing. Another number of threads gives the same file and the same report.
- **A folder holds one set of rules.** Before anything else, a few games are played and their final hashes compared with `rules.txt`. If the mine or a bot has changed, the folder is refused.
- **`report.md`** has wins with 95% intervals (Wilson), how runs end and why, noise, hunts and tool use, and seeds worth watching.
- **`mine_bot compare <before> <after>`** compares two folders seed by seed with McNemar's exact test.
- **A panic is a result:** the run is written down as `crashed` and the rest go on.

## Results

| Result | Meaning |
| --- | --- |
| `escaped`, `caught`, `crushed`, `shut_out` | As in the game |
| `dead end` | The time was up and the player had no way left to win: no fuel in the tank, none carried, no can in reach even by digging, no landed cage, and no crank to use, because it was forbidden or the lift could not be reached |
| `out of time` | The time was up and winning was still possible |

The time is ten minutes, twenty for the `dawdler`. Once a player has run out of all fuel it is thirty minutes more, so that a run without fuel nearly always ends in a win or a death.

The count `ran out of all fuel` includes players who were caught afterwards, `ticks at the crank` is how long the handle turned, and `lift cranked all the way` says the crank brought the cage.

## Bots

| Bot | What it knows | How it plays |
| --- | --- | --- |
| `straight` | The map | Runs to the lift without fuel. It must never win |
| `careless` | The map | Runs with the lamp lit |
| `careful` | Everything, and where the monster is | Keeps its distance and stays out of view. When out of fuel it cranks the lift, leaves when the monster is within 10 tiles, and comes back |
| `human` | Tiles it has seen, cans it has seen, the way to the lift from the chalk arrows, and the monster only when seen or heard, half a second late and forgotten after 8 s. A sound through rock is placed up to one tile wrong | As careful as it can be |
| `hurried` | As `human` | Runs whenever it believes the monster is not near, hides late, winds the lamp only when it is dark |
| `dawdler` | Everything | Burns every can before it goes to the lift. Then it cranks. It is there to find dead ends |
| `digger` | Everything | The expert with the pickaxe. Fetches it, breaks every weak wall, then plays as `careful` |
| `timberman` | Everything | The expert with the props. Carries them to the cracked roofs and props each, then plays as `careful` |
| `thrower` | Everything | The expert with the coal. Goes up to 14 tiles for coal whenever it has none, where the others go 2 |

Bots decide once a tile, which adds up to 1.25 s at a walk to the reaction time.

The runner, statistics and report are in `crates/tickora-playtest` and know nothing about the mine. A game gives them a function that plays one seed and returns a `Record`.

## Results with the three tools

600 seeds a bot (2000 to 2599). The number is the share of wins; the difference is all tools against that column, on the same seeds.

| Bot | All | No pickaxe | No props | No lumps | None in the mine |
| --- | --- | --- | --- | --- | --- |
| `careful` | 94.7% | 94.3% | 94.5% | 94.5% | 94.2% |
| `human` | 36.3% | 41.3% | 38.7% | 38.8% | 44.7% |
| All minus this, `human` | | -5.0 (-8.7 to -1.3) | -2.3 (-5.9 to 1.2) | -2.5 (-7.0 to 2.0) | -8.3 (-13.4 to -3.3) |

- **No tool helps any bot win, and the three together cost the human-like bot 8.3 points.** Alone, only the pickaxe has a loss that can be told from chance.
- **No run was a dead end** in these 9,000 (`careful`, `human` and `dawdler`, five versions).
- **The pickaxe loss may be the bot's fault.** Watching a run showed bots walking back and forth between a weak wall and the lift. They now make at most 4 digging trips. On 200 fresh seeds (3000 to 3199) after that, `human` won 37.0% with the pickaxe and 35.5% without: 1.5 points (-5.8 to 8.8), too few runs to say more.
- **`dawdler` won 46.3% with all tools and 77.8% without the pickaxe,** mostly because 126 runs ended at the clock: the cans behind an unbroken wall counted as fuel in reach, so it never got the extra time a player without fuel has. Out of fuel now means without digging. On the 200 fresh seeds it won 63.0% against 76.0%, with 3 timeouts. It opens the store and burns two cans more, and its winning runs are longer.
- `hurried` won 1 run of 200 with everything, 0 without the coal.

### The experts, while the tools were built

Each on the rules of that day, with later tools missing:

| Bot | Seeds | With its tool | Without | Difference, 95% interval |
| --- | --- | --- | --- | --- |
| `digger` | 300 | 86.0% | 95.0% | -9.0 (-13.3 to -4.7) |
| `timberman` | 300 | 87.0% | 91.7% | -4.7 (-9.6 to 0.3) |
| `thrower` | 200 | 94.0% | 95.0% | -1.0 (-3.0 to 1.0) |

## Results with the hand crank

5,000 seeds a bot, on the rules with the crank (`notes/overnight-decisions.md`).

| Bot | Wins | Caught or crushed | Out of time | Ran out of all fuel | Of those, won |
| --- | --- | --- | --- | --- | --- |
| `careful` | 94.2% | 255 | 37 | 1 | 1 |
| `human` | 43.9% | 2,663 | 143 | 1 | 0 |
| `hurried` | 0.7% | 4,650 | 316 | 3 | 0 |
| `dawdler` | 80.3% | 983 | 2 | 4,321 | 4,015 |
| `careless`, `straight` | 0% | 5,000 each | 0 | 0 | |
| `careful`, `no-cans` | 93.5% | 326 | 1 | 5,000 | 4,673 |
| `human`, `no-cans` | 18.0% | 4,098 | 0 | 4,974 | 902 |

- **No run was a dead end.** Before the crank, 1,219 of 2,000 `dawdler` runs were.
- **Three runs without fuel ran out of time** (`dawdler` 311 and 4092, `careful` without cans 2098). The lift was in reach and the crank partly turned in all three. The one looked at, 311, was a bot that kept its distance from the monster for 30 minutes.
- **Fuel is the better way.** The human-like bot wins 43.9% with cans and 18.0% without. The careful bot, which always knows where the monster is, wins nearly as often without, but its median win takes 313 s, against 124 s. Counting only wins within ten minutes it is 94.1% with cans and 79.6% without.

## Results before the crank

2,000 seeds a bot. Before is the mine whose monster did not hear the generator; after is with hearing and new numbers for the hunt (`notes/overnight-decisions.md`).

| Bot | Wins before | Wins after | Seed by seed, 95% interval | p |
| --- | --- | --- | --- | --- |
| `careful` | 89.6% | 94.2% | 4.5 points (2.9 to 6.2) | under 0.0001 |
| `human` | 21.1% | 43.0% | 21.8 points (19.1 to 24.5) | under 0.0001 |
| `hurried` | 0.9% | 0.7% | -0.2 points (-0.6 to 0.2) | 0.50 |
| `dawdler` | 0% | 0% | | |
| `careless`, `straight` | 0% | 0% | | |

Dead ends without fuel, after: 1,219 of 2,000 for the `dawdler` and 1 for the `careful` bot (seed 409). Before, only the `dawdler` had them, 1,251.
