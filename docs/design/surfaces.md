# Real surfaces and air

The build plan for 0.8.0 (steps 1 to 8 and 11 to 15) and 0.16.0 (the rest): PBR, cut-out, glow, glass, decals, particles and basic mirrors. What is written so far is under "What is built"; none of it has been compiled. It answers those rows of `ROADMAP.md`, steps 17.1 to 17.8 of `docs/research/roadmap-draft.md` and the missing glass, cut-out and metal in charge 13 of `docs/research/engine-verdict.md`.

Fixed by Felipe and not reopened here: materials with metal and roughness, made with textures and sliders ([ADR 0011](../adr/0011-metal-and-roughness-materials.md)); no material graph and no polished mirrors before 2.0.0; HPL3 first; at least 30 frames a second at 1920x1080 on a GTX 1080. Everything he has not decided is under "Open questions for Felipe", and the plan assumes the recommended answer there.

## Short answer

- One kind of material with a few settings. How it is drawn is one choice: `solid`, `cut_out`, `glass` or `mirror`. Glow is a setting of the first three. No shader is ever written by a maker.
- The light formula becomes the common PBR one, so a texture set from the internet looks right without conversion.
- Decals are thin meshes, cut from the walls when the level loads, as in Amnesia. They cost what a mesh costs.
- Particles are worked out from a seed and a tick count, not moved step by step. The same seed gives the same picture, and a save needs only a few numbers.
- One mirror is drawn at a time, at half size, as Amnesia does for water.
- All new parts together get 11.5 ms of the 33.3 ms on a GTX 1080, and 6.5 ms in the mine, which has no mirror. No GTX 1080 has run any of this, so 0.16.0 is not done until one has.

## What is built, and where it left the plan

Built: the light formula, the material file, the pictures of metal, roughness, corners and glow from models, cut-out in the lit pass, and smoothed edges. Glass, decals, particles, dust and mirrors are not started. The numbers measured so far are under "Measured so far" at the end.

Changes to the plan below, each with its reason. Where the two disagree, this list is right.

