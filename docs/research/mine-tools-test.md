# Mine tools: the keep-or-remove test

Bots played the mine with each tool allowed, forbidden, and absent from the map. The rules for keeping a tool are in `bot-playtests.md`. No person has played these versions.

## Verdict

| Tool | Verdict | Why |
| --- | --- | --- |
| Pickaxe | **Removed** | Helps nobody win. The human-like bot gains nothing, and the careful bot, the digging expert and the try-both bot all lose |
| Coal lumps | **Removed** | The human-like bot wins slightly less with them. Only the expert built to throw gains, which is not enough |
| Timber props | **Open, Felipe decides.** They stay in until he answers | On the shipped map they miss the 3 points the rule asks for, for every bot. What speaks for them is 10% to 12% less time hunted |
| Hand crank | Not on trial | It always stays |

The props fail two of the written rules on the shipped map ("The props again, on the shipped map" below): no bot gains 3 points, and the try-both bot loses 10.9 where no bot should lose more than 1. Only the rule that a tool which cuts chases stays until Felipe has seen the numbers keeps them. The +3.3 points for the hurried bot further down came from the old map, which still had the pickaxe and the coal.

## How it was run

- **Seeds:** 200000 upward, not used while tuning. All versions of a tool play the same seeds.
- **The human-like bot played 4,604 seeds a version, not the 10,000 planned.** The machine was busy. That gives a difference to about 1.5 points either way.
- **The other bots played 200 or 300 seeds,** so only large differences show.
- **"Try both"** stops at its first two chances to use a tool, plays 4 futures with and 4 without it using other random numbers, and takes the better.
- Intervals are 95%. About 15 comparisons were made, so one or so near the edge can be chance.
- **To run it again:** `tools/playtest/tool_test.sh` on commit `96ccee1`, the last with all three tools and the tested rules. It does not run on later commits.

## Wins

Differences are in points.

| Bot | Tool | Allowed | Forbidden | Difference | Seeds |
| --- | --- | --- | --- | --- | --- |
| human | pickaxe | 40.2% | 39.5% | +0.7 (-0.7 to +2.2) | 4,604 |
| human | props | 40.2% | 40.0% | +0.3 (-1.3 to +1.8) | 4,604 |
| human | lumps | 40.2% | 42.0% | -1.8 (-3.5 to -0.0) | 4,603 |
| hurried | pickaxe | 4.0% | 3.7% | +0.3 (-2.4 to +3.0) | 300 |
| hurried | props | 4.0% | 0.7% | **+3.3 (+1.1 to +5.6)** | 300 |
| hurried | lumps | 4.0% | 1.3% | +2.7 (+0.1 to +5.3) | 300 |
| careful | pickaxe | 82.3% | 91.7% | **-9.3 (-14.6 to -4.1)** | 300 |
| careful | props | 82.3% | 82.0% | +0.3 (-1.8 to +2.5) | 300 |
| careful | lumps | 82.3% | 82.3% | 0.0, the same result in every seed | 300 |
| digger, pickaxe expert | pickaxe | 80.5% | 92.0% | **-11.5 (-18.2 to -4.8)** | 200 |
| timberman, prop expert | props | 88.0% | 82.0% | +6.0 (-1.0 to +13.0) | 200 |
| thrower, coal expert | lumps | 91.0% | 81.5% | **+9.5 (+2.9 to +16.1)** | 200 |

With a tool absent from the map, the human-like bot gets the same differences: +0.8, +0.3 and -1.8. The careful bot played only 66 to 68 seeds that way, and no difference can be told from chance.

| Try both | Seeds with a chance | Futures won with | Without | Difference |
| --- | --- | --- | --- | --- |
| pickaxe | 201 of 300 | 38.3% | 47.4% | -6.6 (-10.9 to -2.3) |
| props | 239 of 300 | 30.4% | 39.0% | -7.4 (-11.2 to -3.6) |
| lumps | 173 of 300 | 39.9% | 42.5% | -0.7 (-5.9 to +4.6) |

It asks at the first chances only, so it says little about a tool saved for a better moment.

## Chases and deaths

Human-like bot, allowed and forbidden.

