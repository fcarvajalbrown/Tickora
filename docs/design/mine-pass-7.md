# The mine, pass 7: breaking repetition

One page. It follows [mine-light.md](mine-light.md) and stands beside [mine-look.md](mine-look.md). The kit is still off by default (`TICKORA_MINE_KIT` names its folder). The sheet is `work/kit-drawn/mine_pass_7.jpg`: today's mine on the left, the kit on the right, the two views with the bulbs of the switch under them, the test tunnel at the bottom as the measure. 1920x1080 on the card.

## What changed

| What | Where | Why |
| --- | --- | --- |
| Coal gives back about 4% and shines (rough 0.2, strong bumps), without the blue of its picture | `seam_coal` in `specs/mine/look/kit.json` on `overnight/kit` | Mine lighting reckons with 4% (NIOSH, in `mine-light.md`). The picture's blue was 9% over its red and was multiplied by six |
| The pale band is pale: 0.05 became about 0.27 | `seam_pale` | It was the floor's picture nearly untinted, so the band the walls already painted could not be seen |
| Shale warmer and a third lighter | `seam_shale` | Coal and shale stood at 0.06 and 0.09 in the same blue grey |
| Brick walls are pale plaster with red brick where it fell; the machine room has yellow brick, oiled | `look_brick`, `look_brick_damp`, `look_brick_oiled` | Two kinds of brick, and pale against dark in one wall |
| Floor: dark trodden dust in the middle, pale rubble to the walls, mud that mirrors (rough 0.06) where the tile is wet | `floor_dirt`, `floor_rubble`, `floor_mud` | Three tones in place of one |
| Limed and tarred timber: seven sets under old lime, five black with tar, beside plain ones | `styles` under `timber`, `look_timber_limed`, `STYLES` in `tools/mine_kit/wood.py` | Pale posts against dark coal; the set 1 m ahead of view 3 is limed |
| Layers mix over a wider edge (0.45, was 0.25) | `smoothness` under `materials` | The mix is by the corners' paint alone, with no picture in it. At 0.25 a pale layer on a dark one showed the triangles as straight-edged patches |
| Stains by rules on every tile of the kit: 4,529 on 166 tiles | `specs/mine/look/marks/mine.marks.json`, `crates/tickora-mine/src/look/marks.rs` | Step A5 of `bunker-air.md`. Twenty rules, about a third as dense as the test tunnel; a wet floor makes a tile take 1.6 times as many, a dry one 0.55. Soot at each bulb, hands and grease near the way, rust by the rails, damp and lime from the roof |
| Chalk marks stand on the kit's own caps | `kit_cap` and `cap_face` in `look/dressing.rs` | They floated where today's caps were. The face is found from the cap's long triangles; a tile of the kit with no set keeps today's place |
| The roof by the cage is no longer blue | `look/events.rs` | **The cause: a cold light (0.5, 0.72, 1.0; strength 1; 4.2 m) hangs 195 cm high at the lift's landing, as light from the shaft.** On today's dull roof it barely shows; the kit's roof shines and gave it back as blue white. The light stays and gives no shine |
| Lime runs wander, break and fade at their edges | `lime_run` in `tools/stain_sheets/draw.py`, the sheet `marks/mineral` | In the test tunnel they were straight pale stripes with hard edges, and bent into a ripple over uneven rock |
| Credits for the bark and the plaster | `specs/mine/cc0_textures.json`, `assets/gen/mine/CREDITS.md` | Both are from Poly Haven, CC0 |

The mine's hash is unchanged by all of this: nothing the rules know was touched, except behind the switch below.

## Two more bulbs, proposed and built as a switch that is off

**What The Bunker does** (`docs/research/bunker-study.md`): the wing that was read holds 74 spot lights and 116 point lights; lamps flicker when the creature is near; with the generator on it stays in the walls. How its lamps are spread over a junction or an engine room is not in our notes. Our crossroads and machine room have no bulb within reach, so the generator changes nothing there.

