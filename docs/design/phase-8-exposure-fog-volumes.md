# Phase 8 design, items 6 and 7: exposure areas and fog areas

Status: build steps 1 to 4 are built, for review; steps 5 to 9 are not started. Felipe has not approved these choices.

Built before, and unchanged here: distance and height fog (`Scene3::fog`, `atmosphere.rs`, `renderer/air.rs`), and one exposure and white point per scene. Added here: the box both area types share, the fade, and fog inside a box.

## What HPL3 does

| Piece | What is known | Source |
| --- | --- | --- |
| Exposure | set by hand by dividing the level into areas; raised in dark areas, lowered outdoors; no eye adaptation | [1] |
| Exposure area | a box with position, rotation, size, Exposure, WhitePoint and Transition time; changes tone mapping when entered. The level settings hold the default | [2] [3] |
| Fog area | a box that applies fog inside its limits; HPL3's page links to HPL2's for the rest | [4] |
| Fog area fields | colour, start, end, falloff exponent, show backside when inside, show backside when outside | [5] |

HPL2's source, read for behaviour only [6]: fog depends on how far the ray travels inside the box. "Show backside" stops the count at the far wall; without it, fog also covers what lies beyond. Areas are sorted by view depth and blended, then global fog is drawn over them.

The Bunker's executable has both area types and a fade time (`docs/research/bunker-look.md`).

Unknown after many searches of Frictional's blog, wikis, forum and the web:

- the shape of the exposure fade;
- which area wins when two overlap, and which time applies on leaving;
- how the editor's exposure range of -10 to +10 maps to the multiplier in the 2012 code;
- whether HPL3 changed HPL2's fog area formula.

`research-private/` is absent on this machine. Its Bunker notes might answer the first two.

Searched again before building: the exposure area page names the fields and nothing on overlap or leaving, the wiki's "Fog Areas Tips and Tricks" and "Exposure Area Tips and Tricks" sections are empty, and no script function for either area type turned up. HPL2's source confirms the fog formula below: distance inside the box, start, end, falloff exponent, then the colour's alpha.

## What we build

### One box, two uses

`AreaBox` is axis aligned, in fixed point centimetres. An exposure area asks if the player is in it. A fog area asks how much of a view ray is in it.

### Exposure

The sim owns the state. Each tick it picks the area holding the player's location: highest priority wins, then the earliest in the list. Outside every area the level default applies. When the target changes, a new fade starts from the current value, so turning back in a doorway never jumps. The fade is linear and uses the time of the target being entered, the level default included. Spawning and restarting begin settled.

The view copies both values into `Scene3::exposure` and `Scene3::white_point`. No shader changes, and a frame still depends only on its scene. A free screenshot camera uses the player's exposure. `look::staged`, which `mine_shot`, `effect_cost` and the menu backdrop call with their own eye, takes the settled exposure at that eye with height 0, and full exhaust when its generator runs. Otherwise those tools would never show the room.

### Fog

For each pixel, `length` is the part of the ray between the eye and the surface that lies inside the box, or runs past it if the matching backside flag is off. Then:

`amount = clamp((length - start) / (end - start), 0, 1) ^ falloff_exp * density`

`colour = mix(colour, area colour, amount)`

Areas go farthest first. Two boxes that do not overlap have a plane between them, and the box on the eye's side of it is never behind the other, so one order is right for every ray. Where that rule does not decide, the distance from the eye to the nearest point of the box does, then list order. Global fog follows, then beam haze, as today. Overlapping boxes are an approximation.

Fog colour ignores lights, as global fog does. Thick pale fog would glow in an unlit room, so mine colours stay near black, and smoke fades out when the generator stops.

## Public API

New `tickora_core::area`:

```rust
pub struct AreaBox { pub min: Location, pub max: Location }
impl AreaBox { pub fn contains(&self, at: &Location) -> bool; }

pub struct Fade { from: Fx, to: Fx, elapsed: u32, ticks: u32 }
impl Fade {
    pub fn settled(value: Fx) -> Fade;
    pub fn aim(&mut self, to: Fx, ticks: u32);
    pub fn step(&mut self);
    pub fn value(&self) -> Fx;
}

pub struct Exposure { pub exposure: Fx, pub white_point: Fx, pub fade_ticks: u32 }
pub struct ExposureArea { pub volume: AreaBox, pub priority: i32, pub settings: Exposure }

pub struct ExposureState { exposure: Fade, white_point: Fade }
impl ExposureState {
    pub fn settled(at: &Location, level: &Exposure, areas: &[ExposureArea]) -> Self;
    pub fn step(&mut self, at: &Location, level: &Exposure, areas: &[ExposureArea]);
    pub fn exposure(&self) -> Fx;
    pub fn white_point(&self) -> Fx;
}
```

