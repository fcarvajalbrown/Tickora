# Step 12: contacts, sets, islands and colours

Modules: `contact` except its mesh files, `solver_set`, `island`, `constraint_graph`. Every function was read beside its C counterpart in `fixed3d` (`contact.c`, the collide part of `physics_world.c`, `solver_set.c`, `island.c`, `constraint_graph.c`). No row of these files is `unchecked` any more; the rows of `mesh_cache`, `mesh_contact` and `mesh_cull` belong to step 19 and are untouched. No C was run.

## What differed from the C

- **Recycling without early points.** A contact whose shapes do not both allow early (speculative) points was still recycled. An empty one may be closer than the recycling allows, so the C never recycles it.
- **A refused contact** (the pre-solve callback says no) kept its cache, so the next steps recycled the empty contact and the caller was not asked again. The cache is now dropped.
- **A recycled contact** set the approach speed of its points to zero. The C leaves it.
- **`contact_get_data`** was missing. It gives the ids, shapes and manifolds of one contact.
- **`contact_is_valid`** now also refuses the id of another world.
- **`validate_island`** walked every list in release builds too, where it checks nothing. It now returns at once there.
- **No more copies of shapes.** `update_contact` cloned both shapes for each contact and tick. Two convex shapes are now only borrowed. For a level mesh or height field the shape is taken out of the world during the call and put back, so its data is no longer copied; the other shape is still cloned.

`solver_set`, `constraint_graph` and the island code were already as the C, apart from `validate_island`.

Not as the C, on purpose: compounds, threads and the profile are absent. The `flip` argument of `update_convex_contact` is always false until step 39 brings compounds back.

Status worked out as in step 9; run on the tables of step 9, the same script gives that step's results:

| Table | same | retyped | rewritten |
| --- | --- | --- | --- |
| `contact`, without the mesh files | 15 | 3 | 11 |
| `solver_set` | 3 | 1 | 3 |
| `island` | 14 | 0 | 1 |
| `constraint_graph` | 5 | 0 | 2 |

Most functions have an empty test cell, because the tests reach them through the world and not by name.

## What is checked

`tests/contact.rs`, 36 tests, of which one is ignored:

- From `test_world.c`: `TestContactEvents`, `TestHitEvents`, `RecycledSphereApproachTest` (ignored, see below), `PreSolveRejectRecycleTest`, `SpeculativeOffRecycleTest`, `ZeroTimeStepCollisionTest`. `EnableContactRecyclingTest`, `TestMassDataInvalidatesContactCache` and the sleep scenes of `test_body.c` are in `tests/body.rs` since step 10. None of these stores a number beyond its limits.
- Recycling: how far and how much a body may move and turn, for touching and empty contacts; small moves adding up; the recycled gap against a freshly built contact, within 0.5 mm; fast bodies; permission of both bodies.
- Contacts: pushes kept by feature, anchors from both centres of mass, mixed surfaces, moving surfaces, order of the shapes, ids and generations, events.
- Sets, islands and colours: colours for loose and fixed pairs, overflow, sleeping and waking with overflow, empty contacts between sleepers, merging sets, splitting and merging islands.
- `check_world` in that file is `b3ValidateContacts` without its triangle cache part, plus own checks: no body twice in a colour, colour marks exact, islands equal to the groups that touching contacts and linked joints form. It runs in release too. Most scenes run it after every tick; the busy scene does so for three random scenes of 400 ticks with joints, removals, type changes and forced sleep, and compares two runs of each.

## What is not checked

- **`a_slow_ball_does_not_sink_in_through_a_kept_empty_contact` is ignored.** It fails until step 18, see below.
- Linux, the full workspace tests, and any number against a run of the C.
- Mesh contacts only as far as one box mesh touching each loose shape, and a cube in the corner of a room.

## Wrong changes

41 wrong changes named `step 12: ` are in `tests/mutations.json`. They ran against `tests/contact.rs` alone, in a copy of the crate without the other test files, because `tests/pushes.rs` fails. The first run had 42 and caught 35. Of the seven missed, one changed nothing, since a static body has no extent, and was taken out. Four tests were widened and two added; the other six were run again and are caught. The 35 were not run again after that.

## Test runs

The whole of `tickora-solver` on Windows, debug and release; clippy with `-D warnings`, formatting and `port_box3d.py check` are clean. `tests/contact.rs` passes in both. Two tests of other steps fail, both explained below: `a_body_without_usable_inertia_moves_but_does_not_turn` in `tests/pushes.rs`, in both builds, as before this step, and `long_swarms_have_the_right_pairs` in `tests/tree.rs`, in release only, new with this step.

The exact numbers in `tests/upper_half.rs` and `tests/joints.rs` did not change.

## Changes other steps need

- **Step 18, `manifold/spheres.rs`:** `collide_spheres` and `collide_capsule_and_sphere` give up when the shapes do not touch. The C gives a point up to `speculative_distance()` away and compares in 128 bits. Until then a slow ball can sink into a round shape through a recycled empty contact. Afterwards take `#[ignore]` off the test named above; with a trial change of just that distance, since taken out, it passed in debug. The other round pairs were not compared here.
- **Step 9, `tests/tree.rs`:** `long_swarms_have_the_right_pairs` (release only) fails at its last line, which wants more than 20 pairs after the last tick. The pairs themselves are right at every tick, for all three seeds. Pieces without early points are no longer recycled, so the random scene runs differently, and seed `0xC0FFEE` without sleep ends with 12 pairs. Compare the largest number seen during the run instead of the last one.
- **Step 11, `world/validate.rs`:** `b3ValidateContacts` is missing; `collide` should call it after `validate_solver_sets`. `validate_solver_sets` walks all its lists in release too, where it checks nothing, several times a tick; start it with `if !cfg!(debug_assertions) { return; }`.
- **Step 19, `contact/mesh_contact.rs`:** use `shape_b.aabb` in place of `world.shapes[shape_b.id as usize].aabb`. Then `update_contact` can borrow both shapes of a mesh contact as it does for convex ones.
- **Step 6, `tests/pushes.rs`:** still fails as written in `step-10.md`.

## Next step

None for step 12 itself: its done check passes, but for the ignored test that waits for step 18. The merging agent changes the last line of `run_swarm` in `tests/tree.rs` as above, corrects `tests/pushes.rs`, and runs the solver tests once more.
