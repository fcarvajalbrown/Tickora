# What the mine's look still needs from the engine

A plan for five parts that `mine-look.md` names and the engine lacks: stains, bounced light in use, colour grading, depth in walls, and dust with drips. **Stains are begun, see "What is built, and what it costs"; nothing else here is built, drawn or measured.** It serves step 4 of the production steps, the target picture, and passes 6, 7 and 9.

It builds on [surfaces.md](surfaces.md) in its form on `overnight/surfaces` (commit `fee0e05`) and does not repeat it. Where the two disagree, this page is right; the list for that file is under "To correct in other pages".

## Short answer

| Order | Part | What it does for the look | New code | Way |
| --- | --- | --- | --- | --- |
| 1 | **Stains** (decals) | Walls stop being clean, flat and equal | Middle | Port of HPL2's `DecalCreator.cpp`, and two ways to paint |
| 2 | **Bounced light** | Light falls off into warm dark, not into an even grey | Small: the engine has it, the mine does not use it | Use ours, mend three gaps |
| 3 | **Colour grading** with exposure for each place | Places differ; blacks get black | Small | HPL3's lookup, mixed on the processor |
| 4 | **Depth in walls** (relief) | Joints, chips and pebbles move as the eye moves | Middle | Port of Bevy's relief loop |
| 5 | **Dust and drips** | Each pool of light has air in it, a fall leaves coal dust | Middle | The game's dust at each lamp; paths from formulas |

All five get **4.9 ms** on a GTX 1080 at 1920x1080. The mine with everything then stands at 28.3 ms of 33.3 in the slowest frame of a hundred, on paper. No GTX 1080 has run it. That sum mixes processor and card and leaves out denser walls and creatures; [frame-time.md](frame-time.md) replaces it.

**Why this order.** Felipe named flat surfaces, clean rooms, places that look the same, and wrong light.

1. Stains answer three of the four at once, on every surface in every view. The study of The Bunker ranks them first too.
2. Bounced light comes next because the light was measured as "spread evenly", and because the least code buys it.
3. Grading changes every pixel, but it can only shape light that is already right. Set before the bounce, it would be set twice.
4. Depth comes fourth because the scanned walls already carry real shape. It adds the last two centimetres, seen within 6 m.
5. Dust comes last because the beam already has haze. It adds life, not form.

This is the order of worth. "Build steps" follows it, but says which parts can go ahead if another waits.

## What is known about The Bunker, and the numbers to change later

**The game's own files have been read since** (`docs/research/bunker-study.md`); the rows marked "the game's" below are corrected from them, and "What The Bunker's files change here" says what else moved. Each number that will be replaced stands **once**, here, and in code once, in `crates/tickora-render/src/look_numbers.rs` (new). Other sections use the name.

Sureness: "sure" means read on Frictional's own page, in its source, or in the game's own files.

