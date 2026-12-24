# Step 14: level meshes

Files: `src/mesh/`, `ported/mesh.csv`, `tests/mesh.rs`, and the wrong changes named `step 14: ` in `tests/mutations.json`. Every function of the module was read beside its counterpart in `mesh.c`, and no row is `unchecked` any more: 37 `same`, 7 `retyped`, 28 `rewritten`.

## What differed from the C and is corrected

- **Triangles without area.** The smallest area rounded to zero, so the filter never fired. It is now one step of `Real`, as in the C. Triangles closed by welding were kept in the tree.
- **The list of flat triangles** is filled while they are counted, as in the C, and not by a second pass with its own limit.
- **Mirrored scales.** Whether a scale turns the triangles around is read from its signs. The product of three small scales is zero, and rays, casts, the mover, queries and `get_mesh_triangle` then took the wrong side.
- **`is_valid_mesh`** walks the tree and checks that every box holds what is below it (`b3IsConsistent`).

Building the tree, the split rules, welding, marking edges, the built-in meshes and the byte layout were already the same as in the C.

## Different on purpose

- `is_valid_mesh` always walks the tree; the C does it only with validation on. It answers no for a bad index, a triangle range outside the mesh or a node that leads back to itself, where the C asserts or runs on. It is called only from debug checks when a shape is made. `create_mesh` also checks its own tree in debug builds.
- `create_mesh` gives no mesh when an index names no vertex or materials are missing. The C only asserts the first and does not check the second.
- The count of triangles on one edge stops at 65,535 instead of starting again from zero.
- `b3IsNonDegenerate`, a check the C runs only with validation on, is not ported. Its area test compares with a square that rounds to zero.
- Vertices with a stride are given as bytes (`vertex_bytes`), without the pointer of the C.

## Checked on Windows

- `tests/mesh.rs`, 48 tests: all of `test_mesh.c` except the capsules (they are in `tests/distance.rs` since step 7), the three mesh tests of `test_mover.c` that need no world, and `HashMeshes` from `test_hash.c`.
- `test_mesh.c` stores no result for a mesh, so nothing here is compared with the C bit by bit. The seven hashes in `every_build_makes_the_same_meshes` are our own; they only show that every build gives the same bytes. The first real comparison is the mesh drop of step 21.
- Rays, casts and overlaps through the tree agree with trying every triangle on its own, on the seven built-in meshes, some of them mirrored or stretched: 8,400 rays with equal fractions, 2,800 casts within 0.0005 of the path, 6,300 overlaps.
- All tests of `tickora-solver` in debug and release, clippy with `-D warnings`, formatting and `port_box3d.py check` (0 problems).
- 20 wrong changes named `step 14: `, all caught. The first run missed three. Two were gaps, and each got a new test. The third changed nothing, because the build already leaves the triangles in the order of the tree, and was replaced.

## Not covered

- Linux, the full workspace tests, `test_port_box3d.py` and the older wrong changes were not run.
- The world tests of `test_mover.c` with mesh materials need step 11 and were not ported.
- The limit of 256 waiting nodes in the tree has no test; no mesh tried comes near it.
- **A thin shape just above a flat, level triangle does not overlap it.** `overlap_mesh` allows 0.5 mm of gap, but the box of the query has to touch the box of the triangle first, and that box has no thickness. A single point one step above the floor already gives no. The C has the same order of tests.

## For other steps and the merge

- The numbers in `every_build_gives_the_same_bits` and `every_build_swings_a_hinge_to_the_same_bits` did not change with this step.
- **Step 19:** `get_mesh_triangle` now swaps corners and edge marks for small mirrored scales too.
- **Step 23:** `create_mesh` returns nothing for a bad index, but it does not say which. The level build has to name the part itself.

## Next step

None for step 14. Step 19 needs steps 14 and 18.
