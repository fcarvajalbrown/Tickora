# Playtests by bots

`mine_bot playtest` plays the mine without pictures over many seeds, on up to six threads, and writes one report. The method and the reasons are in `research/bot-playtests.md`.

```
cargo run --release -p tickora-mine-mcp --example mine_bot -- playtest work/playtests/today --bots careful,human,hurried --seeds 2000
```

| Option | Meaning | Default |
| --- | --- | --- |
| `--bots` | Any of `straight`, `careless`, `careful`, `human`, `hurried`, `dawdler` | `careful,human,hurried` |
| `--tools` | `all`, or tools to forbid: `no-wind`, `no-run`, `no-crank`, `no-cans`, `no-props`, `no-wind+no-run`. `no-cans` never fetches fuel, so only the crank can win. `without-props` plays a mine with no loose props or propped roofs. Several, with commas, play the same seeds in each version and are compared | `all` |
| `--seeds` | A number, or a range such as `100..300` | `2000` |
| `--threads` | 1 to 6 | 6 |

- **It saves every run as it ends** in `runs.jsonl`. After a stop, the same command plays only what is missing. Another number of threads gives the same file and the same report.
- **A folder holds one set of rules.** Before anything else, a few games are played and their final hashes compared with `rules.txt`. If the mine or a bot has changed, the folder is refused.
- **`report.md`** has wins with 95% intervals (Wilson), how runs end and why, noise, hunts and tool use, and seeds worth watching.
- **`mine_bot compare <before> <after>`** compares two folders seed by seed with McNemar's exact test.
- **A report is only written when every run asked for is there.** Once, 21 of 2,000 runs were missing at the end and the report did not say so. The cause was not found and it did not happen again; now the command stops with an error, and the same command plays what is missing.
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
| `human` | Tiles, cans and props it has seen, the way to the lift from the chalk arrows when it makes for it, and the monster only when seen or heard, half a second late and forgotten after 8 s. It notices a cracking roof it can see or within 12 m. A sound through rock, the generator's hum too, is placed up to one tile wrong | As careful as it can be |
| `hurried` | As `human` | Runs whenever it believes the monster is not near, hides late, winds the lamp only when it is dark |
| `dawdler` | Everything | Burns every can before it goes to the lift. Then it cranks. It is there to find dead ends |
| `try-props` | As `human` | At its first two chances to use a prop, plays 4 futures with it and 4 without, and takes the better |
| `timberman` | Everything | The expert with the props. Carries them to the cracked roofs and props each, then plays as `careful` |

Bots decide once a tile, which adds up to 1.25 s at a walk to the reaction time.

What the human-like bots still know without seeing it: that a known tile has been closed by a roof fall, which is heard all over the mine, how far the cage has come, and whether the tank is empty while the lamps are dark. Until they have seen the way to the lift, they reckon it 20 tiles long.

The runner, statistics and report are in `crates/tickora-playtest` and know nothing about the mine. A game gives them a function that plays one seed and returns a `Record`.

## Results with the tools

The pickaxe and the thrown coal were removed after a test: `docs/research/mine-tools-test.md`. The timber props are in, but they miss the 3 points its rule asks for, and Felipe decides whether they stay for the shorter chases alone.

With the walk to the winch, 1,000 seeds a bot: `careful` wins 94.3% (92.7 to 95.6) and `human` 46.2% (43.1 to 49.3), with no dead end. With `no-cans`, where only the crank wins, 500 seeds a bot: 82.8% and 20.4%, no dead end and none out of time.

Before that change, 1,500 seeds a bot: `careful` wins 93.5%, `human` 45.7% (43.2 to 48.2) and `hurried` 3.0%. With props forbidden: 93.4%, 43.6% and 0.3%.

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

## The Stooper against the old monster

The same 1,000 seeds, before and after the director and hunter took the old monster's place. The careful bot plays well; the human-like bot is the one the 40 to 70% goal is about.

| Measure, per run | Careful, before | Careful, after | Human-like, before | Human-like, after |
| --- | --- | --- | --- | --- |
| Wins | 94.3% | 94.1% | 46.2% | 47.7% |
| Out of time | 4 | 2 | 21 | 13 |
| Dead ends | 0 | 0 | 0 | 0 |
| Encounters | 1.80 | 1.57 | 3.51 | 4.01 |
| Hunts | 0.48 | 0.33 | 1.82 | 1.94 |
| Seconds hunted | 7.8 | 4.0 | 30.4 | 22.2 |
| Longest quiet stretch, seconds | 82 | 75 | 59 | 58 |
| Seconds with it near or hunting | 14.4 | 9.4 | 47.0 | 42.5 |

It comes to look more often and holds on for less time. Over the human-like bot's runs it was sent to an area 5.1 times, called off 0.95 times, and lay in wait 0.35 times.
