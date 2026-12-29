# From Amnesia 1 to The Bunker: the order of work

The entrance to the plans for the mine's look. Felipe: "it looks like amnesia 1 not amnesia the bunker". Until now the plans rested on guesses; `docs/research/bunker-study.md` has since read the game's own files, and several guesses were wrong. This page says what changed, in which order to build, and what is still a guess. **Steps 1, 3, 2 and 6 are built and drawn; see "Step 1, as drawn", "Steps 3 and 2, as drawn" and "Step 6, as drawn". Nothing else here is built, and the sums of the later steps were done by hand.** The next step is at the end of "Step 6, as drawn".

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
| 2, built | **A shadow for every bulb within 18 m,** 5 at most, 256 wide, kept, fading out from 14 m. `MAX_SHADOW_SPOTS` 4 to 6 | Posts and caps throw shadows from each bulb; camera 3, the long haulage, shows it best | The mine's pictures with bulbs on. Goldens must stay byte for byte | Step 1 |
| 3, built before 2 | **The square shape of a spot, the bulb at 150 degrees, and the sRGB encode.** Renderer, each behind a setting so that old goldens hold | The pool's edge on walls and floor; black that is black | New goldens for the new settings only | Felipe's choice of the shape; planned as recommended |
| 4 | **Walls from three layers.** The material kind, the painting rule in the wall script, walls at 2,000 triangles; the crushed gallery first | A wall where no metre is like the next, with dust at its foot | The mine's pictures. Its hash only if a collision shape changes: it must not | `overnight/models` merged; steps 1 to 3 |
| 5 | **Stains that carry shine,** steps A1 to A5 of `bunker-air.md` | Soot over the lamp that is dull on shining coal; damp that shines on dull shale | As A5: the mine's hash unchanged | Step 4 |
| 6, built | **Bounced light,** B1 and B2; flat ambient to nought | The roof over a bulb and the wall across from a lit one are warm and dim, not black and not grey | The mine's pictures with bulbs on. No hash: the fade is kept beside the simulation, an open choice | Can be built beside 2 to 5; judged after 4 |
| 7 | **Lamp fixtures and placed dark:** two glow sprites and a housing light for each bulb, a fog box under each lit bulb in place of marched haze, black plugs in roof gaps and the slot | The bulb is a thing that glows, with air round it; a gap in the roof is a black mouth | The mine's pictures | Sprites (new, small); fog boxes are built |
| 8 | **Dust at each lamp and in the lantern's beam,** E1 with the game's sizes | Specks of 2 to 3 cm turning in each pool | The mine's pictures | Step 7 for the sprite drawing |
| 9 | **A grade for each kind of place,** C1 and C4, five looks | Coal, lime, brick, machine room and wet differ in colour at a glance | The mine's hash once, with the areas | Can be built beside 2 to 8; set last |
| 10 | **Relief,** D1 to D4, only if the time is there | Joints and chips that move as the eye moves, within 6 m | The mine's pictures | Step 4. First to be cut |

After step 5 the corner can be judged against the store picture for the first time; after step 9 it is the target picture, and Felipe says yes or no. Then the passes of `mine-look.md` over the whole mine.

## Step 1, as drawn

Built on `overnight/look-1` and drawn five times on GitHub's computers with the software renderer, twelve fixed views at 960 by 540, before and after, in colour and in grey. `.github/workflows/pictures.yml` does it on every push to `overnight/pictures` and uploads `mine-before-after` (every picture, the sheets, `luminance.txt`) and `mine-sheets` (the sheets alone). The sheets of each round are in `work/mine-look/round-1-as-written`, `round-1-under-the-tone`, `round-1-switches-kept`, `round-2-bulb-6`, `round-2-bulb-9`, `round-3`, `round-4` and `round-5`, the last. Nothing was drawn on a graphics card, and no frame time was measured: step 1 adds no light and no pass, but the cost of the changed bloom threshold is not known.

