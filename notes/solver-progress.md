# Solver progress

Read first, together with `docs/design/physics.md` (the numbered steps) and "Starting point for the port" in `docs/research/physics-solver.md`. Branch `overnight/solver`.

## Steps

| Step | Commit | Done check |
| --- | --- | --- |
| 1. Sources and import tool | `8042f8d` | `tests/tools/test_port_box3d.py`: 19 tests then, 26 now. `port_box3d.py verify` says both frozen sources are the same as recorded |
| 2. Numbers | `ffdccf5`, `00bc3eb` | `tests/numbers.rs`: 20 tests, 19 in release because one needs the debug checks |
| 3. Maths and inverse scale | `8f159c8` | `tests/maths.rs`: 25 tests then, 41 now |
| 4. Lower half | `3b7b9eb`, `3d072c5` | Compiles with no `f32`, no `unsafe`, no comment: `test_the_solver_has_no_comments_floats_or_unsafe_code`. All functions of its 14 modules are `unchecked` in `ported/`. `tests/lower_half.rs`: 15 tests |
| 5. Upper half | `a299b6e`, `bfbf2ac` | `tests/upper_half.rs`, `a_box_dropped_on_a_box_comes_to_rest_and_sleeps`: asleep after 76 ticks. 14 tests |
| 6. Joint kinds and inverse scale | `11c40d2`, `781e50a` | `tests/pushes.rs`, `a_push_gives_heavy_and_light_bodies_the_right_speed`: 1,000 kg and 0.1 kg are right to one step of `Real`. `tests/joints.rs`, `a_hinge_holds_a_swinging_body`: ten seconds of swinging, never 5 mm apart. 8 and 13 tests |
| 7. Distance, geometry | `af09abe`, `063b72a` | `tests/distance.rs` 21, `tests/geometry.rs` 24. The five stored results of the C match |
| 8. Hulls | `016dcb6` | `tests/hull.rs`: 46 |
| 9. Tree, pairs, containers | `ec7ffd2` | `tests/tree.rs`: 34 |
| 10. Bodies and the step | `fa62502`, `3af0d03` | `tests/body.rs`: 70 |
| 11. Queries, sensors, settings | `4eb24c8` | `tests/shape.rs` 37, `tests/world.rs` 32 (31 in release), `tests/query.rs` 42 |
| 12. Contacts, sets, islands, colours | `9431302` | `tests/contact.rs`: 36 |
| 13. Contact solver | `4ace48a` | `tests/contact_solver.rs`: 26 |
| 14. Level meshes | `d503ee1` | `tests/mesh.rs`: 48 |
| 15. Hinge, slider, joint frame | `c751d52`, `5f9a338` | `tests/joint_hinge.rs`: 27 |
| 16. Other joints | `1ae0ed6`, `8d36040` | `tests/joint_other.rs`: 38. The stored chain hashes match |
| 17. Height fields | `56868fb` | `tests/height_field.rs`: 28 |
| 18. Convex contacts | `4dfbe3d`, `b8457ec` | `tests/manifold.rs`: 37. Two stored results of the C match: fifty box contacts and the ball on a box |

What each of steps 7 to 18 corrected, left different on purpose and did not check is in `notes/solver-steps/step-<number>.md`.

## Steps 7 to 17 joined

Merges: `1539dff` (7, 8, 14), `e2aadfd` (9, 10, 12), `24a4b20` (11, 13, 17), `12ed6b7` (15, 16). Only `tests/mutations.json` had a conflict; it holds all changes of the four lanes, and every one of them finds its text once.

**Compared with stored results of the C, and equal in debug and release on Windows after the merge:** the five results of step 7 and the two chain hashes of `SphericalGeometryTest` (step 16, from the table of step 20). No other number of the C has been compared yet.

Changes the steps had asked for in files of others, each read beside the C:

- `body_disable` calls `validate_connectivity`, as `body.c` does.
- `body_is_valid`, `shape_is_valid` and `joint_is_valid` refuse an id of another world, as `contact_is_valid` already did.
- The ball joint keeps its turned anchors (`cachedAnchorA`, `cachedAnchorB`, `geometryGeneration`) and convex contacts keep their separations until `position_generation` moves, as in the C. No result changed.
- Convex anchors and their rows stop a debug build beyond 32,768 m and are clamped there in release (`b3StoreNarrow`).
- `update_contact` borrows both shapes of a mesh contact, so step 19 has nothing left to do for this.
- `events.rs` was read beside the event structs of `types.h`: the same fields. The C lists of body and joint events are plain slices here.
- `tests/pushes.rs` uses an inertia the C refuses; zero and negative ones now get the least inertia. `tests/tree.rs` compares the largest number of pairs during a run, and its long swarm runs in debug too.
- `port_box3d.py check` now counts calls written with the module name (`body::body_cast_ray(...)`). Nine more test cells were filled for that.

**The exact bits.** `every_build_gives_the_same_bits` in `tests/upper_half.rs` is now 78 ticks, lower box [-1, 32760, -1], upper box [636, 98267, 15], the same in debug and release, and the same as on the branch of step 13 alone. The cause is the convex path of `contact_solver/convex.rs`: with that path switched off, the old numbers came back to the last bit. `tests/joints.rs` did not change.

**Rows per status for steps 7 and 8:**

| Table | same | retyped | rewritten | all |
| --- | --- | --- | --- | --- |
| `distance` | 7 | 15 | 7 | 29 |
| `geometry` | 9 | 8 | 8 | 25 |
| `hull` | 55 | 21 | 69 | 145 |
| All | 71 | 44 | 84 | 199 |

42 % say `rewritten`, more than the third at which the first check of the port (after step 18) says stop and ask Felipe. `manifold` has 47 rows today, so these 84 are already more than a third of all three steps. Of the 84, 35 are storage and not arithmetic: 19 in `hull/builder_pool.rs` (lists by index instead of pointers), 14 in `hull/types.rs` and 2 in `geometry/types.rs` (byte layout and defaults).

## Review of steps 7 to 17

All four findings were real and are fixed.

- **Sleep and move events.** `body_set_awake(false)` stopped the program, or marked the event of another body, when the body had missed a step or the last step had no time. The event is now marked only when it carries the id of the body.
- **Time of impact in debug.** The check for parallel edges is gone; such edges give a separation of zero, as release already did. A second stop was found on the way: the root search rounds a time to just past the end, and `lerp` and `nlerp` refused it. In 200,000 pairs of boxes that turn until their sides are parallel, 173 stopped there after the first fix. Now none do, and debug gives the same results as release, which did not change from before the fix. `tests/distance.rs` keeps the first 20,000 of these pairs as one hash. It is our own number, not one of the C.
- **Faults no test noticed.** Tests now hold the 0.5 of the position term, the 2 on the turned way, and the last quarter before a slider's limit. The two ties matter and have tests too: of two equally tired islands the one with the larger id is split first, and a box as near to both halves of the tree goes into the second. The code already agreed with the C in all five places.
- **Statuses.** 111 rows were wrong: 28 said too little change, 83 too much. `port_box3d.py check` now compares them with the texts.

All 12 wrong changes named `steps 7 to 17 fixes` are caught. The tests for sleep and for time of impact were also seen to fail on the code before the fixes.

Not run after these fixes: the wrong changes of other steps, the full workspace tests, Linux, frame time. The results were not compared with a run of the C.

## First check of the port

Rows of `ported/` for steps 7, 8 and 18, without the 16 rows of the triangle files, which are `unchecked` until step 19:

| Table | same | retyped | rewritten | all |
| --- | --- | --- | --- | --- |
| `distance` | 7 | 15 | 7 | 29 |
| `geometry` | 9 | 8 | 8 | 25 |
| `hull` | 55 | 21 | 69 | 145 |
| `manifold`, convex | 6 | 10 | 19 | 35 |
| All | 77 | 54 | 103 | 234 |

