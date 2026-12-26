# More detail: a million triangles in view

Felipe's decision: detail goes up as far as speed allows, with at least 30 frames a second at 1920x1080 on a GTX 1080. The target here is 1,000,000 triangles in view.

**State: steps 1 to 4, 7 and 8 are written and have never been compiled.** No build was allowed while Felipe plays. They were read line by line against wgpu 30.0.1. See "To build and measure".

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
2. Each placement is a 96-byte record read once per instance: three matrix rows, colour, material, bump. A moving mesh sends only its record. With the real surfaces joined (`docs/design/surfaces.md`) the record is 144 bytes, `PLACED_BYTES` in `renderer/packed.rs`, because the material in it grew from 16 to 64 bytes.
3. The camera and each lamp get their own list. A placement goes in when its box can reach that frustum.
4. A lamp whose light cannot reach the picture draws no map.
5. A map is drawn again only when its lamp, its casters, its size or its bias changed.
6. Meshes are held weakly: when the game drops one, its room is given back in the next frame. So a mesh can settle after 2 frames, not 30.

**Why our own code:** the existing pages, blocks and streams already do the storing, and the culling is about 60 lines on our own `Mat4`. A crate would add a second maths library.

**Why not matrices in uniforms:** WARP drew every batch with the last batch's uniform (`docs/design/phase-8-shadows-specular.md`). The lamp's matrix therefore sits in each caster's instance record of 112 bytes. This also avoids new pipeline layouts, which matter to `docs/research/renderer-heap-corruption.md`; pipelines are still built under the same lock.

**A lamp measures from itself.** Both matrices in a caster's record count from the lamp, worked out in 64 bits. Counted from the middle of the level, a wall 18 m away can lose about 7 steps of depth in 32 bits by arithmetic, more than the bias of 2, and shaded itself: the stored picture `lighting/shadow-gobo` lost its lit wall.

**Pictures:** world positions are now computed in 32 bits on the card, not in 64 on the processor. For meshes unscaled and turned by right angles the result should be equal; elsewhere the last bits can differ. Order inside a material changes when a mesh repeats, which matters only where two surfaces share a depth. The goldens must pass unchanged; this is not yet checked.

## Limits used

The device still asks for `downlevel_defaults`, so nothing here needs more than a GTX 1080.

| Limit | Allowed | Used |
| --- | --- | --- |
| Vertex buffers | 8 | 4 |
| Vertex attributes | 16 | 10, and 13 with the real surfaces |
| Bytes a vertex or instance | 2,048 | 112, and 144 with the real surfaces |
| Shadow lamps | 4, our own | 4 |

No optional feature, no indirect drawing, no compute.

## Instead of 25,000

The tests in `look/mod.rs` and `tests/dream.rs` stay at 25,000 until the new renderer is measured. Then:

- **Speed is the limit:** `detail_cost` and the game's `--measure` are run before a release and must stay under a time limit. Not in the ordinary tests, where other work on the computer would make them fail by chance.
- **A guard in the tests:** 1,000,000 triangles a view, to catch a mesh placed a thousand times by mistake. Frictional asks the same of SOMA's indoor levels at 1080p: 1.0 million triangles drawn, 1.5 million at most ([Indoor Level Performance](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Indoor_Level_Performance)). `FrameCost` now counts them: `triangles` and `shadow_triangles`.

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
| 7 | `Detailed` in `src/detail.rs`: simpler meshes with distance | Its four tests | Not compiled, used by no game yet |
| 8 | `MeshInstance::hides`: what is behind a wall is left out | Three tests in `sight.rs`, one in `frame_cost`: the picture stays equal | Not compiled, used by no game yet |

## Simpler meshes with distance

**What Frictional does.** The mesh and renderer files of HPL2 that I read hold no levels of detail. HPL3's outdoor guide describes distance culling instead: a thing smaller than a share of the picture fades out, and landmarks and lamps are exempt ([Outdoor Level Performance](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Outdoor_Level_Performance)). Two searches found nothing on simpler meshes in HPL3 beyond its terrain, so that stays unknown, not absent.

