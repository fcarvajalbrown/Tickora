# Phase 8 design, item 10: sky and ground ambient, irradiance probes

Status: steps 1 to 4 are built in `tickora-render`, for review; the mine does not use them. Felipe has not approved these choices. Where the code and the plan disagree, "As built" is right.

Today every surface gets one flat `Scene3::ambient`. This adds an ambient colour that depends on which way a surface faces, and probes that hold bounced light and follow the generator.

## What HPL3 does

| Fact | Source |
| --- | --- |
| Ambient is "hemispherical lighting": a sky and a ground colour blended by the surface normal, through a dot product | [Frictional, sunlight with shadows](https://frictionalgames.blogspot.com/2010/10/tech-feature-sunlight-with-shadows.html) |
| Sky and ground colour are level settings of the directional light | [HPL3 level settings](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Level_Settings) |
| Global illumination was limited to spherical harmonics and came late in SOMA | [GamingBolt, paraphrasing Thomas Grip](https://gamingbolt.com/?p=244793) |
| A probe is a box light with `UseSphericalHarmonics`, plus Size, ProbeOffset, Weight, Bevel and FalloffPow | [SH Probes](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/SH_Probes) |
| Script fades a named set in on all its probes, or on one probe, over a time, while the active set fades out | [IrradianceSet API](https://wiki.frictionalgames.com/page/HPL3/SOMA/Scripting/Scripting_Api/IrradianceSet) |

Unknown after seventeen web searches: how HPL3 bakes probes, how many coefficients it keeps, what Weight and Bevel mean exactly, how overlapping probes combine, the fade curve, and the Bunker's own settings. A [video tutorial by TiMan](https://www.youtube.com/watch?v=K9cfQLO92jg) exists and was not watched. `research-private` is absent on this machine; the Bunker notes there might have answered the combine rule and the set names.

## What we build

- **Hemisphere**: `mix(ground, sky, 0.5 + 0.5 * n.z)`. Up is +Z. Equal colours give flat ambient.
- **Probes**: axis-aligned boxes, as in HPL3, each with nine RGB coefficients. Nine average about 1% error for diffuse light ([Ramamoorthi and Hanrahan](https://cseweb.ucsd.edu/~ravir/papers/envmap/index.html)).
- **Sets**: a probe file holds named sets. The game gives each probe a level per set; the CPU sums them before upload, so the shader only sees one set of coefficients.

`ambient` stays as a floor. The hemisphere applies where no probe reaches:

```
light = ambient + mix(hemisphere(n), probes(p, n), coverage(p)) + direct lights
```

Probes hold bounced light only. Lamps and the torch stay real-time.

### Box weight

Per axis, `clamp((half - abs(p - centre)) / bevel, 0, 1)`; the weight `w` is the product of the three.

- `probes = sum(w * light) / sum(w)`
- `coverage = clamp(4 * sum(w), 0, 1)`

In the mine each open tile gets one probe at its centre, 125 cm up. Boxes have a half size of 187.5 by 187.5 by 275 cm and a bevel of 75. Neighbours then blend linearly over 75 cm, coverage is 1 everywhere inside a tunnel, and a box reaches only 37.5 cm into rock that is at least 300 cm thick. Where the rock surface lies deeper than that behind the tile's edge, the box must grow to reach it.

The first plan was a half size of 225 and a bevel of 150, which overlaps 150 cm. That costs 0.48 ms of the 0.5 ms budget against 0.40 (see "GPU cost"). Drawn in the example rooms with one box a tile, the narrower overlap showed no seam and leaked less light through their 30 cm wall. The layout has no open tiles that touch only at a corner, so light does not leak there; a test keeps that true.

## Baking

A CPU tool in f64, not the headless renderer.

1. Take the static scene's triangles from `Scene3::triangles` and build a median-split tree.
2. Give each material one linear albedo: its texture's mean after decoding, times vertex colour, capped at 0.95.
3. From each probe, trace 1,024 fixed spherical Fibonacci directions.
4. Shade each hit with the `light` module's own falloff and cone functions, plus a shadow ray per light. A miss returns the hemisphere colour for that direction.
5. Project onto nine coefficients and scale the bands by 1, 2/3 and 1/4. That matches the renderer's albedo times light, with no pi.
6. Run three passes. Passes two and three also light each hit with the previous pass's probes.

Nothing is random. Each pass reads only the finished previous pass, so thread order cannot change the result. The same machine always writes the same bytes. `cos` and `pow` may round differently on Linux, so tests compare values, not bytes.

The bake is an error, naming the probe, when over a quarter of its rays hit the back of a triangle: that probe is inside something. It also rejects spots with a gobo, which it does not model.

`look::bake_scene` builds the mine input: all 166 open tiles and all 22 lamp spots at full power. It leaves out bulbs, the small glow lights that fake bounce today, the generator, the lift, cans, the player and the monster.

## Storage

One little-endian binary file, `assets/gen/mine/probes/mine.tkp`:

- magic, format version, input hash, probe count, set names;
- per probe: centre, half size, bevel (7 f32);
- per set and probe: 27 f32, already multiplied by the basis constants.

For 166 probes and one set that is 166 * (28 + 108) = 22,576 bytes plus a short header. The mine folder is 11,821,897 bytes against its test limit of 12,582,912, so 761,015 are free.

The input hash covers the layout, the mesh and texture bytes used, the lamp constants and a baker version, through `StateHasher`. A test recomputes it, so a changed layout without a new bake fails.

## Generator on and off

The mine bakes one set, `lamps`. With the lamps off there is no static light, so the dark state is level 0 and needs no data. The format allows more sets.

- `Generator` gains `level: u32`, 0 to 30. Each tick it moves one step towards `running`. It is hashed.
- It starts at 30, since the generator starts running. The tools and tests that build a `Generator` by hand must set it too.
- `look` uses `level / 30` for both the lamps and the `lamps` set. Bounced light never outlives its lamp. The `running` checks in `staged`, `lamp_power` and the bulb become `level > 0`, or the lamps would still switch off at once.
- In the flicker states, the set level is also multiplied by the mean flicker factor of all lamps at that tick (`lamp_power` without the level).
- Rules keep reading `running`, so play does not change.

## Rust API

In a new module, `tickora-render/src/ambient.rs`:

```rust
pub const MAX_PROBES: usize = 96;
pub const MAX_PROBE_SETS: usize = 4;

pub struct Hemisphere { pub sky: [f32; 3], pub ground: [f32; 3] }
pub struct ProbeBox { pub centre: [f32; 3], pub half: [f32; 3], pub bevel: f32 }
pub struct Irradiance(pub [[f32; 3]; 9]);
pub struct Probe { pub bounds: ProbeBox, pub light: Irradiance }
pub struct ProbeField { /* private */ }

impl ProbeField {
    pub fn read(bytes: &[u8]) -> Result<Self, String>;
    pub fn write(&self) -> Vec<u8>;
    pub fn len(&self) -> usize;
    pub fn input_hash(&self) -> u64;
    pub fn probe(&self, index: usize, levels: &[(&str, f32)]) -> Result<Probe, String>;
}

pub fn light_at(hemisphere: &Hemisphere, probes: &[Probe], point: Vec3, normal: Vec3) -> [f64; 3];
```

`Scene3` gains `hemisphere: Hemisphere` (black) and `probes: Vec<Probe>` (empty). Too many probes, non-finite values, a bevel of 0 and a negative level are errors.

In `tickora-render/src/bake.rs`:

```rust
pub struct Bake { pub rays: u32, pub passes: u32 }
pub fn bake(scene: &Scene3, boxes: &[ProbeBox], settings: Bake) -> Result<Vec<Irradiance>, String>;
```

The mine sends probes for tiles in sight and their neighbours, whatever the heading, so turning cannot change the light. Sampling the layout gave at most 60; a test checks every tile.

## Shader and budgets

Group 0 gains binding 3, a uniform block separate from `Frame`:

| Part | Bytes |
| --- | --- |
| sky + probe count, ground | 32 |
| 96 probes of nine `vec4`; the spare `w` values hold centre, half size and bevel | 13,824 |
| Total | 13,856 of 16,384 |

`Frame` stays at 3,696 bytes. No texture, sampler or storage buffer is added.

`lit` takes its starting light as a parameter. `fs_lit` and `fs_lit_bumped` pass `frame.ambient.rgb`, as now. New entry points `fs_lit_probed` and `fs_lit_bumped_probed` add the hemisphere and probes. The renderer picks them only when a scene has a non-black hemisphere or a probe. The unused binding gets a zero block. `AIR_SHADER` shares this frame layout and needs no change.

The probed path loops over the probes, skips boxes that miss the point, evaluates the rest and clamps the sum at 0, since nine terms can dip below it. It uses the bumped normal. Hands, monster and props are lit by position with no extra work.

## Tests

- `ambient` units: the hemisphere at up, down and sideways; box weights at centre, bevel and edge; two neighbour boxes sum to 1 along a tunnel; file round trip; bad inputs are errors.
- `render3` pixels within one unit of `light_at` in f64 plus the tone curve: a white cube under a red sky and blue ground; a floor across two probes; a point outside every box; two sets at 0, 0.5 and 1; a bumped surface.
- `bake`:
  - no geometry and equal sky and ground returns that colour for any normal;
  - unequal colours return the analytic two-thirds contrast;
  - one light in a closed box matches a brute-force f64 integral over its walls within 2%;
  - a wall blocks light;
  - thread count does not change the bytes;
  - a buried probe is an error.
- Mine: input hash is current; four probes baked again match the file within 0.1% of its largest value; at most 96 probes at every tile; no corner-only tiles; `level` ramps and reverses.
- Goldens: arena and lighting frames recorded before and after with `tools/shot_baseline` are byte-identical.

## As built

Where the code differs from the plan above:

- **`Scene3` gained one field, `indirect: Indirect`,** instead of `hemisphere` and `probes`. It holds both, plus `enabled`. With `enabled` false the frame is byte-identical to one without probes, so a graphics menu needs to change only that. A later addition will not touch every scene literal again. The switch is not in `Display`, because `coal-mine` builds that struct in full.
- **`light_at` is a method of `Indirect`** and returns 0 when it is off. It leaves out `Scene3::ambient`.
- **A box has a `probe_offset`,** after HPL3's `ProbeOffset`: the light is captured at the centre plus the offset, so a box can fill a room whose middle is a pillar. The name is on HPL3's wiki with the value `0 0 0` and no explanation; what it does there is inferred. It is used by the baker and kept in the file, and the shader never sees it.
- **The file has 10 numbers a box, not 7,** because of the offset: 166 probes in one set take 24,568 bytes plus a header of 24 bytes and the set names. The format lives in `probes.rs`, apart from `ambient.rs`. A file can hold more than 96 probes; the limit is per frame.
- **The file is the same on Windows and Linux,** byte for byte, not only on one machine. The plan expected `cos` and `pow` to differ. `portable.rs` computes sine, cosine and powers with only the operations IEEE 754 fixes exactly, and agrees with the standard library within 1e-13. A test compares the hash of a whole file with a fixed value, so CI on both systems checks it.
- **`Bake` also has `threads`.** It does not change the result.
- **`bake::input_hash` is in the engine** and covers everything the bake reads: placed triangles, surface colours, lamps, ambient, boxes, rays, passes and `BAKER_VERSION`. The mine only has to compare it with the file's.
- **The baker takes any number of lamps,** not the renderer's 16 and 4.
- **Every lamp is blocked by walls in the bake,** also one that casts no shadow in the renderer. A spot ignores what is nearer than its near plane, as its shadow map does. A point light has no near plane, so its lamp mesh must be left out of the baked scene.
- **A surface seen from behind gives no light.** Front and back come from the vertex normals, which are what the renderer lights by, not from the winding.
- **Every pass uses the same rule:** light a hit with `ambient`, the lamps and `Indirect::light_at` over the previous pass's probes, which start black. A hit no probe reaches therefore gets the hemisphere from the first pass on, as the renderer draws it.
- **The speed pass fits.** The block goes through the kept uniform buffers and is written only when it changes. Fog areas and haze share the frame group and need no change.
- **A lookup finds the probes near a pixel.** The plan's loop tested every box at every pixel. With 96 boxes that cost nearly 8 ms on the RTX 3060 (7.7 ms, measured before the benchmark was corrected), most of it for boxes the pixel was not in. Now the space the boxes cover is cut into 48 slabs along each axis, and each slab holds a mask of 96 bits: which boxes reach it. A pixel combines its three masks and visits only what is left. The picture did not change by a byte. The masks take 2,304 bytes and their origin and scale 32, so the block is 16,192 of 16,384 bytes. This replaces the grid texture the plan kept in reserve.
- **The probed pipelines are made at start,** two more than before, so switching probes on causes no hitch.
- **The cost and the pictures come from `bounced_light` in `tickora-render`,** not `effect_cost`. Step 7 must add the mine's variants and reset `indirect` in its `only` function.

`cargo run --release -p tickora-render --example bounced_light` bakes a lamp-lit room beside a dark one, writes the `.tkp` file and draws both rooms without and with probes.

Limits:

- Every box that covers a pixel costs about 0.24 ms at 1920 by 1080 when it covers the whole screen. Lay boxes side by side with a small overlap; do not stack them.
- Lay boxes so that they end inside the wall. A box that reaches past a wall leaks light through it.
- Keep the bevel at most twice the part inside the wall, with full weight at the floor and the ceiling. The weight is then at least a half at a wall and a quarter in a corner, and `COVERAGE_GAIN` of 4 makes that full coverage. A larger bevel lets the hemisphere in at corners. The mine's boxes are at this limit: 37.5 cm inside the wall and a bevel of 75.
- Light changes smoothly between probes, so a small shadow under a crate gets the light of the whole box. SSAO is meant to darken it.
- HPL3's own rules for overlap, `Weight`, `Bevel` and baking are still unknown. Four more searches and a second reading of its probe page found only example values.

## Light sets, as built for the mine

Step 6 of [bunker-look-order.md](bunker-look-order.md). Where this section and the plan above disagree, this section is right.

**What was looked at before writing,** in the order of the rule:

| Source | What it has | Taken |
| --- | --- | --- |
| HPL2, Frictional's public source (`RendererDeferred.cpp`) | One flat ambient box light for each room. No bounce, no probes | Nothing to port |
| HPL3 as The Bunker ships it (`docs/research/bunker-study.md`) | Box lights with nine coefficients a colour, joined as a weighted mean; sets with a name that script fades; boxes laid by hand and baked in the editor, 37 in one wing; light boxes that mask | The boxes, the mean and the named sets, which were built already. The bake itself is not public, so ours stays |
| A grid of probes through all space (Unity's light probe volumes, Bevy's irradiance volumes) | A probe every so many metres, also inside rock; leaks are fought with extra data for each probe | Not taken: most of a mine is rock, and a box that ends inside the wall cannot leak |
| `bake.rs`, `probes.rs`, `ambient.rs` of this engine | Steps 1 to 4 above | Kept and extended. Nothing new was written where these served |

**What the engine gained.**

- **A set for each group of lamps.** `bake::LightSet` names the point and spot lights of one set; `bake::bake_sets` bakes all sets in one go, with one tree and one round of rays, and `bake::bake_field` returns the finished `ProbeField` with its hash (`bake::sets_hash`). A set that is not `open` takes no ambient and no sky, so the sets of single lamps add up to the bake of all lamps at once; a test holds that within a hundred-thousandth.
- **Why a set for each lamp, where The Bunker has one for an area.** In the mine a lamp flickers by itself, only the nine nearest are lit, and a bulb can die. With one set the roof over a dead bulb would stay lit. The game multiplies each set by what its lamp gives in that frame, so bounced light never outlives its lamp.
- **The square form of a spot** is baked as the renderer draws it (`Square` in `bake.rs`, against `light::spot_square`).
- **A surface's own colour** (`Material::color`) now darkens what it throws back.
- **The file is format 2.** A set stores only the probes it lights, each with its number, so 24 sets over 166 boxes take 45 KB and not 430 KB. `ProbeField::without_faint` drops probes a set lights by less than a given value. A file holds up to 64 sets. `ProbeField::lit` sums sets by number, for a game that does it every frame.
- **`BAKER_VERSION` is 2,** because of the colour and the square form.

**Leaks.** Nothing was added to the shader. A box ends 37.5 cm inside the rock, the rock between two galleries is at least 300 cm, and `boxes_meet_only_where_the_galleries_meet` in `crates/tickora-mine/tests/bounce.rs` fails if two boxes ever overlap across a corner of rock. In the bake every lamp is blocked by walls. What is not solved: a door or a fallen roof that closes a gallery after the bake (see "Known faults" in the order).

**The command.** `cargo run --release -p tickora-mine --example bake_light` bakes the mine and writes `assets/gen/mine/light/mine.tkp`; `--check` says whether the file is current, `--threads N` changes nothing in the bytes. A game written in Rust does the same with three calls: build a `Scene3` of what stands still, lay its `ProbeBox`es, call `bake_field`. A level made in the editor cannot be baked yet: the kind `light_box` and the editor's button are step B4 of [bunker-air.md](bunker-air.md).

| Measured | |
| --- | --- |
| The mine: 166 boxes, 24 sets, 59,978 triangles, 1,024 rays, 3 passes | 0.42 s on 12 threads of this computer, 1.54 s on one |
| The file | 45,149 bytes |
| Same bytes | With 1, 5 and 12 threads for the mine's file, and with 1 and 2 in the engine's test. `portable.rs` keeps Windows and Linux equal; this file was baked on Windows only, and the mine's test that compares hashes runs on both |

## Build steps

Each ends in a commit and a push.

1. `ambient` module with hemisphere, boxes, `light_at` and unit tests.
2. Binding 3, probed entry points, `Scene3` fields and pixel tests. Compare arena and lighting bytes.
3. Probe file format and tests; `*.tkp binary` in `.gitattributes`.
4. `bake` module and tests.
5. `look::bake_scene`, `cargo run --release -p tickora-mine --example bake_probes`, the committed file and its hash test.
6. `Generator::level`, lamps and probes on it, mine tests. This changes the mine's state hash: check saved sessions.
7. `effect_cost` variants; record the numbers here.
8. Tune glow lights and exposure with `mine_sheet.sh`, for Felipe to judge. Then record mine goldens.

## GPU cost

Measured with `bounced_light --cost 1000` at 1920 by 1080 on an RTX 3060 (dx12), headless, median of four runs, longest frame of all. "Added" is the median of the four differences from the same run's frame without probes.

| Variant | Median ms | p99 ms | Longest ms | Added |
| --- | --- | --- | --- | --- |
| No probes | 0.83 | 1.11 | 1.7 | |
| Hemisphere alone | 0.98 | 1.30 | 1.9 | +0.15 |
| 12 baked probes | 1.10 | 1.43 | 2.3 | +0.27 |
| 96 probes over 16 rooms | 1.19 | 1.55 | 2.6 | +0.36 |
| 96 mine tiles, 150 cm overlap (the first plan) | 1.32 | 1.71 | 2.7 | +0.48 |
| 96 mine tiles, 75 cm overlap (the plan now) | 1.24 | 1.58 | 2.8 | +0.40 |
| 96 mine tiles, 56 cm overlap, bevel 28 | 1.21 | 1.58 | 2.5 | +0.38 |
| 96 probes on every pixel | 24.11 | 25.03 | 26.4 | +23.3 |

The medians move by about 0.05 ms from run to run, but each "Added" stays within 0.01 ms, except in the last row, where it moves by 0.2. The last row is a layout no level should have.

The budget is 0.5 ms. The tile rows are the example rooms, 500 cm wide, with a box on every 300 cm tile, so up to four boxes meet in view; a tunnel one tile wide has at most two in most places. The mine itself is not measured, and a GTX 1080 figure needs that card.

An earlier version of this table gave about a third of these costs. That benchmark drew its variants in a fixed order, so the frame without probes nearly always followed the 24 ms one and came out slower than it is. The order is now shuffled every round and the 24 ms variant is timed on its own.

A scene without probes did not get slower. Four alternating pairs of the build before this work and after it: `air_areas` without fog 0.99 and 0.99 ms, p99 1.59 and 1.59 ms, longest 10.9 and 33.3 ms, one stray frame; the mine in `effect_cost` 3.06 and 3.12 ms without effects and 3.79 and 3.85 ms with all, single runs from 2.98 to 3.50 ms.

Bake time for 1,024 rays and 3 passes, median of 15 on a 12-thread processor in use by other builds: 12 probes, 216 triangles and one lamp take 5 ms, or 14 ms on one thread; 168 probes, 3,024 triangles and 14 lamps take 99 ms, or 492 ms on one thread. The mine has about as many probes and more triangles and lamps.

For the mine, add `hemisphere` and `probes` variants to `effect_cost` and reset `indirect` in its `only` function, so `none` stays a baseline. It times whole frames, so use many rounds; GPU timestamps are an optional feature.

## Decisions

| Decision | Alternative | Why |
| --- | --- | --- |
| HPL3's boxes, found through slab masks | a 3D grid in a texture: constant cost, no probe limit | HPL3 first, fits any room shape, needs no new texture |
| CPU baker | cube faces from the headless renderer: exact gobos and textures | pixels differ per adapter; the renderer stops at 16 spots and 4 shadows, and the mine has 22 lamps |
| Nine coefficients | four: 64 bytes per probe | a lamp overhead needs the sharper shape; the budget fits |
| Bounced light only | bake lamps fully | keeps shadows, flicker and highlights live |
| Normalised overlap with coverage | box lights that add, or replace by priority ([HPL3's plain ones](https://wiki.frictionalgames.com/page/Hpl3:Tools:maineditors:common:lights)) | no bright seams or hard edges; HPL3's rule for probes is unknown |
| Sum sets on the CPU | blend in the shader | half the uniform data; exact, since light adds up |
| 30-tick linear fade | instant switch | HPL3 fades sets; the length and curve are ours |
| Hemisphere on its own | part of a directional light, as in HPL3 | Tickora has none yet |

## Out of scope

Specular probes, environment maps, moving lights in the bake (the torch does not bounce), rotated boxes, and HPL3's Weight and FalloffPow until their meaning is known.
