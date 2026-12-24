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
| `dead end` | The time was up and the player had no way left to win: no fuel in the tank, none carried, no can in reach, no landed cage, and no crank to use, because it was forbidden or the lift could not be reached |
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

## Results with the timber props

300 seeds a bot (1000 to 1299), pickaxe allowed in both columns:

| Bot | With | Forbidden | Difference, 95% interval | Roofs propped a run | Props knocked out a run |
| --- | --- | --- | --- | --- | --- |
| `careful` | 89.3% | 91.7% | -2.3 (-4.0 to -0.6) | 0.00 | 0.29 |
| `human` | 34.0% | 36.0% | -2.0 (-7.0 to 3.0) | 0.22 | 0.25 |
| `timberman` | 87.0% | 91.7% | -4.7 (-9.6 to 0.3) | 1.89 | 0.23 |

- **The props do not help any bot win either.**
- These runs came before one more rule: a bot no longer drops a roof that makes its own way to the lift more than 4 tiles longer. Its effect was not measured by itself.
- With 200 other seeds and longer walks to fetch a prop (4 tiles, now 2), `human` won 32.0% with props and 40.0% without.

## Results with the pickaxe

300 seeds a bot, on the rules with the pickaxe. Wins with it, and with it forbidden:

| Bot | With | Forbidden | Difference, 95% interval | Took it | Walls broken a run |
| --- | --- | --- | --- | --- | --- |
| `careful` | 95.7% | 95.0% | 0.7 (-0.3 to 1.6) | 100% | 0.00 |
| `human` | 39.0% | 41.3% | -2.3 (-8.6 to 3.9) | 77.3% | 0.20 |
| `digger` | 86.0% | 95.0% | -9.0 (-13.3 to -4.7) | 100% | 1.31 |

- **The pickaxe does not help any bot win.** For `careful` and `human` no difference was measured. Breaking every wall costs `digger` 9 points.
- **A bot digs only when the way through the wall is shorter by the time of the digging and 8 tiles more,** a price for the noise. Without the 8 tiles `careful` won 90.3% of the same seeds.
- In 200 earlier seeds, with the pickaxe further away, forbidden and absent gave the same results for all four bots tried.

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
