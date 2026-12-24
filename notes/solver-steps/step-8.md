# Step 8: hulls

Files: `src/hull/`, `ported/hull.csv`, `tests/hull.rs`, and the wrong changes named `step 8: ` in `tests/mutations.json`. Every function of the module was read beside its C counterpart, and no row is `unchecked` any more.

`hull/hull2d.rs` comes from `convex_manifold.c`, not `hull.c`. It is corrected here because the file lies in this folder.

## What differed from the C and is corrected

- `find_hull_support_vertex`, `find_hull_support_face`: products are compared in 128 bits, unrounded. The first of equal ones wins.
- `find_farthest_point_from_line`: compared in 128 bits by multiplying across, and none is found when both ends are the same point.
- `update_hull_bulk_properties`: the centre and the inertia are divided last. The old reciprocal of a big volume was zero, so a hull of 60 m had its centre at its first corner.
- `clone_and_transform_hull`: a mirrored scale is found from its signs. The product of three small scales was zero, and the copy came out inside out.
- The builder has the `failed` flag of the C: pools that are full, rings that do not close and a flipped face without a neighbour end the build with no hull.
- `create_complex_hull`: random points are cut to a step as in the C, not rounded. `create_complex_hull_seeded` is new.
- `hull_2d`, `weld_2d`, `simplify_hull_2d`: areas and distances in 128 bits. Simplifying to four or more points keeps the outermost point on each side and stops at four.

`HullDataView` and `as_hull_data` are gone; nothing used them.

## Different on purpose

- **A broken hull gives none instead of a crash.** Where the C only asserts that the edges fit together (`b3NewellPlane`, `b3HullBuilder_ConnectEdges`, `b3HullBuilder_ConnectFaces`, fewer than 3 horizon edges), the build fails here, in debug and release alike. Before this, 1,264 of 300,000 random thin clouds stopped the program. No hull of the C is lost by it as far as measured: with the asserts on (debug) and off (release) the same 71,371 clouds gave a hull.
- **Merging stops once the build has failed.** The C repeats the same failed merge for ever in `b3HullBuilder_MergeFaces`, seen with `tools/compare_box3d`; without the stop, the tests here run into the two minute limit.
- The checks of volume, area and radius that the C makes only with validation on are not asserted; the function already returns failure for them.
- `b3HullBuilder_IsConsistent` and `b3CheckConsistency`, debug checks in the C, are not ported. `is_valid_hull` checks the finished hull.
- The hull database is a list with shared pointers where the C has a hash map with counts. Removing works only while nothing but shapes holds the pointer.

## Checked on Windows

- `tests/hull.rs`, 46 tests: all of `test_hull.c` except `BoxOnBoxFaceManifoldOracleTest` (step 18), and the hull parts of `ShapeMassTest`, `ShapeAABBTest`, `RayCastOverlapConventionTest` and the ray at a box from `test_shape.c`. Their tolerances are those of the C.
- `test_hull.c` has no stored result apart from box on box, so nothing here is compared with the C bit by bit. The seven hashes in `every_build_makes_the_same_hulls` are our own; they only show that every build gives the same bits.
- 4 million random thin clouds in release without a crash or a hang, a one-off run. The test keeps 20,000.
- All tests of `tickora-solver` in debug and release, clippy with `-D warnings`, formatting, `port_box3d.py check` (0 problems) and `test_port_box3d.py`.
- 15 wrong changes named `step 8: `, all caught, one of them because it ran into the time limit.

## Not covered

- **Hulls of small props do not work, and the C has the same arithmetic.** Measured with `create_hull` and `create_cylinder`:

| Shape | Result |
| --- | --- |
| Cube of 4 cm or less | No hull |
| Cube of 5 cm | Volume 2 % low, centre 4 mm off on each axis |
| Cube of 10 cm | Volume 0.7 % high, inertia zero |
| Cube of 20 cm | Inertia 14 % low |
| Cylinder 6.6 cm wide, 12 cm high | Centre 3 mm off, inertia zero |
| Cylinder 2 cm wide, 10 cm high | No hull |

- In about 0.4 % of the hulls built from the random thin clouds, a point that was given lies more than 4.5 cm outside the finished hull. The clouds are up to 16 m wide and as thin as a few steps. Not looked at further.
- Three single checks on broken hulls can be switched off without a test noticing: that two edges are twins (`newell_plane`), that a face does not meet itself (`connect_faces`) and that an edge is not joined to itself (`connect_edges`). Only the check of the horizon and the stop after a failure have a wrong change that is caught.
- Linux was not run, nor were the full workspace tests or the older wrong changes, except the one that had to follow the code.

## For other steps and the merge

- The numbers in `every_build_gives_the_same_bits` and `every_build_swings_a_hinge_to_the_same_bits` did not change with this step.
- `lower half: hull support vertex is the nearest` in `tests/mutations.json` was adjusted to the new text and is caught.
- **Step 18:** `manifold/sat.rs` calls `simplify_hull_2d`, which now keeps the outermost points.
- **Step 22:** small props need their volume, centre and inertia worked out by our own crate, and those under 5 cm need another way to build the hull. Changing the sums in `update_hull_bulk_properties` would move the stored results of the scenes that use rounded hulls.

## Next step

None for step 8. Step 18 needs steps 7 and 8, and both are done.
