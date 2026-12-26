# Screenshots

Tickora renders the simulation offscreen with wgpu and returns PNG frames. No window opens, and taking a screenshot never steps the simulation.

## Camera

The camera follows Unreal's viewport model. `viewport` is `top` or `perspective`; `front` and `side` are reserved. Without `viewport` or `camera` the host's default is used: `perspective` for a first-person 3D host (`mine`, `lighting`), `top` for the arena. The `top` view is a debug view, and the mine and the lighting room draw nothing in it.

`perspective` is the first-person 3D view, in Unreal's axes and units: centimetres, X forward, Y right, Z up.

- `location`: `[x, y, z]` in centimetres.
- `rotation`: `[pitch, yaw, roll]` in degrees, as Unreal's `FRotator`: yaw turns from +X towards +Y, positive pitch looks up.
- `fov`: the horizontal field of view in degrees, 5 to 170.

Any of the three left out comes from the host's default camera. The arena's stands at `[-2500, 0, 170]` looking along +X with fov 90: 170 cm is Felipe's eye height, taken from Epic's Lyra sample, and -2500 puts the whole 25 m spawn square inside the 90 degree view.

`top` is the orthographic debug view, looking down with +x to the right and +y up.

- `location`: `[x, y]` in world units, the centre of the image. Default `[0, 0]`.
- `ortho_width`: world units across the image width. Default 256. The height follows the image's aspect ratio.

`rotation`, `fov`, `gamma` and `shadow_quality` are rejected for `top`, and `ortho_width` and `show_grid` for `perspective`.

Every result carries a camera string, for example `perspective -2500 0 170 0 0 0 90` (BugItGo order, X Y Z Pitch Yaw Roll, then fov) or `top 0 0 256`. Passing it back as `camera` gives the same view again, the way Unreal's BugItGo restores a view saved by BugIt. `camera` cannot be combined with `viewport`, `location`, `rotation`, `fov` or `ortho_width`.

## The arena in 3D

One arena unit is 25 cm. The arena x axis becomes Unreal Y and arena y becomes Unreal X, so the top view shows what a perspective camera looking straight down with yaw 0 sees. Each entity is a 1 m cube from `assets/gen/render_fixtures/meshes/cube.glb`, coloured by hp. The floor is `floor.glb` scaled to the 25 m spawn square, its top at Z 0, with the `checker.png` texture from `psx_bake`. Two point lights hang 3 m up at X -625 and Y plus or minus 625, intensity 1.5, attenuation radius 20 m and falloff power 1, over an ambient of 0.15. The intensity was 30 under Unreal's Karis falloff; Felipe set 1.5 for HPL3's linear falloff after comparing frames at 1.5, 3 and 6. Exposure is 1.0 and the white point 11.2.

## The lighting scene

Scenarios with `"host": "lighting"` run on a fixed room built for lighting work (`docs/design/phase-8-spot-lights.md`), reached through scenarios, or live with `--host lighting`; the live MCP simulation is the arena by default. The room is 12 by 8 m and 3.5 m high, centred on the origin, with a doorway in the wall at X -600 and three 60 cm crates, all built by `interior_kit` from `specs/lighting/` into `assets/gen/lighting/`. The default camera stands in the doorway at eye height (170 cm) looking along +X. Ambient is 0.05, exposure 1.0 and the white point 11.2. The lights, each testing one thing:

- Two ceiling spots at Z 340 pointing down, fov 60, over X -350 and Y plus or minus 220: spot falloff power 1 at Y 220 and 4 at Y -220.
- A spot at X 250, Z 175 looking along +X at the far wall, fov 40 and aspect 2, with the static `bars` gobo (a window of 3 by 2 panes).
- Two ceiling spots over X 300 with the four-frame `flicker` gobo, 6 ticks a frame: Loop at Y 220, Oscillate at Y -220.
- Two point lights at Z 100 and Y plus or minus 250 with a 3 m radius: falloff power 2 at Y 250 and 1 at Y -250.

Every light has intensity 4, chosen by Felipe from frames at 2, 4 and 8. The gobos come from `tools/checker_maps` and `specs/lighting/gobos.json`, 64 by 64 pixels; the `cage` gobo is generated but no light uses it yet (Felipe: kept for later).

