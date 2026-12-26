# How fast the mine is

Pass 11 of `game-production-steps`, speed, on the mine as it stands on `main`. The goal: the slowest 1% of pictures under 33.3 ms at 1920x1080 on a GTX 1080, by the sum card x 1.43 plus processor x 1.25, measured on an RTX 3060. **It holds, at under 10 ms.** A real GTX 1080 has still run nothing.

## Measured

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

## Mended

| What | What it does here |
| --- | --- |
| The smaller levels of a picture are made on every thread, with a table in place of a power for each colour. The same to the byte, held by a test | sending pictures 4.7 s to 0.5 s |
| Pictures on their way to the card are let go every 64 MB while loading | 3 MB less after loading; it matters to games with more pictures |
| Every mesh is packed for the card while loading, and so are the pictures and programs of stains that are in the loaded scene | 918 meshes packed again in the walk in place of 1,143; no stain is laid in this mine yet, so that part shows only in its test |
| Walls of layers get their program for places with and without bounced light at once | for games that use both; nothing to measure in this mine |
| Building programs for stains is no longer counted a second time as listing meshes | the numbers of a frame are right |

## The tool

Its older way, jumping from tile to tile, drew too few pictures at each stop and let the card fall asleep between them: at 210 MHz every pass is about ten times slower. `walk` draws without a stop and writes the clock of the card beside each picture. `looks`, `look` and `parts` stand still; `--rows FILE` writes every picture's numbers.

## What is left of loading

**Building the 11 programs of the card is now the longest part, about 3 s of 4.** They may not be built on several threads: two threads on one device can free a compiled shader in use (`docs/research/renderer-heap-corruption.md`). Building them on one thread while files are read and pictures sent would save little here, since those two take under 1 s; shipping them compiled would save nearly all.

## Open choices

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| When meshes and stains go to the card | all while loading; when first seen | all while loading: nothing appears late | `settle_now` in `preload` of `renderer/window.rs`, and the order in `gather` of `renderer/stains.rs` |
| The measuring tool on `main` | keep it as an example of the mine; leave it out | kept, without its switches for things `main` lacks | delete `examples/mine_walk_cost.rs` |
