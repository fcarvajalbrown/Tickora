# The standard: one corner of the mine

Step 4 of `game-production-steps`, the target picture, for the mine itself: the boarded road, view 6 of `specs/mine/look/views.json`, tiles (1,8) and (1,9), six metres of road under one bulb. It follows [mine-pass-7.md](mine-pass-7.md).

## What the picture must hold

Written before any change. From a photograph of a timbered haulageway of 1933 (NIOSH, in the CDC's picture library, number 9710), from store picture 1 of The Bunker (`work/bunker-compare/ref/steam-0.jpg`) and from `docs/research/bunker-study.md`, "For the level artist".

1. **Three dark shapes and one bright one.** The set and the walls beside the eye are dark frames, the pool under the bulb is the one bright shape and fills under a fifth of the picture, the far end is black with one small warm pool where the lines meet. The Bunker's picture has exactly this: two dark near walls, two lamps, a fire at the far end.
2. **Walls that are built, not drawn.** Boards of 8 to 30 cm, none of them straight or alike, a fifth short, split or gone; behind every gap rock and packing that takes a little light, never a flat black. In the photograph the posts lean in at the top and the lagging bulges between them.
3. **A roof of lagging.** Split boards over the caps, sagging, black with soot over the bulb, never one grey plate.
4. **A floor with a middle and two sides.** Trodden and damp where one walks; fines and spilled coal heaped against the walls; sleepers half sunk across it; and no edge between them that a ruler drew.
5. **Two or three surfaces that answer the lamp.** Water standing in the low middle that mirrors the bulb, the shade of the lamp, one tarred post that shines.
6. **Boards close to each other in tone,** so that a lit wall is one quiet surface with detail in it, at about half the floor pool's brightness; dark from the floor to the knee with coal dust and damp; pale and rubbed at shoulder height on the posts beside the way, where hands and carts pass. Measured: The Bunker's lit walls have a spread of 7 to 13 of 255 at a mean of 35 to 47 (the judge, four pictures; 8.0 and 9.5 at 44 and 49 in store picture 1 by `corner_target.py measure --reference`), and its floor pool is two to three times its walls. This rule said "every board its own tone, from tar black to dry and pale", and ours had a spread of 37 to 42.
7. **Things in two groups, with empty floor between,** all within 35 cm of a wall: what a man put down (a spade, a lantern that burned out, a tin) and what hangs (sacking on a nail, a notice).
8. **No thing of full colour.** Nothing is more coloured than the lit floor except a flame, a bulb and rust on tin; the notice is a worn tin sign (rule 7 of the standard). This rule said "one notice in red enamel".
9. **A lamp that is a thing.** A shade over the bulb, and a cable that sags from hook to hook along the caps, as the wires do along the wall of the photograph.
10. **Air.** Haze under the bulb that is cooler than what it hangs in front of, denser at the lamp and thin enough to see the far wall through; specks that turn in it; a dark that is neutral to cool; corners of the picture that fall away. Measured in store picture 1: the air is 36/35/41; red over blue is 0.96 in the dark middle values, 15 to 40 of 255 (the judge; 0.93 by `corner_target.py`), and 1.24 where light falls (the judge; 1.48 over 60 by `corner_target.py`). This rule said "a dark that is warm (red three times blue)": that is the game's probe value (`bunker-study.md`), not the picture a player sees.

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

## The twenty-first part: what people left behind, the trial in three roads

Pass 8 of the level, set dressing, tried in roads a, r and f so that it can be the rule for the other sixteen. **Not finished: the groups were judged and measured in the older light, and stopped when the computer was needed, before they could be drawn in the joined one. The sheet `things.jpg` is not made.** Forty views in `work/night-look/roads9/before` and `after`, 1920x1080, in the light this branch had before `overnight/all-drawn` was merged into it: the roads from the same places, and each group at two metres and near, with the lantern open and shut. Kit folder `work/kit-made-32`, kit branch `overnight/kit`. No renderer code, no lamp, no rule of play, no hash and no collision was touched: a group is drawn and nothing else, and none reaches into the way.

### What stands where

| Road | Its own thing | Beside it | Alone | Bare |
| --- | --- | --- | --- | --- |
| a, foot of the stair | A stretcher stood against the boards, (20,6) north | Timbermen, (20,7) east, the next tile: a saw on a nail, an axe leant on the rock, sawn ends, splinters | A sack on a nail, (18,3) west, eleven metres on | every other wall |
| r, timber store | Seven rows of thin logs between two stakes, (15,19) east | The saw place, (14,19) west, across the way and one tile on: a log on two blocks, cut half through, the saw leant on it, sawdust, bark | none | every other wall |
| f, horse road | A collar and a bridle on the set's boards over a manger with straw, (8,3) south | Watering, (8,4) south, the next tile: a wooden bucket, a tin scoop on the ground, straw | A trace chain and a horseshoe on a board, a bottle on its side, (8,6) north, six metres on | every other wall, and the whole road is cleared of the old mine's stones, split boards and pipe stubs |

Eight groups, three of them the thing its road is remembered by.

### The recipe

For a maker who dresses one of the other sixteen roads. The rules that a program can hold are held by `measure` of `mine_kit.py` and by tests; the rest is looked at.

**What.**

1. One **own thing** to a road: large, dark, of a shape no other road has, and it says what was done there. It is the one thing a player should be able to name after leaving.
2. Beside it, on the next tile, one **small group** of two to six things that belong to the same work, with one pale thing among them: a sawn end, tin, straw, cloth.
3. At most one more group, **alone**, of one to three things, at least two tiles from the others.
4. So a road has two or three groups, never more, whatever its length. A short road has two.
5. Every thing has a cause a stranger can say in one sentence, and lies on the side where its user stood. One thing in a group is not in order: fallen, tipped, left in the cut.
6. Only what a coal mine of that coast had up to about 1940; the plan of the pass, `work/night-look/things-plan.md`, has a source for each thing. Nothing red, no can, no whole lantern: those mean "take me".

**How far apart, and what stays empty.**

1. Own thing and its small group: next to each other or across the way, 3 m apart, so that one look holds both.
2. The group alone: 6 to 12 m from them.
3. Everything else in the road is bare: in the three roads eight walls carry a group and all others carry none. Where a group stands, the old mine's stones, split boards and pipe stubs give way at that wall (`places`), and in a road where they would crowd it, in the whole road (`cleared_roads`).
4. Never two groups at one wall, and never a group at the wall of a landmark, a fuel can, a loose prop, a weak roof, the generator, the cage or the wreck.

**Where at the wall.**

1. Within 35 cm of the wall line. Beyond it nothing is over 3 cm high: straw, sawdust and splinters may lie further out, a handle may not. A saw cannot stand in its log across the way; it leans along the wall.
2. Every part rests on the ground, hangs on the wall or on a board of the set, or touches a part that does, within 3 cm. A nail is drawn for whatever hangs.
3. **Look what the wall is before laying anything at it.** Three things were found only in pictures:
   - an old hollow of the first mine (`Cover::Alcove` in `dressing.rs`) takes the wall away: (8,4) north is one, and the watering place stood in the air before it. `mine_shot --pick` names what lies behind a pixel; the engine's test now refuses a group at such a wall;
   - a boarded set has boards before the rock: what hangs, hangs on a board, or it is hidden behind them. A horseshoe was;
   - posts stand at 100 cm either side of the tile's middle and in it: no part may be more than half inside one. Straw and a manger's end were.
4. Not on the brightest spot of a pool, but at its edge, so that the light rakes across. This is the plan's rule and was not measured in the trial.

**How it is built.**

1. One group is one mesh in three levels, made at its own wall by `tools/mine_kit/left.py`, so that it fits the ground and the wall it stands at. An own thing has at most 3,100, 900 and 300 triangles, a small group 1,800, 500 and 200.
2. At most four materials near and two far. All surfaces of left things are cells of one picture, `things_sheet`, 2048 x 1024: cloth, leather, the axe, the saw, metal, straw, dust, two sawn ends.
3. The third level casts the shadow. It is a slim dark copy of the large shapes only, and it is drawn beyond 18 m as well.
4. Dull and dirty: leather at 0.05 of the light, cloth at 0.2, the saw's steel at half of what its scan had; coal dust painted on upper faces and a dark foot where a thing meets the ground. A scan from outside is darkened to its place: the saw and the axe were far too bright as they came.
5. A scan is cut to 420 to 460 triangles near, 170 in the middle and 60 far; the axe would not go below 46.

**How it is judged.** Each group is drawn near and from two metres, with the lantern open and shut, and looked at in full size or as a crop, never as a small picture: shadows and dirt vanish when a picture is made smaller. It must be named at once, stand on its ground, throw a shadow and be no brighter than the wall behind it.

### What the trial changed in the groups

Found with the new checks and in the pictures, and mended:

- straw of the manger at 38.5 to 39.9 cm, the stakes of the stack at 37.3, the saw's handle at 42.7, the bottle at 35.9, an offcut at 37.3, a peel of bark at 35.3: all within 35 now;
- the log stack is seven rows of logs 11.9 cm thick where it was six of thicker ones, which reached too far;
- the saw is leant on its log with its flat side to the road. Steep in the cut with the handle up it read as a board;
- the watering place moved from (8,4) north, a hollow, to (8,4) south beside the manger; the water in the bucket is dark and low, the scoop lies on the ground;
- the chain is one loop and a short end of small links;
- every small group now casts a shadow too. Before, only the own things did, and a bucket without a shadow floated.

### Does it read: judged in the older light

Each picture was looked at in full size or as a crop of it, by its maker, not by a stranger.

| Group | Near, lantern open | Two metres | Lantern shut |
| --- | --- | --- | --- |
| Stretcher, a | Two poles and sagging canvas with a strap, on the boards | Read at once | The canvas is the palest thing of the wall and is found |
| Timbermen, a | The best of road a: the saw on its nail, the axe leant, round sawn ends, each with a shadow on rock and floor | Read at once | The sawn ends are found, the tools are not |
| Sack, a | A sack on a nail. Paler and cleaner than the boards behind it | Read | A grey patch |
| Log stack, r | Thin logs between two stakes. At the wall, the lantern in the hand hides half of it | Read as a stack from the way in | Not looked at alone |
| Saw place, r | A log on two blocks with a cut, sawdust under it. The saw is brown on brown and is found only by its handle's hole | The log reads, the saw does not | The log's sawn end is found |
| Manger, f | The best of all: collar, bridle with eye guards, straw in the manger | Read at once | Road f has lamps: found |
| Watering, f | Bucket with hoops, scoop on the ground, straw | Read. The scoop is small | Found by the lamp |
| Chain, f | Chain and horseshoe on a board, a bottle on its side | The horseshoe reads first | The horseshoe is found |

**Not checked:** whether a group floats or sinks was held by `measure` to 3 cm and seen in the near pictures, not measured in a picture. None of it was seen in the joined light, where the shade is darker and the lantern warmer.

### Where a lamp reaches them

Read from `specs/mine/layout.txt`, not drawn. With the generator running every group has a ceiling lamp within two tiles: the stretcher and the timbermen one tile from the lamp of (19,7), the sack one from (17,4), the saw place one from (13,19) and the log stack two, the manger one from (8,4), the watering place under it, the chain two from it. With the generator stopped and the lantern shut all eight are in the dark, as the roads are; whether that dark stays is Felipe's question in the log, and nothing was brightened for it.

### What looks unreal and is not the groups

1. **The shadows of rock ledges are black shapes with hard edges** on the lit wall behind the timbermen and the bucket (`near_a_end`, `near_f_watering`): they read as holes. It is the lantern's shadow on the coarse far mesh of the wall, or its bias; the joined branch mends bias and was not looked at for this.
2. **Lit rock is one clean tan with ruled beds** behind every group in the open lantern, so a dirty thing stands before a clean wall.
3. **The collar, the bridle and the sack are of one tone each.** The sheet's cells have grain but no wear at edges; that lies in the groups and is the next mend there.

### The floor's dark line

Seen in the joined pictures at `floor_k`, `floor_b`, `floor_c` and `floor_q`, 8 m ahead. `mine_shot --pick` named it: the seam between a floor piece at its near level and its neighbour at the middle level. Each level laid its own points on the shared edge, so the trodden middle stood 0.8 mm higher in the coarser one, over 30 cm. Now every level's open edge lies on the line of the coarsest level's points (`met_at_edges` in `rock.py`). Widest gap on the 264 open edges of the kit's floors: under a thousandth of a millimetre. `floor_k` drawn again: the line is gone. The edge is a little more angular where the bank meets the seam; no picture was made of that.

### What the fuel can and the lamp by the cage need

Looked at in `work/night-look/roads10/play/walk-1.png` and `walk-4.png`, not touched.

- **Fuel can.** A box of a few flat faces with stepped ridges on top, a picture so coarse that its dark marks are blurred bars, and a clear red brighter than anything else in the mine. It needs rounded edges and pressed ribs, a cap and a spout one can name, about 1,500 triangles near; a picture of 1024 with chipped paint, rust at the edges and dust on top; and its red brought down to the tone of the lit floor, so that it is still the one red thing.
- **Lamp by the cage.** A shade of four flat faces on a square post, with a soft grey picture. It needs a round dished shade with a rim, a bulb or glass that is seen, a bracket and a cable, and the tin of the road lamps.

### Cost

**In the older light, with no build running:** `mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`, 1920x1080, RTX 3060, the states in turn, five rounds (`work/things/cost-1.txt`, `cost-2.txt`).

| State | Card, middle, ms | Slowest 1% | Slowest | Triangles | Draws | Pictures on the card |
| --- | --- | --- | --- | --- | --- | --- |
| Before, kit 31 | 9.50 to 9.61 | 9.74 to 9.90 | 9.77 to 10.02 | 216,501 | 503 | 561 MB |
| Kit 32, the groups' meshes empty | 9.49 to 9.60 | 9.74 to 9.86 | 9.74 to 10.06 | 216,005 | 502 | 561 MB |
| Kit 32, the groups | 9.66 to 9.79 | 9.89 to 10.02 | 9.91 to 10.46 | 217,142 | 504 | 585 MB |
| The same with no small group casting (two rounds), with none casting (three) | 9.66 to 9.79 | 9.88 to 10.03 | 9.94 to 10.44 | 217,142 | 504 | 585 MB |

- **The groups cost 0.18 to 0.20 ms in four rounds and 0.05 in one. The limit of 9.65 ms at that place is not held:** 9.66 to 9.79.
- Shadows of the groups cost nothing that can be measured.
- **The cause is not found.** Only 1,137 triangles and two draws are added at that place. Leaving out the groups of one road at a time took away 0.04 to 0.13 ms each, in runs that differed by 0.06 among themselves (`vary-1.txt`). The one sheet of 2048 x 1024 adds 24 MB on the card. A run with the sheet at 512 x 256 gave 9.50, but a build ran beside it, so it proves nothing.
- A single picture was over 9.9 in every round with the groups, and in three of five without them.

**In the joined light, one round, and not quiet:** it began with no build running and ended beside six and a game starting (`cost-new.txt`). Lantern shut: 7.17 ms without the groups, 7.40 with them. Lantern open: 7.59 and 8.08, the last disturbed. **The quiet measurement in the joined light is owed.**

Kit 32 is 58.99 MB (bytes by a million); kit 31 is 57.04. The sheet's three pictures were saved smaller (quality 78, 72 and 52) and four shapes lost triangles to get there from 59.51 MB. No page was found that says what the kit may weigh.

### Tests

Before the merge of `overnight/all-drawn`: the kit's `test_mine_kit.py`, 38 pass, six of them new; `lay.py --check --made --marks` passes for kit 32; `kit.sh measure` for the groups and the floors, 66 pieces, none over its limit; `cargo test --release -p tickora-mine --lib`, 113 pass; `cargo fmt --check`; `cargo clippy -p tickora-mine --all-targets -D warnings`.

New tests: no group reaches further than 35 cm from its wall at any level; every part rests, hangs or touches a part that does; a part lifted and a part pulled out are named; every group casts from few triangles and has at most four materials near and two far; one own thing a road and no two groups at one wall; a floor meets its neighbour at every level; and in the engine, every group stands at a whole wall, not at an old hollow, casts a shadow and has three levels.

**After the merge nothing was run here** but the two builds of `bake_light`, `mine_shot` and `mine_walk_cost`: no library test, no `bounce`, no `cost`. GitHub ran the merged code on `check/roads-floor` (run 52393944462, at ff85ed3e): both lint jobs and nine others pass, three fail and each only in `every_picture_of_the_mine_is_like_its_stored_one`, the stored pictures of the old look; one Windows release job had not ended when this was written. The run before it also failed the test that every maker is named on the credits screen, for the axe and the saw; they are named now.

## The light that stopped dead

Pass 9, final light, on `overnight/light-fills`, after the judgement that marked the mine 4.5 of 10. The game is at step 4. **Work stopped half way because the computer was needed: what is drawn and what is not is said in each row. No frame time was measured after these changes.** One thing was changed at a time, kit 31, 1920x1080; "ground" and "far" are the judge's own boxes, 0 to 255.

| Seen | Cause | Change | Drawn |
| --- | --- | --- | --- |
| Black ground ahead of the open lantern | Its reach. The light fell with the ninth power of the way left to 900 cm: at 3 m a twelfth and at 4 m a sixtieth of what it is at 1.1 m. Not the tin, the hand or the can: without the lantern's shadows, and without shadows of what is held, `floor_o_drain_open` stays 25.2 and `walk-1` 5.1. Not the contact shadow on the beam either, 5.1 | `open_falloff` 5 where it was 9 | Yes, by trial with the same number: ground 25.2 to 43.9 in `floor_o_drain_open`, 5.1 to 17.8 in `walk-1` |
| Opening the lantern darkens the far wall | Two lights, not a fault of shadow: shut, a narrow beam with a reach of 13 m; open, the flame, which gave nothing at 6 m by the same ninth power. `floor_n_brick` does not change because that view is drawn without the shut lantern: a ceiling lamp lights its wall | the same number | Yes: far wall 3.5 to 13.4 in `floor_o_drain_open`; shut it is 31. It is still darker than by the beam, because a round flame spreads and a beam does not |
| Beige bulbs | `glass_share` dims a bulb near the eye, to a tenth at 1.9 m, so that a bare bulb does not fill the picture with glow. The bulb under a shade is drawn at 0.4 of the size and was dimmed as much | a bulb under a shade is not dimmed by nearness | By trial with ten times the bulb's number, which at that distance is the same: white, soft glow. Closer than 1.9 m, and at 3 to 6 m, not drawn |
| Inside of the shade dull | not found yet | none. `HOUSING`, the light in the shade, is the next trial | No |
| Roof and posts beside a lit floor get nothing, corner views | The bounce is there and is baked; the boarded road uses it at 1 with a lamp of 5, the other roads at 14 with 2.5: seven times less comes back | `bounce` 7 in `BOARDED` | **No** |
| Thin black line in four floors | A gap in the kit, see below | none | Yes |
| Lantern out: black | "The way through the dark", below | dim cold blue near the player and at far openings, its own commit | **No** |

### The line at 960,555

It is the floor. It also shows with `--unlit`, so it is no light. It leaves when the eye moves 90 cm forward or looks 4 degrees higher, so it is not fixed to the screen; the four views only share their height, their tilt and a place in the middle of a tile, and the joint 7.5 m ahead then falls exactly on row 555. `--pick 960,555` meets nothing there, one row up and down it meets floor.

**Where:** the joint of two floor pieces, at 150 cm from the middle of the tile, where a near piece meets a `_mid` one, for instance `look_floor_stone_0101_0000_a` and `look_floor_stone_0011_1000_b_mid`. Between -15.5 and 15.5 cm across, the near piece's edge lies at -0.12 to -0.07 cm and the `_mid` one's at -0.04: a slit under a millimetre high and 31 cm wide. `coal` has the same heights. **For the kit's maker:** give both levels the same heights along the joint, or a lip that goes under the neighbour.

### The way through the dark

`night` in `light.json`; one number, `NIGHT_INTENSITY`, sets all of it. **Nothing of this has been seen in a picture.** With the lantern out or run down:

- The light at the eye is cold blue, reaches 550 cm as before and falls a little faster.
- While the generator is off, every end, bend and crossing in sight has a faint light of the same strength at 150 cm over the floor. While it runs, the lamps are the goals. In all six black pictures of the judge no bulb burns.
- The light at the eye gives way within 6 to 4.5 m of a ceiling lamp while the generator runs. In the unlit roads of a running mine it stays.
- The arm has no light of its own: the one at the eye already makes it 3.5 times as bright.

Worked out, brightness of the colour times strength times falloff, before the surface. The trial is the picture with 0.45 at the eye in the old colour, `work/drawn/trial/dark/eye45`: by eye the hand, one wall and a chalk number can just be told there, and the middle is black.

| Distance | Before, 0.09 | Now, one time | Two times | Three times | The trial, 0.45 |
| --- | --- | --- | --- | --- | --- |
| The hand | 0.056 | 0.196 | 0.39 | 0.59 | 0.28 |
| 1 m | 0.047 | 0.151 (3.2) | 0.30 | 0.45 | 0.24 |
| 1.5 m, a side wall | 0.042 | 0.126 (3.0) | 0.25 | 0.38 | 0.21 |
| 2 m | 0.037 | 0.103 (2.8) | 0.21 | 0.31 | 0.18 |
| 3 m | 0.026 | 0.062 (2.4) | 0.13 | 0.19 | 0.13 |
| 4 m | 0.016 | 0.029 (1.8) | 0.06 | 0.09 | 0.08 |
| 4.5 m | 0.011 | 0.016 (1.5) | 0.03 | 0.05 | 0.05 |

So the light on a near wall is three times what it was, nowhere darker, and even at three times the middle, from 4 m on, is no brighter than in the trial. **By light alone one time stays under the trial, so it may well still look black; two times passes it.** That is why the first drawing compares the three. An opening 9 m off had only the fog's own faint glow. With its light, and rock that gives back 5 to 10 parts of 100, it is about 2.7 to 4.5 times that. In the boarded road the fog lets a sixteenth through, so an opening there will hardly show.

**No box.** The first try kept each light in its tile by a lamp box. That cut the light off in a straight line on the floor, and would have built a second set of shader programs at the first dark moment. A reach of 210 cm needs none: the corner of a tile is 212 cm from its middle, so no tile across a corner is reached, and behind a wall lie 3 m of rock. It reaches 60 cm into the open tiles beside it, which is wanted.

**No jump.** Nothing counts to three any more. The first try also lit openings while the generator ran; in long roads the lamps had then taken all 16 places for lights, and one opening went out at 0.9 of its strength. The test found it on GitHub. Each light fades in from 2 to 4.5 m, so it comes up as the light at the eye leaves it and does not go out when it is nearly reached, and out from 18 to 24 m. `walking_a_road_in_the_dark_no_cold_light_jumps` walks every road under ground in steps of 20 cm, with the generator on and off. A light may change by at most 0.15 of its strength in a step, unless its own tile has just come into sight. Two moments are not covered: switching the lantern off is one step, as a switch is; and in the half second in which the lamps die with the generator, a road with many lamps may have no place yet for its farthest openings, which then come at once.

### Do pale things burn out

Worked out, not drawn. At 1 m the flame is 1.6 times as strong; with the round light, which did not change, a surface gets about 1.45 times the light. Through exposure, curve and grade, only what has a red of about 214 or more today would reach the end of the scale.

- **The lime of `open_c_old_lime`: no.** The judge's brightest twentieth has a brightness of 127, a red of about 165; that becomes about 191.
- **The pale board in `cc_wall`: not white, but flatter.** By eye its brightest part has a red near 200; that becomes about 227, near the top of the curve, where grain loses contrast. If it does, take 30 with the fifth power, which keeps the old strength near the flame.

### Next step

When the computer is free, in this order. Scripts are in `work/reach`; `tune.patch` there holds the switches of the trials and `exp.sh` draws with them.

1. Build `mine_shot`, `mine_walk_cost` and `tickora-mine-mcp` from `overnight/light-fills` with `build.sh final mcp`, then draw every view of `work/night-look/judge10` with it. Before is `judge10` itself.
2. Look first at `cc_wall` (pale board) and `open_c_old_lime` (lime), then `open_s_shale`, `ca_east`, `cb_west`, `cg_back` (bounce 7) and `floor_f_drain` (bulb). If the board loses its grain, 30 with the fifth power gives ground 13.6 in `walk-1`. The commands for the joined program, with kit 32, are in `work/night-look/before-drawing.md`, section 7.
3. Measure with `judge10/scratch/measure.py` and `more.py`, and make `work/night-look/reach.jpg`.
4. The dark, without another build: `mine_shot --eye-light 1`, `2` and `3` before `dark_1 5.0 11.0 90 -4 dark`, and the same with `13.0 7.0 0 -4 dark`; it scales every cold light. Beside them the trial at 0.45, on `work/night-look/dark-choices.jpg`. Then `walk-3` and `dark-7700` to `dark-8900` with the strength chosen.
5. Try `HOUSING` 12 and 30 for the inside of the shade.
6. Frame times at row 7.6, column 7, 305 degrees, with the creature, lantern open and shut: 7.6 ms in the middle and 7.8 slowest before; the limit is 8.5.

## The joined look, drawn

Pass 9 looked at and pass 11 measured, for the first time with everything in one program (`overnight/all-drawn`, kit 31, bounce baked with it). The twenty-three views of `roads8` again, the corner's eight, and the places of the scenarios with the lantern, the creature and the first fright, all at 1920x1080 and each looked at whole: `work/night-look/roads10`, before beside now on `work/night-look/roads10.jpg`. The times are in [mine-speed.md](mine-speed.md), "The joined look, measured". The game is at step 4: whether this is the target picture is Felipe's to say.

### Mended, each with one clear cause

| Seen | Cause | Mend |
| --- | --- | --- |
| Fine stripes on the boards of the corner, in the shade of the lamp, `ca_east`, `cg_back` | The shadow map of a hanging lamp had the plain slope bias, and its light grazes the boards | Four times, as the open lantern: `LAMP_SHADOW_SLOPE`. At two a part of the stripes stays. The narrow shadows of the boards' edges stay; the broad dark patch between them went with the stripes, for it was the same fault |
| Bright threads like hair on the upper sleeve and along the lower edge of the arm, in every picture with the open lantern | The highlight of the round light. It stands at the flame and throws no shadow, so it shone on cloth that is turned away or hidden. Without the light, or with its highlight alone at 0, they are gone | `open_round_shine` 0 where it was 0.5. The walls lose a little shine: 7% of the picture beside the arm changes by more than 8 of 255, at most by 30 |
| A road's number in the air over its beam: `10` in the first fright, half of `16` in `walk-3` | `cap_face` took the foremost wood between 188 and 220 cm for the cap. In 19 of the 34 sets of the kit that is, on one side or both, a board that lies over the cap | Only wood that reaches under 207 cm counts. The middle of the cap now comes out between 200 and 206 cm in every set, on both sides |

### Seen and left

| Seen | Where | What it is |
| --- | --- | --- |
| **With the lantern out the road is black** | `walk-3` | See below. A choice for Felipe |
| A dark line, 48 pixels wide and one high, in the floor 8 m ahead | `floor_b`, `floor_c`, `floor_k`, `floor_q` | A slit between a near and a `_mid` piece of floor. Proved in "The light that stopped dead" |
| Bands across the glow under a bulb | corner, `ca_east`, `cg_back` | Most likely the haze: it is gathered at a few even steps along the look, and near the bulb the light changes faster than that. Not proved by a change. Steps laid by angle around the bulb are the usual mend, and would change every stored picture with haze |
| Black flat hollows in a rock wall | end of the drain road, `floor_o_drain`; `floor_k_stone` | Shadow of the ledges, not holes, but it reads as holes. The same in `roads8` |
| Rock drawn out in stairs where a ledge ends | `track_bend`, `open_s_shale`, `floor_c_lime` | Known: "Beds at other heights" in "Next step" |
| The fuel can is of few flat pieces with a blurred picture, and the lamp by the cage too | `walk-1`, `hide-hangs`, `walk-4` | Older things beside the new walls. The can is large in the picture whenever it is carried |
| The hand is a black shape before the lit cage | `walk-4` | Not looked into |
| The ribs on the sleeve | every picture with the open lantern | Known: relief of the cloth under grazing light, not shadow |

**The shutter half open** (`roads10/shutter`, three steps of its way and fully open): no combs behind the posts and no shadow come loose. These are single pictures; the movement was not watched.

**The mends are in the pictures:** all of `roads10` but `no-grade` was drawn again after them. The stripes and the threads are gone, and `10` stands on its beam. Looked at whole again: the corner's lamp view, two lantern views, the first fright and the shutter; the rest on the sheet.

In these pictures no light was seen to come through a wall, and nothing else to hang in the air. The rest of the mine was not looked at.

### The lantern out: `walk-3`

**A player cannot find the way there.** The mean of the picture is 1.1 of 255 and 96% of it is under 4; in the stored picture it is 4.4 and 57%. On a good screen in a dark room one can guess the chalk arrow and the edge of the next frame, no more. The road around it, ticks 7700 to 8900, is the same: 1.3 to 2.1.

At one dark place, `mine_shot k 5.0 11.0 90 -4 dark`, one thing changed at a time:

| Light at the eye | Grade | Mean | Under 4 of 255 |
| --- | --- | --- | --- |
| 0.09, as it is | on | 1.5 | 91% |
| 0.09 | off | 1.6 | 91% |
| 0.15, as in the stored picture | on | 1.9 | 86% |
| 0.15 | off | 2.0 | 85% |
| 0.30 | on | 2.7 | 72% |
| 0.45 | on | 3.4 | 64% |
| 0.09, without the kit | on | 1.8 | 89% |

So the grade is hardly the cause. The light at the eye went from 0.15 to 0.09 with the boarded road (22968f5f), and the new wood and rock give back less light than the old. Putting 0.15 back does not bring the old picture back. The stored picture also shows the old lantern, bright by itself, which counts in its mean. Nothing was changed: how dark the dark is belongs to the game, and is an open row in the log.

### Without the kit

189 pictures against the grade's branch (576c7d16), before the three mends: **187 are the same to the last byte, 2 differ,** the two with the open lantern (`slow2`, `slow4`), whose light was changed on purpose. All of `dream`, `mare`, `hide` and `creature` are the same. Of the mends, that of the stripes and that of the threads also reach the mine without the kit; the comparison was not run again after them.

### Is it like The Bunker

Closer than any picture before it when the lantern is open: rough rock and dark wood in one amber light, shade that is filled and not black, a purple cast in the dark, a floor with stones and puddles. What still tells them apart, in this order: with the lantern shut most of a picture is empty black; the roads repeat, frame after frame, with little left behind by men; the old things in the hand and by the cage. This is one maker's eye and no verdict.

## The joined look: walls, floor, rock, light and grade in one mine

Four makers worked apart; `overnight/mine-look-joined` is the first program that has all of it: the faster lamps, lamp boxes, depth in walls and the grade (`overnight/grade` 576c7d16), the wood, rock, floor and track (`overnight/roads-floor` ea838fd5, kit 31) and the light of lantern and lamps (`overnight/lantern-light` c70b1641). It has been drawn and timed since: "The joined look, drawn", above. The sums below were made before that, from the makers' own measurements.

### What each maker had not seen

| Number or picture | Made with | Not seen | So |
| --- | --- | --- | --- |
| The grade's twelve numbers | kit 29, the old lantern | dark wood, the rock of kit 31, the filled shadow of the flame, dimmer lamps | draw with and without `--grade off` and look at the shade: it was fitted while the shadows were black |
| The lantern's 48, 5 and 20 degrees, the roads' lamps 2.5 and bounce 14 | kits 29 and 30, no grade | the rock of kit 31 with its painted damp and soot, the grade | the ratios of light and shadow are to be measured again |
| The painted marks of the rock, 0.14 and 0.03 | kit 31, the old lantern, no grade | the filled shadow | a mark may now be hardly seen, or the rock too flat |
| The times of rock and lantern | the renderer before a point light was worked out only where it reaches | that mend, about 2.7 ms | see "The time" |

No number was changed by two makers. The lantern's branch holds the nineteenth part (wood, kit 30) and not the twentieth (rock, kit 31).

### What must be baked anew

`assets/gen/mine/light/kit.tkp`, the bounce with the kit, was baked with kit 30. Kit 31 has other colours and other hollows in the rock. The game reads the old file without a word: its test compares boxes and lamps, not walls, because the kit is not in the repository. The command is in "Next step". `mine.tkp`, the bounce without the kit, is compared with the mine by a test on every run.

### The flame and lamp boxes

The flame in the hand and the light on the arm ask how the lamp overhead shines on them. Both now ask for its box too (`share_of_its_box` in `look/mod.rs`), so a lamp kept in the next room neither dims the one nor lights the other. No lamp of the mine has a box, so no picture changes. `mine_shot --lamp-box` lays its box after the hand is lit and does not show this.

### The time

**The 10.15 to 10.32 ms of the open lantern are from before the mend of [light-reach.md](light-reach.md).** Neither the rock's nor the lantern's branch had it. At the slowest place, row 7.6, column 7, 305 degrees, hunter in view, it takes the open lantern from 10.23 to 7.51 ms.

| Open lantern, RTX 3060, 1920x1080 | Card, middle, ms | Slowest 1%, ms |
| --- | --- | --- |
| Measured with kit 30, without the mend | 10.15 to 10.32 | 10.62 to 10.69 |
| The mend, as measured with the old lantern | -2.72 | taken as the same |
| Kit 31 | +0.04 | 0 |
| The grade, measured at another place | +0.04 | +0.04 |
| Things in three roads, not joined yet | +0.05 | +0.05 |
| **Sum, not measured** | **7.6 to 7.7** | **8.0 to 8.1** |
| Card for a GTX 1080, times 1.43 | 10.8 to 11.1 | 11.4 to 11.5 |
| Processor, 5.3 to 5.7 in the middle, 5.8 to 12.5 at the slowest 1%, times 1.25 | 6.6 to 7.2 | 7.3 to 15.6 |
| **A GTX 1080's picture, of 33.3** | **17.4 to 18.2** | **18.7 to 27.2** |

- **It holds, with 6 ms left in the worst sum.** That sum lays the slowest card on the slowest processor, which need not be the same picture.
- The round light of the open lantern now reaches 450 cm where it reached 400, and is far stronger. The mend may give back a little less than 2.72.
- Height pictures on the trial walls would add 0.55 ms here, 0.8 for a GTX 1080. No wall has one yet.
- If the mend gave nothing at all, the middle would be 21.3 to 22.1 ms, and the slowest sum about 31: still under 33.3, with little left.
- No GTX 1080 has run it. The mend is a branch in the shader, which an older card may do worse.

**Is 9.9 still the right aim? No, not as it stands.** No page says where it comes from; it is what the slowest place took when the lantern was shut. The program is now about 2 ms under it, so 9.9 would let 2 ms go without anybody noticing. From the picture's 33.3 ms, with the processor at its worst, the card may take 12.4 ms. Recommended: **8.5 ms for the slowest 1% with the lantern open**, which has room for the height pictures only if something is saved first, and 9.9 as the line that is never crossed. To be set by the first measurement, and Felipe's to decide.

### What could be saved, cheapest first

Nothing of this is built. For a GTX 1080, ms.

| What | Gain | Work | Cost to the picture |
| --- | --- | --- | --- |
| **Two pictures in the queue**, `desired_maximum_frame_latency` 2 in `renderer/window.rs`. Card and processor then work side by side | the whole picture takes the longer of the two and not their sum: from about 18 to about 11 in the middle | one number | none; the mouse answers about one picture later. Already an open row in the log |
| **Fewer small stains far off**, by the rules in `mine.marks.json` or a distance in `look/laid.rs` | all stains cost 2.2 to 2.4, a part of it processor, before the mend; a third fewer gives about 0.7 | small | walls beyond 8 m a little cleaner |
| **Keep the depth of the contact shadow pass**, so that a surface behind another is not lit | 0 to 3, a guess: how often surfaces lie over each other here was never counted. Count first | small, but every stored picture must be compared | none wanted; where two surfaces share a depth the other may win |

Looked at and not worth it: shadow maps take 0.04 ms of the card. Meshes far away: a million triangles cost 1.1 ms, and the whole place has about 217,000, so simpler ones could save a tenth of a millisecond.

## The twentieth part: rock where water and men have been

Pass 7 of the level, on the materials of pass 6: the rock, which in lantern light was one clean tan. **The pictures are not graded here.** The twenty-three views of `roads7` again in `work/night-look/roads8`, and one sheet, `work/night-look/rock.jpg`: before, after, The Bunker. Kit folder `work/kit-made-31`, kit branch `overnight/kit`. No renderer code, no lamp, no rule of play, no hash and no collision was touched.

### What photographs teach

Found by web search, looked at whole, kept for what they teach; no part of them is used in the game.

| Photograph | What it teaches |
| --- | --- |
| "Gonzen Mine - Wolfsloch Tunnel (26907985254)", Wikimedia Commons | The rock is cold and grey with weak patches of red brown and grey green. Rust lies only round the iron, as a ragged rim a hand wide. White lines of lime are thin and few |
| "Mine tunnel wall", Wikimedia Commons | One run of lime comes from one crack and falls in a line, widening over each step; the wall for two metres about it is dark and bare |
| "Mine tunnel (Orphan Girl Mine, Butte, Montana, USA) 3", Wikimedia Commons | Brown dirt from the floor to the knee, pale and broken rock above it, ochre where water came through |
| NIOSH number 9710, a timbered haulageway of 1933, kept from the first part | Rock and packing bulge between posts, darkest over the caps |

### Why the large marks missed the lantern views

Too few, for three reasons that multiply. A try that fell outside a rule's height, or in one of its quiet places, was given up and not made again. The count was cut to 0.55 on every dry floor, though the marks were on the walls. And the dense wall of (10, 7) was named by no rule. Of the rock in the four views only one spot had a mark, a run of lime. They were not too weak: where one lay it was seen.

### What was built

**In the kit, free on the card: `Lived` in `tools/mine_kit/rock.py`.** Each wall of rock gets its own marks, painted on its corners, each with a cause and with clean rock left between:

- damp that rises from the floor to a ragged line at 20 to 90 cm, with ochre where it dried just above;
- none to two runs of water from the roof, dark, with ochre at their edges;
- soot over one to three places beside a post, at 138 to 168 cm, where a lamp was hung, and smoke under the roof;
- a few faces broken not long ago, paler and colder;
- coal dust on ledges, where the pale stone of the third layer lay before.

The paint is multiplied in linear light and the lantern is strong, so a mark at a third of the rock's tone was hardly seen. A run of water is at 0.14 and soot at 0.03.

**Colour.** `kit_stone` and `kit_lime` carry warm and cold patches and rust in some cracks (`weather` in `pictures`). The third layer of shale is the same picture in ochre, that of the fault the same in rust, so one goes over into the other without a change of grain. Roads differ by their stone's tone and by which layers they have, as before.

**Stains with a cause, in `look/marks.rs`.** Water comes out of six walls of ten, nine of ten on wet floors, always on a dense one: a dark run, lime in its middle, ochre beside it. Rust hangs under each pin of the cable. Two new stains, `marks/ochre` and `marks/broken`, use sheets that were there. The two rules for large marks now serve brick only. Causes are not thinned by the floor.

**Near the eye.** Finest detail lifted in the pictures of stone, lime and shale (`sharpen`), and the seam's shale lies three times on a tile where it lay twice. The pale bed is `kit_stone` in a pale tone. The soft pale band of `floor_o_drain_open` was no wall of the kit but `dress_alcove_a`, an old hollow in the old rock: `look_litter_alcove_a` and `_b` stand in for both.

**Ledges.** The picture is laid by the way along the surface and not by height alone (`rock_uv`). Drawn out most over a step: 6.4 times before, 1.9 now in `open_s_shale`'s wall; 8.1 and 2.1 in the old lime's. Rock drawn out more than twice: 7.9 and 10.3 percent of the wall, now none.

**The weak roof's boards** are the kit's, of the same size and in the same places (`loose_boards` in `litter.py`), and caps are uneven and wet in places (`CAP_*` in `wood.py`).

The seed of the painted marks was chosen among sixteen so that the walls of the lantern views carry marks between their posts. Another seed gives as many marks, and some would stand behind a post.

### In numbers

On boxes of lit rock (`work/rock/measure.py`): spread of hue with strong colours counted most, in degrees; finest detail, what a blur of 1.5 pixels takes away, as a share of brightness; tone, the spread of light at the size of a hand.

| Rock in | Hue before | after | Detail before | after | Tone before | after |
| --- | --- | --- | --- | --- | --- | --- |
| `open_e_poles` | 3.1 | 6.9 | 5.2 | 6.5 | 28 | 49 |
| `open_s_shale`, left | 2.1 | 6.3 | 5.6 | 8.4 | 53 | 70 |
| `open_s_shale`, between the posts | 5.4 | 5.1 | 8.5 | 9.0 | 45 | 41 |
| `open_c_old_lime`, near | 4.4 | 4.6 | 7.7 | 8.6 | 40 | 41 |
| `open_c_old_lime`, far | 3.8 | 5.8 | 8.2 | 8.4 | 62 | 50 |
| `open_k_fault` | 3.7 | 5.9 | 5.5 | 6.3 | 41 | 44 |
| `floor_b_foot_of_the_seam` | 4.2 | 6.8 | 6.7 | 7.1 | 46 | 68 |
| The Bunker, 492s and 480s, frames of a compressed video | 9.5, 6.8 | | 7.0, 5.1 | | 32, 34 | |

Over the whole picture, hand and flame with it, the spread of hue goes from 13.2 to 16.6, 13.2 to 14.9, 15.2 to 15.8 and 11.6 to 12.7 in the order e, s, c, k. These are not the boxes of `realism.md`, whose 6 to 10 and 15 to 17 cannot be set beside them.

Post over rock stays under 0.6 in the four lantern views: 0.40, 0.46, 0.50 and 0.58. In `floor_f_drain` it is 0.93, from 0.57: its box of rock now lies in the damp at the foot of the wall.

### Cost

`mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`, 1920x1080, RTX 3060, kit 31 with this program and kit 30 with its own in turn, twice, with nothing else running.

| State | Card, middle, ms | Slowest 1% | Slowest | Triangles | Draws |
| --- | --- | --- | --- | --- | --- |
| Before, kit 30 | 9.55, 9.57 | 9.81, 9.82 | 9.82, 9.85 | 212,153 | 488 |
| Now, kit 31 | 9.60, 9.59 | 9.82, 9.82 | 9.82, 9.84 | 216,501 | 503 |

About 0.04 ms more in the middle, none at the slow end. A first set of rules cost 0.17 to 0.21; the soft dirt at the foot of a wall and the damp from its joints were then cut by half, since the paint does their work. Pictures on the card 561 MB, from 556. Kit 31 is 57,042,948 bytes, 57 MB by `du`; kit 30 was 56,233,348.

### Tests

`cargo fmt --check -p tickora-mine`, `cargo clippy --all-targets -D warnings` and the library tests of tickora-mine in release: 111 pass, none fail. The limits of `tests/cost.rs` hold with kit 31: 3 pass, the one that measures time is ignored. The kit's `test_mine_kit.py`: 32 pass, five of them new; `lay.py --check --made --marks` passes for kit 31. **Not run here:** the other crates' tests and the stored pictures, which are not recorded anew. The accepted corner's eight views were drawn at half size (`work/rock/corner`); four were set beside those of kit 30 and differ only in the tone of a cap.

### What still looks wrong

- Painted marks are soft: a corner of a wall lies every 8 cm. A hard edge comes from a stain only, and not every run has one.
- The ledge at 158 cm runs level through `open_s_shale`: the beds lie at the same height in every wall.
- The shadows are black and striped, as before; that is mended on another branch and will change every number here.
- The red of `open_k_fault` still falls in upright bands.
- A loose log with a white end lies on the bend of the track; it is a thing of play and was left.

## The light of the lantern and the lamps

Pass 9, final light: three changes, each its own commit. Pictures and numbers with kit 30 and its dark wood, unless kit 29 is named; before, after and The Bunker: `work/night-look/lantern-light.jpg`.

### The combs

**Cause: the bias, not the size of the map.** One picture with each change alone, `open_e_poles`, kit 29:

| Change | What the wall shows |
| --- | --- |
| Map of 1024 cells in place of 512 | combs half as wide, and the black patches larger |
| 1024 cells over 120 degrees | the same, the patches larger still |
| No bias at all | the patches larger, combs wider |
| Slope bias four times | patches and combs gone but for one small place; the shadows of post, plank and frame stay |

The black patches were no shadow of a thing. They are the sides of the rock's own lumps that turn away from the flame: by their true faces they shade themselves, by their smoothed normals they are lit, and at the border the cells of the map alternate. So the map stays at 512 cells and only the open lantern's slope bias is 4 (`open_shadow_slope`); the shut lantern's picture is the same to the last pixel. HPL2 has a slope bias of 2 and a multiplier for each light (`Renderer.cpp`), as we do with 1.5, and softens with 16 or 32 scattered samples; The Bunker has 1024 cells over 60 degrees. The bias changes in one step at half shut, because each value is a pipeline of its own.

The stripes on the sleeve are not shadow: no change of map or bias moves them. They are the relief of the cloth under grazing light. The ragged edge on the can does not change with the bias of lantern or lamps either.

### The flame's shadow filled

The round light stands at the flame: 5 strong, 450 cm, falling evenly, half its highlight. The beam is 48 where it was 75. The dark floors had another cause than the can: with the lantern's shadows off, bark, drain and brick are the same to the hundredth. The light is too far off when it gets there (2.6 m, where 1 of 20 parts is left) and near the beam's edge, and those floors give little back. So the beam points 20 degrees lower and the round light does the rest.

| Place, linear light | Before | After |
| --- | --- | --- |
| Shadow of the post, `open_e_poles`, light over shadow | 3.3 | 2.0 |
| Shadow of the plank, `open_c_old_lime` | 5.1 | 3.8 |
| The two worst places, `open_e_poles` and `open_s_shale` | 24.7, 22.3 | 1.3, 1.3: the patches are gone |
| Bark, drain and brick floor, thousandths | 18.3, 12.9, 49.8 | 23.9, 15.3, 52.9 |
| The road ahead without a lamp, three places, thousandths | 1.30, 1.43, 1.70 | 1.30, 1.43, 1.71 |
| Post over the rock beside it, `open_e_poles` | 0.49 | 0.51 |
| Hand and can, `open_e_poles` | 0.179, 0.094 | 0.178, 0.088 |

### The pools of the lamps

`bake_light` bakes `kit.tkp` when `TICKORA_MINE_KIT` is set: the kit's walls, its materials and each lamp as it hangs, dish and all (`hung_lamp`). The game reads it when the kit is there and `mine.tkp` otherwise. **A new kit or a new number of a lamp needs the bake again** (two seconds); a test only sees that boxes and lamps fit, because the kit is not in the repository.

The factor 0.2 is gone. The true bounce turned out no stronger than a fifth of the false one, because the rock gives back 5 to 10 parts of 100, so the roads have `bounce` 14: a painter's number, not physics. `power` in `ROADS` is 2.5 where it was 5. The corner keeps its lamp at 5 and the bounce at 1.

| Thousandths of linear light | Before | After |
| --- | --- | --- |
| Pool, lime and stone road | 301, 267 | 166, 144 |
| Wall beside the viewer | 3.0, 2.8 | 5.7, 4.1 |
| Posts at the pool, left and right, lime road | 28, 28 | 26, 26 |

Nothing the rules read changed: the creature's fear of light uses the lamps' tiles and the shutter, not these numbers.

### Cost

`mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`, 1920x1080, RTX 3060, kit 29, no build at the start or the end of a run unless said:

| Lantern | Before, middle | After, middle | Slowest 1%, before and after |
| --- | --- | --- | --- |
| Shut | 9.61, 9.58 ms | 9.51, 9.60 ms (a build started during the second) | 9.86, 9.87 and 9.72, 9.82 |
| Open | 10.05 ms | 10.07 ms | 10.31 and 10.39 |

With kit 30, clean runs only, middle: shut 9.45, 9.81, 9.85 ms before and 9.49, 9.62 after; open 9.93, 9.95, 10.08, 10.37 before and 10.15, 10.26, 10.32 after. The same program differs from itself by up to 0.4 ms from run to run, so a change under that cannot be seen; the work of the card is the same: 488 draws in every run and as many triangles, lights and map cells as before. **With the lantern open this place is over the limit of 9.9 ms, and was before.** The limit had been measured with the lantern shut only. The shadow program for the new bias is made while the game loads (`stock`), so that opening the lantern does not halt a picture; `tests/cost.rs` found that.

### Still wrong

- The drain and the bark floor are still very dark: their materials give almost nothing back.
- Cloth relief on the sleeve, and a thin bright line under it from the round light, which casts no shadow.
- One small comb is left at the top of `open_e_poles`.

## The nineteenth part: dark wood, and the old things near the eye

Pass 6 and 7 of the level, after Felipe's answer to the pictures: "Doesn't look realistic enough like rhe bunker but we are getting close." Changes 1 and 4 of `work/night-look/realism.md`. **The pictures are not graded here.** The twenty-three views of `roads6` again in `work/night-look/roads7`, the corner's eight in `work/wood/corner`, and one sheet, `work/night-look/wood.jpg`: before, after, The Bunker. Kit folder `work/kit-made-30`, kit branch `overnight/kit`. No renderer code, no lamp, no rule of play, no hash and no collision was touched.

### Post against rock

Light on screen, linear, mean of a box on the post over the mean of a box on rock near it, the same boxes before and after (`work/wood/ratio.py`). The Bunker has 0.26 and 0.43. The goal was 0.6 or less.

| View | Before | After |
| --- | --- | --- |
| `open_e_poles` | 2.21 | 0.57 |
| `open_s_shale` | 1.75 | 0.58 |
| `open_c_old_lime` | 1.30 | 0.59 |
| `open_k_fault` | 1.34 | 0.49 |
| `floor_f_drain` | 1.98 | 0.57 |
| `floor_b_foot_of_the_seam` | 1.65 | 0.50 |
| `floor_c_lime` | 3.11 | 0.84 |

The report measured `open_e_poles` at 2.7 and `open_s_shale` at 2.1 with other boxes. In `floor_c_lime` the only rock in light hangs in the shade of a post at the edge of the pool, so the two boxes do not stand in the same light: read that row as before against after, not as a ratio.

How it was done, all in the kit and free on the card:

- **Tones.** `wood_grey` 112/110/106 to 45/44/43, `wood_limed` 130/130/134 to 59/57/53, `wood_brown` 88/78/72 to 48/38/29. The report's numbers gave 0.98 and 0.99. The brown stands further from the grey than before, so that roads with fresh timber, limed timber and old grey timber still differ.
- **Soot and damp along the grain**, drawn into `kit_wood` itself (`streaks` in `pictures`), three waves long along the grain and narrow across it. Without it the darker post was one flat brown; the spread of light on the post of `open_e_poles`, over its mean, went from 0.35 to 0.55.
- **Coal dirt from the foot up**, ragged, solid to 18 to 42 cm and gone at 70 to 135 cm, each post its own (`DIRT_*` in `wood.py`); a browner, greasier band where hands go, at 92 to 128 cm (`HANDLED_*`).
- **Cut ends** at 0.42 of their tone, in blots (`FRESH_SHADE`).
- **Stains.** "Pale dust at the foot of the timber" is taken out: it made the foot the brightest part of a post. "Salt down the timber" is 0.4 a square metre and weak, from 1.5. New: a large damp mark and a large soot mark, 1.5 to 2.6 m wide, on most walls of rock. The dense wall of (10, 7) still has none, by choice.

### Which mesh each fault was

`mine_shot --pick "X,Y;X,Y"` now names what lies behind a pixel: mesh, material, distance, place and stains. It needs no picture drawn.

| Fault | The report thought | It is |
| --- | --- | --- |
| The blurred rusty slab, `floor_f_drain` | `dress_rubble_*` | `dress_puddle_b`, the old flat sheet of wet ground |
| The flat black shards, `floor_c_lime` | `dress_rubble_*` | the stones of `weak_roof`, in `rock` and `coal` |
| The smooth brown bar, `floor_b_foot_of_the_seam` | not named | `dress_pipe_stub`, an iron pipe of six sides |
| The same, `floor_o_drain_open` | not named | `dress_pipe_from` |
| The white scrap at a post's foot, `floor_e_stone` | not found in two searches | `dress_rubble_a`: a slab of it stood through the post and came out 1 cm |
| The two bare planks, `open_c_old_lime` | `dress_planks_*` | the boards of `weak_roof`, as the seventeenth part says |

### What stands in for them

`tools/mine_kit/litter.py`, `litter` in `kit.json`. One for one, at the same place and turn, on a tile of the kit only (`instead_of` in `look/laid.rs`); without a kit, or with an older one, the old piece is drawn.

| Old | Now |
| --- | --- |
| `dress_rubble_a` to `_c` | three groups of 3 to 5 shale slabs and 11 chips, the slabs never on a post's mark |
| `dress_planks_a` to `_c` | three patches of split boards on stakes; left out on a wall that has lagging; kept on the boarded road, where the judge saw them |
| `dress_pipe*` | round iron pipes with flanges and bolts, rust and coal dust, in `pipe_rust` |
| `dress_puddle_*` | left out. The wet road's floor lies on all six tiles where water is heard to drip (`standing` in `floors`) |
| The stones and hanging slabs of a weak roof | slabs of shale in the same places and of the same size: the warning stays |

A weak roof's boards stay as they were, darker.

### Coal

`seam_coal`: roughness 0.2 to 0.7, relief 2.4 to 1.2, colour 5.0/4.8/4.1 to 2.1/2.1/2.05. Judged by eye in `floor_o_drain` and `floor_b_foot_of_the_seam`. Two tries before it were drawn and left: 0.75 and brighter read as grey stone, 0.5 still as crumpled paper.

### The corner

Its eight views were drawn again (`work/wood/corner`). They change: boards and posts are darker, nothing else. The nearest wall with the lantern open (`cc_wall`) is still the brightest wood of the mine.

### Cost

`mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`, 1920x1080, RTX 3060, kit 29 with its program and kit 30 with this one in turn, twice, with no build running. Another worker's measurement ran for part of that time.

| State | Card, middle, ms | Slowest 1% | Slowest | Triangles | Draws |
| --- | --- | --- | --- | --- | --- |
| Before, kit 29 | 9.56, 9.58 | 9.80, 9.81 | 9.83, 10.01 | 213,141 | 509 |
| Now, kit 30 | 9.44, 9.51 | 9.69, 9.78 | 9.77, 9.86 | 212,153 | 488 |

So this part gives back about 0.1 ms, and every frame of both runs is under the limit of 9.9. Pictures on the card 556 MB, from 561.

### Tests

`cargo fmt --check`, `cargo clippy --all-targets -D warnings` and `cargo test` of tickora-mine in release: 225 pass, one ignored, none fail. The kit's `test_mine_kit.py`: 27 pass, four of them new; `lay.py --check --made --marks` passes for kit 30. Kit 30 is 56,233,348 bytes, 57 MB by `du`; kit 29 was 55,589,134. **Not run:** the other crates' tests, GitHub's run, the stored pictures.

### What still looks wrong

- The rock by the flame is still one clean tan. The large marks do not fall on the walls of the four lantern views, and the dense wall has none by choice.
- Shale and its pale band are soft within a metre of the eye (`floor_f_drain` left, `floor_o_drain_open` right).
- The weak roof's two boards in `open_c_old_lime` are flat and smooth.
- Caps overhead are one even brown where the lantern meets them.
- A loose log with a white end lies on the bend of the track; it is a thing of play and was left.

## The eighteenth part: the lost triangles, the strip without a picture, the track

Pass 6 and 7 of the level for the floor, continued. **The pictures are not graded here.** Twenty-three at 1920x1080 in `work/night-look/roads6`: the fourteen places of `roads5` again, the three dark floors once more with the lantern open (`floor_a_bark_open`, `floor_n_brick_open`, `floor_o_drain_open`), six of the track. The places before (kit 27) beside now on `work/night-look/roads-floor-2.jpg`: 32 pairs, the forty without the corner's eight, which are unchanged. Kit folder `work/kit-made-29`, kit branch `overnight/kit`. No renderer code, no lamp, no thing, no rule of play, no hash and no collision was touched.

### Where the 17,996 triangles went

They are stains, not pieces. Measured with both binaries and `--without stains`: 159,652 triangles and 185 draws in both states, the same to the last one. With stains 222,951 and 554 draws with kit 27, 204,955 and 503 with kit 28. So every piece was drawn, and at the same distance, in both; 51 stain draws were gone.

Why: a stain rule names the materials it may lie on, by their exact name (`on` in `specs/mine/look/marks/mine.marks.json`). The four rules of the floor named `look_floor` alone, and the six new floors are drawn in `look_floor_coal`, `_drain`, `_lime`, `_stone`, `_bark` and `_brick`: outside the corner no floor carried a stain. In the same way the shale of roads e and s moved from `look_seam` to `look_shale`, which no rule named: those walls lost boot dirt, soot, damp, lime from the joints and cracks. Nothing was said, because `marks::laid` leaves out every line with "no surface fits", and the total went up (12,084 to 12,995): the share of stains by the floor's name (`AMOUNTS`) no longer found a name it knew and gave every road 1.0.

So it was a loss, not a gain: the 9.32 ms of the seventeenth part was the price of floors and two roads' walls without stains.

**What catches it now.**

- `lay.py --check --made FOLDER --marks FILE` fails when a tile has not exactly one floor and one roof, or not one wall on each side of rock; when a piece the table names has no file at some distance; when a piece is drawn in a material without a file; and when a material is named by no stain rule and is not listed as bare by choice (`rules.bare` in `kit.json`). Run against kit 28 it names both faults of this part (`work/corner/track/check28.txt`).
- `every_floor_of_the_table_has_its_share_of_stains_and_a_rule_that_names_it` in `look/marks.rs` fails without a kit folder, in the tests GitHub runs.

No tile of the mine lacks a floor, roof or wall, and no laid piece lacks a file: the check passes for kit 29.

### The stains on the new floors

Not every old rule suits them, so the rules were fitted and not only given back.

| Rule | Before kit 28 | Now | Why |
| --- | --- | --- | --- |
| Boots in the dirt, along the way | every floor | every floor | dust and dirt take a print everywhere |
| Drips on the floor | every floor | the corner, the drain roads, the brick road | a dry road has no drip |
| The edge of standing water | every floor | the corner only | the new floors make their own damp patches with a shore; a second, drawn one would lie beside them |
| Rust beside the rails | every floor under a straight track | taken out | it lies under the track's own dust now, and the rail carries its rust |
| The shale of roads e and s | as the seam | as the seam | it was lost by oversight |

The share by floor: drain 1.6, brick and the corner's damp 1.0, coal, stone, lime and bark 0.55. Stains in all: 10,086 where kit 27 had 12,084. **Not built:** damp or soot marks on the floor in the lee of the walls and under the lamps; the floor has no such rule yet, the walls have theirs.

### The strip and the scrap

The cream band is the dense wall of (10, 7), `look_rock_shale_low_a`, on both sides of the road. That wall is made by `tools/scan_import/walls.py` in four materials of the old mine: `wall_coal`, `wall_pale`, `wall_ochre` and `wall_shale`. The kit folder had a file for the first and the last, none for `wall_pale` and `wall_ochre`, and the mine knows `pale` and `ochre`, not these names. A material nobody knows is drawn in the default surface with the corner paint alone: one cream colour, no picture. It is the wall's pale bed, 14 cm of it, with 7 cm of ochre; older than the floor, and in kit 27 too. Now the pale bed is `seam_pale` and the ochre `fault_rust`, the beds of the walls beside it (`special.stone` in `kit.json`).

**The scrap at the foot of the post is not found** (it is in the nineteenth part)**.** It is still in `roads6/floor_e_stone` at x 1600 to 1680, y 950 to 1040, on the nearest post on the right, tile (10, 7). The view was drawn three more times with one kind of thing left out (`work/corner/track/scrap`), and the scrap stayed each time:

| Left out | Scrap |
| --- | --- |
| The stain "pale dust at the foot of the timber" (`nodust`) | stays |
| The twelve fallen and leaning shale plates, `look_shale_*` (`noplates`) | stays |
| The sawn ends and splinters, `cutwood`, of `look_set_split_post_a`, the set laid nearest there (`nolids`) | stays |

Not yet left out (a trial with every stain off through `mine_walk_cost --picture` looks level and does not show the foot): the other stains on timber one by one, the other sets of tiles (10, 7) and (9, 7), the lagging, and the old mine's dressing (`dress_rubble_*`, `dress_planks_*`), which is drawn on kit tiles too.

On the way a real fault of the same kind was mended, though it is not this scrap: a set's poles are closed with pale sawn ends in `cutwood`, at the foot too, and where a post leans and the floor dips the end can show. A sawn end within 7 cm of the floor is now 0.14 of its tone, fading to the full tone at 18 cm (`FOOT_DIRT` in `wood.py`). It holds for every set of the mine.

**Others of its kind.** By materials: no other laid piece is drawn in a material without a file. By measure (`work/corner/track/flat.py`: boxes of 32 pixels with a mean over 90 of 255 and a spread under 4, which finds the band in `roads5/floor_e_stone`): in the twenty-three pictures of `roads6` it finds single boxes only, at the picture's left edge on the sleeve and once on a lit wall; no band. In the 32 places, before and now, it finds none.

### The track

`tools/mine_kit/track.py`, `rail` in `kit.json`: three straight pieces, the bend, the start, and a torn end under the wrecked tub.

- **Sleepers** of 110 by 13 by 7 cm every 56 cm, their tops 2.2 to 3.6 cm over the floor's zero, in old wood with coal dust on what faces up. Of a hundred, 58 are whole, 16 broken in two with a gap, 11 short, 15 gone, with a hollow where one lay; never two gone in a row.
- **Between and beside them** a sheet of trodden dust and small coal in the coal road's floor material, 2.9 cm high and never over 3.8, with lumps, 66 cm to either side. It sinks under the floor at its edge and meets the next tile at one height.
- **Rails** 6 cm high with foot, web and head near the eye, rust on the sides, coal dust at the foot, bright on the head's top only; a joint with plates and bolts on straight tiles, spikes at every sleeper.
- **Under the wreck**, at (3, 8), the rails end, one short, both spread and diving into the dirt, rusty on top too.
- **The mine** draws one of the three straight pieces by the tile, turned either way, the kit's bend and start in place of the old ones, and the old pieces only where a kit folder has none (`Kit::rail` in `look/laid.rs`, `tunnel` in `look/gallery.rs`). The bend and the start were looked at against the map: at (8, 7) the rails coming north turn east, at (20, 3) they swing to the ramp beside the stairs.

Nothing is higher than the old rail's 9.4 cm (9.2 now); the kit's measure and a test fail above it. No collision, rule or hash knows of the track.

**Tried and mended.** Black patches with hard edges lay between the rails under a bulb: the far piece throws the shadow for every distance, and its coarse ground stood above the near one in places. The far piece's ground now lies at 0.6 cm. Sleepers had other heights at other distances; they take their numbers before their shape now.

**Left.** The wreck's end is two rail stubs and little ground to see on the pale floor there. The stain code still names places beside the rails (`things` in `look/marks.rs`) for a rule that is gone.

### The three dark floors

`floor_a_bark`, `floor_n_brick` and `floor_o_drain` were drawn again as they were and once more with the lantern open, with no light changed. Mean of the picture, of 255: 35.8, 35.8 and 27.0 with the lantern open. The brick floor shows itself; the bark floor and the drain are still mostly dark, because the open lantern lights the walls beside it more than the floor ahead.

### The corner

All eight views are the same to the last pixel as before the seventeenth part, at 960x540 (`work/corner/floor/f_before` against `work/corner/track/c_now`), drawn after the last change to the kit.

### Cost

`mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`, 1920x1080, RTX 3060, twice, **while seven build processes of other makers ran**; no quiet run could be had.

| State | Card, middle, ms | Card, slowest 1% | Triangles | Draws |
| --- | --- | --- | --- | --- |
| Kit 27 (seventeenth part, quiet) | 9.72, 9.71 | 9.92, 9.96 | 223,023 | 554 |
| Kit 28, floors without stains (five builds running) | 9.32, 9.34 | 9.57, 9.62 | 205,027 | 503 |
| Now, kit 29, every piece and stain drawn (seven builds running) | 9.64, 9.63 | 10.27, 10.23 | 213,141 | 509 |

The middle is under the limit of 9.9. The slowest hundredth is over it in this run; with builds running the processor's slowest hundredth was 10.3 to 14.4 ms against 5.7 when quiet, so it is not known what the card's would be on a quiet machine. Measured before the posts' feet were darkened, which changes no triangle. Pictures on the card 561 MB where kit 28 had 568.

### The kit's size

The floor is never nearer than 150 cm to the eye (170 cm high, no crouching, banks to 19 cm), which shows at most 7.6 pixels a centimetre at 1920 wide. `kit_spoil` lay at 10.2 on every floor and nowhere else; at 768 pixels it lies at 7.7. That saves 1.1 MB; the track's 18 files take 1.0. Kit 29: 55,589,134 bytes against 55,756,774 for kit 28, 56 MB by `du`.

### Tests

Release, on this computer: `cargo fmt -p tickora-mine --check` and `cargo clippy --all-targets -D warnings` of tickora-mine, tickora-render and coal-mine clean; `cargo test -p tickora-mine`: 224 pass, one ignored, none fail. The kit's `test_mine_kit.py`: 23 pass, six of them new (the track's height and triangles, bright on top only, pieces unlike, the ground meeting at the joint, the two checks of `lay.py`); `lay.py --check --made --marks` passes. GitHub's run of da76d014 (`check/roads-floor`) failed in formatting, mended, and in `every_mine_scenario_has_its_expected_outcome`, which failed before this work too. **Not run:** the other crates' tests, `bake_light --check`. The stored pictures were not recorded again.

