# Phase 8 design, item 8: SSAO, spatial pass only

Status: proposed. Felipe has not approved these choices.

SSAO (screen-space ambient occlusion) darkens corners and contact points that indirect light would not reach. This item builds Frictional's version without its temporal pass. That pass blends in the previous frame, so a screenshot would depend on earlier frames.

## What HPL3 does

From the posts and wiki pages under Sources:

- It runs at half resolution. Each pixel compares its view-space position with 16 neighbours in a growing circle. The search radius is 1.5 m, and the circle grows up to half the screen.
- Each neighbour adds `max(0, cosine to the normal) * max(0, 1 - distance / radius)`. The result is `max(0, 1 - sum / 16)`.
- A separable 5x5 bilateral blur runs before the temporal pass and another after it. A neighbour more than 2 cm away in depth is skipped.
- The upsample weighs the four nearest half-resolution pixels by bilinear position and by depth, with a 10 cm window.
- The whole effect cost 1.1 ms at 1920 by 1080 on an AMD 5870.
- Fine occlusion is baked into diffuse textures; SSAO supplies the medium scale.
- The result goes in the light buffer's alpha, "so that we can choose if a light should be affected by the SSAO or not". Point and spot lights have an "Affected By SSAO" setting in the editor.
- Normals and depth come from the G-buffer that pre-pass lighting draws first.

Unknown after repeated searches: the default of "Affected By SSAO", how the sample circle is rotated per pixel, the blur weights, whether the normal includes the normal map, and whether specular is dimmed. `research-private/` is absent on this machine. Its Bunker notes might have answered the first.

## What we build

It runs only in the lit view, when `Scene3::ssao.strength` is above 0.

| Pass | Size | Output |
| --- | --- | --- |
| Prepass | full | `Depth32Float`, and world normals in `Rgba16Float` |
| Occlusion | half | `R16Float` |
| Blur across, down, across, down | half | two `R16Float` targets in turn |
| Upsample | full | `R16Float` |
| Lit pass, as today | full | reads the upsampled value |

At 1920 by 1080 the targets take about 31 MB.

### Depth and normals

The renderer is forward: depth exists only after lighting, which is too late, and normals are never stored. So the scene is drawn once more, first, from the same vertex buffers. The prepass writes depth and the interpolated mesh normal, not the normal-mapped one. One pipeline then serves plain and bumped surfaces.

View depth is `near / depth`, because depth is reversed with an infinite far plane. It is read from the 32-bit depth buffer. A 16-bit float steps by 1 cm past 10 m, too coarse for a 2 cm limit.

The lit pass still clears and fills its own depth. Reusing the prepass depth would save overdraw, but needs `@invariant` positions and can change which coplanar surface wins.

### Occlusion

Half pixel `h` stands for full pixel `2h`, as haze does. In half pixels, the circle's radius is:

`R = min(radius * W / (2 * tan(fov / 2) * z), W / 2)`

`W` is the half-resolution width and `z` the view depth. Sample `i` sits at `(i + 2) / 18 * R`, the spacing in Frictional's listing. Its direction turns by the golden angle per sample, plus one of 16 phases picked from a 4x4 ordered pattern on `h & 3`.

Each position is rebuilt at the centre of the pixel actually read, so a flat wall does not shade itself. Samples outside the screen, on the background or on the centre pixel add nothing, but the divisor stays 16. Background pixels are fully open.

### Blur

The two 5x5 blurs run back to back, with weights 1, 4, 6, 4, 1 on each axis. Together they span about 18 full pixels; Frictional says removing the grain takes more than 17.

One change: the 2 cm limit is measured from the centre pixel's surface plane, `abs(dot(normal, offset)) <= 2 cm`, not along view depth. On a floor seen from 1.7 m up at 1080p and 90 degrees, neighbouring half pixels already differ by more than 2 cm of depth beyond about 4 m. The blur would switch itself off there, with no temporal pass to hide it.

### Upsample

Weight per tap: `bilinear * max(0.00001, 0.1 - abs(depth difference in metres))`. Frictional's listing adds the two terms; multiplying leaks less across edges and matches our haze upsample. The output is `1 - strength * (1 - open)`.

### Applying it

Ambient light is always multiplied by the result. A point or spot light is multiplied, diffuse and specular, only when its `affected_by_ssao` is true. Fog, haze and bloom are untouched.

## Rust API

```rust
pub struct Ssao {
    pub strength: f32,
    pub radius: f64,
}
```

- `Scene3::ssao`. The default is strength 0 and radius 150 cm. Strength 1 is HPL3's formula. `check` wants strength from 0 to 1 and radius from 1 to 1000.
- `PointLight::affected_by_ssao` and `SpotLight::affected_by_ssao`, both false by default.
- New public module `occlusion`, the f64 reference: `sample_offsets`, `openness`, `blurred` and `upsampled`. They take depth and normal per pixel from a closure, so tests can use exact planes.

## Shaders and budget

`MESH_SHADER` gets `if OCCLUDED { ... }` blocks around the multiplications. It is compiled twice with a different ending:

- Plain: `OCCLUDED` is false and `openness` returns 1. No new binding. The air shader uses this ending too.
- Occluded: `OCCLUDED` is true and `openness` loads the upsampled texture.

The plain arithmetic is unchanged, so its pixels should be too. The goldens decide.

