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

The old pictures are not wrong, they show the old light. They were not recorded again: both changes are open choices in [mine-light.md](mine-light.md) and [mine-pass-7.md](mine-pass-7.md).

## Open choices

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| Pictures packed as BC7 | not now; stains alone; every picture | not now: memory is not over any limit that was set, and it changes the picture | nothing was built |
| When stains go to the card | all while loading, 13 MB more; when first seen, on another thread | all while loading: simple, and no stain appears late | the last loop of `stock` in `look/laid.rs` |
| The Stooper's shadow | its full mesh, 49,176 triangles; a simpler one for shadows | its full mesh: under 0.1 ms | none needed |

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
