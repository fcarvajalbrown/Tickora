# From Amnesia 1 to The Bunker: the order of work

The entrance to the plans for the mine's look. Felipe: "it looks like amnesia 1 not amnesia the bunker". Until now the plans rested on guesses; `docs/research/bunker-study.md` has since read the game's own files, and several guesses were wrong. This page says what changed, in which order to build, and what is still a guess. **Nothing here is built, drawn or measured, and every sum was done by hand:** no program could be run while it was written.

The step is still step 4 of `game-production-steps`, the target picture: the crushed gallery, camera 4, beside The Bunker's store picture 1.

## Where each number stands

| Number | Its one place |
| --- | --- |
| Tone, lamps, lantern, ambient, fog, and the sums for one wall point | [mine-look.md](mine-look.md), "The light, in numbers"; data in `specs/mine/look/light.json` |
| Shadows of many lamps, and the time of a frame | [frame-time.md](frame-time.md), "After The Bunker's numbers" |
| Stains, dust at lamps, fog boxes, lamp fixtures, grading, relief | [bunker-air.md](bunker-air.md), "What The Bunker's files change here" and its table of names |
| Triangles of walls, roof and floor | [mine-look.md](mine-look.md), "Sharpness and triangles"; `assets.json`, `budget.json` |
| The pieces of the target corner | [target-corner.md](target-corner.md) |
| The creature's two gauges | [hunter-mind.md](../../story/design/hunter-mind.md), "The Bunker's two gauges beside ours" |

## Why it looks like Amnesia 1

1. **Tone.** Ours reaches white at light 11.2 and lifts near-black with a 2.2 power; the game reaches white at 1.5 and holds black with the sRGB curve. In our own formula the game is `exposure` 0.75 and `white_point` 1.137.
2. **Lamps.** Ours is one soft light of brightness 22 sloping over 520 cm, with one shadow in the whole view; the game's is brightness 6 held to an edge at 350 to 500 cm, and 43 of the 74 spots in one wing throw shadows.
3. **Surfaces and air.** One tiling picture on a wall, no stain, flat cold ambient (0.003, 0.003, 0.004), saturation 0.75; the game mixes three layers on every wall, lays about three stains on each wall piece, and its dark is warm, red three times blue.

## Walls: three layers, and a lighter mesh

The game's straight wall has 274 polygons. What stops its corridors from repeating is one material that mixes three layers (clean, broken, dirty), each with colour, shine and bumps, by a colour painted on the wall's corners, and stains on top. Our plan was the other way: scanned walls of 8,000 triangles, in up to four pictures, each its own draw.

**Decided here, as the recommended option of an open choice:** both belong together, with the roles turned round.

| | Before | Now | Why |
| --- | --- | --- | --- |
| Mesh of a wall, near | 8,000 triangles, shape down to 4 cm | 2,000: hollows of half a metre and blocks of a hand only | A mine is broken rock, not cast concrete, so it needs a silhouette the bunker does not. But the small shape cost the most: the pixels of the surfaces pass are the largest part of the card's time, and fine triangles make each pixel be shaded up to 2.5 times |
| What breaks repetition | More wall kinds, 13 of them | Three layers by vertex colour on every wall, roof and floor: **solid** rock, **broken** rock, **dust**. Painted by rule when the mesh is made: dust low and on ledges, broken round hollows and failed timber, more or less of each by the place's list | It is what the game does, it costs one draw where four pictures cost four, and it makes each metre differ without a new mesh |
| Depth under 10 cm | Real shape | Bumps, and relief from one picture that holds the three heights | The game: height scale 0.05 on the same three layers |
| Coal | A wall of its own pictures | The same material with coal as the solid layer; its dust layer is grey | Coal is 0.005 in light and reads only by its shine and by what lies on it |

