# Step 7: distance and geometry

Files: `src/distance/`, `src/geometry/`, `ported/distance.csv`, `ported/geometry.csv`, `tests/distance.rs`, `tests/geometry.rs`, and the wrong changes named `step 7: ` in `tests/mutations.json`. Every function of both modules was read beside its C counterpart, and no row is `unchecked` any more.

## Stored results

All five hashes of the C match, in debug and release on Windows:

| C test | Test here | Hash |
| --- | --- | --- |
| `ProxySupportOracleTest` | `the_furthest_point_matches_the_stored_result` | `0x4c95c48c555a9369` |
| `GjkSphereBoxOracleTest` | `a_ball_beside_a_box_matches_the_stored_result` | `0xfcae1d0ac36fc733` |
| `GjkCapsuleCapsuleOracleTest` | `two_capsules_apart_match_the_stored_result` | `0x772f2ce5bb02c4a8` |
| `ShapeCastSphereOracleTest` | `moving_balls_match_the_stored_result` | `0x9d9b9e1c2c2f9d12` |
| `TimeOfImpactSphereBoxOracleTest` | `times_of_impact_match_the_stored_result` | `0x4dc971821b379a21` |

The point 5 mm from the edge of a box now gives 349 steps, the number noted for the C, where it gave 358.

## What differed from the C and is corrected

- `shape_distance`: progress is measured on the squared distance in 128 bits, a remembered simplex with doubled points is dropped, and a failed first step restarts from one point.
- `solve_simplex2`: the weights come from the sum of both parts and add up to exactly one. The old reciprocal was zero for edges over 256 m.
- `shape_cast`: the case of a shape that starts almost touching and may encroach was missing. It now closes the gap to half a slop, or misses when it slides or leaves.
- `ray_cast_sphere`, `ray_cast_capsule`: the quadratic of the unscaled ray in 128 bits. A capsule ray from far away first moves to a ball around the capsule. Both share `geometry/quadratic.rs`, which the C writes out twice.
- `compute_capsule_mass`: a capsule turns its inertia whenever it has a length, not only when the square of the length is above zero.
- `CastOutput::default()` has triangle 0, as `{ 0 }` in the C, and `shape_cast` sets -1 itself. So a ray that hits a ball, capsule or hull reports triangle 0, and a shape cast -1. This also changes what `ray_cast_hull` and the height field casts return, without a change in their files.

## Different on purpose

- `shape_distance` leaves out the C test for a squared search direction below zero. That square is negative only when it overflows 64 bits, for example an edge of 1 km with the point more than 12 m away, and the C then reports an overlap that is not there.
- `ShapeCastEncroachOddSlopRetainedTest` is not ported: it changes the global length unit, which is a constant here.

## Checked on Windows

- All tests of `tickora-solver` in debug and release, clippy with `-D warnings`, formatting, `port_box3d.py check` (0 problems) and `test_port_box3d.py`.
- 17 wrong changes named `step 7: `, all caught. Four were missed at first and their tests in `tests/geometry.rs` were made stricter; only those four were run again after that. The older wrong changes and the full workspace tests were not run.

## Not covered

- **The restart of `shape_distance` has no test.** No input was found that reaches it: 6 million random remembered triangles, tried in a copy of `solve_simplex3` in Python, never failed the first step. The first step can only fail on a remembered simplex, and the check of its size removes the flat ones first.
- The axes of `time_of_impact` for edges and faces have no stored result. `a_spinning_rod_meets_a_crossed_rod_and_a_box_from_either_side` holds them to the distance at the time of impact and to the same answer with the shapes swapped.
- The capsule piles of "Review of steps 4 to 6" (a capsule stuck in the floor) were not run again.
- The hull parts of `test_shape.c` belong to step 8, the mass of bodies in `test_body.c` to step 10.
- Linux was not run.

## For other steps and the merge

- The numbers in `every_build_gives_the_same_bits` and `every_build_swings_a_hinge_to_the_same_bits` did not change with this step alone.
- No file of another step has to change. The tables of `constants` and `hull` list no test for `linear_slop` and `compute_hull_mass`, so the tests here do not call them.

## Next step

None for step 7. Next in this lane is the following step of its list in `docs/design/physics.md`; `shape_distance`, `shape_cast` and `time_of_impact` can be taken as equal to the C.