**44 % say `rewritten`, over the limit of a third.** `docs/design/physics.md` says to stop here and ask Felipe about porting `fixed3d` from the C instead.

To read the number: `rewritten` means that the text differs from the Rust source it was imported from, not that it differs from the C. The convex contact rows were rewritten to follow the C. 35 of the 103 are storage and not arithmetic (see "Steps 7 to 17 joined"), and 50 have no C function of their own. The seven stored results of the C compared in these three steps all match. The C was run after this count; see "Compared with the C".

## Compared with the C

`tools/compare_box3d` runs the frozen C and the solver on the same seeded inputs and compares raw whole numbers. The C was built with gcc 16.2.0 on Windows, `-O2`, its SIMD code as it is by default; the solver in release.

| Suite | Cases a seed | Seeds | Differ |
| --- | --- | --- | --- |
| Distance, shape cast | 60,000 each | 1, 2 | 0 |
| Time of impact | 30,000 | 1, 2 | 0 |
| Hulls | 30,000 | 1, 2 | 0; 12 stop the C, see below |
| Convex contacts | 120,000 | 1, 2 | 0 |
| Triangle contacts | 60,000 | 1, 2, 3 | 0, after the corrections below |
| Making level meshes and height fields | 3,000 | 1, 2, 3 | 0 |
| Worlds of boxes, balls, capsules, mixed | 400 each | 1, 2, 3 | 0 |
| Worlds with joints, seven kinds and the filter | 2,000 | 1, 2, 3 | 0, before the speed limit was changed; see "Review of step 18" |
| Worlds on meshes, on height fields | 400 each | 1, 2, 3 | 0, after the corrections below |

Worlds are compared at every tick by a hash of all positions, rotations, speeds, spins and sleep, and by the values at the end.

**Differences found and corrected.** Before, 1,114 of 60,000 triangle cases differed, 19 of 50 worlds on meshes and 42 of 50 on height fields. All were in code taken from Rust that step 19 had still to compare:

- `build_triangle_and_capsule_edge_contact` and `collide_triangle_and_capsule` halved between the two points in another way than the C, which rounds differently by one step.
- `query_triangle_and_hull_edges` and the kept edge pair of `collide_triangle_and_hull` compared rounded products. They now use exact signs and `arc_crossing_axis`, as the C does.
- `compute_mesh_manifolds` sorted the triangles under a ball with another sort, so equally near triangles came in another order. `contact/closest_first.rs` is the sort of the C.
- Two sign tests, in `query_triangle_and_capsule_edges` and `collide_triangle_and_sphere`, were corrected by reading. No case notices them: with the old text the 60,000 triangle cases of seed 1 are equal too.

**Different on purpose.** 12 of 60,000 hull cases stop the C: ten never end and two crash. The solver gives no hull for them. The functions are named under the deliberate differences in `docs/research/physics-solver.md`.

**Capsule piles.** 800 piles of 30 capsules, 600 ticks, seeds 1 and 7, in both programs: every tick is equal, and no capsule on the floor ends with its centre below 0.15 m. 2,184 and 2,078 of 24,000 end below the floor beside it and are counted as rolled off; one that fell through and then left the area would be counted there too. The scene is `capsule-piles`.

**Limits.**

- Windows and gcc only. Nothing here ran on Linux.
- Not covered: rays, overlap queries, the mover, sensors, events, compounds, conveyor and per-triangle materials, changes to a body during a run, and worlds far from zero.
- With `--debug`, seed 1, quick counts: hull cases 811, 961, 1021, 2564 and 2601 stop the solver at a check of `create_cylinder` or `create_cone`. Three of them were run with the C's asserts and stop at the same check there. Joint worlds that fly apart stop debug builds too; "Review of step 18" has the counts.

`tests/box3d.rs` keeps 116 cases with the results of the C and needs no compiler.

## Review of step 18

All four findings were real and are fixed.