- **What stays of the scan work:** the scripts (`tools/scan_import`, `walls.py`), the downloaded pictures (`dark_rock`, `dark_rock_02`, `rocky_trail` become layers), their height pictures (shape above 10 cm, and relief), and all scanned posts, caps and things.
- **What is dropped:** the 8,000 level of walls and floor and the 6,000 of the roof. The script that makes them has never been run in full and nobody has seen a wall from it, so no finished picture is lost. `DECAL_TRIANGLES` falls back from 2,000 toward 500, because the wall under a stain is coarser.
- **New in the engine:** one material kind that reads three layers and the corner colour. Three picture arrays (colour, surface, bumps) keep it at three bindings. Blend smoothness 0.25 as in the game. This is not in `surfaces.md`; it is an open choice, and may deserve an ADR once Felipe answers, since it adds a material kind.
- **If Felipe keeps the dense walls:** steps 1 to 3 and 5 to 9 below stand; step 4 becomes "run the scan script and look at ten walls", and the card's time in `frame-time.md` goes back up by the amount named there.

## The order of steps

Each step is small, ends with camera 4 at 960 by 540 before and after, in grey too, and with its measured cost. Light comes first because the steps of a level say so: rough light (pass 3), then architecture (6), breaking repetition (7), final light (9). No step changes a hash of the simulation unless said; all change the mine's stored pictures.

| Step | What | What is seen after it | Stored pictures and hashes | Waits for |
| --- | --- | --- | --- | --- |
| **1** | **Tone and every lamp number together,** as constants in `look/mod.rs` from `light.json`: exposure, white point, bloom threshold, saturation, vignette; bulb, its fill, lantern, the light round the hand; warm ambient and fog. The spot keeps its cosine shape and 165 degrees for now | A pool with an edge under the bulb, black between bulbs, a warm dark. `shot_luminance`: at least 15% black with bulbs on, the brightest 5% under the bulb | Every picture of the mine. No renderer golden, no hash | The first build of `overnight/joined`. Nothing else |
| 2 | **A shadow for every bulb within 18 m,** 5 at most, 256 wide, kept, fading out from 14 m. `MAX_SHADOW_SPOTS` 4 to 6 | Posts and caps throw shadows from each bulb; camera 3, the long haulage, shows it best | The mine's pictures with bulbs on. Goldens must stay byte for byte | Step 1 |
| 3 | **The square shape of a spot, the bulb at 150 degrees, and the sRGB encode.** Renderer, each behind a setting so that old goldens hold | The pool's edge on walls and floor; black that is black | New goldens for the new settings only | Felipe's choice of the shape; planned as recommended |
| 4 | **Walls from three layers.** The material kind, the painting rule in the wall script, walls at 2,000 triangles; the crushed gallery first | A wall where no metre is like the next, with dust at its foot | The mine's pictures. Its hash only if a collision shape changes: it must not | `overnight/models` merged; steps 1 to 3 |
| 5 | **Stains that carry shine,** steps A1 to A5 of `bunker-air.md` | Soot over the lamp that is dull on shining coal; damp that shines on dull shale | As A5: the mine's hash unchanged | Step 4 |
| 6 | **Bounced light,** B1 and B2; flat ambient to nought | The roof over a bulb and the wall across from a lit one are warm and dim, not black and not grey | The mine's hash once (the set follows the generator) | Can be built beside 2 to 5; judged after 4 |
| 7 | **Lamp fixtures and placed dark:** two glow sprites and a housing light for each bulb, a fog box under each lit bulb in place of marched haze, black plugs in roof gaps and the slot | The bulb is a thing that glows, with air round it; a gap in the roof is a black mouth | The mine's pictures | Sprites (new, small); fog boxes are built |
| 8 | **Dust at each lamp and in the lantern's beam,** E1 with the game's sizes | Specks of 2 to 3 cm turning in each pool | The mine's pictures | Step 7 for the sprite drawing |
| 9 | **A grade for each kind of place,** C1 and C4, five looks | Coal, lime, brick, machine room and wet differ in colour at a glance | The mine's hash once, with the areas | Can be built beside 2 to 8; set last |
| 10 | **Relief,** D1 to D4, only if the time is there | Joints and chips that move as the eye moves, within 6 m | The mine's pictures | Step 4. First to be cut |