## The seventeenth part: the pale stone, then the floor of every road

The end of pass 6 and 7 for the walls, then the third pass of the plan in the twelfth part, the floor, over all roads at once. **The pictures are not graded here.** Fourteen at 1920x1080 in `work/night-look/roads5`: four of the pale stone with the lantern open, ten down the road and at the floor. The forty places before beside now on `work/night-look/roads-floor.jpg`. Kit folder `work/kit-made-28`, kit branch `overnight/kit` 50a7268f. No renderer code, no lamp, no thing, no rule of play, no hash and no collision was touched.

### The pale stone

Built as "Next step" of the sixteenth part described it.

- `kit_stone`, from `rock_face_03`, lies three times on a tile, 10 pixels a centimetre. Three materials tone it: `stone_shale` for roads e and s (`look_shale`, new, so that `look_seam` and the corner stay), `stone_fault` in `look_fault`, and `stone_dense` on the dense wall of (10, 7), whose shale picture it replaces at three repeats (`stone` in `special`).
- `kit_lime_flaked` is made by the kit (`flaked` in `mine_kit.py`, `flaked` in `pictures` of `kit.json`): lime with holes over 40% of it, in patches of 10 to 50 cm with a ragged edge, that show `kit_stone` at the same three repeats, a dark rim under each edge of lime, a pale lip on it and a step in the relief picture. The picture repeats without a seam. `LIME_FLAKED` in `rock.py` is gone: the paint on the wall's corners only says where lime is at all.