- **Change of type with a sleeping body at a joint.** `body_set_type` checked the solver sets while an earlier joint had already moved, and stopped a debug build. The first loop now calls `wake_solver_set` itself, without that check; the sets are still checked at the end. Two loops, as proposed, would have changed the order in which joints enter the graph, so the order of the C is kept.
- **Limits of speed and spin.** Above about 11.9 million m/s or radians a second the squares wrapped. The two tests of `integrate_positions` now compare in 128 bits (`is_faster_than`). This differs from the C on purpose; it is in `docs/research/physics-solver.md` and `notes/overnight-decisions.md`.
- **Four faults in `manifold/` no test noticed.** `tests/box3d.rs` has a case for each: 2991, 5363 and 30369 of seed 1, and 4554 of seed 101, because none of the 120,000 cases of seed 1 notices the third fault. `STORED` and `box3d_results.txt` now name the seed. The results of the 112 older cases did not change.
- **`mutation_check`** also hashes the `.txt` files under `src` and `tests`. All verdicts saved before are therefore run again.

**Joint worlds, 2,000 of each seed:**

| Seed | Debug stops, before | Debug stops, now | Release differs from the C | Of these, equal to a C whose limit cannot wrap |
| --- | --- | --- | --- | --- |
| 1 | 39 | 21 | 29 | 29 |
| 2 | 34 | 21 | 22 | 22 |
| 3 | 34 | 15 | 29 | 29 |
| 102 | 29 | 14 | 20 | 20 |

The 71 stops that are left are overflows elsewhere, in products, sums, dots and inverse products; they were not traced to their places. The other world suites, 400 each, are equal to the C for seeds 1 and 102.

The limit keeps the formula of the C: the speed is multiplied by a ratio rounded to 1/65536. Far above the limit that is coarse. 14 million m/s becomes 214 m/s, not 400, and a spin of 14 million radians a second becomes zero.

**Not changed:** `body_apply_linear_impulse` and `body_apply_linear_impulse_to_center` compare the square of the new speed in the old way, as the C does. An impulse that gives more than 11.9 million m/s still stops a debug build there.

The eight wrong changes named `step 18 fixes` are caught.

## Review of steps 1 to 3

All findings confirmed and fixed:

- `522bce4`: `linux-check.sh` finds the revision in the worktree it is called from and prints the hash.
- `79c940b`: exact tests for the maths, and `tools/mutation_check/mutation_check.py`, which catches 45 of 45 wrong changes in `crates/tickora-solver/tests/mutations.json`.
- `6cdd7d2`: tables for `real`, `wide` and `trig`, corrected rows, and `port_box3d.py check`, which prints 0 problems.

No fault was found in the ported code itself; the review changed tests, tables and tools only. `math_functions.csv` has 85 rows marked `rewritten`.

## Step 4: what was not a plain import

The modules are `id`, `id_pool`, `bitset`, `table`, `aabb`, `core`, `rapidhash`, `geometry`, `distance`, `hull`, `manifold`, `dynamic_tree`, `mesh` and `height_field`. `core` and `rapidhash` are not named in the plan, but the others need them. Written before steps 7 to 17; the triangle files of `manifold` and the small modules under "Open" are the only ones not yet compared with the C:

- **No SIMD.** `simd_scalar` is not imported. `find_hull_support_vertex` and `manifold/separating_axis.rs` are plain loops with the same tests as before. The hull no longer keeps a second copy of its points and normals, because `fixed3d` has none. Step 18 replaced `separating_axis.rs` with the edge test of `convex_manifold.c`.
- **Byte layouts** of hull, box hull, mesh, height field, tree and surface material follow the structs of `fixed3d`, with its version numbers: 8 bytes for a `Real`, its field order and its padding. Content hashes depend on them.
- **Hull builder lists** use indices; the pointers are gone. The order of the list is as in the C and has a test.
- **Height field text files** are written and read with whole-number arithmetic, nine decimals, as the C prints them.
- **Dropped:** the global length unit and stall limit, `is_double_precision`, `overlap_v` (the same as `overlap_aabb_v`, which step 5 uses in its place) and the crate-wide exports of the tree's byte helpers, which only the compound of step 39 needs.
- `TriangleFeature` is the one in `math_functions`; `manifold` exports it again.

