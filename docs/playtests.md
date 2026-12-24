# Playtests by bots

`mine_bot playtest` plays the mine without pictures over many seeds, on up to six threads, and writes one report. The method and the reasons are in `research/bot-playtests.md`.

```
cargo run --release -p tickora-mine-mcp --example mine_bot -- playtest work/playtests/today --bots careful,human,hurried --seeds 2000
```

| Option | Meaning | Default |
| --- | --- | --- |
| `--bots` | Any of `straight`, `careless`, `careful`, `human`, `hurried`, `dawdler` | `careful,human,hurried` |
| `--tools` | `all`, or tools to forbid: `no-wind`, `no-run`, `no-wind+no-run`. Several, with commas, play the same seeds in each version and are compared | `all` |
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
| `dead end` | Ten minutes passed and the player had no way left to win: no fuel in the tank, none carried, no can in reach and no landed cage |
| `out of time` | Ten minutes passed and winning was still possible |

The count `stranded without fuel` includes players who were caught after running out.

## Bots

| Bot | What it knows | How it plays |
| --- | --- | --- |
| `straight` | The map | Runs to the lift without fuel. It must never win |
| `careless` | The map | Runs with the lamp lit |
| `careful` | Everything, and where the monster is | Keeps its distance and stays out of view. When out of fuel it goes to the lift and stays alive |
| `human` | Tiles it has seen, cans it has seen, the way to the lift from the chalk arrows, and the monster only when seen or heard, half a second late and forgotten after 8 s. A sound through rock is placed up to one tile wrong | As careful as it can be |
| `hurried` | As `human` | Runs whenever it believes the monster is not near, hides late, winds the lamp only when it is dark |
| `dawdler` | Everything | Burns every can before it goes to the lift. It is there to find dead ends |

Bots decide once a tile, which adds up to 1.25 s at a walk to the reaction time.

The runner, statistics and report are in `crates/tickora-playtest` and know nothing about the mine. A game gives them a function that plays one seed and returns a `Record`.
