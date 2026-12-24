# Step 17: height fields

Branch `overnight/solver-c`. Files: `height_field/`, `ported/height_field.csv`, `tests/height_field.rs`, 17 wrong changes named `step 17`. Every function was read beside `height_field.c`. No row of the table is `unchecked` any more.

## What differed from the C, now corrected

The imported code was already close. No arithmetic changed.

- **A cast that misses** names triangle 0, as the zeroed result of the C does. It named -1.
- **Reading a text file** goes word by word like `fscanf`, not line by line, so the numbers may be spread over lines in any way.
- **Tidied, no change in results:** tests in the edge marks that could never be false, and variables nobody read.

## Not from the C, on purpose

- `query_height_field` stops when its caller returns false. The C ignores the answer here, though `b3QueryMesh` obeys it. Neither caller in the solver can tell: the triangle list of `contact/mesh_cache.rs` adds nothing once it is full, and the time of impact always returns true.
- `load_height_field` returns nothing when a count is below 2 or too large, and when a word cannot be read. It takes at most nine decimals and no exponent, which is all that `dump_height_data` writes. The C reads any `double`.
- `dump_height_data` writes material 0 when a definition has no materials. The C would read through a null pointer.
- `create_wave` and `create_grid` stay exactly as the C has them, because the wave pile of step 21 needs them.

## Checked

`tests/height_field.rs`, 28 tests:

- All 14 tests of `test_height_field.c` with their tolerances; the four on winding and back sides are one test here.
- 6,000 random fields with holes, both windings and uneven scales: a ray gives exactly the fraction of a test of every triangle; a ball and a box are within the 0.002 of the C test.
- Compressed heights, height step and box against whole-number arithmetic written in the test, 200 fields.
- Edge marks of 400 random fields against a calculation in `f64`, for both windings. Edges within 0.001 of a limit are left out.
- Queries, overlaps under a turned transform, and mover planes against a test of every triangle. Near-touching cases are left out of the last two.
- Byte layout, content hash, broken bytes, broken text files, materials, grids and waves.

These tests use our own `shape_cast`, `shape_distance` and `intersect_ray_triangle` for the test of every triangle, so they prove the walk over the grid, not those functions. **The C stores no exact results for height fields, and nothing was compared with the output of a compiled fixed3d.** The first such comparison is the wave pile of step 21.

- Tests in debug and release: all pass but `every_build_gives_the_same_bits`, see below. Clippy with `-D warnings`, fmt, `port_box3d.py check` with 0 problems.
- The 17 wrong changes named `step 17`: 16 were caught in the full run. The missed one, a text file of no cells, showed a weak test; the test was made stricter and the change was then caught in a run of its own. The other 16 were not run again after that. The tool needs passing tests, so `every_build_gives_the_same_bits` was switched off in the working copy while it ran; nothing of that is committed.

## Not checked

- Linux, the full workspace tests, frame time, and the wrong changes of the other steps.
- Fields so large or so far away that a sum leaves 64 bits.

## For the merge and for other steps

- **`every_build_gives_the_same_bits` in `tests/upper_half.rs` fails on this branch**, with the 78 ticks that step 13 already noted. Its scene has no height field. `tests/joints.rs` did not change.
- **Step 7:** `CastOutput::default()` has triangle -1, where the C starts every cast with zeros. Only the height field was changed here.
- **Step 7:** `tests/height_field.rs` calls `distance::shape_cast` with the module name, because its `test` cell is empty; fill it if step 7 gives no test. The same holds for `core::hash64_non_zero`.

## Next step

Step 17 is done. This lane has no step left before the merge; the merging agent renews the exact bits above.
