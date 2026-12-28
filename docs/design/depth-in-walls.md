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
- A picture with one height everywhere is named as a waste.
- `tools/height_pictures` makes height pictures from the displacement pictures of scans and writes them into a copy of a kit. It can take out the wide shape that the mesh already has. The list for the trial in the mine is `mine_trial.json`.

**The player's setting** is *Depth in walls*: off, simple, full. Low is off, Medium simple, High and Epic full. Simple reads the height once and shifts the picture by it; nothing hides anything else.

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
- From the front only the bumps speak. The difference is hard to see in one picture and shows only in movement.
- **It fails at very flat angles close up,** beyond about 75 degrees: the sides of stones become feathered, and small stones get ragged edges, because 14 steps pass over what is thinner than a step.
- **Outlines stay straight.** The end of a wall, a corner and a door frame show no notches.
- **It is only as good as the height picture.** The brick of the kit has pale mortar almost level with its bricks. Its joints sink only after the wide shape is taken out of its height.
- **No shimmer was added.** `relief_room --calm` moves the eye by a quarter of a centimetre at a time and measures how each pixel jumps back and forth: from the front as without depth, and 5 to 34% less at 60 degrees, flat and far, because what is hidden no longer flickers.

COSTS
## Tests

`tests/relief.rs`: an even floor of the grooves is seen where a flat wall that far back would be, within 0.2 pixels at 12, 30 and 60 degrees; three layers sink by their share; a stain stays on its line, dark and covering, on one layer and three; no height, depth 0, off, and a cut-out are the same bytes; at 9.5 m the picture is flat; it draws with contact shadows and baked light.

## Open choices

In `notes/overnight-decisions.md`, "Depth in walls".