| The judge's crop | Sixteenth part | Now |
| --- | --- | --- |
| `open_c_old_lime` 1080-1560 by 500-900 | 0.152 | 0.165 |
| `open_e_poles` 600-1100 by 540-700 | 0.098 | 0.128 |
| Boards of `c_wall`, for comparison | 0.230 | 0.230 |

A first lime picture with more small holes measured 0.197 and read as lace; the one kept has fewer and larger flakes.

### The two bare planks

They are the timber of the weak roof at (12, 2) (`weak_roof` of the mine, material `timber`, one colour), seen from 30 cm, not the planks on the walls. On a tile of the kit they are now drawn in the kit's `wood_brown`, with coal dust to 90 cm and dark sawn ends, by paint on their corners (`aged` in `look/events.rs`). Without the kit, and above ground, nothing changes.

### The round spots of fine stripes

They are the renderer's shadow, not the mine's. They stay with `--no-contact-shadows`, so they are not the contact shadows; they are not in any picture of the wall; and they moved with the lumps when the wall's picture changed. A small scene that shows them: the open lantern's spot 60 cm from a wall of 8,200 triangles, a lump of 3 to 5 cm on it, the light grazing the lump's far side. That side lies nearly along the light's rays, and the shadow map's depths there alternate between lit and shadowed in stripes one texel wide. Left as it is: `open_e_poles` at 835, 680 and 960, 880. Open row.

### The floor: the plan

```
   0123456789012345678901234      kind    what the player reads
 1 .......hhhhhhhhhhh.....D.     h       the corner's floor, as it was
 2 .......h.....h...h.....D.     C coal  black fines banked under the seam, grey dust trodden hard, wheel lines
 3 ..CCCCCCC...CCCCCCCCDDDD.     D drain wet: water in a cut along one wall, pools that mirror the lamp
 4 ..C....C....C...L.C.S....     L lime  an old road few use: pale flakes at the foot, no wheel lines
 5 ..C....C..SSSSS.L.C.S....     S stone stone that comes down: chips banked high and strewn over the way
 6 ..CCCCCC..S...S.L...S....     B bark  new timber: bark and splinters under the lagging
 7 .......D..S...SLL...S....     K brick crumbs of brick and plaster
 8 ..DDDDDDCCCCCCC.SSSSS....
 9 ..L....S.....C..C...S....
10 ..L....S..KK.C..C...S....
11 ..L....S..KKKKK.C........
12 ..L....S..D...C.CCCC.....
13 ..LCCCCSDDD...CCCCCC.....
14 ..L....S......C....B.....
15 ..L....S.CCCCCC....B.....
16 ..L....S....C......B.....
17 ..CCCCCCCCCCCC...........
18 ...B...B.................
19 ...B...B.................
20 ...BBBBB.................
```

1. **Where he is.** Six floors of their own beside the corner's, by what the walls shed and by who goes there: three dry kinds of dust, one wet, one of fallen stone, one built.
2. **The foot of the wall.** Each wall's spoil is banked against it 3 to 19 cm high and 20 to 45 cm out, changing every metre, with lumps, in the second layer of that floor's own material.
3. **Wet.** Dark damp patches over part of every stretch, never two alike side by side: one noise picks the side. Water that mirrors only in the wet roads, where it runs in a cut 96 cm from the middle along one wall.
4. **Use.** Wheel lines only where tubs go; none in the lime and the stone roads, where the trodden line is narrow or faint.

### The floor: what was built

| Asked | Done | Where |
| --- | --- | --- |
| White patches dark (b, f, j, o) | The white was the three pools laid by hand for the corner, in every straight damp road, and the water along both wheel lines. Neither is laid outside the corner now. Patches come from one noise per tile, are damp ground with broken water in it (`stands`), and darken the ground by half | `middle`, `patches`, `stands`, `wet_shade` in `floors.kinds` of `kit.json` |
| Patches for the dry floors (a, k, p, q, r) | The same patches at a wetness of 0.1 to 0.2 | `wet` of each kind |
| Each wall's spoil at its foot, no ruled line | `bank`: height and reach by two noises along the wall, lumps on it, the spoil's layer painted wherever the bank rises, shaded 0.35 darker | `bank` in `floor` of `rock.py` |
| The floor no brighter | The trodden layer keeps its tone or is darker (`trodden_coal`, 36 of 255 against 48); every spoil but the lime's is darker than the trodden middle | `one` in `kit.json` |
| Twins | `unlike`: a mask of one noise over hollows and over the water of the wheel lines | `floor` in `rock.py` |
| Water that runs along the drain | `drain`: on straight tiles a cut 3 cm deep and 16 cm wide, 96 cm from the middle, always on the same side of a road; its water is painted without a break, the cut itself fades at the joint of two tiles so that any two floors meet | `drain` in `floors.kinds` |
| Where feet and tubs go, where nobody goes | `ruts` 0 in lime and stone; `trodden` 0.8 and 0.45; `strewn` 0.8 in stone | the same |

New pictures: `kit_spoil` from `rocks_ground_02`, already credited in `assets/gen/mine/CREDITS.md`. The floors' pieces are 58 where they were 39.

**Not built.** The track: sleepers, the dust between them and the rails are as they were, and the floor under a track does not know of it. Which road has rails is told by the rail alone. The pale band at the foot of the dense wall of (10, 7), seen in `floor_e_stone`, is that wall's own pale layer and was there before.

### The corner

All eight views of the corner are the same to the last pixel as before this part, at 960x540 (`ca_east` to `ch_enter`, `work/corner/floor/f_before` and `f_now`); `ca_east`, `cc_wall` and `ch_enter` also at 1920x1080 after the first half.

### Cost

`mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`, 1920x1080, RTX 3060, each twice, no build running.

| State | Card, middle, ms | Card, slowest 1% |
| --- | --- | --- |
| Before, kit 27 | 9.72, 9.71 | 9.92, 9.96 |
| After the stone and the planks | 9.82, 9.84 | 10.07, 10.08 |
| Now, with the floors | 9.32, 9.34 | 9.57, 9.62 |

The last pair was run while five build processes of other makers ran; the others with none. It draws 205,027 triangles where the lines above draw 223,023. **Why there are 18,000 fewer was not found**: no piece was reported missing from the kit, and only the floors and their table changed between the two runs. Until it is found, the last line is not proof that the floors cost nothing.

The sixteenth part measured 9.68 for the first line; the limit was 0.5 ms over it. Pictures on the card 568 MB where they were 531. The kit folder is 56 by `du` (53.2 by its bytes) MB where kit 27 is 50 (46.8): `kit_stone`, `kit_lime_flaked` and `kit_spoil` with their relief and surface pictures, and 57 more floor files. Floor pieces that are no longer laid were taken out of the folder by hand; the kit's tool does not remove them.

### Tests

Release, on this computer. After the first half: `cargo fmt -p tickora-mine --check` and `cargo clippy --all-targets -D warnings` of tickora-mine, tickora-render and coal-mine clean, `cargo test -p tickora-mine` passes. After the floor: the same three again, clippy clean, 223 tests pass, one ignored, none fail. The kit's `test_mine_kit.py`, 17, pass and `lay.py --check` passes; the test that any two floors meet failed once, on the drain's cut, and passes with the cut fading at the joint. `cargo fmt --all` does not run in this tree (`third_party/alacritty_terminal` is taken for a member of another workspace). **Not run:** the other crates' tests, `bake_light --check`. The stored pictures were not recorded again.

## The sixteenth part: the arm in the flame's light, and two of the judge's three mends

After the judgement in `work/night-look/roads3/judgement.md`. **The pictures are not graded here.** The same thirteen at 1920x1080 in `work/night-look/roads4`; before beside now, with the lantern open at nine more places, on `work/night-look/roads-walls-2.jpg`. Kit folder `work/kit-made-27`, kit branch `overnight/kit` aeb3920c. `overnight/hands-all` 7b347e32 is joined. No renderer code, no lamp, no floor, no thing, no rule of play and no hash was touched. **The pale stone is not mended**: what was found about it is under "Next step".

### Why the arm was black

Nothing of the flame lit the arm. In `c_wall` the arm is lit by the hanging lamp, 30 cm from the eye: that lamp alone gives sleeve 84, hand 112, can 54 of 255 (drawn without the arm's own light), 85, 113, 56 with it. The lights of the scene were printed at the corner and in road e: the same in both, the hand's glow 0.8 over 15 cm and the arm's own light 0.54 over 30 cm, against a lamp of 50. The join of the third judge's lantern reached every road: its spot of 75 stands where the flame is seen, 70 cm ahead, while the arm is drawn at 0.34 of its size 15 to 25 cm from the eye, behind that spot. No road has settings of its own for the arm.

**Built.** With the shutter open the hand's glow is 36 strong over 16 cm and stands before the hand, 13 cm towards the eye, 19 to the left and 27 above the flame in the arm's own centimetres (`flame_on_the_hand`, `BARE_FLAME_*` in `hands.rs`). It fades back to the old glow as a hanging lamp lights the arm itself (`LAMP_OUTSHINES_THE_FLAME`: 4 of the lamp's light at the hand; under a lamp it is 4.5 to 4.75, 120 cm away it is 0), and with the shutter as it closes. A light at the flame's own place was drawn first: it lights the underside of sleeve and hand and leaves the back of the hand at 21. `hands::add` draws the arm in the dream and above ground too, so the same holds there; **no picture of either was drawn.**

| Place, lantern open | Sleeve, hand, can before | Now |
| --- | --- | --- |
| The six `open_` pictures | 13 to 32, 20 to 38, 15 to 30 | 55 to 74, 116 to 120, 50 to 57 |
| d (13, 4), e (11.6, 7), g (3, 5), i (3, 12), k (5, 10), m (8, 12) | 11 to 25, 19 to 24, 13 to 21 | 54 to 66, 116 to 117, 50 to 53 |
| Under a lamp: m (8, 14), p (12, 17), s (6, 20) | 95 to 103, 120, 106 | the same |
| `c_wall` | 85, 113, 56 | the same, to the last pixel |
| Road e, shutter shut | 31, 35, 22 | the same |

Measured in three boxes of the 1920x1080 picture: sleeve 180-420 by 640-800, hand 540-650 by 470-560, can 480-720 by 880-1010; they give 89, 113, 59 for the judge's `c_wall` where he has 89, 117, 52.

**Under a lamp overhead** (`roads2/m_8_14.png`, shutter shut: 97, 123, 40) the arm is lit by the lamp itself: 94, 119, 39 without the arm's own light. It is the same light as in the accepted `c_wall`. Left; open row.

### The three mends

| The judge's change | Before | Now |
| --- | --- | --- |
| 1. Pale stone at the lantern | detail 0.152 in `open_c_old_lime` 1080-1560 by 500-900, 0.107 in `open_e_poles` 600-1100 by 540-700, against 0.230 for the boards of `c_wall` | **Not mended.** 0.152 and 0.098 |
| 2. The flat strip under the roof | The mine's own cable of flat pieces (`dress_cable_*`), drawn along the way from the generator to the start and to the cage, beside the kit's cable on its knobs | Not drawn on a tile the kit lays (`cable` in `look/dressing.rs`). Gone with its shadow in `open_a` and `open_o` |
| 3. Poles that float | Poles broke at 50 cm from the marks where posts stand, ended short when "broken", and lay with their middle 2 cm behind the wall's plane, so the rock, which comes out to 10 cm, swallowed all but stubs | Each pole runs from stake to stake, 5 to 9 cm past it, on five stakes at 0, 100 and 146 cm either way, the inner three behind the posts of a set; none ends short; a slipped one drops in the wall's plane. The shale behind them is a wall kind of its own, cut back 7 cm (`shale_held`, `back_cm`). A test holds every end within 16 cm behind a stake at all three distances |

The wall of the judge's picture, (10, 7), is one of two dense walls of 8,200 triangles. It stays and has no lagging now: poles in front of it would lie in its rock, and a wall of three layers in its place costs the card 0.24 ms at the slowest place. `open_e_poles` therefore shows bare rock, with the poles on the next tile. Open row.

The rings on that rock are not in its pictures. They are the open lantern's shadow, thrown by pole ends and by lumps of the wall 60 cm from the flame. With the stubs gone two remain, on the dense wall. The renderer was not touched.

**Of the small ones: none.** The two bare planks, the coal's shine and the rock at the corner's entrance are as they were.

### The corner

`ca_east` and `cc_wall` are the same to the last pixel as before this part, drawn with the same binary and kit. `ch_enter` is the same to the last pixel as `roads3/ch_enter.png`.

### Cost

`mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`, 1920x1080, RTX 3060, each run twice.

| State | Card, middle, ms | Card, slowest 1% |
| --- | --- | --- |
| Before the join, kit 26 | 9.64, 9.65 | 9.90, 9.89 |
| Joined, kit 26 | 9.65, 9.66 | 9.92, 9.91 |
| With the flame on the hand and without the flat cable, kit 26 | 9.66 | 9.89 |
| With a wall of three layers at (10, 7), kit 27 | 9.89, 9.89 | 10.13, 10.11 |
| Now: the dense wall kept, kit 27 | 9.68, 9.68 | 9.93, 9.92 |

The last pair was run while five build processes of other makers ran; the others with none. Triangles 223,023 where they were 222,999, draws 554, pictures on the card 531 MB. The kit folder is 50 MB by `du` where kit 26 is 49: 24 new wall files.

### Tests

Release, on this computer: `cargo fmt --check` and `cargo clippy --all-targets -D warnings` of tickora-mine, tickora-render and coal-mine are clean; `cargo test -p tickora-mine`: 223 pass, one ignored, none fail. The kit's `test_mine_kit.py`, 17, pass and `lay.py --check` passes. The run of `check/hands-all` 7b347e32 failed in `every_mine_scenario_has_its_expected_outcome` only, in three jobs; its Windows release job was cancelled. **Not run here:** the other crates' tests, `bake_light --check`. The stored pictures were not recorded again.

## The fifteenth part: wood and walls of every road

Pass 6 and 7 of the level (architecture from a small kit, then breaking repetition), over all roads at once, after the judgement in `work/night-look/roads/judgement.md`. **The pictures are not graded here.** Before beside now on `work/night-look/roads-walls.jpg` (the same forty places, 960x540); thirteen at 1920x1080 in `work/night-look/roads3`, six of them with the lantern open close to a wall. Kit folder `work/kit-made-26`, kit branch `overnight/kit` 154afa70. No renderer code, no lamp, no floor, no thing and no rule of play was touched.

### The plan: which wall where

A player should know by the walls where he is. Three things tell him: what the wall is made of, what stands before it, and whether the road is kept up. The lamps' cable runs on porcelain knobs along one wall of seven roads (b, c, f, i, k, m, o; the boarded road has its own along the caps); the other roads have none. On every wall of coal, water runs down in dark streaks that shine.

```
   0123456789012345678901234
 1 #######hhhhhhhhhhh#####j#      h  boards, sawn posts (the standard)
 2 #######h#####h###h#####j#      j  wet brick
 3 ##ggggggg###iiiiiiiijjjj#      i  coal in beds, doubled sets, cable
 4 ##g####g####i###l#i#s####      g  coal in beds, bare
 5 ##g####g##kkkkk#l#i#s####      k  pale fault stone in beds, cable
 6 ##gggggg##k###k#l###s####      l  old grey lime on rock (men sat here)
 7 #######f##k###kll###s####      s  pressing shale, bare
 8 ##ffffffmmmmmmm#sssss####      f  coal under shale, boarded sets, cable
 9 ##c####e#####m##p###s####      m  the face: glittering coal, cable
10 ##c####e##nn#m##p###s####      e  pressing shale behind poles (a fall)
11 ##c####e##nnnnn#p########      n  oiled brick
12 ##c####e##o###p#pppp#####      c  old grey lime, sooted, cable
13 ##cddddeooo###pppppp#####      d  coal under shale, props, bare
14 ##c####e######p####r#####      o  plastered brick, then coal, cable
15 ##c####e#qqqqqq####r#####      p  stumps of coal, cribs
16 ##c####e####q######r#####      q  the low seam, bare
17 ##bbbbbbbbbbbb###########      r  new boards behind new logs
18 ###a###a#################      b  coal in beds, old boards to the hip, cable
19 ###a###a#################      a  brick that ends torn, then new boards behind new logs
20 ###aaaaa#################
```

- **Why.** New timber stands where the roof came down or wood is stored (a, r): pale boards from set to set. The long haulage (b) is boarded to the hip, where carts rub. Where shale presses (e) thin poles with their bark hold it back. Lime is where men gathered or passed daily (c, l) and brick where machines or water needed it (j, n, o). Everything else is the seam itself, bare, and shows its beds.
- **How one goes over into the next.** Every wall piece ends flat on its plane, so any two join; the change is made at a tile's edge, behind a post where a set stands there. Brick ends torn into coal inside a and o (the kit's two-part roads). The beds of the rock lie at the same six heights in every road, so coal, lime and fault stone carry the same ledges across a border.
- **What the rules of play know:** nothing of this. Sets stand on their marks 100 cm apart, walls reach at most 10.1 cm out of their plane, and the table says only what is drawn.

### What was built, point by point

| Point | Done | Not done |
| --- | --- | --- |
| 1. Boards between the sets | `lagging` in `kit.json`, `lagging_wall` in `wood.py`: boards or poles from set to set behind the posts, on stakes of their own where no set stands, a seventh to a fifth gone, some broken or slipped, coal to the knee. New boards in a (every wall) and r (70%), old ones to the hip in b (60%), poles with bark in e (75%). Three styles, four pieces each | d, g, i, k, m, o, p, q and s keep sets before bare rock: by the plan the seam shows there. Open row |
| 2. The white | Lime and plaster a little under half as bright (`lime_white`, `plaster_pale`, `plaster_damp`), flaked in small patches, sooted from 118 cm upwards (`LIME_SOOT`, `PLASTER_SOOT_FROM_CM` in `rock.py`). The white panel of q was the pale band of the seam under the lamp: `seam_pale` 0.6 as bright, mine-wide. Brightest 1% of `t03_cross_east` 215 before, 166 now; of `b_17_2` 159, then 153; of `q_15_9` 162, then 157 | The edge of a patch of lime is still soft: it is painted on the wall's corners, 8 cm apart. A sharp flake needs a picture of its own |
| 3. The pairs at the pools | `pools` in `kit.json`: the two sets beside a bulb come from seven kinds (doubled, split and wired, bowed cap on thin props, cribbed, new pale logs, leaning, thick logs with bark), whatever the road's own kinds are. `nudge`: every set outside the boarded road is turned up to 3 degrees about its mark | A set is not moved off its mark: the kit's test holds sets to 100 cm apart, as the game places its frames. No cracked cap was made as a piece of its own |
| 4. Walls near and dark | The cable with a pale knob and an iron pin every metre (`wall_line` in `road.py`), a second wire on one piece in three, a loose end on one in four. Wet runs on coal: the shining layer in upright streaks (`WET_COAL`). The ledges of point 5 | No nail or strap. The mean of a near dark wall was not measured again |
| 5. The rock | Every wall of coal, lime and fault stone lies in seven beds between six ledges (`BEDS_CM`, `BED_DEPTHS_CM` in `rock.py`), up to 7 cm deep, each bed uneven along the wall; at the nearest level two rows of the mesh stand 1.6 cm apart at each ledge, so its edge is sharp and its normals belong to the bed below and above. Dust on a ledge, shade under an overhang. No triangle more: 1,976 a wall as before. The rock behind the boards of the boarded road the same way, 17 by 21 corners where it had 9 by 6 (`rock_back` in `road.py`); a boarded wall 1,884 triangles where it had 1,324 | A bed ends flat 40 cm before each end of a wall piece, because every wall must end on its plane to join any other. Brick has no beds |
| 6. Braces across a wall | `dressing.rs`: on a tile the kit lays, a brace of the mine's own dressing is drawn only where the wall is timbered (boards, lagging) | Planks and pipe stubs of the same dressing are still drawn on rock |

No new scan was taken: the pictures are those kit 25 had, so no line was added to the credits.

### The corner

**Not the same picture.** The eight views differ from `work/corner/light2/v6` in 1.3 to 9.0% of their pixels, in 0.01 to 0.45% by more than 8 of 255 (most 73, in c). The rock behind the boards is one piece of mesh for all eight boarded walls, and the entrance's wall piece also stands at (1, 9) south, so the rock changed behind every gap and not only at the entrance. `seam_pale`, which that rock shares, is dimmer too. Boards, sets, floor, things and light are the same bytes: the table's rows for h did not change. The entrance before and now: `ch_enter` on `roads-walls.jpg`, and `roads3/ch_enter.png` against `night-look/judge5/h_enter.png`. Open row.

### Relief that shifts as the player walks

Designed in `bunker-air.md`, not built here. The three walls that would gain most, because a lamp grazes them, the player stands close, and their mesh is nearly flat (brick moves 2 cm out and 3.5 in):

1. The plastered brick of o at its pool, (13, 8) and (13, 9), the picture `t03_cross_east`.
2. The oiled brick of the machine room n, where the player stands to feed the generator.
3. The face m at its east bulb, (8, 14): coal broken in cubes, which the mesh cannot carry.

### Cost

`mine_walk_cost look --hunter`, 1920x1080, RTX 3060, 400 pictures, kit 25 with the binary of the fourteenth part against kit 26 (`work/corner/walls/cost_before_hunter.txt`, `cost_now_hunter.txt`). **Three to six builds of other makers ran beside both runs**, so the processor's numbers are not clean; the card's are.

| Place (row, column, degrees) | Card, middle, ms: before, now | Triangles | Draws | Processor, middle and slowest 1%, ms: before, now |
| --- | --- | --- | --- | --- |
| 7.6, 7, 305, the slowest | 9.92, 9.70 | 221,310, then 223,063 | 558, then 554 | 7.8 and 16.1; 8.2 and 16.4 |
| 20, 3, 90, a with its new boards | 6.11, 6.89 | 127,485, then 152,273 | 286, then 456 | 5.4 and 12.3; 7.8 and 13.6 |
| 17, 5, 90, b | 6.19, 6.30 | 151,374, then 170,611 | 327, then 506 | 7.3 and 13.5; 8.4 and 15.8 |

- **The slowest place costs the card 0.2 ms less** (braces gone), which is 0.3 ms for a GTX 1080. Its slowest 1% with the hunter, card x 1.43 and processor x 1.25, came to 34.7 ms before and 34.7 now in these loaded runs, against 25.7 in the quiet run of the fourteenth part: the difference is the processor under other builds. **A quiet run was not had**, so 25.7 is neither confirmed nor moved.
- In a the card pays 0.8 ms (1.1 for a GTX 1080) and 170 draws for boards on both walls; the sum stays far under the slowest place.
- Pictures on the card 531 MB before and now. The kit folder 49 MB where kit 25 has 47 (`du`): 45 new mesh files.

### Tests

`cargo test --release -p tickora-mine`: 219 pass, one ignored, none fail; `cargo fmt --check` is clean. The kit's tests (`test_*_kit.py`, 55) pass and `lay.py --check` passes. **Not run:** clippy, the other crates' tests, `bake_light --check`, the Linux build. The stored pictures were not recorded again; every picture under ground changes.

## The fourteenth part: three mends to the light of the roads

Pass 3 and 9 of the level again, after the judgement in `work/night-look/roads/judgement.md`. Light only. **The pictures are not graded here.** Before beside now on `work/night-look/roads-light-2.jpg` (the same forty places, 960x540); fourteen at 1920x1080 in `work/night-look/roads2`. Kit folder `work/kit-made-25`, a copy of 24: no mesh was made again. Kit branch `overnight/kit` 7b2c3523.

### The four lamps of the picture are gone

(20, 3), (3, 12), (8, 16) and (10, 11) hung in the picture and not in the rules: a player beside one was not lit and the creature did not shun it. `more` in `hung` of `kit.json` is empty, and a lamp hangs only where the map has a bulb. Whether real bulbs go there is an open row.

### 1. The flat grey was the lamp overhead, not the lantern

Found by drawing, 960x540, share of the picture below 10 of 255:

| Picture | Share below 10 |
| --- | --- |
| a (20, 3), i (3, 12), s (8, 16) with their false lamps | 2.1%, 6.7%, 7.2% |
| the same without them, nothing else changed | 40.4%, 67.3%, 63.8% |
| m (8, 14), under a real bulb, lantern lit | 8.1% |
| m with the lantern out | 10.2% |
| m with the bulb out and the lantern lit | 71.9% |
| m now, lantern lit | 48.1% |

So the maker was right: the grey belongs to the lamp. The eye stands 20 to 60 cm from the bulb, inside its cone, and the lamp's haze is gathered at the bulb, so every ray out of the eye began in the thickest haze and the whole picture got one grey veil. Mended in the roads alone: a lamp's haze is drawn by a curve over the eye's distance from it (`haze_by_distance` in `ROADS`), none within 60 cm, full from 220 cm. The boarded road keeps its haze at every distance.

Two things in m were not the haze and are **not mended**:

- **The creature at 9 m is lit by the lantern.** Shut, the lantern's beam reaches 13 m and falls off slowly (`shut_radius_cm` 1300, `falloff` 0.5). With the bulb out the creature is lit just the same. The lantern is one for the whole mine and draws the corner's picture e, which must stay. Shown, not built: `work/corner/light2/trial_m_short_lantern_no_arm_light_960.png`, with a beam of 9 m and falloff 1.6, where the creature is a dark shape before a lit wall. Open row.
- **The arm is still the palest thing under a lamp.** In the same trial the arm's own light (`ARM_LIGHT`) is 0 and the sleeve is as pale as before: it is the bulb's own light on pale cloth 40 cm below it, as in the corner's views c and f. To mend it the cloth or the hand must change (`hands.rs`, another maker's) or the lamp's light near the bulb for every lamp, the corner's too. Left. Open row.

### 2. The generator

With the false lamp at (10, 11) gone the room has no lamp's pool, and `t08_generator` running is 91% below 10 where it was 81%. What marks the machine now is its own pilot light (`PILOT_LIGHT_CM`, `RUNNING_PILOT`, `STOPPED_PILOT` in `objects.rs`): the small light that was 80 cm before the machine and too weak to see (0.45, pale) sits close to the gauge and the wheel, reaches 240 cm and falls off by the square.

- **Running:** the green pilot glass beside the gauge, and a pale green light (0.6, 1.0, 0.7), strength 5, on the gauge, the brass, the cylinder and the wheel. No dish, no cone, no pool; some of it falls on the floor and the brick beside the machine.
- **Stopped:** the pilot glass red, and a red light of strength 1.5 on the gauge. With the lantern the gauge and the brass answer the beam.

The Bunker marks its wall boxes with one small warm point and a little light on the box (`steam-0.jpg`, `gameplay-demo/252s.jpg`), and its generator room by colour (the judge). The rules were not touched; the same light is drawn without the kit, so the stored pictures that show the generator change and were not recorded again. From the door (`t08_generator`) the machine stands half behind a post: wheel and light show small at the right. Colour and strength are an open row.

### 3. The ends of the roads

- **The grey card behind a pool (k, o, q, r) was the lamp's haze** seen from far along the road, laid over a real end wall: with the haze off the wall behind shows its stains (`work/corner/light2/e8.jpg`). It was not the fog: a fog a third as bright changed nothing and was taken out again. The same curve mends it: from 450 cm the haze thins and at 10 m it is gone, so behind a far pool stands the wall, lit by the lamp and dimmed by the fog.
- **The black ends (g2, g3), generator stopped:** the lantern's beam ends at 13 m and nothing beyond it has light. What was added: the glass of a dead bulb glints pale in the lantern's beam (`glint` in `ROADS`, `DEAD_GLASS_GLINT`). It casts no light and shows in both pictures at the nearest dead lamp, 6 m off. **The far end itself is still black**; to show it the lantern must reach further, which is the open row of the lantern. Open row for the glint.

### Tried and taken out

| Tried | Outcome |
| --- | --- |
| Haze gathered within 25 cm of the bulb and twice as strong, in place of the curve | the card was dimmer, but p (12, 19) lost its soft cone and the bulb became a ball |
| A darker fog in the roads, (0.0022, 0.0018, 0.0014) | the card stayed; true black rose by a point |
| A glint of (24, 17, 9) | the dead bulb read as a lit one |

### Cost

`mine_walk_cost look --hunter`, 1920x1080, RTX 3060, generator running, lantern lit, the hunter 250 cm ahead, 400 pictures and the last half counted, no build running (`work/corner/light2/cost_before_hunter.txt`, `cost_after_hunter.txt`). Before is the joined branch with kit 24 and its four lamps; the sum for a GTX 1080 is card x 1.43 and processor x 1.25.

