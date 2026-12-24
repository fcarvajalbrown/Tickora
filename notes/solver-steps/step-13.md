# Step 13: contact solver

Branch `overnight/solver-c`. Files: `contact_solver/`, its table, `tests/contact_solver.rs`, `tests/common/contact_reference.rs`. The module is written again from `contact_solver.c`, so every row of the table says `rewritten`.

## Two paths, because the C has two

`b3SolveContacts_Convex` is not the mesh path in lanes: it rounds in other places, so its bits differ. The hashes of steps 20 and 21 need both. A contact is convex when it has no `SIM_MESH_CONTACT` flag and is not in the overflow color; everything else takes the mesh path, as in the C. The lanes, AVX and NEON versions are not ported.

| | Convex (`convex.rs`) | Mesh and overflow (`mesh.rs`) |
| --- | --- | --- |
| Speed at a point | Nine products, one rounding | Crosses rounded, then the dot |
| Turned anchors | Rotation matrix with fused entries | `rotate_vector` |
| Normal push | Through stored rows (`mass * normal`, `inertia * cross`) | Impulse first, then mass and inertia |
| Inverse inertia, rolling mass | Upper half only, mirrored | All nine entries |
| Friction mass | One rounding a row | One rounding a product |
| Clamped length | One step longer | As it is |
| Order | Rolling, twist, friction | Twist, rolling, friction |
| Stiffer contact | When a body index is missing | When the contact has the static flag |

- **Groups of four.** The C handles convex contacts four at a time. If one of a group has rolling resistance, a stored rolling impulse of the others is cleared. `share_rolling` keeps that.
- **Separations** found in the relax pass are used again in the next push. The C checks a position counter, which `StepContext` does not have. Here every relax pass works them out again and a push uses the last ones. This is right as long as bodies move only between push and relax.

## What differed from the C, now corrected

- Friction and rolling caps are compared in 128 bits. The C does so only above `B3_IMPULSE_CAP_GATE`; below it the result is the same, so there is one path here.
- Restitution uses the inverse inertia in the current rotation, not the one from before the step.
- The approach speed is stored for every contact, and published with the impulses, only with hit events.
- The friction weight divides by the speculative distance instead of multiplying by its rounded inverse.
- Convex contacts no longer take the mesh path.

## Checked

- `tests/contact_solver.rs`, 25 tests. All of `test_restitution.c` with its tolerances and stored energy peaks, but without `WorkerParityTest` (threads) and `IterationsApiTest` (in `tests/world.rs`). `TestFrictionCapWrap` on hull and mesh, `TestOverflowColorPile`.
- **Bit for bit against the formulas:** `contact_reference.rs` is a second writing of the C formulas on plain integers. 500 random scenes of 6 contacts for each kind (convex, mesh, overflow) go through prepare, two rounds of warm start, push, move and relax, restitution with and without propagation, and store. Speeds are compared after every stage, impulses at the end. It proves that two readings of the C agree, not that a compiled fixed3d gives the same: **nothing was compared with the output of the C.**
- Caps at sizes whose square leaves 64 bits, and which points flag a hit.
- Debug and release tests, clippy with `-D warnings`, fmt, `port_box3d.py check` with 0 problems.
- All 20 wrong changes named `step 13` and `joint kinds: rolling mass is never set` are caught. The tool needs passing tests, so `every_build_gives_the_same_bits` was switched off in the working copy while it ran; nothing of that is committed. 16 of the 20 are caught by the comparison with the formulas.

## For the merge

- **`every_build_gives_the_same_bits` in `tests/upper_half.rs` fails, as expected.** On this branch alone: 78 ticks (76 before), lower box [-1, 32760, -1], upper box [636, 98267, 15]. `tests/joints.rs` did not change. The other steps change these numbers too, so renew them after the merge.
- One older wrong change, `joint kinds: rolling mass is never set`, had its text renewed because the line moved.

## For other steps

- **Steps 8, 18 and 10: capsules still sink.** 800 piles of 30 capsules (0.2 radius, 0.25 m half length, about 1.5 m apart in height, 600 ticks) on a floor 2 m thick: 28 capsules ended with the centre below 0.15 m, 49 with the old contact solver. Some fell right through. This step was not the only cause. The likely places are the capsule contact and the sweep in the world; neither was looked at. The exact scene named in `notes/solver-progress.md` could not be rebuilt with certainty, and body 23 did not sink in the one tried.
- **The upper box of the done check drifts further:** 636 steps, 9.7 mm, against 315 before. `a_box_dropped_on_a_box_comes_to_rest_and_sleeps` allows 655. Look again after step 18; if it passes 655 that test fails.
- **Step 10, `solver/solve.rs`, not needed for the results:** `apply_restitution` could take the body sims, as the C does. `SolverBody` now carries the local inverse inertia and rotation for it, 104 bytes a body. `prepare_contacts` no longer changes the contacts, so it could take `&[Contact]`. The order of its stages was compared with `solver.c` and is the same.
- Calls to nine functions of `body/` and `solver/` in the new tests are written with the module name, as in step 11, because their tables belong to step 10: `body_get_contact_data`, `body_get_min_extent`, `body_get_gravity_scale`, `body_get_safety_factor`, `body_get_world_center`, `body_set_linear_velocity`, `get_body_full_id`, `get_body_sim`, `make_soft`.

## Not checked

- Linux, the full workspace tests, frame time, and the wrong changes of the other steps.
- The C asserts that anchors in the convex path are within 32,768 m of the body and clamps them there. Not ported.

## Next step

Step 13 is done. The next step of this lane starts from this branch.
