# Making content: Unreal Engine 4, Frictional's tools and Tickora

Part 1 of 4 of the inventory "what would make Tickora as usable as Unreal Engine 4". It covers level editing, assets, materials, lighting, post-process, decals, particles, terrain and foliage. It does not decide what 1.0 contains.

How it was made: 32 web searches, the pages linked below, and a read of the Tickora code. "Missing" means a search of `crates/`, `templates/` and `tools/` found nothing. Sizes are estimates: S, M, L. HPL means Frictional's engine; HPL3 made SOMA and Amnesia: The Bunker. The HPL column comes from Frictional's public wiki, which describes the SOMA tools, not proof of the Bunker's.

Many UE pages found are for Unreal 5. The table marks these "(UE5 page)".

## Summary

- In Tickora an agent can see, hear and test a game, but it cannot place anything through a tool. The 12 MCP tools step, query, screenshot, listen and run scenarios (`crates/tickora-mcp/src/tools.rs:47-145`); none edits a level.
- A level is split over a text map, spec files and Rust code. In both the mine and the starter game a mark in the text map says which tile has a lamp; its height, colour and strength are set in Rust.
- Frictional's editors are mostly forms over plain settings: a piece and its position, a material type and its values, an emitter and its numbers. An agent can write those as text, so the file format and the checks matter more than the windows.
- The renderer lacks four things that most content needs: transparency, glow, decals and particles.

## Inventory

### Level editing

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed for an agent-made horror game |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Level file | Actors placed in a level | The Level Editor makes the map: static pieces, entities, lights, areas, decals, fog, sounds [1] | Split: a tile map read by `crates/tickora-play/src/grid.rs`; `layout.csv` rows read by `crates/tickora-assets/src/layout.rs` (position, yaw, one scale, no pitch or roll); lamp tiles are marks in the map, but lamp settings and rules are Rust (`templates/starter/src/look.rs:274-323`) | No single file holds pieces, lights, areas, sounds and spawn points. The physics design (`docs/design/physics.md`, not built) already plans a collision source file per level and its path nodes; the two must be designed as one | L | Write our own small text format. Godot's `.tscn` [2] is the model for a readable one | Yes. It is what every other item here writes to |
| Editing tools for the agent | Epic's experimental MCP plugin spawns and edits actors (UE5 page) [3] | Not searched | Missing. The agent edits files and restarts the server (`templates/starter/AGENTS.md`) | No place, move, delete, list or undo | M | Write our own on the existing MCP server | Yes. This is the agent's level editor |
| Editor window for people | Full editor with viewports [4] | Four viewports: front, right, top, perspective. Wireframe or shaded, Maya or fly camera, clip planes, undo [1] | Missing. PRD section 4 makes a visual editor a non-goal for v1 | No way for a person to move a thing by hand | L | Blender [5] or TrenchBroom [6] as the window; `egui` and `transform-gizmo` [7] if we build one | No for the agent. Useful for Felipe's corrections |
| Views and view modes | Not checked on a UE page | As above | Works: `perspective` and `top`; lit, unlit, wireframe (`crates/tickora-render/src/scene.rs:12`). `front` and `side` are reserved. `top` draws nothing in the mine (`docs/screenshots.md`) | No plan view of a 3D level, no names or grid over the picture | S | Write our own on the current camera | Yes. A plan with labels shows an agent what a first-person shot hides |
| Snapping | Grid, rotation and scale steps, snap to surface and to vertex [8] | Snap for move, rotate and scale, with a set spacing and grid plane [1] | Missing as a tool. The tile grid fixes tiles; `layout.csv` takes any number | Nothing puts a crate on the floor or a lamp on a wall | M | Write our own; it needs the rays that physics brings. One Unreal MCP project has a placement check for modular pieces [9] | Yes. An agent places by numbers, so "on the floor" and "against this wall" save many tries |
| Placement checks | Not checked | Level info window shows projected memory use [1] | Partial: `tools/coplanar_check`, `tools/mesh_gate` and `tools/check_mesh` check pieces, not a placed level | No check for overlap, floating pieces, holes or blocked doors | M | Extend the Python tools; port to Rust when the level file exists | Yes. It is the agent's replacement for a trained eye |
| Prefabs | A Blueprint class is placed as instances (UE5 page) [10]; level instances update every copy (UE5 page) [11] | Compound objects group things; combos are compounds saved to a file; `.ent` files hold a mesh, bodies, joints, lights, particles and sounds [12] [13] | Partial: `pieces` groups meshes under one name (`crates/tickora-assets/src/set.rs`). No lights, sounds, colliders or nesting | A lamp must be rebuilt in code in each game | M | Write our own in the level format | Yes. "Lamp with bulb, light, hum and switch" is the unit a designer thinks in |

