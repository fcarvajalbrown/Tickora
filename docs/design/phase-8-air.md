# Phase 8 design: air, light and film effects

Status: built overnight without review. Felipe has not approved these choices.

The coal mine read as a clean, evenly lit set next to Amnesia: The Bunker (`docs/research/bunker-comparison.md`, plan items 1 and 8). This adds distance fog, haze in light beams, bloom, grain, a vignette and a saturation control to the renderer, then retunes the mine's torch and lamps.

## Hardware

The GTX 1080 is the minimum. Everything here is plain fragment passes on the existing device request: wgpu `downlevel_defaults` limits and no optional features. Haze runs at half resolution with 8 fixed steps, and bloom at a quarter, an eighth and a sixteenth.

## Opt-in

`Scene3::fog`, `Scene3::post` and `SpotLight::haze` default to off. A scene that leaves them alone runs the same shaders and passes as before. They apply to the lit view only; unlit and wireframe stay debug views.

## Sources and choices

HPL3 first, HPL2's open source where HPL3 is silent, Unreal where both are.

| Piece | HPL3 | Taken from | Tickora |
| --- | --- | --- | --- |
| Fog parameters | level settings: active, culling, start, end, falloff exponent, colour | HPL3 wiki; formula from HPL2 `RendererDeferred.cpp`, `RenderFullScreenFog` | start, end, density cap (HPL2 keeps it in the colour's alpha), falloff exponent, colour |
| Fog distance | formula not found | own choice; HPL2 uses view depth | distance from the eye, so turning on the spot does not change the fog on a surface |
| Height fog | HPL3 is reported to have it (`docs/research/bunker-look.md`), formula not found | Unreal's exponential height fog as the idea | density falls off exponentially above `height_base` |
| Fog space | before tone mapping | HPL3 pipeline | linear HDR |
| Beam haze | method not found | own choice | each spot's cone and radius clip the view ray, 8 midpoint steps, one shadow tap per step on shadowed spots |
| Bloom | bright pass over the white point, blurred, added before tone mapping | HPL3 for the order, HPL2 `PostEffect_Bloom.cpp` for low resolution separable blur | threshold, width, tint, strength; three levels |
| Grain | has it, formula not found | own choice | integer hash of pixel and tick, multiplied in linear space; from 1620 pixels of height a grain is 2 pixels wide |
| Vignette, saturation | colour grading is listed, formulas not found | own choice | smoothstep from 0.35 of the half diagonal; mix with luma |

## The mine

The torch went from a wide orange cone to a near neutral 56 degree beam with a gobo generated in `tickora-mine/src/gobo.rs`: hot centre, faint rings, soft ragged rim. It reaches 13 m. The fill around the player is much weaker. Timber and gravel textures lose saturation as they load.

## Stable shadows

The shadowed lamp was already picked by distance, but tunnel walls were only drawn inside a wedge around the view, so its shadows changed when the player turned. Walls within reach of the shadowed lamp are now drawn whatever the heading, and a test checks it at every walkable tile.

## Window latency

`WindowSurface::acquire` takes the swapchain frame before `coal-mine` advances the simulation and builds the scene, and the surface asks for a maximum latency of one frame. The next frame is acquired right after a present, so the wait happens at the end of a callback and input that arrives during it is handled before the next advance. A resize drops the held frame before reconfiguring. Occluded, timed out, outdated and lost surfaces leave nothing held and are retried on the next frame. None of this can be checked without a window, so it still needs to be played.

## Tools

- `tools/shot_luminance/shot_luminance.py`: luminance statistics and labelled contact sheets.
- `tools/shot_luminance/mine_sheet.sh`: `mine_shot` views beside reference frames.
- `cargo run --release -p tickora-mine --example effect_cost`: median frame time with each effect alone.