## Step 5: what was not a plain import

The modules are those of the plan, and `name_cache` and `blocks`, which the others need. Nothing was compared with the C. The result was compared line by line with the raw output of the import tool; the differences are these:

- **Recording calls** are now dropped by `port_box3d.py` itself. The recording inside `world/query.rs` and `world/step.rs` was taken out by hand.
- **Contact solver.** `contact_solver/wide` is not imported. Convex contacts keep their own list for each colour, before the mesh contacts of that colour. Step 13 wrote `contact_solver/` again from the C.
- **Threads.** The worker count and every worker index are gone; `task_contexts[0]` is the only one. `blocks::for_each_block` keeps the block sizes that `b3ParallelFor` uses with one worker.
- **Compound** is gone from shapes, pairs, contacts, sensors and time of impact. `ShapeType::Compound` stays, so that the numbers of the other types do not move. Step 39 has to put these branches back.
- **Joint frame.** Everything but the wheel, which is left out. The kinds came with step 6.
- **Dropped:** debug drawing with its fields (`user_shape`, `draw_scale`, the debug callbacks), the length unit, `overlap_v` (`aabb_overlaps` is used), a second `modified_cross`, `load_name`.

## Step 6: what was not a plain import

- **Joint kinds:** distance, motor, parallel, prismatic, revolute, spherical, weld, first as the import tool gives them (`11c40d2`), then at the inverse scale (`781e50a`). `joint/wheel` is out.
- **Every crossing follows the C:** `inv_mul_*` where a push becomes a speed, `inv_reciprocal`, `matrix_of_inverse`, `invert2_across_scales`, `solve2_across_scales` and `solve3_across_scales` where an inverse is turned over, `scaled_*` where it stays one. The types leave no other way to compile.
- **New in `inverse.rs`:** `inverse_mass` (`b3InverseMass`: a huge mass gets the smallest inverse, never zero), `world_inverse_inertia` and `scaled_point_mass`, which the C writes out at each place, `inv_mul_vs`, `trace`.
- **Taken from the C while there:** a joint counts as locked when the sum of the inverse inertias has no diagonal, not when its determinant rounds to zero; a body turns when its inverse inertia has a positive diagonal entry; rolling mass is only computed with rolling resistance.

Seen while testing, not fixed:

- **A small light shape gets no inertia from its own shape.** The hull keeps its inertia for density 1, and for a 10 cm cube that rounds to zero. The body then gets the least inertia of 4 steps, as in the C, where the right value is 11, so such a cube turns almost three times too easily. Step 22 should work out the mass data of small props itself and give it with `body_set_mass_data`, as `add_weight` in `tests/common/scene.rs` does.
- **Turning a light body is coarse.** With the right inertia, one step of angular push turns a 0.1 kg, 10 cm cube by 0.09 radians a second. A motor asked for 0.5 gives 0.545. This follows from the size of one step, and the C stores a push in the same steps.
- **A light body on a long arm sags.** A 10 cm, 0.1 kg cube welded one metre away hangs 10 cm low. The tests use an arm as long as the box.
- **Limits, motors and springs of a slider do nothing when both bodies have locked rotation.** The C does this too (`prismatic_joint.c`, `fixedRotation`). Step 31 must not lock the rotation of a drawer.

## Review of steps 4 to 6

Both findings were real and are fixed.