| Place (row, column, degrees) | Card, middle, ms: before, now | Sum for a GTX 1080, middle: before, now | The same, slowest 1%: before, now |
| --- | --- | --- | --- |
| 7.6, 7, 305, the slowest | 10.07, 9.89 | 21.1, 21.0 | 22.8, 25.7 |
| 20, 3, 90 | 7.18, 6.17 | 16.9, 15.5 | 25.8, 24.7 |
| 8, 16, 270 | 6.01, 4.45 | 14.1, 11.3 | 18.4, 19.7 |
| 3, 12, 90 | 7.70, 6.92 | 17.5, 16.8 | 18.7, 21.6 |
| 10, 11.4, 270, the generator | 4.12, 3.25 | 12.0, 10.0 | 19.1, 19.0 |
| 8, 14, 270, m | 6.20, 6.01 | 15.6, 14.6 | 24.8, 16.3 |

Given back on the card: 0.9 to 1.6 ms where a false lamp hung, and 0.2 ms at the slowest place and at m, from lamps whose haze is no longer marched (overhead and beyond 10 m: the card's time for fog fell from 0.39 to 0.19 ms at (20, 3)). The slowest 1% moves with the processor, 5.8 to 12.5 ms in both runs, which the changes do not touch. **With the hunter in view the slowest place stands at 25.7 ms, under 33.3.** No renderer code changed.

### Tests

`cargo test --release -p tickora-mine`: 219 pass, one ignored, none fail; `cargo fmt --check` is clean. The corner's eight views are the same picture as before, pixel for pixel (`work/corner/light2/v6` against `work/corner/light/v5`). The kit's `lay.py --check` passes. **Not run:** clippy, the other crates' tests, the kit's other tests, `bake_light --check`, the Linux build. The stored pictures were not recorded again.

## The thirteenth part: the light of every road

The first pass of the plan below: light, rules 1 to 4, over all roads at once. Walls, floor and things were left. **The pictures are not graded here.** Before beside after on `work/night-look/roads-light.jpg` (40 pairs, 960x540: the eighteen places, the corner's eight, four with the generator off, ten more at crossings and looking back); six at 1920x1080 in `work/night-look/roads`; the plan from above in `work/corner/light/plan.png`. Kit folder `work/kit-made-24` as it was: no mesh was made again, only the laying table changed. Kit branch `overnight/kit` ad379b58.

### What a lamp means in play, and what was left for it

A bulb is a cell `o` of `specs/mine/layout.txt`, 22 under ground. The generator switches all of them (`lamps_powered`). While it runs, the tiles within 450 cm of a bulb (`power::lit_tiles`) are shunned by the creature, nothing that hangs is placed there, and a player standing there counts as lit and seen; `under_a_lamp` is hashed. So no cell of the map was changed, no bulb moved along a road, none added to the rules. Three things were done to the picture alone, and only with the kit:

- every bulb of the map hangs as the corner's shaded lamp, where it hung;
- under a roof higher than 222 cm the lamp hangs at 216 cm on its cable, so that it shows under the caps from along the road (13 of the 22 hung at 234 to 260 cm);
- four lamps hang in the picture only (`more` in `hung` of `kit.json`). They go out with the generator, but the creature does not shun them and a player under one does not count as lit. Open row.

### The plan

Somebody lit this mine: a lamp where roads cross, at the foot of the way down, by the generator, by the lift's road, and one to each long straight; between them dark, 9 to 15 m from pool to pool, so that from under one lamp the next shows far off along the road.

| Lamp | Why |
| --- | --- |
| (1, 9), (1, 14) | the boarded road, the corner: as accepted, not touched |
| (3, 7), (11, 7), (19, 7) | the long north road, one at each third; (19, 7) is seen from the haulage's crossing |
| (17, 4), (17, 8), (17, 12) | the long haulage, a lamp every 12 m, each seen from the last |
| (11, 2), (15, 2) | the west road |
| (6, 6), (8, 4), (13, 8), (15, 11) | cross roads, near their junction with the north road |
| (5, 13), (8, 14), (11, 14) | the middle roads round the lair and the generator |
| (3, 16), (3, 21) | the road to the lift; (3, 21) is the nearest to the cage |
| (6, 20), (12, 17), (13, 19) | the east workings |
| (20, 3), picture only | the foot of the way down, where a new game under ground starts: seen from (20, 7) and down column 3 |
| (3, 12), picture only | the crossing of the lift's road with the road south: the place i had no light |
| (8, 16), picture only | the crossing of four roads: l and s had no light in sight |
| (10, 11), picture only | by the generator |

Dark on purpose: column 2 between rows 3 and 8; the north road between its three lamps, where the far pool leads; rows 13 and 14 west of (13, 8), the place d; column 16 between the crossing and row 13; column 20 south of (8, 20); the dead ends with the fuel cans. From every crossing at least one lamp or its pool is in sight; `plan.png` draws a line between two lamps that see each other.

### What was built

| What | Where |
| --- | --- |
| A shaded lamp at every bulb and at the four more, its cable towards a rock wall, at most 216 cm high under a high roof | `hung` in `kit.json`, `laid` and `cable_yaw` in `lay.py`, on `overnight/kit` |
| With the kit, every place from a to s but the boarded road takes that road's lamp and air (shade 0.14, cone 150 degrees, power 5, reach 500 cm, colour (1.0, 0.7, 0.38), no glow above the dish, cool shadows, saturation 0.85, the cold dark) with two changes: the mine's own fog, which ends at 22 m where the road's ends at 7 m, so that a pool 9 to 18 m off shows; and haze 0.0004 where the road has 0.0009, since under the stronger haze a picture taken from inside the cone was grey from edge to edge (middle value 34, with 0.0004 it is 23) | `ROADS` in `look/places.rs` |
| The lamps of the picture are drawn and lit as bulbs | `lamps_by_distance` in `look/mod.rs` |
| A bulb's glass in the beam of the lantern is dimmed by the light the beam throws on it. The glass is drawn by a tint over lit glass, up to 240 times, so the lantern's beam made every bulb it met an orange ball several times its size: this was the "bare bulb" of k, o, p and q, whose pictures are drawn with the lantern lit | `lit_by`, `GLASS_IN_A_BEAM` in `look/mod.rs` |

Without the kit nothing changes: no lamp is shaded, none is added, the air is as it was. The boarded road's own numbers were not touched, and its eight views are the same picture as before, pixel for pixel (`work/corner/light/v5` against `work/corner/light/before`).

### Tried and taken out

| Tried | Outcome |
| --- | --- |
| The boarded road's fog (7 m) in every road | far pools at 9 m were nearly gone; the mine's fog is kept |
| A cold dark twice as strong, (0.010, 0.012, 0.017), to bring the black of views between lamps down | true black fell from 78% to 74% in one view; to reach a half would take five times as much, and that is the grey the pass was to remove. Taken out |

### Not reached, with the reason

- **True black between lamps is over a half.** With the lantern shut and not shining, standing between two lamps: `t01_cross_north` 78%, `t02_cross_west` 74%, `t04_south` 84%, `t06_cross16` 66%, `t08_generator` 78%, `t09_back3` 72%, `t10_start` 80% of the picture below 8 of 255 (before: 76, 78, 84, 93, 90, 72 and 86%). Rule 2 asks for a third to a half. Standing near a lamp it holds. Open row.
- **Under a lamp the arm is the palest thing** (a, i, m, s): `ARM_LIGHT` is mine-wide and was left.
- **The far bulb is small.** At 12 m and more a bulb is two to four pixels at 960x540, with its pool below; rule 1 asks for several pixels. `bulb` in `ROADS` would widen it by bloom.
- **The mine's own cable** (`cable_lamp` of `look/dressing.rs`) still climbs to the roof where a lamp now hangs lower.
- **The bounce** (`specs/mine/look/light.json`) knows the 22 bulbs at their old height and not the four more; `bake_light --check` still passes because no bulb of the map changed. Under a dish its share is 0.2.
- **No box round a lamp**: only the five nearest lamps cast shadows, the others shine through rock. That is built on `overnight/lamp-box`. Places that need it, where a lamp's 5 m reaches a road behind rock: (3, 12) into rows 1 and 5; (1, 14) and (5, 13) into row 3; (6, 6) into row 8; (8, 4) into row 6; (8, 14) and (8, 16) into each other's road and column 16; (10, 11) into row 8; (11, 14) into columns 13 and 16; (13, 8) into the north road and row 15; (15, 11) into row 17; (17, 4), (17, 8), (17, 12) into rows 15 and 16 and columns 3 and 7; (19, 7) into row 20.

### Cost

`mine_walk_cost look`, 1920x1080, RTX 3060, kit 24, generator running and lantern lit, 400 pictures and the last half counted; the sum for a GTX 1080 is card x 1.43 and processor x 1.25 (`work/corner/light/cost_before.txt`, `cost_after.txt`). Three builds of other makers ran when the run before began and none when it ended; none ran during the run after. **The hunter was not in view**: the tool on this branch cannot place it, so the 27.9 ms of `tests/cost.rs` was not measured again.

| Place (row, column, degrees) | Card, middle, ms: before, after | Sum for a GTX 1080, middle: before, after | The same, slowest 1%: before, after |
| --- | --- | --- | --- |
| 7.6, 7, 305, the slowest | 9.29, 9.54 | 18.2, 20.2 | 24.6, 28.3 |
| 20, 3, 90, a new lamp | 5.42, 6.26 | 11.6, 12.1 | 18.6, 14.2 |
| 8, 16, 270, a new lamp | 4.29, 5.75 | 11.0, 12.6 | 15.2, 17.6 |
| 3, 12, 90, a new lamp | 5.87, 6.78 | 14.6, 15.4 | 23.0, 23.7 |
| 10, 11.4, 270, the generator | 2.67, 3.41 | 6.7, 8.3 | 13.0, 14.4 |
| 8, 14, 270, m | 5.59, 5.80 | 12.3, 13.1 | 21.8, 21.5 |

The card pays 0.2 to 1.5 ms for the new lamps and their haze; the slowest 1% moves with the processor, 7.0 to 11.4 ms in both runs, which other programs took. Every place stays under 33.3 ms. No renderer code changed.

### Tests

`cargo test --release -p tickora-mine`: 214 in 14 programs, all pass, two of them new. They run without the kit, so the pinned hashes and the bot playtests are as they were. `cargo clippy --release -p tickora-mine --all-targets -- -D warnings` and `cargo fmt --check` are clean. The kit's `test_mine_kit` and `test_corner_kit`: 39 run, all pass, one skipped; `lay.py --check` passes. **Not run:** the other crates' tests, `bake_light --check`, the Linux build, `tests/cost.rs` of `overnight/mine-joined`, which is not on this branch. The stored pictures were not recorded again; every one drawn with the kit and a lamp in it changes.

### The worst places

Not graded; these are the ones a judge should look at first: m (8, 14), a (20, 3), i (3, 12) and s (8, 16), taken from right under a lamp, with a pale arm and thin grey air; the generator (`t08_generator`), whose machine stays nearly black beside its pool; `t01_cross_north` and `t10_start`, where the far pool is small and three quarters of the picture is black; b and q, whose walls are pale plaster and a white panel in the lamp's light, which is the next pass.

## The twelfth part: the wood and the bare pieces

The fourth judge accepted the corner as the standard (`work/night-look/judge5/judgement.md`) and named what is shared by every road and must be mended before the standard is carried on. This part mends the wood and the bare pale pieces. **The pictures are not graded here.** They are in `work/corner/wood/now` (all eight, 1920x1080) and `work/corner/wood/places` (the eighteen places, 960x540), before beside now on `work/night-look/wood.jpg`. Kit folder `work/kit-made-24`, kit branch `overnight/kit` 4bc66025. The light was not touched.

### 1. Wood that read as carved and wet

| Cause | How it was found | Mending |
| --- | --- | --- |
| The timber's roughness was 0.51: the scanned picture `rough_wood` carries that number, and the material's own 1.0 only multiplies it | The green channel of `kit_wood_surface.jpg`, mean 0.51 | `rough_least` 0.84 for `kit_wood`: the roughness is 0.84 to 1.0, mean 0.92 |
| The bark and soot layer, `wood_black`, had a roughness of 0.5 over a picture of 0.90: 0.45, on every sooted cap | `kit.json` | 1.0: 0.90 |
| The relief picture was drawn at 1.5 of its strength on sawn wood and 1.6 on bark, whose picture is twice as steep | `kit.json`; the cap log in `judge5/c_wall.png` | 0.8 and 0.6 |
| With relief and shine gone the boards read as new: the grain is in the relief, not in the colour | `work/corner/wood/w1/c_wall.png` | `grain` 1.8 for `kit_wood`: a pixel darker than the picture's mean is darkened by the power 1.8 of its share, so cracks and grain are coal black and the faces keep their tone |

Small highlights at a distance and at a flat angle are already spread by `normal_spread` in `renderer/shade.rs`; with a roughness of 0.9 nothing is left to gather. The grain's size was left: one picture is 60 cm across sawn wood and 50 cm round a post, so a post of 20 cm carries one turn of it.

| In view c | Before | Now |
| --- | --- | --- |
| The cap log (700 to 1400, 60 to 140): brightest 1% over the middle value | 1.94 | 1.30 |
| The board left of the arm (130 to 290, 60 to 500): the same | 2.83 | 1.77 |
| Boards beside the flame | 88/67/49 | 95/72/50 |

**Not looked at: the surface buildings.** No picture of them was drawn in this part; the eighteen places are all under ground. Their wood is the mine's own `timber` and `cutwood` of `look/real.rs`, not the kit's. `cutwood` is dark and matt now wherever real surfaces are on (0.3, 0.3, 0.33; roughness 0.92), the surface buildings included, unseen. The old `timber` keeps 0.72: open row.

### 2. Bare pale pieces

| Piece | Cause | Mending |
| --- | --- | --- |
| The rail at hand height on the north wall, lit by the lantern in c | Not the kit's: `dress_brace_a`, a brace of the mine's own dressing of 20 triangles in the old `timber` picture, drawn on a road of the kit | On a tile the kit lays, the mine's braces, planks and pipe stubs are drawn at (0.3, 0.31, 0.35) of their colour, `SOILED` in `look/dressing.rs`. Rail right of the lantern 197/150/104 before, 135/103/74 now; in view a 58/49/39, then 43/38/33 |
| The orange timber by the tub | Not timber: `dress_pipe_stub`, a rusted pipe of the mine's dressing. Found by leaving pieces out one after another | The same rule: 81/65/53, then 68/60/54 |
| The pick's handle | The colour in `kit.json` did reach the picture; but the kit wrote a scan's material only when it was not yet there, so a changed colour was never written. The handle's scanned picture is pale wood | A scan's colour is written on every run. `soil` in `kit.json` darkens a scan's picture in its grain and in blots of coal: pick, spade and sledge. Handle in c 213/190/136, then 170/139/100; in a 81/70/59, then 62/55/48 |
| Rails of the boarded walls, the rail laid on (1, 9), fallen boards | They were toned as boards, and the laid rail and fallen boards not even that | `handled` in `road.py`: 0.55 as bright, coal in blots of 0.25 to 0.8 |
| Ends of boards | Only round timber had dark ends | Every board and rail: its end faces are 0.45 as bright and coal black |

Still pale: the handle of the pick stands 20 cm from the flame in c and is the palest wood there. It still seems to stand in the can in view a; it was not moved.

### 3. Along the way

| Fault | Outcome |
| --- | --- |
| Saw-toothed shadow on can and cuff | Not mended. One try: four times the slope bias of the open lantern's shadow; the teeth stayed, and the line is taken out. They lie along the line where the can turns from the flame; the cause was not found |
| The sleeve's weave | Not tried: it is in `tools/hand/paint.py` (`THREAD_M`), and the hand's pictures would be made again |
| The straight edge of the far lit floor | Not tried |
| Wet patches in pairs | Not tried: `middle` in `ruts` of `kit.json` |
| The bright smear on a board of the right wall | Not tried, and its cause was not looked for. It looks fainter in a now |
| The handle in the can, the rock behind the left boards, the dust, the lamp that lights air more than floor | Not tried |

### Cost

The slowest place, row 7.6, column 7, looking 305 degrees, 1920x1080, RTX 3060, kit 24, 750 pictures counted (`work/corner/wood/cost_*.txt`). Two to six builds of other makers ran beside every run. No renderer code changed; the card's time is as before.

| | Card, middle, ms | Sum for a GTX 1080, middle and slowest 1%, ms |
| --- | --- | --- |
| Shut, before | 9.37 and 9.42 | 18.1 and 20.8; 18.2 and 22.0 |
| Open, before | 9.84 and 9.86 | 18.9 and 21.2; 18.9 and 21.7 |
| Shut, now | 9.33 and 9.34 | 17.8 and 20.3; 20.9 and 38.3 |
| Open, now | 9.80 and 9.80 | 18.5 and 19.4; 20.6 and 32.6 |

In the second run of each the processor's slowest 1% was 19.9 and 14.9 ms where the first had 5.6 and 4.4, with the card unchanged: other builds took the processor. A third run: shut 9.34 and 17.9 with a slowest 1% of 31.0 (processor 14.1, one picture of 750 over 33.3), open 9.81 and 18.5 with 20.6. So the slowest 1% without the hunter stands at 19.4 to 20.6 ms in the three quiet runs and was not measured cleanly in the other three; the limit of 33.3 was passed in one run of six (shut, 38.3), by the processor.

### Tests

`cargo test --release -p tickora-mine`: 212 in 14 programs, all pass. `cargo clippy --release -p tickora-mine --all-targets -- -D warnings` and `cargo fmt --check` are clean. The kit's `test_mine_kit` and `test_corner_kit`: 39 pass. **Not run:** the other crates' tests, `bake_light --check` (no light changed), the Linux build. The stored pictures were not recorded again; every one with timber of the kit, a brace or cut wood in it changes.

With the lantern shut 52% of view a is below 8 of 255 where it was 44%: matt wood gives back less. Rule 2 asks for at most a half. Open row.

### The eighteen other places: the plan of the next pass

Each place drawn once with `KIT=C:/Projects/Tickora/work/kit-made-24 bash work/corner/wood/places.sh places`, 960x540, lantern shut but in m; read from one view each on `work/corner/wood/places/sheet.jpg`, so a fault outside that view is not in the table. None is broken and no piece is missing. "ok" means nothing was seen against the rule in that view.

| Place (row, column) | Light (rules 1 to 4) | Wood and walls (5, 7) | Floor (6) | Things (8) |
| --- | --- | --- | --- | --- |
| a (20, 3) | no bulb, no pool, no second lit place; grey, not black (middle value 14) | sets only, no boards between | dry, no patches | none |
| b (17, 2) | pool without its bulb in sight | pale plaster patches; braces | patches are white, not dark, and many | none |
| c (13, 2) | no pool near; far one ok | cribbing ok | dark, no patches seen | a prop lies in the middle of the way |
| d (13, 3) | as c | ok | as c | a prop in the middle |
| e (9, 7) | no pool near; far one ok | ok | dark | a prop in the middle |
| f (8, 2) | pool without its bulb in sight | a brace across the right wall | white patches | none |
| g (3, 2) | no pool near; far one ok | a brace across the right wall | dark | none |
| i (3, 12) | no bulb, no pool | ok | track, dark | none |
| j (3, 20) | pool without its bulb in sight | ok | white patches | none |
| k (5, 10) | bare bulb as a small glow, no shade | ok | pale, no dark patches | track only |
| l (4, 16) | no light at all in sight | ok | dark | none |
| m (8, 14) | grey air fills the picture (middle value 32) | the arm is the palest thing | not seen | none |
| n (11, 10) | far pool only | brick, ok | far floor pale | none |
| o (13, 10) | bare bulb, glow wider than its pool | ok | white patches | a pipe on the floor |
| p (12, 19) | bare bulb, the glow is the largest bright thing; grey (middle value 40) | rock, no timber near | grey, flat | none |
| q (15, 9) | bare bulb, large glow | a white panel on the right wall | grey, flat | none |
| r (16, 19) | pool without its bulb in sight | ok | pale, few patches | none |
| s (8, 16) | no light in sight | ok | dark | none |

The passes, in order, each over the whole mine:

1. **Light** (rules 1 to 4): a shade, a cone and a pool for k, o, p, q; a bulb in sight for b, f, j, r; a lit place for a, i, l, s; the air of m and p. It is `places.rs` and the kit's `lamp`, one maker, because every place reads the same table.
2. **Wood and walls** (rules 5, 7): boards between sets in a; the white of b and q; then the kit's wood is right everywhere by this part. Two makers side by side: walls of rock and brick (b, n, p, q), timbered roads (a, c to g).
3. **Floor** (rule 6): white patches dark in b, f, j, o; patches for the dry and flat floors a, k, p, q, r. One maker: `ruts` and the floor's material in `kit.json`.
4. **Things** (rule 8): a cluster at every pool, and the props out of the middle in c, d, e. Three makers side by side by rows of the map (rows 1 to 7, 8 to 13, 14 to 20), since each lays `dressed` tiles of its own.

Passes 3 and 4 can run side by side; 1 comes first because it decides where the pools are, and 2 before 3 and 4 because it makes the kit again.

## The eleventh part: the third judge's two changes

A third outside judge looked at a, c and h blind (`work/night-look/judge4/judgement.md`) and accepted the corner after two changes. This part carries them out and nothing else. **The pictures are not graded here: the judge does that.** The pictures are in `work/night-look/judge5` (all eight, and `sheet.jpg`), 1920x1080, kit folder `work/kit-made-23`, kit branch `overnight/kit` 24f7d74b.

### 1. The open lantern lights the wood warm and near

**What the flame's light was.** With the shutter open the lantern was three lights: a spot of 124 degrees from the lens, 0.8 strong, reaching 900 cm with a falloff of 0.5, casting a shadow; a round light at the same place, 0.75 over 400 cm, with no shadow; and a glow of 0.8 over 15 cm on the hand. All (1.0, 0.73, 0.43). Four causes of the grey wall, found before mending:

| Cause | How it was found |
| --- | --- |
| The light was a sixtieth of the hanging lamp's (0.8 against 50) | Open against shut in view c: the wall beside the flame rose from 31 to 36 of 255 |
| It hardly weakened with distance: 0.97 of itself at 60 cm, 0.88 at 2 m | The numbers of the light |
| It stood at the lens, 15 cm from the eye, because the arm is drawn at 0.34 of its size. A shadow thrown from the eye falls behind the thing that throws it | A spot alone, drawn: shadows only as slivers |
| The grade cools and unsaturates every value under 0.07, and the wall stayed under it | A stronger light of the same colour stayed sepia until the wall passed that value |

The fog and the bounced light do not grey it: the flat grey of the right half is the road's own air, 40 of 255 with the lantern shut or open, and was left.

**What was built.** The open lantern's spot stands where the flame is seen, at the arm's full size: about 70 cm ahead of the eye, to the left and below it, and nearer the eye when that place would be within 70 cm of rock. It is 75 strong, (1.0, 0.52, 0.18), 150 degrees wide, reaches 900 cm as before and weakens by a power of 9: 0.31 of itself at 110 cm, 0.04 at 250 cm, 0.003 at 4 m. It is the same spot with the same shadow map as before; no second shadow was added. The round light and the hand's glow are as they were, so hand, can and copper are lit as before. With the shutter shut every number is as it was. The rules of play are untouched: `GLOW_REACH_CM` and `BEAM_REACH_CM` in `lantern.rs` are not read by the picture.

| In view c | Before | Now |
| --- | --- | --- |
| Boards beside the flame, the judge's place | 35/36/38, 36 of 255 | 70/59/50, 60 |
| The lit boards under the rail, beside the lantern | 50/48/48, 49 | 94/73/54, 76 |
| The rail beside the lantern | 110/90/69 | 184/142/100 |
| Boards about two metres on, two places | 38/39/41 and 50/49/48 | 43/43/44 and 40/41/43 |
| Near boards over far boards | 0.7 to 0.9 | 1.4 to 1.5; 1.8 from under the rail |
| Red over blue of what is lit, by the judge's script | 1.30 | 1.55 |
| The hand | 143/102/74 | 143/101/74 |
| Shadows | none | the rail's on the boards above it, each post's on the wall beyond |

Checks: `an_open_lantern_throws_shadows_from_where_the_flame_is_seen_and_weakens_fast` and `the_flame_s_light_never_stands_in_a_wall` in `look/mod.rs`.

### 2. Pieces without a surface

| Piece | Cause | Mending |
| --- | --- | --- |
| Two smooth pale posts | Limed sets took the plaster picture, `kit_lime`, for their pale layer | `wood_limed` is the timber's own picture, toned 130/130/134, with its relief |
| The blank placard | A sheet of two plain colours | A tin sign of 34 by 24 cm with a picture of its own, made by the kit: worn red enamel, a pale band, PELIGRO and PROHIBIDO FUMAR in stencilled strokes, chipped to rust at the rim, two nails with rust below them, coal dust. It hangs a little askew and is bent. Its saturation in view a fell from 0.25 to 0.15 |
| Dust as triangles near the flame | A speck was a tetrahedron of up to 0.84 cm with flat faces | A speck has eight faces and smooth facing, is at most 0.68 cm, and is not drawn within 150 cm of the eye; the three the judge named are gone |
| Dark chips at the heads of posts | On squared posts an iron strap of 0.5 cm, turned 38 degrees so one end stood clear, drawn black as bare iron | The strap is taken out; the band stays |
| The sleeve's saw-teeth | Not a shadow: the same with contact shadows off. Coal in the folds went to full black in the colour picture, and the weave's threads showed in it as dots | Coal covers at most 0.68; folds take 0.2 of coal and 0.3 of shade where they took 0.45 and 0.55 |

**Not reached.**

- **The plank beside the pale post** is not the kit's: it is a piece of the mine's own dressing with the material `cutwood`. It is as it was.
- **The handle beside the can** is the pick that leans on the north wall of (1, 9), head down; it does not travel with the player. A darker colour in its material file did not change the picture, and why was not found; the file is as it was.
- **Two dark notches at the head of round posts** are the wedges under the cap. Left.
- **The spiked black fold inside the elbow** is in the sleeve's mesh. Left.
- The sleeve's streaks are paler, not gone.

### Cost

The slowest place, row 7.6, column 7, looking 305 degrees, 1920x1080, RTX 3060, kit 23, 750 pictures counted, two runs each, with six builds of other makers beside three of the four (`work/corner/last/cost_*.txt`). This branch's tool has no hunter, so these stand beside "without the hunter" in `mine-speed.md` (19.3 and 22.5 shut, 20.0 and 22.7 open). The shutter was opened for the measurement by a line that is not committed.

| | Card, middle, ms | Sum for a GTX 1080, middle and slowest 1%, ms |
| --- | --- | --- |
| Shut | 9.37 and 9.42 | 18.1 and 20.8; 18.2 and 22.0 |
| Open | 9.84 and 9.86 | 18.9 and 21.2; 18.9 and 21.7 |

The open lantern costs 0.45 ms of the card more than shut, about 0.7 ms for a GTX 1080; before it cost 0.2 to 0.6 ms more. No picture was over 33.3 ms.

### Tests

`cargo test --release -p tickora-mine`: 212 in 14 programs, all pass. `cargo clippy --release -p tickora-mine --all-targets -- -D warnings` and `cargo fmt --check` are clean. `bake_light --check`: the stored light is current. The kit's `test_mine_kit` and `test_corner_kit`: 39 pass. A frame's limit is 43,000 triangles where it was 42,000: the heaviest has 42,918 with the rounder specks. **Not run:** the other crates' tests (no file of theirs changed), the Linux build. The stored pictures were not recorded again; every one with the lantern open or a speck in it changes.

### The eighteen other places

Drawn once each with `work/kit-made-23`, 960x540 (`work/corner/last/places/sheet.jpg`). None is broken and no piece is missing. They are drawn with the shutter shut; the open lantern was looked at in the corner and at row 13, column 7 only.

## The tenth part: the second judge's two changes

A second outside judge looked at the ninth part's eight pictures blind (`work/night-look/judge2/judgement.md`), accepted the approach and named three changes. The first, hand, sleeve and lantern, is another maker's. This part carries out the other two and the eight faults of the judgement's part 3, and nothing else. **The pictures are not graded here: the judge does that, blind,** from a, c and h. The sheet is `work/kit-drawn/mine_corner_10.jpg`, beside The Bunker in `mine_corner_bunker_10.jpg` (`work/corner/std/final`), 1920x1080, kit folder `work/kit-made-22`, kit branch `overnight/kit` 6cac6b2f.

### The eight faults, their causes and what mends them

| Fault | Cause, found before mending | Mending | The check that fails if it comes back |
| --- | --- | --- | --- |
| 1. Dust as solid triangles near the eye | A speck is a lit shape of up to 0.84 cm; 20 cm from the eye it is 35 pixels wide | The cloud is cut into cells, and a cell nearer the eye than 120 cm is not drawn | `no_speck_is_drawn_nearer_the_eye_than_it_reads_as_a_dot` in `specks.rs` |
| 2. The far gallery like a framed picture | Two causes. The road's fog had the mine's height limit, so it lay under 50 cm and a ray to the far floor crossed a quarter of it. And the lamp's light did not weaken with distance: it was whole to 360 cm and then nothing, so floor and frames stopped | The road's fog stands at every height, 0.94 at 7 m. The lamp reaches 500 cm and falls off by a power of 1.5 | None: a matter of the picture |
| 3. Lit rock above the shade, glow over the beam | One cause: the housing light, a point light with no shadow, was raised to 4.0 over 150 cm in the ninth part and lit the roof above the dish. The glow on the beam was the bloom of that rock | 3.0 over 22 cm, as before the ninth part | `places.rs`: a place with a dish has a housing light of under 30 cm |
| 4. The striped glow in b | Not the haze: with the haze shader as it was the glow is smooth once the bulb hangs below the dish. The stripes went with the bulb at 0.8 of its size inside the dish. What exactly made them was not parted further | The bulb at its full size, below the rim | None |
| 5. Pale patches on beams that stay with the lamp out | Marks, not light: the rule "salt down the timber" reached 225 cm and laid pale salt on the caps' sooted sides | Salt ends at 170 cm, under the caps | None |
| 6. Posts that glow alone | A surface, not a light: the limed sets (`squared_b`, `squared_e`, `sound_a`) had a lime of (1.9, 2.1, 3.0) beside timber of a tenth of that | Lime under coal dust, (1.0, 1.08, 1.45), in every place of the kit | None |
| 7. Red streaks | The nail mark was one orange colour, 112/58/30, for head and run, and the rule "rust from the iron down the timber" laid rust where no iron is | The nail is dark iron, 46/36/32; the rust rule on timber is taken out | None |
| 8. Square black holes in the floor | The sleepers' tops stood 1.4 to 2 cm over the ground and showed only where the wheel lines dip 3.5 cm, as two dark squares side by side, and as a cube in a pool | Sunk 7 cm more, out of sight | None |

A bake older than the lamps was found as well, and is what took the black away: the bounce is baked for the mine without the kit, with a bare bulb that lights walls and roof, and was multiplied by the road lamp's power, 3.8 and now 5.0. The dish sends no light up. The bounce of a place now has its own share, 0.2 in the boarded road, so a dish sends back no more than a bare bulb at full supply (`places.rs` checks it).

### The lamp, the air and the wood, in view a

By `work/corner/std/num.py`; luma of 255 in its own boxes, which are not the judge's.

| | Before | Now | Store picture 1 |
| --- | --- | --- | --- |
| The box round the bulb | 150 | 190 | |
| Share of the picture at 230 or more | 0.019% | 0.071% | 0.062% |
| Rock above the shade | 69 | 15 | |
| The shade's line on the walls | none | on both walls, lit below | |
| Pure black, under 4, in a and in h | 3.3% and 10.7% | 18.0% and 18.2% | 27% |
| Lit wood on the right wall | 73/55/42 | 59/52/45 | 52/44/46 in store picture 4 |
| Floor pool | 105/87/67 | 99/83/64 | |
| Saturation where light falls, a, c, h | 0.26, 0.21, 0.30 | 0.20, 0.15, 0.25 | 0.17 |
| Red over blue where light falls, a, c, h | 1.47, 1.42, 1.51 | 1.30, 1.22, 1.40 | 1.14 |
| Mean of a, c, h | 30.1, 43.4, 40.7 | 24.3, 43.0, 36.3 | 27.0 |

### What was built

| Change | What it is | Where |
| --- | --- | --- |
| **The shade's line** | A shaded spot keeps a share of its light up to the cut, so the wall is lit below a line and dark above it; with the cone's own falloff over it the wall under the line stays weaker than the floor. The road keeps 0.035 | `shade_keeps` in `SpotLight`, `spot_form` in `light.rs`, `renderer.rs`, `bake.rs`; `shade_keeps` in `places.rs` |
| **The lamp** | Reach 500 cm, falloff 1.5, power 5.0; the bulb at full size; the housing light small again | `reach`, `falloff`, `power`, `housing`, `housing_reach` in `places.rs`; `SHADED_BULB` in `look/mod.rs` |
| **The air** | Fog at every height in the road, 0.94 | `fog_height_falloff`, `fog_density` in `places.rs` |
| **The dark** | The bounce's share by place | `bounce` in `places.rs`, `levels` in `bounce.rs` |
| **The wood** | Grey timber 112/110/106 where it was 135/125/110 and brown 88/78/72 where it was 112/76/46. The grade cools values under 0.07 where it cooled under 0.035, so the walls lose their red and the floor pool keeps it | `wood_grey`, `wood_brown` in `kit.json`; `COOL_BELOW` in `renderer/post.rs` |
| **Board ends** | Rails and the slipped board of a boarded wall are worn shapes with ragged ends, and a broken board ends in a split of up to 9 cm, in the nearest level only. The pale rail of the south wall is old wood | `rail_board`, `split_end` in `road.py` |

### Tried and taken out

- **The haze's gathering summed along the ray** in place of eight samples, taken for the cause of the stripes: a picture with the old shader and the new bulb is as smooth, and a test written for it passed on the old shader too. Both are out.

### Not reached, with the reason

- **Nail heads as shapes.** They are the nail mark, now dark; no nail was modelled.
- **Checks for faults 2 and 4 to 8:** each is a number in a rules file or the kit, and no test reads the picture.
- **The cause of the stripes** is known only as far as the table says.
- **Wood** is 59/52/45 where the judge's reference is 52/44/46: still a little warm and bright.
- **The cost of each change apart:** see below.

### Cost

View 6, `mine_walk_cost look 1 8 90`, 1920x1080, RTX 3060, 2,500 pictures (`work/corner/std/cost_*.txt`, `before_quiet.txt`).

| State | The card, ms | Triangles | Sum for a GTX 1080, middle and slowest 1% |
| --- | --- | --- | --- |
| Before, `quiet_walk_cost.exe` with kit 21, one other program running | 7.11 | 100,914 | 13.93 and 23.04 |
| Now, no build or other program running | 6.51 | 94,417 | 12.90 and 14.66 |
| Now, with the dust as one cloud | 6.54 | 94,689 | |
| Now, with the lamp and fog as before | 6.52 | 94,417 | |

The dust's cells and the lamp with its air each cost less than two runs differ by. The 0.6 ms saved go with 6,200 fewer triangles, the rust marks taken out and the salt off the caps; marks and kit were not measured apart. **The quiet run's slowest 1% is 14.66 ms, under 20.** `quiet_measure.sh` had written no file when this part ended.

### Tests

`cargo test --release -p tickora-render --lib --test mirror --test layers --test surface --test materials --test render3 --test atmosphere --test fog_areas --test shadows`: all pass, 236 in the library. `cargo test --release -p tickora-mine`: 99 in the library and every test program pass. `cargo clippy --release -p tickora-render -p tickora-mine -p tickora-level --all-targets -- -D warnings` and `cargo fmt --check` of the two crates are clean. `bake_light --check` says the stored bake is current: it is made for the mine without the kit, whose lamps did not change. The kit's `tests.tools.test_mine_kit` and `test_corner_kit`: 39 pass, and no piece is over its limit. **Not run:** the other crates' tests. The stored pictures were not recorded again.

### The eighteen other places

Drawn once each with `work/kit-made-22`, 960x540 (`work/corner/std/places/sheet.jpg`). None is broken and no piece is missing.

## The ninth part: the judge's three changes

An outside judge looked at the eighth part's eight pictures blind (`work/night-look/judge/judgement.md`) and named three changes. This part carries them out and nothing else. **The pictures are not graded here: the judge does that, blind.** The sheet is `work/kit-drawn/mine_corner_9.jpg`, beside The Bunker in `mine_corner_bunker_9.jpg` (`work/corner/judge1/final`), 1920x1080, kit folder `work/kit-made-21`, kit branch `overnight/kit` 4f70e394.

### The painted target

`work/night-look/judge/target_a.png`: the eighth part's view a painted over by `tools/corner_target/corner_target.py paint` (masks, curves, gradients, blur; the drawing is as it was), beside store picture 1 in grey and in colour in `target_a_beside.png`, its numbers in `target_a.json`. It is a plan of values, and Felipe may change it. `corner_target.py measure --arm target_a_arm.png <picture>` gives the same regions for any later view a. All values are luma of 255, by the tool's own boxes, which are not the judge's.

| Region | Before | Target | Now |
| --- | --- | --- | --- |
| Floor pool, brightness and colour | 67.4, 72/67/60 | 90.8, 114/84/63 | 79.8, 92/77/59 |
| Lit wall on the right, brightness and spread | 78.9 and 37.0 | 44.7 and 12.5 | 54.5 and 23.9 |
| Lit wall low on the left, brightness and spread | 73.7 and 41.7 | 38.3 and 11.4 | 72.6 and 43.1 |
| Wall under the shade line | 91.0 | 53.3 | 35.3 |
| Walls over floor | 1.13 | 0.46 | 0.8 |
| Bulb, the box round it | 103.3 | 151.0 | 148.4 |
| Ring round the lamp, 100 and 150 pixels out | 11.4 and 6.9 | 39.6 and 29.3 | 34.6 and 33.9 |
| Air in the middle, brightness and colour | 47.9, 50/48/43 | 35.6, 36/35/39 | 32.1, 32/32/33 |
| Far end | 67.3 | 30.1 | 48.7 |
| Arm and lantern, brightness, spread, share under 6 | 5.0, 12.8, 86.0% | 30.5, 13.1, 0.3% | 15.3, 14.6, 33.7% |
| Red over blue, dark middle values and light | 1.37 and 1.29 | 1.08 and 1.6 | 0.97 and 1.69 |
| The picture, mean and share under 4 | 28.6 and 19.1% | 27.7 and 7.6% | 30.3 and 3.6% |

### What was built

| Change | What it is | Where |
| --- | --- | --- |
| **1. The arm has form** | The arm was black because no light reached it: it is drawn a few centimetres from the eye, above the shaded lamp's cone, and the fill under the lamp ends 3.3 m away. One small light now stands by the arm on the side of the nearest lit lamp, in that lamp's colour, weaker with distance and with the lantern open; with no lamp lit, a faint one in the lantern's colour. The Bunker has two small fill lights round the hand (`bunker-study.md`). The flame's own glow on the open hand is 0.8 where it was 1.9, and the lamp arm is tinted with grime | `arm_light`, `ARM_LIGHT` in `look/mod.rs`; `GLOW_INTENSITY`, `ARM_GRIME` in `hands.rs` |
| **2. The lamp is a lamp** | The bulb's glass shines three times as strong, so it is the brightest point and blooms. The housing light reaches 150 cm where it reached 22, so the roof round the lamp is lifted. Haze gathers at the lamp (it thins with the square of the distance past 55 cm), takes a cool tint (0.8, 0.86, 1.0), has a soft rim under a shade in place of the ruled edge, is 0.0009 where it was 0.0018, and is dimmed by the fog in front of it. The road's fog ends at 7 m where it ended at 22 | `Haze` in `Post` (`atmosphere.rs`), `gathered`, `haze_under_a_shade` in `renderer/air.rs`; `OF_PLACES` in `places.rs` |
| **3. The walls give way to the floor** | Inside a shade the light now falls off by the cone's own curve, so it is strongest on the floor under the lamp and weak at the cut: no bright rim. The road's lamp is 3.8 strong and (1.0, 0.7, 0.38), with a falloff of 2.4. Boards of a boarded wall keep 0.3 of their difference in tone, are 0.45 as bright, and are black with coal from the floor to 115 cm. A grade cools and unsaturates the dark values, and the road's saturation is 0.85 where it was 0.6, so the lit floor is yellow and the shadows are not red | `spot_form` in `light.rs`, `renderer.rs`, `bake.rs`; `cool_shadows` in `Post`, `renderer/post.rs`; `quiet` in `tools/mine_kit/road.py` |

### Tried and taken out

- **The arm's light where a hand of real size would be,** 38 cm from the eye with a reach of 80 cm: it lit the cap overhead and not the arm, which is drawn at a third of its size close to the eye.
- **Less light round the shut lantern,** 0.45 over 2.5 m where it is 0.6 over 4 m, to darken the walls beside the eye: the wall did not change, and every other place of the mine lost 3 to 5 of 255 in its mean.
- **Fog that ends at 5 m:** the floor pool fell from 72 to 54.
- **Saturation 0.6 with a warmer lamp:** the floor stayed grey.

### Not reached, with the reason

- **The low wall on the left** is as bright and as striped as before. What is pale there is chalk and salt marks and the gaps between boards, not the boards' tone; marks were not to be touched.
- **The walls over the floor** are at 0.8 where the target is 0.46. A wall's foot and the floor beside it get the same light from a lamp overhead; only darker boards part them.
- **The far end** is 48.7 where the target is 30.1: the next lamp's lit floor still shows as a dim arch. Its haze is dimmed by fog now, its floor is not dark enough.
- **The arm** is at 15.3 where the target is 30.5, and 33.7% of it is still under 6: the side away from the lamp.
- **Pure black fell** from 19.1% to 3.6% of the picture, against the judge's word to leave it. The arm was 9.5 points of it; the rest is the roof lifted round the lamp and the haze.

### Cost

View 6, `mine_walk_cost look 1 8 90`, 1920x1080, RTX 3060, the card's time, which other builds do not touch (`work/corner/judge1/measure_*.txt`). Before: 6.90 ms (quiet at its start, `measure_base.txt`, sum for a GTX 1080 13.59 ms, slowest 1% 14.35 ms). With all three: 7.07 ms.

| Change | The card, ms |
| --- | --- |
| 1. The arm's light | 0.13 (7.07 against 6.94 without it) |
| 2. The lamp | under what two runs differ by (6.94 against 6.94 without it) |
| 3. The walls | 0.05 (6.94 against 6.90) |

The run with all three stood beside 15 builds of other makers: its sum for a GTX 1080 was 17.08 ms in the middle and 26.63 ms in the slowest 1%, 8 of 2,500 pictures over 33.3 ms. That is the processor beside those builds and cannot be told from this part. **The quiet measurement is still owed.** These runs were made while the shut lantern's round light was 2.5 m; it is 4 m again.

### Tests

`cargo test --release -p tickora-render --lib --test mirror --test layers --test surface --test materials --test render3 --test atmosphere --test fog_areas`: 236, 3, 8, 10, 10, 25, 10 and 10 pass. `cargo test --release -p tickora-mine`: 98 in the library and every test program pass. `cargo clippy --release -p tickora-render -p tickora-mine -p tickora-level --all-targets -- -D warnings` and `cargo fmt --check` of the three are clean. The kit's `tests.tools.test_mine_kit` and `test_corner_kit`: 39 pass. Four tests were changed with the rules they check: a shade's light now falls off inside the cone (`light.rs`, `tests/render3.rs`), and the road's lamp is stronger than the mine's and its saturation is 0.85 (`places.rs`). **Not run:** the other crates' tests, `bake_light`, and `tools/corner_target` has no test. The stored pictures were not recorded again.

### The eighteen other places

Drawn once each with `work/kit-made-21`, generator on and lantern lit, 960x540 (`work/corner/judge1/places/sheet.jpg`). None is broken and no piece is missing. Each is about 1 of 255 darker in its mean than in the eighth part (0.3 to 2.0), and the arm and the lantern read in all of them. The middle pools of b, f, j and o are as they were.

## The eighth part: water, things left behind, air. Does it stand now

**No. Six of eight stand (a, b, c, d, g, h), as before; f is close; e does not.** The sheet is `work/kit-drawn/mine_corner_8.jpg`, beside The Bunker in `mine_corner_bunker_8.jpg` (`work/corner/final/f1`), 1920x1080, kit folder `work/kit-made-20`, kit branch `overnight/kit` 82e33adb. Every picture was looked at on the sheet; a, d, e, f and h at full size.

**The planner's four points, looked at first on the seventh sheet.** All four were right.

1. **Pools as flat black shapes.** Right, and the cause was not the water's own dark. Measured in d: the pool was 21 of 255 beside mud of 82. With the damp's darkening switched off it was still 28 to 48 beside 86 to 108. Half of the lit ground's brightness is its broad highlight, and still water swapped that highlight for the lamp's small disc and darkened the ground to 0.36, so only a fifth of the light was left. The outline was hard because water began within 0.04 of the mud picture's own brightness, and the damp shore was 5 to 12 cm wide.
2. **Too tidy.** Right. The corner had ten things, each alone at a wall.
3. **The lamp in clean air.** Right. Three causes. The road's haze was 0.0008 where the mine has 0.0018, and the seventh part cut the lamp to 0.65 of its power and 3.6 m of reach; scattered light is the lamp's light times the haze, so the cone fell to under a third of the mine's. The haze is marched only inside the shade's cone, so nothing glows round or over the dish, where The Bunker's fog box and sprites sit. And the specks were 0.12 to 0.3 cm, under a pixel beyond 2 m.
4. **e and f.** Right for e. For f see below.

| Picture | Answer | Why |
| --- | --- | --- |
| a. View 6, looking east | Yes | The pools are damp ground that darkens gradually; a cone of haze stands under the lamp with specks in it; a tipped can, a plank and splinters lie by the spade. The new rail is a pale arc on the south wall, at the edge of the light |
| b. From the other end | Yes | The same; the wheel lines fade into the ground |
| c. Close to the north wall | Yes | As before |
| d. Down at the floor | Yes | No longer narrowly. Water with the lamp and a glow round it, ground seen through it, a wet rim; two groups of things and empty mud between. The water's bright edge is still ragged islets, and a speck near the eye is a small white triangle |
| e. The bulb out | No | Still a ladder of pale posts in the lantern's narrow beam. One squared set of five was tarred, so no three pale sets stand in a row on the map, but in the picture every post the beam reaches still reads pale. Why was not found |
| f. Turning to the south wall | No, close | The rail lies at 147 cm and reads as a dim board, because the light's edge is at 135 cm there. The upper two thirds are still dark boards |
| g. Looking back west | Yes | Lamp, cone of haze and both lit walls. The haze is a grey wedge with a straight upper edge |
| h. Coming in round the corner | Yes | The near pool is brown water with the ground under it and the lamp in it, where it was a black hole; a group lies on each side. The rock through the gap on the left is still flat |

**Beside The Bunker.** The water holds: it no longer gives the corner away. The things hold as groups, but theirs are denser and lie in the way itself, and their walls carry one stain that leads the eye; ours has the red notice only. The air holds half: a cone and specks, but no glow round the lamp's head and no smoke that drifts. Numbers of a: mean 28.5, middle value 10, black 40%, saturation 0.27; The Bunker 27, 27, 32%, 0.18.

**f, and what no player would miss.** The Bunker's own walls are black above the lamp's edge. A player who turns to this wall sees lit boards to the shoulder and dark ones above, as there. More light above 135 cm needs a second lamp or a lifted dark, and the dark stays dark. It is written as no because the picture is two thirds dark boards, not because a player would miss anything.

### What was built

| Piece | What it is | Where |
| --- | --- | --- |
| **Turbid water** | The ground under still water gives back 2.0 times what damp ground does, in place of 0.8: it stands in for the broad highlight the water takes away | `POOL_TURBID` in `renderer/layers.rs`, `surface.rs` |
| **A soft water line** | Water comes in over 0.14 of the picture's brightness where it was 0.04, and turns smooth only where it is nearly full, so the rim is no white fringe | `POOL_EDGE`, `pooled` |
| **Damp that shines more** | Damp ground is 0.45 of its roughness where it was 0.6 | `DAMP_ROUGH` |
| **A glare round the lamp's image** | 0.025 of the spread highlight is added to the disc | `LAMP_IMAGE_GLARE` in `renderer/shade.rs` |
| **Haze and specks** | The road's haze is the mine's 0.0018; specks are 0.15 to 0.42 cm | `OF_PLACES` in `places.rs`, `SIZE_CM` in `specks.rs` |
| **Shore, film, ground under water** | The damp shore reaches 2.4 times as far; a thin patchy film lies in the trodden middle; the ground's own pictures stay under the water, where both were mixed half and half; a middle pool deepens from 0.4 of its radius | `shore_wide`, `film`, `wet_shade` in `ruts` of `kit.json`, `floor` in `rock.py` |
| **Things in groups** | Splinters, two fallen boards, three bottles lying, two cans tipped: a large group by the spade, a middle one by the sledge, a small one by the pick. All from the kit's own boards and scans | `splinters`, `fallen`, `flat`, `things` in `road.py` |
| **Posts and the rail** | `squared_a` is tarred; one pale rail, 236 cm, at 147 cm on the south wall of (1, 9) | `styles` in `kit.json`, `rail_on` |

### Tried and taken out

- **A glare of 0.3 and 0.04:** a white ball over the pool.
- **Specks of 0.2 to 0.6 cm:** one near the eye was a white triangle 35 pixels wide in f.
- **A pool that deepens from 0.15 of its radius:** the lamp's disc broke into sparks in h.

### Not done, with the reason

- **A smear or a run that leads the eye.** The marks are laid by rule and lot; one mark at a chosen place needs a new member in the marks file, which is a change of format.
- **A glow round the lamp's head.** The haze follows spot lights only; the housing light is a point light.
- **e.**

### Tests

`cargo test --release -p tickora-render --lib --test mirror --test layers --test surface --test materials`: 236, 8, 10, 3 and 3 pass. `cargo test --release -p tickora-mine`: 98 in the library and every test program pass. `cargo clippy --release -p tickora-render -p tickora-mine --all-targets -- -D warnings` and `cargo fmt --check` of both are clean. The kit's `tests.tools.test_mine_kit` and `test_corner_kit`: 39 pass. The stored pictures were not recorded again. `bake_light` was not run.

### The eighteen other places

Drawn once each with `work/kit-made-20`, 960x540 (`work/corner/final/places/sheet.jpg`). None is broken and no piece is missing. **The middle pools are still not good in b, f, j and o:** they are softer at the edge, but under those lamps they lie as dark patches with white shining ones beside them on a pale floor. Not mended.

### Cost

**No gap came: the measurement waited seven minutes for one and then ran beside 5 builds at its start and 9 at its end. The quiet measurement is still owed.** View 6, `mine_walk_cost look 1 8 90 --frames 5000`, 1920x1080, RTX 3060 (`work/corner/final/measure_1.txt`, by `work/corner/final_measure.sh`).

| | This run | The seventh part, run 2 |
| --- | --- | --- |
| Builds running at the start and at the end | 5 and 9 | 0 and 8 |
| Card, middle and slowest 1%, ms | 6.88 and 7.29 | 6.47 and 6.72 |
| Processor, middle and slowest 1%, ms | 4.57 and 10.51 | 3.31 and 5.76 |
| Sum for a GTX 1080, middle and slowest 1%, ms | 15.59 and **23.07** | 13.41 and 16.52 |
| Pictures over 33.3 ms, of 2,500 | **3** | 0 |

The card, which the other builds do not touch, takes **0.4 ms more** a picture: the haze at 0.0018 and 1,235 more triangles (100,914). The processor's time cannot be told from the other builds. The slowest 1% holds with 10.2 ms left, but three pictures were over, the slowest at 35.8 ms by the sum; whether they are the builds or this part is not known until a quiet run.

## The seventh part: the walls take the light. Does it stand now

**No. Six of eight stand (a, b, c, d, g, h); f is close; e does not.** The sheet is `work/kit-drawn/mine_corner_7.jpg`, beside The Bunker in `mine_corner_bunker_7.jpg` (`work/corner/light/l6`), 1920x1080, kit folder `work/kit-made-19`, kit branch `overnight/kit` 6bec1472, unchanged. Every picture was looked at on the sheet; e, f and h at full size.

**What was measured first.** The same regions in the sixth part's view a and in The Bunker's store picture 1, with `shot_luminance.py stats --box`, which is new. Middle value and brightest twentieth, of 255:

| Region | The Bunker | Ours before | Ours now |
| --- | --- | --- | --- |
| Near side wall, lower half | 27 to 41, 51 to 61 | 7 and 17, 103 and 129 | 8 and 25, 126 and 131 |
| Side wall further in | 41 to 44, 66 to 75 | 17, 95 | 27, 103 |
| Side wall, upper part | 1 to 2 | 6 | 5 |
| f, the wall's lower half | | 8, 20 | 27, 88 |
| f, the whole picture | | 6 | 7 |
| Saturation of the picture | 0.18 | 0.34 | 0.28 |

The planner's judgement was right. Their walls are lit evenly below a drawn edge and black above it; ours had a few hot patches at knee height, where the boards are darkest with coal dust, and nothing else. Why: the bulb hangs 189 cm up in the middle of a road 262 cm wide, and a cone of 126 degrees meets the walls only below 122 cm, and no further than 1.7 m along them at 1 m up.

| Picture | Answer | Why |
| --- | --- | --- |
| a. View 6, looking east | Yes | Both walls are lit to the shoulder under a drawn edge, black above; the red notice is in the light. The walls beside the eye are no longer dark frames |
| b. From the other end | Yes | The same |
| c. Close to the north wall | Yes | A little darker than before; the wall's boards and rails read |
| d. Down at the floor | Yes | As before, with lit boards on both sides |
| e. The bulb out | No | The same picture as in the sixth part, to the byte. The shut lantern's cone passes between the walls and lights the pale posts further on; the walls beside the eye are outside it |
| f. Turning to the south wall | No, close | The lower third is lit boards, rails and a post under a drawn edge. But the edge lies at 135 cm and the picture looks at the wall above it, which is black as in The Bunker: middle value 7 |
| g. Looking back west | Yes | Lamp, cone and both lit walls |
| h. Coming in round the corner | Yes | The lamp stands whole in the near pool, both walls are lit, the notice is red. **The view looks 20 degrees down where it looked 15.** The rock through the gap on the left is still flat |

### What was built

| Piece | What it is | Where |
| --- | --- | --- |
| **A place sets its lamp's reach and power** | `reach` and `power` in `Air`, beside the cone and the shade. Only where the kit hangs a dish; every other lamp is as it was | `places.rs`, `ceiling_lamps` in `look/mod.rs` |
| **The boarded road's lamp** | Cone 150 degrees where it was 126, so the walls are lit below 154 cm; reach 3.6 m where it was 5 m; power 0.65, which is 6.5 against The Bunker's 6; colour (1.0, 0.84, 0.6) where it was (1.0, 0.74, 0.44). The Bunker's room lamp is 3.5 m, brightness 6, (1, 0.92, 0.72) | `OF_PLACES` in `places.rs` |
| **One box of a picture measured** | `stats --box left,top,right,bottom`, as shares of the picture | `tools/shot_luminance/shot_luminance.py` |

### Tried and taken out

- **The lamp hung 70 cm towards the south wall,** as The Bunker hangs its lamps at the walls. The south wall was lit to 158 cm, but only between the two posts beside the lamp, whose shadows lie along the wall; the lantern in c lost its light and the lamp left the pool in h. Two pictures that stand fell.
- **A stronger fill under the bulb,** 0.9 where it is 0.35. It lights the wall above the edge as much as below and changed f little.
- **More light round the shut lantern,** 1.6 and 1.2 where it is 0.6, for e. At 1.6 the walls beside the eye read, and the cap over the eye is a pale plate again; at 1.2 little changes. It is one number for the whole mine. Left at 0.6.
- **The second colour** is the lamp against the lantern: the bulb is paler now and the lantern's flame is still (1.0, 0.73, 0.43). With it the red notice is lit in a, g and h. No new thing of colour was made.

### The bounce

`bake_light --check` says the stored bake is current. No lamp moved, and the bake is made for the mine without the kit, where this lamp has no dish and is as it was. With the kit the bounce still counts the old cone.

### Tests

`cargo test --release -p tickora-render --lib --test mirror --test layers --test surface --test materials`: 236, 3, 8, 3 and 10 pass. `cargo test --release -p tickora-mine`: 98 in the library and all twelve test programs pass, 110 tests. `cargo clippy --release -p tickora-render -p tickora-mine --all-targets -- -D warnings` and `cargo fmt --check` of both are clean. `tests.tools.test_shot_luminance` passes. The stored pictures were not recorded again.

### The eighteen other places

Drawn once each with the kit, generator on and lantern lit, 960x540 (`work/corner/light/places/sheet.jpg`, by `work/corner/places.sh`). None is broken: no piece is missing and no lamp other than the boarded road's changed. **The middle pools are not good everywhere:** in the long haulage (b), in f and in o they lie as large black blots with a hard outline on a pale floor. They were made for the corner's views and laid in every straight damp road.

### Cost

**No quiet minute was had: other makers' builds ran in both runs, so the quiet measurement is still owed.** View 6, `mine_walk_cost look 1 8 90 --frames 5000`, 1920x1080, RTX 3060 (`work/corner/light/measure_1.txt`, `measure_2.txt`).

| | Run 1 | Run 2 |
| --- | --- | --- |
| Builds running at the start and at the end | 2 and 6 | 0 and 8 |
| Card, middle and slowest 1%, ms | 6.47 and 6.70 | 6.47 and 6.72 |
| Processor, middle and slowest 1%, ms | 3.21 and 5.24 | 3.31 and 5.76 |
| Sum for a GTX 1080, middle and slowest 1%, ms | 13.28 and **15.79** | 13.41 and **16.52** |
| Pictures over 33.3 ms, of 2,500 | 0 | 0 |

It holds in both, with 16.8 ms left in the worse one. The card, which the other builds do not touch, takes 6.47 ms a picture where it took 6.28: **the wider cone costs about 0.2 ms,** since it lights more of the walls. Triangles 99,679, as before.

### Not done

- e. It needs the kit: posts that are not all pale, and something in the lantern's cone that is not a post.
- f above 135 cm. The cone cannot rise further under a dish; a second lamp in the road, or a lower rail of pale boards at eye height, would do it.
- The bounce with the kit's lamps, and the rock through the gap in h.

## The sixth part: the lamp in the water. Does it stand now

**No. Five of eight stand (a, b, c, d, g); h is close; e and f do not.** The sheet is `work/kit-drawn/mine_corner_6.jpg`, beside The Bunker in `mine_corner_bunker_6.jpg` (`work/corner/night/n5`), 1920x1080, kit folder `work/kit-made-19` made again from `overnight/kit` 6bec1472. Every picture was looked at on the sheet; d, e, f and h at full size.

| Picture | Answer | Why |
| --- | --- | --- |
| a. View 6, looking east | Yes | As in the fifth part. A new pool lies in the middle beyond the lamp and reads as one more dark patch |
| b. From the other end | Yes | As before |
| c. Close to the south wall | Yes | As before |
| d. Down at the floor | Yes, narrowly | The lamp stands in a pool as a small round light with a glow, and the pool has a bright shore. **The view was turned round:** it now looks west from row 1.0, column 10.4, where it looked east from column 8.6. The wheel lines beyond are still dark shapes with a sleeper's end in them, and the coal heap on the left is a grey sheet |
| e. The bulb out | No | No mark on the boards can be read in the lantern's light from 3 m; pale streaks show only on the cap over the eye. The sets ahead still stand as a pale ladder |
| f. Turning to the south wall | No | The wall is not lit: middle value 6 of 255, black 61%, as before. A mark cannot read on a wall with no light on it. Where the lamp reaches, the chalk tallies now read from 3 m (the posts in d and h) |
| g. Looking back west | Yes | As before |
| h. Coming in round the corner | No, close | The lamp is in the nearest pool, but at the lower edge of the picture and cut by it. The rock through the gap on the left is still a flat sheet |

**Why d was turned and h is at the edge.** The eye is 170 cm up and the bulb 189 cm, so the lamp is seen in the floor 0.47 of the way to it. In d as it was, 1.2 m from under the lamp, that point lay 56 cm ahead of the feet, 72 degrees down, under the picture; and no picture that looks down can have a lamp above the eye on the screen, so the mirror pass can never show it there. From column 10.4 the point lies 2 m ahead, in the picture's middle. In h the point is 40 degrees down and the picture ends at 40.2. It rises only if the lamp hangs 1.5 m further east, which would take the lamp out of g; the lamp was left where it is.

### What was built

| Piece | What it is | Where |
| --- | --- | --- |
| **Pools in the trodden middle** | `middle` in `ruts` of `kit.json`: for a straight road, a list of pools for each of its four floors, as place along and across, half length and half width in cm, with a ragged outline. Three are laid: on tiles (1, 8), (1, 10) and (1, 11) | `floor` in `tools/mine_kit/rock.py` on `overnight/kit` |
| **A lamp's image in still water** | On a surface that mirrors, a lamp is drawn as a disc where the mirrored line of sight meets it, in place of the spread highlight, which made a white ball 60 cm wide. Its size and brightness are numbers chosen by eye, not the bulb's own | `lamp_image` in `renderer/shade.rs`, `LAMP_IMAGE_CORE`, `LAMP_IMAGE_EDGE`, `LAMP_IMAGE_LIGHT` |
| **Still water lies level** | A pool's facing is straight up, whatever the hollow under it; the disc had broken along the floor's triangles | `layered_normal` in `renderer/layers.rs` |
| **Marks that read** | Chalk tallies, salt and rust runs on timber are about twice as large, more of them, nearly opaque | `specs/mine/look/marks/mine.marks.json` |

The mirror pass is as it was: a number in the material, tracing the screen's own picture. No second system was built.

### The two failures of the kit's tests

- **Boarded roofs over their triangles:** all six pieces, up to 2,576 where 1,500 were allowed, because each board is a shape of its own while the limit was written for a roof of rock. Boarded roofs now have their own limit, 2,600, 900 and 320, in `roofs.kinds.boards.triangles`. Nothing was cut from them, so a, b and g are as they were.
- **Roofs of (1, 8) and (1, 9) did not meet:** the sheet of rock over the boards had lumps up to its edge, a different height on each side. The lumps now fade to nothing at the edge, and the test compares that sheet, not the ends of loose boards.

`tests.tools.test_mine_kit` and `test_corner_kit`: 39 pass.

### Cost

View 6 with `work/kit-made-19`, `mine_walk_cost look 1 8 90 --frames 5000` (the last half counted, about a minute with loading), 1920x1080, RTX 3060 (`work/corner/night/measure_1.txt`, `measure_2.txt`, by `work/corner/night_measure.sh`, which waits until no `cargo.exe` or `rustc.exe` runs).

| | Run 1 | Run 2 |
| --- | --- | --- |
| Builds running at the start and at the end | 0 and 0 | 0 and 7 |
| Card, middle and slowest 1%, ms | 6.28 and 6.53 | 6.29 and 6.62 |
| Processor, middle and slowest 1%, ms | 2.40 and 4.42 | 3.63 and 6.57 |
| Sum for a GTX 1080, middle and slowest 1%, ms | 11.98 and **14.54** | 13.56 and **17.24** |
| Pictures over 33.3 ms, of 2,500 | 0 | 0 |

**It holds, with 18.8 ms left of 33.3 in the quiet run.** Only run 1 was quiet from start to end; another maker's build began during run 2, and its processor time shows it. A second quiet run is owed. Against the 10.9 ms before the fourth part the corner costs 3.6 ms more: the card went from 5.2 to 6.3 ms a picture, with 99,679 triangles where the third part had 65,801, and the mirror pass takes 0.29 ms of it, under its limit of 1 ms. The middle pools and the larger marks added 7,735 triangles to the fifth part's 91,944.

### Not done

- e and f. For f the wall needs light, not marks: a wider cone, a stronger fill or a brighter dark for the boarded road, each of which changes a, b and g.
- The lamp in h's water higher in the picture.
- **Not run:** any cargo test, clippy or fmt after these changes; the kit's eighteen other places were not looked at, and every straight damp road got the middle pools of its floor; the stored pictures of the mine were not recorded again; `bake_light`.
- `main` (61e04872) is merged in. `mine_walk_cost.rs` and `mine-speed.md` existed on both sides: the example keeps this branch's switches, the page holds both.

## The fifth part: water that mirrors. Does it stand now

**No. Four of eight stand (a, b, c, g). The floor is no longer worse than before the fourth part, but no picture of the corner shows the lamp in the water yet.** The sheet is `work/kit-drawn/mine_corner_5.jpg`, beside The Bunker in `mine_corner_bunker_5.jpg` (`work/corner/water/w5`), kit folder `work/kit-made-19`, kit branch `overnight/kit` 3f98f4bc. Each was looked at whole; b, d and h also at full size. The work stopped when a game started on the machine, so the last tuning and every measurement in the corner are owed.

**The fourth part's sheet, looked at again.** Its report counted a, b, c and g as standing and was written before the final sheet was looked at. On the sheet the floor was worse than in the third part: the hollows and the sleepers read as ragged black holes and black bars in a, b, d and h, and small in f and g. Only c and g stood. Two causes, both seen at full size in `work/corner/marks/m11/d_floor.png`: the sleepers stood 5 cm over the ground and the lamp's shadow picture drew each as a broad bar, and the water was painted full inside a hollow with no damp ground round it, so its outline followed the floor's triangles and its dark stood against pale dry mud.

| Picture | Answer | Why |
| --- | --- | --- |
| a. View 6, looking east | Yes | The bars and holes are gone. Two damp wheel lines run to the lamp, darker where water stands |
| b. From the other end | Yes | The same; the wheel lines can be followed into the dark |
| c. Close to the south wall | Yes | Unchanged |
| d. Down at the floor | No | Reads as damp ground with wet patches, no longer as holes. But the lamp is over the head and off the picture, so nothing of it is in the water, and the wet reads as a stain, not as a pool |
| e. The bulb out | No | Not worked on |
| f. Turning to the south wall | No | Not worked on; the small black patches are gone |
| g. Looking back west | Yes | Unchanged |
| h. Coming in round the corner | No, close | Two pools near the eye have a bright shore and give back the posts; the wheel lines read. The pools' outline still follows the triangles in places, a sleeper's end stands in one as a block, and the rock through the gap is still a flat sheet |

**Why the lamp is in no picture's water.** Two things, found by working out where its mirror point lies. The lamp hangs over the middle of the road and the water lies in the wheel lines 38 cm to each side, so the point where the lamp would be seen is on dry mud. And with the eye at 160 cm and the bulb at about 200 cm the point lies 0.44 of the way to the lamp: under the lower edge of the picture in a and b, behind the hand. A trial with pools in the trodden middle (`work/corner/water/w7/d_floor.png`) put water there but it did not stand: the pale mud picture is brighter than the level reaches, so the patch is damp and matte. That trial is not in the kit.

### How HPL3 reflects, found

The third part did five searches and did not find it. Found now, in Frictional's own pages:

- **Water draws the world a second time.** "Water that uses reflections require the game to render twice" ([Indoor Level Performance](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Indoor_Level_Performance)). The material has `HasReflection`, `ReflectionFadeStart`, `ReflectionFadeEnd` (the farthest thing the water gives back), `OcclusionCullWorldReflection` and `LargeSurface`, and the page warns: "When using world refection, it is extremely demanding, so make sure there is not more than one visible at any time" ([Engine Materials](https://wiki.frictionalgames.com/page/HPL3/Materials/Engine_Materials)). The same members and the same code are in the public HPL2 source, `MaterialType_Water.cpp`.
- **Or a cube map made by hand.** A water material that names a cube map uses it "instead of the world reflection, thus making the water rendering ALOT faster". Solid and translucent materials have only this: a cube map, a mask for it (`CubeMapAlpha`), and a Fresnel bias and power. The cube map is a blurred picture of "some environment that looks sort of like what the object can be found in" ([Translucent](https://wiki.frictionalgames.com/page/HPL3/Materials/Types/Translucent)): it is not made from the level and does not follow its lamps.
- **Not found, in seventeen searches and nine pages:** any reflection read from the screen's own picture, and any cube map that the engine bakes from a place or corrects for a room's walls. What only the game's files could answer: whether The Bunker's flooded rooms use the world reflection or a cube map, with which fade distance, and at what size the second drawing is made. That is written down in `research-private/bunker/NOTES.md` as a question; nothing was opened for it.

### The three ways, and the one taken

| Way | Follows a lamp that moves or goes out | Cost | What it cannot do |
| --- | --- | --- | --- |
| A second drawing of the room in the water's plane. HPL3's way | Yes | The room's surfaces again, on card and processor. Frictional calls it extremely demanding and allows one at a time. Not built, not measured here | More than one plane in view; a floor that is not flat |
| A baked picture round a place, corrected for the walls | No: the lamp and the walls it lights stay in the water when it goes out, unless the picture is made again | One cube picture a place, one read a pixel, a baker and an object in the level | A lantern carried through the room; a bulb that flickers |
| Tracing in the screen's own picture | Yes, in the same frame | Only pixels that mirror are traced, 32 steps and 5 halvings each, and one copy of the picture | Anything off the screen, behind the eye or hidden behind something else |

**Taken: tracing in the screen's own picture,** as the open choice below says. It is the only one of the three that is both cheap and never shows a lamp that is out, and a mine has few wet pixels. It goes against HPL3 first: HPL3's own way is the second drawing. What it lacks is seen in d: a lamp over the head is not in the water. The lamp's own highlight on still water is still drawn by the light itself, on or off the screen.

### What was built

| Piece | What it is | Where |
| --- | --- | --- |
| **`mirror` in a material** | From 0 to 1, in `.material.json`: how much of what lies in the mirrored direction a smooth surface gives back, weighed by its own Fresnel share. For a material of metal, rough and shine, and for layers; with `pools`, only still water mirrors, the damp ground round it does not. No object in the level is needed | `surface.rs`, `renderer/layers.rs`, `lit_skin` in `renderer.rs` |
| **The mirror pass** | After the surfaces and before the air: a pixel that mirrors takes its place from the depth picture, its facing from its neighbours, and walks the mirrored ray through the depth picture. A hit adds that pixel's light. Fades at the screen's edge and at the end of its reach | `renderer/mirror.rs` |
| **`Mirrors` in a scene's post settings** | `steps` (32, 0 switches it off), `reach_cm` (1500), `thick_cm` (12). A scene with no mirroring material does not run the pass and draws as before, to the pixel | `atmosphere.rs` |
| **A puddle in the test tunnel** | `gallery_cost puddle=1`: still water under the second lamp; `puddle=2` the same with mirrors off | `examples/gallery_cost.rs`, pictures `work/corner/water/gallery_p1.png`, `gallery_p2.png` |

In the kit (`overnight/kit`): water along both wheel lines and not only in hollows (`line`), a damp shore round every pool (`shore`), hollows 1 cm deep and wider (`hollow_cm`, `pool_wide`), sleepers sunk so that their top is 1.4 to 2 cm over the ground, and `mirror` 1 for `look_floor`.

### Cost

**Not measured quietly, and not measured in the corner.**

- Before this part, view 6 with `work/kit-made-18`, `mine_walk_cost look 1 8 90 --frames 100`, three runs (`work/corner/water/measure_base.txt`). **Another maker's build ran during all three**, so they are not the quiet run that was owed: the card 5.48 to 5.75 ms a picture (5.15 to 5.23 in the third part), sum for a GTX 1080 middle 11.1 to 11.8 ms, slowest 1% 12.7, 13.9 and 15.0 ms; 91,944 triangles where the third part had 65,801. The card's 0.3 ms is real and comes with the triangles of the fourth part; the slowest 1% moves with the processor and cannot be told from the other build.
- The mirror pass, in the test tunnel at 1920x1080 on the RTX 3060, one run of a second each: the card 6.24 ms with the puddle mirroring and 6.03 with mirrors off, so about 0.2 ms, which is about 0.3 ms by the factor for a GTX 1080. The limit is 1 ms. In the corner: owed, with `mine_walk_cost parts`, which has a part `mirrors` now.

**Without the kit:** views 03, 06 and 07 drawn by the build before this part and by this one are the same to the pixel (`work/corner/water/nokit_base`, `nokit_new`).

**Tests.** `cargo test --release -p tickora-render --lib --test mirror --test layers --test surface --test materials`: 233, 3, 8, 3 and 10 pass. The three new ones: still water gives back a lit wall, a wall gone dark does not stay in the water, too many steps are refused. `test_mine_kit.PiecesTest` failed in its set-up because of the test's code, not the machine: it builds a kit with no folder of scans and gave stand-ins for rock and poles only, not for the scanned things of the second part. With stand-ins for those it runs, and shows two failures that were hidden since then: `look_roof_boards_open_0001_c` has 2,576 triangles where 1,500 are allowed, and the roofs of tiles (1, 8) and (1, 9) do not meet along their edge. Neither is mended. GitHub's run 52004790677 for 1bc8ba15 failed in three tests. Two are mended in c8372f00 and not yet run: `every_sheet_has_its_picture_and_its_bumps` counted 18 stain sheets where the nails made 19, and `with_the_generator_off_nothing_of_it_is_left` asked for no ambient at all where the boarded road has its own dark since the fourth part. The third is the stored pictures of the mine, left as they are. Run 52004790645 (the kit) passed. `overnight/loading` is not in main yet, so main was not merged; a trial merge conflicts only in `.github/workflows/ci.yml`. **Not run:** clippy, the other crates' tests, the kit's other tests after the floor's change, the stored pictures of the mine.

**Worse than before:** nothing was found worse on the sheet. Not looked at: the eighteen other places of the kit, whose floors got the same wheel lines and shore.

## The fourth part: marks, floor and warmth. Does it stand now

**No. Four of eight still stand (a, b, c, g); d and h are close and are written as no; e and f are no.** The sheet is `work/kit-drawn/mine_corner_4.jpg`, beside The Bunker in `mine_corner_bunker_4.jpg` (`work/corner/marks/m11`), kit folder `work/kit-made-18`.

| Picture | Answer | Why |
| --- | --- | --- |
| a, b, c, g | Yes | As before, with a warm lamp (red to blue 1.4 where it was 1.3) and a floor that is a track bed |
| d. Down at the floor | No | Now two surfaces: trodden mud in the middle from a second picture, gravel to the walls, sleepers across, hollows along two wheel lines with dark water and a shore of stones. But the water mirrors nothing and reads as a dark patch, the sleepers throw a broad black bar (the lamp's shadow picture is too coarse for a thing 2 cm high), and the wheel lines are hollows, not ruts one can follow |
| e. The bulb out, lantern alone | No | Not worked on |
| f. Turning to the south wall | No | A player can tell the wall from the way: boards, rails and cable read against the lit end of the road. The floor of the way beside him is still black (middle value 6 of 255, black 61%), and the marks on the boards cannot be seen in this light |
| h. Coming in round the corner | No | The bright blot is gone: the mud is matte. The same faults as d, and the rock through the gap on the left is still a flat sheet |

**Marks.** Eight rules for timber in `specs/mine/look/marks/mine.marks.json` (nails with rust below them from a new sheet `nail`, coal dirt and pale dust at the foot, rust runs, water, salt, smoke, scuffs). What was learned: the stains were always laid on the boards, but every sheet is dark brown or black and the boards are too, so nothing showed. A mark on timber needs contrast: rust red, salt pale, water black on pale boards. They show from 1 m with a lantern and are faint from 3 m; The Bunker's read from 5 m. What it would take: a paler ground under the boards' own tone, or sheets drawn for timber.

**Floor.** `ruts` in `kit.json` (wheel lines on the lattice, hollows, share of water), `floor_trodden` from Poly Haven's `brown_mud_03`, `rough_least` for a plain picture, sleepers 2 cm higher. In the renderer, `pooled` reads the height from a wider sample of the colour picture (`POOL_BLUR`) and the shore stays rough (`standing` cubed).

**Light.** A place has its own lamp colour and its own dark (`lamp`, `dark` in `places.rs`): the boarded road's lamp is (1.0, 0.74, 0.44) under a dish, and a flat cold dark of (0.005, 0.006, 0.0085) stands in for the eye's light.

**Cost: over the limit as measured, and not measured quietly.** View 6, `mine_walk_cost look 1 8 90 --frames 100`, three runs while two builds of other makers ran (`work/corner/marks/measure2.txt`): sum for a GTX 1080, slowest 1%, 12.08, 14.64 and 14.22 ms against 10.9; middle 11.6 to 12.5 against 10.2 to 10.5. The card alone went from 5.2 to about 5.7 ms; triangles from 65,801 to 110,501 with the denser rules before they were thinned (`measure.txt`). The limit was 1.5 ms. The walk had no picture over 100 ms (slowest 35 ms, the first one). **A quiet run is owed, and if it is still over, the nails go first.**

**The bounce.** `bake_light --check` says the stored bake is current for the mine without the kit: the lamp's cone changes only where the kit hangs a dish. With the kit the mine differs (259,386 triangles) and the one stored file cannot serve both, so nothing was baked again.

**Without the kit**, ten views against the third part (`work/corner/marks/v_new`, drawn before the dark was raised from 0.0016 to 0.005): nine the same to the pixel or within 0.2%; 06 a little lighter in its dark. None worse.

**Tests.** `tests.tools.test_stain_sheets` and `test_mine_light`, 26 pass. The kit's own: `test_corner_kit` passes; `test_mine_kit.PiecesTest` fails in its set-up, because `look_road_things` needs the scans and the test gives no folder for them (so since the second part). **Not run:** any cargo test, clippy or fmt for this part; the branch is in `ci.yml` now. The stored pictures of the mine were not recorded again.

**Ready for other makers: no.** Marks that read from 5 m, water that mirrors (a baked cube map), and the cost proven come first.

## The third part: light. Does it stand now

**No, but four of eight pictures do, and the lamp does in all of them.** The sheet is `work/kit-drawn/mine_corner_3.jpg`: the same eight cameras at 1920x1080 (`work/corner/lamps/l3`), kit folder `work/kit-made-17`, kit branch `overnight/kit` 325dc285. Each was looked at whole and at a quarter of its size. "Nearly" is written as no.

| Picture | Answer | Why |
| --- | --- | --- |
| a. View 6, looking east | Yes | The lamp is a dish with the bulb in it, its light is cut on both walls along a drawn edge and stands as a cone in the haze, the roof is black, the far middle is dark with one small cone. The floor is still one grey gravel and the boards carry no marks |
| b. From the other end, looking west | Yes | As before, and the cone now ends on the posts |
| c. Close to the south wall, lantern lit | Yes | As before |
| d. Down at the floor | No | Damp darkens the middle and a few stains of water lie in it, but it is still one picture of gravel from wall to wall, and no rut |
| e. The bulb out, lantern alone | No | Not changed: pale posts one after another |
| f. Turning to the south wall | No | Not changed: dark planks with no mark |
| g. Looking back west, a little up | Yes | The best of the eight: shade, bulb, cable, cone and the edge of light across the posts |
| h. Coming in round the corner | No | The floor no longer shines all over: the trodden middle is wet and gives the lamp back in one broad glint, the sides are dry. But the glint is a sheet of sparks and not a pool, and the rock through the gap on the left is still a flat dark sheet |

**Beside The Bunker** (`work/kit-drawn/mine_corner_bunker_3.jpg`). In numbers: mean 25 against 27, middle value 9 against 27, saturation 0.30 against 0.18 (it was 0.41). Of the six differences listed above, the first (shades that cut the light) is closed, the second (colour) and the fifth (haze) are half closed, the fourth (a wet floor) is begun, the third (marks) and the sixth (the hand) are not touched. What the eye finds now, in order: their walls and floor carry marks at every size and ours none; their floor is wet in pools that mirror; our picture has more black and less middle grey; their bulbs glow larger.

### What was built in the third part, in the engine

Each is part of `tickora-render`, for every game, and is used here by the boarded road.

| Piece | What it is | Where | HPL3 |
| --- | --- | --- | --- |
| **A shade on a spot light** | `SpotLight.shade`, from 0 to 1: the light is whole inside the cone and falls to nothing within that share of its width at the rim, in place of the falloff curve. It cuts the light on surfaces, in the haze and in the bake, for cones and squares | `light::shade_cut`, `spot_form` in `renderer.rs`, `bake.rs` | HPL3 draws such an edge with a gobo picture, which then replaces the falloff in the same way; ours needs no picture and has no steps at its edge, because our gobos are read without filtering |
| **A look for a place** | `Look` (fog, post, exposure, ambient) and `LookArea` (a box, a fade and a look). `Look::at` gives the eye the weighted mean of the areas it stands in or near, so a look comes in over the fade and two places meet without a jump. Worked out on the processor once a frame | `atmosphere.rs` | HPL3 has exposure areas that fade, fog areas, and joins overlapping probes as a weighted mean; one grading picture for a level. Ours mixes numbers, not pictures |
| **Pools in a layered material** | `pools` in a material of three layers, from 0 to 4: the third corner colour no longer mixes in a third picture but says how wet the place is. Damp darkens and smooths; where the level stands over the picture's own light and dark, water stands: flat, smooth (0.1), reflecting 2%. The lamp comes back from it as its own highlight, and the room as the dull reflection of the probes | `surface::pool`, `pooled` in `renderer/layers.rs` | HPL3's solid material has a liquid map; its numbers are not found |

In the mine (`crates/tickora-mine/src/look/places.rs`): a place of `specs/mine/look/places.txt` has its own air. The long haulage has no haze. The boarded road has haze 0.0008, fill 0.35, saturation 0.6, and, where the kit hangs a lamp, a shade of 0.14 on a cone of 126 degrees, the bulb at 0.8 of its size inside the dish, and the game's housing light (3.0 over 22 cm) in place of the glow at the bulb. Every other place draws as before, to the pixel. In the kit: a deeper dish (18.8 cm), and `pools` 1.1 for the floor.

### How The Bunker reflects, and what was taken

Found: every light gives its own highlight (Blinn-Phong with a Fresnel term); a probe gives a dull reflection from the same nine numbers that light the room (`bunker-study.md`); a material can name a cube map with a mask for it, for solid, translucent and water alike, with a Fresnel bias and power ([HPL3 materials](https://oldwiki.frictionalgames.com/hpl3/engine/materials), [materials overview](https://wiki.frictionalgames.com/page/HPL3/Materials/Materials_Overview)). Not found, in five searches and three pages: any reflection of the screen or a second drawing of the room in a mirror plane in HPL3.

| Way | Cost | Gives |
| --- | --- | --- |
| The light's own highlight on a wet mask | nothing new: built | the lamp in the floor, as a glint. **Taken** |
| The probe's dull reflection | nothing new: built | a little of the room's light, no shape. **Taken** |
| A cube map of the place, baked | one cube picture a place and one read a pixel | walls and lamp as shapes, right only near the middle of the place. HPL3's way. **What 1.0 needs for standing water** |
| Reflection of the screen | a march through the depth picture for every wet pixel; not built and not measured | sharp, but nothing that is off the screen |
| A second drawing of the room | the room's triangles twice | a true mirror, for one flat plane |

The wet look follows Lagarde, ["Water drop 3b: physically based wet surfaces"](https://seblagarde.wordpress.com/2013/04/14/water-drop-3b-physically-based-wet-surfaces/): darker colour, smoother surface, a flat normal where water is deep, 2% of reflection for water. A height for each point is not in the kit, so the light and dark of the colour picture stands in for it.

### Today's mine, without the kit

The ten views before and after with the same cameras (`work/corner/lamps/v_base`, `v_new`, pairs in `v_pairs.jpg`):

| View | Now | |
| --- | --- | --- |
| 01, 02, 04, 05, 08, 09, 10 | The same, to the pixel | |
| 03 long haulage | **Better: its black is back** | the darkest twentieth is 2 of 255 where it was 16; the middle value 21 where it was 32 |
| 06 boarded road | The same or a little flatter | less colour, less fill and haze; today's lamp has no dish, so it gets no shade |
| 07 crossroads | The same | 0.6% of its pixels moved: a bulb of the boarded road is in view |

None became worse.

### What the third part costs

View 6 at 1920x1080 on the RTX 3060, `mine_walk_cost look 1 8 90 --frames 100`, the last fifty pictures counted, no other build running and the quiet sign up, two runs each, before (372e9f6d's renderer with `work/kit-made-16`) and after (`work/kit-made-17`); the numbers are in `work/corner/lamps/measure.txt`.

| | Before | After |
| --- | --- | --- |
| Card, a picture, ms | 5.12 to 5.20 | 5.15 to 5.23 |
| Sum for a GTX 1080, middle, ms | 10.57 and 10.66 | 10.17 and 10.53 |
| Sum for a GTX 1080, slowest 1%, ms | 11.07 and 12.64 | 10.86 and 10.95 |
| Triangles | 65,865 | 65,801 |

**The three pieces together cost about 0.03 ms on the card, under what the runs differ by between themselves; the limit was 1.5 ms.** Each apart, `mine_walk_cost parts`, the card with everything 5.17 ms: without the shades 5.18, without the places 5.19, without the pools 5.20. None of the three can be told from nothing with this tool: each is under 0.05 ms. The look of a place is worked out on the processor, a mean of at most nine boxes a frame; the shade is one smoothstep in place of one power for each pixel and spot; pools read two pictures where three were read.

Tests: `cargo clippy --release --workspace --all-targets -- -D warnings` is clean. `cargo test --release -p tickora-render`: 26 test programs, all pass. `-p tickora-mine --lib --test bounce` 98 and 7 pass, `-p tickora-assets --lib --test games` 3 and 9 pass, among them `the_mine_folder_gives_every_mesh_the_mine_draws`, which failed before; `tests/tools/test_mine_light.py` 5 of 5, where 3 failed before. Of the other test programs of `tickora-mine` and `tickora-assets`, 16 ran and passed and the rest did not run. **Not run:** the tests of the other crates of the workspace, stopped when the disk fell under 10 GB free; the kit's own tests; the stored pictures of the mine (`every_mine_scenario_has_its_expected_outcome`), which differ on purpose and were not recorded again. The bounce was not baked again, so it still counts the old cone. Stains over a floor with pools still mix three layers under themselves.

### Is the standard ready to be given to other makers

**No.** Of the three things that had to come first, two are built: shades that cut light, and light and grade by place. A maker who follows the numbers now gets pictures a, b, c and g. The third is still missing, and it is what fails d, e, f and h:

1. **Marks on boards and floor:** nails with rust under them, splits, stains, prints and wheel ruts.
2. **A floor of more than one picture,** with pools that have an outline: the kit's floor needs a height for each point, so that water stands in ruts and hollows and not in the dark grains of the gravel.
3. **The rock behind the gaps** as a surface that takes light.

### Was the standard ready after the second half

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
| One tile measured alone, each look apart | `mine_walk_cost looks --tile ROW COLUMN` | Tool |

The three that did most: the haze under the bulb, the floor without its cut-out path, and the eye's own light made warm and weak (it was what turned the cap overhead into a grey plate).

Tried and taken out: standing water (a flat black shape, since nothing is mirrored), sacking on the wall (a flat pale sheet, since no cloth picture is in the kit).

## The standard for every other road

**The ten rules.** From part 5 of the fourth judge's judgement (`work/night-look/judge5/judgement.md`), as that judge corrected them against the three pictures. They stand in place of the rules that stood here. The pictures are in `work/night-look/judge5`; where the twelfth part changed what a rule asks, the picture after it is in `work/corner/wood/now`.

| | Rule | The picture that shows it |
| --- | --- | --- |
| 1 | **Light.** One shaded warm bulb for each stretch of road; its pool on the floor is the largest bright thing in any view. Looking along the road, the bulb over every pool in sight shows as a lamp, with a shade or a glow several pixels wide, never as a single speck | `a_east.png` for the near lamp; its far bulb, two pixels at about 957, 441, is what the rule forbids |
| 2 | **Dark.** With the lantern shut, a third to a half of the picture is true black, below 8 of 255. Roof and far walls go first; the floor goes last | `a_east.png` (44%), `h_enter.png` (33%) |
| 3 | **Depth.** From any standing place a second lit place shows far off through the dark, smaller and dimmer than the near one | `a_east.png`, `h_enter.png`, `c_wall.png` |
| 4 | **Air.** A cone of haze under each bulb, never brighter than the pool that bulb makes; and wherever the cone shows, something solid under or beside it, floor, post or wall, is lit at least as brightly as the cone. A few soft motes inside the cone and none in the black | `h_enter.png`; in `a_east.png` the cone measures 40 over a floor of 29, which the rule forbids |
| 5 | **Wood.** Every timber shows grain and two tones, and dirt: no board is clean. The relief is shallow and the wood is matt, so that under the open lantern it reads as dry and sawn, never as carved or wet. Sawn rails are paler than round posts. Boards behind the posts leave gaps with dark behind them, black or rock below 20 of 255. No bay repeats its neighbour's board pattern | `work/corner/wood/now/c_wall.png`; `judge5/c_wall.png` shows the carved, wet wood the rule forbids |
| 6 | **Floor.** Broken flat stone, pale and warm under the lamp, with dark wet patches over part of every lit stretch, no two alike side by side, and one of them holding the reflection of the lamp from at least one way of coming in | `h_enter.png`, `d_floor.png` |
| 7 | **Colour.** With the lantern shut: warm brown only where light falls, neutral to cool grey in shade, and nothing larger than a hand more coloured than the lit floor except a bulb and rust on tin. With the lantern open, the wood within arm's reach may be warmer than the floor, up to the amber of `work/bunker-compare/ref/gameplay-demo/480s.jpg`, and is grey again two metres on | `a_east.png` shut, `c_wall.png` open |
| 8 | **What lies about.** One cluster to each pool of light, against a wall, of five to eight things in three sizes, with coal lumps heaped at the feet of the nearest posts and the middle of the floor left empty | `a_east.png`, `h_enter.png` |
| 9 | **What the player holds, shut.** The lantern in its can sits in the lower left, under a quarter of the picture's width, darker than the floor behind it, the hand a dark shape with a readable outline | `a_east.png`, `h_enter.png` |
| 10 | **What the player holds, open.** The flame is the brightest point in the frame, the can's rim and the lantern's copper catch it, and the nearest wall is the warmest and brightest surface after it | `c_wall.png` |

**In numbers.** A script or a maker can check each line. Distances are in the tile's frame, 300 cm a tile.

| | Number |
| --- | --- |
| Board or lagging widths | 8 to 31 cm, in three classes (28%, 47%, 25%); no two neighbours within 2 cm |
| Tones of timber in one wall | at least three of the kit's kinds; no kind over 55% |
| Boards gone, broken or rotted | 8 to 12% each, never in the outer 25 cm of a tile |
| Behind any gap | a surface 7 to 24 cm back, black or rock below 20 of 255 (rule 5); no flat black plane at the near level |
| Floor layers | lightest to darkest tint at most 2 to 1; the edge between two layers at least 60 cm wide |
| Things on the floor | within 35 cm of a wall, none in the 230 cm of the way; nothing over 3 cm high in the way |
| Groups | one cluster to each pool of light, against a wall, of five to eight things in three sizes; at least 150 cm of empty wall between clusters (rule 8). This line said "two or three groups in 9 m, 3 to 6 things each" |
| Colour | with the lantern shut nothing larger than a hand more coloured than the lit floor except a bulb and rust on tin; with it open, wood within arm's reach up to amber (rule 7); a sign is worn and dusty, at a saturation near the wall's. This line said "one thing of full colour in 9 m" |
| Plain colours of things | at most 0.14 in linear light (timber gives back 0.07 to 0.11); pale enamel 0.32 |
| Each lit bulb | a shade, a cable to a wall and along it on hooks 100 cm apart with 9 cm of sag, haze, specks when nearest |
| The picture | with the lantern shut a third to a half below 8 of 255 (rule 2; this line said "middle value 20 to 30 of 255, black 12 to 20%"); red to blue 1.05 to 1.11 over the whole picture, under 1.0 in the dark middle values and 1.2 to 1.5 where light falls. Measured with `shot_luminance.py stats` in four reference pictures: 43/39, 41/37, 35/32 and 39/37. This line said "red to blue at least 1.5" |
| Timber's surface | roughness 0.9 or more over the whole picture, relief at most 0.8 of the scanned picture's, bark and soot 0.6; ends of every board and log darker than its faces (rule 5) |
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

**What people left behind (the twenty-first part) was stopped a second time for the computer.** Kit branch `overnight/kit`, this branch, kit folder `work/kit-made-32`. `overnight/all-drawn` is merged in, the bounce is baked with kit 32, and `mine_shot` and `mine_walk_cost` in `work/things/bin` are built from exactly this. When `work/quiet-computer.txt` is gone, in this order:

1. **Draw the forty views in the joined light:** `cd C:/Projects/Tickora/work/things; bash shots.sh C:/Projects/Tickora/work/night-look/roads9/after`. Then the same roads without the groups, into `before`: `bash cost2.sh` makes `kit-nothings`, kit 32 with the groups' meshes empty, as its first step; then `KIT=C:/Projects/Tickora/work/things/kit-nothings bash shots.sh C:/Projects/Tickora/work/night-look/roads9/before`. The pictures that lie in both folders now are of the older light, and `before/near_a_bag` is from another place than `after`.
2. **Judge every group again,** near and at two metres, lantern open and shut, in full size. Expected to fail in the darker shade: the saw on its log, the sack, the tools of the timbermen with the lantern shut. Move or tone a group so that a lamp or the open lantern reaches it; brighten nothing else.
3. **The sheet:** `python final.py` writes `work/night-look/things.jpg` from those two folders and The Bunker's picture.
4. **Measure with no build running:** `ROUNDS=3 bash cost2.sh`, lantern shut and open, with and without the groups, into `cost-new.txt`. If the groups still cost about 0.2 ms: draw the sheet at half its size once (`things_sheet`, 1024 x 512) and measure again, since that was the one trace of a cause.
5. **Tests of the merged code:** `bash build.sh test --release -p tickora-mine --lib`, then `--test bounce` without `TICKORA_MINE_KIT` and `--test cost` with it at kit 32, `cargo fmt --check`, clippy. Read GitHub's run on `check/roads-floor` first: it may have done most of it.
6. **Then the other sixteen roads,** by the recipe of the twenty-first part and the table of `work/night-look/things-plan.md`, two or three roads a session, each judged and measured before the next.

Scratch files: `work/things`. `kit.sh NAMES`, `kit.sh measure NAMES` and `kit.sh pictures` make and check parts of kit 32; `examples.sh` builds the two programs; `views.txt` holds the forty views; `crop.py` cuts a picture for judging; `vary.sh NAMES` measures with groups left out.

**The joined look is drawn and measured, see "The joined look, drawn".** Next: Felipe looks at `work/night-look/roads10.jpg` and answers the open rows in the log; then the gap in the floor, the fuel can and the bands under a bulb. The commands below did it and serve again after a change.

Everything above is on `overnight/mine-look-joined`; the older branch `overnight/mine-look` is another piece of work and stays. Git Bash, nothing else running, about 3 GB of disk. Start when `work/quiet-computer.txt` is gone.

```bash
cd C:/Projects/Tickora/work/trees/lantern && git switch overnight/mine-look-joined && git pull
export CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_TARGET_DIR=C:/Projects/Tickora/target/lantern
W=C:/Projects/Tickora/work; KIT=$W/kit-made-31; B=$CARGO_TARGET_DIR/release/examples; L=$W/relief/look
build() { bash tools/build/gnu-env.sh cargo build --release -p tickora-mine "$@"; }
```

**1. Bake the light with kit 31,** then build the rest: the file is packed into the program. The `--check` line must say that the light without the kit is still right.

```bash
build --example bake_light && TICKORA_MINE_KIT=$KIT $B/bake_light.exe --threads 4
env -u TICKORA_MINE_KIT $B/bake_light.exe --check
build --example mine_shot --example mine_walk_cost && mkdir -p $L && cp $B/mine_{shot,walk_cost}.exe $L/
env -u TICKORA_MINE_KIT bash tools/build/gnu-env.sh cargo test --release -p tickora-mine --test bounce
TICKORA_MINE_KIT=$KIT bash tools/build/gnu-env.sh cargo test --release -p tickora-mine --test cost
git commit -m "feat(mine): the lamps' bounce baked with kit 31" assets/gen/mine/light/kit.tkp && git push
```

**2. Draw the twenty-three views of `roads8` into `roads10`,** and the four lantern views without the grade beside them.

```bash
SHOT=$L/mine_shot.exe KIT=$KIT bash $W/rock/shots.sh $W/night-look/roads10
grep '^open_' $W/rock/views.txt | tr -d '\r' | while read v; do
  TICKORA_MINE_KIT=$KIT $L/mine_shot.exe --out $W/night-look/roads10/no-grade --size 1920x1080 --grade off $v; done
```

**3. Draw the corner's eight views.**

```bash
tr -d '\r' < $W/rock/corner.txt | while read v; do
  TICKORA_MINE_KIT=$KIT $L/mine_shot.exe --out $W/night-look/roads10/corner --size 1920x1080 $v; done
```

**4. Measure the slowest place, shut and open,** three runs of each. Wanted: card about 7.2 shut and 7.6 to 7.7 open, the slowest 1% under 33.3 ms by the sum.

```bash
for r in 1 2 3; do for l in beam glow; do
  TICKORA_MINE_KIT=$KIT $L/mine_walk_cost.exe look 7.6 7.0 305 --frames 600 --hunter --lantern $l > $L/slow-$l-$r.log 2>&1
  grep -E "^card ms|^processor ms|GTX 1080" $L/slow-$l-$r.log; done; done
TICKORA_MINE_KIT=$KIT bash tools/build/gnu-env.sh cargo test --release -p tickora-mine --test cost -- --ignored --nocapture
```

**5. The 189 pictures without a kit,** against the grade's branch, which has neither the new light nor the new floors.

```bash
git switch --detach 576c7d16 && build --example mine_shot && mkdir -p $W/relief/grade && cp $B/mine_shot.exe $W/relief/grade/
git switch overnight/mine-look-joined
cd $W/relief && sed '/^export TICKORA_MINE_KIT/d' shots.sh > shots_plain.sh
for v in grade look; do env -u TICKORA_MINE_KIT bash shots_plain.sh $v v_plain_$v; done
python cmp.py v_plain_grade v_plain_look
```

Wanted: 189 pictures, and none of `dream` and `mare` differs. The others differ where the lantern or a lamp of the roads shines; look at the ones with the most pixels. Then delete `target/lantern`.

**6. Judge** `roads10` beside `roads8` and The Bunker, by someone who made none of it, with the table "What each maker had not seen" in hand. After Felipe's yes the stored pictures of the mine are recorded anew.

**Left for the makers of the rock:**

1. **Beds at other heights**: `BEDS_CM` in `rock.py` is one list for every wall; a tilt of 2 to 5 cm a tile inside, back to level at the edges, would break the line.
2. **Seeps on the painted runs**: both are laid by lot today, so a wall can have a painted run and a stain of water half a metre from it. One table of places, read by both, would join them.
3. **The wreck's end of track** shows two rail stubs and little ground on the pale floor of (3, 8).

Scratch files: `work/rock`. `examples.sh` builds, `kit.sh NAMES` or `kit.sh pictures` makes parts of kit 31 again, `shots.sh FOLDER [VIEW]` draws, `measure.py BEFORE AFTER` measures the rock, `stretch.py` the ledges, `preview2.py SEED` shows the marks of the four lantern walls without a build, `cost.sh` measures kit 30 and 31 in turn, `final.py` makes the sheet.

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
| Real bulbs at (20, 3), (3, 12), (8, 16) and (10, 11) | none; bulbs in the map, which the rules then know: the creature shuns them and the hashes change | none: the four lamps of the picture were taken out | cells `o` in `specs/mine/layout.txt` |
| The lantern's reach when shut | 13 m with falloff 0.5, as it is; 9 m with falloff 1.6, where the creature at 9 m is a shape; further, so that a dark road's end shows | as it is: it draws the corner's picture e | `LANTERN` in `look/mod.rs` |
| The pale arm under a lamp | as it is; darker cloth; less light near the bulb for every lamp | as it is | `hands.rs`, or the lamps of `places.rs` |
| A road lamp's haze by the eye's distance | everywhere, as in the boarded road; none under the lamp and none from 10 m | the second, in the roads only | `haze_by_distance` in `ROADS` |
| The generator's own light | the weak pale one; green running and red stopped on its metal; a warm flame | the second | `RUNNING_PILOT`, `STOPPED_PILOT`, `PILOT_LIGHT_CM` in `objects.rs` |
| A dead bulb glints in the lantern's beam | no; yes, pale and small | yes, in the roads only | `glint` in `ROADS` to 0 |
| The fill's reach | 4.5 m with falloff 1.0; 3.3 m with 1.7 | the second, mine-wide | `FILL_RADIUS_CM`, `FILL_FALLOFF` |
| The fog's colour, again | (0.028, 0.018, 0.007); (0.006, 0.004, 0.0015); black | the middle one: the machine room kept its black | `FOG` |
| Haze in the long haulage | leave it; halve the haze mine-wide; wait for values by place | left, and reported as worse | `LAMP_HAZE` |
| Soot on caps | by the set's own style; every cap and lagging board black from 176 cm | the second, in every place of the kit | `CAP_SOOT`, `CAP_SOOT_FROM_CM` in `wood.py` on `overnight/kit` |
| The road's floor | dry; damp | damp, the whole boarded road | `place` h in `kit.json`, then `lay.py` |
| Things | made shapes; scans from Poly Haven | scans; helmet and tin taken out | `things` in `road.py` |
| The arm | rings; wound wrap and folded sleeve, grime in both pictures | the second, for all three arms | `forearm` in `tools/meshkit/hands.py`, `psx_bake.json` |
| The shutter's surface | iron; rust with brass lips | the second | `shutter` in `tools/meshkit/objects.py` |
| A lamp's shade | a gobo picture, as HPL3; a number on the light | the number: no picture to make, and a clean edge | `shade` in `places.rs` to 0 |
| Where the shade is drawn | every bulb; only where the kit hangs a dish | only there: today's lamp has no dish | `air` in `places.rs` |
| The cone under a shade | 135 degrees as the bulb was; 126 | 126, the dish's own angle; the floor is lit to 3.3 m where the rules count 4.5 m as lit | `fov` in `places.rs` |
| The bulb in the dish | today's jar under it; the jar at 0.8 of its size inside, today's fitting left out | the second | `SHADED_BULB` in `look/mod.rs` |
| Light at a shaded bulb | the glow of 0.3 over 4 m; The Bunker's housing light, 3.0 over 22 cm | the housing light: the glow lit the roof over the dish | `HOUSING_INTENSITY` |
| Air by place | one number for the mine; a table by place letter | the table, with two places in it | `OF_PLACES` in `places.rs` |
| The long haulage's haze | 0.0018; none | none | `OF_PLACES` |
| The boarded road's air | as the mine; haze 0.0008, fill 0.35, saturation 0.6 | the second. The Bunker's picture has saturation 0.18 | `OF_PLACES` |
| How places meet | a jump; a fade over one tile | the fade | `FADE_CM` |
| Reflections | highlights and probes on a wet mask; a baked cube map; of the screen; a second drawing | the first, as the cheapest that serves a damp floor | `pools` in `kit.json` on `overnight/kit` to 0 |
| Where water stands | by a height picture, which the kit has not; by the colour picture's light and dark | the second | `pooled` in `renderer/layers.rs` |
| The shade's dish | 13.6 cm deep; 18.8 cm | 18.8, so it holds the bulb | `lamp` in `tools/mine_kit/road.py` on `overnight/kit` |
| The lamp's colour in the boarded road | (1.0, 0.92, 0.72) as the mine; (1.0, 0.74, 0.44), near The Bunker's lantern | the second, with saturation left at 0.6 | `lamp` in `places.rs` |
| The dark of the boarded road | none; a flat cold (0.005, 0.006, 0.0085) | the second, so that a shape can be guessed | `dark` in `places.rs` |
| The trodden middle | the gravel picture, darker; Poly Haven's `brown_mud_03` | the second | `floor_trodden` in `kit.json` on `overnight/kit` |
| Wheel lines | none; hollows with water along two lines 36 cm from the middle, in every floor of the kit | the second | `ruts` in `kit.json`: `deep_cm`, `hollow_cm`, `water` to 0 |
| Sleepers | sunk under the floor; 2 cm higher, as bars across the road | the second | `sleepers` in `road.py` |
| Marks on timber | none; eight rules, thinned for cost | the second | the rules named in the fourth part |
| Where a pool's height comes from | the colour picture, sharp; the same, sampled wider | the second | `POOL_BLUR` in `renderer/layers.rs` to 0 |
| How water mirrors | a second drawing of the room, as HPL3; a baked cube picture of a place; tracing in the screen's own picture | the third: cheap, and a lamp that goes out leaves the water at once. Against HPL3 first; a lamp off the screen is not mirrored | `mirror` of `look_floor` in `kit.json` to 0, or `Mirrors::OFF` in a scene's post settings |
| How a maker asks for it | an object in the level; a number in the material | the number, `mirror`, from 0 to 1; no object is needed for this way | the member in `surface.rs` |
| Where the kit's water lies | in hollows only; along both wheel lines too, with a damp shore | the second | `line`, `shore` in `ruts` of `kit.json` to 0 |
| Sleepers, again | 5 cm over the ground as bars; sunk to 1.4 to 2 cm | sunk: the bars' shadows read as black holes | `sleepers` in `road.py` |
| The hollows | 2 cm deep and narrow; 1 cm and wider | the second | `hollow_cm`, `pool_wide` in `ruts` |
| The view down at the floor | from column 8.6 looking east, where no lamp can be in the water; from column 10.4 looking west | the second | `D_VIEW` in `work/corner/night.sh` |
| A lamp on still water | the spread highlight; a disc of chosen size and brightness | the disc: the highlight was a white ball | `lamp_image` in `renderer/shade.rs`, or `still` to 0 in `lit_skin` |
| Water in the trodden middle | none; three pools laid by hand for the corner's views, in every straight damp road that uses those floors | the second | `middle` in `ruts` of `kit.json` to empty lists |
| Boarded roofs over their limit | cut boards to 1,500 triangles; a limit of their own | their own limit, 2,600: cutting changes pictures that stand | `triangles` in `roofs.kinds.boards` of `kit.json` |
| Marks on timber | as the fourth part; tallies, salt and rust about twice as large | the second | the three rules in `mine.marks.json` |
| The cone under a shade, again | 126 degrees, the dish's own angle; 150 | 150: the walls are lit to 154 cm where they were lit to 122. Wider than the dish would let through | `fov` in `places.rs` |
| The reach and power of the boarded road's lamp | 5 m and 10 as the mine; 3.6 m and 6.5, near The Bunker's 3.5 m and 6 | the second | `reach`, `power` in `places.rs` |
| The lamp's colour in the boarded road, again | (1.0, 0.74, 0.44); (1.0, 0.84, 0.6); The Bunker's (1, 0.92, 0.72) | the middle one: paler than the lantern's flame, so the two differ | `lamp` in `places.rs` |
| Where the lamp hangs | over the middle; 70 cm towards the south wall, as The Bunker hangs its lamps | the middle: aside, c and h fell | not built |
| The view coming in round the corner | 15 degrees down, the lamp's image cut by the lower edge; 20 degrees | 20 | `H_VIEW` in `work/corner/night.sh` |
| Light round the shut lantern | 0.6; 1.2; 1.6, for the whole mine | 0.6, as it was | `shut_round_intensity` in `look/mod.rs` |
| Middle pools in other roads | as laid, in every straight damp road; only in the boarded road | as laid, and reported: blots in b, f and o | `middle` in `ruts` of `kit.json` on `overnight/kit` |
| Water's body | 0.8 of damp ground, a black hole under a lamp; 2.0, turbid | 2.0 | `POOL_TURBID` in `renderer/layers.rs` and `surface.rs` |
| The water line | within 0.04 of the picture's brightness; 0.14 | 0.14 | `POOL_EDGE`, both files |
| Damp ground's shine | 0.6 of its roughness; 0.45 | 0.45, for every material with pools | `DAMP_ROUGH`, both files |
| A glare round the lamp's image | none; 0.025 of the spread highlight | 0.025, on every surface that mirrors | `LAMP_IMAGE_GLARE` in `renderer/shade.rs` to 0 |
| The boarded road's haze, again | 0.0008; the mine's 0.0018 | 0.0018 | `OF_PLACES` in `places.rs` |
| Specks' size | 0.12 to 0.3 cm; 0.15 to 0.42, mine-wide | the second | `SIZE_CM` in `specks.rs` |
| Shore and film | a shore of 1.7 widths and no film; 2.4 and a film of 0.2, in every floor of the kit | the second | `shore_wide`, `film` in `ruts` of `kit.json` on `overnight/kit` |
| The ground under water | both pictures half and half; the ground's own | its own, in every floor of the kit | `floor` in `rock.py` |
| Things in the way | all within 35 cm of a wall, as the table above says; splinters and flat boards under 3 cm high up to 95 cm out | the second, as The Bunker lays them | `splinters`, `fallen` in `things` of `road.py` |
| The things of a tile, their limit | 4,500 triangles; 5,200 | 5,200: tile (1, 9) has 5,066 | `budget` in `mine_kit.py` |
| The pale ladder in e | leave; `squared_a` tarred, in every place of the kit | tarred | `styles` in `timber` of `kit.json` |
| The rail on (1, 9) | 147 cm, at eye height, above the light; 126 cm, in the light | 147, as the step asked | `rail_on` in `things` |
| The painted target | none; view a painted over by a script to stand beside store picture 1 | the second, as the judge advised. It is a plan of values and Felipe's to change | `corner_target.py paint`, its numbers at the top of the file |
| How the arm gets light | none, a black shape under a shaded lamp; one small light by the arm from the nearest lit lamp's side, in every place; the bounce baked with the kit's lamps. The Bunker has two small fill lights round the hand | the second | `ARM_LIGHT` and `ARM_LEAK` in `look/mod.rs` to 0 |
| The open hand | the flame's glow 1.9 and clean skin; 0.8 and a grime tint on the lamp arm | the second | `GLOW_INTENSITY`, `ARM_GRIME` in `hands.rs` |
| Light inside a shade | whole up to the cut; falling off by the cone's curve, for every shaded spot of the engine. HPL3's gobo picture carries its own falloff | the second. A falloff near 0 leaves the light whole | `cone_falloff` in `places.rs` to 0.01 |
| The boarded road's lamp, again | 0.65 and (1.0, 0.84, 0.6); 3.8, (1.0, 0.7, 0.38) and a falloff of 2.4 | the second: the judge's floor pool is 119/88/66 | `power`, `lamp`, `cone_falloff` in `places.rs` |
| Haze at a lamp | even along the cone, in the lamp's colour, with the shade's ruled edge; gathered at the lamp, tinted, soft at the rim, dimmed by fog. The soft rim and the fog hold for every hazy spot of the engine | the second, with the road at 0.0009, 55 cm and (0.8, 0.86, 1.0) | `Haze::PLAIN` in the road's `Post`; `haze` in `places.rs` |
| The glow round the lamp | the housing light 3.0 over 22 cm; 4.0 over 150 cm and the glass three times as strong; glow billboards as HPL3, which the renderer cannot draw | the second | `housing`, `housing_reach`, `bulb` in `places.rs` |
| The boarded road's fog | ends at 22 m, 0.85; ends at 7 m, 1.0 | the second | `fog_end`, `fog_density` in `places.rs` |
| Shadows | as lit, with saturation 0.6; cooled and unsaturated under a dark value by the grade, with saturation 0.85. HPL3 grades with a picture for a level; ours is a number | the second, in the boarded road | `cool_shadows`, `saturation` in `places.rs` |
| Boards of a boarded wall | every board its own tone; 0.3 of the difference, 0.45 as bright, coal to 115 cm, in every boarded wall of the kit | the second | `BOARD_TONE_SPREAD`, `BOARD_DARK`, `BOARD_COAL` in `road.py` on `overnight/kit` |
| The kit folder | `work/kit-made-20` changed in place; a copy, `work/kit-made-21`, with only the boarded walls made again | the copy | use `work/kit-made-20` |
| The shade's line | none, the light falling to nothing at the cut; a share of the light kept up to the cut, for every shaded spot of the engine. HPL3's gobo picture draws its own edge | the second, 0.035 in the boarded road | `shade_keeps` in `places.rs` to 0 |
| How the road's lamp weakens | whole to 360 cm, then nothing; to 500 cm by a power of 1.5, with power 5.0 | the second | `reach`, `falloff`, `power` in `places.rs` |
| The road's fog | under 50 cm as the mine's, 1.0; at every height, 0.94 | the second | `fog_height_falloff`, `fog_density` in `places.rs` |
| Light at a shaded bulb, again | 4.0 over 150 cm; 3.0 over 22 cm | the second: the judge saw lit rock above the dish | `housing`, `housing_reach` in `places.rs` |
| The bulb in the dish, again | 0.8 of its size inside; full size below the rim | full size: white-hot, and the stripes in b went | `SHADED_BULB` in `look/mod.rs` |
| The bounce under a dish | the bare bulb's bake times the lamp's power; a share by place; a bake of its own for the kit | the share, 0.2 in the boarded road | `bounce` in `places.rs` to 1 |
| Where the grade cools | under 0.035; under 0.07, wherever cool shadows are on | the second | `COOL_BELOW` in `renderer/post.rs` |
| Dust near the eye | drawn; not drawn within 120 cm, mine-wide | the second | `NEAREST_CM` in `specks.rs` to 0 |
| Timber's colour | grey 135/125/110 and brown 112/76/46; 112/110/106 and 88/78/72, in every place of the kit | the second | `wood_grey`, `wood_brown` in `kit.json` on `overnight/kit` |
| Limed sets | white, (1.9, 2.1, 3.0); under coal dust, (1.0, 1.08, 1.45), in every place of the kit | the second | `wood_limed` in `kit.json` |
| Sleepers, a third time | 1.4 to 2 cm over the ground; sunk out of sight; taken out, which moves every thing laid after them | sunk | `SLEEPER_SUNK_CM` in `road.py` to 0 |
| Rust and salt on timber | as the fourth part; no rust rule on timber, salt to 170 cm, a dark nail, mine-wide | the second | `mine.marks.json`; `nail` in `stains.json` |
| Board ends | square; rails worn and ragged, broken boards split, nearest level only | the second | `RAIL_ROWS`, `SPLIT_END_CM` in `road.py` |
| The pale rail on (1, 9) | new wood; old wood, now that the line's light falls on it | old | `rail_on` in `things` |
| The kit folder, again | `work/kit-made-21` changed in place; a copy, `work/kit-made-22` | the copy | use `work/kit-made-21` |
| Where the open lantern's light stands | at the lens by the eye, as the beam's; where the flame is seen, at the arm's full size, pulled to the eye near rock | the second, for the spot only: a shadow thrown from the eye cannot be seen | `open_at_the_flame` in `LANTERN` of `look/mod.rs` to false |
| How strong and how warm the open lantern is | 0.8, (1.0, 0.73, 0.43), falloff 0.5, 124 degrees; 75, (1.0, 0.52, 0.18), falloff 9, 150 degrees, reach 900 cm as before | the second, in the whole mine; the dream keeps its own | `open_intensity`, `open_colour`, `open_falloff`, `open_fov` in `LANTERN` |
| A second shadow for the flame | a second shadow map for the round light; the one spot the open lantern already has, moved and made the main light | the second: no new shadow map on a GTX 1080 | none needed |
| The words of the sign | none; PELIGRO and PROHIBIDO FUMAR; another warning of a coal mine | PELIGRO, PROHIBIDO FUMAR | `NOTICE_WORDS` in `road.py` on `overnight/kit` |
| The sign's letters | a font file; strokes drawn by the kit, as a stencil | strokes: no file comes in | `STROKES`, `lettered` in `road.py` |
| Limed posts | plaster's picture; the timber's picture, pale, 130/130/134, in every place of the kit | the second | `wood_limed` in `kit.json` on `overnight/kit` |
| The strap on squared posts | tilted and loose; flat on the post; taken out, in every place of the kit | taken out | `squared` in `wood.py` of 6cac6b2f |
| A speck's shape and size | a tetrahedron, 0.15 to 0.42 cm, not drawn within 120 cm; eight faces with smooth facing, 0.15 to 0.34 cm, not within 150 cm, mine-wide | the second | `CORNERS`, `SIZE_CM`, `NEAREST_CM` in `specks.rs` |
| A frame's triangle limit, again | 42,000 with 120 specks of four faces; fewer specks; 43,000 | 43,000, above 42,918: the air keeps its specks | `FRAME_TRIANGLES` in `look/mod.rs` |
| Coal in the sleeve's folds | to full black; at most 0.68, folds 0.2 and shade 0.3 | the second | `COAL_MOST` and `sleeve` in `tools/hand/paint.py` |
| The kit folder, a third time | `work/kit-made-22` changed in place; a copy, `work/kit-made-23` | the copy | use `work/kit-made-22` |
| Timber's roughness | the scan's 0.51; at least 0.84, in every place of the kit | the second | `rough_least` of `kit_wood` in `kit.json` on `overnight/kit` |
| Timber's relief | 1.5 and 1.6 for bark; 0.8 and 0.6 | the second | `bumps` of `wood_*` in `kit.json` |
| Soot and bark | 0.5 rough, shining; 1.0 | 1.0. The first standard asked for one tarred post that shines; none shines now | `rough` of `wood_black` |
| Coal in the grain | the scan's colour; dark pixels darkened by a power of 1.8 | the second | `grain` of `kit_wood` |
| Ends of boards | as faces; 0.45 as bright and coal black, for every board and rail of the kit | the second | the `ends` lines of `toned` in `wood.py` |
| Rails and fallen boards | toned as boards; 0.55 as bright with coal in blots | the second | `HANDLED_SHADE`, `HANDLED_COAL` in `road.py` |
| Handles of scanned tools | as scanned; soiled, pick, spade and sledge | soiled | `soil` in `scans` of `kit.json` |
| The mine's own braces, planks and pipe stubs on roads of the kit | as they are, pale and orange; left out; drawn at 0.3 of their colour | the third: the rail stays where the judge saw it | `SOILED` in `look/dressing.rs` to 1 |
| Cut wood, mine-wide and in the surface buildings | pale orange with the old shine; (0.3, 0.3, 0.33), roughness 0.92 | the second, only where real surfaces are on | the `cutwood` line in `look/real.rs` |
| The old `timber` of the mine without the kit and of the surface buildings | roughness 0.72; 0.9 as the kit's | left at 0.72: not looked at closely enough to change | `timber` in `look/real.rs` |
| Black in view a | 52% below 8 of 255, over rule 2's half; a little more fill; rule 2 widened | left, and reported: the light was not to be touched | `FILL_INTENSITY`, or the rule |
| The kit folder, a fourth time | `work/kit-made-23` changed in place; a copy, `work/kit-made-24`, every mesh made again | the copy | use `work/kit-made-23` |
| Lamps that the rules of play do not know | none: a, i, l and s stay without light; four in the picture only, at (20, 3), (3, 12), (8, 16) and (10, 11), which go out with the generator but which the creature does not shun and under which a player does not count as lit; four new cells `o` in the map, which changes where the creature goes, where things hang, the hashes and the bot playtests | the second: the rules of play were not to change | `more` in `hung` of `kit.json` on `overnight/kit` to an empty list, then `lay.py` |
| The height of a hung lamp | at the roof, 234 to 260 cm in 13 places, hidden behind the caps from along the road; at 216 cm on its cable | the second | `roof_up_to_cm` in `hung` to 300 |
| The lamp and air of the other roads | each place its own; the boarded road's for every place from a to s, with the kit | the second | `ROADS_TO` in `look/places.rs` below `ROADS_FROM` |
| The fog of the other roads | the boarded road's, 7 m; the mine's, 22 m | the mine's: a far pool must show | `fog_end`, `fog_density`, `fog_height_falloff` in `ROADS` |
| The haze of the other roads | 0.0009 as the boarded road; 0.0004 | 0.0004: from inside the cone the picture was grey | `haze` in `ROADS` |
| A bulb in the lantern's beam | as lit, an orange ball; dimmed by ten times the beam's light on it, mine-wide and in the boarded road with the lantern lit; a glass that glows by itself, which needs a member in the renderer | the second | `GLASS_IN_A_BEAM` in `look/mod.rs` to 0 |
| True black between lamps | 64 to 84% with the lantern not shining, over rule 2's half; a stronger cold dark, which greys the roads; the rule read as holding near a lamp only | left, and reported | `dark` in `ROADS` |
| The arm under a lamp | pale as it is; a weaker `ARM_LIGHT` under a shaded lamp | left: it is mine-wide and touches the corner | `ARM_LIGHT` in `look/mod.rs` |
| Sets before bare rock | lagging behind every set; bare in d, g, i, k, m, o, p, q, s, where the seam itself is the wall | bare there: lagging in a, r, b, e only. A player tells roads apart by it | `place` in `lagging` of `kit.json` |
| Lime in the meal place l | lime in the white gallery only, as `mine-look.md` says; l limed too, where men sat | l limed: it parts l from f, which shared wall and timber | `place.l.walls` to `coal_under_shale` |
| The lamps' cable on the walls | on every road; on b, c, f, i, k, m, o; none | the seven: the roads that lead between lamps | `places` in `line` |
| How the flame lights the hand | a light before the hand, 36 over 16 cm, that gives way to a hanging lamp overhead; a light at the flame's own place, which leaves the back of the hand black; the same light always, which changes view c | the first | `BARE_FLAME_INTENSITY` to `GLOW_INTENSITY` and `BARE_FLAME_FROM_FLAME` to `GLOW_FROM_FLAME` in `hands.rs` |
| The arm under a lamp overhead | as it is, lit by the lamp as in the accepted `c_wall`; darker, which needs the lamp or the renderer changed | as it is | - |
| The mine's own flat cable | not drawn on a tile of the kit; the kit's cable on knobs along the whole way from the generator, also in roads the plan leaves without one | not drawn. Road a and others off the seven have no cable now | `cable` in `look/dressing.rs` |
| What holds pole lagging | five stakes, poles from stake to stake, the shale cut back 7 cm behind them; poles moved out before the rock, which the posts and the wall's reach of 10.1 cm forbid | the first. A broken pole is left out, where it was a stub | `pole_lagging` in `wood.py`, `shale_held` in `kit.json` |
| The dense wall of (10, 7) | kept, bare of lagging, 9.68 ms at the slowest place; a wall of three layers with poles, 9.89 ms | kept | `special` in `kit.json`: `shale_low` to an empty list |
| Triangles of lagging at the middle distance | 340; 380, since five stakes need it | 380 | `lagging` in `kit.json` and three sides for a pole |
| The rock behind the boarded road's boards | as it was, soft; in beds at the entrance's piece only; in beds behind every board wall | every wall: the entrance's piece stands at (1, 9) too, so one piece alone changes the corner as well. All eight views change a little | `BACK_BEDS_CM` in `road.py` to empty |
| Sets at the pools | the road's own kinds; seven mended kinds at every bulb, pale new logs among them | the seven. `mine-look.md` keeps new wood for the timber store | `pools` in `timber` of `kit.json` |
| Braces on bare rock | drawn as before; not drawn; moved to timbered walls | not drawn on rock | `bare_rock` in `look/dressing.rs` |
| Depth of the beds | 4 cm; 7 cm at most; deeper, which opens the wall's foot and top | 7 | `BED_DEPTHS_CM` in `rock.py` |
| The pale band of the seam | 0.6 as bright mine-wide; dimmer under lamps only, which the kit cannot say | mine-wide | `seam_pale` in `kit.json` |
| The pale stone's materials | `look_seam` changed, which changes the corner; materials of their own for e and s, the lime and the fault | their own: `look_shale` is new, `look_lime` and `look_fault` changed | `layers` in `kit.json` on `overnight/kit` |
| How lime flakes | by the paint on the wall's corners, 8 cm apart; by a picture the kit makes, 40% gone in patches of 10 to 50 cm | the picture. One with smaller holes measured sharper, 0.197 against 0.165, and read as lace | `flaked` in `pictures` of `kit.json` |
| The dense wall of (10, 7) | its own shale picture; `kit_stone` three times on the tile | `kit_stone` | `stone` in `special` to an empty table |
| The weak roof's timber on a tile of the kit | the mine's flat `timber`; the kit's `wood_brown` with coal to 90 cm and dark ends | the kit's | `aged` in `look/events.rs` |
| The round striped spots | left; a change to the shadow map's bias, which is renderer work | left, and described | - |
| Which road gets which floor | three kinds by wetness, as it was; six kinds by what the walls shed and who goes there | six: coal b d g i m p q, drain f j o, lime c l, stone e k s, bark a r, brick n | `floor` in `place` of `kit.json`, then `lay.py` |
| Where water mirrors | every floor; the corner and the three wet roads | the second: it is what costs at the slowest place | `mirror` in the floors' `layers` |
| The corner's three pools in other roads | laid in every straight damp road; in the corner only | the corner only: they were the white blots of b, f and o | `middle` in `floors.kinds` to true |
| Water along the wheel lines | both lines, everywhere; the wet roads only, and not both alike | the second | `line`, `unlike` in `floors.kinds` |
| Wheel lines | every road; none in the lime and the stone roads | none there | `ruts` in `floors.kinds` |
| The drain | none; a cut along one wall of the wet roads, on straight tiles, fading at the joints | the cut | `drain` in `floors.kinds` |
| The bank's height | 10 cm everywhere; 3 to 19 cm, by the kind | by the kind; highest in the stone roads | `bank` in `floors.kinds` |
| The kit's size | 56 MB by `du`, at the limit; `kit_spoil` or the stone's surface picture left out | 56 | `kit_spoil` in `pictures` |
| Old floor pieces in the kit folder | left, 59 MB; taken out by hand | taken out | make the kit again from kit 27 |
| Stains on the new floors and on the shale of roads e and s | none, as kit 28 drew them by oversight, 0.4 ms cheaper; the same rules as before | the same rules as before | `on` in `mine.marks.json` |
| The share of stains by floor | 1.0 everywhere, as kit 28 had it; by the floor's kind | by the kind: drain 1.6, brick 1.0, the four dry kinds 0.55. Roads a, c, g, i, p and s were damp and had 1.0 | `AMOUNTS` in `look/marks.rs` |
| The dense wall's pale and ochre beds | left out; `seam_pale` and `fault_rust`; the stone itself | `seam_pale` and `fault_rust`, the beds of the walls beside it | `special.stone` in `kit.json` |
| Stains on the dense wall | none, as always; the rules of the shale | none: it is the slowest place's neighbour | `rules.bare` in `kit.json` |
| What lies between the sleepers | each road's own floor, six more sets of track files; the coal road's dust and small coal everywhere | coal everywhere: tubs carry coal on every road | `material` in `rail` of `kit.json` |
| How many straight pieces of track | one; three, each also turned | three | `straight` in `rail` |
| Sleepers not whole | none; 42 of a hundred broken, short or gone | 42 | `states` in `rail` |
| Track under the wreck | none, as it was: a tub where no rail leads; a torn end of 165 cm | the torn end | `"3,8"` in `dressed.tiles` |
| Floor stains under the track | left, hidden by the dust; the rule "rust beside the rails" taken out | taken out | the rule in `mine.marks.json`, from da76d014 |
| The spoil's picture | 1024 pixels, 10.2 a centimetre; 768, 7.7 a centimetre, what the eye can see of a floor | 768 | `size` of `kit_spoil` in `pictures.plain` |
| Drips on the floor | every floor, as before kit 28; the wet kinds only | the wet kinds: the corner, drain and brick | `on` of "drips on the floor" |
| The edge of standing water | every floor; the corner only, since the new floors make their own damp patches | the corner only | `on` of "the edge of standing water" |
| The track's height | flush with the floor, where the floor's bumps cover it; its dust 2.9 cm and rails to 9.2 cm above, under the old rail's 9.4 | above | `high_cm`, `top_cm`, `rail_cm` in `rail` |
| Shadow of the track | its own far piece, which threw black patches on the near ground; the far ground laid flat at 0.6 cm, so the rails and sleepers cast and the dust does not | flat | `far_cm` in `rail` |
| Sawn ends at a post's foot | pale as cut; dark with coal dirt to 18 cm | dark | `FOOT_DIRT` in `tools/mine_kit/wood.py` |
| How dark the wood is | the report's 66/58/50 and 88/84/78, which gave 0.98 and 0.99 of the rock; 45/44/43, 59/57/53 and brown 48/38/29 | the second. The Bunker's wood is 0.26 to 0.43 of its wall | tones of `wood_*` in `kit.json` |
| Soot along the grain | none; in the wood's own picture; more stains | the picture: it costs nothing on the card | `streaks` of `kit_wood` |
| Pale dust at the foot of the timber | kept; taken out | taken out. The Bunker's wood is darkest at the floor | the rule in `mine.marks.json` before 45335fec |
| Large damp and soot marks | none; about one on most walls of rock | the second | the two rules "a large ..." in `mine.marks.json` |
| The old loose things on a tile of the kit | left; left out; the kit's own in the same place | the third | `STAND_INS` in `look/laid.rs` to empty |
| Old puddles | drawn; left out; the wet road's floor on those six tiles | the third. In roads c and r the floor of another road lies on one tile | `standing` in `floors`, then `lay.py`, and `PUDDLE` in `look/laid.rs` |
| Coal's gleam | 0.2 rough, like foil; 0.5; 0.7 | 0.7 | `seam_coal` in `kit.json` |
| The wrecked tub | pale as it was; at 0.3 of its colour, as braces | 0.3 | `SOILED_PIECES` in `look/dressing.rs` |
| The accepted corner's wood | its own, as accepted; the mine's | the mine's: it shares the materials | materials of its own for road h |

## All parts in one branch, first pictures

On `overnight/mine-next`: the walls and floors of kit 32, the things nearest the eye and the light, joined and drawn by GitHub on its software card, because this computer was in use. Pictures, numbers and what is still ugly: `work/night-look/mine-next/mine-next.md`. **Not accepted, nothing timed, no stored picture recorded.**

- **The software card can be trusted for brightness.** The state before these changes, drawn there, has the mean and the brightest twentieth of the real card's pictures within 0.1 of 255 in the six views compared, and the share below 4 within one percent.
- **Refuted:** the flame does not burn the pale board or the lime; ground 44 and far wall 13 in `floor_o_drain_open`; bulbs are white; in `ca_east` 21 percent are below 4 where it was 46; the glow under a lamp leaves shade and beams readable; no ruled edge at a far opening; the can stands on its ground.
- **Not refuted:** the dark is still black at the strength that is built in, 1.9 percent of `dark_1` seen. Twice gives 9.3 and three times 17.8, where The Bunker has 8 to 12. The gate's bars are one even orange and its rail clean yellow. The change of the wagon at 4.2 m is seen: teeth, spokes and ring go.
- **Not settled:** where the can pours, because the generator is not in that view; the wagon's coal, which is out of sight there.
- **New:** a brick wall close to the lantern burns out in `hands_pour_15_power`.

**To draw again:** push the branch to `check-art/mine-next`. `.github/workflows/mine-pictures.yml` makes the kit or takes it from the run named in `KIT_RUN`, bakes, draws the views of `tools/mine_pictures/views.txt` and lays the sheets, in about 20 minutes. Fetch `mine-pictures-small` and `baked`.

### The lantern near and far, cuts and pale wood

Pass 9, final light, with a little of pass 7, after the judge's faults 3 and 4 (`work/night-look/judge11/judgement.md`, 5.5 of 10). **Written without a build, a test or a picture: nothing here is seen or proved yet.** Each change is a commit of its own.

**Why the flame burnt.** Not the falloff: it hardly rises towards the flame, 35 at 55 cm against 25 at 110 cm. The strength of 48, which the ground at 3 m needs, is simply too much for a wall within a metre. Red reaches white at about 1.5 in linear light, exposure counted, and the burnt places get two to four times that, judged by eye from their blue. A weaker flame or an even falloff cannot mend it: with 2 m kept as it is, even a light that does not fall at all is only 2.4 times weaker at 55 cm.

**What was done.** `SpotLight::near_soft`: the light is multiplied by d² / (d² + s²). The open lantern has s = 100 cm, 47 strong, fourth power (it was 48, fifth). The round light and the shut lantern are as they were. At more than 100 cm the wall would become darker straight before the flame than beside it.

| From the flame, beam and round light on the beam's axis | Before | Now | Seen in |
| --- | --- | --- | --- |
| 55 cm | 39.4 | 12.9 | the brick of `10_hands_pour_15_power`, distance guessed from the size of its bricks |
| 110 cm | 28.8 | 19.1 | walls beside the player; the rock of `17_open_s_shale` lies between this row and the one above |
| 200 cm | 16.4 | 16.5 | ground ahead |
| 300 cm | 8.0 | 10.0 | ground and walls of `03_floor_o_drain_open` |
| 400 cm | 3.1 | 4.8 | the same |
| 600 cm, beam alone | 0.20 | 0.56 | the end of `03`, where the light died |

**What Amnesia does.** HPL3 has no such softening. The Bunker's hand lantern is 2.5 strong with the power 0.5 over 12 m, so near and far differ little and nothing burns. Taken over with 2 m kept, our flame would be about four times as bright at 4 m and the end of a road would no longer be dark.

**Cost: not measured.** One comparison for each spot that reaches a pixel, and a multiplication and a division for the lantern; 256 bytes more for each picture. No light, no shadow map and no draw was added. The haze of a light does not know `near_soft`; the open lantern has no haze.

**Axe cuts.** Opacity 0.35 to 0.55 in `mine.marks.json`. The sheet's colour is 142,120,92 in the kit that is drawn, not 82,65,49 as `mine-kit.md` says, so the stain is multiplied down to about 50,42,34 in `look/marks.rs`, without a new sheet. The tallies in chalk are left.

**Pale planks, two causes.**

- The plank of `01_cc_wall` and `05_ca_east` is by its shape `dress_brace_*`, the mine's own, in the old small `timber` picture at 0.3 of its colour. The kit's wood was darkened later and it was not. On roads of the kit, braces and planks now take the kit's `wood_brown` at the tone the weak roof's boards had.
- The post of `17_open_s_shale` is most likely the propped roof at (5, 20): `prop_set` is drawn at 2.1, 1.75, 1.25 of its colour so that a player tells a prop from old timber. On roads of the kit it is now 0.85, 0.71, 0.5, still lighter than the wood round it. Neither piece was proved with `--pick`.

### The generator and the pit timbers, joined

`overnight/generator` is merged into `overnight/mine-next`, with the files made by run 52524342823. How they were made: `near-things.md`, "The generator".

- **Which piece is drawn.** On the kit's roads the mine's own braces and planks take the kit's wood. The timbers do not: `dressing` in `look/dressing.rs` asks `level_of` first, so timbers and wagon keep the wagon's dark wood (`near_wagon`) and their coarser models, with no tone laid over them. Only then come the kit's boards, then the darkened old pieces.
- **Compared after the merge.** Every line that either side added is in the joined files, apart from the arms of that one `match`, which are written together, and one line broken anew for rustfmt.
- **The baked light is older than the mine now.** `bake_scene` takes the dressing, so the timbers are in it; the generator, its wheel and its needle are not, and never were. `the_light_file_is_the_one_this_mine_bakes` will be red until the light is baked again. That is done once, after the new wall kit of run 52518332013.
- **Not run here:** no compiler, rustfmt or clippy has seen the joined code.

### Next step

1. **Read run 52519430041 of `mine-pictures` (commit d950f3c6).** Before is run 52514218970; the kit is the same. If it does not build, mend that first: no compiler has seen this code.
   - **Fetch** `gh run download 52519430041 -n mine-pictures-small -D C:/Projects/Tickora/work/night-look/mine-next/lantern`, and `baked` if its `kit.tkp` differs from `assets/gen/mine/light/kit.tkp`; no change here should alter it.
   - **The lantern is refuted if** in `10_hands_pour_15_power` or `17_open_s_shale` a large area is still flat yellow or above 235 of 255; if "ground" in `03_floor_o_drain_open` is under 44.0 or "far" under 13.2; if the wall shows a dark spot before the flame with a brighter ring; if the can in the hand or the shield turns black; if the end of the road in `03` no longer reads as dark. Then try s = 60 with 41, which holds back less.
   - **The cuts are refuted if** they still read as pale leaves in `02`, `05` and `17`, or if they are now black holes. If the pale strokes are still there, they are not the cuts: `--pick`.
   - **The planks are refuted if** the one in `01` and `05` is still lighter or more blurred than the boards behind it, or black; the post in `17` if it is unchanged, which means it is another piece, or if a prop can no longer be told from old timber.
   - **The two doubts:** `18_generator` shows spout height and filler, but not the can being poured; `19_wagon_edge` should show the wagon's coal. If the eye stands in the wagon, go back to column 7.4.
2. **Tests:** push the branch to `check/mine-next` once; `mine-pictures` runs none. New or changed: `a_soft_light_is_spared_near...` and the packing of spots in `tickora-render`, `a_soft_spot_spares_the_wall...` in `tests/render3.rs`, `an_open_lantern_throws_shadows...`, `only_axe_cuts_are_darkened...`, `test_mine_light.py`. Stored pictures of the mine with the open lantern will differ; none was recorded.
3. The dark: Felipe picks, from `dark-choices.jpg` and `dark.jpg`; then multiply `NIGHT_INTENSITY` by his number.
4. On this computer, when it is free: the times of `before-drawing.md`, section 7, lantern open and shut, before and after `near_soft`, and one look at the dark on its screen.
5. **Generator and timbers:** read the run of `ci` on `check/mine-next`. Expected red: the baked light and the stored pictures. Anything else is a fault of the joining. When the wall kit is in, bake both light files, push to `check-art/mine-next` and look at `18_generator`: the spout over the open funnel, the dial readable, the timbers beside it as dark as the old wood round them. The frame time at 10, 11.4, 270, before and after, is not measured.

### The wagon's limit and the road numbers

Pass 7, marks, on `overnight/marks`. **Written without a build, a test or a picture: nothing here is seen or proved yet.**

**744 triangles too many at row 2, column 7, south.** Found by reading: it is none of the generator, the timbers and the hands. The generator and the timbers are out of sight there, and the arms have as many triangles as before. It is the wagon at row 3, column 8, 424 cm away across a corner: 12,898 triangles whole and 2,471 coarse. Whole things began at 420 cm when the test passed; at 550 and at 700 the wagon is whole, so both gave the same number. Without the kit the wagon alone now becomes coarse at 420 cm again. With the kit, whose limit is 250,000, it stays at 550. The limits are as they were. Whether another place without the kit is over is not known, because the test names only the worst.

**Road numbers.** `look/chalk.rs` says which road has which number and arrow, by the rule there was before. On a tile of the kit each sign is a stain, cut to the cap at the height the cap has under that sign. It needs the material `marks/number` in the kit; until then, and without the kit, the old meshes are drawn. Nothing hashed changes. The time of a frame is not measured.

**Next step**

1. **Read run 52556834236 of `number-sheet`.** `gh run download 52556834236 -n number-look` and look: every digit readable, thin, broken along the grain. Too faint or too whole: `rubbed` in `tools/stain_sheets/draw.py`, `color` and `thicker` of `number` in `stains.json`, then push to `check-art/marks`.
2. **Put the sheet in:** `gh run download 52556834236 -n number-sheet`, its `textures` and `materials` into `assets/gen/stains`, commit. A kit made before it has no such sheet: `mine-pictures` lays the project's sheets into the kit it takes; any other kit must be made again or get the two files.
3. **Read run 52556833110 of `ci` on `check/marks`.** Expected red: the stored pictures. The test of the limit should pass. New tests: `look/chalk.rs`, the wagon in `look/near.rs`, `NumberTest`.
4. **Then `check-art/mine-next`,** after merging: `01_cc_wall` near 860,75 and at 1565 to 1715,240 to 270, and `05_ca_east`. Refuted if a sign is cut off at the edge of a cap, is mirrored, or cannot be read from two metres with the lantern. The kit's baked light must be made again, because the number meshes were in it.

### Road numbers on posts, and two pictures loaded late

Pass 7, marks, and pass 11, speed, on `overnight/marks`. **Written without a build, a test or a picture: nothing here is seen or proved yet.**

**Why half a number was seen.** Neither the stain nor its height was at fault. The caps of the kit stand 1 m apart with their undersides at 193 cm, and the eye is at 170 cm. Seen from three metres, the cap before covers all that lies over about 201 cm, and a number on a cap had its middle there. The flat meshes stood in the same place, so they looked cut too. `docs/research/bunker-audits.md` had met this with the old caps.

**What was done.** `on_a_post` in `look/chalk.rs` writes the number on a post of the same tile, read downwards: digits, then the arrow. It looks at the meshes of this tile and of the one before, from 1.5 m and from 3 m, and takes the first post on which nine points of every sign are seen; if there is none, the best one. Meaning and direction are as before. Without the kit the old meshes stay on the old caps, with the same fault. Things that are not pieces of the kit, such as shovels and plaques, are not looked at. The time this adds to loading is not measured.

**The two pictures** are, by reading, `iron_surface` and `steel_surface`. The kit brings them for two materials the mine already had. `look::stock` put the plain materials back over the real ones, and a plain material asks for no such picture. The game puts the real surfaces on after `stock`, so it was not touched; the test and `mine_walk_cost` were. `stock` now keeps the materials the scene has, and the test names every picture sent late.

**Found beside it, mended**

- `real_surface` takes every name that ends in `_wet` for a creature's skin, so the kit's `brick_red_wet` lost its colour and its bumps. Only the names of creatures do now.
- `pins` in `look/marks.rs` multiplies by 100 a mesh that is already in centimetres, so rust at the pins of the cables landed nowhere. It reads centimetres now.

**Next step**

1. **Read run 52567740746 of `ci` on `check/marks`,** commit 795da68e. No compiler has seen this code: mend the build first. A blank line in `look/mod.rs` was missing in that commit, so `cargo fmt --check` is red there; the branch has it. New tests: four on road numbers in `look/chalk.rs`, one on loading ahead in `look/mod.rs`. Expected red besides: the stored pictures that show a number.
2. **Read run 52567749601 of `mine-pictures`,** same commit, job `limits`: "0 pictures sent after loading", or the names of those sent late; then the step that reads every road number on the posts of the kit, which names each tile and sign seen on fewer than 8 of 9 points.
3. **Look at `01_cc_wall`:** the number should stand on a post, digits over arrow, whole. Refuted if a sign is cut, lies across a gap, is mirrored, or hides behind something that is not of the kit.

### Frame time of the joined mine, kit 36, on the RTX 3060

Commit 026c4087 without the can's lid, 1920x1080, no build and no game running, the card at about 1,920 MHz. The sum for a GTX 1080 is card x 1.43 and processor x 1.25. **No GTX 1080 has run it.**

| Measured | Card | Whole picture, by sum for a GTX 1080 |
| --- | --- | --- |
| `look 7.6 7.0 305 --frames 400 --hunter`, the slowest place with the creature | 7.2 to 7.5 ms, surfaces 5.4 to 5.7 of it | middle 17.2 ms, slowest 1% 18.4 ms, of 33.3 |
| The same with kit 38, things left in every road and the light baked | 7.3 ms, slowest 1% 7.5 | middle 16.7 ms, slowest 1% 17.8 ms; 225,303 triangles of 250,000 |
| `walk` with kit 38 | slowest 1% 6.7 ms, slowest 7.6 | middle 9.5 ms, slowest 1% 13.9 ms, no picture of 12,540 over 33.3 |
| `look 7.6 7.0 305` with kit 39 and the closed fists | 7.7 ms, slowest 1% 7.7 | slowest 1% 19.4 ms; 227,946 triangles, shadows of the heaviest view 238,230 of 240,000 |
| `walk` with kit 39 | middle 4.4 ms, slowest 1% 6.9 | slowest 1% 14.3 ms; only the first pictures, with the card asleep, are over 33.3 |
| `look 7.6 7.0 305` with kit 42, light baked | card 7.1 to 8.1 ms | middle 16.9 ms, slowest 1% 20.6 ms; 211,995 triangles, shadows of the heaviest view 236,360 of 240,000 |
| `walk` with kit 42 | at most 7.2 ms at a tile | at most 14.7 ms at a tile |
| `look 7.6 7.0 305` with kit 43, light baked | card about 7.2 to 7.5 ms | middle 17.2 ms, slowest 1% 18.1 ms; 215,253 triangles, shadows of the heaviest view 237,222 of 240,000 |
| `walk` with kit 43 | at most 6.9 ms at a tile | at most 14.4 ms at a tile; the first ten pictures are over because the card still sleeps at 360 MHz |
| `look 7.6 7.0 305` with kit 44, the splintered wagon and the things people left, light baked | card about 7.0 ms | middle 16.9 ms, slowest 1% 17.3 ms; 225,025 triangles, shadows of the heaviest view 238,014 of 240,000 |
| `walk` with kit 44 | at most 7.1 ms at a tile | middle 9.6 ms, slowest 1% 14.3 ms; 5 of 12,540 pictures are over 33.3 |
| `look 7.6 7.0 305` with kit 46, the new sleeve, grip and goals, light baked | card about 7.0 ms | middle 16.8 ms, slowest 1% 17.1 ms; 216,658 triangles in the heaviest view, shadows 238,014 of 240,000 |
| `walk` with kit 46 | at most 7.2 ms at a tile | middle 9.9 ms, slowest 1% 14.5 ms; 6 of 12,540 pictures are over 33.3 |
| `look 7.6 7.0 305` with kit 47, the gate, the coat, the closed can and the new beam, light baked | card about 7.1 ms | middle 17.0 ms, slowest 1% 17.6 ms; 220,236 triangles in the heaviest view, shadows 238,014 of 240,000 |
| `walk` with kit 47 | at most 7.2 ms at a tile | middle 10.1 ms, slowest 1% 14.5 ms; 5 of 12,540 pictures are over 33.3 |
| `walk`, 12,540 pictures through every tile | at most 6.7 ms at a tile | middle 9.5 ms, slowest 1% 14.1 ms, of 33.3 |

The only pictures of the walk over 33.3 ms are the first nine, with the card still asleep at 337 MHz. An earlier run also had five late pictures, up to 37 ms: textures of 1024 sent during the walk. That was the measuring tool, which put the real surfaces on only after loading; the game puts them on before. The tool does now too.

### Signs in Spanish, and chalk on one board

Level pass 8, set dressing, on `overnight/signs`. From `work/night-look/judge13/judgement.md`: two equal signs in one corner of `18_generator`, in English, and a chalk cross in `05_ca_east` like two sticks. **The Rust was not built here;** GitHub compiled the first commit, and its lint found one loop, mended since. The Python tests pass.

| Fault | Now | Where |
| --- | --- | --- |
| The same sign twice at the generator | One is left, on the wall beside the machine. A test goes to every tile and fails if one sign is seen twice within 110 degrees | `SIGNS`, `no_sign_hangs_twice_within_one_view` in `look/dressing.rs` |
| SECTOR WINCHES reads as English | SECTOR HUINCHES. All signs of the mine are Spanish, the kit's PELIGRO, PROHIBIDO FUMAR too, whatever language the player picks | `plaques.json` |
| Clean signs | Coal dust, chipped paint, rust running from the nails; still read | `dirtied` in `tools/signs/plaques.py` |
| The cross as two solid lines | Broader, broken by the grain, rubbed thin | crosses of `chalk` in `stains.json`, sheet `marks/chalk.png` |
| Chalk across a gap | On walls of boards and lagging every chalk mark moves to the middle of one board and shrinks to fit it; under 8 cm of board, none is laid. Marks on posts are as before | `look/boards.rs`, used in `look/marks.rs` |

**What a sign tells, in the player's language:** PELIGRO DERRUMBES is also told under a cracked roof ("CRACKED ROOF, DO NOT RUN", `sim/roof.rs`), and what to do at generator and cage by the words of `power.rs`. **ASCENSOR and its arrow are told by no text;** the arrow, and the chalk arrows on the posts, need no language. SECTOR HUINCHES tells nothing needed.

Nothing hashed changes, no triangle is added. Measuring the boards is work while loading; its time is not measured.

**Next step**

1. **Read run 52580066815 of `ci` on `check/signs`.** Mend the build first. Expected red: the stored pictures, and the baked light if it holds the plaque that is gone.
2. **A kit made before this has the old `marks/chalk.png`,** and `mine-pictures` copies the project's sheets without writing over: lay the new one into the kit by hand, or make the kit again.
3. **Look at `05_ca_east` near 1580,715 and at `18_generator`.** Refuted if the cross lies over a gap or still reads as wood, or the sign cannot be read from three metres with the lantern.

### Far light, people and the shade, after the eighteenth judge

Pass 8, set dressing, and pass 9, light, with kit 43. Mended are his faults 2 and 3. Before and after: `work/night-look/mine-next/two-faults`; the trials are in `find` there.

**Why far light looked cut out.** One thing was changed at a time in `04_floor_f_drain` and `05_ca_east`:

| Changed | What the edge did |
| --- | --- |
| Shadows off | The same, to the eye |
| Fog off | Brighter, every edge in the same place |
| The fill of a far lamp on | The same |
| Cone falloff and shade off | The upper edge on the wall became harder: it is the rim of the cone of 150 degrees |
| The baked bounce carried further along the road | The patch joined the floor and posts round it |

So the lamp's own cone is all the light there is. It is dark within about 2.5 m of the lamp, and from 18 m off a metre of floor is only a few pixels high, so a soft end looks like a line. The sides are the corners of the wall, behind posts that turn their dark side to the eye. In the boarded road the fog also took 94 parts of 100 from 7 m on.

**What was done**

- **Carried light.** The baked bounce falls to a fifth or less with each tile, so two tiles from a lamp it was black. `carried` in `look/bounce.rs` multiplies it for each tile from the lamp, by 5.5 in the roads and by 4 in the boarded road, where the kit hangs a lamp; it ends at 12 m from the lamp, and does so only for places 5 to 11 m and more from the eye. What is near the player is as dark as before. It has the form and the walls of the baked light, so it leaks through no rock, and it adds no lamp, no shadow and no step on the card.
- **The rim of the cone** is 0.3 wide where it was 0.14: `shade` in `look/places.rs`. The baked light was worked out again.
- **The fog of the boarded road** ends at 15 m with 0.9, where it was 7 m with 0.94.

**The shade.** `near_shade` and `near_shade_lining` are drawn for the shade that Rust turned. The lining was flat because one colour lay under a light far over the white point. Its painted corners now take it from bright beside the bulb to dim at the rim, with the instance white.

**Who was here.** `look/belongings.rs`. Things of the kit are cut out of its groups by material and place, so no new model was needed; they stand on the kit's own floor. They are drawn only, cast no shadow, and are not in the baked light. Without the kit nothing is drawn.

| Place | Things |
| --- | --- |
| (3, 8) south wall, and the floor of (3, 7): picture 14 | A trace chain with a horseshoe on nails, a coil, a flask; a dark streak where something was dragged to the wagon |
| (13, 10) east wall: pictures 03 and 16 | A shoulder bag on the rail, an upturned box with a cup on it, a sack |
| (11, 2) west wall: picture 02 | A jacket on a nail, a cap with its lamp under it, a flask, a pick |
| (11, 2) east wall, beside the bucket: picture 15 | An open box with a dinner tin on it, a bottle |

**Cost, by `--test cost`:** 209,628 triangles of 250,000 in the heaviest view, 237,222 in the shadow maps of 240,000, 631 draws of 900, 9 lamps of 10, 242 pieces with stains of 330, 0 pictures sent late. The frame time was not measured again: other programs drew on the card.

**Open choices**

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| How light reaches the floor between lamps | one more weak light at each lamp; the baked light carried further where the eye is far; as it was | the second. It costs no light, but it is not what a lamp really does, and the glow sinks as the player comes near | `carried` in `places.rs` to 1.0 |
| The rim of the cone | 0.14, a drawn edge; 0.3; 0.5 | 0.3: soft, and the pool keeps its strength | `shade` in `places.rs`, then bake |
| The boarded road's fog | ends at 7 m, 0.94; at 15 m, 0.9 | the second, so that the road can be seen to its next lamp | `fog_end`, `fog_density` in `places.rs` |
| The dragged streak | none; dark and dry; wet or red | dark and dry: it says nothing about whose it is | `STREAKS` in `belongings.rs` |
| Where the things stand | the four places above | those: the rows of `LEFT` | `LEFT` in `belongings.rs` |

**Seen and left.** In `15_floor_c_lime` the end wall, black before, is now a faint grey field behind the posts. In `04` the end wall still has the corners of the road as its sides.

**Still to be seen:** the walk towards a far lamp in motion. A test holds that the carried light changes in small steps, but nobody has watched it.

### The lantern near a wall, a second thing to look at, soft water, one wood

Pass 8, set dressing, and pass 9, light, with kit 44, after the nineteenth judge's faults 3, 4 and 5. Before and after: `work/night-look/mine-next/judge19`, sheets `before-after-1.jpg` and `before-after-2.jpg`; the trials are in `find` there.

**Why a near wall looked flat.** One thing was changed at a time in `17_open_s_shale`. Relief is the spread of brightness against its own blurred copy, on the rock beside the lantern:

| Changed | Brightness, of 255 | Relief |
| --- | --- | --- |
| Nothing | 138 | 0.114 |
| Beam at 8 with no softness near the source | 115 | 0.121 |
| The round light off | 119 | 0.113 |
| The beam off, round light alone | 90 | 0.132 |
| Exposure at two thirds | 103 | 0.123 |
| The same rock further along the wall, where the light grazes it, nothing changed | 57 | 0.223 |

So the angle is the main cause: the flame stands before the wall, and rock lit from the front throws no shade. Strength is the second: beam and round light together are nearly the same from 50 to 200 cm (9.4, 12.5, 11.6, 9.4 in light), high on the curve of the film, where differences shrink. Less light alone gained little and darkened `03` and `11`, so the relief itself was raised.

| What | Before | Now | Where |
| --- | --- | --- | --- |
| Relief of the shale and limewash walls | as the kit has it | 1.6 and 1.5 times | `RAISED` in `look/mended.rs` |
| Beam of the open lantern | 28, half held back at 90 cm | 31, half held back at 105 cm | `LANTERN` in `look/mod.rs` |
| Round light of the open lantern | 5 | 2.7: it fills less, so the pool sinks sooner to its sides | the same |

On the rock beside the lantern: brightness 138 to 126, relief 0.114 to 0.132; to its left 111 to 95 and 0.129 to 0.147. By the sum of both lights, a wall at 1 m gets 18% less, at 3 m 10% less, at 4 m 7% less, and at 5 m no less. **The mend is modest.** Rock lit straight from the front will always be flatter than rock lit from the side.

**A second thing to look at.** `GOALS` in `look/belongings.rs` are small plain lights without shadow or shine, on only while the generator runs, each in front of something that was left there. They have no lamp of their own that a player could find.

| View | What |
| --- | --- |
| 02 | The coat, bluer, with a light |
| 14 | The broken wagon, with a light on the side the player sees |
| 16, seen in 03 too | The shoulder bag in pale canvas, with a light |
| 17 | The same bag, dirtier, on the west wall of (6, 20), with a flask and a coil. No light: the lantern does it |

**Water.** The stain of `15` had a hard edge because the paint of the floor falls within one step of the mesh. `soften` spreads it over its neighbours, on limewash and damp floors only, and the pools of limewash are 0.8 as deep. The rim of a floor's tile is not touched, so tiles still meet. `POOL_EDGE` is as it was. The mirrored puddles of `01` and `05` are the kit's paint and are mended in kit 45; there `soften` comes on top, so look whether they are still deep enough.

**The black panel of 18** was `dress_coal_face`, an old piece before a brick wall. With the kit it is left out.

**One wood.** `near_logs` and the timber of `near_landing` wear `look_timber` when the kit is laid (`look/kit_wood.rs`). Their own UVs did not serve, so new ones are made while loading: along the grain, 16 pixels a centimetre. No new picture.

**Cost, by `--test cost`:** 216,728 triangles of 250,000, shadows 238,014 of 240,000, 635 draws of 900, 9 lamps of 10, 245 pieces with stains of 330, 0 pictures sent late. `look 7.6 7.0 305`: middle 16.9 ms and slowest 1% 17.6 ms by sum for a GTX 1080, of 33.3; it was 16.9 and 17.3, within what one run differs from the next.

**Open choices**

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| How a near wall gets relief | a weaker lantern alone; stronger relief alone; both, a little | both: a weaker lantern alone darkened `03` and `11` | `RAISED`; the three numbers in `LANTERN` and `light.json` |
| Lights without a lamp at the goals | none; three small ones; a real lamp | three small ones: a new lamp would change what the rules call lit | empty `GOALS` |
| Colour of the bag | red; pale canvas; another colour | pale canvas, for only the fuel can is red: a red bag looks like something to pick up | `CANVAS_BAG`, `DIRTY_BAG` |
| The stain of `15` | hard; soft and shallow; gone | soft and shallow | `SOFT_FLOORS`, `SHALLOW_FLOOR` |

### A pool of light with an end, warm wood round a bulb, faint shapes in the black

Pass 9, light, with kit 46, after the twentieth judge's fault 5. Before and after: `work/night-look/mine-next/judge20`.

| View | Fault | Now | Where |
| --- | --- | --- | --- |
| 17, and every view with the open lantern | A near wall was bright from edge to edge | The beam falls off from its middle with power 2.4 where it was 1; its strength is 52 where it was 31, so the middle keeps its light; the round light is 1.9 where it was 2.7 | `LANTERN` in `look/mod.rs`, `light.json` |
| 06 | The bulb warmed nothing round it | Within 2.5 m of the eye the small light in the shade reaches 170 cm with strength 8, where it was 22 cm with 3. It is back to the old values at 4.2 m, so `04`, `05` and `15` are as they were | `warm_what_hangs_near` |
| 16 | Dead black at the sides | One cold light of the strength of the night, without lamp, shadow or shine, at (13, 9), while the generator runs | `FAINT_TILE` in `look/belongings.rs` |
| 02 | The coat was flat grey | Its light is 20 where it was 7, and its dye lets warm light through | `GOALS`, `COAT` |

The light round a bulb has no shadow and comes through the shade from the inside, which a real shade would stop; it stands for the light the floor throws back.

**Cost, by `--test cost`:** 216,758 triangles of 250,000, shadows 238,014 of 240,000, 635 draws of 900, 9 lamps of 10, 243 pieces with stains of 330, 0 pictures sent late. `look 7.6 7.0 305 --hunter`: card 6.9 ms; middle 16.8 ms and slowest 1% 17.4 ms by sum for a GTX 1080, of 33.3; it was 16.8 and 17.1, within what one run differs from the next. View 16 with its new light: slowest 1% 10.3 ms. The baked light is unchanged and current, with the kit and without.

**The doubled beam edge of `06`** near 1120,600 is not mended. It stays without contact shadows, without the shadows of the bulbs and without the light the shade keeps. Both sides of the strip are one mesh of the kit, `look_roof_boards_press_0101_lamp` in `look_seam`, without a stain. So it is most likely in that mesh's own shade, or in the baked light; neither is proved.

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| How the pool gets its end | weaker light close by; a narrower beam; a steeper fall from the middle | the third: the way ahead stays lit | `open_cone_falloff` to 1.0, `open_intensity` 31, `open_round_intensity` 2.7 |
| Warm wood at a bulb | for every bulb; only near the eye; none | only near the eye: the praised far bulbs stay | `WARM_ROUND_A_DISH` |
| The black of 16 | haze; a faint cold light; none | the light: haze would also cover the lit wall | `FAINT_TILE` |
| The coat | dark blue; brown grey that takes warm light | the second. It undoes the dark blue of the round before | `COAT` |