| Plan | Built | Why |
| --- | --- | --- |
| One `shading` switch for the whole scene, `Old` or `New`, from step 3 to step 6 | Each material says which formula it takes (`Material::shading`). A material made with `Material::surface(metal, rough)`, read from a material file or from a model is new; one made from the old `specular` numbers is old | A scene can hold both, so one material can be moved at a time and every stored picture stays as it was until its material is changed. Step 6 still deletes the old one |
| `Scene3` gains `surfaces` and `glows` | The surface picture and the glow picture of material `m` are in `Scene3::textures` under `m#surface` and `m#glow` | About ten places in other crates build a `Scene3` field by field, and every game already hands its textures on by name. Nothing outside the renderer had to learn two new tables. Turned round by adding the two tables and reading them in `record3` |
| The material goes to the card as 48 bytes for each draw | 64 bytes inside the record of each placed mesh, which the detail work introduced (`renderer/packed.rs`, 144 bytes in all): old shine, the four new numbers, glow with the cut level, and `color` | `color` multiplies the colour in the vertex stage, so it costs nothing for each pixel |
| A missing member of a material file takes the model's value | A file stands for the whole material | See "Material file" |
| Roughness is held at 0.089, and the spread of normal maps is a later mend | Also, each pixel widens its highlight by how fast its normal turns across the screen (Filament's "geometric specular anti-aliasing", after Kaplanyan and Tokuyoshi), up to 0.18 | Without anti-aliasing in time, a bumpy wet rock under a lamp would sparkle from frame to frame. It is two derivatives a pixel |
| Metal reflects the probes in the mirrored direction | As planned where a scene has probes. Without probes it reflects the flat light of the room. The direction leans to the normal as the surface gets rougher | The mine has no probes, so its metal is lit by the lamp's highlight and little else. See "What still looks false" |
| Cut-outs have their holes in shadow maps and contact shadows | Holes in the lit pass only. A cut-out casts a whole shadow and takes no part in contact shadows | Shadow casters are still positions without UVs, as "What this needs from other work" says |
| The share of holes is kept at each shrunk level of a cut-out's picture | Built for a cut level of 0.5, for the colour picture of a `cut_out` material that has both holes and solid parts, and for any colour picture that is halved to fit 2048 (`texture.rs`, after Castaño) | A material with another `cut_at` keeps its share only roughly |
| Anti-aliasing has no version yet | Built as "smooth edges", off unless the scene asks | Felipe's "everything looks so lowpoly" is partly stair steps |

### One picture, one texture

A picture is on the card once, whichever materials name it and for whatever: colour, surface, glow or bumps. The tint stays in the material. A second texture is made only where the shrunk levels differ: colour, cut-out colour, bumps and plain numbers each have their own rule, so one file used solid and cut out is two.

- **Loader** (`crates/tickora-assets/src/set.rs`). A file is decoded once for each way of reading it, and pictures with the same pixels become one `Arc<Image>`. So a copy under another path, or the same picture inside two models, counts as one. Names in a scene stay as they were.
- **Card** (`renderer/shelf.rs`). Textures are kept by picture, reading and sampling, apart from the groups of four that a draw binds. Before, each new group of four loaded all its pictures again, bumps too, even where the loader had shared them. `cached_textures` now counts pictures instead of groups, and `cached_texture_bytes` gives their size with all levels.
- **A changed file.** The project loads the whole asset set again, so every material gets the new picture, and the old one leaves the card with its last user. Pictures pinned by a preload stay, as before.
- **A picture that cannot be used** is reported once; the report names each material file that asks for it.
- **Compared.** HPL2 keeps textures by full path and counts users ([`TextureManager.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/resources/TextureManager.cpp)); whether levels are made is told on loading and is not part of the key. Bevy keeps one handle for a path and a type, and the settings of the first load win ([`info.rs`](https://github.com/bevyengine/bevy/blob/main/crates/bevy_asset/src/server/info.rs)). We take the one table of HPL2 and add the way of reading to the key, because with either of them the first user would decide how the holes of the second shrink.
- **Not covered.** Pictures that a game loads in its own code, past the asset loader, are one texture only where the code hands on the same `Arc<Image>`.

### Smooth edges: what was compared

| Way | What it costs and gives | For us |
| --- | --- | --- |
| FXAA 3.11 (Timothy Lottes, NVIDIA): one pass over the finished picture | NVIDIA gives [0.88 ms on a GTX 460 and 0.39 ms on a GTX 560 at 1920x1080](https://docs.nvidia.com/gameworks/content/gameworkslibrary/graphicssamples/d3d_samples/fxaa311sample.htm). Softens fine texture a little; does nothing for a wire thinner than a pixel | **Taken.** It is what HPL3 has (`docs/research/bunker-look.md`, finding 9), it needs nothing from the rest of the frame, and the same frame always gives the same picture |
| SMAA 1x (Jimenez and others): three passes and two lookup pictures | Sharper than FXAA. [Its paper](https://www.iryoku.com/smaa/downloads/SMAA-Enhanced-Subpixel-Morphological-Antialiasing.pdf) gives 1.3 ms for its T2x mode at 1080p on a GTX 470; no number for 1x was found | Later, as a second level of the same setting |
| MSAA 4x | Real extra samples on edges of triangles, nothing for cut-outs or highlights. Every pass that reads depth (contact shadows, fog, haze) would need a resolved copy, and the light buffer is 16-bit float | No. Most of the renderer would change for edges only |
| TAA | The best against sparkle | No. It reads earlier frames, so a screenshot would depend on the frames before it (the same reason `bunker-look.md` gives against the temporal part of SSAO), and it needs motion vectors |

The pass is a port of FXAA 3.11 in its common cleaned form (the one in [Rendu](https://github.com/kosua20/Rendu/blob/master/resources/common/shaders/screens/fxaa.frag), which Fyrox and Bevy also carry): 12 steps along an edge, the "high" thresholds 0.0312 and 0.125, sub-pixel blur 0.75. It runs after the tone curve, where the picture is already in the eye's scale, and before the debug grid. Film grain is drawn after it, in the same pass, so it is not softened. `Post::smooth_edges` switches it; its time is the effect `smooth_edges`.

## What this needs from other work

| Needed | State | Why |
| --- | --- | --- |
| Renderer base: corners moved on the card, index buffers, nothing drawn that is out of view (`ROADMAP.md`, 0.8.0, "Far more triangles") | Written in `overnight/detail`, not compiled. Shadow casters still have no UVs | Shadow casters are clip positions made on the processor, without UVs (`crates/tickora-render/src/renderer/geometry.rs:241`, `:296`). A cut-out shadow needs UVs, and a mirror view needs its own culling |
| Picture tests that see in the dark | See `ROADMAP.md` | This work changes most pictures. A test that passes a black creature cannot guard it |
| Time for each effect on the card, with a limit that fails (`ROADMAP.md`, 0.8.0) | The timer is built (`renderer/timer.rs:8`); the ROADMAP lists the limit as not started | Every budget below is a limit in a test |
| Objects steps 8 to 12 (`docs/design/objects.md`) | In work | Step 7a waits for its step 12 and step 13 too, and what builds on them |

Only one step at a time changes `tickora-render`, as the ROADMAP says.

## What the maker sees

### Materials

1. In the content browser, **New material**, or a click on a material that came with a model.
2. A panel with a ball lit by one lamp, and the settings below. Moving a slider changes the ball and the level at once, and is one step of undo.
3. Pictures are dropped on their slots. A model's own pictures are filled in already.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `drawn` | `solid`, `cut_out`, `glass`, `mirror` | `solid` | How it is drawn |
| `color` | colour | white | Multiplies the colour picture |
| `color_picture` | picture | none | |
| `metal` | 0 to 1 | 0 | 1 is bare metal |
| `rough` | 0 to 1 | 0.8 | 0 is polished, 1 is chalk |
| `surface_picture` | picture | none | Metal in blue, roughness in green, shaded corners in red, as glTF has them |
| `corners` | 0 to 1 | 1 | How much the shaded corners count |
| `shine` | 0 to 1 | 0.5 | Highlight of what is not metal. 0.5 is the usual 4 percent |
| `bumps_picture`, `bumps` | picture, 0 to 4 | none, 1 | Normal map and its strength |
| `glow`, `glow_strength`, `glow_picture` | colour, 0 to 100, picture | black, 1, none | Light it gives off to the eye. It lights nothing else unless the level's light is baked |
| `cut_at` | 0 to 1 | 0.5 | `cut_out`: below this the picture is a hole |
| `clear` | 0 to 1 | 0.7 | `glass`: how much is seen through it |
| `bend` | 0 to 1 | 0 | `glass`: how much it shifts what is behind |
| `reflection` | picture of six sides | none | What it reflects. See question 2 |
| `two_sided` | yes or no | no | Seen from behind, it is lit from behind. Without it both sides are drawn, as now, and the back is lit like the front |

A setting that has no effect for the chosen `drawn` is greyed out with the reason.

### Decals, particles, mirrors, dust

- **Decal.** Placed like any object, a flat box. It shows its stain on the surfaces inside the box as soon as it is dropped, and follows while it is moved. Settings: `material`, `size`, `onto` (a list of objects, empty for all), `order`, `cell` for a sheet of stains.
- **Particles.** Placed like a lamp, with a file such as `steam.particles.json`. Working object: actions `start` and `stop`, reading `is_running`, setting `running` at the start. The panel shows it running, with a button for a new seed. `seed` is a setting too, a whole number, 0 at the start, saved in the level. The button writes another number into it, as one step of undo. Six ready ones come with the engine: dust, sparks, steam, drips, smoke, flies.
- **Dust in the air.** Four settings of the level: `dust`, `dust_size`, `dust_color`, `dust_drift`. It is everywhere around the eye and shows only where light falls, so it draws the torch beam.
- **Mirror.** Any flat mesh with a `mirror` material. No extra object.
- **Glow of a lamp.** The part of a lamp's model with a glowing material follows the lamp: lit, fading, flickering, out. HPL2 has this number on every object ([`MaterialType_BasicSolid.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/graphics/MaterialType_BasicSolid.cpp), `GetIlluminationAmount`).

Player's settings: Glass bending, Particles (all, half) and Mirrors (on, off). A game shows only those it has a use for. None of them changes the simulation.

## What exists already

Paths are inside `crates/tickora-render/src` unless given in full.

| Thing | Where | What it means here |
| --- | --- | --- |
| Material: a specular colour and a power | `scene3.rs:253` | Replaced |
| Read from `manifest.json` or `textures/materials.json` | `crates/tickora-assets/src/set.rs:852`, `:860` | Old projects are converted while reading |
| Light: Lambert plus Blinn-Phong, highlight without a cosine | `renderer.rs:233`, `:254` | The formula changes, the light loop stays |
| Alpha is always written as 1, no pipeline blends | `renderer.rs` `lit`, `:1750` | No holes, no glass |
| Material sent as 16 bytes for each draw | `scene3.rs:29`, `renderer.rs:1750` | Grows to 48 bytes, still for each draw |
| Colour and normal pictures; cache by two pointers | `renderer.rs:1331`, `renderer/window.rs:44` | Grows to four pictures and a cube |
| Mip levels for colour and for normals | `texture.rs:31`, `:43` | Two more kinds of content |
| Normal maps with tangents | `mesh.rs:22`, `:81` | Stays |
| Import says what it drops: holes, glass, glow, metal | `import.rs:542` | These notes disappear one by one |
| Light from probes for any direction | `renderer.rs:320`, `:340` | Also gives metal something to reflect |
| Fog and haze: one pass over the finished picture, from depth | `renderer/air.rs:274` | Glass and particles come after it and work out their own fog |
| Fog boxes sorted by the plane between them | `atmosphere.rs:112`, `:189` | The same rule sorts panes |
| Contact shadows draw all solids once more | `renderer.rs:1070` | Cut-outs need their holes there too |
| Depth is kept only when fog or the grid needs it | `renderer.rs:1022` | Also for glass and particles |
| Time of each effect on the card | `renderer/timer.rs:8` | Two new names |
| Baked light reads base colours | `bake.rs:167` | Must know metal, holes and glow |
| A lamp's `glow` model | `crates/tickora-project/src/engine_kinds.rs`, `light` | Stays and works better |
| A mirrored gallery made by hand: second copies upside down under the floor | `crates/tickora-mine/src/look/dream.rs:373` | Stays. It is not a mirror and needs none |
| No particle or decal of any kind | searched in `crates` | New |

Limits of the device we ask for, wgpu's `downlevel_defaults`, read in `wgpu-types` 30: pictures up to 2048 a side, 16 pictures for each shader stage, 4 bind groups, 16 KB for each uniform, 15 values between vertex and pixel. The plan stays inside them and asks for no optional feature. `clip_distances` would be one, so the mirror does without it.

## What was compared, and why the choice

### Materials and light

| Way | What it does | For us |
| --- | --- | --- |
| HPL2, HPL3 | Fixed types with settings: solid, translucent, decal, water ([HPL3 wiki](https://wiki.frictionalgames.com/page/Hpl3:Engine:materials)). Colour, specular and power | **The types and the settings.** The formula was given up in ADR 0011 |
| Filament (C++) | GGX, height-correlated Smith, Schlick, Lambert; roughness not below 0.089 where half floats are used ([its document](https://google.github.io/filament/Filament.md.html)) | **The formula.** It is short and explained line by line |
| glTF 2.0 | The same model, with fixed channels; gives an example formula and `alphaCutoff` ([specification](https://github.com/KhronosGroup/glTF/blob/main/specification/2.0/Specification.adoc)) | **The meaning of pictures and settings** |
| Bevy (Rust) | A full PBR material with holes, blending and adding ([`pbr_material.rs`](https://github.com/bevyengine/bevy/blob/main/crates/bevy_pbr/src/pbr_material.rs)) | Read, not used: its shaders hang on its own bindings and render graph |
| Unreal | Node graph | 2.0.0 |

Our own code, about 60 lines of shader and the same in f64 for tests. No library fits: each brings its own renderer.

- Lights keep their strength. Our lights have no division by pi, so the highlight is multiplied by pi instead. A matte wall looks as now.
- **How a surface shares the light.** The matte part is multiplied by `(1 - metal) * (1 - E)`. `E` is the share the highlight sends to the eye, from the short curve named below, worked out once for each pixel. Plain Lambert plus a highlight gives back more than it gets. glTF's own mix does too, and [its specification says so](https://github.com/KhronosGroup/glTF/blob/main/specification/2.0/Specification.adoc) ("Coupling Diffuse and Specular Reflection"). In a small calculation for this plan, base colour 1, glTF's mix gave back up to 1.74 at a flat angle and ours up to 1.11, because the curve is only close. `(1 - F(light)) * (1 - F(eye))` stayed under 1, but at `rough` 0.8, seen at 11 degrees from the surface, it left 0.65, and walls along a gallery are often seen like that.
- As built, this factor is always there in the new formula. Only a material of the old kind takes the matte path of today.
- `shine` maps to reflectance as Filament does, `0.16 * shine * shine`; 0.5 gives 0.04, the value glTF fixes.
- Metal has no colour of its own without something to reflect. HPL3 has a "specular irradiance" option (`docs/research/bunker-look.md`, finding 6). We read our probes in the mirrored direction and weigh them with the short curve that [three.js used](https://github.com/mrdoob/three.js/blob/r150/src/renderers/shaders/ShaderChunk/lights_physical_pars_fragment.glsl.js) (`DFGApprox`), from [Karis for phones](https://www.unrealengine.com/en-US/blog/physically-based-shading-on-mobile). No lookup picture.

### Cut-out

HPL3 decides visible or not for each pixel ([wiki](https://wiki.frictionalgames.com/page/Hpl3:Engine:materials)). We do the same, with `discard`, in the lit pass. Holes in the contact shadow pass and in shadow maps are planned, not built. Far away, thin wires vanish when their picture is shrunk; [Castaño](https://www.ludicon.com/castano/blog/articles/computing-alpha-mipmaps/) scales the alpha of each level so that the same share stays, and we port that. Not taken: dithering, which crawls without temporal anti-aliasing.

### Glow

HPL2 adds the glow picture in a pass of its own, after the lights and before the fog ([`RendererDeferred.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/graphics/RendererDeferred.cpp), `RenderIllumination`). In a forward renderer the same sum is one line in the lit pass, so no pass is added.

### Glass

| Way | For us |
| --- | --- |
| HPL2: after the fog, farthest first, each object with its own fog, no depth written. Bending copies the picture behind the object, once for each object | **Taken,** but the picture is copied once a frame |
| Order-independent transparency: no sorting, all layers of a pixel are kept or weighed together | No. More memory and cost for a few panes in a dark room |
| Unreal: a volume of light around the eye for smoke and glass ([its page](https://dev.epicgames.com/documentation/en-us/unreal-engine/lit-translucency-in-unreal-engine)) | No. A second lighting system |

HPL2 leaves glass unlit, with a setting that dims it by the lamps near its centre (`MaterialType_BasicTranslucent.cpp`). Ours gets the same light loop as solids, because the highlight of the torch is what makes a pane visible in the dark.

### Decals

| Way | For us |
| --- | --- |
| HPL2 [`DecalCreator.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/graphics/DecalCreator.cpp): cuts every triangle inside a box against its six planes, skips those facing away, lifts the piece by a small offset | **Ported to Rust.** The editor's offset is 0.5 to 1 cm and its limit 300 triangles ([`EdObjDecal.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/NewEditors/Common/EdObjDecal.cpp)) |
| three.js [`DecalGeometry`](https://github.com/mrdoob/three.js/blob/dev/examples/jsm/geometries/DecalGeometry.js) | The same idea. HPL first |
| Projected each frame, as Unreal's box | Also covers moving things, but needs depth and normals before lighting; we have them only with contact shadows on |

HPL2 paints decals into its buffers before the lights. We have no such buffers. We draw them inside the lit pass, after the solids and with the same lights. For the matte part the result is the same, because light multiplies colour; the wall's own highlight shows through a decal only as far as the decal is clear.

### Particles

| Way | For us |
| --- | --- |
| HPL2 [`ParticleEmitter_UserData.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/scene/ParticleEmitter_UserData.cpp): a list of numbers, moved step by step, with a shared random source | **The list of settings.** Not the stepping: its picture depends on every frame before it |
| HPL3 [environment particles](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Environment_Particles): a box of dust wrapped around the camera, 3,000 in SOMA's Delta level | **Taken for `dust`** |
| Fyrox (Rust, processor): own seed, stepped by frame time ([source](https://github.com/FyroxEngine/Fyrox/blob/master/fyrox-impl/src/scene/particle_system/mod.rs)) | Read for its emitters. Tied to its scene, and stepped |
| [Effekseer](https://github.com/effekseer/Effekseer): an editor of its own, draws with DirectX, Vulkan, OpenGL and Metal | No. Its page names neither Rust nor wgpu, and the workspace forbids `unsafe` |
| [`bevy_hanabi`](https://docs.rs/bevy_hanabi) | No. Bevy only, on compute shaders |

**Why no stepping.** A particle's place is `start + velocity * t + acceleration * t * t / 2`, with a closed form for drag. Its start, velocity and life come from the engine's own `Rng` (`crates/tickora-core/src/rng.rs`), seeded as told under "Order in a tick, and state". Any tick can be drawn alone, so a screenshot, a loaded save and a replay show the same smoke. The price: they cannot bounce (question 4).

Light: each particle is lit once, at its centre, in the vertex shader, with cone, gobo and one shadow tap. Unreal describes per-vertex light on translucency as much cheaper for pixels ([its list](https://docs.unrealengine.com/4.26/en-US/PythonAPI/class/TranslucencyLightingMode.html)). HPL3 lists soft particle settings; ours fade out within a few centimetres of a wall, from depth.

### Mirrors and reflections

| Way | For us |
| --- | --- |
| HPL2: the world drawn again from the mirrored eye, at half size, cut to the mirror's edges; only for flat one-sided surfaces; no mirror inside a mirror; may fade with distance (`RendererDeferred.cpp`, `RenderSubMeshEntityReflection`; `Renderer.cpp`, `mlReflectionSizeDiv = 2`). Used by its water | **Ported,** for the `mirror` material |
| HPL3's wiki on it: "extremely demanding, so make sure there is not more than one visible at any time" ([page](https://wiki.frictionalgames.com/page/Hpl3:Engine:materials)) | One at a time |
| HPL2 and HPL3: a cube picture named in the material, for solids and glass | **Taken** for what is not flat (question 2) |
| Bevy's [mirror example](https://github.com/bevyengine/bevy/blob/main/examples/3d/mirror.rs), three.js [`Reflector`](https://github.com/mrdoob/three.js/blob/dev/examples/jsm/objects/Reflector.js) | Both move the near plane onto the mirror. So do we |
| Unreal: planar reflections cost 1.67 to 23 ms in Epic's own two examples ([page](https://dev.epicgames.com/documentation/en-us/unreal-engine/planar-reflections-in-unreal-engine)) | Confirms the limit of one |
| Reflections found on the screen, ray tracing | 2.0.0, and never needed |

## Data and files

### Material file

Decided in [ADR 0016](../adr/0016-one-text-file-per-material.md): one small text file for each material. This part is built, and it is the part that people and agents who make models follow.

**Where.** `materials/<name>.material.json` in the assets folder, beside `meshes`, `textures` and `normals`. `<name>` is the name the mesh uses for its material, so a mesh part called `rusty_iron` reads `materials/rusty_iron.material.json`. A model that brings its own colour picture has its materials named after its file: the material `brass` of `meshes/lantern.glb` is `meshes/lantern.glb/brass`, and its file is `materials/meshes/lantern.glb/brass.material.json`.

```json
{
  "format": "tickora-material",
  "version": 0,
  "drawn": "cut_out",
  "color": [1.0, 0.9, 0.8],
  "color_picture": "textures/grate.png",
  "metal": 1.0,
  "rough": 0.55,
  "shine": 0.5,
  "surface_picture": "textures/grate_surface.png",
  "corners": 1.0,
  "bumps_picture": "normals/grate.png",
  "bumps": 1.0,
  "glow": [1.0, 0.6, 0.2],
  "glow_strength": 4.0,
  "glow_picture": "textures/grate_glow.png",
  "cut_at": 0.5
}
```

| Member | Takes | When left out | Meaning |
| --- | --- | --- | --- |
| `format`, `version` | `"tickora-material"`, `0` | The file is refused | Both are needed |
| `drawn` | `"solid"`, `"cut_out"`, `"layers"` | `"solid"` | `"glass"` and `"mirror"` are read, drawn solid, and reported. `"layers"` is under "Layers and corner colours" |
| `layers` | names of three materials | the file is refused | `layers`: what red, green and blue corners show |
| `smoothness` | 0 to 1 | 0.25 | `layers`: how wide the layers fade into each other. 0 is a hard edge |
| `repeats` | three numbers above 0, to 64 | 1, 1, 1 | `layers`: how often the pictures of each layer repeat on the mesh's UVs |
| `paint` | 0 to 1 | 1 | How much the colours painted on the mesh's corners count. 0 switches them off for a model that carries stray ones |
| `color` | three numbers from 0 | white | Multiplies the colour picture |
| `color_picture` | path in the assets folder | the picture in `textures/` with the material's name, or the model's own | Colour, with alpha for `cut_out` |
| `metal` | 0 to 1 | 0 | 1 is bare metal |
| `rough` | 0 to 1 | 0.8 | 0 is polished, 1 is chalk. Never drawn below 0.089 |
| `shine` | 0 to 1 | 0.5 | Highlight of what is not metal; 0.5 is the usual 4 percent |
| `surface_picture` | path | none | Shaded corners in red, roughness in green, metal in blue, as glTF lays them out. Green and blue multiply `rough` and `metal` |
| `corners` | 0 to 1 | 1 | How much the red channel darkens the light of the room. Lamps are not darkened |
| `bumps_picture`, `bumps` | path, 0 to 4 | none, 1 | Normal map. `bumps` is drawn for a layer; for a material on its own it is read and kept, and the strength drawn is still 1 |
| `glow`, `glow_strength` | colour, 0 to 100 | black, 1; white when there is a `glow_picture` | Light given off to the eye |
| `glow_picture` | path | none | Multiplies `glow` |
| `cut_at` | 0 to 1 | 0.5 | `cut_out`: where the colour picture's alpha is below this, there is a hole |
| `specular`, `specular_power` | the old shine | none | Turned into `rough` and `shine` while reading, unless one of `metal`, `rough`, `shine` is there |

Rules:

- Only what differs from the table needs writing. A member the engine does not know is kept when the file is written again.
- A file that names any of `metal`, `rough` or `shine` is drawn with the new light formula. A file with none of them, and no old shine, stays matte and is drawn as before.
- A file stands for the whole material. Where a file exists, the numbers inside the model are not looked at. Changed from the first plan, which filled each missing member from the model: a file that says everything can be read without opening the model and copied to another game, which is what ADR 0016 wants from it.
- Order of who decides: the material file, then the old table (`manifest.json` or `textures/materials.json`), then the model's own values, then matte.
- The writer puts members in the order of the table, two spaces in, one member a line, so the same content gives the same bytes. `tickora_render::MaterialFile` reads and writes it (`parse`, `text`, `of`).
- Without a file, pictures can also be named alone: `textures/<name>#surface.png` and `textures/<name>#glow.png` are found by their names.

**What a model gives without a file (GLB or glTF).** Metal and roughness numbers, the metal and roughness picture, the picture of shaded corners with its strength, the glow colour and picture, and `MASK` with its cut-off are read. The corners picture and the metal picture are joined into one surface picture. A model whose material says nothing about metal or roughness stays matte; glow and holes alone do not change that. Models made by our own `tools/meshkit` stay matte too: it writes metal 0 and roughness 0.9 into every material as a filler, and reading those would change every stored picture. A glow picture that cannot be used gives no glow, not a glow over the whole surface. Still not drawn and reported: `BLEND` (glass), and the picture of the older specular and glossiness extension.

**For model makers.** Export glTF 2.0 metal and roughness (not specular and glossiness). Pack corners, roughness and metal into one picture, or two of the same size. Keep all pictures of one material on the same UV set as its colour picture; a picture on another set is dropped with a note. Write a material file only to change what the model says.

- **Old shine.** `specular` and `specular_power` are still read and turned into `rough` and `shine`. From equal peaks of the two curves: `n = 2^(10 * power) + 1`, `rough = (2 / (n + 2))^(1/4)`, `shine = sqrt(specular * 4 * rough^4 / 0.16)`, held to 1. A coloured shine takes its strongest channel and gives a note. Power 0.5 becomes 0.49 and 0.7 becomes 0.35.
- **Old shine that is too strong.** Where `specular` is above `0.02 * (n + 2)`, `shine` stops at 1 and the highlight loses strength: above 0.22 at power 0.3, 0.38 at 0.4, 0.70 at 0.5. The reader gives a note with both peaks.
- The old tables themselves (`manifest.json`, `textures/materials.json`, and materials made in code with `specular`) keep the old formula until step 6, so no stored picture changes by itself.

### Layers and corner colours

**Corner colours.** `COLOR_0` of a GLB or glTF, in every form the format has, comes in as four bytes a corner, linear. Red, green and blue multiply the colour picture. The fourth part is how much shine is left (soot 0.1, clean rock 1); in a `cut_out` it counts for the holes, as glTF says. A mesh without them is white and draws the same bytes as before. The 50 stored pictures of the arena, the lighting and the mine are identical before and after on an RTX 3060.

- **Memory:** a corner is 52 bytes with a normal map and 36 without one, where it was 48 and 32. Every mesh pays the 4 bytes, painted or not: 4 MB for a million corners.
- **Dark paint has steps.** One byte in linear light is coarse below 0.05: from 0.03 to 0.034 is 13 percent. Over a picture it does not show; on a bare colour it may.
- Kept by the simpler levels of `Detailed`, which also counts them as shape, by skinned meshes, by meshes whose normals the importer makes, and by baked light. The editor's Light Only, Triangles and Culling views leave them out.

**Layers.** `materials/wall.material.json`:

```json
{
  "format": "tickora-material",
  "version": 0,
  "drawn": "layers",
  "layers": ["solid_rock", "broken_rock", "coal_dust"],
  "smoothness": 0.25
}
```

Each layer is a material file of its own: colour, roughness, metal, shine, corners, bumps and their pictures. Glow, holes and further layers inside a layer do not count. Here the fourth part of the corner colour darkens the whole wall, because each layer brings its own shine.

- **How they mix,** after the shader The Bunker ships as text (`deferred_projected_blendweight_frag.hpsl`): each colour plus 2/255, less the strongest times (1 - smoothness), held at 0, divided by the sum. So at 0.25 a layer shows only where its colour is above three quarters of the strongest. Bumps are added by weight and made one long again. Colours are mixed in linear light. A layer of weight 0 is not read.
- **What is not taken from it:** mapping by place in the world, so that one wall piece never repeats its picture, layers that depend on which way a face looks, and relief. The first is the most useful next step.
- **Pictures at once:** 9, with 3 of the frame, 12 of the 16 that `downlevel_defaults` allows. Relief would take one more, light in the walls the rest.
- **Mistakes, in words:** `its layer 2 is the material "gone", which does not exist; "rock" is shown in its place`. The same for a layer that is made of layers. A mesh without corner colours gives a note and shows the three evenly mixed.
- **In the renderer:** `renderer/layers.rs`. In a scene the layers of `wall` are the materials `wall#layer1` to `wall#layer3`, with `#surface` and `#bumps` behind the name for pictures. A mesh made in code needs a `normal_map` for its tangents; without one it shows the first layer.
- **Compared:** [bevy](https://docs.rs/bevy/latest/src/vertex_colors/vertex_colors.rs.html) and [rend3](https://github.com/BVE-Reborn/rend3/blob/trunk/rend3-routine/shaders/src/opaque.wgsl) multiply the vertex colour with the base colour, as here; rend3's shader has no layers, and for bevy none was looked for beyond that. HPL2's public source has no material of layers that was found; the rule is HPL3's.

### In the renderer

```rust
pub enum Drawn { Solid, CutOut, Glass, Mirror }

pub struct Material {
    pub drawn: Drawn,
    pub metal: f32,
    pub rough: f32,
    pub reflectance: f32,
    pub corners: f32,
    pub glow: [f32; 3],
    pub cut_at: f32,
    pub clear: f32,
    pub bend: f32,
    pub two_sided: bool,
}
```

- `Scene3` gains `surfaces`, `glows` and `reflections` (name to picture, as `textures` today), `decals`, `emitters` and `dust`. A `shading` switch, `Old` or `New`, exists only from step 3 to step 6, and `Material` keeps the two old values as long. `MeshInstance` gains `glow: f32` and `seen: Seen`, which is `Always`, `NotInMirrors` or `OnlyInMirrors`; HPL2 has the same two flags. The hands use `NotInMirrors`.
- Group 1: colour, sampler, normal, surface, glow, reflection. Where one is missing, a 1x1 stand-in. Group 3, only for glass and mirror: the copied or mirrored picture and depth. The most used by one pixel shader is 10 of 16 pictures.
- Two shader texts for the light would drift apart, so solids, decals, glass and particles share one file of functions.

### Particle file

`particles/<name>.particles.json`, with up to 4 emitters. Each has:

| Group | Settings |
| --- | --- |
| How many | `per_second` (0 to 500), `burst` (once at the start), `life` from and to in seconds, `warm`: already running when the level opens |
| Start | `from`: `box` or `ball`, with a size; `velocity` least and most; `with_object`: turns with the object |
| Move | `pull` (gravity, cm a second squared), `drag`, `sway` with size and speed, `spin` |
| Look | `picture`, `cells` for a sheet and `cell_by` (`random`, `life`), `size` and `color` at start, middle and end, `stretch` along the movement |
| Light | `lit` yes or no, `adds` from 0 (covers, as smoke) to 1 (adds, as fire), `soft` in cm |
| Fade | near and far distances, as HPL3's four |

### Decals and mirrors in a level

`decal` and `particles` are new kinds in `engine_kinds.rs`. Placing, saving, undo and agents then work as for every kind. Cut decal meshes are not stored: they are made on load and again when the box or a mesh under it changes in the editor.

## Order in a frame

| Pass | New here |
| --- | --- |
| 1 Shadow maps | Cut-outs with their holes. Glass and particles cast none |
| 2 Mirror view, if one is in sight | Half size: solids, cut-outs, decals, plain fog. No contact shadows, haze, glass, particles or mirrors. Uses the shadow maps of pass 1 |
| 3 Contact shadows | Cut-outs with their holes |
| 4 Surfaces | Solids, then cut-outs, then the mirror, then decals by `order`. Glow is added |
| 5 Fog and haze | As now |
| 6 Copy of the picture, only if some glass in sight has `bend` | |
| 7 Clear things: glass and particles together, farthest first | Each with its own fog. Depth is read, not written |
| 8 Bloom, 9 grade | As now. Glow over the threshold blooms |

- **Sorting.** One list. Panes and emitters are sorted by distance, then corrected by what covers what, because a long pane beside the eye is otherwise drawn over a small one ahead. The loop is that of `farthest_first` (`atmosphere.rs:189`); the question asked of each two is ours:
  - A piece of glass that is flat within 1 mm has a plane. If the other thing lies wholly on the eye's side of it, the other covers the pane; if wholly on the far side, the pane covers it. For a pane its corners are tested, for an emitter or curved glass such as a bottle the eight corners of its box, turned with it. If neither plane parts them, or the two disagree, distance decides.
  - `FogArea::covers` compares boxes along the axes only. Two panes at 45 degrees have boxes that overlap, and it finds no gap. So it is used only where neither thing has a plane.
- Particles inside an emitter are sorted only if `adds` is below 1. Ties go by object id.
- **One blend for all:** colour already multiplied by its alpha, and alpha scaled by `1 - adds`. So smoke, sparks and glass need no change of pipeline.

## Order in a tick, and state

| Part | State | When |
| --- | --- | --- |
| Materials, decals, mirrors | None. A decal switched off uses the common `switched` | |
| Dust | `moved`: how many ticks the world has moved. Hashed and saved with the objects, only in a level whose `dust` is above 0, so other recordings keep their hashes | Stage 3, so it stands still while a note stops the world |
| Particles object | `running`, `starts`, `lived` in ticks, and one earlier run: how long it lived and how long ago it ended | Counted in stage 3 of `objects.md`, with doors and lamps |
| Lamp glow | None of its own. Comes from the lamp's drawn brightness | At drawing |

- Ticks lived are counted, not the tick it began. While a note stops the world, the smoke stops too.
- The earlier run lets old smoke drift away after `stop`. A third start within one lifetime drops the oldest.
- This state is hashed and saved, because a function can ask `is_running`. No single particle is ever state, and nothing in the simulation can ask where one is.
- Places of particles use f64 on the processor. Windows and Linux may differ in the last bits, as shaders do, so pictures are compared with the tolerance of `docs/research/tolerance-presets.md`.
- A particle's numbers come from the object's id, its `seed`, `starts` and the particle's number. So the second start of a steam pipe is not a copy of the first, and a replay still shows the same. HPL2 draws from a shared random source, so its runs differ as well. The earlier run uses the count before.
- `dust` depends on `moved`, the eye and one fixed number in the code. Levels need no seed for it, since nobody can tell two clouds of dust apart. A game without objects, as the mine, gives its own tick; it has no notes that stop the world.

## Time budget

GTX 1080, 1920x1080, 30 frames a second: 33.3 ms. **No number in the budget column is measured.** Each is a limit we set, and "why" is an estimate.

How our RTX 3060 stands for a GTX 1080: `docs/design/phase-8-ssao.md` compares both cards and takes the worst ratio, 1.43. So the limit in tests on the RTX 3060 is the budget divided by 1.43. That is an estimate too, until the real card has run it.

| Part | Budget, GTX 1080 | Limit, RTX 3060 | Worst case it is measured on | Why (estimate) |
| --- | --- | --- | --- | --- |
| PBR instead of the old formula | 2.0 ms | 1.40 ms | Room filling the view, 16 round lamps and 16 spots, 4 with shadows, all pictures | About twice the arithmetic of the highlight in each light |
| Cut-out | 0.5 | 0.35 | A grate over the whole view, in one shadow map | Second layer of surface; `discard` stops early depth |
| Glow | 0.1 | 0.07 | All surfaces glow | One more picture read |
| Glass | 1.5 | 1.05 | Two panes over the whole view, both bend | Two more layers of light, and one copy: 33 MB moved, 0.10 ms at the card's [320 GB/s](https://www.nvidia.com/en-us/geforce/news/geforce-gtx-1080-gaming-perfected/) |
| Decals | 0.6 | 0.42 | 64 decals over half the view | Half a layer of light |
| Particles and dust | 1.5 | 1.05 | 2,000 dust and 8 emitters, smoke eight layers deep over the whole view | 16.6 million blended pixels, 265 MB, 0.83 ms for memory alone |
| Mirror | 5.0 | 3.50 | A fixed scene in `examples/surfaces.rs`: a mirror filling the view behind 25,000 triangles, one creature of 6,000 among them, all of them in the mirrored view too. 25,000 is the limit the mine's `look` tests for its heaviest view | A quarter of the pixels, but all the triangles again |
| Reflection pictures | 0.3 | 0.21 | All surfaces have one | One more picture read |
| **All new parts** | **11.5** | **8.05** | | |

The rest of the frame. "Median" and "99th" are for a GTX 1080, in ms; 99th is the time that 99 of 100 frames stay under.

| Part | Median | 99th | From |
| --- | --- | --- | --- |
| The mine now, contact shadows on | 8.3 | 13.7 | RTX 3060 with other builds running, times 1.43: median 5.77 (`notes/overnight-decisions.md`), 99th 9.6 in a recorded run whose own median was 5.5 (`notes/base-progress.md`) |
| One creature | 5.0 | 5.0 | 3.5 median (`docs/design/creatures.md`), times 1.43. No 99th was measured, so the median stands in for it |
| Physics, two ticks | 2.5 | 5.0 | Limits of 1.0 and 2.0 a tick in `docs/design/physics.md`, times its 1.25 for an older processor |
| Objects and scripts, two ticks | no limit set | 5.0 | Limit of 2 ms a tick in `docs/design/objects.md`, step 24, times 1.25 |
| New parts | 11.5 | 11.5 | Above. The limits are for the median. It stands in for the 99th, which the example prints and which is put here once measured |
| **A game with everything, mirror included** | **27.3 and objects** | **40.2** | Over 33.3 at the 99th |
| **The same without a mirror** | **22.3 and objects** | **35.2** | Over by 1.9 |
| **The mine: no mirror, and neither physics nor objects as built today** | **19.8** | **25.2** | 8.1 left |

- **The 99th column is too dark on purpose.** The slowest frames of all parts do not fall together, so the real sum is lower. How much lower only a whole frame can tell. The first two rows are whole frames with the processor's part inside, so the ratio of the cards is rough for them.
- **Counted twice, perhaps.** The recorded run goes "to the creature". The notes do not say whether it was in view, so its row is kept. The creatures are in the limits of both physics and objects. Step 1 measures the mine again and writes down which frames have the creature.
- **What it means.** On paper the mine reaches the goal, and a game that uses everything at its worst at once does not. The part to give way is the mirror: a room with one is built lighter, and "If a part is over" says what is cut. Whether the goal is the 99th percentile or the median is question 8.

### How each is measured

- New example `crates/tickora-render/examples/surfaces.rs`, in the manner of `bounced_light --cost`: `--cost 1000 1920 1080` draws each part on and off, order shuffled every round, and prints medians, 99th percentile, longest frame and "added", the last for the median and for the 99th. A part's cost is always this difference.
- `Effect` in `renderer/timer.rs` gains `Mirror` and `Clear`; the copy for bending counts as `Clear`. Decals, cut-outs and glow share the pass of surfaces, and glass, particles and dust share `Clear`, so for each of them only the difference counts.
- `--limit` makes the example fail when the median "added" is over the limit of the table. It runs by hand on a graphics card, not on GitHub, where drawing is done by the processor.
- The PBR row is measured in step 3, while both formulas exist, and written here; after step 6 there is no old one to compare with.
- `effect_cost` of the mine gets a variant for each part the mine shows, so none for the mirror: the mine sends only the tiles in view (`crates/tickora-mine/src/look/mod.rs`, `in_view`), and a mirror there would leave most of its work out and pass too easily. `coal-mine --headless --measure` on a recorded run gives the whole frame.
- Each result names card, driver interface, size and what else ran. Three or more runs in turn with the build before.
- **On the GTX 1080:** a zip with the example, the mine and one batch file that writes a text file, so its owner needs no tools. Its numbers replace the column, and the ratio 1.43 is corrected here.

If a part is over: PBR drops to Filament's shorter visibility term, without square roots; smoke is drawn at half size; the mirror goes to a quarter size or leaves out decals; bending is switched off in the Low preset.

## Limits

| Limit | Value | At the limit |
| --- | --- | --- |
| Side of a picture | 2048 | Larger ones are halved, as now |
| Memory for pictures | Warning over 2 GB | One picture of 2048 with its levels takes 21 MB, a material with four 85 MB. So 24 such materials, or 96 of 1024. The card has 8 GB |
| Mirrors drawn | 1, the largest on the screen | Others show their `reflection` picture, or a dull grey |
| Mirror | Flat within 1 mm, front side only | A warning names the mesh; it is drawn as polished metal |
| Panes and emitters in sight | 64 | The farthest are left out, with a warning |
| Particles alive | 512 for each emitter, 4,000 together; dust 2,000 | The file is refused with the number. Over the sum the farthest emitters are left out |
| Triangles of a decal | 300, up to 2,000 by setting | The rest is missing, with a warning, as in HPL2 |
| Decals in a level | 1,024 | A warning |

What it will not do in 0.16.0:

- Glass casts no shadow and does not colour light.
- Two panes that cut through each other, or smoke that drifts through a pane, are drawn in a wrong order somewhere.
- Glass, particles and beams of haze are missing in a mirror.
- Decals stick to placed models, not to creatures or doors that move. For a door they are part of its model.
- Glow lights the room only through the bake. A lamp needs a light beside it.
- Edges of cut-outs are jagged until anti-aliasing comes, which has no version yet.
- No parallax, no detail pictures, no moving UVs. HPL3 has all three.
- Water is 0.22.0 and will use the mirror view and the copied picture.

## What a mistake reports

| Mistake | Message |
| --- | --- |
| Picture missing | `material rusty_iron: textures/rust.png is not in the assets folder. It is drawn without it.` |
| Glass with a picture without alpha | None. `clear` counts for the whole pane |
| Cut-out whose picture has no holes | `material grate: its picture has no transparent part, so nothing is cut out.` |
| Decal that touches nothing | `decal "Blood" reaches no surface. Move it closer or make its box deeper.` |
| Emitter over the limit | `steam.particles.json: 400 a second for 3 seconds is 1200 alive; at most 512.` |

## Build steps

Each fits one agent sitting. "After" is what must be merged. Steps that touch `tickora-render` go one after another, in this order; 7a comes in when objects step 12 is merged, and nothing but 22 waits for it.

Steps 3 to 5 leave the old formula as the default, so every step is merged with all tests passing. Tests of new parts ask for the new one. Step 6 turns the default over and deletes the old one. Steps 7 to 21 do not wait for Felipe's yes in step 6. `R` is `crates/tickora-render/src`. "The sample room" is a room of `crates/rooms` that is also a test, as the ROADMAP asks from 0.11.0 on; its goldens come from both systems.

| Step | After | What, and which files | The check that can fail |
| --- | --- | --- | --- |
| 1 | Renderer base | **Shader functions in one place, and the ruler.** Shader text moves from `R/renderer.rs` to `R/renderer/shade.rs` (new). `examples/surfaces.rs` (new) with `--cost` and `--limit`, today's renderer as its first variant. The mine's run measured again | All goldens byte for byte the same. The example with a limit of 0 fails. The run's file is named here, with its median and 99th percentile, and which of its frames show the creature |
| 2 | 1 | **The formula in f64.** `R/surface.rs` (new): D, V, F, reflectance, the short curve for reflections, old shine to new | At 1,000 random directions light and eye can be swapped in the highlight with the same result. White furnace, for all of `rough` and `metal`, reflectance to 0.16: the highlight alone never gives back more than 1; matte part and highlight together at base colour 1 never more than 1.12, nor more than 1.04 where the eye stands 20 degrees or more off the surface. With the matte factor left out the test fails. Old and new peak agree within 1 percent, seen head on, for each material under the ceiling; `GLOSS_DULL` gives 0.22 and the note. No value is infinite at `rough` 0 |
| 3 | 2 | **PBR drawn, without pictures, behind the `shading` switch.** `R/scene3.rs`, `R/renderer.rs`, `R/renderer/shade.rs`; `crates/tickora-assets/src/set.rs` for old values; users of `Material` in `tickora-mine` and `tickora-mcp` | 25 balls of metal and roughness match step 2 within 2 units of 255 at their middle and edge. With `Old` all goldens are byte for byte as before; with `New`, a scene without materials. Software drawing on Windows passes, which the mesh shader has broken before. Cost under its limit |
| 4 | 3 | **Pictures of metal, roughness and corners.** `R/texture.rs` (content `Data`), `R/import.rs`, `R/renderer/window.rs` | A Khronos sample model shows brass and rubber at the two pixels named in the test. The note about metal is gone. Shrunk levels average the numbers and not their gamma |
| 5 | 4 | **Material files.** `crates/tickora-project/src/material.rs` (new), `folder.rs`, `command.rs`; `crates/tickora-assets/src/set.rs` | 1,000 random files are written and read with the same bytes. Undo restores the file. A broken file is named and the level opens |
| 6 | 4 | **Pictures judged once.** Values for the mine, the starter and `rooms`: lantern brass, rails, wet rock. New goldens. `New` becomes the default; the switch, the old formula and the two old values in `Material` are deleted | A sheet, before and after, that Felipe says yes to. Before that no golden is replaced and the switch stays. Afterwards no `blinn_phong` is left in `crates` |
| 7 | 5 | **Glow.** `R/renderer/shade.rs`, `R/import.rs`, `MeshInstance::glow` | In a black room the pixel has the set brightness through the tone curve, within 1 unit. With the instance at 0 it is black |
| 7a | 7, objects step 12 | **The lamp drives its glow.** `crates/tickora-objects/src/lamp.rs` gives the drawn brightness, fade and flicker in one number; `crates/tickora-level/src/parts.rs` and the starter's `look.rs` put it into `MeshInstance::glow` of `model` and of the lamp's `glow` model | Lit, half faded and out: the glowing part has all, half and none of its light before the tone curve, and the lamp's beam the same share. A second lamp beside it does not change. The hash is the same with and without drawing |
| 8 | 7 | **Cut-out, and `two_sided`.** `R/renderer.rs`, `R/renderer/geometry.rs`, `R/renderer/ssao.rs`, `R/texture.rs` | Behind a hole the wall has its exact colour; its shadow on the floor has the hole; contact shadows too. A `two_sided` leaf with a lamp behind it is bright seen from the lamp's side and dark from the other; without the setting both are as now. The share of holes at each level stays within 2 percent of the first |
| 9 | 8 | **Glass.** `R/renderer/clear.rs` (new), `R/clear.rs` (new) for the order; fog for one pixel shared with `R/renderer/air.rs` | Two panes, red and blue, give the predicted colour from both sides. A long pane beside the eye does not cover a small one ahead. Two parallel panes whose boxes overlap keep their order. Both tests run straight and turned by 45 degrees, and fail with `FogArea::covers` in the turned case. A bottle behind a turned pane is seen through it. A pane at the wall has the wall's fog. A solid in front hides it |
| 10 | 9 | **Bending.** The copy and `bend` in `R/renderer/clear.rs` | With `bend` 0 the picture is as in step 9 and nothing is copied. A line behind bumpy glass moves by the predicted pixels. Nothing in front of the pane bleeds into it |
| 11 | 5 | **Decal meshes, no drawing.** `crates/tickora-level/src/decal.rs` (new), ported from `DecalCreator.cpp` | On a corner the pieces fill the box exactly, by area. The wall behind and the back of a crate get none. The same bytes in debug and release. 301 triangles end at 300 with a warning |
| 12 | 10, 11 | **Decals drawn and placed.** `R/renderer.rs`; kind `decal` in `crates/tickora-project/src/engine_kinds.rs`; `crates/tickora-level/src/parts.rs` | From 30 cm to 20 m and at 5 degrees no pixel of the wall shows through. Of two over each other the higher `order` wins. The next wall is byte for byte as before |
| 13 | 5, objects step 12 | **Particles as numbers.** `crates/tickora-particles` (new crate on `tickora-core`): `file.rs`, `place.rs`; `crates/tickora-objects/src/particles.rs`; the kind | Tick 600 drawn alone equals tick 600 after 599 others. Save and load on every tick give the same hash. Never more alive than the limit says. While a note stops the world no emitter moves. A second start gives other places than the first, and the same ones in a replay. Another `seed` gives other places |
| 14 | 12, 13 | **Particles drawn.** `R/renderer/particles.rs` (new), one list with glass | The same seed gives the same bytes twice, another seed does not. Smoke behind a pane is seen through it, in front of it covers it. No hard line where smoke meets a wall. Unlit in the dark is seen, `lit` is not |
| 15 | 14 | **Dust in the beam.** `R/renderer/particles.rs`; four settings of `world`; `moved` in `crates/tickora-objects/src/stages.rs` | Outside the cone and in shadow the picture is as without dust. Moving 10 m shows no jump at the edge of the box. 600 ticks of an open note that stops the world leave the dust where it was; with `goes_on` it drifts. Save and load on every tick give the same picture and hash. A level without dust keeps its hashes |
| 16 | 15 | **The mirror.** `R/mirror.rs` (new) for the mirrored eye and near plane, `R/renderer.rs`: `record3` splits so that a view can be drawn twice | A lamp appears within 1 pixel of the predicted place. A thing behind the mirror never shows. Without a mirror in sight the time is as before. Switched off, no pass runs. A `two_sided` leaf is lit on the right side in the mirror, where left and right of its triangles are swapped. In the fixed scene, whose test counts its 25,000 triangles in both views, the cost is under its limit. Two mirrors: the larger one is drawn |
| 17 | 16, question 2 | **Reflection pictures.** `R/renderer/shade.rs`; `tickora-mcp` and the editor: "Take a reflection picture here" writes six sides of 64 pixels in one PNG | A metal ball shows the red wall on the red side. Roughness 1 shows an even colour. Without a picture all is as in step 16 |
| 18 | 8 | **Baked light knows them.** `R/bake.rs`: metal gives back less, holes let light through, glow shines | A glowing panel lights the floor as an f64 sum predicts, within 3 percent. Old bakes give the same bytes |
| 19 | 5, 12, 14 | **Panels.** `crates/tickora-editor/src/material.rs`, `particles.rs` (new), `content.rs`, `details.rs`, `icons.rs` | Tests press through: a slider is one undo; a dropped picture fills its slot; a new seed changes the picture. A sheet for Felipe |
| 20 | 5, 12, 14 | **For agents.** `crates/tickora-mcp/src/editing.rs`, `schemas.rs`, `tools.rs` | A test makes brass, a grate, a pane, a stain and steam with tools only and takes the picture |
| 21 | 17 | **The sample room.** `crates/rooms`: one bay for each part, with a scenario | Goldens on both systems. A bot walks through all bays |
| 22 | 6, 7a, 17, 19 | **The mine shows them.** `crates/tickora-mine/src/look`, `crates/coal-mine/src/graphics.rs`: lantern of brass and glass, dust in the beam, sparks or drips, stains, two switches in the menu: glass bending and particles. No mirror and no switch for one. Two languages | Each switch changes the picture and not the hash of the simulation. `effect_cost` under the limit of each part but the mirror, whose limit is step 16's. A sheet for Felipe |
| 23 | 21, 22 | **The real card.** `tools/measure_pack` (new): makes the zip | Numbers from a GTX 1080 are in this document, and the mine reaches 30 frames a second at 1920x1080 at the 99th percentile (question 8). The fixed mirror scene and the sample room are measured too and written here. If the mine is over, the list under "If a part is over" is worked down and it is measured again |

Side by side: 5 and 6 with nothing else in the renderer; 11 and 13 with any drawing step; 18, 19 and 20 with each other once their steps are in.

## Risks

| Risk | What we do |
| --- | --- |
| Everything looks different | It changes once, in step 6, before the first game's art is made. Matte surfaces do not change |
| Small bright points flicker on smooth metal, with no anti-aliasing | `rough` is held at 0.089 or more. If it still shows, the shrunk levels of rough pictures take the spread of the normal map into account |
| Windows' software drawing loses its device on a larger mesh shader, as with contact shadows | Each drawing step runs its tests with `TICKORA_ADAPTER=software` |
| More pipelines make the first use slow; ten took 1.6 to 1.9 s before | Built when a scene first needs them, and warmed up by the preload that games already have |
| The mine picks its tiles by the view, so a mirror there would show gaps | The mine gets no mirror in 0.16.0, and no number for the mirror is taken there. First it must also send what the mirrored eye sees |
| Renderer base changes the files named here | Its design is read before step 1, and this table is corrected |

## Smaller choices made here

Each is easy to turn round before its step is built.

| Choice | Other way |
| --- | --- |
| The names `metal`, `rough`, `shine`, `drawn` | Unreal's Metallic, Roughness, Specular, Blend Mode |
| One picture for metal, roughness and corners, as glTF | A slot for each; the editor joins them |
| Glass is fully lit | Only dimmed by lamps near it, as HPL2 |
| Particles take one shadow tap at their centre | No shadows, so dust shines through walls |
| Dust is a setting of the level, off by default | An object with a box |
| Half size for the mirror | Full size, sharper |
| A new crate for the numbers of particles | Inside `tickora-objects` |
| Six ready particle files | None |
| Matte light is cut by the highlight's share, once a pixel | glTF's mix; or `(1 - F(light)) * (1 - F(eye))`, never over 1 but dark at flat angles |
| Each start of an emitter looks different | The same each time; `starts` is then not saved |
| Dust stands still while a note stops the world | It drifts on with the tick, and `moved` is not needed |

## Open questions for Felipe

Question 1 is answered. None of the others is decided. The recommended answer comes first.

| # | Question | Options | What Amnesia does |
| --- | --- | --- | --- |
| 1 | Where are materials kept? | Answered: one small text file for each material ([ADR 0016](../adr/0016-one-text-file-per-material.md)) | One `.mat` text file for each |
| 2 | What do metal, glass and bottles reflect? Needed before step 17 | **A picture taken once at a place you choose (recommended).** Cheap, and brass looks like brass. It does not show what moves. / **Only the baked light of the room, as a soft colour.** One step less; metal stays dull. The picture comes in 2.0.0 | A cube picture named in the material |
| 3 | The player has no body yet. What does a mirror show? Needed before step 16 | **The room without the player (recommended until 0.19.0).** Good for a dirty or broken mirror, and in a horror game it can be meant. A game can place its own figure that only mirrors show. / **No mirrors until the player has a body.** Nobody asks where they are | Its code has flags for things seen only in reflections or never in them. What its games show in a mirror was not found |
| 4 | May sparks and drops bounce off the floor? Needed before step 13 | **No (recommended).** Smoke, sparks and drips look the same after a load and in every test, and cost nothing in the simulation. / **Yes, by moving them step by step.** More lively sparks; every particle becomes part of the save or is lost on loading | They can bounce, a set number of times, and are then gone |
| 5 | How are stains put on walls? Needed before step 11 | **Cut from the wall once, when the level loads (recommended).** Cheap and exact, but only on things that do not move. / **Projected again in every frame.** Also on doors and creatures; costs time each frame and needs more of the renderer first | Cut once. HPL3 also has a small stock of stains made while playing |
| 6 | How many mirrors are drawn at once? Needed before step 16 | **One, the largest in view (recommended).** Fits the time on a GTX 1080. / **As many as the maker allows, with a warning.** Two could cost 10 of the 33 ms, by our estimate | No fixed limit found; its guide says never more than one in view |
| 7 | What if nobody with a GTX 1080 is found? Needed before step 23 | **0.16.0 waits for the card (recommended).** You asked for a real measurement, and this version brings the costly effects. / **It is finished on the estimate from our RTX 3060,** and the page says that the card is untried | Does not apply |
| 8 | What does "at least 30 frames a second" mean? Needed before step 23 | **99 of 100 frames take under 33.3 ms (recommended).** No stutter in a chase. On paper the mine passes; a room with a mirror must be built lighter. / **Half of the frames do.** All parts fit together on paper, but the worst moments fall below 30 | Its maker aimed SOMA at [30 instead of 60 on the PlayStation 4](https://gamingbolt.com/soma-visual-analysis-how-does-the-ps4-version-stack-up-against-the-pc) for a steadier game; testers saw it drop to 27 in places. No percentile was found |

## What was not found

- Frictional's old wiki did not answer, so HPL3's particle editor was read only through its newer pages and the notes in `docs/research/ue4-usability-content.md`.
- `research-private/` is lost, so nothing here rests on The Bunker's program beyond `docs/research/bunker-look.md`.
- No source gives the cost of any of these parts on a GTX 1080.
- Karis' page on phones refused the reader; its curve was read in three.js, which carries the same numbers.

## Measured so far

**Corner colours and layers,** `gallery_cost` on an RTX 3060 at 1920x1080, release build, before and after in turn, median of three runs. Another program was compiling, so only the card's times are of use; they differ by less than 0.1 ms from run to run.

| Walls, eight lamps | Before | Corner colours alone | Layers, one or two at most places | Layers, all three on every pixel |
| --- | ---: | ---: | ---: | ---: |
| 8,000 triangles, card ms | 7.33 | 7.24 | 6.85 | 7.05 |
| 2,000 triangles, card ms | 6.44 | 6.39 | 6.31 | 6.47 |

- The four bytes cost nothing that can be measured. Layers cost nothing either: lamps are the price of a pixel, not pictures. That layers are cheaper than one plain material is likely because their shader has no old shine and no glow to read; it was not looked into.
- On a GTX 1080, times 1.43: 9.0 ms for 2,000 triangles in layers against 10.4 ms for 8,000 without. A sum, not a measurement.
- **The gallery itself,** `two_walls`, eight walls: layers 15,776 triangles, 8 draws, 0.7 MB; dense 64,960 triangles, 32 draws, 2.5 MB. The nine pictures of three layers were in the scene already. Card in lantern light, one run at 1920x1080: middle view 1.75 against 2.08 ms, far view 1.84 against 1.96.
- `cargo run --release -p tickora-assets --example two_walls` says what it needs. Its walls are painted by a rule in the example; the tool that makes the walls does not paint layers yet.
- **Beside the Blender preview:** shapes, dark wood, dirt at the foot and smoke at the head agree. The preview leaves out the `color` of a material file, so the pale and ochre bands of the dense wall, which the files ask for, show only in the engine. The engine has no stains yet, and no bounced light in this scene.

**Everything else:** nothing. While this was written the computer was short of memory and no build, test or picture was allowed, so none of the code named under "What is built" has been compiled. The budget table above still holds only estimates.

## State and next step

On `overnight/surfaces`, with `overnight/detail` joined in (its instanced drawing was not compiled either):

- `crates/tickora-render/src/surface.rs`: `Material`, the formula in f64 with its tests, the material file.
- `renderer/shelf.rs`: each picture once on the card.
- `renderer/shade.rs` and `lit` in `renderer.rs`: the formula on the card, glow, cut-out. `renderer/smooth.rs`: FXAA.
- `import.rs`, `crates/tickora-assets/src/set.rs`: model pictures and `materials/*.material.json`.
- `crates/tickora-mine/src/look/real.rs` and two switches in `crates/coal-mine`: Real surfaces, Smooth edges.
- `crates/tickora-render/tests/materials.rs`: the pictures compared with the f64 formula.

Next step, in this order:

1. `cargo check -p tickora-render --tests`, then `-p coal-mine --tests --examples`, and mend what the compiler says. Expect faults from both this work and the detail work.
2. `cargo test -p tickora-render surface` and `--test materials`, then all of `tickora-render`, `tickora-assets`, `tickora-mine`, `coal-mine`. A stored picture that changes without its material having changed is a fault of the shader's old path, not a picture to replace.
3. `cargo run --release -p coal-mine --example graphics_shots -- --out work/surfaces 60` writes each view with every switch turned once and prints its median frame time. `view*-epic.png` against `view*-realsurfaces-off.png` and `view*-smoothedges-off.png` are the before and after. Put the times under "Measured so far".
4. Look at the pictures, correct the table in `look/real.rs`, and write "What still looks false".
5. Then: UVs for shadow casters so that cut-outs cast their holes; `bumps` from the material file; `smooth_edges` as a setting of a level's `world`, so the starter has it; material files written by the project with undo (step 5 of the table, the part in `tickora-project`).