### Assets

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed for an agent-made horror game |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Mesh import | Import and reimport of source files [14] | Models from Maya, with a community Blender exporter [15] | Works for static GLB (`crates/tickora-render/src/mesh.rs:47`). Refuses skins and morph targets, ignores textures except normal maps, and joins every node into one mesh | No animation, node names are lost, no FBX or OBJ | M without animation | Keep the `gltf` crate, already used. Blender turns other formats into GLB | Yes. Most free models do not fit without work today |
| Textures | Same as meshes | DDS files with ready-made mipmaps [16] | Works: PNG with mipmaps and anisotropic filtering (`crates/tickora-render/src/texture.rs`); CC0 fetch and bake tools in `tools/cc0_textures` | No block compression, so more video memory and disk | M | `intel_tex_2` [17], Rust bindings to Intel's compressor | Later. It matters when a game has many large textures |
| Asset browser | Import, search, filter, collections [18] | Set, subset, list, thumbnail and default settings per piece [19] | Partial: `manifest.json` lists names; `tools/mesh_preview` and `tools/contact_sheet` draw pictures | No tool answers "what do I have, how big is it, what does it look like" | S | Write our own MCP tool over `AssetSet` | Yes. An agent that cannot list assets guesses names |
| Reimport and hot reload | Watches folders and reimports changed files [14] | Not found for HPL3 in one search | Missing. The starter reads assets once at start (`templates/starter/src/assets.rs`); the mine embeds them, so it needs a rebuild | Each change to art costs a restart or a build | M | `notify` [20] for the window; an explicit reload tool for the server | Yes. It shortens the loop used most |
| Packing | Not checked | Not checked | Works: `tickora-pack` (`crates/tickora-assets/src/main.rs`) | None found | - | - | Done |

### Materials

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed for an agent-made horror game |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Material types | Node graph, with instances that change parameters without a rebuild [21] | Fixed types with settings: solid, translucent, decal, water. Frictional's reason: artists need not worry about optimizing [16] | One type: colour, normal map, specular colour and power (`crates/tickora-render/src/scene3.rs:253`) | See the next rows | - | Follow HPL: fixed types, values in a file | Yes, but not a node graph |
| Cut-out, glass and glow | Not checked one by one | Alpha, translucent with refraction, illumination map, height map, detail map, environment map, UV animation [16] [22] | Missing. The lit shader always writes alpha 1 (`crates/tickora-render/src/renderer.rs:289`), and the mesh pipelines blend nothing. Lamps look bright only through a colour above 1, which is still multiplied by light | No grates, cobwebs, glass, lit dials or water | M for cut-out and glow, L with glass and water | Write our own from the public wiki description | Yes. Lit bulbs, fences and dirty glass are basic to the genre |
| Specular map | Not checked | Specular colour and power per pixel [16] | One value per material | Wet patches and worn metal need separate meshes | S | Write our own | Yes. Wet and dirty surfaces carry the look |
| Material editor | Live preview while values change [21] | Form with a turning box, cylinder, sphere or plane, two lights and a background [22] | Partial: values in `manifest.json`; preview only through a scene or `crates/tickora-mine/examples/object_shot.rs`, which is tied to the mine | No engine command "show this material" | S | Write our own: a preview shot from a fixed small scene | Yes as a command. No as a window |