**Proposed:** one bulb at the crossing itself, row 3 column 14, and one in the machine room beside the generator, row 10 column 11. They are ordinary bulbs of the layout: they burn only while the generator runs, flicker and die with it, and count as light for the rules.

**Built:** `more_lamps` in `Tools` (`crates/tickora-mine/src/grid.rs`), off in `Tools::ALL`. The bots take it as the variant `more-lamps` (`mine_bot playtest <folder> --tools all,more-lamps`), and `mine_shot` draws it when `TICKORA_MINE_MORE_LAMPS` is set.

**In the picture:** the middle value of view 7 goes from 3 to 20 of 255 and black from 75% to 12%; view 8 from 4 to 19, black from 63% to 37%. Both become readable: the dome and the three ways at the crossing, the brick and the engine in the machine room.

**For the bots:** a little harder, or nothing at all. `docs/playtests.md`, "Two more bulbs".

## The eight views below ground, against today's

Middle value of the picture and share of black, today's and the kit's.

| View | Today's | The kit | At first sight |
| --- | --- | --- | --- |
| 3, long haulage | 37, 15% | 26, 19% | Better: the pale band, a limed cap, a floor in two tones. The walls beside the eye are still one smudged surface, and no post stands near |
| 4, crushed gallery | 27, 20% | 20, 17% | Better: a limed cap over dark round logs, rock that takes the lantern |
| 5, horse road | 22, 21% | 14, 30% | Better: brown bark, boards and a railing, though darker |
| 6, boarded road | 32, 14% | 33, 16% | Better, the clearest gain: pale boards, a tarred set, a dark path between pale rubble |
| 7, crossroads | 6, 56% | 3, 75% | **Worse** without the bulb, better with it |
| 8, machine room | 4, 62% | 4, 63% | Even without the bulb: the brick shows where today's pale band did. Better with it |
| 9, pillars | 20, 24% | 11, 38% | **Even:** the floor and the seam's face are better, the walls beside the eye are darker than today's |
| 10, cage | 8, 46% | 10, 41% | Better: plaster fallen from red brick, the crib, no blue. The chalk number stands on a limed cap and reads faintly |

Five of eight beat today's, one is even, one is even until its bulb is on, one is worse until its bulb is on. **None could be mistaken for a corner of The Bunker.** The nearest are view 6 and view 4. What gives view 6 away: the outline of the dark path is cut like a paper shape, nothing lies on the floor, the lantern is a black shape against the pool. View 4: walls of one tone between the sets, no dust in the air, a bulb fitting of few faces.

## Measured

**The times in this part are wrong; [mine-speed.md](mine-speed.md) has the right ones.** The card was asleep in the slowest looks. Awake, the slowest 1% of this same mine is 15.4 ms for a GTX 1080, not 59.7, and holds. What the tool did not show is that the picture froze for up to 1.3 s where a stain was first seen; that is mended.

`mine_walk_cost 3 1920 1080`, RTX 3060, release build, 166 tiles in four directions, the kit with its stains. **A clean run:** `work/quiet-computer.txt` stood, no build, bot or Blender ran before, during or after. The whole output is `work/kit-drawn/measured-light/kit_pass_7.txt`. "Before" is the unclean run of `mine-light.md`, without stains and before `main` was merged.

| | Before | Now |
| --- | --- | --- |
| Card, middle and slowest 1%, ms | 3.92 and 18.16 | 3.99 and **37.93** |
| Processor, middle and slowest 1%, ms | 3.39 and 18.82 | 1.96 and 4.39 |
| Whole frame, middle and slowest 1%, ms | 10.58 and 75.34 | 6.29 and 42.02 |
| Triangles drawn, middle and slowest 1% | 34,554 and 89,924 | 42,519 and 115,677 |
| Triangles in shadow maps, middle and slowest 1% | 4,042 and 16,844 | 4,042 and **53,790** |
| Loading to the first picture, s | 13.9 | 22.7 |
| Memory of the program at the end, MB | 775 | 1,212 |
| Pictures on the card, MB | 103 | 216 |
| Sum for a GTX 1080, middle, ms | 9.85 | 8.16 |
| Sum for a GTX 1080, slowest 1%, ms | 49.49 | **59.72, over 33.3** |

