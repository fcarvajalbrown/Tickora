# Solver progress

Read first, together with `docs/design/physics.md` (the numbered steps) and "Starting point for the port" in `docs/research/physics-solver.md`. Branch `overnight/solver`.

## Steps

| Step | Commit | Done check |
| --- | --- | --- |
| 1. Sources and import tool | `8042f8d` | `tests/tools/test_port_box3d.py`: 19 tests then, 24 now. `port_box3d.py verify` says both frozen sources are the same as recorded |
| 2. Numbers | `ffdccf5`, `00bc3eb` | `tests/numbers.rs`: 20 tests, 19 in release because one needs the debug checks |
| 3. Maths and inverse scale | `8f159c8` | `tests/maths.rs`: 25 tests then, 41 now |
| 4. Lower half | `3b7b9eb`, `3d072c5` | Compiles with no `f32`, no `unsafe`, no comment: `test_the_solver_has_no_comments_floats_or_unsafe_code`. All functions of its 14 modules are `unchecked` in `ported/`. `tests/lower_half.rs`: 15 tests |
| 5. Upper half | `a299b6e`, `bfbf2ac` | `tests/upper_half.rs`, `a_box_dropped_on_a_box_comes_to_rest_and_sleeps`: asleep after 76 ticks. 14 tests |
| 6. Joint kinds and inverse scale | `11c40d2`, `781e50a` | `tests/pushes.rs`, `a_push_gives_heavy_and_light_bodies_the_right_speed`: 1,000 kg and 0.1 kg are right to one step of `Real`. `tests/joints.rs`, `a_hinge_holds_a_swinging_body`: ten seconds of swinging, never 5 mm apart. 8 and 13 tests |

Review of steps 1 to 3, all findings confirmed and fixed:

- `522bce4`: `linux-check.sh` finds the revision in the worktree it is called from and prints the hash.
- `79c940b`: exact tests for the maths, and `tools/mutation_check/mutation_check.py`, which catches 45 of 45 wrong changes in `crates/tickora-solver/tests/mutations.json`.
- `6cdd7d2`: tables for `real`, `wide` and `trig`, corrected rows, and `port_box3d.py check`, which prints 0 problems.

No fault was found in the ported code itself; the review changed tests, tables and tools only. `math_functions.csv` has 73 rows marked `rewritten`.

## Step 4: what was not a plain import

The modules are `id`, `id_pool`, `bitset`, `table`, `aabb`, `core`, `rapidhash`, `geometry`, `distance`, `hull`, `manifold`, `dynamic_tree`, `mesh` and `height_field`. `core` and `rapidhash` are not named in the plan, but the others need them. The methods are still those of `box3d-rust`; nothing was compared with the C beyond this list:

- **No SIMD.** `simd_scalar` is not imported. `find_hull_support_vertex` and `manifold/separating_axis.rs` are plain loops with the same tests as before. The hull no longer keeps a second copy of its points and normals, because `fixed3d` has none. Step 8 still has to make the support search exact, and step 18 still replaces `separating_axis.rs` with the edge test of `convex_manifold.c`.
- **Byte layouts** of hull, box hull, mesh, height field, tree and surface material follow the structs of `fixed3d`, with its version numbers: 8 bytes for a `Real`, its field order and its padding. Content hashes depend on them.
- **Hull builder lists** use indices; the pointers are gone. The order of the list is as in the C and has a test.
- **Height field text files** are written and read with whole-number arithmetic, nine decimals, as the C prints them.
- **Dropped:** the global length unit and stall limit, `is_double_precision`, `overlap_v` (the same as `overlap_aabb_v`, which step 5 uses in its place) and the crate-wide exports of the tree's byte helpers, which only the compound of step 39 needs.
- `TriangleFeature` is the one in `math_functions`; `manifold` exports it again.

## Step 5: what was not a plain import

The modules are those of the plan, and `name_cache` and `blocks`, which the others need. Nothing was compared with the C. The result was compared line by line with the raw output of the import tool; the differences are these:

- **Recording calls** are now dropped by `port_box3d.py` itself. The recording inside `world/query.rs` and `world/step.rs` was taken out by hand.
- **Contact solver.** `contact_solver/wide` is not imported. Convex contacts keep their own list for each colour and go through the plain path (`prepare_contacts`, once `prepare_mesh_contacts`), before the mesh contacts of that colour. Step 13 still writes `contact_solver/` again from the C.
- **Threads.** The worker count and every worker index are gone; `task_contexts[0]` is the only one. `blocks::for_each_block` keeps the block sizes that `b3ParallelFor` uses with one worker.
- **Compound** is gone from shapes, pairs, contacts, sensors and time of impact. `ShapeType::Compound` stays, so that the numbers of the other types do not move. Step 39 has to put these branches back.
- **Joint frame.** Everything but the wheel, which is left out. The kinds came with step 6.
- **Dropped:** debug drawing with its fields (`user_shape`, `draw_scale`, the debug callbacks), the length unit, `overlap_v` (`aabb_overlaps` is used), a second `modified_cross`, `load_name`.

Seen while testing, not fixed:

- In the done check the upper box ends 5 mm to the side (315 of 65,536 parts of a metre after step 6, 333 before) and the lower one 0.4 mm. Step 6 did not cure it. Look again after step 13. The bits are held in `every_build_gives_the_same_bits`; every step that changes the arithmetic has to renew them.
- `update_contact` clones both shapes for every contact and tick, and a mesh shape owns its data, so a big level mesh is copied each time. Steps 12 and 19 should borrow it or share it.

## Step 6: what was not a plain import

- **Joint kinds:** distance, motor, parallel, prismatic, revolute, spherical, weld, first as the import tool gives them (`11c40d2`), then at the inverse scale (`781e50a`). `joint/wheel` is out. The functions are `unchecked`; steps 15 and 16 compare them with the C.
- **Every crossing follows the C:** `inv_mul_*` where a push becomes a speed, `inv_reciprocal`, `matrix_of_inverse`, `invert2_across_scales`, `solve2_across_scales` and `solve3_across_scales` where an inverse is turned over, `scaled_*` where it stays one. The types leave no other way to compile.
- **New in `inverse.rs`:** `inverse_mass` (`b3InverseMass`: a huge mass gets the smallest inverse, never zero), `world_inverse_inertia` and `scaled_point_mass`, which the C writes out at each place, `inv_mul_vs`, `trace`.
- **Taken from the C while there:** a joint counts as locked when the sum of the inverse inertias has no diagonal, not when its determinant rounds to zero; a body turns when its inverse inertia has a positive diagonal entry; rolling mass is only computed with rolling resistance.
- **Left for step 10:** the least inertia (`b3FloorInertia`), and the spin step, which still turns the inverse inertia over again each substep where the C reads the stored inertia.

Seen while testing, not fixed:

- **A small light shape gets no inertia from its own shape.** The hull keeps its inertia for density 1, and for a 10 cm cube that rounds to zero, so a 0.1 kg cube does not turn, and its joint limits, motors and angular locks do nothing. The C has the same rounding and then sets the least inertia of 4 steps, where the right value is 11, so such a cube would turn almost three times too easily. Step 10 has to add the least inertia. Step 22 should work out the mass data of small props itself and give it with `body_set_mass_data`, as `add_weight` in `tests/common/scene.rs` does.
- **Turning a light body is coarse.** With the right inertia, one step of angular push turns a 0.1 kg, 10 cm cube by 0.09 radians a second. A motor asked for 0.5 gives 0.545. This follows from the size of one step, and the C stores a push in the same steps.
- **A light body on a long arm sags.** A 10 cm, 0.1 kg cube welded one metre away hangs 10 cm low. The tests use an arm as long as the box.
- **Limits, motors and springs of a slider do nothing when both bodies have locked rotation.** The C does this too (`prismatic_joint.c`, `fixedRotation`). Step 31 must not lock the rotation of a drawer.

## Review of steps 4 to 6

Both findings were real and are fixed.

- `5335b9e`: the time of impact search ends as in the C. The three `debug_assert!(false)` are gone, and it stops when the time bracket is one step wide (`rootStalled`). Debug runs of tilted boxes, balls and capsules stopped there. Release results do not change by it; a stalled search costs far fewer rounds (168 instead of 10,800 in the test).
- `5335b9e`, found on the way: `shape_distance` called two shapes overlapping when the square of a short search direction rounded to zero, for example a point 5 mm from the edge of a box, and then stopped a debug build. The C never takes that branch, so it is removed.
- `e24ea6e`: `joint/cap.rs` compares a push with its cap in 128 bits (`b3ImpulseOverCap2`, `b3ImpulseOverCap3`), used in the parallel joint and at the four places of the motor joint. The 200 random parallel joints were compared with the C in release again: 4 differ, 69 did before. With the other six kinds it is 19 of 1,400. The reviewer traced such cases to the least inertia of step 10; the 19 were not looked at one by one.
- Tests: `tests/distance.rs` (2), `tests/piles.rs` (4), 5 more in `tests/joints.rs`; 9 wrong changes named `steps 4 to 6 fixes`, all caught. A one-off run of 900 piles of 30 bodies in debug had no panic.