### Lighting

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed for an agent-made horror game |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Lights | Not checked one by one | Point, spot, box and directional lights; only spots cast shadows; light masks stop leaks (`bunker-look.md`) | Point and spot, gobos, haze in the beam; 16 of each and 4 shadow spots a frame (`scene3.rs:16-22`) | No box light, light mask or directional light. The game must choose which lights to send | M | Write our own, after HPL3 | Yes: masks and automatic choice of lights. Directional light only for outdoor scenes |
| Shadows that do not change | Baked with static light [23] | Turning off "shadow affects dynamic" draws the shadow once [24] | Not found as a setting | A room full of lamps costs its full price every frame | M | Write our own, after HPL3 | Probably. Measure on the GTX 1080 first |
| Light baking | Static and stationary lights into lightmap textures; the GPU version needs ray tracing hardware [23] | Irradiance probes in named sets; no lightmaps seen in the pages read (`docs/design/phase-8-ambient-probes.md`) | Half done: a CPU probe baker (`crates/tickora-render/src/bake.rs:558`) and file format (`probes.rs`), used only by an example | No bake command, no game uses it, gobos are refused | M | Finish ours. For lightmaps: `lightmapper` (C, OpenGL) [25] and `xatlas` [26] | Yes for probes. No for lightmaps |

### Look and effects

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed for an agent-made horror game |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Post-process | Depth of field, bloom, exposure, vignette, grain, colour grading with lookup tables, motion blur, screen materials (UE5 page) [27] | Tone mapping, bloom, grain, colour grading, distortion, FXAA, SSAO (`bunker-look.md`) | Bloom, grain, vignette, saturation (`crates/tickora-render/src/atmosphere.rs:253`), fixed exposure | No colour grading table, anti-aliasing or fear effects such as image trail and lens distortion. SSAO is in progress on the branch `overnight/ssao` | M | Colour tables: read `.cube` files, write our own. SSAO: `docs/design/phase-8-ssao.md` | Yes: grading, SSAO, and one or two fear effects |
| Areas that change the look | Volumes with priority and blend distance [28] | Exposure areas and fog areas placed in the level [1] [29] | Exposure areas (`crates/tickora-core/src/area.rs`) and fog areas (`atmosphere.rs:59`) are built, and no game uses them | Not placeable from a file; only exposure and fog | S | Ours | Yes. Leaving a lit room for the dark is the core moment |
| Decals | A box that projects a material, with a sort order [30] | A box that builds a thin mesh on the surfaces inside it; sets which surface kinds it hits, offset, size, colour, random sub-picture and triangle limit [31] | Missing | No blood, damp, cracks, writing or arrows except as part of a mesh | M | Write our own. Bevy's forward decal [32] is a Rust reading example. Needs blending first | Yes. Clues and dirt, and it hides repeated pieces |
| Particles | Niagara and Cascade: systems made of emitters and modules, on CPU or GPU [33] | An editor of plain numbers: rate, life, start box or sphere, velocity, gravity, size and colour fade, spin, collision [34] | Missing. Smoke is fog only | No dust, sparks, steam, drips or flies | M | See "Particles" below | Yes. Dust in the torch beam is a Bunker staple (`bunker-comparison.md`) |
| Billboards and flares | Not checked | Modes for light halos, light shafts and lens flares [1] | Missing. Beam haze covers part of it | No cheap halo around a far lamp | S | Write our own with decals and particles, as all three need the blend pass | Useful, not vital |
| Terrain | Landscape sculpting and painted layers (UE5 page) [35] | Height map drawn in patches, blended layers, decals [36] | Missing. `tools/meshkit/surface.py` builds the mine yard as meshes | No large outdoor ground | L | `bevy_terrain` and `bevy-clipmap` are tied to Bevy; `terra` uses wgpu directly but its repository is archived [37] | No for indoor horror. A mesh yard is enough |
| Foliage | Paints meshes and draws them as hardware instances [38] | Undergrowth, and detail meshes that draw very fast [1] [39] | Missing. Each copy of a mesh is stored with its own vertices (`crates/tickora-render/src/renderer/geometry.rs:138`) | No instancing, no scatter tool | M | Write instancing in our renderer. A seeded scatter tool exists in Corpofobia (`demo-toolkit.md`) | Grass, no. Instancing, yes if levels fill with rubble and props |

