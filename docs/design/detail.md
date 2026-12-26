# More detail: a million triangles in view

Felipe's decision: detail goes up as far as speed allows, with at least 30 frames a second at 1920x1080 on a GTX 1080. The target here is 1,000,000 triangles in view.

**State: steps 1 to 4 are written and have never been compiled.** Building was stopped because the computer ran short of memory. See "Next step".

## What limited detail

The note in `docs/research/bunker-comparison.md` that all GPU data is rebuilt every frame is no longer true. Before this work:

| Part | What happened |
| --- | --- |
| Still meshes | Kept on the graphics card after 30 frames, up to 512 MB (`renderer/pages.rs`) |
| Repeated meshes | Not shared. Every placement had its own copy in world space, without an index buffer: 144 bytes a triangle |
| A mesh that moves | Turned into world space on the processor and sent again every frame |
| Camera | Nothing was culled. `off_screen` only counts |
| Shadows | Each vertex was multiplied by the lamp's matrix on the processor, for each lamp, and sent again whenever that lamp moved. The lamp in the player's hand moves in most frames |

### Measured before

`crates/tickora-render/examples/detail_cost.rs`: rocks of 10,000 triangles, contact shadows, one moving and two still lamps, all with shadows, 1920x1080, release, RTX 3060, dx12, median of 120 frames, while other builds ran.

| Triangles | Rocks / meshes | Frame ms | Shadows on the processor ms | Sent each frame |
| --- | --- | --- | --- | --- |
| 30,000 | 3 / 1 | 4.48 | 1.39 | 1.4 MB |
| 250,000 | 25 / 10 | 17.55 | 9.67 | 11.4 MB |
| 1,000,000 | 100 / 10 | 64.81 | 50.51 | 45.8 MB |
| 1,000,000 | 100 / 100 | 65.75 | 40.66 | 45.8 MB |

In the two rows of a million the graphics card's own passes added up to 4.5 and 15.7 ms. That spread is noise or a changing clock, not explained. The processor's shadow work is the limit, not the triangles. No GTX 1080 has run any of this.

## What others do

- **HPL2** (Frictional's public Amnesia source) comes first. `VertexBufferOGL_VBO.cpp` keeps each mesh once, in local space, with an index buffer and `GL_STATIC_DRAW`. `Renderer.cpp`: `GetShadowCastersIterative` culls casters against the lamp's frustum, and `ShadowMapNeedsUpdate` keeps a shadow map while the lamp and its casters are unchanged. `LightSpot.cpp` tests a lamp's frustum against the camera's. `RenderList.cpp` sorts by program, texture and vertex buffer. It also uses occlusion queries. I found no instancing in the files read.
- **Bevy** draws entities with the same mesh and material as instances, and packs meshes into shared buffers (`MeshAllocator`).
- **Crates:** `treeculler` offers culling but, by its crates.io page, was last released about five years ago. Others found bring their own maths library.

## The chosen way

HPL2's way, plus instancing from Bevy.

1. A mesh is stored once, in local space, with its indices. Positions have their own stream, so shadow passes read 12 bytes a vertex.
2. Each placement is a 96-byte record read once per instance: three matrix rows, colour, material, bump. A moving mesh sends only its record.
3. The camera and each lamp get their own list. A placement goes in when its box can reach that frustum.
4. A lamp whose light cannot reach the picture draws no map.
5. A map is drawn again only when its lamp, its casters, its size or its bias changed.
6. Meshes are held weakly: when the game drops one, its room is given back in the next frame. So a mesh can settle after 2 frames, not 30.

**Why our own code:** the existing pages, blocks and streams already do the storing, and the culling is about 60 lines on our own `Mat4`. A crate would add a second maths library.

**Why not matrices in uniforms:** WARP drew every batch with the last batch's uniform (`docs/design/phase-8-shadows-specular.md`). The lamp's matrix therefore sits in each caster's instance record of 112 bytes. This also avoids new pipeline layouts, which matter to `docs/research/renderer-heap-corruption.md`; pipelines are still built under the same lock.

**Pictures:** world positions are now computed in 32 bits on the card, not in 64 on the processor. For meshes unscaled and turned by right angles the result should be equal; elsewhere the last bits can differ. Order inside a material changes when a mesh repeats, which matters only where two surfaces share a depth. The goldens must pass unchanged; this is not yet checked.

## Limits used

The device still asks for `downlevel_defaults`, so nothing here needs more than a GTX 1080.

| Limit | Allowed | Used |
| --- | --- | --- |
| Vertex buffers | 8 | 4 |
| Vertex attributes | 16 | 10 |
| Bytes a vertex or instance | 2,048 | 112 |
| Shadow lamps | 4, our own | 4 |

No optional feature, no indirect drawing, no compute.

## Instead of 25,000

The tests in `look/mod.rs` and `tests/dream.rs` stay at 25,000 until the new renderer is measured. Then:

- **Speed is the limit:** `detail_cost` and the game's `--measure` are run before a release and must stay under a time limit. Not in the ordinary tests, where other work on the computer would make them fail by chance.
- **A guard in the tests:** 1,000,000 triangles a view, to catch a mesh placed a thousand times by mistake.

The time limit on the RTX 3060 that stands for 33 ms on a GTX 1080 is not known: I found no triangle rates for the GTX 1080 I would trust.

## Steps

| Step | Work | Check | State |
| --- | --- | --- | --- |
| 1 | `sight.rs`: boxes, frustums, the reach of a lamp | Its four tests | Not compiled |
| 2 | `packed.rs`: local meshes and records | Its two tests | Not compiled |
| 3 | `geometry.rs`: one copy, instances, culling, kept shadows | Its five tests; `frame_cost` | Not compiled |
| 4 | Shaders and passes in `renderer.rs` and `ssao.rs` | All tests of the crate; `drawing` in the mine; every golden unchanged | Not compiled |
| 5 | Measure | `detail_cost` as in the table above; the mine before and after | Waits |
| 6 | Replace 25,000 | See above | Waits for 5 |

## Next step

Run `cargo fmt`, then `cargo test -p tickora-render`, and mend what does not compile. Then, in order:

1. `cargo clippy -p tickora-render --all-targets`.
2. `cargo test -p tickora-mine --test drawing`, `cargo test -p tickora-editor`.
3. All scenarios with their stored goldens.
4. `detail_cost` with `25 1`, `250 10`, `1000 10` and `1000 100`, with nothing else running. The old program is in `work/before/detail_cost.exe`.
5. `mine_shot` before (commit `8cde225`) and after, compared with `tools/shot_baseline`. No picture from before exists yet: that build ended with an error in `wgpu-profiler`, cause not looked into.
6. WARP and Linux, when the computer is free.

## Later, each for Felipe

- Draw the surfaces only where the first depth pass found them, so hidden pixels are not lit. It changes which of two surfaces at one depth wins.
- Simpler meshes with distance. HPL2 was not checked for this.
- Hide what stands behind walls, as HPL2 does with occlusion queries.