- `5335b9e`: the time of impact search ends as in the C. The three `debug_assert!(false)` are gone, and it stops when the time bracket is one step wide (`rootStalled`). Debug runs of tilted boxes, balls and capsules stopped there. Release results do not change by it; a stalled search costs far fewer rounds (168 instead of 10,800 in the test).
- `5335b9e`, found on the way: `shape_distance` called two shapes overlapping when the square of a short search direction rounded to zero, for example a point 5 mm from the edge of a box, and then stopped a debug build. The C never takes that branch, so it is removed.
- `e24ea6e`: `joint/cap.rs` compares a push with its cap in 128 bits (`b3ImpulseOverCap2`, `b3ImpulseOverCap3`), used in the parallel joint and at the four places of the motor joint. The 200 random parallel joints were compared with the C in release again: 4 differ, 69 did before. With the other six kinds it is 19 of 1,400. The reviewer traced such cases to the least inertia of step 10; the 19 were not looked at one by one.
- Tests: `tests/distance.rs` (2), `tests/piles.rs` (4), 5 more in `tests/joints.rs`; 9 wrong changes named `steps 4 to 6 fixes`, all caught. A one-off run of 900 piles of 30 bodies in debug had no panic.

## Open

- **Step 20: capsules sink into the floor or fall through it.** Step 13 counted 28 in 800 piles of 30 capsules. Its scene was not kept. New scenes of the same size show none, in the solver or in the C, and both agree at every tick. The fault was never reproduced.
- **The upper box of the done check drifts** 636 steps (9.7 mm), 315 before the new contact solver. Step 18 did not change it. The test allows 655.
- **Step 22: hulls of small props.** A cube of 4 cm or less gets no hull, a 10 cm cube no inertia; the C has the same arithmetic. See `step-8.md`.
- **No step owns** `core`, `id`, `id_pool`, `rapidhash`, `name_cache` and `blocks`: 46 rows `unchecked`. The other `unchecked` rows are the triangle files of `manifold` (16, step 19) and the mesh files of `contact` (19, step 19).
- **No test reaches** the restart of `shape_distance` after a failed first step.
- **Never compared with a run of the C:** what "Compared with the C" lists as not covered.

## Checked on Windows

After the review of step 18: all tests of `tickora-solver` in debug (682 pass) and release (680 pass), none ignored; clippy with `-D warnings` for all targets in debug, formatting and `port_box3d.py check` (0 problems). `test_port_box3d.py`, `test_compare_box3d.py` and `test_mutation_check.py` pass. `compare_box3d` in quick mode: 0 differ, and one joint world, case 72, is equal only to the C whose limit cannot wrap. The eight wrong changes named `step 18 fixes` are caught.

Not run after these fixes: all other wrong changes, those of step 18 included, the full workspace tests, Linux, frame time.

## Checked on Linux

`tools/build/linux-check.sh` ran in WSL at `2850d54dae9cb07717696b725bbbbe35b79b4bf9`, after the fixes to steps 4 to 6: all tests of `tickora-solver` pass in debug and release, the two tests that hold exact bits included. Steps 7 to 18 have not run on Linux. The command: `bash tools/build/linux-check.sh HEAD test -p tickora-solver`, then the same with `--release`, only when `HITMAN3.exe` is not in `tasklist`.

## Commands

- Tests: `CARGO_TARGET_DIR=C:/Projects/Tickora/target/solver bash tools/build/gnu-env.sh cargo test -j 2 -p tickora-solver --offline`
- Tables: `python -I tools/port_box3d/port_box3d.py check`
- Comparison with the C, about ten seconds once built, `--full` for ten times the cases: `CARGO_TARGET_DIR=C:/Projects/Tickora/target/solver C:/Projects/Tickora/.venv/Scripts/python.exe -I tools/compare_box3d/compare_box3d.py`
- Wrong changes, resumes when run again, `--only <text>` for some of them: `bash tools/build/gnu-env.sh C:/Projects/Tickora/.venv/Scripts/python.exe -I tools/mutation_check/mutation_check.py crates/tickora-solver --copy C:/Projects/Tickora/target/mutation_check`

## Next step

Stop: the first check of the port is over its limit. Felipe decides whether to go on with this port or to port `fixed3d` from the C instead. If this port goes on, the next step is 19: the triangle files of `manifold` and the mesh files of `contact`, first action `collide_triangle_and_sphere` in `manifold/triangle.rs` beside `triangle_manifold.c`, with the triangle tests of `test_manifold.c`. The results of those files already equal the C in the cases of `tools/compare_box3d`; their rows stay `unchecked` until step 19 has read them all.
