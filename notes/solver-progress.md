# Solver progress

Read first, together with `docs/design/physics.md` (the numbered steps) and "Starting point for the port" in `docs/research/physics-solver.md`. Branch `overnight/solver`.

## Steps

| Step | Commit | Done check |
| --- | --- | --- |
| 1. Sources and import tool | `8042f8d` | `tests/tools/test_port_box3d.py`: 19 tests then, 23 now. `port_box3d.py verify` says both frozen sources are the same as recorded |
| 2. Numbers | `ffdccf5`, `00bc3eb` | `tests/numbers.rs`: 20 tests, 19 in release because one needs the debug checks |
| 3. Maths and inverse scale | `8f159c8` | `tests/maths.rs`: 25 tests then, 40 now |
| 4. Lower half | `3b7b9eb`, `3d072c5` | Compiles with no `f32`, no `unsafe`, no comment: `test_the_solver_has_no_comments_floats_or_unsafe_code`. All functions of its 14 modules are `unchecked` in `ported/`. `tests/lower_half.rs`: 15 tests |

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

## Checked on Windows

Debug and release tests, formatting and lints of `tickora-solver`, and the Python tests of the three tools above. For step 4: the same crate checks and `test_port_box3d.py`; of the wrong changes, only the 15 named `lower half`, all caught. The full workspace tests were not run for the review fixes.

## Not checked

- **Linux: no record that it was ever run for steps 1 to 3, and it was not run for the review fixes or step 4**, because a game was open on the PC. When `HITMAN3.exe` is not in `tasklist`: `bash tools/build/linux-check.sh HEAD test -p tickora-solver`, then the same with `--release`. Write the hash it prints here.
- `linux-check.sh` was tested with a stand-in for `wsl`, not in WSL.

## Commands

- Tests: `CARGO_TARGET_DIR=C:/Projects/Tickora/target/solver bash tools/build/gnu-env.sh cargo test -j 2 -p tickora-solver --offline`
- Tables: `python -I tools/port_box3d/port_box3d.py check`
- Wrong changes, about 10 to 15 minutes, resumes when run again: `bash tools/build/gnu-env.sh C:/Projects/Tickora/.venv/Scripts/python.exe -I tools/mutation_check/mutation_check.py crates/tickora-solver --copy C:/Projects/Tickora/target/mutation_check`

## Next step

Step 5 of `docs/design/physics.md`: run `python -I tools/port_box3d/port_box3d.py import body shape types world broad_phase contact solver solver_set island constraint_graph contact_solver sensor events --reference C:/Projects/Tickora/work/reference`, then the `joint` frame files one by one (`joint/types`, `joint/lifecycle` and so on, not the joint kinds). Leave `contact_solver/wide` out, and replace `overlap_v` with `overlap_aabb_v`. Add the modules to `crates/tickora-solver/src/lib.rs` and make them compile. Done when a box dropped on a box comes to rest and sleeps.