- `Fade` and `ExposureState` also have `hash_into`.
- `contains` includes `min` and excludes `max`, so touching boxes never both match.
- `value` is `from + (to - from) * Fx::from_ratio(elapsed, ticks)`, and exactly `to` at the end. Zero ticks means at once. Aiming at the current target does nothing.

In `tickora_render::atmosphere`:

```rust
pub const MAX_FOG_AREAS: usize = 8;

pub struct FogArea {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub start: f64,
    pub end: f64,
    pub density: f32,
    pub falloff_exp: f32,
    pub color: [f32; 3],
    pub show_backside_inside: bool,
    pub show_backside_outside: bool,
}
impl FogArea {
    pub fn travelled(&self, eye: [f64; 3], direction: [f64; 3], reach: f64) -> f64;
    pub fn amount(&self, eye: [f64; 3], direction: [f64; 3], reach: f64) -> f64;
}
```

- `active` and `check` work as on `Fog`.
- Defaults: density 0, start 0, end 1000 cm (HPL2's 10 m), exponent 1, both flags on.
- `Scene3` gains `fog_areas: Vec<FogArea>`, empty by default. `render3` rejects more than 8 active areas, an empty or non-finite box, and the values `Fog::check` already rejects.
- `tickora_screenshot` adds a `fog_areas` count.

## Shader and budgets

Only `AIR_SHADER` changes.

- The `Air` uniform (group 1, binding 5) gains 8 boxes of four `vec4<f32>`: min and start, max and end, colour and density, exponent and the two flags. 176 + 512 = 688 bytes. `downlevel_defaults` allows 16384 per binding.
- The active count goes in `right.w`, which is 0 today.
- No new binding, texture or pass.
- `fs_air` loops over the count before global fog. The CPU sorts the boxes.
- The box test clips the ray against three pairs of planes. A direction component smaller in size than 0.000001 is replaced by that value with its sign kept (positive for 0), in the shader and the CPU reference.
- A pixel with no surface uses the existing 60000 cm reach.
- `air::needed` is also true when any area is active. With none, scenes run exactly today's passes.

HPL3's bright pass sits at the white point [1], so `look.rs` must set bloom's threshold from the faded white point instead of a constant 11.2.

## The coal mine

Boxes come from tile rectangles through a new `Grid::area(first, last)`. Numbers are starting points for Felipe to judge. The level default stays at 1.0 and 11.2.

| Place | Tiles | Exposure | Fade | Fog |
| --- | --- | --- | --- | --- |
| Generator room | rows 10 to 11, columns 10 to 11; exists today | 1.2, a dark room: no ceiling lamp is within 8 m of its tile centres, and lamp light reaches 5.2 m | 90 ticks | thin warm exhaust, density 0.35, end 600 cm |
| Vault | planned cells `A`, `b`, `t` | 1.4, a dark passage | 120 ticks | cold damp air, density 0.3 |
| Surface | planned rows 24 to 32 | 1.2, raised because it is night | 120 ticks | ground mist, 150 cm deep |

- **Exhaust**: a `Fade` in the sim goes to 1 while the generator runs and to 0 over 300 ticks after it stops. `look.rs` multiplies the fog density by it.
- **Vault and surface** do not exist yet. They wait for ROADMAP 9.10 and the map in `docs/research/chiflon-plan.md`.
- **Height**: the plan keeps the sim flat and raises the surface in the view only. Exposure boxes use sim height 0. `look.rs` lifts the surface's fog box by the same 5 m as its meshes.
- **Global fog** still applies in the yard and may be too dark there.
- **Monster**: its sight uses the sim's own light, never exposure.
- **Showcase**: the pause menu gains "Room exposure" and "Fog areas" switches. They change the view only, so replays match.

`ExposureState` and the exhaust fade join `Mine::hash_state`. This changes the mine's state hashes, so saved sessions no longer replay to theirs, and any mine golden that sees the room. Arena and lighting gain no areas.

## Tests

Core, exact fixed point:

- `contains` on faces, edges and touching boxes.
- A fade hits its start, midpoint and end exactly; reversing halfway never steps by more than one tick's share; zero ticks jumps.
- Priority and ties; leaving uses the level's time; settled start.

CPU reference in f64:

- `travelled` from inside, outside, behind, a miss, a surface inside the box, a ray along an axis, and each flag off.
- With both flags on, moving the eye through a face changes the amount continuously.

Pixels, within one unit of `FogArea::amount` followed by `tone::tone_map` and `tone::encode_byte`:

- A black wall at 400 cm, a box from 100 to 300 cm, end 400, density 0.8, colour 0.5: the centre travels 200 cm, amount 0.4, linear 0.2, byte 78.
- Two separate boxes give the same frame in either list order.
- A box behind the wall, or density 0, leaves the frame byte-identical.
- The same scene drawn after a different one is byte-identical.
- Linear 0.2 at exposures 0.7, 1.0 and 2.0 gives bytes 67, 78 and 105.

Mine: entering and leaving the generator room reaches each target on the predicted tick; the exhaust reaches 0 at 300 ticks.

Arena and lighting goldens must stay byte-identical on both platforms.

## As built

Where the code differs from the plan above:

- **A second fragment entry point, `fs_air_areas`, holds the box loop.** Scenes with no active area keep `fs_air`, so their shader and frame cannot change. The two share the rest of the pass.
- **The processor picks the backside flag.** Whether the eye is inside a box is the same for every pixel, so the uniform carries one flag for each box in `exp_backside.y`, not two and an inside test in the shader.
- **The count sits in `right_area_count.w`,** the renamed `right`.
- **`FogArea` has `new(min, max)` and `filling(&AreaBox)`** instead of `Default`, because no box is a sensible default. Both give density 0, so the area is off.
- **`start` below 0 is an error for an area.** With a negative start, a ray that misses the box would still gain fog.
- **A finished `Fade` forgets where it came from,** so two states that behave the same also hash the same. `Fade` also has `target` and `is_settled`.
- **Inactive areas are dropped before the limit of 8 is checked,** but their values are still validated.
- **The switch is the list, as with `Scene3::fog`:** an empty `fog_areas`, or density 0, turns the effect off. Exposure areas are off when the view passes the level's own values.
- **Cost is measured by `air_areas --cost` in `tickora-render`,** not by `effect_cost`, because the mine has no areas yet. Step 6 must add the variants to `effect_cost` and clear `fog_areas` in its `only` function.
- **The speed pass changed nothing here.** The `Air` uniform goes through the kept buffer and is written only when it changes; mesh caching, texture caching and the software adapters' lock are untouched.
- **Boxes are sorted by the plane between them, not by distance alone.** The first version used only the distance, and a long box beside the eye was then drawn over a separate box ahead of it. `FogArea::covers` holds the rule and `farthest_first` applies it on the processor, so the shader is unchanged. Sorting in the shader by each ray's entry distance gave the same picture, but one area took 0.67 ms over no pass instead of 0.12 ms, and 8 boxes in a row with fog 2.25 ms instead of 0.33 ms.
- **Known limits:** boxes that overlap have no right order for a whole box and go by distance, so one can wrongly cover the other. Three or more separate boxes can cover each other in a ring; then one pair blends in the wrong order. Separate or touching boxes are otherwise right from every eye. Thick fog over smooth walls shows faint bands, because the output has 8 bits and no dither.

`cargo run --release -p tickora-render --example air_areas` draws a lit hall and a dark boiler room with each effect on and off, both backside settings and the exposure fade.

## Build steps

Each step ends in one commit.

1. `area` module in `tickora-core` with its tests.
2. `FogArea` and its CPU reference and checks in `atmosphere.rs`.
3. `Scene3::fog_areas`, the uniform, the shader loop, pixel tests and screenshot metadata. Run arena and lighting goldens.
4. The cost variants, measured numbers written here.
5. Mine exposure: `Grid::area`, the generator room, state, hash, and bloom threshold.
6. Mine fog: the exhaust and its fade.
7. Menu switches.
8. After the ambient probes, which change the mine's brightness: a contact sheet of candidate exposures (1.0, 1.2, 1.4) and densities, opened for Felipe. Set his values, then record mine goldens.
9. After 9.10: the vault and surface areas.

## GPU cost

Exposure adds none. Fog areas add at most 8 box tests per pixel to a pass the mine already runs. A scene with no other air effect also pays for the pass itself.

Measured with `air_areas --cost 2000` at 1920x1080 on an RTX 3060 (DX12), inside the example's boiler room, every box filling the whole view, variants interleaved in a fixed cycle, three runs. The times are whole frames, processor included, because GPU timestamps are an optional feature. Medians of the three runs:

| Variant | Median ms | p99 ms | Longest of all ms | Added to no pass |
| --- | --- | --- | --- | --- |
| No air pass | 0.999 | 1.762 | 8.479 | |
| One area | 1.111 | 1.904 | 9.469 | +0.112 |
| 8 areas | 1.323 | 2.203 | 15.666 | +0.324 |
| Fog | 1.107 | 1.884 | 16.927 | +0.108 |
| Fog and one area | 1.117 | 1.871 | 17.439 | +0.118 |
| Fog and 8 areas | 1.331 | 2.273 | 11.500 | +0.332 |

That fixed cycle always drew each variant after the same one, as `bounced_light` once did, so the example now shuffles the order every round. The numbers held, because no variant here is heavy enough to slow the next: four alternating pairs of `air_areas --cost 1000`, fixed and shuffled, added 0.107 and 0.113 ms for one area, 0.318 and 0.333 for 8, 0.107 and 0.113 for fog, 0.333 and 0.339 for fog and 8 areas. Medians, p99 and longest frames were as noisy as before.

So the pass itself costs about 0.11 ms, the first area on top of fog 0.01 ms and 8 areas on top of fog 0.22 ms. The medians repeat within 0.05 ms; the longest frames are noise from other programs, since they are as long with one area as with 8. No GTX 1080 has run it.

Sorting by the plane between boxes costs nothing that shows. Four alternating pairs of `air_areas --cost 1000`, the distance sort before and the plane sort after, medians of the four runs, longest frame of all. "8 in a row" is 8 touching boxes one behind the other, listed nearest first:

| Variant | Median ms, before / after | p99 ms, before / after | Longest ms, before / after |
| --- | --- | --- | --- |
| No air pass | 0.984 / 0.986 | 1.586 / 1.345 | 4.749 / 4.375 |
| One area | 1.107 / 1.105 | 1.803 / 1.473 | 6.955 / 13.149 |
| Fog and 8 areas | 1.316 / 1.313 | 1.964 / 1.923 | 6.683 / 16.433 |
| Fog and 8 in a row | 1.316 / 1.312 | 2.031 / 1.824 | 18.598 / 6.816 |

The mine, which has no areas, did not get slower: six pairs of 10 s headless runs in alternating order gave a median of 3.13 ms before and 3.10 ms after. p99 was 4.9 and 5.5 ms and the longest frame 28.9 and 19.0 ms. The runs were noisy, with single medians from 3.0 to 3.8 ms. An earlier set of five pairs, always with the new build second, gave 3.15 and 3.20 ms.

For the mine, add two variants to `cargo run --release -p tickora-mine --example effect_cost`: the generator room alone, and 8 boxes that fill the view. Its `only` function must also clear `fog_areas`, or the `none` baseline would pay for them. It waits for the GPU and reports median frame time. Name the adapter in the result, and run it on a real GTX 1080 when one is available. If 8 boxes add more than 0.3 ms to the pass there, lower `MAX_FOG_AREAS` to 4.

## Decisions

| Decision | Alternative | Why |
| --- | --- | --- |
| Exposure state in the sim | fade in the view | replays and screenshots at a tick always agree |
| Linear fade | equal steps in stops | exact in fixed point; HPL3's curve is unknown |
| Priority, then list order | newest entered wins | needs no history; HPL3's sound areas use priority [7] |
| Linear multiplier | HPL3's editor range | matches Frictional's code [1] |
| Axis-aligned boxes | rotated, as HPL3 | the mine is a grid; rotation can come later |
| Two backside flags | one flag | HPL2's fields; fog can jump at a face when they differ |
| Sort by the plane between boxes, then distance | view depth, as HPL2 | right for every ray between separate boxes, and turning on the spot cannot reorder fog |
| Loop in the air pass | draw each box, as HPL2 | no new pass; the cap keeps cost bounded |

## Sources

1. HDR Lightning, 2012: https://frictionalgames.blogspot.com/2012/09/tech-feature-hdr-lightning.html
2. HPL3 exposure areas: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/exposure_areas
3. HPL3 level settings: https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Level_Settings
4. HPL3 fog area mode: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/fogarea_editmode
5. HPL2 fog areas: https://wiki.frictionalgames.com/page/HPL2/Fog_Areas
6. HPL2 source: https://github.com/FrictionalGames/AmnesiaTheDarkDescent (`Renderer.cpp`, `RendererDeferred.cpp`, `FogArea.cpp`)
7. HPL3 soundscape areas: https://wiki.frictionalgames.com/page/HPL3/Areas/SoundScape_Area
