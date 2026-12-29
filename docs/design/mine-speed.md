# How fast the mine is

Pass 11 of `game-production-steps`, measured after pass 7. It corrects the numbers of [mine-pass-7.md](mine-pass-7.md) and [mine-light.md](mine-light.md). The goal: the slowest 1% of pictures under 33.3 ms at 1920x1080 on a GTX 1080, by the sum card x 1.43 plus processor x 1.25, measured on an RTX 3060.

## Were the 60 ms real

**No. The card was asleep.** The look at row 5, column 20, north, 64,164 triangles:

| Picture | Clock of the card | Card, ms |
| --- | --- | --- |
| 1st to 3rd after a jump | 240 to 380 MHz | 45 to 49 |
| 200th | 1,912 MHz | **4.4** |

This one table was taken beside other programs; the quiet run below gives 4.36 ms for the same look. Every pass is about ten times slower at the low clock, bloom and grading too, which draw no mesh. The old tool jumped from tile to tile, drew one picture that it did not count and then counted three. Where a jump met a stain for the first time, the processor worked for up to 1.3 s while the card had nothing to do and went to sleep, and those three pictures were measured before it woke. With the old tool run once more beside `nvidia-smi`, the clock was under 1,000 MHz in 55% of the samples after loading: that tool also dropped and sent most pictures again at each jump, 3.4 GB in all, which the game does not.

**What a player feels was not in the old numbers at all: the picture froze.** The uncounted first picture was the bad one. A walk through all 166 tiles and back at walking speed, looking left and right, 12,540 pictures for 7 minutes of play: **41 freezes of 0.4 to 1.3 s, 31 s in all.** Today's mine has none.

## What is dear in the two looks

`mine_walk_cost parts`, middle of 30 pictures, card awake. Nothing here is dear; the whole of each look is under 5 ms.

| Left out | Row 5 column 20 north, card ms | Row 8 column 13 west, card ms |
| --- | --- | --- |
| Nothing | 4.36 | 4.73 |
| Contact shadows | 3.60 | 3.95 |
| Bounced light | 3.70 | 3.99 |
| All bulbs | 4.08 | 4.52 |
| Fills | 4.15 | 4.48 |
| The lantern's shadow | 4.15 | 4.39 |
| Fog | 4.21 | 4.53 |
| Slanted filter | 4.23 | 4.52 |
| Stains | 4.27 | 4.66 |
| The bulbs' shadows | 4.26 | 4.73 |

Of the 4.36 ms, surfaces take 3.30, contact shadows 0.69, fog 0.18, bloom and grading 0.16, shadow maps 0.01.

## Shadow maps

- **What is drawn again:** the lantern's map in every picture, because its beam sways and flickers with the tick. The nearest bulb's in about one picture in seven, when the order of the bulbs or a piece's level of detail changes; the others hardly ever. Bulbs that stand still are kept already.
- **What tripled the triangles:** the Stooper. The merge of `main` brought its detailed mesh, 49,176 triangles, and it stands in the lantern's light at row 8, column 13. In the slowest 1% of the walk the lantern's map alone holds them. Today's mine has the same 50,000. It does not come from pass 7.
- **What it costs:** under 0.1 ms of card at the slowest 1%. Nothing was changed: spreading maps over pictures would save less than it risks.

## Mended

| What | Before | After |
| --- | --- | --- |
| The tool walks, waits for the card to wake, writes the clock beside each picture, and loads as the game loads | slowest 1% "59.7 ms" | 15.4 ms for the same mine |
| Every stain, its pictures and every mesh go to the card while loading. A stain's picture was made and sent when it was first seen, and dropped when it left the view | 40 freezes of 0.4 to 1.3 s in the walk | none |
| Walls of layers get their program for places with and without bounced light at once | one freeze of 0.4 to 0.5 s at row 2, column 23 | none |
| The smaller levels of a picture are made on every thread, with a table in place of a power for each colour. The same to the byte, held by a test | sending the kit's pictures 26.9 s, today's 9.2 s | 1.5 to 1.8 s, 0.6 s |
| Pictures on their way to the card are let go every 64 MB while loading | 1,138 MB after loading | 986 MB |
| The sheet of lime runs is drawn at 1024 like the other seventeen; it had been drawn at 2048, and its test failed | 21 MB on the card | 5 MB |