A second room for shadows and specular (`docs/design/phase-8-shadows-specular.md`), the same room 20 m along -X (centred on X -2000, behind the first room's doorway camera, so no first-room shot sees it, not even in wireframe), holds three plain crates and two gloss crates, `crate_gloss_dull` and `crate_gloss_sharp`, whose materials `gloss_dull` and `gloss_sharp` are the only ones with specular. Its lights reach 6 m and none touches the first room:

- Two shadow-casting spots at X -2380 and Z 200, pitched 48 degrees down toward a crate 180 cm ahead, fov 60, so each crate throws a long shadow along +X: High resolution at Y -150 and Low at Y 150.
- A shadow-casting spot at X -1800, Y -250, Z 50 looking along +X, fov 40 and aspect 2, with the `bars` gobo, throwing a crate's shadow onto the far wall.
- Over the gloss crates, a point light at X -1725, Y 380, Z 150 by the wall and a spot at X -1500, Y 250, Z 220 aimed back along -X, 35 degrees down; the specular shots stand at each light's mirror angle.

## Drawing

- `view_mode`, after Unreal's view modes:
  - `lit` (default for `perspective`) lights each surface with ambient plus the point and spot lights, Lambert diffuse with HPL3's distance falloff `pow(max(1 - d / radius, 0), falloff_pow)`, plus HPL2's Blinn-Phong specular on materials of the old kind that have one (`specular * pow(saturate(dot(n, h)), 2^(10 * specular_power) + 1)`, not tinted by the surface colour) and shadows from spot lights with `cast_shadows` (`docs/design/phase-8-shadows-specular.md`). Materials with metal and roughness take the formula of `docs/design/surfaces.md` instead. Point lights cast no shadows, as in HPL3. A spot is HPL3's frustum: a full vertical fov, an aspect and a near plane. Without a gobo it fades from its axis by `pow(1 - sqrt(t), spot_falloff_pow)`, with `t` the ratio of `1 - cos` of the angle off the axis to `1 - cos(fov / 2)`. With a gobo the point is projected through the frustum and the gobo texel there, nearest and decoded like a colour texture, replaces that fade; outside the frustum's rectangle or behind the light it adds nothing. Gobo frames change by tick in None, Loop or Oscillate mode.
  - `unlit` (default for `top`) shows base colour times texture.
- Perspective frames follow HPL3's linear pipeline (`docs/design/phase-8-linear-hdr.md`). Texture colour is decoded with `pow(c, 2.2)`, lighting goes into a 16-bit float buffer, and one pass at the end writes the 8-bit frame. In `lit` that pass multiplies by the scene's exposure and applies Hable's curve divided by its value at the scene's white point; `unlit` and `wireframe` skip both, so they show authored colour. Last comes the encode, `pow(c, 1 / gamma)`.
- `gamma` (perspective only, default 2.2) is the display gamma of that encode, a player's monitor setting rather than level data. Goldens are recorded at 2.2. The top view is never decoded or encoded.
- `shadow_quality` (perspective only, `"low"`, `"medium"` default or `"high"`) sets how soft shadow edges are, with percentage-closer filtering: a bilinear 2x2 at `low`, a tent 3 texels wide at `medium` and a tent 5 texels wide at `high`. Each casting spot has its own map of 256, 512 or 1024 texels a side; at most 4 spots cast per frame.
  - `wireframe` draws edges: triangle edges in `perspective`, a one-pixel outline in `top`.
  - `lit` on `top` is an error.
- In the top view an entity is a 4-unit square, red at hp 0 and green at hp 100.
- `show_grid` (top only, default true) draws a line every 32 world units and brighter axes through 0. The grid is left out when its lines would be under 2 pixels apart.
- `width` and `height` run from 16 to 2048 pixels. Default 256.

In the top view shapes snap to whole pixels and there is no anti-aliasing, so the same state and camera give the same pixels on every adapter tested so far: an NVIDIA GeForce RTX 2050 and WARP on Windows, and Mesa lavapipe on Linux all produce byte-identical top frames. Perspective frames have sloped edges, texture lookups and per-pixel lighting, so adapters differ there by one unit of shading and a few edge pixels. The arena's 3D goldens are recorded on the CI software adapters and checked with the `low` preset; the top shots stay as the debug view.

## MCP tool

`tickora_screenshot` renders the live simulation of the active host (`--host`). It takes the camera and drawing arguments above, all optional, plus `overlay` and `path`. `path`, a file name ending in `.png`, also writes the PNG, relative to the server's working directory.

The result holds an image block (base64 PNG, `image/png`) followed by metadata:

| Key | Meaning |
| --- | --- |
| `tick`, `state_hash` | The simulation state the frame shows. |
| `width`, `height` | Frame size in pixels. |
| `pixel_hash` | FNV-1a over the size and the raw RGBA pixels, as a decimal string. It ignores PNG encoding. |
| `camera` | The camera string for this view. |
| `view_mode`, `show_grid` | The drawing settings used. |
| `overlay` | Perspective only: whether the game's text was asked for. |
| `exposure`, `white_point`, `gamma` | Perspective only: the scene's exposure and white point and the display gamma used. |
| `point_lights`, `spot_lights`, `gobo_frames`, `fog_areas` | Perspective only: how many point lights, spot lights, gobo frames and active fog areas the scene holds. |
| `shadow_quality`, `shadow_spots` | Perspective only: the shadow quality used and how many spot lights cast shadows. |
| `off_screen` | Entities outside the view: for `perspective`, mesh instances whose bounds lie fully outside the view frustum. |
| `adapter` | `name`, `backend` and `device_type` of the GPU or software adapter. |
| `bucket` | `<platform>_<backend>`, for example `windows_dx12`, the golden bucket this frame belongs to. |
| `path` | Where the PNG was written, when `path` was given. |

### The text of the game

`overlay` (perspective only, default true) draws the text the game shows at this tick over the picture: prompts, hints, the work bar, the opening lines and the endings. `overlay` false gives the picture alone. The text comes from the same code as in the window, and tests compare the two tick by tick in the starter and the mine. It is sized for the picture and hard to read at the default 256 by 256, so ask for 1280 by 720.

What it does not show:

- The pause menu, the settings and the title: they belong to the window, and no tool opens them.
- "Saved." after a save place or a checkpoint: only the window writes those saves.
- Subtitles: the engine has none yet.
- Anything in a game that does not write `Playable::overlay` or `Host::overlay`. Then the picture has no text.

The pictures of scenarios never have the text, so the goldens are of the scene alone.

## Golden screenshots

Scenario files check frames against golden images with the `screenshot` assertion; the format is in `docs/scenarios.md`. Goldens are recorded with `tickora-mcp scenario --record <file>` and alternatives with `--record-alternative`. The comparison follows Unreal's screenshot comparer: per-channel tolerance, a maximum share of differing pixels per 16 by 16 block and over the whole frame, and an optional search of the 8 neighbours for anti-aliasing shifts. The presets are `zero`, an exact match, and Unreal's `low`, `medium` and `high` (16, 24 and 32 per channel, block 0.10, frame 0.02, neighbour search on; Unreal's brightness window is left out); any other tolerance is a custom object. Top frames are identical on every adapter tested. Perspective frames differ by one unit of shading and a few edge pixels, and `low` covers every adapter pair measured, with room to spare: `docs/research/tolerance-presets.md`. Alone, those limits do not see the dark: with everything darker than 16 painted black, 63.2% of the picture of the mine's creature, all three presets pass. So every check compares a second time with both pictures raised to the power 1 / 2.2, with the same limits, and both must pass. Unreal does not do this. A custom tolerance can turn it off with `sees_dark` false. "The dark" in the same page has the measurements.

## Adapters

The renderer uses DX12 on Windows and Vulkan on Linux. `TICKORA_ADAPTER` picks the adapter: `auto` (default; a hardware GPU first, then the software one), `hardware` or `software`. CI uses `software`: WARP on windows-latest, and Mesa 26.1.3 lavapipe on ubuntu-latest.

The renderer starts on the first screenshot. On a machine with no adapter the screenshot tool returns an error and the other tools keep working.