| Tool | Hunts a run | Seconds hunted | Difference in seconds | Out of time | Crushed |
| --- | --- | --- | --- | --- | --- |
| pickaxe | 1.75 and 1.73 | 28.4 and 27.2 | +1.1 (+0.2 to +2.1) | 70 and 58 | 93 and 112 |
| props | 1.75 and 1.95 | 28.4 and 38.0 | **-9.6 (-10.8 to -8.4)** | 70 and 168 | 93 and 1 |
| lumps | 1.75 and 1.66 | 28.4 and 28.2 | +0.1 (-1.0 to +1.2) | 70 and 60 | 93 and 110 |

- **Less hunting with props is not only from dying sooner.** In the 1,175 seeds won both ways it was 20.5 s against 25.4 s.
- **Deaths do not fall with props:** 2,681 caught or crushed with them, 2,595 without. Roofs replace some of the monster's kills.
- **No version left a player with no way to win.**

## Were the tools used?

Human-like bot, everything allowed, 4,604 seeds.

| Tool | Could use it | Worked when tried |
| --- | --- | --- |
| Pickaxe | 70.1% of seeds | 811 of 992 walls broken; the other 181 were left because the monster came |
| Props | 73.3% | 3,174 knocks tried. Of 2,971 moments to knock, the bot was free of the hunt 10 s later in 53%, against 37% of 4,961 with props forbidden |
| Lumps | 95.4% | 6,452 thrown; the monster came to look at one 349 times |

All three come up in more than half the seeds. Every dig that the monster did not interrupt broke its wall. The coal rarely drew the monster.

## The one change

A first round (seeds 100000 to 101499) found faults in our rules, and each tool was changed once:

| Tool | Fault | Change |
| --- | --- | --- |
| Pickaxe | Too slow and loud | 3 blows instead of 5, a blow's loudness 0.625 instead of 1.375, a breaking wall 1.125 instead of 1.75 |
| Props | Too few roofs held; bots died under roofs they had knocked loose | Two more propped roofs, at row 15, column 7 and row 16, column 12. Bots avoid any cracking roof |
| Lumps | Bots walked on at once, so the monster heard them instead | Bots stay quiet for 4 s after a throw, and dig noise is worth less to them |

The best single wall anywhere on the map saves 10 of 30 tiles on the way to the generator, and none shortens the way from there to the lift. Fuel is not scarce either: a run picks up 1.17 cans. So a pickaxe had little to give in this map.

## After the removal

The mine keeps the crank, the props and four propped roofs. The numbers are in the next section.

## The props again, on the shipped map

1,500 fresh seeds (500000 to 501499) a bot and version, on the final rules, with a human-like bot that no longer knows more than it has seen and heard (`docs/playtests.md`).

| Bot | Allowed | Forbidden | Difference in points | Seconds hunted a run | Difference in seconds |
| --- | --- | --- | --- | --- | --- |
| human | 45.7% | 43.6% | +2.1 (-0.6 to +4.7) | 34.2 and 38.8 | -4.7 (-6.8 to -2.6) |
| hurried | 3.0% | 0.3% | +2.7 (+1.8 to +3.5) | 111.7 and 123.5 | -11.8 (-19.5 to -4.1) |
| careful | 93.5% | 93.4% | +0.1 (-0.5 to +0.8) | 7.6 and 9.1 | -1.5 (-1.8 to -1.2) |

- **Try both, 300 seeds, 264 with a chance:** 38.8% of futures won with the props and 49.5% without, -10.9 points (-14.8 to -7.0).
- **Roofs no longer crush the human-like bot:** 1 of 1,500 runs, 0 with props forbidden. For the hurried bot 25 and 9.
- **Caught:** the human-like bot 769 times with props, 806 without.
- **No dead end** in these 9,000 runs, in 1,000 of the `dawdler` (80.5% won) or in 500 of the human-like bot without cans (19.0% won).
- An independent check on the shipped map before the last fixes (1,500 other seeds) found +0.5 (-2.4 to +3.3) for the human-like bot and +1.6 (+0.9 to +2.3) for the hurried one, also under 3.
- **To run it again:** `mine_bot playtest <folder> --bots careful,human,hurried --tools all,no-props --seeds 500000..501500`, the same with `--bots try-props --tools all --seeds 500000..500300`, then `tools/playtest/worth.py <folder>`.

## Limits

- Bots are not people. Throwing coal or digging may be fun without winning more.
- The hurried result rests on 12 wins against 2 in 300 runs.
- The coal was removed before the runs of the thrower and the hurried bot ended. Their results do not change its verdict: +2.7 is under the 3 points needed, and an expert alone does not count.