Left for later steps:

- **Step 7:** `shape_distance` still lacks the flush of doubled points, the restart after a failed first step and the progress in 128 bits. In the 5 mm case it gives 358 steps, the C 349, the right value is 357. Its two `debug_assert!(backup.count != 0)` can still stop a debug build until the restart is in; the 900 piles never reached them.
- **Steps 8 and 13: a capsule can stay stuck inside the floor.** Seen in 2 of about 370 capsule piles, before and after these fixes. Fast capsules falling on others push them in, and one comes to rest with its centre 0.5 m below the top of a 2 m thick floor. To see it: 30 capsules (centres at 0.25 m on each side, radius 0.2), body `i` at x = 5898 * (i % 3), y = 0.6 m + 97646 * i, z = 5898 * (i % 2) in raw steps, turned 0.4 * (i % 5) about x, or about z when i / 2 is odd; 600 ticks; body 23. The C leaves none stuck in the same scene, but its pile falls differently, so that proves nothing yet.
- **Step 13:** friction and rolling caps in `contact_solver/solve.rs` still square in 64 bits. The C guards them with `B3_IMPULSE_CAP_GATE`.

## Checked on Windows

Debug and release tests, formatting and lints of `tickora-solver`, and the Python tests of the three tools above. For step 4: the same crate checks and `test_port_box3d.py`; of the wrong changes, only the 15 named `lower half`, all caught. The full workspace tests were not run for the review fixes. For step 5: the same crate checks in debug and release, `test_port_box3d.py`, and the 9 wrong changes named `upper half`, all caught. For step 6: the same crate checks in debug and release with the same bits, `test_port_box3d.py`, and the 15 wrong changes named `joint kinds`, all caught. The full workspace tests and the 69 older wrong changes were not run. For the fixes to steps 4 to 6: the same crate checks in debug and release, `port_box3d.py check`, `test_port_box3d.py`, and the 9 wrong changes named `steps 4 to 6 fixes`; the older wrong changes and the full workspace tests were not run.

## Checked on Linux

`tools/build/linux-check.sh` ran in WSL at `2850d54dae9cb07717696b725bbbbe35b79b4bf9`, after the fixes to steps 4 to 6: all tests of `tickora-solver` pass in debug and release, the two tests that hold exact bits included. This covers the code of steps 1 to 6 as it stands. The command: `bash tools/build/linux-check.sh HEAD test -p tickora-solver`, then the same with `--release`, only when `HITMAN3.exe` is not in `tasklist`.

## Commands

- Tests: `CARGO_TARGET_DIR=C:/Projects/Tickora/target/solver bash tools/build/gnu-env.sh cargo test -j 2 -p tickora-solver --offline`
- Tables: `python -I tools/port_box3d/port_box3d.py check`
- Wrong changes, about 10 to 15 minutes, resumes when run again: `bash tools/build/gnu-env.sh C:/Projects/Tickora/.venv/Scripts/python.exe -I tools/mutation_check/mutation_check.py crates/tickora-solver --copy C:/Projects/Tickora/target/mutation_check`

## Next step

Steps 7 to 17 of `docs/design/physics.md` can now run in parallel (group A). Each owns the files in its row.

First action of each: take its module's rows in `ported/`, lay every function beside the C, correct it and set its status. Step 10 begins with the least inertia in `body/mass.rs` (`update_inverse_inertia`), step 15 with `joint/revolute.rs`, and both should read "Step 6" above. Step 7 starts with `shape_distance`, in the order of "Review of steps 4 to 6". Any step that changes the arithmetic renews the numbers in `every_build_gives_the_same_bits` (`tests/upper_half.rs`) and `every_build_swings_a_hinge_to_the_same_bits` (`tests/joints.rs`). When agents work in parallel, those two tests are renewed by whoever merges.
