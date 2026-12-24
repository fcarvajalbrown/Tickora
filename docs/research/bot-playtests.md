# Bot playtests: what a million runs can prove

Bots can prove that a game can be won, does not trap the player, does not crash its rules, and gets harder or easier where we meant it to. They cannot prove that it is frightening or worth 5 USD. So one million bot runs come first, as a gate, and Felipe's own playtest decides.

## Short answer

- **The careful bot plays about 6 mine games a second on one core.** At that speed, one million careful games take about 46 hours on one core, or about 7 hours on all twelve threads.
- **A million runs of a two-hour game do not fit.** Estimated at the measured speed, that is about 9 days on all twelve threads. For the first game, a run is one chapter, started from a saved point, plus a few thousand games from start to end.
- **Write our own small runner, with scripted bots.** We already have the hard part: a simulation that runs without graphics and repeats exactly from a seed.
- **A tool stays only if a bot that is allowed to use it does better than the same bot that is not.** The test is next.

## Keep or remove a tool

This is for the mine's hand crank, pickaxe, timber props and things to throw. The crank stays in any case; its test only proves that it works.

The method is called [restricted play](https://ojs.aaai.org/index.php/AIIDE/article/view/12513): to measure what a thing is worth, forbid it to one player and compare how often each wins. [Jaffe's thesis](https://digital.lib.washington.edu/researchworks/handle/1773/22797) argues that bots need not play like people for this, only about as well. The thresholds below are proposals of mine, not from a paper.

### Fix the bots first

The bots of today would fail every one of these tools, for reasons that have nothing to do with the tools:

- **None of them knows the tools.** Each needs a rule for when to use it.
- **The careful bot gives up when fuel and cans run out.** `escape` in `mine_bot.rs` returns at that point, which is exactly when the crank matters.
- **The careful bot was never crushed in 200 runs.** It only runs when chased, so props have little to save it from.
- **It knows where the monster is at all times.** Someone who already knows that needs a thrown stone less than a person does.
- **The two careless bots never win.** A tool can only help them, so they cannot show harm.

### The bots

| Bot | What it knows | Why it is in the test |
| --- | --- | --- |
| Careful | Everything, as today | Compares with the numbers we have |
| Human-like | Only what it saw or heard, with a reaction delay | The main judge: closest to a player |
| Hurried | As human-like, but runs often and plans little | Shows whether a tool saves a poor player |
| Expert, one per tool | Everything, and goes out of its way to use the tool | Shows whether the tool works at all |
| Try both | At a chance to use the tool, plays on both with and without it and keeps the better | Catches a tool that our written rules use badly |

"Try both" is a small form of Monte Carlo tree search. The simulation cannot copy its state today, so it replays the run up to that point, which is slower but needs no engine change. After the choice it must also vary something small, such as a short wait, and play several futures; otherwise it judges by one lucky outcome.

### The runs

Every bot plays the same 10,000 seeds in three versions:

1. **Allowed:** the tool is in the mine and the bot may use it.
2. **Forbidden:** the tool is in the mine and the bot may not use it. Allowed minus forbidden is the worth of the tool.
3. **Absent:** the tool is not in the mine. This shows whether placing it changed the map or the monster by itself.

Ten thousand runs give a win rate to within 1 point, and a difference to within about 1.3 points if the seeds did not help at all. Compare seed by seed, with McNemar's test, which looks only at seeds where the two versions ended differently. [Pairing can gain little](https://arxiv.org/abs/2409.02086) once two runs drift apart, so do not count on it. "Try both" plays about eight futures per seed, so it gets 1,000 seeds.

At the measured speed, 10,000 careful runs take about 4.5 minutes on twelve threads. The new bots will be slower or faster; that is not measured.

### The decision

| Check | Keep | Otherwise |
| --- | --- | --- |
| **Works** | The expert finishes the action in at least 95% of proper tries, with no crash and no trap | Fix it and test again. This is a bug, not a verdict |
| **Comes up** | The human-like bot can reach and use it in at least half of the seeds | Move it or add more, once, then test again |
| **Helps** | Allowed beats forbidden by at least 3 points for the human-like, the hurried or the try-both bot, and the 95% interval stays above 0 | Go to the false alarm checks |
| **Does not take over** | It adds at most 15 points, and forbidden runs still win | Weaken it; do not remove it |
| **Does no harm** | No bot loses more than 1 point, and no new dead ends | Fix the harm, then test again |

Remove a tool only when it works, comes up, and still helps nobody after the false alarm checks and one round of changes. If it helps only the expert, it is too hard to use well: change it once, then remove it.

Winning is not the only worth. A tool that changes the win rate little but clearly cuts chases or dead ends is not removed until Felipe has seen the numbers (question 4).

### Per tool

What each tool does below is my assumption where the mine has no rule for it yet.

| Tool | The bot's rule | Extra number | Special case |
| --- | --- | --- | --- |
| **Hand crank** | No fuel, no can in reach, lift not called or stopped: walk to the lift and crank; leave when the monster comes, then return | Runs that end with no way to win. The target is zero | Kept whatever the result. Also check that cranking is slower or louder than fuel, or nobody will need the generator |
| **Pickaxe** | Dig when the way through is shorter than the way round, and the monster is far enough away for the noise | Steps saved, and hunts started by the noise | Useless if nothing worth reaching is blocked. The mine stays connected however its three weak roofs fall, so test it with a shortcut or a store of cans behind rock |
| **Timber props** | Prop a weak roof on the planned way out before calling the lift, then run under it | Deaths by falling rock, and chases survived over a propped tile | Judge with the hurried bot, which runs. There are only three weak roofs |
| **Things to throw** | When the monster stands on the way or comes to look: throw to the far side, wait for it to go, move | Monster drawn away within 10 s, and hunts avoided | Judge with the human-like bot. Also count throws that bring the monster closer |

### When "unusable" is false

Before removing anything, rule these out:

1. **The bot never tried.** Under 1 use in 10 chances says nothing about the tool. Fix the rule.
2. **The expert or try-both bot gains, the others do not.** The worth is there; our rule or the design hides it.
3. **The bot already knows too much.** Blind it and test again.
4. **The bot cannot plan ahead.** Digging and propping pay off a minute later. A rule that looks a few seconds ahead will never choose them, so score a use at the end of the run.
5. **The bot always wins or always loses.** Tune the mine so that the forbidden version wins between 20% and 80%.
6. **Two tools do the same job.** Each looks useless while the other is there. Test each alone, then all together, then all but one.
7. **The bot walks past it.** A path search that treats rock as wall never considers digging.

The reverse error also exists. Bots do not see pictures, so a tool can pass and still be one that no player notices or understands. Felipe tries each surviving tool once, without being told how it works.

## What we measured

The merged mine, release build, on the Ryzen 5 5500 (6 cores, 12 threads), no graphics. Other builds were running at the same time, so a quiet PC should be faster.

| Bot | Result in 200 runs | Mean length | One core, per run | Runs a second | One million on one core |
| --- | --- | --- | --- | --- | --- |
| Straight to the lift | 200 caught | 10 s | 8.7 ms | 115 | 2.4 h |
| Careless | 200 caught | 20 s | 15.6 ms | 64 | 4.3 h |
| Careful | 132 escaped, 53 caught, 15 neither | 144 s | 165 ms | 6.1 | 45.8 h |
| Equal mix of the three | | | 63 ms | 15.8 | 17.5 h |

- **Twelve threads:** 39 careful runs a second, so 7.2 hours for a million; 2.9 hours for the equal mix. Worked out from the time per run over 1,200 seeds of each.
- **Six threads:** 19 careful runs a second over 600 seeds. Compilers took part of the PC during both tests, so the two do not show how speed grows with threads.
- **The careful bot over 1,200 seeds:** 829 escaped, 314 caught, 57 neither. That is 69%, between 66% and 72%.
- **The simulation alone** replays about 84,000 ticks a second on one core, near 1,400 times real time. The careful bot's own thinking is about 38% of its time.
- **Hashing the state** takes 2.3 millionths of a second a tick, about a fifth of the simulation. Bots could skip it, except in the runs that check replays.
- **Every one of the timed runs replayed to the same hash.**
- **The win rate is less certain than it looks:** 132 of 200 means between 59% and 72%.
- **For a two-hour game** at the same cost per tick, which is an estimate: 5.2 s a run on one core, 60 days for a million; about 9 days on twelve threads.

The timing used a throwaway program around the unchanged bots, linked to an existing build. It is not in the repository; step 1 below replaces it.

## What others do

- **Croteam, The Talos Principle.** The bot repeats solutions that people showed it, on each new build, and reports what it cannot solve. It finished the game in about 20 minutes where a person needs 4 to 5 hours, and played the [equivalent of 80,000 human hours](https://blog.playstation.com/2015/09/25/the-talos-principle-on-ps4-designing-ai-to-test-a-game-about-ai/). This is the closest case to ours: one small studio, one first-person game.
- **Ubisoft, The Division.** [Bots play missions and write reports](https://gdcvault.com/play/1026069), and walk the streets to measure speed.
- **EA.** [Its paper on learned bots](https://arxiv.org/abs/2307.11105) says to put scripted bots in place first and add learning only where needed, because a changing game forces retraining.
- **King, Candy Crush.** A network trained on players' moves [predicts how hard a level is](https://gwern.net/doc/reinforcement-learning/imitation-learning/2018-gudmundsson.pdf) better than tree search. It needs the play data of many people, which we do not have.
- **Angry Birds Dream Blast.** Bots were compared with 95,266 people on 168 levels. The bot's [best runs predicted people better than its average](https://arxiv.org/abs/2107.12061).
- **EA, The Sims Mobile.** A [fast copy of the rules without the game client](https://arxiv.org/abs/1811.06962) let search bots compare designs. In Tickora the real rules already run that way.
- **Microsoft, Go-Explore.** Going back to places already reached and exploring from there [covered a 1.5 km map in 10 hours on one machine](https://arxiv.org/abs/2209.00570) and beat learned curiosity.
- **Personas.** [Bots with different goals](https://arxiv.org/abs/1802.06881) stand for different kinds of player.
- **Skill.** Scrabble and a card game were tested with [weak, middle and strong bots, 100 games a pairing](https://arxiv.org/abs/1908.01423). Which cards strong bots use more than weak ones says what a card is for. The authors warn that this models planning, not sight or hand skill.
- **Needed mechanics.** One method [finds the actions that every winning run contains](https://arxiv.org/abs/1909.03094). For us: if every win uses one tool, it has become compulsory.
- **Dead ends.** Research checks that [every place a player can reach still leads to the goal or to a loss](https://pcgworkshop.com/archive/cooper2025softlocks.pdf).
- **Language models as players.** [One system finished 95% of tasks](https://arxiv.org/abs/2509.22170) in online role-playing games. They are far too slow for a million runs, and nothing found shows that they feel fear as people do.

No source found describes a studio using one million bot runs as a release check. The number is ours, and it buys something exact: see the next section.

## What a number of runs buys

| Runs | Win rate known to within | If a fault never appears, it happens in fewer than |
| --- | --- | --- |
| 200 | 6.6 points | 1 in 67 |
| 10,000 | 0.9 points | 1 in 3,300 |
| 100,000 | 0.3 points | 1 in 33,000 |
| 1,000,000 | 0.1 points | 1 in 333,000 |

At 95% confidence, for a win rate near 66%; the last column is the [rule of three](https://en.wikipedia.org/wiki/Rule_of_three_%28statistics%29). Balance needs only 10,000 runs. The million is for rare faults. It says how often our bots hit a fault, not how often people do: a million runs along one route find nothing beside it.

## Use, adapt, port or write

| Candidate | Verdict | Why |
| --- | --- | --- |
| Our `mine_bot` and scenario files | **Use and split up** | Already plays, wins and writes replays that repeat exactly |
| [Go-Explore](https://arxiv.org/abs/2209.00570) idea | **Port the idea** | Best fit for finding traps. A small loop: keep places reached, return, act at random |
| [treant](https://docs.rs/crate/treant/latest), tree search in Rust | **Not now** | Tree search tries many moves from one state, and ours cannot be copied yet. Look again if "try both" is too weak |
| [bonsai-bt](https://docs.rs/crate/bonsai-bt/latest), behaviour trees in Rust | **Not now** | Our bots are short functions that wait inside loops. A tree means rewriting them for no new result |
| big-brain, utility AI in Rust | **No** | Tied to the Bevy engine |
| [iv4XR and aplib](https://github.com/iv4xr-project/aplib), game test agents in Java | **Take ideas only** | Another language beside the game, with a bridge that costs speed |
| cargo-fuzz | **Later** | Good for damaged save and replay files; random keys rarely get far in the mine |
| Learned bots | **No, for now** | Retraining after each change; EA itself says scripts first |
| The runner: threads, checkpoints, report | **Write our own** | A few hundred lines at a guess, and it must know our seeds, hashes and replays |

## The bots and what they record

For the million, beside the five above:

- **Explorer:** goes for places and states no run has reached. Finds holes, traps and dead ends.
- **Masher:** random valid keys, often at bad moments. Finds broken rules.
- **Dawdler:** waits, turns back, does things in the wrong order. Finds dead ends.
- **Story:** repeats a run recorded by a person, as Croteam's did. Proves that each build can be finished.

**Every run records:** build, seed, bot, version of the rules, result, length, final hash, cause and place of death, time of each goal, chases and their length, closest approach of the monster, fuel and light left, each tool's chances, uses and effect, and longest time without progress.

**Totals:** a map of deaths, time and places never visited. **Saved whole:** the key presses of every crash, dead end and trap, and a few of each result, so that anyone can watch them again. The rest can be made again from its seed.

**Dead ends need their own check.** "Ran out of time" is not proof. When a run stalls, the try-both bot tries to win from there; if it never can, a person looks.

## The new check for "worth 5 USD"

**Gate 1: bots, about 1,000,000 runs on the build to be released.** For the first game, one run is one chapter from a saved start.

| Share | Bots | Must hold |
| --- | --- | --- |
| 500,000 | Human-like, hurried, careful | Win rate inside the range Felipe chose for each chapter |
| 300,000 | Explorer, dawdler | No dead ends, no holes, every place meant to be reached is reached |
| 150,000 | Masher | No crash of the rules |
| 50,000 | Tools allowed and forbidden, story | Every kept tool still passes; recorded runs still finish |

- Any crash, dead end or trap fails the gate. Fix it, run its saved key presses again, then a fresh million with new seeds.
- 10,000 runs are played a second time and must give the same hash.
- At least 1,000 runs go from start to end, with no load in between.
- Small changes in between get 10,000 runs, not a million.

**Gate 2: the real program, for hours.** The million runs have no graphics, sound or window. A bot must also play the packed game itself, from start to end, on Windows and Linux, and at 30 frames a second on a GTX 1080.

**Gate 3: Felipe plays it.** From start to end, on the packed build, without notes from us. He answers:

1. Did it frighten you, and where?
2. Where were you bored, lost or annoyed?
3. Did each tool make sense without being told?
4. How long did it take? The target stays 1.5 to 3 hours.
5. Would you pay 5 USD for it, had someone else made it?

His session is saved and compared with the bots. If he dies or stalls where they do not, the bots are wrong and get corrected. One player cannot set the range, so this is a check and not a proof.

**Gate 4: the shop.** Saves, settings, key remapping, subtitles, English and Spanish, trailer and real pictures, as in [five-dollar-game.md](five-dollar-game.md).

The older check also asked five strangers. Felipe's answer names bots and himself "and so on", so whether strangers stay is question 1.

## Build steps

1. **Runner:** a command that plays a range of seeds on several threads, writes one line per run, saves as it goes and continues after a stop. Check: 10,000 runs give the same lines on one thread and on six.
2. **Bots as a library:** move them out of the example file, one per file, with a switch that forbids a tool. Check: today's 132 and 53 come out again.
3. **Records and report:** the list above, with intervals and the seed-by-seed comparison.
4. **Human-like senses and reaction delay.** Check: it wins less than the careful bot.
5. **Crank, with its bot rule.** Check: no dead ends in 10,000 seeds.
6. **Pickaxe, props, throwing, one at a time,** each with its rule, its expert and the test above.
7. **Try both,** by replay. Needed before any tool is removed.
8. **Explorer, masher and dawdler.**
9. **First million on the mine,** in the night, below normal priority. Never while Felipe plays.
10. **Chapter starts,** once saving a game works, then the first game's own bots.

Steps 1 to 7 are enough to judge the four tools.

## What bots cannot prove

- That the game is frightening, tense or sad. Thomas Grip of Frictional says you have to [play it yourself and feel it](https://gamedeveloper.com/design/four-ways-to-design-for-horror-from-i-amnesia-i-dev-frictional-games).
- That a player understands what to do, notices a tool, or can read a sign in the dark.
- That controls, sound, pictures and text are good.
- That someone would pay. Even people [overstate it, by 21% on average](https://link.springer.com/article/10.1007/s11747-019-00666-6), when asked rather than charged.
- How long people take. Bots do not read notes, look around or hesitate.

## Not verified

- Papers were read through search summaries and abstracts, and in parts for the EA, Angry Birds, King, Jaffe and Zook ones. The Division talk, the figure in the language model paper and the 21% figure come from summaries only.
- Unity's figure of 25,000 simulated games in four hours for Rogue Racers appears in search results, but its page no longer shows it.
- No source was found on testing a tool's worth in a horror or stealth game, or on how often a weak bot wrongly fails a good tool.
- No published cost in money was found for any of these systems.
- The speed on a quiet PC, the speed of the new bots, and memory use were not measured.
- Nobody has checked yet whether the 15 runs that reached the time limit are dead ends; earlier notes count 6 without fuel and 9 running in circles.

## Questions for Felipe

1. **Do strangers stay in the check?** Recommended: yes, five of them, after the bots and you have passed it. Fear and price are the two things neither can settle: you know the game, and it is yours.
2. **How often should a first-time player survive a chapter?** Recommended: the human-like bot wins 40% to 70%. Below that the game repeats itself; above it the monster is no threat.
3. **Is one run a chapter?** Recommended: yes, plus 1,000 full games. A million full games would take weeks on this PC.
4. **If bots can use a tool but it does not help them win, does it go?** Recommended: yes, by your own rule, unless it clearly cuts chases or dead ends. Every tool kept has to be drawn, heard, explained and tested.