## Notes

**What Frictional's tools say about priorities.** The wiki says about 80% of a complete map file is static objects [19]. Their set list, thumbnail and per-piece defaults exist to speed that up. For an agent, the same need is a list of pieces with sizes and a picture.

**Text first.** An agent works well with files and commands, and scenario files already prove that here. Epic's own MCP plugin drives a running editor, runs one call at a time on the game thread and is marked experimental [3]. Tickora can edit the level data directly.

**Blender as the window.** Two Bevy tools use Blender this way. Blenvy calls itself alpha [5]. `bevy_skein` stores game data in glTF's free-form `extras` fields [40]. Both depend on Bevy, so only the idea carries over. Tickora would first have to keep node names and `extras`, which `mesh.rs` drops today. TrenchBroom is GPL-3.0, takes game definitions from a file and has linked groups that update together [6]; `quake-map` [41] reads its `.map` files in Rust. It builds rooms from convex blocks, which does not match modelled pieces.

**Reload and replay.** Changing how something looks does not touch the simulation. Changing the map does, so a saved session would no longer replay. A reload of level data therefore has to restart the simulation or record the change.

**Particles.** Screenshots must repeat, so a particle's position should follow from the tick and a seed.

- Effekseer: an open-source editor with a C++ runtime for DirectX, Vulkan and OpenGL [42]. The repository's main licence is MIT. It would need C++ bindings, and the workspace forbids `unsafe` code (`Cargo.toml`). It also draws with its own renderer, not wgpu.
- `bevy_hanabi`: runs on the GPU and works only inside Bevy [43].
- Our own: HPL's list of settings [34] fits in a small file and can run on the CPU.

**Decals.** HPL's way makes a decal once and then draws it like any mesh, which suits marks that never move. It needs a triangle clipper and a small depth offset. The Unreal way projects each frame and also covers moving things, but needs the depth picture that the SSAO branch adds.

**Budget.** Frictional's SOMA guide aims at about 400 draw calls and 1 million triangles a frame at 1080p [24]. Tickora should measure its own numbers. No GTX 1080 has run it yet (`road-to-1.0.md`), so no cost is given for anything above.

**Found on the way.** `docs/assets.md` says there is no asset loader; `crates/tickora-assets` is one. That page is out of date.

## Order that follows from the code

1. Level file, then the MCP editing tools, prefabs, snapping and checks that use it.
2. Blending and glow in the renderer, then decals, particles and halos.
3. Asset list, material preview, bake command and reload can be done at any time.

Snapping to surfaces needs rays, which arrive with physics (`docs/design/physics.md`).

## Open decisions for Felipe

**1. Who edits levels, and with what?**

- **A. Text level file plus MCP tools; people look around with a free camera and tell the agent (recommended).** It fits the PRD and gives an agent more than a window would.
- B. Blender as the editor, exporting GLB. People get a full editor for free, but the level then lives in a binary file that agents and git handle badly.
- C. TrenchBroom. Fast for block rooms, poor for modelled pieces.
- D. Our own editor window. The nearest to Unreal and the most work. It can still be added later on top of A.