The picture of row 5, column 20 before and after is the same in every pixel.

## Measured again

`mine_walk_cost walk`, RTX 3060, 1920x1080, release build. "Before" is the mine of pass 7 with nothing mended but the tool. The first pictures of each run find the card asleep and are in the numbers.

| | Today's, before | Today's, after | Kit, before | Kit, after |
| --- | --- | --- | --- | --- |
| Card, middle and slowest 1%, ms | 2.66 and 4.31 | 2.67 and 4.28 | 3.50 and 6.09 | 3.42 and 6.27 |
| Processor, middle and slowest 1%, ms | 1.94 and 4.88 | 2.22 and 6.82 | 2.84 and 6.48 | 2.05 and 4.69 |
| Sum for a GTX 1080, middle, ms | 6.36 | 6.70 | 8.69 | 7.53 |
| Sum for a GTX 1080, slowest 1%, ms | 10.83 | 12.82 | 15.43 | **13.25, holds** |
| Slowest picture, ms | 39 | 47 | 1,330 | 433, mended after this run |
| Pictures over 100 ms | 0 | 0 | 41 | 1 |
| Loading to the first picture, s | 14.0 | 4.0 | 37.1 | 12.9 and 11.7 |
| Memory after loading, MB | 511 | 514 | 1,138 | 986 |
| Pictures on the card, MB | 140 | 140 | 344 | 357 |

- Between two runs of the same program the processor's slowest 1% differs by up to 2 ms; a second run of the kit gave 14.42 ms for the sum. Blender ran beside the runs of "after" from their second minute. Today's rise from 10.83 to 12.82 is that, not a change of the drawing.
- **The loading of 22.7 s in pass 7 and the 37 s here** are the same program: this one also loads the monsters and the dream as the game does, and the computer was slower that hour. Compare only within this table.

## With the corner of the boarded road

The same walk with the newer look of [mine-standard.md](mine-standard.md) (haze, specks, warm dark, `work/kit-made-15`) and every mend. No build, bot or Blender ran beside the kit's walk.

| | Today's | The kit |
| --- | --- | --- |
| Card, middle and slowest 1%, ms | 2.71 and 4.39 | 3.50 and 5.79 |
| Processor, middle and slowest 1%, ms | 1.94 and 4.70 | 2.52 and 6.11 |
| Sum for a GTX 1080, middle and slowest 1%, ms | 6.41 and **10.15, holds** | 8.32 and **14.12, holds** |
| Slowest picture after the first two seconds, ms | 14 | 18 |
| Pictures over 100 ms | 0 | 0 |
| Loading to the first picture, s | 4.5 | 12.7 |
| Memory after loading, MB | 515 | 988 |
| Pictures on the card, MB | 140 | 357 |

**Over 33.3 ms by the sum are only the first pictures of a run,** 7 with the kit and 5 without, while the card wakes. In the game that is the moment after loading. A real GTX 1080 has still run nothing.

## What is left of loading and memory

- **Building the programs of the card is now the longest part of loading:** 6 to 9 s for the kit's 17, 3 s for today's 11. They may not be built on several threads: two threads on one device can free a compiled shader in use (`docs/research/renderer-heap-corruption.md`). Building them on one thread while files are read and pictures sent would save about 3 s; shipping them compiled would save nearly all.
- **The kit's 475 MB more in the program:** 183 MB are the program's own copies of the pictures, never read again once they are on the card, and about 130 MB are meshes and cut stains. The rest was not told apart.
- **BC7 is not built.** It takes a quarter of the memory, on the card (357 to about 90 MB) and in the program if the copies are kept packed (288 to 72 MB), and pictures would load with their levels made. It changes pictures a little and needs a packer in the tools and a second path in the renderer.

## Tests

On the mine of pass 7 with every mend but the last, GitHub's runs on Linux and Windows failed in one test, the size of the sheet of lime runs, mended since, and in the stored pictures of the mine (last row). All tests and stored pictures of `tickora-render` passed. With the newer look of the boarded road taken in, these fail and are the look's to mend. The last of them failed before too, with the mine of pass 7:

| Test | Why |
| --- | --- |
| `the_mine_folder_gives_every_mesh_the_mine_draws` | `dust_specks` is made in code and is in no folder |
| `test_the_bulb_is_the_one_written_down`, `test_the_dark_is_the_one_written_down`, `test_the_tone_is_the_one_written_down` | haze, fog, vignette and saturation were changed in the code and not in the page of numbers the test reads |
| `every_mine_scenario_has_its_expected_outcome` | the light of the mine was changed on purpose; see below |

**Which change alters the stored pictures.** Not one of speed: the test failed before any of them. The pictures were drawn on both sides of 93bf061e, the light that reaches walls and roof, on the RTX 3060:

- **One line in `beam`** moved the lantern's round light from the eye to the lantern. It darkens the hands and the can in `hide-hangs`, `hide-bursts` and `walk-1`. With that line put back, `hide-hangs` goes from 37,095 pixels that differ by more than 8 to 1,374, and before the whole change it was 1,381.
- **The rest of that commit,** the fill under each near bulb and the stronger light round a shut lantern, changes `walk-0`, `walk-2`, `walk-3` and most of `monster`.
- **5a4c5936,** the shaft's light without shine, changes `walk-4`.

**All scenarios seen, on the whole mine.** The test is two now ([scenarios.md](../scenarios.md)). In all 19 scenarios the play ends as it should; only the 14 pictures differ. None is black and none has lost a part, by the brightness of twelve parts of each:

- `walk-1`, `hide-hangs` and `hide-bursts` are about two to three times as bright, over 73% of the picture. The lantern is open in all three, and its round light went from 0.75 to 5 (0b286554, b3fe8d9c).
- `walk-3`, with the lantern out, is about half as bright in most parts, 1 to 4 of 255. It was already dark, 1 to 6.
- The six of the dream keep their brightness but for the lower half, where the hands are, and 0.2% to 8% of their pixels differ.
- `walk-0`, `walk-2`, `walk-4` and `monster` differ in 5% to 18%. That the monster is in its picture is tested apart, in `monster_picture.rs`, and passes.

The numbers cannot tell a small thing that is missing or misplaced; that needs the eye.

The old pictures are not wrong, they show the old light. They were not recorded again: both changes are open choices in [mine-light.md](mine-light.md) and [mine-pass-7.md](mine-pass-7.md).

## Open choices

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| Pictures packed as BC7 | not now; stains alone; every picture | not now: memory is not over any limit that was set, and it changes the picture | nothing was built |
| When stains go to the card | all while loading, 13 MB more; when first seen, on another thread | all while loading: simple, and no stain appears late | the last loop of `stock` in `look/laid.rs` |
| The Stooper's shadow | its full mesh, 49,176 triangles; a simpler one for shadows | its full mesh: under 0.1 ms | none needed |

## The whole mine, with the lantern out, as a beam and as a glow

Measured after the new light, fog, water and marks, with the kit `work/kit-made-22`, on an RTX 3060 and a Ryzen 5 5500, 1920x1080, release build, generator running. **Every place holds 33.3 ms at the slowest 1%, by the sum card x 1.43 plus processor x 1.25, unless other programs take the processor.** Other builds ran beside nearly every run; two of the 24 runs of the slowest place went over for that reason (39 and 61 ms at the slowest 1%), and one of its six earlier runs (41 ms). The card's own middle times repeated within 1% in all of them.

`mine_walk_cost` now takes `--lantern out|beam|glow`, `--ground mine|yard|dream`, `--hunter` and `--dead-generator`. It also draws with every setting the game starts with. Before, smooth edges and the real surfaces were missing, about 0.35 ms of this card, so **older numbers of this page and of the corner are that much too low.**

### The walk over all places

The slowest 1% of every picture, sum for a GTX 1080, ms. The hunter is put 250 cm ahead in a new pose in every picture, at every step, which no player meets.

| Walk | Pictures | Beam | Glow | Out |
| --- | --- | --- | --- | --- |
| The mine, 166 tiles | 12,540 | 15.7 | 16.4 | 14.7 |
| The same with the hunter | 12,540 | 20.0 | 23.5, a build beside it | 19.1 |
| The surface | 2,280 | 10.1 | 10.2 | 8.8 |
| The same with the hunter | 2,280 | 13.6 | 14.4 | 12.0 |
| The dream | 25,232 | 8.8 | 8.6 | not walked |
| The same with the one that hunts there | 25,232 | 12.5 | 13.5 | not walked |

