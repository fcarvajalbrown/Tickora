# Why light does not arrive in the mine

One page, measured. It stands beside [target-corner.md](target-corner.md) and [mine-look.md](mine-look.md), "The light, in numbers". The tools: `tools/shot_luminance/light_on_wall.py` (the plain sum for one point, from `specs/mine/look/light.json` and the renderer's formulas), `mine_shot --unlit` (each surface in its own colour), `tools/mine_kit/albedo.py` on `overnight/kit` (what each picture gives back), `tools/shot_luminance/shot_luminance.py stats` on the ten views at 1920x1080 on the card.

## The cause

The planner's guess was that light does not arrive. **Measured, it holds, and in three parts. The lamps are The Bunker's own numbers; what they fall on and where they point is not The Bunker's.**

**1. A bulb lights the floor and almost nothing else.** It is a square spot of 135 degrees pointing straight down from 193 cm, 500 cm long. On a wall 115 cm to the side its edge lies 48 cm under the bulb, so the wall at the height of the eye and the whole roof are outside it. Light on the surface, in the renderer's units:

| Point | Light |
| --- | ---: |
| Floor right under the bulb | 7.84 |
| Wall beside the bulb, 100 cm under it | 4.66 |
| Wall beside the bulb, 50 cm under it | 1.88 |
| Wall 2 m along, 50 cm under it (the eye's height) | 0.04 |
| Wall 4 m along, any height | 0 |

Floor to wall at the eye's height is 200 to 1. In the frame of view 3, which stands right under a bulb, the walls beside the eye read 5 to 7 of 255 with the kit and 11 to 12 today, and the posts of the next sets, 3 to 8 m on, read 4 in both: between two pools nothing is lit at all. The test tunnel looks right because its bulb is a round cone of 150 degrees, the eye stands in its pool beside the wall, and its walls are pale.

**2. The lantern lights what is straight ahead and not what is beside.** Shut, it is The Bunker's beam (2.5, 13 m, 53 degrees) and gives a wall straight ahead 2.45 at 1.5 m and 2.08 at 4 m. A wall beside the way, 1 to 2 m ahead, is outside the cone and gets only the light round the hand: **0.02 to 0.07, a hundredth to a thirtieth of what is ahead.** The Bunker's hand lantern carries 0.75 round the hand over 4 m; ours was cut to 0.25 because at the eye, 35 cm under a cap, 0.75 lit the cap more than the beam lit the floor. Open, the beam is 0.8 over 124 degrees and the wall beside gets 0.24 to 0.32.

**3. The surfaces give back a twentieth of it.** Mean of each colour picture times its tint, in linear light:

| Surface | Today's | The kit's |
| --- | ---: | ---: |
| Coal | 0.010 | 0.010 plain, 0.057 as the solid layer of a wall |
| Shale, rock | 0.058 | 0.058 to 0.088 |
| Timber | 0.069 | 0.070 brown, 0.109 grey, 0.010 black |
| Floor | 0.040 | 0.040 |

Coal walls under ground give back 1% to 10%, and mine lighting is reckoned with 4% (Martell and Sammarco, NIOSH, "Luminance Measurement for Underground Mine Lighting"). Today's coal is at the bottom of that range, a quarter of the usual figure. What a concrete wall of The Bunker gives back is not measured here; that its lamps were set for something far lighter than coal is seen in the sums: the game's own lantern on our shale reads 97 of 255 straight ahead and 4 to 12 beside.

**On the screen, from 0 to 255** (exposure 0.75, white point 1.137, sRGB), for coal at 0.010, coal at 0.040, shale at 0.058 and timber at 0.069:

| Point | Light | Coal 0.010 | Coal 0.040 | Shale | Timber |
| --- | ---: | ---: | ---: | ---: | ---: |
| Lantern shut, wall ahead at 1.5 m | 2.45 | 40 | 82 | 97 | 105 |
| Lantern shut, wall beside, 1 m ahead | 0.07 | 2 | 8 | 12 | 14 |
| Lantern shut, wall beside, 2 m ahead | 0.02 | 1 | 3 | 4 | 4 |
| Lantern open, wall beside, 1.5 m ahead | 0.29 | 8 | 25 | 32 | 35 |
| Bulb, wall 2 m along at the eye's height | 0.04 | 1 | 4 | 6 | 7 |
| Bulb, floor under it | 7.84 | 73 | 139 | 163 | 175 |

**What is not the cause.**

- **Exposure** is fixed at 0.75 with white point 1.137 and follows nothing. That is The Bunker's own formula with its stored defaults; HPL3 sets exposure by hand for an area and has no eye adaptation.
- **Fog** grows in a straight line from 2.5 m to 22 m up to 0.85. It takes 7% at 4 m, a third at 10 m and 85% at 22 m, toward black. It dims the far pools, not the wall beside the eye.
- **Bounced light** (`overnight/look-3`, in `overnight/joined-3`) with the flat ambient at nought: the middle of view 3 goes from 15 to 18 of 255 for today's mine, and no other view gains; with the kit the middle falls by 0 to 1. A floor that gives back 4% under 7.8 sends about 0.3 up, and a roof of 7% shows a twentieth of that. **With the kit the bounce was not drawn at all:** it finds its bulb by its exact place, and the kit hangs bulbs at the height of its own table. It now finds them by their place on the map.

## The mend

Nothing the rules know is touched: no bulb is moved, added or made stronger, and no hash changes. Light that is only drawn stays inside what the rules call lit.

| What | Before | Now | Why it does not lie |
| --- | --- | --- | --- |
| A fill at each of the four nearest bulbs | none | a light of 1.2 at 110 cm over the floor under the bulb, 450 cm, straight fall, no shine, fading out from 14 to 18 m from the eye like the bulb's shadow | 450 cm is the ring round a bulb that the rules count as lit. HPL3's levels do the same: spot lights for shadow, plain lights without shadow as fill |
| The light round the hand, lantern shut | 0.25 at the eye | 0.6 at the lantern | it lies 30 cm lower and forward, so the cap over the head is further off than the walls; whoever carries a lit lantern is seen by the rules anyway |
| The light round the hand, lantern open | 0.75 at the eye | 0.75 at the lantern | the same |
| Bounce with the kit | not drawn | drawn, found by the bulb's place on the map | it is the baked light of the same bulbs |
| Shadows of the kit | every piece at the level of detail of the eye | walls, sets, packing and rail cast with their far level, whatever level is seen; floors and roofs cast nothing | only the map changes. A floor's far level lies above its near one in places and threw black patches on it, and nothing lies under a floor or over a roof to be shaded |
| Brick of the kit | 0.046 whole, 0.021 where the face is lost | twice that | a tone, set in the game's light: the machine room has no bulb |

In the renderer an instance now says where it is drawn: in the picture, in the shadow maps, or in both (`DrawnIn`). A far level that only casts never changes as the eye comes nearer, so a kept shadow map is not drawn again when a level changes.

## What the ten views show

The sheet is `work/kit-drawn/mine_light_mended.jpg`: today's mine as it was, today's walls with the mend, the kit with the mend, and the test tunnel under them as the measure. 1920x1080 on the card. Middle value of the picture and the share of black, from `shot_luminance.py stats`:

| View | Today's as it was | Today's walls, mended | The kit as it was | The kit, mended | The kit against today's at first sight |
| --- | --- | --- | --- | --- | --- |
| 3, long haulage | 15, 32% | 37, 15% | 7, 52% | 18, 21% | better, narrowly: rock, roof and cap beside the eye show their surface; the sets ahead still stand in the dark between two pools |
| 4, crushed gallery | 27, 16% | 27, 20% | 19, 12% | 19, 17% | better: round logs and a wall of rock that takes the lantern |
| 5, horse road | 22, 18% | 22, 21% | 14, 22% | 13, 29% | better: bark and boards, though the middle is darker |
| 6, boarded road | 16, 24% | 32, 14% | 12, 33% | 20, 27% | better: the boards are lit to the roof |
| 7, crossroads | 7, 54% | 6, 56% | 3, 83% | 3, 82% | **worse.** No bulb stands within 4.5 m and the lantern is off: the rules call the place dark, and a coal roof under the eye's own light gives back less than today's boards |
| 8, machine room | 5, 58% | 4, 62% | 3, 70% | 2, 72% | **worse.** The room has no bulb at all; the brick, though twice as light, stays under today's pale band |
| 9, pillars | 15, 33% | 20, 24% | 6, 58% | 9, 43% | better: walls beside the pool show |
| 10, cage | 7, 50% | 10, 42% | 8, 50% | 9, 46% | even: brick and crib read, **the roof is still blue** |

Five of the eight views under ground beat today's, one is even, two are worse. With no lamp at all (`09_pillars_dark`) the kit is 98% black, 97% before: no black was given back. None is near The Bunker.

**Not mended, and why.**

- **Views 7 and 8** are dark by the rules. Light can only come from a bulb the rules know, which is not this page's to add, or from surfaces that give back more under the eye's own light.
- **The blue roof over the cage** is not the eye's blue light: leaving that light out while the lantern burns was tried and the roof stayed blue. The cause is not found.
- **Chalk marks on the kit's caps, coal that glitters, a set near the eye in view 3, stains by rules:** not begun.

## Measured: the walk over 166 tiles

**The slowest 1% in this table is not to be trusted:** the tool let the card fall asleep between jumps. The middle values and the triangles stand. [mine-speed.md](mine-speed.md) has the walk measured with the card awake: today's mine 10.8 to 12.8 ms and the kit 13.3 to 15.4 ms for a GTX 1080, both under 33.3.

`mine_walk_cost 3 1920 1080`, RTX 3060, release build, every open tile under ground in four directions, generator running, lantern lit. Both runs carry the mend. "Before" is the kit of round twelve as measured in [target-corner.md](target-corner.md) on `overnight/kit`.

| | Today's walls, mended | The kit before | The kit, mended |
| --- | --- | --- | --- |
| Triangles in shadow maps, middle and slowest 1% | 2,168 and 9,026 | 28,672 and 112,442 | **4,042 and 16,844** |
| Triangles drawn, middle and slowest 1% | 4,976 and 14,284 | 34,554 and 89,924 | 34,554 and 89,924 |
| Card, middle and slowest 1%, ms | 2.92 and 8.23 | 4.38 and 20.79 | 3.92 and 18.16 |
| Processor, middle and slowest 1%, ms | 2.57 and 5.89 | 3.30 and 10.18 | 3.39 and 18.82 |
| Whole frame, middle and slowest 1%, ms | 5.98 and 20.43 | 10.61 and 42.31 | 10.58 and 75.34 |
| Loading to the first picture, s | 7.2 | 11.3 | 13.9 |
| Memory of the program at the end, MB | 477 | 760 | 775 |
| Pictures on the card, MB | 2 | 103 | 103 |
| Sum for a GTX 1080, middle, ms | 7.38 | 10.39 | 9.85 |
| Sum for a GTX 1080, slowest 1%, ms | 19.13, holds | 42.45 | **49.49, over 33.3** |

- **The shadow maps are mended:** a seventh of the triangles, and the card's slowest 1% fell from 20.79 to 18.16 ms.
- **The slowest 1% is not shown to hold, and this run cannot say whether it does.** Another program of the computer (`mine_bot.exe`) ran at the end of the kit's run, and its five slowest frames, 117 to 160 ms at row 1, columns 16 and 17, are not explained by the card (3.5 to 11.4 ms) or the processor's own count in three of the five. A second run stood beside two builds of other work and is worthless for slow frames (its numbers are in `work/kit-drawn/measured-light/kit_mended_2.txt`). Loading grew by 2.6 s, not explained either.
- **What must go if a clean run is still over:** the first change of level nearer, 8 m to 6 m; then triangles of the pieces, floors and walls of 2,000 first. The card's slowest looks draw 90,000 triangles in the picture itself.

## Next step

Measure the kit's walk again with nothing else running, and read the five slowest looks: if the frames at row 1, columns 16 and 17 are slow again, find what stalls there outside card and processor. Then the stored pictures of the mine (`scenarios/goldens/mine`) for both systems, which the new light changes; then the blue roof over the cage, chalk marks on the kit's caps, glittering coal, and a set near the eye in view 3.

## Open choices

Each was taken as the recommended option and is still Felipe's to make.

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| How walls and roof round a bulb get light | a plain light without shadow under each near bulb (what HPL3's levels do); a wider bulb cone, 150 degrees as in the test tunnel; stronger bounce | the plain light, 1.2 at 110 cm, 450 cm. The cone belongs to the baked bounce and to the pool's edge that step 3 of the look order chose | `FILL_INTENSITY` to 0 in `look/mod.rs`, `fill_over_the_floor` in `light.json` |
| The light round the hand with the lantern shut | 0.25 at the eye as before; The Bunker's 0.75; between | 0.6, at the lantern | `shut_round_intensity`, and `location` of the glow in `beam` |
| What casts the kit's shadows | the level that is seen; the far level; the far level without floors and roofs | the last | `casts` in `look/laid.rs` |
| The eye's own light gives no shine | as before; none | none. It did not cure the blue roof and may go back | `cast_specular` in `torch` |
| Lighter brick | as round twelve; twice as light | twice, in `specs/mine/look/kit.json` on `overnight/kit` | the five `brick_` colours there |
| Coal at 0.010 | leave it; lift today's coal picture to the 0.04 mine lighting reckons with | left: every stored picture of the mine would change, and the kit's walls already carry coal at 0.057 | none needed |