**2. How do materials work?**

- **A. Fixed types with settings, as HPL3 (recommended).** Simple, fast to check, and what the model engine does.
- B. A node graph, as Unreal. More freedom, a large build, and each graph needs its own cost check on the GTX 1080.
- C. Fixed types, plus shaders a game writes in WGSL. Can follow A.

**3. Particles?**

- **A. Our own, with HPL's settings, on the CPU, seeded per tick (recommended).** Repeatable pictures and no new language.
- B. Effekseer. A ready editor, but C++ bindings and a second renderer.
- C. Port the ideas of `bevy_hanabi`. Far more particles than a dark room needs.

**4. Decals?**

- **A. Mesh decals made when the level loads, as HPL3 (recommended).** Cheap to draw and easy to test.
- B. Projected each frame, as Unreal. Also covers moving things.
- C. A first and B later, if blood on creatures is wanted.

**5. Baked light?**

- **A. Finish the probes and skip lightmaps (recommended).** The baker exists and HPL3 works with probes.
- B. Add lightmaps. Finer bounced light, but a second set of texture coordinates per mesh, long bakes, and lamps that fail or flicker need extra maps.

**6. How does a changed file reach a running game?**

- **A. An explicit reload tool for the agent, and file watching only in the window (recommended).** The agent knows when a change took effect, so its tests stay repeatable.
- B. File watching everywhere. Less to type, but a picture may be taken before the change lands.
- C. Restart, as now, and make start-up fast.

**7. Terrain and grass?**

- **A. Leave both out until a game needs a large outdoor area, and build only instancing (recommended).** Indoor horror does not use them.
- B. A height map ground after physics, which plans a height field collider anyway (`physics-shapes.md`).

`notify`, `intel_tex_2`, `egui` and `transform-gizmo` would each be a new dependency and need Felipe's approval. Tickora builds with Rust 1.88. The latest `notify` (9.0.1) asks for 1.91, `egui` (0.38.1) for 1.95 and `transform-gizmo` (0.11.0) for 1.96, so taking those versions raises Tickora's minimum too.

## Not verified

- Epic's UE4 pages refused a direct read. UE4 facts come from search extracts of those pages, or from the UE5 page where marked.
- Hot reload in HPL3 got one search and no answer. The project rule asks for four times more searching before calling it unknown, so it is open, not settled. Nothing was found on tools specific to the Bunker. A page on Undergrowth mode exists only as a link.
- `research-private/` is not on this machine, so the binary notes were not used.
- No tool named here was installed or run, and nothing was measured.

## Sources

