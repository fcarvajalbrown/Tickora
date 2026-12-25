# Step 10: bodies, definitions and the step

Modules: `body`, `types`, `events.rs`, `solver`. Every function was read beside its C counterpart in `fixed3d` (`body.c`, `body.h`, `solver.c`, `types.c`, the joint defaults and `b3MakeSoft`); no row is `unchecked` any more. The functions these call in other modules belong to their own steps and were not read here, nor were the event structs of `types.h`. No C was run.

## What differed from the C

- **Least inertia.** A body with mass now gets at least 4 raw steps of inertia on each axis (`b3FloorInertia`), from shapes and from given mass data. Before, a small light body got no inertia and could not turn.
- **Where the inertia lives.** It moved from `Body` to `BodySim`, as in the C, and is cleared when a body may not turn.
- **Spin step.** `integrate_velocities` turned the inverse inertia back into an inertia, which is coarse for heavy bodies. It now reads the stored inertia.
- **Gravity lost to an impact.** The part of the step after the impact is now multiplied last, in the order of the C, so a late impact no longer rounds it away.
- **Grown bounds.** `ENLARGE_BULLET_BOUNDS` is now set for every fast body, as in the C, and not only for bullets.
- **Overflow joints** no longer ask for a joint event; `b3SolveJoints_Overflow` does not.
- **Setting a speed** wakes a sleeping body with the world locked, as the C.
- **`StepContext.position_generation`** exists and goes up by one before each `integrate_positions`.
- **Finalizing** asserts that a body has an island, where the port skipped it.
- **Added, missing in the port:** `body_get_inverse_mass_precise`, `body_get_world_inverse_rotational_inertia_precise`, `body_get_rotation`, `body_get_closest_point`.

Not as the C, on purpose: `body_set_type` on a body with a height field unlocks the world before it returns, where the C leaves it locked; `b3Body_GetWorld` is absent, as there is no table of worlds; recording, threads, the profile and the stall log are absent, and the solver stages are plain loops in the same order.

Status worked out as in step 9:

| Table | same | retyped | rewritten |
| --- | --- | --- | --- |
| `body` | 58 | 33 | 23 |
| `types` | 17 | 10 | 4 |
| `solver` | 2 | 4 | 5 |

`events.rs` has no functions.

## What is checked

`tests/body.rs`, 70 tests:

- `test_body.c`: every test except `TimeOfImpactSphereBoxOracleTest`, which is step 7. The five sleep and transfer scenes run twice and must end the same; the C compares 1 with 4 workers and stores no number.
- `test_body_query.c`: the ray, cast, overlap, mover and mover sweep tests, but not the compound ones and not all of the file. From `test_world.c`: the bullet mark, sleep switch, recycling switch, sensor bullet, move event and mass data tests.
- Own tests: which bodies the sweep stops at, filters and callbacks in the sweep, sensors crossed in one step, exact lost gravity for six impact times, the stored inertia against a coarse inverse, turning momentum over 600 ticks, damping, speed limits, locks, waking, target transforms, type changes with a joint, joint events, points and directions, starting values of the definitions.

The turning momentum test allows 12 % drift, because the spin step damps; about 10 % was measured near the end.

The exact numbers in `tests/upper_half.rs` and `tests/joints.rs` did not change.

36 wrong changes named `step 10: ` are in `tests/mutations.json`. They ran against `tests/body.rs` alone, in a copy of the crate without the other test files, because the check wants a passing start and `tests/pushes.rs` fails. The first run caught 33. Two tests were widened and one added, and the other three were run again and are caught. The 33 were not run again after that.

## What is not checked

- `tests/pushes.rs::a_body_without_usable_inertia_moves_but_does_not_turn` fails. It is step 6's file and expects what this step changed; see below.
- Linux, the full workspace tests, and any number against a run of the C.
- `ENLARGE_BULLET_BOUNDS` on an ordinary body is tested as a mark; it has no other effect today.

## Changes other steps need

- **Step 6, `tests/pushes.rs`:** the failing test gives a zero and a negative tensor with mass 1000. Both now get the least inertia, as in the C. Give it a tensor the C refuses instead, for example every entry 1. `a_refused_inertia_moves_but_never_turns` in `tests/body.rs` already checks that case, so the old test can also go.
- **Step 11, `world/step.rs`:** the C counts a step only when its time is above 0, inside `b3Solve`; the port counts every step. `b3ValidateConnectivity` is missing in `world/validate.rs`; `body_disable` should call it once it exists.
- **Steps 13 and 16:** `position_generation` is there for `b3UpdateSphericalAnchors` and the contact solver. `solve.rs` calls `push_contacts` with bias and `solve_contacts` without; step 13 may change that call.

## Next step

None for step 10 itself. The merging agent corrects `tests/pushes.rs` as above and then runs the solver tests once more.
