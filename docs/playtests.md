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

## Fair, and how tense

The report has a part of this name, for each kind of bot. It measures the hunter as it is, before its new mind (`story/design/hunter-mind.md`, step 0). The bots' side does all of it, in `crates/tickora-mine-mcp/src/bots/fair.rs`; the mine does not know it is watched. Each game's lines are in `runs.jsonl` as soon as it ends, like the rest.

**A sign** is what tells the player that the hunter is there. Today these are all:

| Sign | Counts when |
| --- | --- |
| Its step, its growl, its cry when it begins a chase, the breath it lets out when it gives up, the taps when it stops to listen | It comes from where the hunter stands and reaches his ears above 10 percent of its full loudness, with distance and rock taken off |
| Its breathing, calm or hunting, which never stops | The same. In the open that is about 13.6 m calm and 16.3 m hunting |
| The sight of it | It is in the quarter of the view ahead of him, nothing stands between, and light falls on it: his lamp's, or a burning ceiling lamp's within 24 m |

No lamp is a sign today: lamps flicker when the fuel runs low, never because it is near. His own heartbeat and held breath, the growl from far off that is played when the entrance falls, and anything the Hide does are not counted.

| Number | In plain words |
| --- | --- |
| Without a sign | Of the times the hunter caught him, how many came with no sign between 3 s and 0.75 s before. A later one is too late to answer |
| Without a sign but its breath | The same, with the breathing left out. The breathing is nearly always there close by, so this is the harder test |
| Warned before the catch | How long before a catch its steps, voice or sight had already been reaching him, with no gap over 3 s. Its breathing is left out |
| Chased before the catch | How long the last hunt had lasted when it caught him: his time to get away. Under 0.75 s nobody can answer |
| Hides | He has stood still for 1 s without light, winding or cranking, while it hunts, comes to look or searches within 15 m and is not sure of him. The hide lasts from then until one of the next three |
| Found | It became sure of him, or caught him |
| Passed by | It gave up and went back to its rounds |
| He left | He went more than 3 m from the spot, lit a light, wound the lamp or cranked |
| Longest stretch without a sign | The longest time in a game in which nothing told him it was there. The older `longest quiet stretch` goes by distance and sight, not by what reaches him |
| Met the Stooper, the Mare | It was within 9 m, or within 24 m with nothing between, or hunted him |
| Met the Hide | It let go of the roof over him, or his lamp drove it off |
| Met all three | All of these in one game. Only a winner falls asleep and can meet the Mare, so this can never be above the share of wins. After a win the bot of the dream plays on until it meets her or the dream ends; result, time and hash are those of the mine |

A hide cut off by a roof fall or by the end of the time is not counted.

```
cargo run --release -p tickora-mine-mcp --example mine_bot -- playtest work/playtests/hunter-today --bots straight,careless,careful,human,hurried,dawdler,timberman --seeds 1000
```

Folders written before these numbers existed are refused, because their games do not hold them; `compare` still reads them.

### Today's hunter

7,000 games on GitHub's Linux computers, 1,000 for each bot, seeds 0 to 999, rules `96f5814636a9baba`. A push to `overnight/playtests` plays them again (`.github/workflows/playtests.yml`) and keeps the report and every game's line as artifacts of the run. Two runs of the same rules gave the same results in every count they share. No older folder of runs has these rules, so they were not compared with a run on Windows.

| Bot | Wins | Deaths by the hunter | Without a sign | Without a sign but its breath | Warned before the catch, median | Chased before the catch, median | Caught within 0.75 s of the chase |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `straight` | 0% | 1,000 | 0 | 0 | 3.8 s | 1.1 s | 38.0% |
| `careless` | 0% | 1,000 | 0 | 0 | 2.6 s | 0.8 s | 43.6% |
| `careful` | 93.4% | 60 | 0 | 0 | 6.3 s | 0.4 s | 83.3% |
| `human` | 40.9% | 569 | 0 | 0 | 7.8 s | 1.0 s | 43.6% |
| `hurried` | 4.8% | 861 | 0 | 0 | 20.7 s | 0.4 s | 54.0% |
| `dawdler` | 62.4% | 350 | 0 | 0 | 7.9 s | 0.4 s | 59.7% |
| `timberman` | 90.4% | 79 | 0 | 0 | 8.1 s | 0.4 s | 70.9% |