1. Frictional wiki, HPL3 Level Editor: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/main
2. Godot, TSCN file format: https://docs.godotengine.org/en/4.5/engine_details/file_formats/tscn.html
3. Epic, Unreal MCP: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-mcp-in-unreal-editor
4. Epic, editor viewports: https://dev.epicgames.com/documentation/en-us/unreal-engine/editor-viewports-in-unreal-engine
5. Blenvy: https://github.com/kaosat-dev/Blenvy
6. TrenchBroom: https://github.com/TrenchBroom/TrenchBroom and its manual: https://trenchbroom.github.io/manual/latest/
7. transform-gizmo: https://docs.rs/crate/transform-gizmo/latest
8. Epic, actor snapping: https://dev.epicgames.com/documentation/en-us/unreal-engine/actor-snapping-in-unreal-engine and the UE 4.26 transform page: https://docs.unrealengine.com/4.26/Basics/Actors/Transform
9. UEMCP: https://cdn.jsdelivr.net/gh/atomantic/UEMCP@main/README.md
10. Epic, Blueprint classes: https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-class-assets-in-unreal-engine
11. Epic, level instancing: https://dev.epicgames.com/documentation/en-us/unreal-engine/level-instancing-in-unreal-engine
12. Frictional wiki, compound objects: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/compound_objects and combos: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/combo_editmode
13. Frictional wiki, HPL2 Model Editor: https://wiki.frictionalgames.com/page/HPL2/Tools/Model_Editor and HPL3 Model Editor: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/model_editor/main
14. Epic, UE 4.26 auto reimport: https://docs.unrealengine.com/4.26/Basics/AssetsAndPackages/AutoReImport
15. Frictional wiki, tips (Maya): https://oldwiki.frictionalgames.com/hpl3/community/hpl3_level_tips_and_tricks and Blender exporter: https://wiki.frictionalgames.com/page/HPL3/Blender_HPL3_export_plugin
16. Frictional wiki, HPL3 materials: https://oldwiki.frictionalgames.com/hpl3/engine/materials
17. intel_tex_2: https://docs.rs/crate/intel_tex_2/latest
18. Epic, Content Browser: https://dev.epicgames.com/documentation/en-us/unreal-engine/content-browser-in-unreal-engine
19. Frictional wiki, static object mode: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/staticobject_editmode
20. notify: https://docs.rs/crate/notify/latest
21. Epic, UE 4.27 material instances: https://docs.unrealengine.com/4.27/RenderingAndGraphics/Materials/MaterialInstances and their editor: https://docs.unrealengine.com/4.27/RenderingAndGraphics/Materials/MaterialInstances/Editor
22. Frictional wiki, HPL3 Material Editor: https://oldwiki.frictionalgames.com/hpl3/tools/materialeditor
23. Epic, GPU Lightmass: https://dev.epicgames.com/documentation/en-us/unreal-engine/gpu-lightmass-global-illumination-in-unreal-engine
24. Frictional wiki, indoor level performance: https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Indoor_Level_Performance
25. lightmapper: https://github.com/ands/lightmapper
26. xatlas: https://github.com/jpcy/xatlas
27. Epic, post process effects: https://dev.epicgames.com/documentation/en-us/unreal-engine/post-process-effects-in-unreal-engine
28. Epic, UE 4.26 post process effects: https://docs.unrealengine.com/4.26/RenderingAndGraphics/PostProcessEffects
29. Frictional wiki, exposure areas: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/exposurearea_editmode
30. Epic, UE 4.26 decal actor: https://docs.unrealengine.com/4.26/Basics/Actors/DecalActor
31. Frictional wiki, decal mode: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/decal_editmode and decals: https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/level_editor/decals
32. Bevy decal example: https://bevy.org/examples/3d-rendering/decal/
33. Epic, UE 4.27 Niagara overview: https://docs.unrealengine.com/4.27/RenderingAndGraphics/Niagara/Overview
34. Frictional wiki, HPL3 Particle Editor: https://oldwiki.frictionalgames.com/hpl3/tools/particleeditor
35. Epic, landscape: https://dev.epicgames.com/documentation/en-us/unreal-engine/landscape-outdoor-terrain-in-unreal-engine
36. Frictional wiki, HPL3 terrain: https://oldwiki.frictionalgames.com/hpl3/engine/terrain
37. terra: https://github.com/fintelia/terra ; bevy_terrain: https://github.com/kurtkuehnert/bevy_terrain ; bevy-clipmap: https://docs.rs/crate/bevy-clipmap/1.0.0/source/README.md
38. Epic, UE 4.26 foliage: https://docs.unrealengine.com/4.26/BuildingWorlds/Foliage and foliage mode: https://dev.epicgames.com/documentation/en-us/unreal-engine/foliage-mode-in-unreal-engine
39. Frictional, undergrowth: https://frictionalgames.com/2011-01-tech-feature-undergrowth/
40. bevy_skein: https://lib.rs/crates/bevy_skein
41. quake-map: https://crates.io/crates/quake-map
42. Effekseer: https://effekseer.github.io/en and its repository: https://github.com/effekseer/Effekseer
43. bevy_hanabi: https://github.com/djeedai/bevy_hanabi