After step 5 the corner can be judged against the store picture for the first time; after step 9 it is the target picture, and Felipe says yes or no. Then the passes of `mine-look.md` over the whole mine.

## Dropped or changed from the earlier plans

| Earlier | Now |
| --- | --- |
| White point 3.5 with exposure 0.66, tried on ten pictures (C2) | 1.137 with 0.75, set in step 1. C2 becomes a check, not a choice |
| One bulb with a shadow | Every bulb within 18 m |
| Walls of 8,000 triangles in up to four pictures | 2,000, one material of three layers |
| Stains mostly darken and keep the wall's shine | A stain names its own shine; most of ours cover |
| Dust in a box of 4 m round the eye, motes of 0.15 to 0.4 cm | Dust at each lamp, specks of 2 to 3 cm, and soft clouds |
| Haze marched in every bulb's cone | A fog box under the bulb; the marched haze stays for the lantern and as a setting |
| Decal lift 0.2 cm, relief of 8 to 24 steps | 1 cm; 2 to 14 steps and 3 refinements |
| Saturation 0.75 and vignette 0.35 on the whole game | Neither; a place's grade does it |

## Still a guess

| Guess | What hangs on it | Cheapest test |
| --- | --- | --- |
| **That the game's lamp brightness, set for concrete, gives a pool on rock.** Shale is 0.066 in light and coal 0.005; the game's concrete is not measured, and neither are our baked pictures | Steps 1 to 3. The likeliest to be wrong | Step 1 itself: one picture, then `shot_luminance`. If the brightest 5% is under 100 of 255, raise the bulb toward 12 |
| How thick the game's fog is at a distance | Our fog strength, which is ours | One screenshot of the game down a dark corridor of known length |
| That stored exposure 0 is a factor of 1 | Exposure 0.75 | The program, step 3 of the study |
| Bloom's threshold and weights | 1.5 | The program |
| Where the game multiplies occlusion in, and its probe brightness | Ambient after the bake | The program |
| That 22 bulbs over 161 tiles give "many pools". The game has 74 spots in one wing | Whether the lit mine reads as The Bunker or as one lamp in a void | Camera 3 after step 2 |
| Every frame time | [frame-time.md](frame-time.md) | Its runs 1 to 3 |

## Read as somebody who wants to prove it is still The Dark Descent

| Attack | Answer |
| --- | --- |
| "With the generator off it is one lantern in a black corridor. That is Amnesia 1" | The Bunker in the dark is that too. What differs then is the lantern: a shadow at high size, a pattern with a hard end, specks in the beam (step 8), walls that differ (4, 5), and a warm far edge where Amnesia 1 was blue-black. Without steps 4 and 5 this attack holds |
| "You changed two tone numbers and called it The Bunker" | Alone they burn the picture: today's bulb of 22 under the new curve is white to the walls. Hence one step for tone and lamps |
| "Coal is black. Your lamps light nothing" | True of colour: 39 of 255 right under the bulb. So coal walls get a grey dust layer and stains that are dull on a wall that shines, and the shine formula is judged on coal first |
| "Flat ambient is still there after step 1" | Until step 6. It is warm from step 1 and nought after the bake |
| "Your pool is 150 degrees wide. The game's is 100" | Its 100 from our roof lights no wall above 97 cm. 150 is within its range. If the pool looks like a floodlight, lower the lamp's cone before its brightness |
| "Bulbs are 12 to 24 m apart. That is a few lamps, not many" | Open, and logged. The bulbs are part of the rules, so more of them is Felipe's choice after camera 3 |
| "Three layers by rule give the same average everywhere" | The same fault as the lottery, if one rule serves all. Each place's list sets its share of broken and dust, as it sets its timber |
| "Saturation 1.0 will look like a toy" | Possible before step 9. Each grade may take colour out again; the base no longer does it for all places alike |
| "Nothing was run" | True. Step 1 is the test of this whole page, and it is one build and one picture away |

## Open choices

In `notes/overnight-decisions.md` under "What The Bunker's own files change". The shine formula and the spot's shape were open before; this page plans with GGX and the square shape, and says in "The light, in numbers" what changes otherwise.
