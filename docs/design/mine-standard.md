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

## What was built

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

Mend point 2 in `crates/tickora-render/src/renderer/layers.rs` behind a material member that is nought by default, then point 4 in `ceiling_lamps`, and draw the five pictures again with `work/pass7/corner.sh`.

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