| Name | Value now | From | Sure? |
| --- | --- | --- | --- |
| `GRADE_STRIP` | 16 cells a side, stored as 256 by 16 pixels | [HPL3, colour grading](https://wiki.frictionalgames.com/page/HPL3/Color_Grading) | Sure for the engine |
| `WHITE_POINT` | **1.137** for the mine; 11.2 stays the engine's default | The one place is "The light, in numbers" in [mine-look.md](mine-look.md): the game's formula with white cut 3.5 is ours with this number | Sure as arithmetic |
| `EXPOSURE_AT_LOW_WHITE` | **0.75**, same place. The earlier 0.66 with white 3.5 is withdrawn | The game multiplies light by 1.5 and by its key of 0.5 | Sure as arithmetic; that stored exposure 0 is a factor of 1 is a guess |
| `DUST_COUNT` | **80 specks and 5 soft clouds at each lamp**; no box round the eye | The game's lamp dust; its box round the eye is switched off in the level read | Sure for that level |
| `DUST_BOX` | **240 cm, at the lamp** | The game's | Sure |
| `DUST_SIZE` | **2 to 3 cm** for specks, 200 to 250 cm for clouds at a fifth of full strength | The game's. Ours was 0.15 to 0.4 cm, ten times too small | Sure |
| `DUST_FADE` | A speck lives 4 s, a cloud 10 s, each fading in and out; drift 1 cm a second | The game's | Sure |
| `DECAL_LIFT` | **1 cm** | The game's. Our 0.2 cm was a guess | Sure; judge at an edge in A1 |
| `DECAL_TRIANGLES` | **500** for one stain. HPL2: 250 and 300; the game sets no limit in its level | Walls are now 2,000 triangles, a corner about every 9 cm: a stain of 60 by 60 cm takes about 100 | Counted from the wall's grid |
| `RELIEF_STEPS` | **2 to 14**, more at flat angles (`2 + 12 x (1 - z^2)`), then 3 refinements; height scale 0.05 | The game's | Sure |
| `RELIEF_FADE` | full to 600 cm, gone at 900 | Ours | Guess |
| `PROBE_RAYS`, `PROBE_PASSES` | 1,024 and 3 | Our own bake | Ours |

Also from the study, and used below: a lamp is four parts (glowing bulb, billboard, small point light, shadowed spot); light boxes keep light in a room; an indoor level of SOMA stays at about 1.0 million triangles and 400 draw calls, 500 at most.

**Since found in the game's files:** how it marches relief, joins probes and places its grading. **Still not found:** how it bakes probes, and bloom's threshold. Before that, not found was: how HPL3 marches its relief, bakes or joins probes, places its grading in the frame, or limits decals. Earlier work ran 21 searches on the probes; this page added sixteen searches and read thirteen pages. The Bunker ships its shaders as text, so step 2 of the study should answer the first three. Whoever builds a part reads `docs/research/bunker-study.md` first.

## What The Bunker's files change here

Read this before the five parts: where a part below still says otherwise, this section is right. The order of work is [bunker-look-order.md](bunker-look-order.md); light and tone numbers stand in [mine-look.md](mine-look.md), "The light, in numbers"; data in `specs/mine/look/light.json`.

**Stains change shine too.** The game blends a stain by its alpha into colour, bumps, shine colour and gloss, so a stain changes how the wall shines. Ours has two ways to paint, and only one can do that:

| Way | Colour | Bumps | Shine | Use |
| --- | --- | --- | --- | --- |
| `darkens` | Multiplies the wall's | The wall's | The wall's, unchanged | Only where shine does not differ: a shadow of dirt on dull shale |
| `covers` | Its own, by opacity | The wall's, or its own | **Its own `rough`, mixed by the same opacity** | Everything else: soot and dust on coal (rough 0.9 on a wall that shines), damp (0.15), oil, lime, rust runs |

So most of the mine's stains cover, where this page planned most to darken. `stains.json` must give every kind a `rough`, or say that it keeps the wall's. The stain's lift is `DECAL_LIFT`. The cost row stays at 1.0 ms and is the first thing A1 measures, since a stain that covers is lit a second time.

**Dust is at the lamps.** The game switches the box round the eye off in the level read and gives each lamp 80 specks of 2 to 3 cm in a box of 240 cm, and 5 soft clouds of 2 m at a fifth of full strength. "Dust in the beam" below keeps its method (a place from a seed and a time, lit in the vertex stage) and changes its box: one fixed box at each lit bulb within 18 m, with no wrap, and one that rides on the lantern's beam 150 cm in front of the hand (that distance is ours, a guess). The level's four `dust` settings become a `dust` setting of the lamp. In sight at once: about 340 specks and 20 clouds, where 3,000 motes were planned.

**Light hangs in a fog box, and dark is placed.** The game has no pass that marches light through air. Under a lamp where light should hang it lays a fog box of the lamp's size, and its hand lantern shows its beam with four flat sprites of brightness 0.01 to 0.1. And it plugs 26 wall openings with black fog boxes of about 1 by 1.3 by 1.4 m, opaque after half a metre.

- Each lit bulb gets a fog box of 1,000 by 300 by 220 cm along its gallery, colour (0.03, 0.02, 0.008), ending at 10 m as the game's. Size and colour are guesses.
- Black plugs go in every roof gap the Stooper uses and in the deep slot: a box the size of the opening, opaque after 50 to 75 cm.
- Our marched haze is built and cheap. It stays for the lantern and as a setting for bulbs, off in this set, because the mine shows what the engine does and the player may switch it.
- Fog boxes are built (`MAX_FOG_AREAS` is 8); see [frame-time.md](frame-time.md) for the count.

**A lamp is a fixture.** For each bulb: the glowing bulb (built), two glow sprites of 20 by 30 and 50 by 50 cm at brightness 0.1, a housing light of 27 cm and brightness 3, the fill light and the shadowed spot of `light.json`, its dust and its fog box. The game also puts two lights of 4 cm and brightness 35 on the glass, which give only a highlight; we have no light that gives only a highlight, so those are left out. Sprites that always face the eye are new and small; `Effects::sprites` below is their place.

**Grading stands where this page put it:** after the encode, on screen values. The game mixes up to eight lookups, each by its own strength; ours are mixed on the processor into one, which gives the same picture. The encode is the exact sRGB curve from step 3 of the order, so "values raised to 1/2.2" below reads "encoded values". `Post::saturation` and the vignette go to 1.0 and 0 for the whole mine: a place's grade does that work, and five looks come first.

**Relief** takes `RELIEF_STEPS`, and one picture holds the three heights of a wall's three layers, so a step is one read.

**Bounced light:** confirmed as built. The game joins probes that overlap as a weighted mean, as ours does, and uses the same probe for a dull reflection scaled by `diffuse / (diffuse + specular)`, so that dark places do not shine. That scale goes into the reflection of `surfaces.md` when it is built.

## Shared by all five

- **Drawing never feeds back.** Nothing here can be asked by the simulation. Two things have state, and both live in the simulation and are only read by drawing: which place's look is fading in, and in the mine the next drop of water.
- **A stored picture depends on its `Scene3` alone.** Time enters only as `Scene3::tick`. No part reads an earlier frame.
- **Off means equal bytes.** An empty list or an unset grade draws today's picture, byte for byte, through today's shader entry points.
- **One new field in `Scene3`:** `effects: Effects`, as `indirect` was added, so that the ten places which build a scene by hand change once.
- **One new field in `MeshInstance`:** `marks`.

```rust
pub struct Effects {
    pub grade: Option<Arc<GradeTable>>,
    pub dust: Option<Dust>,
    pub sprites: Vec<Sprite>,
}
```

- **Limits of the card.** The device asks for `downlevel_defaults`, read in `wgpu-types` 30.0.1: 4 bind groups, 16 pictures a stage, 16 KB a uniform block, 16 vertex attributes, 8 vertex buffers, 15 values between vertex and pixel, volume pictures up to 256 a side. The most used here: 10 pictures in one pixel shader, 15 attributes, 5 vertex buffers, 11 values.
- **No new uniform for each draw.** WARP once drew every batch with the last batch's block, so what differs from draw to draw rides in the instance record.
- **Pipelines** are built when a scene first needs them, under the building lock, and warmed by the game's preload.

### Order in the frame

| Pass | New here |
| --- | --- |
| 1 Shadow maps | Nothing. Stains, relief, dust and drops cast none |
| 2 Mirror view | Stains yes, relief no |
| 3 Contact shadows | Nothing. They see the flat wall under relief |
| 4 Surfaces | Solids, with relief and probes; cut-outs; the mirror; then **stains** by `order` |
| 5 Fog and haze | Nothing |
| 6 Copy for bending glass | Nothing |
| 7 Clear things | Glass, **sprites** (coal dust, drops) farthest first, then **dust** |
| 8 Bloom | Nothing |
| 9 Grade | Exposure, curve, saturation, **grading table**, vignette, gamma. Grain too, unless pass 10 runs |
| 10 Smooth edges, then grain | Nothing |

## 1. Stains

### What others do

| Way | For | Against |
| --- | --- | --- |
| **HPL2:** [`DecalCreator.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/graphics/DecalCreator.cpp) cuts each triangle inside a box against six planes and lifts the piece | Costs what a mesh costs. Read in full | Does not follow what changes shape |
| **HPL3:** the same idea, with a sheet of stains, random turn, colour, depth, a triangle limit ([decals](https://wiki.frictionalgames.com/page/HPL3/Level_Design/Decals)); some made while playing | Its settings are what makers want | Its cutting is not public |
| Bevy: lists of decals for each block of space, read by every surface pixel ([`clustered.wesl`](https://github.com/bevyengine/bevy/blob/main/crates/bevy_pbr/src/decal/clustered.wesl)) | No cutting; wall and stain are lit once | Its own text says it needs "bindless" pictures, which our device does not ask for, and that the order of decals is unpredictable. Each wall pixel pays; creatures would be painted too unless excluded |
| Unreal: a box projected each frame | Also on moving things | Needs depth and normals before the light |

**Taken: HPL2's cut, ported.** Frictional does it, and open question 5 of `surfaces.md` assumes it. If the cutting turns out slow or fat, lists of decals over one stack of pictures of equal size are the way out; they fit the limits, but we would write them.

**What the source taught us.** `RendererDeferred.cpp`, `RenderDecals`, binds only colour and depth (`eGBufferComponents_ColorAndDepth`). The wall keeps its own normals, so an HPL2 stain is lit with the **wall's** bumps. A stain drawn as its own lit mesh, as `surfaces.md` plans, would be lit as a smooth sheet and look like a sticker. So there are two ways to paint:

| `paints` | Picture on the card | Right for | Cost |
| --- | --- | --- | --- |
| `darkens` (default) | What is there times the stain. No light is worked out | Soot, coal dirt, rust runs, hairline cracks, scorch | One picture and a blend |
| `covers` | Lit like a wall, with the wall's own bumps under it | Chalk, lime, paint, anything lighter than the wall; damp, because it shines; cracks with their own bumps | One more layer of light |

`darkens` is exact for matte walls, because light multiplies colour. It also dims the wall's highlight, which soot does. HPL offers the same choice as a blend mode of the material, and its wiki says bumps need the alpha blend.

**Damp** is a stain that `covers` with a dark colour, `opacity` 0.45 and `rough` 0.15: the wall shows through darker, and the shine is added at full strength.

### What the maker sees

- **Place one:** drop a stain on a wall. The box turns itself so that its up axis stands off the surface. Settings: `material`, `size` (width, height, depth), `cell`, `order`, `opacity`, `color`, `onto`.
- **By rule:** place a `stains` box over a room and give it a rules file. Moving the box, a wall or a slider shows the new stains at once. Settings: `size`, `rules`, `seed`, `amount` (0 to 2).
- **Take over:** a button turns the stains of a box into placed ones, as one step of undo, so that a single one can be moved.
- Six stain materials come with the engine: soot, damp, crack, dirt, rust run, chalk. The mine has fourteen. The sheets are in `assets/gen/stains`, see "The pictures". A1 makes do with a soft round spot drawn in code.
- Cells of a sheet count from 0, left to right, then down, as in HPL3. A placed stain without `cell` takes 0.

### Files

A placed stain, in the level:

```json
{
  "id": "decal-4f2k",
  "kind": "decal",
  "name": "Soot over the lamp",
  "at": [1300, 1750, 205],
  "turn": [90, 0, 0],
  "set": { "material": "marks/soot", "size": [120, 90, 30], "cell": 2, "order": 1, "opacity": 0.8 }
}
```

Its material, `materials/marks/soot.material.json`, in the format of `surfaces.md` with four new members: `drawn` may be `"decal"`, and `paints`, `opacity` (0 to 1, default 1) and `cells` (columns and rows of the sheet) belong to it.

```json
{
  "format": "tickora-material",
  "version": 0,
  "drawn": "decal",
  "color_picture": "textures/marks/soot.png",
  "paints": "darkens",
  "opacity": 0.9,
  "cells": [2, 2]
}
```

A rules file, `marks/crushed_gallery.marks.json`. The mine keeps one for each place in `specs/mine/look/marks/`. The numbers are a start, to be judged by eye.

```json
{
  "format": "tickora-marks",
  "version": 0,
  "rules": [
    {
      "name": "coal dirt below the knee",
      "material": "marks/dirt",
      "on": ["wall", "timber"],
      "faces": "side",
      "height": [0, 50],
      "each_square_metre": 0.8,
      "width": [80, 160],
      "ratio": 0.5,
      "turn": [-10, 10],
      "opacity": [0.5, 0.9],
      "order": 0
    },
    {
      "name": "soot over lamps",
      "material": "marks/soot",
      "faces": "down",
      "near": { "kind": "spot_light", "within": 90 },
      "one_for_each": true,
      "width": [90, 130],
      "order": 1
    }
  ]
}
```

| Member | Takes | Left out |
| --- | --- | --- |
| `on` | names of materials | every solid material |
| `faces` | `up`, `side`, `down`, `any`: within 45 degrees | `any` |
| `height` | cm above the box's lower side | the whole box |
| `each_square_metre` | 0 to 20 | needed, unless `one_for_each` |
| `near`, `one_for_each` | a kind of object and a distance; one stain on the nearest fitting surface of each | not used |
| `apart` | least cm between two stains of this rule | half the width |
| `width`, `ratio`, `turn`, `opacity` | from and to; height divided by width; degrees; 0 to 1 | needed; 1; 0 to 360; 1 |
| `cell` | a number, or left out | drawn by lot |

### How it works

**Cutting,** `crates/tickora-render/src/decal.rs` (new). It sits in the renderer's crate and not in `tickora-level`, because the mine does not use `tickora-level`.

```rust
pub struct DecalBox { pub centre: Vec3, pub axes: [Vec3; 3], pub size: [f64; 3] }
pub struct Stain { pub bounds: DecalBox, pub cell: [f32; 4], pub color: [f32; 4], pub order: i16 }
pub struct Cut { pub order: i16, pub mesh: Arc<Mesh>, pub triangles_left_out: usize }
pub struct Marks { pub on: Vec<(Arc<Mesh>, Vec<Cut>)> }

pub fn cut(on: &Mesh, placed: &Mat4, material: &str, stains: &[Stain]) -> Vec<Cut>;
```

Ported from `ClipMesh`, `ClipPolygon` and `ClipPolygonAgainstPlane`, in f64:

1. Bring the six planes into the mesh's own space with the inverse of its placement.
2. For each triangle: skip it if its face turns away, `dot(up, face) <= 0.17` (80 degrees; HPL2 skips only below zero, which smears a stain down a side).
3. Clip against the planes one after another. Positions, normals, the wall's UV and the wall's tangent are mixed at each cut; normals are made length 1 again.
4. Fan the polygon into triangles. If the limit would be passed, leave out the rest and count it.
5. Lift each corner by `DECAL_LIFT` along its normal.
6. The stain's UV is the corner's place along the two flat axes, divided by the size, plus a half, moved into its cell.
7. The corner's opacity is the stain's, times `clamp((dot(up, normal) - 0.17) / 0.33, 0, 1)`, so that a stain fades as it bends round an edge.
8. Join equal corners. Stains of one material and one order on one placed mesh become one `Cut`.

**The pieces belong to the mesh they were cut from.** `MeshInstance::marks` is an `Option<Arc<Marks>>`, in the mesh's own space, drawn with the same placement. Two things follow:

- A stain on a door or a cart moves with it. `surfaces.md` had ruled that out.
- `Detailed` swaps a wall for a simpler one with distance, and pieces of the near wall would then sink or float. So `Marks` holds a cut for each level, found by the mesh's pointer. A mesh without one draws no stain and is reported.

**By rule,** `crates/tickora-render/src/marks.rs` (new). No order of files or threads may matter:

1. For each placed mesh in the box, sorted by object id, and each rule in file order, make an `Rng` from the hash of seed, rule name and object id. A new object therefore moves no stain on another.
2. Count: fitting area times `each_square_metre` times `amount`, rounded down, plus one if the next random share is below what was left.
3. Each stain: pick a triangle by area, a point in it, then test height, nearness and `apart` against those of this rule already placed on this mesh. Eight tries, then it is dropped.
4. Up axis: the triangle's normal. Depth: the larger of width and height, at most 30 cm, so that nothing reaches through a wall.
5. Cut: every placed mesh that the stain's box touches and `on` allows, not only the one it was placed on. A wall is a new mesh every 3 m, and a stain would otherwise end at the seam in a straight line.

**Drawing.** The corner stream gains 12 bytes: the wall's UV and one colour with opacity (attributes 13 and 14). The record is the usual 144 bytes, with the stain's material instead of the wall's. Depth is tested, not written.

| Pipeline | Blend | Reads |
| --- | --- | --- |
| `fs_mark_darkens`, one | `src * dst` | Stain picture; writes `mix(1, colour, alpha * opacity)` |
| `fs_mark_covers`, four: with and without probes and contact shadows | `One, OneMinusSrcAlpha` | Stain colour, bumps and surface; the wall's bumps; the frame's lights |

`fs_mark_covers` gives back `(matte * light + glow) * a * opacity + highlight * a`, with alpha `a * opacity`. Its normal is the wall's bent normal, mixed towards the stain's own by `a * bumps`. On a wall with relief both read the wall's height picture too and move with it, as told in section 4.

### Save, replay, picture

No state. Stains are made on load from the level and its files; the save does not hold them. A stain switched off uses the common `switched`. A picture shows the same stains always, since the seed is in the level.

### What a mistake reports

| Mistake | Message |
| --- | --- |
| Reaches nothing | `decal "Soot over the lamp" reaches no surface. Move it closer or make its box deeper.` |
| Too many triangles | `decal "Soot over the lamp": 2400 triangles, 2000 are drawn. Make it smaller.` |
| Rule fits nowhere | `crushed_gallery.marks.json, rule "soot over lamps": no surface fits. Nothing here faces down within 90 cm of a spot_light.` |
| Too many | `stains "Gallery": 5200 stains in this level, 4096 are drawn.` |
| Light colour that darkens | `material marks/chalk: "darkens" cannot make a dark wall lighter. Use "covers".` |
| Unknown material in `on` | `crushed_gallery.marks.json, rule "coal dirt": no material is called "wal".` |

### Cost

Budget **1.0 ms** (limit on the RTX 3060: 0.70). Worst case: `darkens` one and a half layers deep over the whole view, and `covers` over a quarter of it. Estimate: a layer that darkens moves 33 MB, 0.10 ms at 320 GB/s, about 0.2 with its picture; a quarter layer of light is taken as 0.6. `surfaces.md` gave 0.6 ms for 64 stains, too few: at about eight a tile the mine has some 1,300.

Draw calls: a wall with two stain materials adds two. Of at most 44 tiles in sight about a third are in the picture, so 100 to 150 more, inside SOMA's 400. Memory: 1,300 stains of 400 triangles near, less for the simpler levels, is about 25 MB. Cutting at load is not measured; the target is under one second for the mine.

If it is over: stains that cover fade out beyond 10 m; then `covers` drops the wall's bumps.

### What is built, and what it costs

Steps A1 and A2, and of A6 the kind `decal` with its place in the editor's *Add* menu. The code: `crates/tickora-render/src/decal.rs` (the cut), `renderer/stains.rs` (the drawing), `look_numbers.rs`; `crates/tickora-level/src/decals.rs` (from the level file). Steps A3 and A4 are built too, see "Levels of detail and rules" below. Not built: the mine's own files (A5), the kind `stains`, the button that takes stains over and the panel of A6.

Where it differs from this page:

| Point | Built | Why |
| --- | --- | --- |
| Depth of the box | A stain also fades over the last tenth of its box, on both sides | A rough wall would cut it off in a hard line |
| Roughness | The stain's own, mixed with the wall's by opacity before the light is worked out, on top of the mix of the two lights | With 0.15 alone, damp was a white spot with the outline of its sheet. The game mixes gloss too. Only the wall's `rough` is known there, not its picture |
| Triangles | 2,000 for one stain on one mesh | With 500, 577 triangles of the 459 stains on the corner were left out |
| `onto` | Names of materials | As `on` in the rules |
| Pictures of stains | Kept on the card while any stain of the scene uses them, in view or not | Turning round would load them again |

**Measured** on an RTX 3060 at 1920x1080, release build, other builds running, with `cargo run --release -p tickora-level --example stains -- cost`: four tiles of the target corner with real sheets, contact shadows and two shadow maps, each setting drawn in shuffled order, median of 150. What a setting adds:

| Stains in view, 8 lamps | Triangles | Draws at most | Card ms | Processor ms | GTX 1080, sum of both |
| --- | --- | --- | --- | --- | --- |
| 8 | 1,293 | 11 | +0.02 | +0.17 | +0.24 |
| 90 | 17,597 | 83 | +0.07 | +0.33 | +0.51 |
| 300 | 54,037 | 136 | +0.20 | +0.48 | +0.89 |

The last column is a sum, card x 1.43 and processor x 1.25. No GTX 1080 has run it. Cutting 300 stains took 67 ms on one thread.

What is dear is not the number but a stain that covers, close to the eye. From 130 cm, over the whole picture, with 8 lamps:

| | Card ms | GTX 1080, card only |
| --- | --- | --- |
| Dirt that darkens, 1 deep | +0.06 | +0.09 |
| Dirt that darkens, 3 deep | +0.19 | +0.27 |
| Damp that covers, 1 deep | +0.89 | +1.27 |
| Damp that covers, 3 deep | +2.67 | +3.82 |

So the 86 stains a tile of the preview fit the 1.0 ms, if stains that cover stay small or few. Rule for A4 and A5: never lay two large ones that cover (damp, dust, plaster) over each other. If a view still passes the limit, first fade stains that cover beyond 10 m, then let dust darken or leave it to the wall's own layer.

**What the pictures show,** five rounds in the target corner: soot, dirt, rust, cracks and chalk sit in the surface, take its bumps and never glow in the dark. Weak: nothing dark shows on coal; under the lantern alone most stains are faint, under a bulb they are clear; damp at the 0.45 of `stains.json` is darker even in its highlight (105 against 119 of 255 for the dry wall in the test), and brighter from 0.7 on (137), so its number in the list must rise; dirt whose foot is not below the floor shows a straight line; a stain ends hard at a sharp edge of a box, as in HPL2.

#### Levels of detail and rules

`crates/tickora-render/src/marks.rs`: `Rules::parse` reads the file, `lay` places the stains, `stick` cuts them for every level of each mesh. `Detailed::meshes` gives the levels. `without_a_cut` names each mesh that is drawn at a level nobody cut; such a mesh shows no stain.

New members of a rule, beside those of the table above:

| Member | Takes | Left out |
| --- | --- | --- |
| `hangs` | true: the stain begins at its point and runs down | false: the point is its middle |
| `rests` | 0 to 1: this share of the surface stays empty, in patches of about 170 cm. All rules of an area share the same patches, so empty places are empty of all that rest | 0 |
| `share` | 0 to 1: how many of the things of `one_for_each` get their stain | 1 |

`near` works without `one_for_each` too: then the rule counts by area, but only within that distance. The gallery uses it with points along the middle of the way, kind `way`, so that hands and carts mark the side of a post they can reach.

A stain that falls outside its height, distance or area is dropped and not tried again, so the number for a square metre stays true on large triangles; only `apart` is tried eight times.

**What the tests hold:** one seed gives the same bytes on 1, 2, 5 and 12 threads and in any order of the objects; a crate that comes in moves no other stain; height, face, material, distance, `apart` and size are kept; a stain over the seam of two tiles has one colour on both sides; a stain turns with its door; at every level, from 30 cm to 20 m and from 90 down to 5 degrees, no wall shows through. In that last test the eye stays at least 10 cm from the wall, which is where the picture begins: at 5 degrees the nearest view is 115 cm along the line of sight, not 30.

**The gallery with its rules,** `crates/tickora-level/examples/stains/gallery.marks.json`, 22 rules, 546 stains on four tiles, 60,376 triangles near. RTX 3060, 1920x1080, release build, 8 lamps, other builds running, median of 150. What the rules add:

| View | Card ms | Processor ms | GTX 1080, card | GTX 1080, sum of both |
| --- | --- | --- | --- | --- |
| Down the way | +0.34 | +0.54 | +0.49 | +1.16 |
| Wall at 3 m | +0.48 | +0.38 | +0.69 | +1.16 |
| Wall at 1 m, damp in the middle | +0.73 | +0.34 | +1.04 | +1.47 |
| Post at 1 m | +0.34 | +0.24 | +0.49 | +0.79 |

The last two columns are sums, card x 1.43 and processor x 1.25; no GTX 1080 has run it. **The wall at 1 m is over the 1.0 ms of the budget, and the sum of both is over it in three of four views.** First to give way: fewer axe cuts and cracks on the caps (draws), then damp of `opacity` below 0.9 that fades beyond 10 m.

**Loading,** the same four tiles, other builds running: laying takes 21 to 25 ms on one thread and 12 to 17 on twelve, cutting all levels 70 to 94 and 12 to 31; two runs of six were slower on one thread, 187 and 1,186 ms for laying. Reading all 18 sheets takes about 0.14 s. The mine has 166 tiles; as dense as this, by sum, it needs about 1 to 2 s on twelve threads and 4 to 5 on one. A5 asks for under 1 s, so the mine's places must be thinner, or the pieces that repeat share their cuts.

**The sheets** are in `assets/gen/stains`, 18 kinds, at most 1,024 pixels a side, 8 MB. New: `grease`; `scratch` is torn wood now; `damp` has bumps; `rust` covers. Dirt, dust, plaster, oil and drips are the sheets of the GitHub run at half size, because their photographs are not here. The rest is made anew:

```
python -I tools/stain_sheets/stain_sheets.py --largest 1024 --out assets/gen/stains
```

**What one sees,** seven rounds: damp runs from under the roof are what the eye keeps, dark from the side and shining from the front; lime, tallies and coal dirt read at 2 to 4 m under lantern and bulb; rust below nails is small and brown. Three tiles in a row show no repeat, once one white run of lime was taken out. Still weak: posts. Grease, cracks and hands are dark on dark wood, so the pale scratches and cuts carry them. The pale bed of rock still runs through every tile as one stripe; stains only break it in places. Torn paper is not in this page's list for the gallery, and none is laid. In the lantern alone everything stays dark; that is the light's part.

### The pictures

**What exists:** the list with every size, source and crop, `specs/mine/look/stains.json`; the script, `tools/stain_sheets/`; its tests; and the sheets at 1,024 pixels in `assets/gen/stains`. The mine does not use them yet.

112 variants of fourteen kinds, 54 from photographs and 58 drawn. No colour in this list is measured from The Bunker.

| Kind | Variants | Width, cm | Paints | By rule | By hand |
| --- | --- | --- | --- | --- | --- |
| Soot (`soot`) | 8, drawn | 90 to 130, height times 0.5 | darkens | over each lamp and over the stove, on what faces down or the wall just above | the dome, the burned out lantern at h |
| Coal dust and dirt at the foot (`dirt`) | 8, photographs | 120 to 180, height times 0.5 | darkens | walls and timber with the middle at most 20 cm above the floor, so that the cut lower side stays below it; on floors in narrow boxes along each wall | corners and heaps, turned so that the lower side meets the wall |
| Damp runs (`damp`) | 8, photographs | 50 to 90, height times 2.0 | covers | walls in wet places, upright within 5 degrees, the upper third of the wall | under each crack that drips and at the caps that drip |
| Lime and mineral runs (`mineral`) | 4, 2 photographs, 2 drawn | 30 to 70, height times 2.0 | covers, bumps | brick only, upright, seldom | below cracks and joints at j, o and v |
| Rust runs (`rust`) | 8, photographs | 25 to 60, height times 2.0 | darkens | below straps, pipes, nails and hooks, upright, one for each | the slanting crack at k, below the iron wheels at b |
| Oil (`oil`) | 8, 4 photographs, 4 drawn | 30 to 120, height times 1.0 | covers | the floor within 200 cm of the generator | under the fuel cans, at the stove, on the brick bed |
| Cracks (`crack`) | 8, photographs | 80 to 140, height times 0.5 | darkens | brick, plaster and roof, any turn | the weak roofs, so that they can be read; never where a roof holds |
| Broken plaster (`plaster`) | 8, photographs | 40 to 90, height times 1.0 | covers, bumps | limewash and pale plaster only, any turn | the end of the brick at a and o |
| Scratches by carts (`scratch`) | 8, drawn | 60 to 110, height times 0.25 | covers, bumps | posts and boards along the rails, 40 to 90 cm up, level within 8 degrees | beside the cart on its side at g and the loaded cart at b |
| Chalk: tallies, arrows, rings, crosses, numbers (`chalk`) | 16, drawn | 18 to 45, height times 1.0 | covers | tallies on caps and posts at 120 to 180 cm, upright within 10 degrees, few | the wall of counts at a, arrows and rings on the way to the cage, the cage board |
| Hand prints, two of them too long (`hand`) | 8, drawn | 20 to 28, height times 1.0 | darkens | posts and door edges at 110 to 150 cm, the tips up within 35 degrees | the row on the lime at c and the long prints above the caps at m; never two of the same beside each other |
| Boot marks, nailed, plain and wrapped (`boot`) | 8, drawn | 14 to 17, height times 2.0 | darkens | nowhere: a print without a next one looks wrong | trails of left and right 60 to 70 cm apart: out of the puddles, to the lamp board, to the bench |
| Water edges (`water_edge`) | 4, drawn | 100 to 135, height times 1.0 | darkens | nowhere | round each of the six puddles, two or three that overlap where the water is wide, and one at the drain |
| Drips on the floor (`drip`) | 8, photographs | 4 to 12, height times 1.0 | darkens | the floor under each drip, three to seven | below the caps at i and at the bucket at o |

**Why these counts.** At about eight stains a tile and some fifteen tiles in the picture, about 120 are in sight, eight or nine of each kind. So eight variants with a random size and turn show each about once. That is arithmetic, not a look. Tallies are seen side by side on the wall of counts, so chalk has sixteen. Upright runs cannot be turned, and will be the first to repeat. `places` in the same file gives each of the 23 places its own mix: how many a square metre by rule, how many by hand. It is what the rules files of A5 are written from.

**Three rules the format does not say, and how they are met without a new member:**

- *Dirt stands on the floor.* Its lower side is cut straight. A rule with `height` 0 to 20 keeps the middle so low that this side is always below the floor.
- *Dust along walls.* `near` knows objects, not walls. Lay narrow `stains` boxes, about 40 cm, along each wall.
- *Triangles.* On a wall with a corner every 4.3 cm, 2,000 triangles are a stain of about 1.8 square metres. The largest here stay below, and a test holds them. So a wide puddle takes two or three edges that overlap.

#### Sources

| Source | Author | What it gives | Size | Used |
| --- | --- | --- | --- | --- |
| [Texture Ninja](https://texture.ninja/) | Joost Vanhoutte, one photographer | 35 walls with leaks, 248 cracks, 43 walls dirty at the foot, 108 of broken plaster, 74 cut out drops and spatters | Photographs, the four opened 3,400 to 6,000 pixels on the long side, 4 to 22 MB each | **51 files, 552 MB** |
| [ambientCG](https://ambientcg.com/list?type=Decal) | Lennart Demes | Decals with opacity, bumps and roughness: `Leaking001` to `011` (damp fringes, a rust run, runs from a hole), `Leaking012` to `019` (water on metal), `AsphaltDamageSet001`, `Footsteps003` to `006`, `Fingerprints001` to `004` | 2 to 18 MB each at 2k | Spare. `Leaking007` to `009` are the first to add if dirt repeats |
| [Poly Haven](https://polyhaven.com/textures) | Several, named on each page | Whole surfaces, not stains: `damaged_plaster`, `cracked_concrete_wall`, `concrete_wall_007` | 1k to 8k | Spare, for plaster with measured height |
| [Horror Texture Pack](https://screamingbrainstudios.itch.io/horror-texture-pack) | Screaming Brain Studios | 15 stains with clear ground, made by formula | 512 pixels, 65 MB for all | No: too coarse |
| [Grunge brushstrokes and splatters](https://opengameart.org/content/100-grunge-brushstrokes-and-splatters-set) | Dino0040 | About 100 scanned strokes and splatters, as a search summary says; the page refused to open | Not known | Spare |

**From pictures we have:** the eleven surfaces in `work/cc0` hold a few: dark runs in `rusty_painted_metal`, a scratch with rust below it in `green_metal_rust`, cracks in `rock_face_03`. They are 1,024 pixels for a whole wall, and they already show on the surfaces they come from. None is used.

**Drawn, because it is simple in nature:** soot, chalk, scratches, water edges, pools of oil, half of the lime runs. **Drawn, because nothing was found:** hand prints and boot marks. Eight searches on Wikimedia Commons and three on Openverse gave no black hand and no nailed sole that could be cut out; Openverse then refused more for the day. The drawn hands are the weakest pieces. A real hand in coal dust or black paint on white paper, photographed from above, would beat them: put the picture under `work/cc0`, name it in `stains.json` with `"cut": "darker"`.

The blood of Texture Ninja lends only its outline to oil and drips; no red is kept. Numbers in chalk are invented, and no word or name is written.

#### How a photograph becomes a stain

| Way | For | What it does |
| --- | --- | --- |
| `darker` | dirt, damp, rust | Divides by the clean wall in linear light. What is left is what the stain takes away, which is what `darkens` multiplies with. `warm` keeps only what is redder than the wall |
| `lines` | cracks | Compares with the middle value around each pixel, so broad shadows stay out |
| `patch` | plaster | Everything whose colour is far from the paint's |
| `paler` | lime | Everything brighter than the wall |
| `shape` | drops | Only the outline of a picture that has clear ground |

- **Edges** fade unevenly on every side, except the foot of dirt. Colour runs on past the edge, so no pale rim shows when the picture is made smaller.
- **Colour** pictures are sRGB with straight opacity; opacity and bumps are linear. Bumps have green up, as in our other pictures.
- **Bumps** exist for lime, plaster and scratches. They come from the outline and from light and dark in the photograph, so they are a guess at depth, not a measurement.
- **Room:** each cell keeps 1/32 of its shorter side clear on each side, 8 to 16 pixels. Cells stay apart down to the third or fourth smaller picture; smaller than that, a cell is under 64 pixels wide.

#### Memory and download

| Largest side | Pictures | Plain RGBA on the card | Packed as BC7 |
| ---: | ---: | ---: | ---: |
| 2048 | 17 | 204 MB | 51 MB |
| 1024 | 17 | 70 MB | 17 MB |
| 512 | 17 | 17 MB | 4 MB |

Counted from the sizes, with all smaller pictures. 204 MB is a tenth of the 2 GB at which `surfaces.md` warns. Not every sheet is 2048: soot, damp, boots and water edges are soft and take 1024.

**In the game's download:** at most about 33 MB as PNG, scaled up from the trial at an eighth; real grain may pack worse. The run prints the true size of each. The photographs (552 MB) are only for making the sheets.

#### To run later

From the repository root, Python as in [assets.md](../assets.md). Each command goes on where it stopped when given again.

```
python -I tools/stain_sheets/stain_sheets.py --sources
python -I tools/stain_sheets/stain_sheets.py --fetch
python -I tools/stain_sheets/stain_sheets.py --look
```

1. The first names what is missing. In the working tree of `overnight/bunker-air` 25 of the 51 photographs are there already, so 179 MB are left to fetch.
2. The second fetches one at a time and notes address, author and checksum in `specs/mine/look/stains_cc0.json`. Commit that file.
3. The third makes the sheets in `work/stains/made/`, with `look/` showing each on coal, brick, wood and lime, unlit. Use `--only rust crack` for some and `--largest 1024` for smaller ones.
4. After a yes to the pictures, copy `textures/marks`, `normals/marks` and `materials/marks` to `assets/gen/mine/`, add this line to `specs/mine/credits.json`, and build the credits:

```
{"title": "Textures", "from": "textures", "path": "specs/mine/look/stains_cc0.json"}
python -I tools/credits/build_credits.py --spec specs/mine/credits.json --out assets/gen/mine/CREDITS.md
```

#### What only a look can settle

- Whether dirt and soot can be seen at all on coal. On the trial's coal colour they nearly vanish. There, damp by its shine, chalk and rust must carry the picture.
- The strength of each kind (`opacity`), and whether rust is too orange beside The Bunker's.
- Hands and boots: near enough to real at an arm's length, or only for the dark.
- Whether bumps guessed from light and dark help plaster, or make it noisy under a moving lantern.
- Dirt from walls outdoors is a little green. If it shows, give the kind a fixed `color`.

## 2. Bounced light

### The state of it

The bake, the file, the shader and the costs are built and measured in `tickora-render` ([phase-8-ambient-probes.md](phase-8-ambient-probes.md), steps 1 to 4). The mine uses none of it. Its light in the dark is one flat ambient, plus small lamps that pretend to bounce.

**The limit of 96 is not in the way.** `mine-look.md` says 166 tiles do not fit and takes "one box over two tiles". But 96 is what one *frame* may hold; a file may hold more, and the game picks. A count on `specs/mine/layout.txt`, rows 0 to 19, 161 tiles, nine eye places in each: with everything in sight to 36 m and its neighbours, a frame needs **56 at most** (44 in sight). The older design found 60 by sampling. The vault and the yard were not counted; the test in B1 counts every tile.

| Way | Probes | For us |
| --- | --- | --- |
| **One for each tile, the near ones sent** | 56 to 60 a frame, one file for all | **Taken.** Nothing changes in the engine, light is finest |
| One box over two tiles in straights | 125 in all, by the same count: still over 96, so the near ones must be picked anyway | No gain |
| Probes in a picture, with wider masks | Hundreds a frame | Later, for halls. The uniform block is full: 16,192 of 16,384 bytes |
| A grid through all space (Unity, Bevy's irradiance volumes) | Most lie in rock | No |

HPL3 also uses boxes with spherical harmonics, in sets that fade ([IrradianceSet](https://wiki.frictionalgames.com/page/HPL3/SOMA/Scripting/Scripting_Api/IrradianceSet)). Its one public example is a room of about 8.6 by 8.2 by 7.3 m with a single box, so Frictional spends far fewer than we do.

### Three gaps to mend

1. **A lamp with a pattern cannot be baked.** `bake.rs` refuses a spot with a gobo, and pass 3 gives every bulb a shade. The bake reads the gobo's first frame along each ray, as the shader does, nearest pixel. `BAKER_VERSION` becomes 2.
2. **Boxes must reach the new hollows.** A tile's box ends 37.5 cm behind its edge. The dome (370 cm high) fits. The slot, 280 cm deep, needs a box of its own, or its back gets no light.
3. **More than 96 in an open level.** `ProbeField::near(eye, levels, most)` returns the nearest boxes, by distance from the eye to the box. The last tenth of the reach fades each box's weight to 0, so none blinks out. The mine never gets there.

The player's lantern does not bounce. It is the main light, so this is a real loss; the small point light round the eye stays as its stand-in, as HPL3 gives each lamp a small point light "for what is near". A light placed where the beam lands was considered and left: it would jump at each post.

### What the maker sees

- A `light_box`, placed like any box: `size`, `bevel` (default 75 cm), `offset` of the point where light is caught.
- **Lay boxes:** fills the places a player can walk with boxes of about 3 m, as placed objects that can be moved.
- **Bake light:** runs beside the editor, shows its share done, then changes the picture. One step of undo.
- The World line says `Light: baked`, or `Light: older than the level`. A switch, `bake_by_itself`, bakes two seconds after the last change.

A light box in the level, and beside `levels/cellar.level.json` the baked file `levels/cellar.light.tkp` (binary, the format of `probes.rs`):

```json
{ "id": "light_box-9d1c", "kind": "light_box", "name": "Hall", "at": [1300, 1900, 125], "set": { "size": [375, 375, 550], "bevel": 75 } }
```

### When to bake again

`bake::input_hash` covers triangles, surface colours, lamps, ambient, boxes, rays, passes and the baker's version. If it differs from the file's, the light is old.

| Change | Bake again? |
| --- | --- |
| A wall, a lamp that stands still, a surface colour, a box | Yes |
| Stains, relief, bumps, grading, exposure, fog, dust | No, but heavy dirt makes the real wall darker than the baked one. Judged in A5; if it shows, the bake takes a darker colour for that material |
| A lamp dimmed or flickering, the generator | No. Its set is multiplied while playing |
| A door that opens, a roof that falls | No. The bounce stays as with the door shut. A known fault, small in tunnels |

A game never bakes by itself. Old light is a warning in the editor and an error when the game is packed. The bake reads the simplest level of each `Detailed` mesh, so that denser walls do not slow it: 168 probes with 3,024 triangles took 99 ms.

### In the mine

As steps 5 to 8 of the older design, corrected:

- Boxes 375 by 375 by 550 cm at each tile's middle, 125 cm up, bevel 75.
- One set, `lamps`, times `Generator::level / 30`, a fade of half a second. **This changes the mine's hash once.**
- The fake bounce lamps beside the bulbs go, and `AMBIENT` drops to near black underground.
- The yard keeps a hemisphere: cold sky, black ground.

### Cost, mistakes

Budget **0.7 ms** (limit 0.49). **Measured:** 96 boxes of the mine's shape add 0.40 ms on the RTX 3060, so about 0.57 on a GTX 1080 by the ratio 1.43. Metal reads the probes a second time; that is not measured.

| Mistake | Message |
| --- | --- |
| Old file | `cellar.light.tkp is older than the level. Bake the light again.` |
| Box inside a wall | `light_box "Hall": more than a quarter of what it sees is the inside of walls. Move it or set offset.` |
| No box where the player walks | `The player can walk at 1300, 1900 where no light_box reaches. The light there falls back to the sky colour.` |
| Too many near | `112 light boxes near this place, 96 are used. Make them larger.` |

## 3. Colour grading and exposure

### What others do

| Way | What it does | For us |
| --- | --- | --- |
| **HPL2** [`PostEffect_ColorConvTex.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/graphics/PostEffect_ColorConvTex.cpp) | A strip of one dimension with a fade | Too poor: with one dimension colours cannot mix |
| **HPL3** | A cube of colours, `GRADE_STRIP`, made by editing a screenshot in a paint program; one for each level; two can be faded | **Taken,** format and way of working |
| Unreal | The same strip, 256 by 16; Epic now prefers sliders ([page](https://dev.epicgames.com/documentation/en-us/unreal-engine/using-lookup-tables-for-color-grading-in-unreal-engine), read as a search summary) | Confirms both: a strip and sliders |
| ASC CDL | Three numbers a colour (times, plus, power) and one for saturation ([Kdenlive's page](https://docs.kdenlive.org/en/effects_and_compositions/video_effects/color_image_correction/sat.html), read as a search summary) | **Taken** for the sliders. Known from film, exact |

**Written by us,** about 150 lines: the parts are a formula, a volume picture and a mix. No library is smaller than that.

**A trap in the strip.** Our pictures live between 8 and 43 of 255. Sixteen cells are 17 apart, so the whole picture would lie in the first three. A strip made by hand is therefore coarse exactly where we need it. So sliders are the main tool, worked out in a table of **32** cells in 16-bit float; a strip is read into the same table. GPU Gems 2 warns that [8 bits are not enough](https://developer.nvidia.com/gpugems/GPUGems2/gpugems2_chapter24.html) for such tables.

### What the maker sees

- The World line has `grade`, a file. `look_area` is a new kind, a box: `size`, `priority`, `exposure`, `white_point`, `grade`, `fade` (seconds). It is HPL3's exposure area, with the grade added.
- The grade's panel: `shadows`, `middle` and `lights`, each a colour wheel with a slider, then `contrast` and `strength of colour`. Two checks beside them: the picture in grey, and black parts marked with their share of the picture, against the 25 to 50% of `mine-look.md`.
- **Give me a picture to paint:** writes the present view, ungraded, with a neutral strip in the lower left corner. The maker changes it in any paint program and drops it back; the strip is found and cut out.

```json
{ "id": "look_area-3p8v", "kind": "look_area", "name": "Pump room", "at": [1300, 1900, 125], "set": { "size": [600, 900, 300], "priority": 0, "exposure": 1.2, "white_point": 11.2, "grade": "pump", "fade": 1.5 } }
```

`grades/crushed_gallery.grade.json`, with starting numbers to be judged by eye:

```json
{
  "format": "tickora-grade",
  "version": 0,
  "shadows": [-0.01, -0.008, 0.0],
  "middle": [1.0, 1.0, 1.05],
  "lights": [1.04, 1.0, 0.93],
  "contrast": 1.12,
  "around": 0.15,
  "saturation": 0.85,
  "picture": "textures/grades/crushed_gallery.png"
}
```

| Member | Takes | Left out |
| --- | --- | --- |
| `shadows` | -0.2 to 0.2 each, added | 0 |
| `middle` | 0.5 to 2 each, a power; above 1 darkens | 1 |
| `lights` | 0 to 2 each, multiplied | 1 |
| `contrast`, `around` | 0.5 to 2; the value that stays, 0.05 to 0.5 | 1; 0.15 |
| `saturation` | 0 to 2 | 1 |
| `picture` | PNG of 256 by 16. Red to the right in a tile, green down, blue from tile to tile | none |

### How it works

**Step C1 is built,** see "What is built of the grade" below.

The table stands after the tone curve and `Post::saturation`, on encoded values, before vignette, grain and the player's gamma. HPL3's place is not documented; its way of making the strip from a finished screenshot only fits this one.

For a colour `x` from 0 to 1, in f64, `crates/tickora-render/src/grade.rs` (new):

1. `x = max(x * lights + shadows, 0) ^ middle`
2. `x = around + (x - around) * contrast`
3. `l = 0.2126 r + 0.7152 g + 0.0722 b`, `x = l + (x - l) * saturation`, held to 0 and 1
4. If there is a picture, look `x` up in it, mixed between its eight neighbours.

```rust
pub struct Grade { pub shadows: [f32; 3], pub middle: [f32; 3], pub lights: [f32; 3], pub contrast: f32, pub around: f32, pub saturation: f32, pub picture: Option<Arc<Image>> }
pub struct GradeTable { pub cells: Vec<[f32; 3]> }

impl Grade { pub fn graded(&self, x: [f64; 3]) -> [f64; 3]; pub fn table(&self) -> GradeTable; }
pub fn mixed(tables: &[(&GradeTable, f32)]) -> GradeTable;
```

- On the card: one volume picture, `Rgba16Float`, 32 a side, 262 KB, bindings 6 and 7 of the grade pass. It is read at `x * 31/32 + 0.5/32`.
- **Fading mixes on the processor.** While looks fade, the tables are summed by weight and sent again: 262 KB a frame, and one read in the shader. So any number of fades can overlap, and turning back in a doorway does not jump. HPL fades exactly two.
- A graded picture gets half a step of fixed noise by pixel, not by tick, before it becomes 8 bits, so dark gradients do not band.
- `Post::active` also holds when a grade is set.

**Walking from place to place.** `tickora_core::area` knows no colours, only the number of a look. `ExposureArea` gains `grade: u16`. `ExposureState` gains the weights at the start of the fade, the target and one `Fade` from 0 to 1. The weight of look `i` is `start[i] * (1 - s)`, plus `s` for the target; so the sum stays 1. When the target changes, the present weights become the start. Which area wins, and whose time counts, is as built: priority, then the first; the entered one's time.

### Exposure and the white point

The grade is not the place to repair exposure. For the mine:

- `WHITE_POINT` and `EXPOSURE_AT_LOW_WHITE` are set with the lamps in one step, step 1 of [bunker-look-order.md](bunker-look-order.md); the reasons and the sums are in "The light, in numbers" of [mine-look.md](mine-look.md). What shines burns out at light 1.5 instead of 11.2.
- Bloom's threshold follows the white point, as [phase-8-exposure-fog-volumes.md](phase-8-exposure-fog-volumes.md) asks.
- Each place of `places.json` gets one look; tiles are the boxes. Fades take 1.5 seconds. Start with five looks (brick, coal, lime, machine room, wet) and not nineteen.

### Save, replay, picture

The state above is hashed and saved. A level without a `look_area` keeps its hashes. The mine's hash changes once, together with the exposure areas planned there. A picture from a free camera uses the player's look; `look::staged` takes the settled look at its own eye.

### Cost, mistakes

Budget **0.2 ms** (limit 0.14); estimate 0.1: one filtered read of a small volume. On the processor, a mix of two tables is 65,000 multiplications.

| Mistake | Message |
| --- | --- |
| Wrong size | `textures/grades/x.png is 512 by 16. A strip is 256 by 16.` |
| No strip found | `No strip in this picture. It must be in the lower left corner, unmoved and not scaled.` |
| Turned strip | `x.png: its blue grows downwards. Red goes right, green down, blue from tile to tile.` |
| Missing file | `look_area "Pump room": grades/pump.grade.json is not there. The level's grade is used.` |

### What is built of the grade

Step C1. The code: `crates/tickora-render/src/grade.rs` (the formula, the table, the mix), `renderer/post.rs` (`fs_graded`), `Effects::grade` in `Scene3`, `crates/tickora-mine/src/look/grading.rs` (the mine's numbers).

- **No grade** goes through the shader entry point of before. A grade has its own, `fs_graded`, built when a scene first has one; loading the mine builds it.
- **Order:** tone curve, saturation and cool shadows, encode at 2.2, table, back to light, vignette and grain, encode at the player's gamma. So the brightness slider moves the graded picture and not the place where the table is read.
- **The noise** against bands is a quarter of a step to either side, so black stays 0. Grain with smooth edges is laid later, as before.
- **The table is sent again** only when the scene holds another one. `mixed` divides by the sum of the shares, so they need not sum to 1.
- **`picture` is left out** of `Grade` until C3 reads strips. `GradeTable` keeps its cells to itself, so no table of a wrong size can be made.
- **The switch "Colour grade"** of the mine's menu, which was there, now takes the table out too. No new switch.

**How the mine's numbers were found.** In five store pictures of The Bunker and two frames of its gameplay video, the mean colour of all pixels was taken by lightness (Lab), and the twelve numbers were fitted to it on seven views of ours, with these held: black stays 0, the share of black stays, no grey turns green, no colour reaches 255 by the grade. Then they were rounded by hand.

| Lightness L | The Bunker, store pictures, a and b | Ours without, `open_e_poles` | Ours with |
| --- | --- | --- | --- |
| 8 to 16 | 2.3 to 2.8, -2.6 to -1.3 | 0.4, -0.5 | 3.3, -1.2 |
| 16 to 28 | 3.6 to 4.8, 0.9 to 2.3 | 3.2, 7.1 | 7.1, 7.0 |
| 28 to 45 | 6 to 12, 10 to 17 | 6.6, 18.0 | 11.4, 18.5 |
| 45 to 70 | 9 to 14, 23 to 39 | 9.0, 26.1 | 14.0, 29.0 |

The Bunker's column is its store pictures 0, 2 and 4: picture 1 is lit by red light and picture 3 is the inventory. A higher a is redder, a lower b is bluer: a little of both is purple. Both columns of ours are rendered, with `work/kit-made-29`.

**Seen** (`work/night-look/grade.jpg`, six views). By the open lantern the spread of hue goes from 8, 9 and 22 degrees to 13, 13 and 27, where The Bunker has 15 to 17 by a flame. Shade and haze lose their blue-grey for a dull purple; walls by the flame turn from beige to amber. Black under 8 of 255 stays within 3 points of what it was. In grey the picture is the same as before: what read still reads, and the pale poles are still the brightest thing beside the flame. The grade does not mend that, nor the hard shadows. In the lamp room above ground, which is warm all over, it only makes the wood redder.

**Checked:** nine views at 1920x1080 without a grade are the same pictures as those of the commit before, pixel for pixel.

**Cost,** RTX 3060, 1920x1080, the boarded road (`mine_walk_cost look 1 8 90 --frames 2500`, with and `--without grade`, twice each, the last half counted): the pass takes 0.129 ms with the grade and 0.090 without, so the grade adds 0.04 ms, where 0.2 was allowed. For a GTX 1080 the sum is 0.06 ms; none has run it. Other builds ran for part of that time; the card's clock stood at about 1,912 MHz and both rounds gave the same to 0.001 ms. The slowest place of the mine was not timed again. Sending the table while two looks fade is not measured: nothing fades before C4.

## 4. Depth in walls

**Built:** what stands, what it costs and where it differs from this chapter is in [depth-in-walls.md](depth-in-walls.md).

### Which depth goes where

| Size of the shape | Made by | Why |
| --- | --- | --- |
| Deeper than 2.5 cm, or wider than 4 cm | **Real shape** | Has an outline, throws a shadow, hides things |
| 0.3 to 2.5 cm deep and narrower: joints of brick, gaps of boards, pebbles, small breaks of coal | **Relief** | Moves with the eye; as triangles it would take a corner every few millimetres |
| Under 0.3 cm | Bumps | Only bends light |

Real shape always wins at: outer corners, edges against the light, the timber's round logs, anything within 30 cm of the eye, and whatever must hide a hand or a creature.

The scanned walls have a corner every 4.3 cm, from 6 cm behind the plane to 8 in front. So relief takes only what that grid cannot hold.

### What others do

| Way | For us |
| --- | --- |
| **HPL2** (`MaterialType_BasicSolid.cpp`): a height picture, `HeightMapScale`, and two methods, simple on low quality and relief above. Its shader is not in the public source | The two levels, as a setting |
| **HPL3:** the same setting; white is the *deepest* point; a surface with holes, relief and `IsOccluder` "will NOT be displayed correctly" ([materials](https://wiki.frictionalgames.com/page/Hpl3:Engine:materials)) | The names' meaning, and its warning: no relief on cut-outs |
| **Bevy** [`parallax_mapping.wesl`](https://github.com/bevyengine/bevy/blob/main/crates/bevy_pbr/src/render/parallax_mapping.wesl): steps along the ray, then halves the last one. Written for wgpu, and warns that Windows' shader compiler fails on a plain picture read inside the loop | **Ported** |
| Cone stepping (GPU Gems 3) | No. A second picture for each height picture, and it must not be shrunk in the usual way |
| Tessellation | wgpu's defaults have none |

### What the maker sees

Two new settings of a material: `height_picture`, and `depth` in cm (0 to 4, default 1), greyed out without a picture. In the player's menu: Depth in walls, off, simple, full.

```json
{
  "format": "tickora-material",
  "version": 0,
  "color_picture": "textures/brick.png",
  "bumps_picture": "normals/brick.png",
  "surface_picture": "textures/brick_surface.png",
  "rough": 0.8,
  "height_picture": "heights/brick.png",
  "depth": 1.2
}
```

**White is high,** not deep as in HPL3, because the height pictures we have come that way. The highest point lies on the mesh; everything else sinks behind it. So nothing sticks out past an outline, and stains need no change of place.

**Height pictures from the scans.** `tools/surface_bake` already writes `heights/` for gravel and rock; `brick`, `boards`, `coal` and `floor_rock` are added in `large_surfaces.json`. For walls, `tools/scan_import/walls.py` must write what the shape left over: height minus its blurred copy, with the same blur that made the shape. Otherwise the same hollow is drawn twice. Values are stretched to fill 0 to 255 and the depth in cm is written into the material file.

### How it works

`crates/tickora-render/src/renderer/relief.rs` (new), its own shader module, because Windows' software drawing has lost its device on a larger mesh shader before. Four pipelines, built only when a material in sight has a height picture. The height is one `R8Unorm` picture with shrunk levels, binding 5 of group 1: 5.6 MB at 2048.

```wgsl
struct Slopes { u: vec3<f32>, v: vec3<f32> }

fn slopes(from_eye: vec3<f32>, normal: vec3<f32>, uv: vec2<f32>) -> Slopes {
    let across = dpdx(from_eye);
    let down = dpdy(from_eye);
    let uv_across = dpdx(uv);
    let uv_down = dpdy(uv);
    let a = cross(down, normal);
    let b = cross(normal, across);
    let area = dot(across, a);
    let scale = select(1.0 / area, 0.0, abs(area) < 1e-12);
    return Slopes((a * uv_across.x + b * uv_down.x) * scale, (a * uv_across.y + b * uv_down.y) * scale);
}
```

`slopes` tells how the UV changes for each centimetre along the wall, so `depth` is in real centimetres for any mesh, and no tangent length is needed. `from_eye` is the place minus the eye, worked out in the vertex stage: taken from world places of 70 m, the difference of two pixels at arm's length would be mostly rounding.

1. `v` is the direction from the eye, `c = max(-dot(v, normal), 0.2)`. The full step sinks by `depth`; along the wall it moves `s = (v + normal * -dot(v, normal)) * depth / c`. The 0.2 stops smearing at flat angles.
2. `depth` is multiplied by 1 up to the first number of `RELIEF_FADE` and falls to 0 at the second. At 0 nothing is marched.
3. The shrunk level is worked out once, before the loop, from `dpdx(uv)` and `dpdy(uv)`.
4. Steps: from the first to the second number of `RELIEF_STEPS`, more as `c` gets smaller. Each reads with `textureSampleLevel`. Stop when the ray is below the surface, then halve.
5. Colour, bumps, surface and glow are read at the found UV with `textureSampleGrad` and the *old* UV's changes, or lines appear where the found UV jumps.
6. Light, shadow, contact shadow, fog and probes use the flat place. Depth is not written.

The simple level reads the height once and shifts the UV by it.

**Stains on relief.** A stain's pixel does the same march with the wall's UV and height, gets the same shift in centimetres, and applies it to its own UV with its own `slopes`. Without this, stains would swim over the bricks as the player walks. It is why the cut keeps the wall's UV.

**Not taken:** shadows inside the relief. The lantern sits at the eye, where such shadows hide behind what casts them. If bulbs along a wall look flat, they are the next step.

### Save, replay, picture

None of it has state. Pictures are the same with the same tick.

### Cost, mistakes

Budget **1.5 ms** (limit 1.05), a wall and a floor over the whole view within 6 m, seen at a flat angle. Estimate: 29 million small reads are about 0.1 ms of the card's 277 billion a second; loops never reach that, so ten times as much, and the stains' march on top. No measurement for this card was found. **The most uncertain number on this page.**

If it is over: 6 to 16 steps; fade from 400 to 600 cm; then the simple level as the default on Low.

| Mistake | Message |
| --- | --- |
| No bumps | `material brick: relief needs a bumps_picture. It is drawn flat.` |
| On a cut-out | `material grate: relief does not work with "cut_out". It is drawn flat.` |
| Too deep | `material rock: depth 9 is more than 4 cm. Make such depth in the model.` |
| Flat picture | `heights/brick.png has one height everywhere. It costs time and shows nothing.` |

## 5. Dust and drips

The particle file, the kind `particles` with its actions, the limits and the sorting are planned in `surfaces.md`. This section settles dust, coal dust from falls and drops, and what does not need to wait for working objects.

### What others do

| Way | For us |
| --- | --- |
| **HPL3's environment particles:** one box wrapped round the eye, all on the card, two layers; "overdraw is the main bottleneck" ([rendering](https://wiki.frictionalgames.com/page/Hpl3:Engine:rendering)) | **Taken** for dust |
| **HPL2's** [`ParticleEmitter_UserData.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/scene/ParticleEmitter_UserData.cpp): stepped each frame, random numbers shared by all, bounces by asking for collisions | Its settings, not its stepping: a picture would depend on all frames before |
| Fyrox, `bevy_hanabi`, Effekseer | No, for the reasons in `surfaces.md` |

**Written by us:** each place comes from a seed and a time.

### Dust in the beam

Four settings of the level: `dust` (0 to 1, share of `DUST_COUNT`), `dust_size`, `dust_color`, `dust_drift` (cm a second).

```json
"world": { "dust": 0.8, "dust_size": 0.3, "dust_color": [0.9, 0.85, 0.75], "dust_drift": 1.5 }
```

Drawn as four corners for each of `count` copies, without any vertex buffer. In the vertex stage, for mote `i`:

1. Three numbers from 0 to 1 come from an integer hash of `i` (`NOISE_FUNCTION` in `renderer/post.rs` on `overnight/surfaces`). They are its home in the box.
2. It drifts with the wind, and sways on three sines. Time is `tick % 16384`; every speed is a whole number of rounds in that time, so the loop of four and a half minutes closes exactly and the numbers stay small.
3. Place: `fract(home + drift - eye / box) - 0.5`, times `box`, plus the eye. `eye / box` is reduced below 1 on the processor in f64.
4. Light at its middle: every lamp with cone, gobo and one shadow tap, and the even part of the probes (their first number). The frame group's bindings 1 to 4 must become visible to the vertex stage.
5. If the light is under 0.0005, or `DUST_FADE` gives 0, the mote is put outside the picture and costs no pixel.
6. It is never smaller than 1.5 pixels. If it should be, it grows to that and gives light by the ratio of the areas, so it does not flicker.

Pixels add `dust_color * light * soft round spot`. It is multiplied by what the fog lets through at that distance. Nothing is covered, so no sorting is needed, and in the dark there is nothing. The far fade ends at half the box, which hides the wrap.

### Coal dust from falls

- `crates/tickora-particles` (new, on `tickora-core`), as planned: `file.rs`, `place.rs`. `place(emitter, seed, number, ticks)` gives place, size, colour and spin in f64. With drag `k`, pull `g` and `m = g / k`: `x = x0 + (v0 - m) * (1 - e^(-k t)) / k + m * t`; without drag, the usual parabola.
- The processor fills a list of `Sprite` (place, size, stretch, spin, colour, `adds`, `lit`, `soft`, picture cell; 64 bytes) and sends it: at most 4,000, 256 KB.
- In the mine nothing new is remembered: a fallen roof already counts its `ticks`, and a cracking one is a stage. The seed is the tile.

| File | When | What is seen |
| --- | --- | --- |
| `grains.particles.json` | A roof cracks | Single grains fall, more and more |
| `coal_fall.particles.json` | The roof falls | A burst from the floor outwards, rolling along the tunnel, thin after 4 seconds |

The fog area that stands for this dust today stays, with half its density: the area gives the body, the particles the edge.

```json
{
  "format": "tickora-particles",
  "version": 0,
  "emitters": [
    {
      "name": "cloud",
      "burst": 60,
      "life": [2.5, 5.0],
      "from": { "box": [260, 260, 30] },
      "velocity": { "least": [-160, -160, 20], "most": [160, 160, 120] },
      "drag": 1.6,
      "pull": -12,
      "spin": [-15, 15],
      "picture": "textures/particles/smoke.png",
      "cells": [2, 2],
      "size": [40, 140, 190],
      "color": [[0.10, 0.09, 0.09, 0.0], [0.10, 0.09, 0.09, 0.35], [0.08, 0.08, 0.08, 0.0]],
      "lit": true,
      "adds": 0,
      "soft": 40
    }
  ]
}
```

### Drops

A new kind, `drip`: a point under a roof. It needs no actions, so it does not wait for working objects.

| Setting | Takes | Default |
| --- | --- | --- |
| `every` | 0.5 to 60 seconds, between two drops | 4 |
| `uneven` | 0 to 1 | 0.5 |
| `seed` | whole number | 0 |
| `sound` | a sound | the engine's drip |
| `wet` | yes, if it lands in water: a ring instead of a crown | no |

```json
{ "id": "drip-7k2m", "kind": "drip", "name": "Under the dome", "at": [4350, 1050, 366], "set": { "every": 6, "wet": true } }
```

- `tickora_core::drip::drop_at(seed, every, uneven, tick) -> Option<(u64, u32)>` gives the number of the drop on its way and its age, in whole numbers. **The sound and the picture ask the same function,** so the splash is heard when it is seen. The simulation makes the sound; drawing only looks.
- A drop hangs and swells for 36 ticks, falls `490 * t * t` cm (from 220 cm, 40 ticks), and splashes for 15: six droplets, or a ring. Where it lands is found once, when the level loads, by a ray down.
- It is drawn as a streak as long as its way in one tick, lit at its middle, with a strong highlight.
- **In the mine,** `drips` in `sim/soundscape.rs` picks its puddle only when the sound plays, too late for a drop to be seen. It must pick when it starts to count, and remember the tile. That changes the mine's hash once. Then `drip_in` below 40 is a falling drop.

### Save, replay, picture

- Dust and drops know only the tick. In a level the tick is `moved` of `surfaces.md`, which stands still while a note stops the world; it is saved. In the mine it is the game's own tick.
- A stored picture is frozen by its tick: the same tick, seed and eye give the same bytes on one machine. Between Windows and Linux, `exp` and sines may differ in the last digit, so pictures use the usual tolerance.
- No particle is ever in the save or the hash.

### Cost, mistakes

Budget **1.5 ms** together (limit 1.05), as in `surfaces.md`: dust 0.5, falls 0.9, drops 0.1. Estimates. Dust is 12,000 corners with all lamps and few pixels; the cloud is up to eight layers over the view, 0.83 ms for memory alone. If it is over, the cloud is drawn at half size.

| Mistake | Message |
| --- | --- |
| Drip under nothing | `drip "Under the dome": no floor within 20 m below. It is not drawn.` |
| Drip in the rock | `drip "Under the dome" starts inside a wall.` |
| Fade past the box | `dust: it must be gone at 200 cm, half its box, or it blinks at the edge.` |
| Too many | `coal_fall.particles.json: 900 alive; at most 512 for one emitter.` |

## Time budget

GTX 1080, 1920x1080, 33.3 ms. "Measured" means on our RTX 3060, times 1.43, the worst ratio of the two cards in `phase-8-ssao.md`. **No GTX 1080 has run anything.**

| Part | GTX 1080 | Limit in tests, RTX 3060 | Kind of number |
| --- | --- | --- | --- |
| Stains | 1.0 | 0.70 | Estimate |
| Bounced light | 0.7 | 0.49 | Measured at 0.40, so 0.57; the rest is room for metal |
| Grading | 0.2 | 0.14 | Estimate |
| Depth in walls | 1.5 | 1.05 | Estimate, weak |
| Dust, falls, drops | 1.5 | 1.05 | Estimate |
| **These five** | **4.9** | **3.43** | |

| The whole mine | Median | Slowest of 100 | Kind of number |
| --- | --- | --- | --- |
| The mine today, with contact shadows | 8.3 | 13.7 | Measured, with other work running |
| One creature | 5.0 | 5.0 | Median measured; stands in for the other |
| Surfaces of `surfaces.md` the mine uses: new light formula 2.0, cut-outs 0.5, glow 0.1, glass 1.5, reflections 0.3 | 4.4 | 4.4 | Estimates |
| Smooth edges | 0.3 | 0.3 | Estimate, from 0.39 ms on a much older GTX 560 |
| These five | 4.9 | 4.9 | Above |
| **Together** | **22.9** | **28.3** | |
| **Left of 33.3** | **10.4** | **5.0** | |

**This second table is replaced by [frame-time.md](frame-time.md).** Its first two rows multiply whole frames, processor included, by the ratio of the graphics cards, and it holds neither walls of 8,000 triangles nor a creature of 48,000. The five parts above keep their limits. If time is short, relief goes first.

Each part is measured as `surfaces.md` says: `examples/surfaces.rs --cost`, on and off in shuffled order, with `--limit`; then `effect_cost` in the mine. Stains, relief and probes share the pass of surfaces, so for them only the difference counts.

## Build steps

Before all of them: `overnight/surfaces` with `overnight/detail` compiles, passes its tests and is merged. **Not** waiting for it: B1 to B3 and C1 to C4, which touch only code that is built and merged. If the first builds go badly, start with C1. Steps that change `tickora-render` go one after another. `R` is `crates/tickora-render/src`.

| Step | What, and which files | What there is to see | The check that can fail |
| --- | --- | --- | --- |
| **A1** | **One stain on one wall.** `R/decal.rs`, `MeshInstance::marks`, the stream in `R/renderer/packed.rs`, `fs_mark_darkens`, `examples/stains.rs` | A soot mark on a bumpy brick wall under a lamp, before and after | On a corner the pieces fill the box by area within 0.1%. The back of a crate and the wall behind get none. A white wall with a 50% grey stain has half its light before the curve, bumps included. Without marks, all goldens byte for byte |
| A2 | **A stain that covers.** Four pipelines, wall bumps under it, own bumps | Chalk, damp and a crack beside the soot | Chalk with the wall's own material and colour on it cannot be seen: within 2 of 255. Damp is darker away from the lamp and brighter in its highlight |
| A3 | **On every level of detail, and on things that move** | A stained door that opens; a walk away from a wall | At each level, from 30 cm to 20 m and down to 5 degrees, no wall pixel shows through. A missing level is reported |
| A4 | **By rule.** `R/marks.rs`, the file | The crushed gallery's walls: bare, then with its rules | Same seed, same bytes, on 1 and 12 threads. Adding a crate moves no other stain. A stain over the seam of two tiles has the same colour on both sides. All obey height, face and distance |
| A5 | **In the mine's target corner,** then one rules file for each place. `specs/mine/look/marks/`, a new `look/marks.rs` | Camera 4; later the ten pictures | The mine's hash is unchanged. Loading takes under 1 s more. Under the limit |
| A6 | **In levels and the editor.** Kinds `decal`, `stains`; `crates/tickora-level/src/parts.rs`; panels; agent tools | Dropping a stain, moving it, a rule's sliders | Undo restores the file. Moving a wall cuts again only what touches it |
| **B1** | **Bounce in the mine.** `look::bake_scene`, `examples/bake_probes.rs`, the file, the near tiles | The ten pictures, flat light against baked | At every tile at most 96 are sent. The file's hash is current. Turning on the spot changes no wall's light |
| B2 | **It follows the generator.** `Generator::level`; fake bounce lamps out | The lamps dying, in five pictures | At level 0 only lantern and ambient are left. Hash changes once, saved sessions recorded again |
| B3 | **Gobos and new hollows.** `R/bake.rs`, boxes for the slot | A slotted lamp on a floor; the slot's back | A half covered gobo gives half the bounce within 3%. Old bakes without gobos keep their bytes |
| B4 | **For levels.** Kind `light_box`, laying, baking in the editor, `near`, the error when packing | Before and after in the editor | An old file is named. With 200 boxes a walk shows no jump above 1 of 255 |
| **C1** | **One grade for the picture.** `R/grade.rs`, `R/renderer/post.rs`, `Effects` | One view with five grades, side by side | A neutral grade changes no pixel by more than 1, no grade changes none. Every graded pixel is within 1 of the f64 formula, within 3 beside a clamp |
| C2 | **White point and exposure on the ten pictures.** Now a check of step 1 of the order, not a choice between two sets | A sheet: today's set against 1.137 and 0.75 with the new lamps, with the share of black | The wall point of "The light, in numbers" comes out within 3 of 255 of its three sums. At least 15% black with bulbs on |
| C3 | **Strips.** Reading, writing, finding | A screenshot changed in paint.net, and the game with it | An unpainted strip is neutral within 1. A turned or scaled one is refused |
| C4 | **Looks for places.** `tickora-core/src/area.rs`, the mine's five looks | A walk from coal to lime, nine frames | Weights sum to 1 at each tick, turning back never jumps. Save and load in the middle of a fade: same hash and picture |
| C5 | **In levels and the editor.** `grade` of the world, `look_area`, the panel | Wheels moving the picture | A level without `look_area` keeps its hash |
| **D1** | **Relief on one wall.** `R/renderer/relief.rs`, `height_picture`, `depth` | Brick, seen moving past, flat against relief, at three angles | A step of 1 cm shifts by the predicted pixels at 60 and 30 degrees. At a depth of 0 the picture is as without. `TICKORA_ADAPTER=software` passes |
| D2 | **Stains move with it** | A chalk cross on brick, from two sides | The cross stays on its brick within 1 pixel |
| D3 | **Height pictures from the scans.** `tools/surface_bake`, `tools/scan_import/walls.py` | Camera 4: shape only, relief only, both | What the wall's grid already has is gone from the height: their correlation is under 0.1 |
| D4 | **Setting and limit.** Off, simple, full | The three side by side | Under the limit |
| **E1** | **Dust at a lamp and in the beam.** `R/renderer/dust.rs`, bindings visible to vertices; boxes fixed at lamps, sizes of `DUST_SIZE` | A bulb's pool and the beam in a black tunnel, without and with | Outside the cone and in shadow byte for byte as without. Moving 10 m shows no jump. Tick 0 equals tick 16384. The same tick gives the same bytes |
| E2 | **Particles as numbers.** `crates/tickora-particles` | A sheet of the cloud at 12 ages | Tick 600 alone equals tick 600 after 599 others |
| E3 | **Falls in the mine.** `R/renderer/clear.rs` | A roof falling, in nine frames | No hard line at a wall. The mine's hash is unchanged |
| E4 | **Drops.** `tickora_core::drip`, the kind, the mine's puddles | A drop from hanging to ring | The sound's tick is the tick it lands. A note that stops the world stops it |
| E5 | **Emitters with actions,** step 13 of `surfaces.md`; panels | A steam pipe started by a function | As there |

Each step ends with its picture beside the one before, opened for Felipe, and with its measured cost written here.

**Tests that hold for all:** the hash of a recorded run with all five on and all five off is the same; each switch changes the picture; both systems.

## To correct in other pages

`surfaces.md`, by whoever edits it:

| Where | Now | Should be |
| --- | --- | --- |
| "Decals", last paragraph | Drawn as lit meshes; "for the matte part the result is the same" | Only true with the wall's own bumps. Two ways to paint: `darkens` and `covers` |
| Step 11 | `crates/tickora-level/src/decal.rs` | `crates/tickora-render/src/decal.rs`; the mine does not use `tickora-level` |
| "In the renderer" | `Scene3` gains `decals`, `emitters`, `dust` | `MeshInstance::marks`; `Scene3::effects` for the rest |
| Limits | 300 triangles, up to 2,000 by setting; 1,024 decals | 2,000 and 4,096. Dense scanned walls need it |
| "What it will not do" | Decals do not stick to doors; no parallax | They stick to every placed mesh, not to creatures. Relief is here |
| Material file | `drawn` has four values | Also `decal`; new members `paints`, `opacity`, `cells`, `height_picture`, `depth` |
| Particles are lit in the vertex stage | Says nothing of the bindings | The frame group must be visible there |
| Steps 13 to 15 | Dust waits for particles and objects step 12 | Dust, falls and `drip` wait for neither. Only the kind `particles` does |
| Time budget | Decals 0.6 ms | 1.0 ms |
| "Particles", why no bouncing | Drips are one of six ready emitters | Drops are a kind of their own, tied to their sound |
| Materials | Four kinds of drawing | A fifth, `layers`: three layers of colour, surface and bumps mixed by the corner colour, blend smoothness 0.25, for walls, roofs and floors. Open choice, see [bunker-look-order.md](bunker-look-order.md) |
| "Decals", the matte part | A decal shows the wall's highlight through as far as it is clear | A stain that covers brings its own `rough`, mixed by opacity, as the game blends gloss |
| Dust | A box round the eye, 2,000 motes | Boxes at lamps, 80 specks and 5 clouds each; no box round the eye |
| Limits | Decals of 300 triangles, 2,000 by setting | 500 |
| Reflections from probes | As planned | Scaled by `diffuse / (diffuse + specular)`, as the game does |
| Encode | A 2.2 power | The exact sRGB curve as a setting of the scene; the player's gamma on top |

`mine-look.md` is corrected. `phase-8-ambient-probes.md`: a mine whose bulbs have gobos cannot be baked before B3.

## Read again as an opponent

| Attack | Answer |
| --- | --- |
| "Your stains are stickers on a bumpy wall" | True of the older plan. Hence `darkens`, and the wall's UV and tangent kept in the cut |
| "They float when the wall gets simpler with distance" | A cut for each level |
| "They end in a line at each tile's seam" | Each stain cuts every mesh it touches |
| "They swim on relief" | The same march, shift in centimetres |
| "Grading in 16 cells has three points for your whole dark picture" | 32 cells in float, sliders first |
| "Three fades at once break your two tables" | Mixed on the processor, weights sum to 1 |
| "Your bake refuses the lamps you plan" | B3 |
| "The drop and its sound disagree" | One function for both; in the mine the puddle is picked earlier |
| "Relief at arm's length will boil" | `from_eye` in the vertex stage. Still to be seen in D1 |
| "The budget only works on paper" | Yes. Each step has a limit that fails, and the order of what gives way is written |
| "Five new effects on code that has never compiled" | That code is built since |
| "Dust in a mine at rest looks like snow" | Possible. `dust` is one slider, the mine starts at 0.3, and Felipe judges E1 before it goes in |

## Risks

| Risk | What we do |
| --- | --- |
| **Relief costs more than 1.5 ms on the old card.** The riskiest part: no measurement exists anywhere we looked, and stains repeat its march | D1 measures before D2 to D4 are begun. The look does not depend on it: walls have shape without |
| Thousands of triangles of stains load slowly | A4 prints the time. Cut on all threads, each mesh by itself. Then keep the cuts in a file |
| Rules make an even dirt, the same fault as before | One file for each place, and stains by hand at the ten cameras |
| The Bunker's own values change a table here | They stand once, in `look_numbers.rs` |
| Black walls hide all of it | C2 and the share of black decide exposure before stains are judged |

## Open choices

In `notes/overnight-decisions.md` under "Stains, light, grading, depth and dust". The recommended one is assumed here.