**How.** `Detailed::of(mesh)` makes up to five simpler meshes, each with about half the triangles of the one before, and stops when a step saves less than a quarter. `dress` gives a placement the simplest one whose error is at most 1 pixel at its distance. The same mesh then throws its shadow. Open borders never move, so neighbouring tiles still meet. It is called by the game; the renderer draws what it is given.

| Library | For | Against |
| --- | --- | --- |
| `meshopt` 0.7.0, the C++ original with a Rust wrapper | The most used by far, 1.6 million downloads | Everyone who builds Tickora compiles C++, and with our GNU toolchain it links the C++ runtime |
| `meshopt-pure` 1.3.0, a port to Rust | No dependencies, no unsafe code with `simd` off, which is how we use it | One release, two months old |
| `meshoptimizer-rs` 0.2.20, a port to Rust | Says its output is equal to the original's, byte for byte; 22 releases | Not read: its download failed here |
| Our own | None needed from outside | The original is thousands of lines and well tested |

Taken: `meshopt-pure`, called in one function, so changing it is small. Flat-shaded meshes, where each face has its own corners, will hardly get simpler: their seams are kept.

## Hiding what is behind walls

**What Frictional does.** HPL2 asks the graphics card in the same frame whether a box is visible (`CheckForVisibleObjectsAddToListAndRenderZ` in `Renderer.cpp`). In HPL3 every static object hides what is behind it, and a door does when `IsOccluder` is set.

**How.** `MeshInstance::hides` holds a box inside the mesh that is solid all through. It turns and moves with the mesh, so a door works by itself. What lies wholly behind the box, seen from the camera or from a lamp, is not drawn. The 32 largest boxes in the picture are used. A box closer than the near plane is ignored.

| Way | For | Against |
| --- | --- | --- |
| Boxes given by the game | Exact, same picture, no wait, works for lamps too | Two boxes side by side do not add up; long walls need one long box |
| Ask the graphics card, as HPL2 | Any shape, no work for the level maker | Waiting stalls the frame; not waiting shows things a frame late |
| A small depth picture on the processor | Boxes add up | Much more code; only nearly exact |

Taken: boxes. The mine gains little from it, since `tiles_shown_from` already leaves out tiles behind walls; levels from the editor gain most.

## Faults found by reading

Mended before any build:

1. A picture given up half way could leave a shadow map marked as drawn, and the next picture would show an old shadow.
2. Just outside a lamp's cone the shader can still read its map. The test for "does this lamp reach the picture" is now 5% wider.
3. `frame_cost` timed a shadow that a still lamp no longer draws. The test now moves the lamp.
4. A mesh with too few normals was packed out of step instead of being refused.

**A measuring trap:** a still lamp costs nothing after its first picture, so `effect_cost` and other still views now show less shadow time than a walk.

**The failed build of `wgpu-profiler`** was no fault in code. `rustc.exe` ended with `0xc0000142`, STATUS_DLL_INIT_FAILED: Windows could not start the process. The same crate had built 12 minutes before in the same folder. It happened as the computer ran out of memory, which is the likely cause, not a proven one. Building again should pass.

## To build and measure

In this order, with nothing else running:

1. `cargo fmt`, then `cargo test -p tickora-render`. It fetches `meshopt-pure`; its lines in `Cargo.lock` were written by hand.
2. `cargo clippy -p tickora-render --all-targets`.
3. `cargo test -p tickora-mine --test drawing`, then `cargo test -p tickora-editor -p tickora-app`.
4. All scenarios with their stored goldens, unchanged.
5. `mine_shot` before (commit `8cde225`) and after, compared with `tools/shot_baseline`. No picture from before exists yet.
6. `detail_cost` with `25 1`, `250 10`, `1000 10`, `1000 100`, then `1000 10 120 walk simpler`. The program from before is `work/before/detail_cost.exe`.
7. The mine with `--headless --measure 8`, before and after.
8. Step 6: replace 25,000.
9. WARP and Linux.

Then use `Detailed` and `hides` in a game: the gallery's own near and far meshes in `look/gallery.rs`, and walls and doors of editor levels.

## Later, for Felipe

- Draw the surfaces only where the first depth pass found them, so hidden pixels are not lit. It changes which of two surfaces at one depth wins.
- Fade out small things far away, as HPL3 does.