**What the pictures show.** The grey veil is gone: the long haulage and the boarded road were lit haze from wall to wall, and are now a lit floor under a bulb, dark beyond it, and the next lit place far off. The lantern's flame is a flame and no longer a white ball. The dark is warm where it was blue-grey. What they do not show: an edge to the pool, shadows of posts, any difference between one metre of wall and the next. With the generator off the picture is still one lantern in a timbered corridor, as the page said it would be until steps 4 and 5.

| Number | Planned | Stands now | Why |
| --- | --- | --- | --- |
| Exposure, white point | 0.75, 1.137 | **held** | The black and the middle sit where the sums put them |
| Bulb falloff, radius, colour; its fill | 0.5, 500 cm, (1, 0.92, 0.72); 0.3, 400 cm, 1.5 | **held** | |
| Lantern, shut and open | 2.5 and 0.8, falloff 0.5, (1, 0.73, 0.43) | **held** | The beam on the close wall reads as before, warmer |
| Warm ambient | (0.003, 0.002, 0.001) | **held** | Too weak to see alone |
| Bulb brightness | 6 | **10** | At 6 the brightest twentieth under a bulb read 75 of 255 in the long haulage and 93 in the boarded road, under the 100 this page asks for. At 10: 93 and 113. Shale and coal are darker than the game's concrete, as feared |
| Bulb cone | power 0.8 at 165 degrees | 0.8, held | A trial at brightness 9 with power 1.6 gave no clearer edge and a duller floor. The edge needs the square shape of step 3 |
| Bloom | threshold 1.5, strength left at 12 | **threshold 1.95, strength 2** | The game's program starts bloom at 0.75 of the white cut: 2.6 in light before exposure, 1.95 after ours. Drawn at 1.5 and at 1.95, the pictures hardly differ. With strength 12 the flame in the hand was a ball a quarter of the picture high: everything that glows had been set for a threshold of 11.2 |
| Bulb glass | not named | **four times as bright** (120, 96, 60) | The glass is lit by the fill, which fell from 3.6 to 0.3, so it had turned into a dull yellow box |
| Light round the hand, lantern shut | 0.75 | **0.25** | In a gallery 220 cm high, 0.75 lit the cap over the head more than the beam lit the floor. Open, it stays 0.75 |
| Fog colour | (0.006, 0.0038, 0.0014) | **(0.0024, 0.0015, 0.0006)** | The plan's value was worked out for the sRGB encode of step 3. Under today's 2.2 power it would read about 22 in red at the far end, not 14 |
| Light at the eye | not named | **0.04**, was 0.16 | 0.07 keeps the dark view as it was (see below); 0.04 takes it nearer to black, 49% black against 39%, and the timber sets can still be told apart |
| Saturation, vignette | 1.0, 0 | **0.8, 0.35** | Open choice, below |
| Haze at a bulb | 0 | **0.0006** | Open choice, below |

**What the sums missed: the new curve is a gain.** For dark and middle light the new tone shows 2.24 times the light of the old one (0.75 x 0.278 / 0.243 against 0.278 / 0.725). Every light the plan did not name became that much brighter: drawn as written, the lamp room's mean rose from 31 to 48 and the dark view lost its black, 51% to 9%. So dusk and dawn, the stove, the porch, the rack lantern, the vault bulbs, the generator's panel and the lift's light are multiplied by 0.45. The lamp room, the mine mouth and the machine room then read as before, within 2 of 255 in the mean. The light at the eye went the same way, to 0.07, and then lower by choice. The dawn of the ending was changed by the same factor and has not been drawn. The dream keeps its old tone, bloom and lantern in `look/dream.rs`, so its pictures do not change; it waits for its own pass.

**The 2.2 power is still there.** The sRGB encode is step 3. Until then a light value meant to read 3 of 255 reads about 11, so black is dark grey. Fog and the light at the eye are set for today's encode and must be raised again in step 3.

**Three switches of the game's menu.** Vignette, colour grade and light haze each have a switch, and `coal-mine/tests/graphics.rs` asks that every switch change the picture. The plan's 0, 1.0 and 0 would have left three switches that do nothing. Kept: vignette 0.35; saturation 0.8, which that test still sees; haze 0.0006, a twelfth of the old 0.007. Drawn with the plan's numbers the lit galleries were warmer (colour strength 0.28 against 0.18 in the long haulage) and had more black (8% against 0%), so the plan's numbers look more like The Bunker; the kept ones keep the menu honest. The test passes with the kept numbers on GitHub's Linux computer.