### The five slowest places, long runs

Hunter in view, 900 or 1,200 pictures counted after the first 300, mean and slowest 1% of the sum, ms. Each was run at least twice; the run with the lower slowest 1% is shown.

| Place | Beam | Glow | Out |
| --- | --- | --- | --- |
| Row 7.6, column 7, looking 305 degrees: the crossing of the long haulage | 22.8 and 27.9 | 22.2 and 25.4 | 19.3 and 20.5 |
| Row 8, column 7, north | 21.9 and 26.6 | 21.7 and 28.2 | 19.0 and 23.0 |
| Row 13, column 7, west | 17.9 and 20.6 | 18.2 and 22.3 | 15.5 and 19.2 |
| Row 8, column 6, west | 17.1 and 20.9 | 17.3 and 20.8 | 15.9 and 20.5 |
| Row 1, column 15, west | 16.2 and 19.1 | 17.1 and 20.8 | 14.9 and 18.3 |
| For comparison, the surface at row 22, column 3, north | 11.6 and 15.1 | 12.9 and 19.0 | 10.4 and 14.7 |
| For comparison, the dream at row 25, column 6, north | 13.7 and 16.5 | 14.1 and 16.4 | 12.0 and 16.5 |

The first place without the hunter: 19.3 and 22.5, 20.0 and 22.7, 17.0 and 17.8.

### What they spend it on

Middle values on the RTX 3060 with the open lantern, ms.

| Place | Card | Surfaces | Contact shadows | Mirrors | Smooth edges | Fog | Bloom and grading | Shadow maps | Processor |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Row 7.6, column 7 | 10.85 | 9.34 | 0.73 | 0.17 | 0.21 | 0.18 | 0.18 | 0.04 | 5.2 |
| Row 8, column 7 | 9.83 | 8.25 | 0.70 | 0.29 | 0.20 | 0.18 | 0.18 | 0.04 | 5.3 |
| Row 13, column 7 | 8.01 | 6.70 | 0.66 | 0.08 | 0.20 | 0.15 | 0.17 | 0.04 | 5.1 |
| Row 8, column 6 | 7.77 | 6.20 | 0.71 | 0.27 | 0.21 | 0.16 | 0.18 | 0.05 | 4.8 |
| Row 1, column 15 | 7.71 | 6.08 | 0.69 | 0.27 | 0.20 | 0.20 | 0.18 | 0.10 | 4.8 |

Surfaces are 80 to 86% of the card. The open lantern costs 0.2 to 0.6 ms more than the beam, and the lantern out saves 1.0 to 1.8 ms of the beam. Of the processor's 5.2 ms at the first place, staging the scene is about 1.4, lists of meshes 2.0 to 2.5, recording and handing over 1.8. The hunter is about 1.6 ms of it: posing and packing 49,176 triangles anew.

### Single slow pictures

- **Nothing of the game makes them.** In all walks no picture was sent and no program of the card was built after loading. The pictures that took over 4 ms more of the processor than their neighbours were 0 to 31 in each walk, and 352 in the one with a build beside it. Not one came at the same picture in two walks of the same way, and they did the same work as their neighbours. The worst are 15 to 17 ms longer in one phase, about one turn of the Windows scheduler: another program had the core. That last step is a reading of the numbers, not a trace.
- **The first pictures after loading** take 26 to 100 ms at the most in each walk, mostly because the card is still at 210 to 350 MHz.

### Made faster

| What | Before | After |
| --- | --- | --- |
| A mesh in a new pose is packed into room made for it at once, not into a list that grows; the picture is the same file | lists of meshes 2.60, 2.41, 2.58 ms | 2.06, 2.03, 2.23 ms |

About 0.5 ms for a GTX 1080 whenever a creature is in view.

### What else could be saved

At row 7.6, column 7, open lantern. The gain is for a GTX 1080 when the thing is left out whole; a smaller change gains a part.

