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

## Starting point for the port

**Recommendation: start from the Rust code of `box3d-rust` 0.4.1, not its newest version, and change it to match `fixed3d`.** Take the maths, the contact solver and every wide-number routine from `fixed3d`. `fixed3d` decides whenever the two differ.

Why: the structure is already solved in Rust, and structure is most of the code. The number work is a small part, but it is where the bugs are, and `fixed3d` has already found them.

Counts are lines without comments and blanks, for the parts we need: no recording, threads, SIMD files, wheels, debug drawing or demos. The C still includes SIMD paths inside a few files.

| | A. newest `box3d-rust`, new number type | B. `fixed3d` to Rust from nothing | C. `box3d-rust` 0.4.1 corrected against `fixed3d` |
| --- | --- | --- | --- |
| Rust to start from | 43,400 | 0; the C is 41,600 | 38,200 |
| Same algorithms as `fixed3d` | Least: newer mesh contacts, hull test and joints | Yes | Closer |
| Can be checked against `fixed3d` | Not for mesh contacts | Yes | Yes, once the differences below are replaced |
| Main danger | Retyped code compiles and is wrong | Ownership and world structure done again by hand | A missed difference |
| Dependency, `unsafe` | `rayon`; 3 files | none | none; 1 file, 13 lines |

- **It is not padding.** 65,000 lines without tests, recording and SIMD become 43,400 without comments and blanks, against 41,600 in C.
- **They match in names.** About 78% of the C code sits in functions with a Rust function of the same name. Much of the rest became methods or was split. The contact solver matches worst, 44%.
- **Real number work outside the contact solver:** 57 functions with wide arithmetic, about 10% of the C, and 30 more that only cross the inverse scale.
- **Floats in 0.4.1:** about 1,000 `f32`, 1,700 decimal literals (1,100 are `0.0`), 230 divisions, 30 square roots, 70 uses of the largest or infinite float, 57 of the smallest.

**A small test of our own** put one Rust chain through both ways.

- Segment distance, with only types and literals changed on top of the `fixed3d` style maths, gave the same bits as a hand port in 200,000 of 200,000 cases. On plain retyped maths, 171,483.
- The sphere ray, retyped the same way, called 78 of 200,000 short rays wrongly, and was up to 2 mm off on 3 m rays. The `fixed3d` method called none wrongly and was at most 0.02 mm off.
- A 16-bit inverse loses 0.8% of the speed change for a 1,000 kg body. The 40-bit one loses nothing visible.

So simple functions can be retyped, and the list below cannot.

### Where `fixed3d` changed the method

1. Inverse mass and inertia have 40 fraction bits. In Rust this is its own type, so the compiler finds every crossing.
2. Dot products, lengths and normals are summed in 128 bits and rounded once.
3. Matrix inverses and joint solves use 128 or 256 bits. Rust has no 256-bit integer, so we write a small one.
4. Sine, cosine and arctangent are whole-number versions.
5. Sphere and capsule rays solve the unscaled equation in 128 bits.
6. Closest-distance search drops doubled points, restarts after a failed first step, and measures progress in 128 bits. Time of impact accepts a stalled search.
7. Hull against hull keeps an older exact edge test. `box3d-rust` has Box3D's newer one, so this file is ported from the C.
8. Sign tests compare signs, never a product, because small products become zero.
9. Friction and joint limits compare squares in 128 bits above a gate.
10. "Unlimited" values are guarded before any sum or product, empty tree boxes included.
11. Very small bodies get a least inertia; very heavy ones never get inverse mass zero.

Where Tickora differs from `fixed3d` on purpose:

- **Move event of a body put to sleep.** The C keeps the place of the event after the list was emptied or filled again, and then writes to old memory or marks another body. `try_sleep_island` marks the event only when it is there and carries the id of the body.
- **Debug checks in time of impact.** The C stops a debug build when two edges end parallel, and when a rounded time falls just outside 0 to 1. Both happen with ordinary turning boxes. Here parallel edges give a separation of zero, which is what the release build works out, and `lerp` and `nlerp` take any time. Release results do not change.
- **Hulls that meet themselves.** On a few point clouds, about 1 in 5,000 of those in `tools/compare_box3d`, the C never ends or crashes while it merges faces. `b3HullBuilder_MergeFaces` repeats a merge that fails in `b3HullBuilder_ConnectFaces` for ever; the crashes are in `b3NewellPlane` and `b3HullBuilder_ConnectEdges`. Here such a cloud gives no hull.
- **Limits of speed and spin.** `b3IntegratePositionsTask` compares squares that no longer fit above about 11.9 million m/s or radians a second. They wrap, and the limit can then let the body through. `integrate_positions` compares them in 128 bits (`is_faster_than`). Nothing changes while the squares fit.

### Build order

Each step passes its own C tests, ported, before the next one starts.

| Step | Lines in 0.4.1 | What changes |
| --- | --- | --- |
| 1. Number types and maths | 2,200 | Ported from `fixed3d`: items 1 to 4 |
| 2. Containers and ids | 700 | Almost nothing |
| 3. Distance, sphere, capsule | 2,300 | Items 5 and 6 |
| 4. Hulls | 3,200 | Exact support search, bulk mass; remove the `unsafe` lists |
| 5. Convex contacts | 2,300 | Items 7 and 8 |
| 6. Tree and pairs | 2,300 | Item 10 |
| 7. World, bodies, shapes, islands, sleep | 11,400 | Mostly types; item 11 and the push and spin step |
| 8. Contact solver | 2,000 | Rewritten from the plain C path: items 1 and 9 |
| 9. Level mesh and its contacts | 4,400 | Item 8, mesh edges, sort order |
| 10. Joints | 5,000 | Item 3 and the limits of item 9; mover and pogo joints come from `fixed3d` if wanted |
| 11. Compounds, then height field | 800, 1,600 | Grid divisions and rounding down |

Steps 1 to 8 give falling and stacking boxes. Step 9 gives the level.

### Limits and traps

- **Range.** Values reach 140 trillion, but a squared limit wraps at about 11.9 million, and the guard starts at 4.2 million. Stopping 1,000 kg from 80 m/s is 80,000 in metres and 8 million in centimetres.
- **Units, for Felipe.** Recommended: metres inside the solver, because the checks and stored hashes of `fixed3d` use them. The price is that centimetres from `Fx` are rounded both ways, to steps of 0.0015 cm. The other choice is centimetres inside: finer, but closer to the guard and no longer comparable.
- **Overflow.** Rust stops on overflow in debug and wraps in release. Tests run with the check on; places that wrap on purpose say so in code.
- **Order.** The hash maps in 0.4.1 are only looked up, never walked, so they are safe. Mesh contacts against spheres sort by distance with an unstable sort, and equal distances are more common in fixed point. Use the sort from the C code there.
- **Global settings.** Length unit and stall limit are global in both. Make them constants.
- **Comments.** Both sources are full of them and ours has none, so the reasons above must live in tests and in this page.

### Risks

- The two sources follow different Box3D revisions. Freeze `fixed3d` at `044edcb` and list each difference before a module starts.
- 0.4.1 lacks later Box3D fixes, `a2e4816` among them. `fixed3d` has that one. The work against bumps at mesh seams is only in the newest `box3d-rust`; take it after the port passes.
- Nothing from either project was built or run here. A step-by-step check needs the C code built once to write out its results. Without that we have only its stored end hashes, which say that something is wrong but not where.
- Keep all copyright notices: Erin Catto, Lars Brubaker, Glenn Fiedler and Rowan Claude, and Mas Bandwidth.

### What would overturn this

Steps 1 to 5 are the trial. Change to B if more than about a third of the functions in steps 3 to 5 have to be rewritten instead of retyped, or if differences from the C code cannot be traced to a named function. Change to A only if we give up checking against `fixed3d`.