| View, after against before | Brightest 5% | Middle | Black |
| --- | ---: | ---: | ---: |
| 03 long haulage, bulbs on | 93, was 106 | 28, was 54 | 0%, was 0% |
| 06 boarded road, bulbs on | 113, was 115 | 27, was 49 | 7%, was 4% |
| 04 crushed gallery, open lantern | 69, was 89 | 33, was 42 | 1%, was 2% |
| 09 pillars, no light | 13, was 17 | 8, was 7 | 49%, was 51% |

- **The aim of at least 15% black with bulbs on is not met** in the two views that stand under a bulb. The camera is inside the cone, and what is not lit floor is lit timber. Black needs the edge of step 3 and the shadows of step 2.
- **Stored pictures expected not to match any more** (their scenarios were not run), none recorded again: `scenarios/goldens/mine/walk-0` to `walk-4`, `monster`, `hide-hangs` and `hide-bursts`, each for Windows and Linux. The six `dream-*` should still match. No renderer golden changes.
- **Tests:** none of the mine's own tests had to change. New: `tests/tools/test_mine_light.py` holds `light.json` and the constants of `look/mod.rs` equal.
- **Left to their own steps, from the program:** occlusion darkens the whole finished light once, lamps included, where our plan was ambient only; that belongs with bounced light in step 6. The game keeps up to 16 shadowed spots at 256, 12 at 512 and 4 at 1024 in a frame, so step 2's five bulbs at 256 are well inside it.

## Steps 3 and 2, as drawn

Built on `overnight/look-2`, step 3 first, because the edge and the black of step 1 waited for it. Drawn ten times on this computer's graphics card (RTX 3060, DirectX 12), twelve fixed views at 960 by 540, each round beside the one before, in colour and in grey: `work/mine-look/step-3`, rounds `a-square`, `a2-135`, `a3-120`, `c-shadows`, `b-srgb`, `d-occlusion`, `e1-135`, `e2-plan`, `e3` and `e4`, the last. `r0/before` is the mine as step 1 left it, drawn on the same card. `final` holds step 1 beside the last round, all twelve views in colour and in grey, and `final/cameras-3-4-6.jpg` is the one sheet to look at first.

**In the renderer, each behind a setting whose default draws as before.**

| Setting | Default | What it does |
| --- | --- | --- |
| `SpotLight::shape` | `SpotShape::Cone` | `Square` is the game's form: `(1 - distance from the centre of the projected square) ^ spot falloff power`. The haze follows it |
| `Post::encode` | `Encode::Power` | `Srgb` is the exact sRGB curve. The player's gamma bends it and leaves it alone at 2.2. Unlit and wireframe views keep the power |
| `SpotLight::shadow_fade` | 1.0 | Mixes the spot's shadow out, for a game that lets it go with distance |
| `MAX_SHADOW_SPOTS` | 6, was 4 | Levels keep four under `tickora_level::view::SHADOWED_SPOTS`, so their pictures stay |
| `SpotLight::affected_by_ssao` | false, as it was | Was there already: occlusion over a lamp's light too. Nothing new was needed in the renderer |

- **A pixel skips the spots that do not reach it,** before their shadow maps are read. No setting: the picture is the same.
- **Maps of still lights were already kept:** a spot's map is drawn again only when its casters or the spot change (`renderer/geometry.rs`). Nothing was added.
- **A preload readies six maps and six buffers** when its scene casts a shadow, about 6 MB and the maps: with more spots casting, a walk met its third and fourth caster long after the preload and made buffers in the middle of play, which `tests/drawing.rs` of the mine caught.
- **Byte for byte:** with the final renderer and the mine untouched, all twelve views came out equal to `r0/before` (`r0/engine-final`). Skipping point lights as well moved one pixel of the machine room by one step of 255, so point lights are not skipped.

**What the pictures show.**

