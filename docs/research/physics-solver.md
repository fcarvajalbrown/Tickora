# Which physics solver

Felipe asked for a wide web search before the solver is chosen, and for one rule: look at what is already written in any language, then at Rust frameworks, then decide whether to use, adapt or write our own. 64 searches went into this page.

## Decision

**Port `fixed3d` to safe Rust, in whole steps, instead of inventing our own solver.** `fixed3d` is Box3D, the 3D engine by the author of Box2D, with every float replaced by a 64-bit whole number [1]. It is MIT, so a port is allowed if the notice stays.

- It keeps the rule of ADR 0001: hashed state is fixed point. No new ADR is needed.
- It already has nearly every shape Felipe asked for: spheres, capsules, convex hulls, triangle meshes, height fields and compounds, plus the joints for doors, drawers and grabbing [1] [2].
- It is checked by its own 24 test suites and benchmarks, which a port can be compared against.
- Our prototype had only boxes, no joints, no level mesh and no protection for fast things, and was about ten times slower than the finished float engine.

**What would overturn this:** if the port cannot match the results of the C code on its own test scenes, or misses the time limits in `docs/design/physics.md` at step 8. The way out is then `box3d-rust` or `rapier3d`, and an ADR from Felipe.

## Are whole numbers really needed for exact replays?

**No, not strictly.** Box3D promises the same result on every platform with ordinary floats [3]. Its author gets there by avoiding fast-math, fused multiply-add and the system's trigonometry, at no noticeable cost [4]. Rapier has a switch for it [5], and Jolt does too, at about 8% of its speed [6].

Two things still speak for whole numbers here:

- The rest of Tickora's state is already fixed point, and ADR 0001 says so. A float solver would have to convert at every border and hash float bits.
- Frontier used four platforms for a strategy game and advised: floats can be used but need extreme care, so take the slower speed and use fixed point [7].

The `fixed3d` authors themselves say most people should use Box3D [1]. That advice is for games whose state is floats already.

## What exists

Licences, languages and last changes were read from the repositories. "Exact" means the same result on Windows and Linux.

| Engine | Language | Licence | Exact | Fits ADR 0001 | Verdict |
| --- | --- | --- | --- | --- | --- |
| `fixed3d` [1] | C | MIT | Yes, whole numbers | Yes, once ported to our number format or kept behind it | **Port** |
| Box3D [3] | C | MIT | Yes, floats | No | Reference for the port; its author still calls it alpha |
| Jolt [6] | C++ | MIT | Yes with a switch | No | The most proven in large games; keep as reference |
| Bullet [8] | C++ | zlib-like | Not promised | No | Someone tried it in fixed point: it blew up within seconds [9] |
| PhysX | C++ | BSD-3 | Not promised | No | Large; its Rust binding is archived |
| Newton Dynamics | C++ | zlib-like | Not checked | No | What Frictional's engines use [10]; a reference for feel, not for code |
| ReactPhysics3D [11] | C++ | zlib | Same compiler and machine only | No | No |
| `qu3e` | C++ | zlib | Not promised | No | Boxes only, archived |
| BEPUphysics 1, fixed point fork [12] | C# | Apache-2.0 upstream | Yes | Nearly | About four times slower than its float version, last changed in 2019 |
| `rapier3d` [5] | Rust | Apache-2.0 | Yes with a switch | No | First way out |
| `box3d-rust` [13] | Rust | MIT | Claims bit-exact with the C code | No | Second way out; also shows how the C code maps to Rust |
| Avian | Rust | MIT or Apache-2.0 | Partly, still being tested | No | Tied to the Bevy engine |
| `alice-physics` | Rust | AGPL-3.0 or commercial | Claims so | Nearly | The licence does not fit |

## What it costs

| | Compared with float Box3D |
| --- | --- |
| `fixed3d`, its whole benchmark suite | 2.2 times the time [1] |
| `fixed3d`, stacks of boxes | 2.9 to 3.2 times [1] |
| BEPUphysics 1 in fixed point, against its own float version | about 4 times [12] |
| Our prototype | about 10 times |

These are other people's machines, and scenes with thousands of bodies. A horror room has a few dozen. Our own numbers come at step 8.

**Sinking.** A small overlap at rest is normal, not a fault of ours. Box3D allows 0.5 cm [14] and Jolt 2 cm [15].

**Heavy on light** is hard for every solver of this kind. The usual help is more substeps, or keeping weights within about 16 to 1 [16].

## Risks of the port

- **Size.** The C sources are about 2 MB of text. Recording, several threads, wheels, very large worlds and the sample programs are left out.
- **Youth.** `fixed3d` is a small project started this year with few users. Box3D is alpha. We freeze one revision and take later fixes by hand.
- **Number format.** `fixed3d` uses 16 fraction bits, Tickora 32. The solver keeps 16 inside, or its results cannot be compared with the C code. Going in and out is exact in one direction and rounded in the other, so the rounded value is the one that is hashed.
- **Its maths library** is offered under MIT; its authors say other terms for their additions are under review [17]. We freeze a revision whose licence file says MIT and keep the notices.
- **No `unsafe`.** The workspace forbids it. `box3d-rust` keeps it to 46 lines, so it can be done.

## Sources

1. https://github.com/mas-bandwidth/fixed3d
2. https://box2d.org/documentation3d/md_collision.html and https://box2d.org/documentation3d/group__joint.html
3. https://box2d.org/posts/2026/06/announcing-box3d/
4. https://box2d.org/posts/2024/08/determinism/
5. https://rapier.rs/docs/user_guides/rust/determinism/
6. https://jrouwe.github.io/JoltPhysics/ ; the 8% was read in a mirror of its documentation
7. Bradley Pollard, Cross-Platform Determinism in Realms of Ruin, GDC 2024, slides: https://media.gdcvault.com/gdc2024/Slides/GDC+slide+presentations/Pollard_Bradley_CrossPlatformDeterminism+2024-03-26+09.34.19.pdf
8. https://github.com/bulletphysics/bullet3
9. https://discourse-urho3d.github.io/t/deterministic-fixed-update-physics/4182
10. https://en.wikipedia.org/wiki/Newton_Game_Dynamics
11. https://github.com/DanielChappuis/reactphysics3d
12. https://github.com/sam-vdp/bepuphysics1int and https://forum.bepuentertainment.com/viewtopic.php?p=14049
13. https://docs.rs/crate/box3d-rust/0.2.0
14. https://box2d.org/documentation3d/constants_8h_source.html
15. https://jrouwe.github.io/JoltPhysics/struct_physics_settings.html
16. https://www.pybullet.org/Bullet/phpBB3/viewtopic.php?p=5118 and https://www.havok.com/blog/how-havoks-constraint-solver-works-pgs-baumgarte/
17. https://github.com/mas-bandwidth/fixed
