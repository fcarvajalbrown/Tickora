# Depth in walls, as built

Pass 7 of a level, surfaces: this is the tool. No wall of the mine uses it yet. The plan is chapter 4 of [bunker-air.md](bunker-air.md); this page says what stands, where it differs, and what it costs.

## What was taken from where

- **The loop:** HPL2's relief search, from `Parallax.slang` in the [OSS-Cosmic port of Amnesia: The Dark Descent](https://github.com/OSS-Cosmic/AmnesiaTheDarkDescent), whose head says it comes from the game's own `deferred_gbuffer_solid_frag.glsl`. Even steps down to the first hit, then halving. Frictional's public source does not hold that shader.
- **The numbers:** The Bunker's files: `2 + 12 x (1 - z^2)` steps, 3 refinements. HPL2 takes 2 to 20 and 6.
- **How a height is read:** [Bevy's `parallax_mapping.wesl`](https://github.com/bevyengine/bevy/blob/main/crates/bevy_pbr/src/render/parallax_mapping.wesl): with a level worked out before the loop, because Windows' shader compiler fails otherwise.

This changes the plan, which named Bevy for the loop: the rule asks for C++ and Frictional first, and a port of theirs was found.

## What a maker does

Two lines in a material file, or two rows in the *Material* panel under *Pictures*:

```json
"height_picture": "heights/brick.png",
"depth": 1.5
```

- White is high and lies on the mesh; black lies `depth` centimetres behind it, 0 to 4, whatever the size of the mesh. More than 4 is refused with the advice to model it.
- It needs bumps. On a cut-out, on a stain and on the material that joins three layers it is not drawn, and the file's note says why. Each layer brings its own picture and depth through its own material.
- It is for surfaces that repeat. At a flat angle the place read lies up to five times the depth along the wall, 20 cm at 4 cm, so on a model whose picture is packed in islands it reads the island beside it.
- A picture with one height everywhere is named as a waste.
- `tools/height_pictures` makes height pictures from the displacement pictures of scans and writes them into a copy of a kit. It can take out the wide shape that the mesh already has. The list for the trial in the mine is `mine_trial.json`.

**The player's setting** is *Depth in walls*: off, simple, full. It is in the settings of the mine, where Low is off, Medium simple, High and Epic full, and in those of every game made with `tickora-app`, where it is full until changed. It does nothing in the mine while *Normal maps* is off, and its help says so. A switch builds the shaders of the new choice once, behind the menu, before the next picture. Simple reads the height once and shifts the picture by it; nothing hides anything else.

## How it works

`renderer/relief.rs` has the shaders and pipelines, `relief.rs` the same march in f64 for the tests, and `look_numbers.rs` the numbers.

- The march finds the place on the wall that the eye would see. Colour, bumps, roughness, metal, glow and the layers are read there, so the light falls on the bumps of that place. Lamps, shadows, fog and contact shadows take the flat wall. Nothing throws a shadow inside the grooves, as designed.
- **Whole up to 6 m, gone at 9 m.** Beyond that nothing is marched.
- **Three layers** are three height pictures and not one that holds all three, as the plan said: our layers repeat at different rates, so one read could not serve them. Only layers that are painted at a pixel are read. With them a wall of layers reads 15 pictures of the 16 allowed. **There is no room for a second picture of that kind.**
- **Stains** march with the wall under them and move by the same centimetres. A stain's mesh floats 1 cm before the wall; on a wall with depth that centimetre is taken out too, so a chalk line stays within 0.1 pixel of its joint in the test. On flat walls stains are as before.
- **Heights are kept as one byte a pixel** on the card.

## A material without a height picture

It goes through the same shaders and pipelines as before. 189 pictures of the mine and the dream, five of them the slowest places at 1920x1080, are the same files before and after. Its pipelines for relief are not built.

## The look

Sheet: `work/night-look/relief.jpg`, made by the example `relief_room`, `mine_shot --relief --aside` and `tools/height_pictures/sheet.py`.

- Best between 45 and 75 degrees: bricks stand before their joints and hide them, stones hide the ground behind them.
- From the front the difference is hard to see in one picture. **In the dim trial views of the mine it is small in a still picture too,** clearest in the brick patches of o; it is meant to be seen while walking, and nobody has walked past it yet.
- **It fails at very flat angles close up,** beyond about 75 degrees: the sides of stones become feathered, and small stones get ragged edges, because 14 steps pass over what is thinner than a step.
- **Outlines stay those of the mesh.** Depth is not written, so the end of a wall is a straight line and shows no notches.
- **It is only as good as the height picture.** The brick of the kit has pale mortar almost level with its bricks. Its joints sink only after the wide shape is taken out of its height.
- **No shimmer was added.** `relief_room --calm` moves the eye by a quarter of a centimetre at a time and measures how each pixel jumps back and forth: from the front as without depth, and 4 to 34% less at 60 degrees, flat and far, because what is hidden no longer flickers.

## What it costs

RTX 3060, 1920x1080. GTX 1080 is card x 1.43 ([mine-speed.md](mine-speed.md)). No GTX 1080 has run it.

**One wall that fills the picture,** surfaces in ms, middle of 25 (`relief_room --cost`):

| Wall | View | Off | Simple | Full | Full adds | GTX 1080 by the factor |
| --- | --- | --- | --- | --- | --- | --- |
| Brick | front, 60, 78 degrees | 0.55, 0.55, 0.56 | 0.60, 0.61, 0.62 | 0.65, 0.73, 0.75 | 0.10, 0.18, 0.20 | 0.14, 0.26, 0.28 |
| Stone | the same | 0.54, 0.54, 0.55 | 0.59, 0.60, 0.61 | 0.64, 0.76, 0.79 | 0.11, 0.22, 0.25 | 0.15, 0.31, 0.35 |
| Three layers | the same | 1.22, 1.27, 1.10 | 1.41, 1.47, 1.23 | 1.58, 1.83, 1.61 | 0.37, 0.56, 0.52 | 0.53, 0.80, 0.74 |

**The slowest place of the mine,** row 7.6, column 7, 305 degrees, hunter in view, lantern as beam, three runs of 300 pictures, card in ms:

| What is drawn | Card, three runs |
| --- | --- |
| Before this work, the kit as it is | 7.08, 7.15, 7.10 |
| Now, the same kit, no height pictures | 7.13, 7.08, 7.19 |
| The trial kit, its height pictures left out | clock fell to 1042 MHz, not counted; 7.35, 7.29 |
| The trial kit, full | 7.65, 7.72, 7.65 |

- **Without height pictures the card pays nothing** that can be told from the spread of the runs.
- **The trial walls cost 0.36 ms there, 0.55 against the kit as it is:** 0.5 to 0.8 ms for a GTX 1080, of the 1.5 allowed. So the steps stay at The Bunker's. The 0.2 ms between the kit as it is and the trial kit with its heights left out has no explanation yet.
- **The processor was not measured cleanly:** four to eight programs of other makers ran beside these runs. A first version asked every stain for the height of its wall and cost 0.9 ms; now a wall is asked once, and a scene without height pictures not at all. The number after that mend is still owed.
- **What the factor hides.** It is a ratio of arithmetic. The march is up to 17 reads one after another, each waiting for the last, which is what the older card is slower at, and its pixels in a group all wait for the one that marches longest. The true cost there could be well above the table. Off and simple are the way out, then fewer steps.
- The height pictures of the trial take 7 MB on the card.

## Tests

`tests/relief.rs`: an even floor of the grooves is seen where a flat wall that far back would be, within 0.2 pixels at 12, 30 and 60 degrees; three layers sink by their share; a stain stays on its line, dark and covering, on one layer and three; no height, depth 0, off, and a cut-out are the same bytes; at 9.5 m the picture is flat; it draws with contact shadows and baked light.

## Open choices

In `notes/overnight-decisions.md`, "Depth in walls".

## Next step

Everything below needs the computer to itself. The kept binaries are in `work/relief`: `bin0` before, `bin2` now; the trial kit is `work/relief/kit`.

1. **The processor's time at the slowest place,** nothing else running: `cd C:/Projects/Tickora/work/relief && rm -rf m && bash ab.sh`. Wanted: `bin2` with `kit-made-27` within 0.2 ms of `bin0`.
2. **The same pictures again with the last code** (the 189 were compared before the mend of the stains): `bash shots.sh bin2 v2 && python cmp.py v0 v2`. Wanted: 0 differ.
3. **A step to the side in the mine without depth,** to lay under the one with it: from `work/relief`, with `TICKORA_MINE_KIT` set to the trial kit, for each S of 0 6 12 18 24 30: `./bin2/mine_shot.exe --out sheet_step_off --size 1920x1080 --relief off --aside S o_S 13.0 7.4 130 -12 torch`. `sheet.py` shows only the strip with depth today.
4. **Brighter views of the machine room and the coal face.** Both are nearly black on the sheet; stand at a lit wall.
5. Then the makers of the mine lay the height pictures on the three walls, from `mine_trial.json`.

**The lamp box is joined** on `overnight/mine-all`: relief takes its `Variant`, and the pipelines of walls with depth are built ahead with those of boxes, so a box met later stops no picture.