| Round | Change | Seen |
| --- | --- | --- |
| `a-square` | The square form at the plan's 150 degrees and power 0.8 | Brighter walls, no edge anywhere. At 150 degrees the form reaches the floor 720 cm out, beyond the lamp's 500 cm, so only distance ends the pool |
| `a2-135`, `a3-120` | 135 and 120 degrees, power 0.5 | At 120 the floor pool ends in black 334 cm out and the wall carries an arch of light. But the eye under a bulb sees no lit surface at its own height, and a player the rules count as lit at 450 cm stands outside the pool |
| `c-shadows` | Five bulbs with a shadow in place of one | Two to four shadowed spots in the views where it was one. The pictures hardly change: a bulb hangs in the middle of a gallery and nothing stands between it and the floor. Posts shade a strip of wall behind them, 20 to 30 cm wide |
| `b-srgb` | The sRGB encode, fog at the plan's value, light at the eye 0.1 | The black arrives: 0% to 18% in the long haulage, 8% to 30% in the boarded road |
| `d-occlusion` | Occlusion over bulbs and lantern | Corners and the feet of posts a little darker; the mean falls by about half a step. Kept because the game does it |
| `e2-plan`, `e3` | The plan's vignette 0, saturation 1.0 and no haze at bulbs; 135 degrees; light at the eye 0.15 | Warmer and with more black: the haze had been a veil over the dark between bulbs |
| `e4` | Vignette 0.35 and saturation 0.8 again, for their switches | Colour strength in the long haulage 0.28 against 0.34, the brightest twentieth 7 lower, 2 to 4 points more black from the dark corners |

| View, now against step 1 | Brightest 5% | Middle | Black | Brightest 5% over middle |
| --- | ---: | ---: | ---: | ---: |
| 03 long haulage, bulbs on | 99, was 93 | 15, was 28 | 31%, was 0% | 6.6, was 3.3 |
| 06 boarded road, bulbs on | 113, was 113 | 16, was 27 | 24%, was 7% | 7.1, was 4.2 |
| 04 crushed gallery, open lantern | 68, was 69 | 28, was 33 | 16%, was 1% | 2.4, was 2.1 |
| 09 pillars, no light | 16, was 13 | 4, was 8 | 72%, was 49% | |

- **The aim of at least 15% black with bulbs on is met.** The brightest twentieth is 99 in the long haulage, one under the 100 this page asks for, and 113 in the boarded road.
- **What is still wrong.** Timber and rock near the eye are one even dim tone: each metre of wall is like the next, which is step 4. Nothing throws a shadow worth the name, because nothing stands in a pool: that is set dressing, not light. Above the pool the gallery is black where The Bunker is warm and dim: that is bounced light, step 6. The crossroads lost its dome to the dark (55% black). The crushed gallery under the open lantern is still one lantern in a timbered corridor, as this page said it would be until steps 4 and 5. The lamp room, the mine mouth and the machine room are darker in the mean by 4 to 5 of 255, because their lights were set for the old encode; they were not set again.

**Numbers that moved against the plan.**

| Number | Planned | Stands now | Why |
| --- | --- | --- | --- |
| Bulb width | 150 degrees | **135** | At 150 there is no edge. 135 is the narrowest that still lights the floor to the 450 cm ring the rules count as lit (466 cm) |
| Bulb form power | 0.8, the game's middle value | **0.5** | Holds the pool brighter toward its edge and ends it faster. Inside the game's range of 0.3 to 2 |
| Haze at a bulb | 0 | **0**, was 0.0006 | The plan's value. The marched haze stays for the lantern's beam, so the menu's light haze switch still changes the picture (5,672 pixels in the game's test) |
| Saturation, vignette | 1.0, 0 | **0.8, 0.35**, still | Drawn with the plan's values in `e2-plan` and `e3`: warmer, and nearer The Bunker. But then their two switches change nothing. Taking the two out of the menu was tried and broke three tests of the menu's layout, so it was put back; which switch goes is an open choice |
| Fog colour | (0.006, 0.0038, 0.0014) | **held**, was (0.0024, 0.0015, 0.0006) | Worked out for the sRGB encode, which is now there |
| Light at the eye | not named | **0.15**, was 0.04 | The new encode holds black: at 0.04 the dark view would show nothing. 72% of it is black now against 49% |
| Shadows | Every bulb within 18 m, 5 at most, fading from 14 m | **held** | With the lantern that is 6, the new limit |

