# The standard: one corner of the mine

Step 4 of `game-production-steps`, the target picture, for the mine itself: the boarded road, view 6 of `specs/mine/look/views.json`, tiles (1,8) and (1,9), six metres of road under one bulb. It follows [mine-pass-7.md](mine-pass-7.md).

## What the picture must hold

Written before any change. From a photograph of a timbered haulageway of 1933 (NIOSH, in the CDC's picture library, number 9710), from store picture 1 of The Bunker (`work/bunker-compare/ref/steam-0.jpg`) and from `docs/research/bunker-study.md`, "For the level artist".

1. **Three dark shapes and one bright one.** The set and the walls beside the eye are dark frames, the pool under the bulb is the one bright shape and fills under a fifth of the picture, the far end is black with one small warm pool where the lines meet. The Bunker's picture has exactly this: two dark near walls, two lamps, a fire at the far end.
2. **Walls that are built, not drawn.** Boards of 8 to 30 cm, none of them straight or alike, a fifth short, split or gone; behind every gap rock and packing that takes a little light, never a flat black. In the photograph the posts lean in at the top and the lagging bulges between them.
3. **A roof of lagging.** Split boards over the caps, sagging, black with soot over the bulb, never one grey plate.
4. **A floor with a middle and two sides.** Trodden and damp where one walks; fines and spilled coal heaped against the walls; sleepers half sunk across it; and no edge between them that a ruler drew.
5. **Two or three surfaces that answer the lamp.** Water standing in the low middle that mirrors the bulb, the shade of the lamp, one tarred post that shines.
6. **Every board its own tone,** from tar black to dry and pale; dark from the floor to the knee with coal dust and damp; pale and rubbed at shoulder height on the posts beside the way, where hands and carts pass.
7. **Things in two groups, with empty floor between,** all within 35 cm of a wall: what a man put down (a spade, a lantern that burned out, a tin) and what hangs (sacking on a nail, a notice).
8. **One thing of colour.** The Bunker has its red. Here one notice in red enamel, and nothing else in the picture that is not brown, grey or black.
9. **A lamp that is a thing.** A shade over the bulb, and a cable that sags from hook to hook along the caps, as the wires do along the wall of the photograph.
10. **Air.** A cone of haze under the bulb, specks that turn in it, a dark that is warm (red three times blue), and corners of the picture that fall away.

## Does it stand

**No.** The sheet is `work/kit-drawn/mine_corner.jpg`: view 6 before, top left, and five pictures after (`work/corner/r8`), 1920x1080 on the card, with the kit folder `work/kit-made-15`. Each was asked: would a player who knows The Bunker believe it comes from there?

| Picture | Answer | Why |
| --- | --- | --- |
| View 6, looking east | No | The air, the boards and the floor now hold. But the cap 25 cm over the eye is one pale bar across the top, the bulb is a ball of light with no fitting to be seen, the walls beside the eye are lit as evenly as the far ones, and nothing is wet |
| From the other end, looking west | No | The same pale bar, and the far half of the road has nothing in it |
| Close to the south wall, lantern lit | Nearly | Dark brown timber, a warm lantern, haze in the far pool. The nearest of the five. The boards are still sharp-edged prisms and no surface shines |
| Down at the floor | No | One picture of gravel from wall to wall, things of a few faces and one colour each, a heap of coal that reads as a grey sheet |
| The bulb out, lantern alone | No | Dark and calm, but the sets ahead stand as a ladder of the same frame, and the far boards are pale |

What a stranger says first of view 6: "a wooden tunnel in a game, with fog", no longer "a model of a mine".

**In numbers** (`shot_luminance.py stats`): middle value 33 before, 28 after; red to blue 1.3 before, 1.56 after (The Bunker's dark is 3); saturation 0.24 before, 0.43 after.

## The second half: does it stand now

**No, but three of eight pictures do.** The sheet is `work/kit-drawn/mine_corner_2.jpg`: eight pictures at 1920x1080 (`work/corner/n8`), kit folder `work/kit-made-16`, kit branch `overnight/kit`. Five are the pictures above; three more were taken while walking and turning. Each was looked at whole and at a quarter of its size.

| Picture | Answer | Why |
| --- | --- | --- |
| a. View 6, looking east | Nearly | Three dark shapes and one bright one now: the cap overhead is black with soot, the walls beside the eye are dark, the pool under the bulb is the one bright thing. The bulb is still a bare ball, and the far middle is a grey veil of haze |
| b. From the other end, looking west | Yes | Dark frame, one pool, the spade against the light, coal at the foot of the wall |
| c. Close to the south wall, lantern lit | Yes | Stained cloth on the arm, a tin shutter with seams, dark timber. The boards still end in straight saw cuts |
| d. Down at the floor | No | Coal is black with lumps and the tools are scans, but the floor is one picture of gravel from wall to wall |
| e. The bulb out, lantern alone | No | Caps are dark now; the posts further on still stand as pale stripes, one after another |
| f. Turning to the south wall | No | A wall of dark planks and nothing else; no mark, nail or stain to rest the eye on |
| g. Looking back west, a little up | Yes | Lagging, cable, cap and bulb read as built things |
| h. Coming in round the corner | No | The damp floor shines over the whole foreground, and through the gap on the left the rock is a flat dark sheet |

**Beside The Bunker** (`work/kit-drawn/mine_corner_bunker.jpg`, view 6 left, store picture 1 right, equal size). In numbers: mean 32 against 27, middle value 16 against 27, black 29% against 32%, saturation 0.41 against 0.18. What differs, in the order the eye finds it:

1. Their lamps have shades that cut the light: the wall is black above a drawn edge and lit below it. Our bulb lights walls, roof and air alike.
2. Their picture is nearly grey with one warm lamp and one red; ours is brown all over, twice as saturated.
3. Their walls carry cracks, peeled plaster and stains at every size; our boards have tone and shape but no marks, and the floor none at all.
4. Their floor is wet and gives the lamp back; ours cannot.
5. Their haze is thin and holds bright specks; ours is a grey veil in the far middle.
6. Their hand is a dark glove with stitching one can read; ours is cloth with folds, from pictures of 128 pixels.

### What was built in the second half

| What the eye found | What was done | Where |
| --- | --- | --- |
| The cap overhead, pale and flat | Every cap and lagging board is sooted from 176 cm up and darker underneath; squared caps have worn edges, a twist and ragged ends. The pale bar was limewash on two of five squared sets | `island_tone`, `worn`, `squared` in `tools/mine_kit/wood.py` |
| The sleeve of rings, the black lantern | A wound wrap and a folded sleeve with cuff and seam in place of four rings; coal grime baked into both cloth pictures; the shutter is dented tin with three seams and brass lips, of rust where it was bare metal, which draws black without reflections | `tools/meshkit/hands.py`, `shutter` in `objects.py`, `specs/mine/psx_bake.json` |
| Coal like grey foil | Matte black fines under about thirty faceted lumps a metre | `spill` in `road.py` |
| Boards as prisms | Chamfered edges that wander and chip, a twist of up to 3 degrees, ragged ends; near level only | `board`, `worn` |
| Things of one colour | Scans from Poly Haven: spade, pick, sledge, bucket, can, lantern, each with its own pictures at 512 or 256 pixels, toned down; helmet and tin taken out. Credited in `assets/gen/mine/CREDITS.md` from `specs/mine/cc0_models.json` | `leaned`, `things`, `scans` in `kit.json` |
| Nothing wet | The road's floor is the kit's damp kind: dark patches that shine in the low places, by roughness alone. No post was made to shine | `place` h in `kit.json`, `laid.json` |
| The ladder of pale frames | Sooted caps, squared posts that lean up to 3.4 degrees | `squared` |
| Light on near and far walls alike | The fill under a bulb reaches 3.3 m where it reached 4.5, and falls off faster | `FILL_RADIUS_CM`, `FILL_FALLOFF` in `look/mod.rs` |

Also mended: packing poles came up to 12 cm out of two boarded walls, through the boards; they stay behind them now.

### Today's mine, without the kit

The ten views of `views.json`, before the first half (`work/pass7/final/today`) and now (`work/corner/v_after`, the pairs in `work/corner/v_pairs_0.jpg` and `v_pairs_1.jpg`):

| View | Now | |
| --- | --- | --- |
| 01 lamp room, 02 mine mouth, 05 horse road, 09 pillars, 10 cage | The same | The arm is better in each |
| 04 crushed gallery | The same | The far end is brown-black where it was black |
| 06 boarded road, 07 crossroads | Better | Walls beside the eye are darker, the bulb has air round it |
| 08 machine room | The same, after the fog was darkened | With the first half's fog a brown sheet stood where black was; the fog is (0.006, 0.004, 0.0015) now |
| 03 long haulage | **Worse, and not mended** | The black between the bulbs is gone: the darkest twentieth of the picture is 17 of 255 where it was 1. It is the haze of the bulb overhead, not the fog. A place cannot have its own value yet, so the old one could not be given back there alone |

### What it costs now

View 6, RTX 3060, 40 frames, four runs, while one other build ran: sum for a GTX 1080 10.00, 9.35, 9.95 and 10.57 ms, against 8.08 and 8.35 before the first half. **In the mean 1.75 ms more; one run of four is over the 2 ms.** The card alone is steady: 4.73 to 4.76 ms against 3.72 and 3.79, 1.0 ms more; the rest is the processor's time, which moved between 2.0 and 3.0 ms with the other build. Triangles 65,865 against 39,405. A run on a quiet machine is owed.

Tests: `cargo test --release -p tickora-mine --lib -- look:: hands::` 46 of 46, `tests/tools/test_mine_assets.py` 15 of 15, `cargo fmt --check`. The arm and the shutter first went over the frame limit of 25,000 triangles; they now have fewer triangles than before this work (hand with lantern 2,250 against 2,410). **Not run:** clippy, the other tests of the workspace, the kit's own tests, and the stored pictures of the mine.

### Is the standard ready to be given to other makers

**No.** The numbers in the table below can be followed, and pictures b, c and g show what they give. But a maker who follows them gets picture d, f and h as well. Three things must come first:

1. **Lamp shades that cut light,** a cone and its shadow for each lamp of a place. The bulb's light is one the rules know, so it was left alone.
2. **Marks on boards and floor:** nails with rust under them, splits, stains and prints, as decals or a second picture mixed in. Stains belong to another worker today.
3. **Light and grade by place:** haze, fill, fog and saturation are one number for the whole mine; the long haulage pays for the boarded road.

After those: reflections for water, pictures larger than 128 pixels for the hand, a fitting for the bulb.

## What was built in the first half

| What | Where | Mine-wide or the corner |
| --- | --- | --- |
| Boarded walls: boards of 8 to 31 cm, each with its own tone among four kinds, a tenth gone, a tenth broken off, a tenth rotted from the foot, rails that break, one slipped board; behind them rock and packing poles 7 to 24 cm back | `boards_wall` in `tools/mine_kit/road.py` on `overnight/kit` | Every boarded wall |
| A roof of lagging: single boards and poles over the caps, sagging, with dark rock above the gaps | `lagging`, the same file | Every boarded roof |
| Floor: dust and rubble a third apart in tone where they were three times apart, neutral where they were blue, the edge between them wider and dark towards the walls | `floor` in `tools/mine_kit/rock.py`, `floor_dirt` and `floor_rubble` in `kit.json` | Every floor of the kit |
| Things: sleepers half sunk, coal spilled against the walls with lumps, a spade, a lantern, a tin, two bottles, a helmet on the wall, a rope on a peg, offcuts, a red notice | `things`, laid by `dressed` in `kit.json` | Tiles (1,8), (1,9), (1,10) |
| A shade over each bulb and a cable along the south wall on hooks, sagging | `lamp`, `cable` | The boarded road |
| Haze under every lit bulb | `LAMP_HAZE` 0.0018 in `look/mod.rs` | Mine-wide, with or without the kit |
| Dust: 120 specks of 0.1 to 0.3 cm in a box of 2.4 m under the nearest lit bulb within 10 m, falling 0.035 cm a tick | `look/specks.rs` | Mine-wide |
| A warm dark: fog (0.028, 0.018, 0.007) where it was black; the eye's own light warm and 0.09 where it was blue and 0.15; the fill under a bulb 0.8 where it was 1.2; vignette 0.5, saturation 0.95 | `FOG`, `EYE_COLOUR`, `EYE_INTENSITY`, `FILL_INTENSITY`, `POST` | Mine-wide |
| One tile measured alone, each look apart | `mine_walk_cost FRAMES WIDTH HEIGHT ROW COLUMN` | Tool |

The three that did most: the haze under the bulb, the floor without its cut-out path, and the eye's own light made warm and weak (it was what turned the cap overhead into a grey plate).

Tried and taken out: standing water (a flat black shape, since nothing is mirrored), sacking on the wall (a flat pale sheet, since no cloth picture is in the kit).

## The standard for every other road

A script or a maker can check each line. Distances are in the tile's frame, 300 cm a tile.

| | Number |
| --- | --- |
| Board or lagging widths | 8 to 31 cm, in three classes (28%, 47%, 25%); no two neighbours within 2 cm |
| Tones of timber in one wall | at least three of the kit's kinds; no kind over 55% |
| Boards gone, broken or rotted | 8 to 12% each, never in the outer 25 cm of a tile |
| Behind any gap | a surface 7 to 24 cm back that takes light; no flat black plane at the near level |
| Floor layers | lightest to darkest tint at most 2 to 1; the edge between two layers at least 60 cm wide |
| Things on the floor | within 35 cm of a wall, none in the 230 cm of the way; nothing over 3 cm high in the way |
| Groups | two or three groups in 9 m, 3 to 6 things each, at least 150 cm of empty wall between groups |
| Colour | one thing of full colour in 9 m, under 0.5% of the picture; everything else brown, grey or black |
| Plain colours of things | at most 0.14 in linear light (timber gives back 0.07 to 0.11); pale enamel 0.32 |
| Each lit bulb | a shade, a cable to a wall and along it on hooks 100 cm apart with 9 cm of sag, haze, specks when nearest |
| The picture | middle value 20 to 30 of 255, black 12 to 20%, red to blue at least 1.5 |
| Triangles | a wall 700, a roof 1,100, the things of a tile 1,000 to 2,700, a lamp 1,000, a cable 470 |

## What it costs

- **Time of a frame,** view 6, RTX 3060, 40 frames, two runs each with no other build running: card 3.72 and 3.79 ms before, 4.54 and 4.57 after; processor 2.21 and 2.35 before, 1.94 and 2.06 after. **Sum for a GTX 1080: 8.08 and 8.35 ms before, 8.91 and 9.11 after: 0.8 ms more,** or 1.1 ms by the card alone. Triangles 39,405 before, 50,834 after. The last numbers of light (eye, fill) and the specks of one bulb in place of two came after this run; a run after them stood beside two other builds and is not counted (`work/corner/measured`).
- **Work:** this corner took one session of about 115 turns: 417 lines of Python for the pieces, 87 lines of Rust for the specks, eight rounds of pictures.
- **Tests:** `cargo test --release -p tickora-mine --lib look::` passes, 39 of 39, and `cargo fmt --check`. The heaviest frame of today's mine came to 25,736 triangles with specks at two bulbs, over the 25,000 its test allows, which is why only the nearest bulb has them. **Not run:** clippy, the other tests of the workspace, and the stored pictures of the mine, which every mine-wide change of light here alters.

## What still gives it away, and what each needs

1. **Nothing is wet and nothing is mirrored.** Needs reflections of lamps in flat water in the renderer, or a baked mirror picture. Renderer work.
2. **Two layers still meet along the triangles.** Needs the mix broken by a picture or by noise in `layers.rs`: a new member of the material, its test and the same in the baker.
3. **Things are of one colour and few faces.** Needs scanned things with their own pictures through `tools/scan_import` (the spade and the lantern of Poly Haven are already in `work/models-in`), and a cloth picture.
4. **The bulb has no fitting one can see,** because the glass glows 120 times over white. Needs a weaker glass and a glow drawn round it.
5. **Boards are prisms with sharp edges.** Needs split ends, a bevel, and chips at the foot.
6. **Walls beside the eye are as bright as far ones.** Needs the fill to fall off faster, or the bulb's light kept off the tile the eye stands in.
7. **No grading by place.** Saturation and vignette are all the renderer has.

**To bring the whole mine there, an estimate:** points 1, 2, 4 and 7 are engine work, about four sessions; points 3 and 5 about three; then things, shades and cables for the eighteen other places at two or three places a session, about eight; stored pictures and a clean walk, one. **About sixteen agent sessions, and the corner must first stand.**

## Next step

Give a place its own haze and fill (a table by place letter beside `LAMP_HAZE` and `FILL_INTENSITY` in `crates/tickora-mine/src/look/mod.rs`), set the long haulage's haze to nought, and draw view 03 again against `work/pass7/final/today/03_long_haulage.png`. Then measure view 6 on a quiet machine: `mine_walk_cost 40 1920 1080 1 8` with `TICKORA_MINE_KIT`.

## Open choices

Each was taken as the recommended option and is still Felipe's to make.

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| The eye's own light | blue, 0.15, as it was; warm and 0.09; none | warm and 0.09. The Bunker's ambient is warm and nearly black. The player sees less with no lamp | `EYE_COLOUR`, `EYE_INTENSITY` in `look/mod.rs` |
| Haze under bulbs | off, as `bunker-air.md` set it; on at 0.0018 | on. The Bunker hangs a fog box and dust at each lamp; our marched haze is what is built | `LAMP_HAZE` |
| The fill under a bulb | 1.2; 0.8; The Bunker's 0.3 | 0.8 | `FILL_INTENSITY` |
| The colour of the fog | black; a warm brown | (0.028, 0.018, 0.007). The Bunker's is (0.14, 0.09, 0.03) over 40 m | `FOG` |
| Vignette and saturation | 0.35 and 0.8; 0.5 and 0.95 | the second | `POST` |
| Specks | none; small lit shapes at the nearest bulb; soft sprites, which the renderer cannot draw | the second | `DUSTY_LAMPS` to 0 |
| These changes of light for the whole mine or one place | the whole mine; the boarded road alone | the whole mine: the numbers are constants, and a place has no light of its own yet | the constants above |
| Floor tints, mine-wide | as pass 7; closer and neutral | closer and neutral | `floor_dirt`, `floor_rubble` in `kit.json` on `overnight/kit` |
| Things of the corner | in the laying rule by lot; laid by hand in `dressed` | by hand, three tiles | `dressed` in `kit.json` |
| The fill's reach | 4.5 m with falloff 1.0; 3.3 m with 1.7 | the second, mine-wide | `FILL_RADIUS_CM`, `FILL_FALLOFF` |
| The fog's colour, again | (0.028, 0.018, 0.007); (0.006, 0.004, 0.0015); black | the middle one: the machine room kept its black | `FOG` |
| Haze in the long haulage | leave it; halve the haze mine-wide; wait for values by place | left, and reported as worse | `LAMP_HAZE` |
| Soot on caps | by the set's own style; every cap and lagging board black from 176 cm | the second, in every place of the kit | `CAP_SOOT`, `CAP_SOOT_FROM_CM` in `wood.py` on `overnight/kit` |
| The road's floor | dry; damp | damp, the whole boarded road | `place` h in `kit.json`, then `lay.py` |
| Things | made shapes; scans from Poly Haven | scans; helmet and tin taken out | `things` in `road.py` |
| The arm | rings; wound wrap and folded sleeve, grime in both pictures | the second, for all three arms | `forearm` in `tools/meshkit/hands.py`, `psx_bake.json` |
| The shutter's surface | iron; rust with brass lips | the second | `shutter` in `tools/meshkit/objects.py` |
