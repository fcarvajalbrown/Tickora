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
| Bounce with the kit | not drawn | drawn | it is the baked light of the same bulbs |
| Shadows of the kit | every piece at the level of detail of the eye | each piece casts with its far level, whatever level is seen | only the map changes, not what is lit |