- **Stored pictures expected not to match any more** (not run, none recorded again): the same as after step 1, `scenarios/goldens/mine/walk-0` to `walk-4`, `monster`, `hide-hangs` and `hide-bursts`, each for Windows and Linux. The six `dream-*` should still match: the dream keeps the power encode and its own lights. `arena`, `lighting` and `crates/tickora-render/tests/pictures` use none of the new settings.
- **Time,** `effect_cost` on the RTX 3060 at 1920 by 1080, four views underground with bulbs and lantern, the median of a whole frame: 3.40 ms before and 2.80 ms after with no effect on, 5.46 ms before and 4.53 ms after with all of them, both programs run one after the other. An earlier run of the "before" program gave 3.20 and 4.89, so the two are equal within what one run differs from the next: the step costs nothing that this measure can see. The measure holds each view still, so the five maps are drawn once and kept; what a moving creature or a swinging lantern costs in maps drawn again is not measured, and no GTX 1080 was at hand.
- **Four tests fail, here and on `overnight/look-1` alike, none from this step:** `play::tests::the_mouse_hovers_clicks_and_turns_settings` and `screens::tests::every_screen_stays_inside_every_frame_with_separate_targets` in `coal-mine`, `both_first_levels_are_written_the_way_the_editor_writes_them` in `tickora-level`, and `creature::mare::tests::she_keeps_out_of_the_walls_wherever_she_stops_and_turns` in `tickora-mine`.
- **Clippy stops in `tickora-render/src/surface.rs:458`,** a line this step did not touch (a version compared with its own least value), before it reaches the new code; the `queue` that nothing uses at `renderer/geometry.rs:412` was there too. Every other test of `tickora-render`, `tickora-level`, `tickora-mine` and `coal-mine` passes.
- **Tests:** `tests/tools/test_mine_light.py` now holds the form, the encode, occlusion and the shadow numbers too. New in the renderer: the square form against its reference, the encode against its curve, the shadow fade and six maps at once.

**The next step** is step 4, walls from three layers, with step 6, bounced light, built beside it: the two faults that are left in cameras 3 and 6 are walls alike from metre to metre and black above the pool. Before either, put two or three things on the floor of the long haulage and the boarded road, a tub, a prop, a pile of timber, so that the five shadows have something to fall from; today they cost their time and show nothing.

## Step 6, as drawn

Built on `overnight/look-3`, on the joined engine. Drawn four times on this computer's graphics card (RTX 3060, DirectX 12), the twelve fixed views at 960 by 540, each beside the mine as steps 3 and 2 left it, in colour and in grey: `work/mine-look/step-6`, rounds `r1` to `r4`, and `final`, which is `r4`. `final/cameras-3-4-6.jpg` is the one sheet to look at first. The four tests that failed after steps 3 and 2 pass on the joined engine, and clippy now reaches the light's code and passes.

**What was built.** The engine side is in [phase-8-ambient-probes.md](phase-8-ambient-probes.md), "Light sets, as built for the mine". In the mine:

- **A box for each open tile underground,** 166 of them, 375 by 375 by 550 cm, light caught 125 cm over the floor, and **a set for each lamp,** 24: the 22 bulbs with their fill, and the two bulbs of the vault. `look/bounce.rs`.
- **Each frame** the game sends the boxes of the tiles in sight and their neighbours, 96 at most, and multiplies each lamp's set by what that lamp gives in that frame: flicker, the nine nearest, the fade. A dark lamp has no bounce. With the generator off nothing is sent, and the frame is drawn without the probe code at all.
- **Flat ambient underground is nought.** The yard keeps its dusk.
- **The fade.** `look::Supply` rises and falls over 30 ticks, half a second, with an eased curve, and lamps and bounce follow it together. The game keeps it beside the simulation (`Game::supply`); it is not hashed. `look::scene3` without it switches at once, as before, so tools and tests draw what they drew.
- **Creatures, the hide and the hand** are drawn by the same shader as walls and take the light of the box they stand in; nothing was added for them. The sleeve and the lantern's body in cameras 3 and 6 show it.
- **The glass of a bulb** multiplies the light it gets by 120, so the bounce made it a wider ball of light (`r1`). Its colour is turned down by as much as the bounce adds (`keep_the_glass`).