| Where | Binding | Content |
| --- | --- | --- |
| Lit, group 2 | 0 | upsampled openness, `texture_2d<f32>`, not filterable |
| Prepass, group 0 | all | the existing frame group |
| SSAO passes, group 0 | 0 | uniform, 320 bytes |
| | 1 | prepass depth |
| | 2 | normals (occlusion and blur) |
| | 3 | previous half-resolution result (blur and upsample) |

- The uniform holds the camera axes, near plane, both half-angle tangents, full size, radius and strength in 64 bytes, then 16 directions and 16 phases in 256. The CPU computes these, so adapters do not disagree over `sin` and `cos`.
- The light flags use spare zeros: `falloff.y` for points, `specular.w` for spots. `Frame` stays at 3,696 of 16,384 bytes.
- The bumped lit shader uses 5 of 16 textures and 3 of 4 bind groups. All formats render without optional features.
- Every read is `textureLoad`. `Scratch` slots gain a format.

The ambient probe design adds group 0 binding 3 and probed entry points; group 2 avoids the binding. SSAO multiplies the starting light that design passes to `lit`, probes included. Build the probe shader first: both endings then compile the probed entry points too, giving 8 lit pipelines (plain or bumped, probed or not, occluded or not).

## Tests

Pixel tests compare the renderer with the f64 reference on exact planes, within two 8-bit units.

1. Reference: a single plane is fully open at any angle; a floor meeting a wall darkens towards the corner; a wall 1.5 m or more away adds nothing; the radius stops at half the screen; the 16 phases are distinct.
2. Reference blur: a constant stays constant; a 3 cm step does not mix; a sloped floor does. Upsample: at a pixel between taps, a tap 1 m away changes the result by less than 0.001 when another tap matches.
3. Renderer, floor and wall, ambient only: chosen pixels equal the base colour times the predicted openness, through the tone curve.
4. Renderer, one flat wall at 0, 45 and 80 degrees: within one unit of the frame without SSAO.
5. A light with the flag off gives the same pixel as without SSAO when ambient is black. With the flag on, it matches the prediction.
6. A box in front of a far wall: no dark or bright rim on the wall beyond the reference's prediction.
7. Render A, then B, then A: both A frames are byte-identical. Changing only the tick changes nothing.
8. Strength 0 is byte-identical whatever the radius. Unlit and wireframe ignore it.
9. Odd sizes and the 16 pixel minimum render; bad values are errors.

## Build steps

Each ends in a commit and push.

1. `occlusion` module with tests 1 and 2.
2. `Ssao`, the two light flags and their packing, with checks. No visible change.
3. `Scratch` formats, the prepass, and an `ssao` variant in `effect_cost`, whose `only` function must turn SSAO off for the others. Record the prepass cost here.
4. Occlusion, blur and upsample passes.
5. The two mesh modules and the lit multiplication, with tests 3 to 9. All arena and lighting goldens must match byte for byte.
6. Run `effect_cost` again and record the full cost here.
7. One corner shot in a new scenario, with goldens from CI on both platforms, and the tolerance table measured for it.
8. Coal mine, after the ambient probes raise its indirect light: flag the unshadowed fill lights, add an on/off graphics setting, and show Felipe sheets with it off and on before recording mine goldens.

## Cost

Estimates, not measurements:

- Prepass: every triangle is transformed and rasterised twice. The mine draws under 25,000 per frame. Expect 0.1 to 0.2 ms on a GTX 1080. The CPU only repeats the draw calls.
- Occlusion, blur and upsample: about 51 million texel loads at 1080p. Expect 0.3 to 0.6 ms.

The budget is 1 ms in total at 1080p on a GTX 1080.

Run `cargo run --release -p tickora-mine --example effect_cost`; it reports the frame time added over `none`. GPU timestamps are an optional feature, so they are not used. This machine has an RTX 3060; a GTX 1080 figure needs that card. If the budget fails, drop to 8 samples as a quality setting first, then one blur round.

## Decisions

| Taken | Alternative | Why |
| --- | --- | --- |
| No temporal pass | fixed frame sequence before each shot | a frame depends only on its scene |
| Prepass with normals | normals from depth differences | saves a target, but is wrong at every edge, where SSAO matters |
| Separate lit depth | load the prepass depth | no risk to coplanar surfaces |
| 2 cm from the surface plane | 2 cm of view depth | keeps the blur working on floors |
| Multiplied upsample weights | HPL3's sum | less leaking |
| Flags default to false | default to true | direct light should not lose brightness by surprise |

## Limits

- The dither pattern is fixed to the screen, so leftover grain can shimmer as the camera moves. HPL3's temporal pass hides this. Stills cannot show it.
- The mine's ambient is 0.003, so with no light flagged the effect is close to invisible. `docs/research/bunker-comparison.md` saw no clear payoff there; Felipe judges it in step 8.

## Sources

- SSAO and Temporal Blur: https://frictionalgames.com/2014-01-tech-feature-ssao-and-temporal-blur/
- HDR Lightning, comments (light buffer alpha): https://frictionalgames.blogspot.com/2012/09/tech-feature-hdr-lightning.html
- Pre-pass lighting: https://frictionalgames.com/?p=843
- HPL3 wiki, Point Lights: https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Point_Lights
- HPL3 wiki, Spot Lights: https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Spot_Lights
