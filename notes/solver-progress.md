# Solver progress

Read first, together with `docs/design/physics.md` (the numbered steps) and "Starting point for the port" in `docs/research/physics-solver.md`. Branch `overnight/solver`.

## Steps

| Step | Commit | Done check |
| --- | --- | --- |
| 1. Sources and import tool | `8042f8d` | `tests/tools/test_port_box3d.py`: 19 tests then, 24 now. `port_box3d.py verify` says both frozen sources are the same as recorded |
| 2. Numbers | `ffdccf5`, `00bc3eb` | `tests/numbers.rs`: 20 tests, 19 in release because one needs the debug checks |
| 3. Maths and inverse scale | `8f159c8` | `tests/maths.rs`: 25 tests then, 40 now |
| 4. Lower half | `3b7b9eb`, `3d072c5` | Compiles with no `f32`, no `unsafe`, no comment: `test_the_solver_has_no_comments_floats_or_unsafe_code`. All functions of its 14 modules are `unchecked` in `ported/`. `tests/lower_half.rs`: 15 tests |
| 5. Upper half | `a299b6e`, `bfbf2ac` | `tests/upper_half.rs`, `a_box_dropped_on_a_box_comes_to_rest_and_sleeps`: asleep after 76 ticks. 14 tests |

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
- **Joint frame.** The data, `create_` functions and separations of all kinds but the wheel are in. `joint/solve.rs` stops with a panic on any kind but the filter joint, because the kinds come with step 6. Step 6 also has to bring back `joint_get_constraint_force`, `joint_get_constraint_torque` and `with_joint_sim_mut` in `joint/api.rs`, which call the kinds.
- **Dropped:** debug drawing with its fields (`user_shape`, `draw_scale`, the debug callbacks), the length unit, `overlap_v` (`aabb_overlaps` is used), a second `modified_cross`, `load_name`.

Seen while testing, not fixed:

- Inverse mass and inertia are still `Real` with 16 bits. That is step 6. A cube of 1,000 kg loses 0.8% of each push.
- In the done check the upper box ends 5 mm to the side (333 of 65,536 parts of a metre) and the lower one 0.4 mm. Look again after steps 6 and 13. The bits are held in `every_build_gives_the_same_bits`; every step that changes the arithmetic has to renew them.
- `update_contact` clones both shapes for every contact and tick, and a mesh shape owns its data, so a big level mesh is copied each time. Steps 12 and 19 should borrow it or share it.

## Checked on Windows

Debug and release tests, formatting and lints of `tickora-solver`, and the Python tests of the three tools above. For step 4: the same crate checks and `test_port_box3d.py`; of the wrong changes, only the 15 named `lower half`, all caught. The full workspace tests were not run for the review fixes. For step 5: the same crate checks in debug and release, `test_port_box3d.py`, and the 9 wrong changes named `upper half`, all caught.

## Not checked

- **Linux: no record that it was ever run for steps 1 to 3, and it was not run for the review fixes, step 4 or step 5**, because a game was open on the PC. When `HITMAN3.exe` is not in `tasklist`: `bash tools/build/linux-check.sh HEAD test -p tickora-solver`, then the same with `--release`. Write the hash it prints here.
- `linux-check.sh` was tested with a stand-in for `wsl`, not in WSL.

## Commands

- Tests: `CARGO_TARGET_DIR=C:/Projects/Tickora/target/solver bash tools/build/gnu-env.sh cargo test -j 2 -p tickora-solver --offline`
- Tables: `python -I tools/port_box3d/port_box3d.py check`
- Wrong changes, about 10 to 15 minutes, resumes when run again: `bash tools/build/gnu-env.sh C:/Projects/Tickora/.venv/Scripts/python.exe -I tools/mutation_check/mutation_check.py crates/tickora-solver --copy C:/Projects/Tickora/target/mutation_check`

## Next step

Step 6 of `docs/design/physics.md`:

1. `python -I tools/port_box3d/port_box3d.py import joint/distance joint/motor joint/parallel joint/prismatic joint/revolute joint/spherical joint/weld --reference C:/Projects/Tickora/work/reference`. Leave `joint/wheel`, `joint/wheel_api` and `joint/draw` out. Add the modules to `joint/mod.rs`.
2. Put the dispatch of `joint/solve.rs` and the two constraint force functions of `joint/api.rs` back from the frozen source, without the wheel, and remove the `unimplemented!` arms.
3. Make it compile, then change inverse mass and inertia to `Inverse` and `InverseMatrix3` in `body/types.rs`, `body/mass.rs`, `solver/`, `contact_solver/` and `joint/`.
4. Renew the numbers in `every_build_gives_the_same_bits`.

Done when a 1,000 kg body and a 0.1 kg body gain the right speed from a push, and a hinge holds.