| Bot | Hides | Found | Passed by | He left | A hide lasts, median | Longest stretch without a sign, median | Met all three |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `straight` | 0 | | | | | 5.8 s | 0% |
| `careless` | 0 | | | | | 9.3 s | 0% |
| `careful` | 13 | 76.9% | 23.1% | 0% | 0.2 s | 42.6 s | 39.5% |
| `human` | 691 | 32.7% | 17.8% | 49.5% | 2.3 s | 38.9 s | 24.4% |
| `hurried` | 288 | 76.7% | 4.2% | 19.1% | 1.3 s | 10.7 s | 3.0% |
| `dawdler` | 315 | 17.5% | 65.7% | 16.8% | 0.7 s | 111.8 s | 60.7% |
| `timberman` | 42 | 31.0% | 28.6% | 40.5% | 1.8 s | 48.1 s | 65.6% |

**In plain words:**

- **You always hear it coming.** Not one of 3,919 deaths came without a step, a cry or a sight of it in good time. It walks all the time and its steps carry about 18 m in the open, so it cannot surprise anybody by being silent.
- **When it makes up its mind, it is often over at once.** Of the 569 deaths of the human-like bot, 248 (43.6%) came less than 0.75 s after its last hunt began. 59 of those were its first hunt of the game; in the other 189 it had hunted him before, lost him and got him again. You know that it is near, but not that it has seen you.
- **Standing still in the dark is a short gamble, not a hiding game.** The human-like bot did it 0.7 times a game, for about 2 s after the first second. It was found in a third of them and passed by in a sixth; in half the bot itself moved on.
- **Quiet is never long.** In half of the human-like bot's games the longest time without any sign of it was under 39 s, and in 9 of 10 under 65 s.

**What the new mind has to beat**, with the human-like bot unless another is named. The goals are those of `story/design/hunter-mind.md`.

| Number | Today | Goal |
| --- | --- | --- |
| Caught within 0.75 s of the chase | 43.6% (39.6 to 47.7), every bot 38% or more | 0 |
| Deaths without a sign | 0 of 569 (at most 0.7%) | Stay under 1 in 100. Today's hunter already does; a mind that stops, lurks and climbs can lose it |
| Wins | 40.9% (37.9 to 44.0) | 40 to 70%. It stands at the lower edge |
| Hides found | 32.7% (29.3 to 36.3) | 5 to 15% where the player keeps the rules, a guess of the plan |
| A hide lasts, middle half | 1.3 to 3.4 s | 20 to 45 s, a guess of the plan |

**Read with care:**

- The plan's step 1 names 47.7% as today's wins of the human-like bot. On today's mine it is 40.9%, so that step is compared with 40.9%. Which change took the difference was not looked for.
- `Found` and the length of a hide depend on the bots as much as on the hunter: no bot plans to hide in one place and wait. They need a bot that does before the goals of the plan can be tested.
- `careful` with 13 hides and `timberman` with 42 say little about hiding. Those that passed the `dawdler` by come from only 67 of its 1,000 games.
- The intervals treat every hide as independent, though some are from the same game.

### A roof that pins the hunter

The same 7,000 games with the roof on the hunter's back (rules `0193e8b58b6edb37`) against those above. The bots changed too: they also knock a prop out when the hunter is one tile from the roof on its way to them. So this measures both together.

| Bot | Wins before | Wins after | Gained and lost, seed by seed | p | Times it was pinned |
| --- | --- | --- | --- | --- | --- |
| `human` | 40.9% | 42.2% | 33 and 20 | 0.10 | 109, in 101 games |
| `hurried` | 4.8% | 4.8% | 8 and 8 | 1 | 159, in 147 games |
| `careful` | 93.4% | 93.4% | 0 and 0 | 1 | 0 |
| `dawdler` | 62.4% | 62.4% | 0 and 0 | 1 | 1 |
| `timberman` | 90.4% | 90.3% | 0 and 1 | 1 | 3 |
| `careless`, `straight` | 0% | 0% | | | 0 |