- **The goal is met** (see the note above). The kit stays off by default until the look stands.
- **What the slowest frames do:** they wait for the card, not the processor. The five slowest are two looks: row 5 column 20 looking north (card 49.5 to 60.5 ms, processor 2.3, 64,164 triangles) and row 8 column 13 looking west (card 45.4 to 48.2 ms, 113,602 triangles). The stalls of the unclean run at row 1, columns 16 and 17 are gone: they were the other programs. The processor's slowest 1% is 4.39 ms.
- **Two things grew and are not yet told apart:** the triangles in the shadow maps of the slowest 1% tripled, 16,844 to 53,790, while their middle did not move; and the stains add about 8,000 triangles to the middle look and 26,000 to the slowest. The shadow maps grew by the merge of `main`: the detailed Stooper, 49,176 triangles, stands in the lantern's light at row 8, column 13. It costs under 0.1 ms.
- **The stains cost memory:** 113 MB more pictures on the card for eighteen sheets, 437 MB more in the program, and 8.8 s more loading, of which laying and cutting is 0.6 to 0.9 s. The rest was making the smaller levels of each picture on one thread, mended in [mine-speed.md](mine-speed.md).
- **Today's walls** were measured again in [mine-speed.md](mine-speed.md): 10.8 to 12.8 ms.

## Not done

- **What people left, in groups** (pass 8): nothing was added.
- **Planks as a floor:** the floor differs by dust, rubble and mud, not by boards.
- **The stains cannot be told apart in the ten views** at the size of the sheet. They are laid and drawn; whether they read from 2 m was not judged view by view.
- **Rust tests:** run since, on GitHub. Clippy and the new tests passed. The sheet of lime runs, drawn at 2048 where 1024 is the limit, failed and is mended. The stored pictures of the mine fail because the light was changed, and stay as they were until the look is decided: [mine-speed.md](mine-speed.md), "Tests".
- **The chalk mark of view 4** was not found in the picture again.
- **The bots with the two bulbs** have played since: `docs/playtests.md`, "Two more bulbs". The human-like bot wins 49.3% with them and 51.1% without, which may be chance.

## Next step

No lime on a cap that carries chalk, posts near the eye in view 3, and the first groups of left things.

## Open choices

Each was taken as the recommended option and is still Felipe's to make.

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| One more bulb at the crossroads and one in the machine room | none, as today; both; one of them | built, **off**. It changes play and hashes, so it is his | `more_lamps` in `Tools`, `MORE_LAMPS` in `grid.rs` |
| The cold light from the shaft | as it was; without shine; warm; gone | without shine. Today's view 10 changes a little too | `cast_specular` in `look/events.rs` |
| How dense the stains are | as the test tunnel (about 86 a tile); a third (27 a tile); fewer | a third | `each_square_metre` in `mine.marks.json`, `AMOUNTS` in `look/marks.rs` |
| Which levels of detail carry stains | all three; the two nearest | the two nearest, to 18 m | `STAINED_LEVELS` in `look/marks.rs` |
| Where the stain sheets come from with the kit | built into the program; copied into the kit's folder | the folder, 8 MB, like the kit itself | `stains` in `kit.json` |
| Which sets are limed or tarred | none; by name; by place | by name, twelve of them | `styles` in `kit.json` |
| How wide layers mix | 0.25, hard; 0.45; 0.6, soft | 0.45 | `smoothness` in `kit.json` |
| Coal at 4% and shining | as round thirteen (0.057, blue); 0.045, neutral, rough 0.2 | the second | `seam_coal` in `kit.json` |