| What | Gain, ms | Cost to the picture |
| --- | --- | --- |
| Pose the creature once in a picture. **Done**, see [below](#after-the-join-with-the-new-hand) | about 0.8 | none |
| Bounced light | 2.4 | walls far from lamps go flat and dark |
| Stains | 2.2 to 2.4, a part of it processor | the walls lose their marks; fewer small ones would show least |
| The fills under bulbs | 1.7 | darker walls under lamps |
| Contact shadows | 1.7 | corners and feet lose their dark edge |
| All bulbs but the lantern | 1.4 | the lamps go out |
| The lantern's shadow | 1.3 | the lantern shines through posts |

### How far the conversion can be trusted

No GTX 1080 has run it. 1.43 is the ratio of arithmetic, the worst of those in `phase-8-ssao.md`; 1.25 for the processor comes from a table of single thread scores against a Core i7-6700K (`physics.md`). Both are estimates. The sum also lays card and processor one after the other. At the slowest place the card could be 2.1 times slower than here, in place of 1.43, before 33.3 ms breaks. The rules of the game are not in the sum: about 0.13 ms a picture in a measured run of the game standing at the start; a hunt was not measured.

### The limit

`crates/tickora-mine/tests/cost.rs`:

- **Counts, everywhere.** A quarter of the mine's tiles and the eight heaviest, four ways, with the hunter; the dream; six events. Draws, triangles, lamps, stained pieces, triangles and pixels of shadow maps, steps of mirrors and of haze, fog areas, KB sent, and programs built or pictures sent after loading, which must be none. The counts of a software card and of the RTX 3060 were the same. Twice the haze steps fails it. It takes 48 s here on the software card. It does not see a shader that grows dearer without counting more.
- **Times, on an RTX 3060 only,** asked for by name: `cargo test --release -p tickora-mine --test cost -- --ignored`, with the kit. The lowest of five middle times of each effect at seven places, so a program beside it does not fail it: three runs beside builds gave the same within 1%. It fails on any other card. Twice the mirror steps fails it: 0.46 ms of 0.36.

## After the join, with the new hand

Measured on `overnight/mine-joined` 092eed10, which holds the new hand of 14,900 triangles, the open lantern's own spot and the round dust, with the kit `work/kit-made-23`, on the RTX 3060. Other builds ran beside.

| Most in one look | Before the hand | Now | Limit |
| --- | --- | --- | --- |
| Kit: draws, triangles, triangles in shadow maps | 696, 207,000, 183,000 | 692, 203,182, 187,868 | 900, 250,000, 240,000, as before |
| Without the kit: triangles, in shadow maps | not written down | 77,704, 172,630 | 85,000, 210,000, as before |
| Dream: triangles, in shadow maps | under 21,000 and 27,000 | 28,233, 31,391 | **36,000 and 40,000**, a quarter over |
| Surfaces, ms, lantern open | 9.3 | 9.05 | 11.5 |
| Contact shadows, mirrors, fog, smooth edges, ms | 0.73, 0.29, 0.25, 0.2 | 0.73, 0.29, 0.22, 0.23 | as before |

Every look of the mine was counted twice, with the lantern open and shut. The dream was counted with the lantern as it starts.

The slowest place, row 7.6, column 7, looking 305 degrees, hunter in view, 600 pictures counted, two runs each, sum for a GTX 1080: lantern open, mean 21.9 and 22.8, slowest 1% 25.8 and 28.7 ms; as a beam, 21.5 and 21.3, 28.9 and 27.5 ms. **It holds 33.3 ms.**

**A creature is posed once.** The game asks for `scene3_to_repose`, which puts an empty mesh and the creature's lights where it stands, and then poses it at the place between two ticks. With the hunter 450 cm ahead, making the scene takes 1.2 to 1.3 ms of this processor where it took 2.1 to 2.4, about 1.1 ms for a GTX 1080's computer; from 900 cm, with the far mesh, 0.09 ms. Whole scenes are compared by tests for the hunter, the hide, the mare and her passing, and 30 pictures of `screens`, four of them with the hunter, are the same files before and after.

**The two limits loosened with the hand.** The dream's 80,000 triangles in `tests/dream.rs` are right: 79,413 are drawn, 12,650 of them new in the hand, and the dream's slowest 1% was 16.5 ms at most. The colour grade's switch was not: see `player-hand.md`.

## A point light only where it reaches

The slowest place went from 9.76 to 7.15 ms on the RTX 3060 with the same picture, about 3.7 ms for a GTX 1080 by the sum. The shader had worked out the highlight of every point light at every pixel, however far. The cause, the other places and what the estimate hides are in [light-reach.md](light-reach.md). The times above are from before.

## The joined look, measured

Walls, wood, rock, floor, light, grade, faster lamps and the mends of the renderer in one program: `overnight/all-drawn` 8d379606, kit 31. RTX 3060, nothing else running (no build or Blender in the task list at the end of any run), 600 pictures a run, the last 300 counted. The slowest place, row 7.6, column 7, looking 305 degrees, hunter in view: 216,429 triangles, 188,358 in shadow maps, 503 draws. Sum for a GTX 1080: card x 1.43 and processor x 1.25. **No GTX 1080 has run it.** Each number is the worst of its runs, three at 1920x1080 and two elsewhere.

| Picture | Lantern | Card, middle | Card, slowest 1% | Processor, middle | Processor, slowest 1% | GTX 1080, middle | GTX 1080, slowest 1% | 33.3 ms |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1920x1080 | shut | 7.2 | 7.4 | 5.5 | 6.2 | 17.1 | 18.1 | holds |
| 1920x1080 | open | 7.6 | 7.8 | 5.5 | 7.6 | 17.7 | 20.4 | holds |
| 2560x1440 | shut | 11.8 | 12.1 | 5.5 | 6.2 | 23.7 | 24.6 | holds |
| 2560x1440 | open | 12.5 | 12.8 | 5.5 | 6.5 | 24.8 | 26.1 | holds |
| 3840x2160 | shut | 25.6 | 26.1 | 5.5 | 6.1 | 43.5 | 44.9 | no, about 22 a second |
| 3840x2160 | open | 27.0 | 27.8 | 5.6 | 7.6 | 45.7 | 48.4 | no, about 21 a second |
| 1920x1080 at 75% | open | 4.7 | 5.0 | 5.6 | 6.5 | 13.8 | 14.9 | holds |
| 2560x1440 at 75% | open | 7.9 | 8.1 | 5.6 | 8.2 | 18.2 | 21.5 | holds |
| 3840x2160 at 75% | shut | 15.5 | 15.8 | 5.5 | 9.0 | 29.0 | 33.4 | in the middle; the slowest 1% is just over |
| 3840x2160 at 75% | open | 16.3 | 16.7 | 5.6 | 8.0 | 30.4 | 33.4 | in the middle; the slowest 1% is just over |

- **The guess was right:** 7.6 to 7.7 ms for the card with the lantern open, and 7.6 was measured.
- **It holds the 30 pictures a second at 1920x1080 with about 13 ms to spare,** at the slowest place known. Two other slow places are faster: row 8, column 7, 270 degrees, 6.9 ms and row 17, column 7, 0 degrees, 6.6 ms, lantern open, no hunter. The walk over all 166 tiles was not run again, so a slower place may have come with the new walls.
- Of the 7.5 ms, surfaces take 5.7, contact shadows 0.7, bloom 0.3, smooth edges 0.2, fog 0.2, grade 0.14, mirrors 0.1, shadow maps 0.07.
- **The three mends after it cost nothing that can be seen** (c4838e80: slope bias of the hanging lamps, no highlight of the round light, road numbers): card 7.1 to 7.2 ms shut and 7.5 to 7.6 open, three runs each, as before. Another maker drew pictures beside these runs, so their slowest pictures, up to 26.0 ms by the sum, are not to be compared.
- The first three pictures after loading take 45 to 131 ms, with the card still at 375 MHz.

## Next step: the mends of the renderer, when the computer is free

`overnight/renderer-mends`: built and tested by GitHub. Drawn and timed since as a part of the joined look, see the chapter above; steps 1 and 4 are still owed. Git Bash, nothing else running.

```bash
cd C:/Projects/Tickora/work/trees/ssao && git switch overnight/renderer-mends
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=C:/Projects/Tickora/target/mends TICKORA_ADAPTER=hardware
gnu() { bash tools/build/gnu-env.sh cargo "$@"; }
```

1. **How long a switch of quality stops the menu,** and that the picture after it builds nothing: `gnu test --release -p coal-mine --lib -- --ignored --nocapture a_picture_after_a_switch_of_quality`. It prints Epic, High, Medium, Low, and Epic again, which should be near 0. The first line is the whole load. Again with `TICKORA_MINE_KIT` set to the trial kit of depth in walls, `C:/Projects/Tickora/work/relief/kit`.
2. **The shutter half open.** The bias of its shadow now goes 4, 3, 2, 1 with the shutter and no longer from 4 to 1 at once: `gnu run --release -p tickora-mine --example mine_shot -- --out work/shutter --hands hands_lantern_open hands_lantern_shutter`. Look at the edge of the shadows behind posts: no combs, and nothing that floats.
3. **The same pictures as before,** shutter open or shut: build `mine_shot` at e2dac00a and at this branch, then `shots.sh` and `cmp.py` in `work/relief` as in the next chapter. Wanted: 0 differ.
4. **What the copy of a scene costs** when a box is out of view (finding 7): `gnu run --release -p tickora-render --example lamp_box -- --cost 600`, the processor's time of "twenty, boxes not in view" against "no lamp". That scene is small; a level of a thousand objects has no tool yet.

## Next step: the joined branch, when the computer is free

`overnight/mine-all` joins the lamp box, light by reach, depth in walls, and the walls, floor, hands and light of all roads. Done with a later program, see "The joined look, measured"; the cost of the lamp boxes and the trial walls with depth is still owed. Git Bash, nothing else running. It needs about 3 GB of disk for builds.

**Build three sets of programs.** The merge of depth in walls compiles only with the small mend after it, so that is picked onto it.

```bash
cd C:/Projects/Tickora/work/trees/ssao
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=C:/Projects/Tickora/target/mine-all
for at in "joined cf89a2f6" "relief f91cffb7" "all overnight/mine-all"; do set -- $at
  git switch --detach $2 && { [ $1 != relief ] || git cherry-pick aab98fc2; }
  bash tools/build/gnu-env.sh cargo build --release -p tickora-mine --example mine_shot --example mine_walk_cost
  mkdir -p ../../relief/$1 && cp $CARGO_TARGET_DIR/release/examples/mine_{shot,walk_cost}.exe ../../relief/$1/
done; git switch overnight/mine-all
```

**1. The 189 pictures, no box and no height picture.** The roads change pictures on purpose, so the proof is the merge of depth in walls alone against `light-joined`:

```bash
cd C:/Projects/Tickora/work/relief
bash shots.sh joined v_joined && bash shots.sh relief v_relief && python cmp.py v_joined v_relief
```

Wanted: `189 pictures 0 differ`. Then `bash shots.sh all v_all && python cmp.py v_relief v_all` names what the roads changed, to be looked at.

**2. The slowest place, hunter in view, everything on,** three runs of each, first the kit as it is, then the trial kit with height pictures:

```bash
for r in 1 2 3; do for v in "joined kit-made-27" "all kit-made-27" "all relief/kit"; do set -- $v
  export TICKORA_MINE_KIT=C:/Projects/Tickora/work/$2
  for l in beam glow; do ./$1/mine_walk_cost.exe look 7.6 7 305 --hunter --lantern $l --frames 600 | tee "slow-$1-$(basename $2)-$l-$r.log" | grep -E "^card ms|^processor ms|slowest 1% for"; done
done; done
```

Wanted: the slowest 1% under 33.3 ms by the sum. Add `--lamp-boxes` to a run of `all` for the cost of a box round every lamp. Use the newest kit where the roads need one newer than 27. Then the limits of time: `cargo test --release -p tickora-mine --test cost -- --ignored --nocapture`, with the same two exports.

**3. The start.** Every run above prints `loading N ms` and the pipelines built. Compare `joined` with `all`, and `all` once more with the trial kit: depth in walls builds up to 10 more programs while loading. Take the second run of each: the first finds the files outside memory.

Delete `target/mine-all` at the end.

## On main: loading made faster

Written on `main` for the mine without the kit and without this branch's look, and joined here as it stood there.

Pass 11 of `game-production-steps`, speed, on the mine as it stands on `main`. The goal: the slowest 1% of pictures under 33.3 ms at 1920x1080 on a GTX 1080, by the sum card x 1.43 plus processor x 1.25, measured on an RTX 3060. **It holds, at under 10 ms.** A real GTX 1080 has still run nothing.

### Main: Measured

`cargo run --release -p tickora-mine --example mine_walk_cost -- walk`, 1920x1080, release build. It loads the mine as the game does, then walks through all 166 tiles under ground and back at walking speed, looking left and right: 12,540 pictures for 7 minutes of play. "Before" is `main` with only the count of triangles for each shadow map added, which the tool reads.

| | Before, run 1 | Before, run 2 | After, run 1 | After, run 2 |
| --- | --- | --- | --- | --- |
| Loading to the first picture, s | 7.9 | 7.8 | **3.6** | **4.1** |
| of which sending pictures, s | 4.7 | 4.7 | 0.5 | 0.6 |
| of which building programs of the card, s | 2.6 | 2.6 | 2.6 | 3.0 |
| Memory after loading, MB | 506 | 507 | 503 | 504 |
| Frame, middle and slowest 1%, ms | 4.9 and 8.0 | 4.6 and 7.4 | 4.7 and 7.8 | 4.6 and 7.4 |
| Card, middle and slowest 1%, ms | 2.50 and 3.90 | 2.50 and 3.90 | 2.48 and 3.90 | 2.50 and 3.89 |
| Processor, middle and slowest 1%, ms | 2.05 and 4.49 | 1.71 and 4.05 | 1.87 and 4.40 | 1.75 and 4.17 |
| Sum for a GTX 1080, middle and slowest 1%, ms | 6.20 and 9.84 | 5.76 and 9.24 | 5.98 and 9.69 | 5.82 and 9.19 |
| Slowest picture, ms | 35 | 33 | 44 | 38 |
| Slowest after the first 60 pictures, ms | 18 | 13 | 15 | 10 |
| Freezes over 100 ms | 0 | 0 | 0 | 0 |

- **Only loading is faster.** The walk is the same within what two runs of one program differ by, and this mine had no freezes before either.
- Another build ran beside the first run of each pair. In the second runs `cargo` was open and no compiler was seen at the start or the end.
- The slowest pictures are the first ones, while the card wakes from 210 MHz.
- An older measurement gave 14.0 s before, on another branch in a slower hour. Compare only within this table.
- The picture of row 5, column 20, looking north, is the same file before and after.

### Main: Mended

| What | What it does here |
| --- | --- |
| The smaller levels of a picture are made on every thread, with a table in place of a power for each colour. The same to the byte, held by a test | sending pictures 4.7 s to 0.5 s |
| Pictures on their way to the card are let go every 64 MB while loading | 3 MB less after loading; it matters to games with more pictures |
| Every mesh is packed for the card while loading, and so are the pictures and programs of stains that are in the loaded scene | 918 meshes packed again in the walk in place of 1,143; no stain is laid in this mine yet, so that part shows only in its test |
| Walls of layers get their program for places with and without bounced light at once | for games that use both; nothing to measure in this mine |
| Building programs for stains is no longer counted a second time as listing meshes | the numbers of a frame are right |

### Main: The tool

Its older way, jumping from tile to tile, drew too few pictures at each stop and let the card fall asleep between them: at 210 MHz every pass is about ten times slower. `walk` draws without a stop and writes the clock of the card beside each picture. `looks`, `look` and `parts` stand still; `--rows FILE` writes every picture's numbers.

### Main: What is left of loading

**Building the 11 programs of the card is now the longest part, about 3 s of 4.** They may not be built on several threads: two threads on one device can free a compiled shader in use (`docs/research/renderer-heap-corruption.md`). Building them on one thread while files are read and pictures sent would save little here, since those two take under 1 s; shipping them compiled would save nearly all.

### Main: Open choices

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| When meshes and stains go to the card | all while loading; when first seen | all while loading: nothing appears late | `settle_now` in `preload` of `renderer/window.rs`, and the order in `gather` of `renderer/stains.rs` |
| The measuring tool on `main` | keep it as an example of the mine; leave it out | kept, without its switches for things `main` lacks | delete `examples/mine_walk_cost.rs` |