- **The human-like bot stays in the 40 to 70% that was asked for,** near its lower edge. The gain of 1.3 points may be chance.
- **In the 101 games where it pinned the hunter** it won 53, and 40 of the same seeds before.
- **Caught within 0.75 s of the chase:** 42.4% (38.4 to 46.6), against 43.6%. The roof does not mend that; the hunter's new mind has to.
- No bot plans a trap: they knock when the hunter happens to be right. What a person who waits for the moment gains is not measured.

### The first fright

The same 7,000 games with the Hide's one certain fright and the Mare that is heard and seen (rules `2da09ee5c6f16986`), against those with the pinning roof. What happens is in `docs/design/creatures.md`, "The first fright".

| Bot | Wins before | Wins after | Took a can | Startled | Heard the Mare | Glimpsed her | Hunts within 30 s | Caught within 30 s | Caught within 2 s |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `human` | 42.2% | 51.1% | 908 | 810 | 810 | 736 | 0 | 3 | 0 |
| `careful` | 93.4% | 91.1% | 1,000 | 982 | 982 | 908 | 0 | 0 | 0 |
| `dawdler` | 62.4% | 64.1% | 1,000 | 983 | 983 | 962 | 0 | 0 | 0 |
| `timberman` | 90.3% | 92.0% | 969 | 957 | 957 | 897 | 0 | 0 | 0 |
| `hurried` | 4.8% | 13.4% | 550 | 268 | 279 | 229 | 0 | 2 | 0 |
| `careless` | 0% | 0% | 1,000 | 0 | 0 | 0 | 0 | 0 | 0 |
| `straight` | 0% | 0% | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

- **Not every game has it.** 81% of the human-like bot's games do. In 92 it never took a can, and in 98 the hunter caught it between the can and the fright. Of its 1,000 games none that was won lacked the fright.
- **When:** half of its frights come within 14 s of the can and nine in ten within 48 s. The glimpse follows 22 s later in the middle.
- **It never came twice,** in no game of any bot, and nobody was caught in the two seconds after it. The three caught within 30 s walked into the hunter, which was going away and did not notice them.
- **The mine became easier** for the human-like bot, by 9 points. The 30 s without the hunter, a scream that no longer calls it and fewer visits of the Hide came together; which gave how much was not measured.
- **Where:** the human-like bot was startled in 64 places, the commonest in 80 games. The Mare is less varied: 28 places, but half of the glimpses are at the one crossing on the way to the lift, row 3, column 16.
- The bots do not hear the claws or see the Mare. Whether it frightens, they cannot say.

### Two more bulbs

One more bulb at the crossing, row 3 column 14, and one in the machine room, row 10 column 11 (`more-lamps`, off in the game; the reason is in `design/mine-pass-7.md`). 1,000 seeds a bot, each seed played both ways, on GitHub's Linux computers, rules `2da09ee5c6f16986`. The rows without the bulbs are those of the first fright, to the game.

| Bot | Wins without | Wins with | Lost and gained by the bulbs, seed by seed | Difference in points, 95% | p |
| --- | --- | --- | --- | --- | --- |
| `human` | 51.1% | 49.3% | 123 and 105 | -1.8 (-4.8 to 1.2) | 0.26 |
| `careful` | 91.1% | 89.5% | 71 and 55 | -1.6 (-3.8 to 0.6) | 0.18 |
| `dawdler` | 64.1% | 62.1% | 235 and 215 | -2.0 (-6.2 to 2.2) | 0.37 |
| `timberman` | 92.0% | 89.9% | 49 and 28 | -2.1 (-3.8 to -0.4) | 0.02 |
| `hurried` | 13.4% | 13.8% | 30 and 34 | 0.4 (-1.2 to 2.0) | 0.71 |
| `careless`, `straight` | 0% | 0% | 0 and 0 | 0 | 1 |

- **The bulbs make the mine a little harder, or nothing at all.** Four of the five bots that ever win lose about two points, and one gains less than half a point. Only `timberman` is beyond chance, and with seven bots compared one such row is expected about one time in seven.
- **The human-like bot stays in the 40 to 70% that was asked for.** Its deaths without a sign stay at none.
- Whether a person finds the crossing easier with a light over it, the bots cannot say: they know no fear of the dark.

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