**What the pictures show.** In the boarded road, camera 6, the boards of the roof and the cap over the bulb were black and are dim and warm; the upper part of both walls is a little lighter. In the long haulage, camera 3, the roof boards over the eye show, and the lit place far off is as it was. The crushed gallery, camera 4, is drawn with the generator off: it did not change, because the lantern in the hand does not bounce. The crossroads and the dark pillars did not change either: a place with no lamp stays black. It is a small step in these pictures, smaller than the edge and the black of step 3: the roof is no longer a hole, and that is all. At the bake's full strength (`r1`) it is plain to see, and it costs the black; see the table.

| Round | Brightness of the bounce | 03 long haulage: brightest 5%, middle, black, contrast | 06 boarded road |
| --- | ---: | --- | --- |
| before | none, flat ambient 0.003 | 99, 15, 31%, 6.6 | 113, 16, 24%, 7.1 |
| `r1` | 1.0, the glass not yet kept | 101, 22, 20%, 4.6 | 119, 23, 11%, 5.2 |
| `r2` | 0.6 | 100, 19, 24%, 5.3 | 112, 19, 14%, 5.9 |
| `r3` | 0.4 | 100, 18, 26%, 5.6 | 112, 18, 17%, 6.2 |
| `r4`, kept | **0.5** | **100, 19, 25%, 5.3** | **112, 19, 15%, 5.9** |

- **Asked for: at least 20% black under a bulb, contrast at least 5, the middle no higher than 22.** Met in the long haulage. In the boarded road the middle and the contrast are met and **the black is not: 15%**. A tenth of that picture is roof and cap near the eye, which were under 8 of 255 and read 11 now. The roof cannot be seen and counted as black at once; at 0.2 the black would be near 20% and the roof would hardly show. This is an open choice.
- **The other views,** mean of 255, after against before: lamp room 25.6 and 25.6, mine mouth 17.5 and 17.5, crushed gallery 31.9 and 32.1, horse road 27.9 and 28.2, crossroads 11.2 and 11.3, machine room 10.0 and 10.4, pillars 23.2 and 22.9, dark pillars 5.2 and 5.6, cage 17.6 and 17.9. Where no lamp is lit the picture is darker by the ambient that went.

**Known faults.**

- **Light past a fallen roof.** The bake knows the mine as it starts. When a roof falls and closes a gallery, the bounce of a lamp beyond the fall stays in the boxes on this side. It is dim, and the heap itself is drawn; it was not seen in a picture, because none of the views has a fall.
- **The door of the lamp room** is not in the bake, so the bake sees it open.
- **One light for a whole box.** A box gives the same light to the wall beside the lamp and to the wall 3 m on, apart from the blend with the next box. A post does not shade the bounce; occlusion darkens corners.
- **The lantern does not bounce,** so with the generator off the mine is as before, a little darker.
- **A game loaded during the half second of the fade** shows the lamps full or out at once.

**Time.** `effect_cost` on the RTX 3060 at 1920 by 1080, four views underground with bulbs and lantern, 400 rounds, the median of a whole frame, the programs of before and after run in turn three times. With no effect on: 3.48, 3.02 and 2.97 ms before, 3.19, 3.33 and 3.17 ms after. With all of them: 5.59, 4.87 and 4.79 ms before, 4.98, 5.08 and 4.88 ms after. By the middle run of each that is 0.17 ms more without effects and 0.11 ms more with all, which is less than one run differs from the next (0.5 ms before), because other work was on this computer; the longest frames (27 to 70 ms) are that other work too and say nothing. For a GTX 1080, by the card's factor of 1.43: about 0.16 to 0.24 ms more, inside the 0.7 ms that `bunker-air.md` set aside. The measure does not part the card's time from the processor's, so the processor's factor of 1.25 was not applied: what the processor does each frame for this is to add up at most 96 boxes over the lit lamps, and it was not timed alone. As an upper end, the whole frame of 4.98 ms taken as card time is 7.1 ms on a GTX 1080. No GTX 1080 was at hand. The bake takes 0.42 s on 12 threads and 1.54 s on one; the file is 45,149 bytes.

**Stored pictures expected not to match any more** (their scenarios were not run, none recorded again): `scenarios/goldens/mine/walk-0` to `walk-4`, `monster`, `hide-hangs` and `hide-bursts`, each for Windows and Linux, as after steps 1 to 3; now also because the flat ambient went. The six `dream-*` should still match: the dream has its own light. `arena`, `lighting` and `crates/tickora-render/tests/pictures` have no probes, and the renderer's tests that compare them pass.

**Tests.** `crates/tickora-mine/tests/bounce.rs`: the file is the one this mine bakes; no place asks for more than 96 boxes; boxes meet only where galleries meet; the roof over a bulb is warm and dim and a place far from lamps is black; with the generator off nothing is left; the bounce comes and goes with its lamps; turning on the spot changes no light. In the engine: single lamps add up to all lamps, a closed set takes no sky, the square form against the renderer's, the file.

**The next step** is step 4, walls from three layers. Light can do no more for cameras 3 and 6 until each metre of wall differs from the next and something stands in the pools. Two things of this step wait for Felipe: the brightness of the bounce, and whether the fade belongs in the simulation. After step 4, bake again (`bake_light`; the test names the command when the file is old), and judge the brightness again on the new walls, which will be lighter where dust lies.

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
| ~~That stored exposure 0 is a factor of 1~~ | Exposure 0.75 | Answered from the program: the factor is 2 to the power of the stored value, so 1 |
| ~~Bloom's threshold and weights~~ | 1.95 | Answered from the program: 0.75 of the white cut, three blur levels at a quarter, an eighth and a sixteenth, all weighted 1. Our blur levels and strength 2 are still ours |
| Where the game multiplies occlusion in, and its probe brightness | Ambient after the bake | The program |
| That 22 bulbs over 161 tiles give "many pools". The game has 74 spots in one wing | Whether the lit mine reads as The Bunker or as one lamp in a void | Camera 3 after step 2 |
| Every frame time | [frame-time.md](frame-time.md) | Its runs 1 to 3 |

## Read as somebody who wants to prove it is still The Dark Descent

| Attack | Answer |
| --- | --- |
| "With the generator off it is one lantern in a black corridor. That is Amnesia 1" | The Bunker in the dark is that too. What differs then is the lantern: a shadow at high size, a pattern with a hard end, specks in the beam (step 8), walls that differ (4, 5), and a warm far edge where Amnesia 1 was blue-black. Without steps 4 and 5 this attack holds |
| "You changed two tone numbers and called it The Bunker" | Alone they burn the picture: today's bulb of 22 under the new curve is white to the walls. Hence one step for tone and lamps |
| "Coal is black. Your lamps light nothing" | True of colour: 39 of 255 right under the bulb. So coal walls get a grey dust layer and stains that are dull on a wall that shines, and the shine formula is judged on coal first |
| "Flat ambient is still there after step 1" | It is nought since step 6 |
| "Your pool is 150 degrees wide. The game's is 100" | Its 100 from our roof lights no wall above 97 cm. 150 is within its range. If the pool looks like a floodlight, lower the lamp's cone before its brightness |
| "Bulbs are 12 to 24 m apart. That is a few lamps, not many" | Open, and logged. The bulbs are part of the rules, so more of them is Felipe's choice after camera 3 |
| "Three layers by rule give the same average everywhere" | The same fault as the lottery, if one rule serves all. Each place's list sets its share of broken and dust, as it sets its timber |
| "Saturation 1.0 will look like a toy" | Possible before step 9. Each grade may take colour out again; the base no longer does it for all places alike |
| "Nothing was run" | True. Step 1 is the test of this whole page, and it is one build and one picture away |

## Open choices

In `notes/overnight-decisions.md` under "What The Bunker's own files change". The shine formula and the spot's shape were open before; this page plans with GGX and the square shape, and says in "The light, in numbers" what changes otherwise.
