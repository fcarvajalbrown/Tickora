# Step 9: tree, pairs and containers

Modules: `dynamic_tree`, `broad_phase`, `aabb`, `table`, `bitset`. Every function was read beside its C counterpart in `fixed3d`; no row is `unchecked` any more. No C was run.

## What differed from the C

- **Size checks.** `move_proxy_internal` and `enlarge_proxy` compared whole widths with the largest size. They now compare half widths, as `b3IsSizeBelowHuge`. Debug builds only.
- **`byte_count`** used the size of the Rust struct. It now uses the size of the C struct, 112 bytes, so it gives the C's number.
- **`grow_table`** lacked the check that no key is lost. Debug builds only.
- **On purpose not as the C:** a query box that covers the whole range of `Real` touches the empty node. The C then reads outside its proxy list; the port stopped with an index error. `query` now skips the empty node.

The rest was already the same: the empty box is the largest value turned inside out and is never measured, and new pairs are sorted by key before contacts are made.

The status of a row was worked out by comparing its text with `box3d-rust` before and after the import tool: `same` when equal, `retyped` when equal after conversion, else `rewritten`.

| Table | same | retyped | rewritten |
| --- | --- | --- | --- |
| `dynamic_tree` | 71 | 11 | 10 |
| `broad_phase` | 22 | 0 | 7 |
| `aabb` | 2 | 3 | 0 |
| `table` | 15 | 0 | 1 |
| `bitset` | 14 | 0 | 0 |

Most `rewritten` rows are not from this step: they are the byte layout of step 4 and the removal of compounds, threads and `overlap_v` in step 5.

## What is checked

`tests/tree.rs`, 33 tests in debug and 34 in release:

- `test_dynamic_tree.c`: all eight tests, with the same random boxes, seeds and counts. The compound part of the save test is left for step 39; a destroyed tree stands in for the tree that cannot be saved.
- `test_broad_phase.c`: both tests. The random swarm runs without and with sleep: the first seed for 120 ticks, as the C does by default, and in release also all three seeds for 400 ticks. The C's runs with 3 and 4 workers have no counterpart.
- `test_container.c`: the arrays of the C are `Vec` here, so one short test covers removing by swap and taking from the end. The other cases would only test the standard library.
- `test_table.c` and `TestBitSet` from `test_bitset.c`, which the row does not name.
- Own tests: byte layout of the empty node, growth and byte counts, near half first in casts, shortened and ended casts, partial rebuilds, refit, perimeter rounding, box rays at exact fractions, removal from a small set against a plain set, contact order, filters and sensors.

`every_build_gives_the_same_tree` holds four digests of tree bytes. The numbers come from this port and not from the C, which stores none; the test only shows that builds agree and that the shape of the tree does not change unnoticed.

The numbers in `tests/upper_half.rs` and `tests/joints.rs` did not change.

25 wrong changes named `step 9: ` are in `tests/mutations.json`. The first run caught 22. Three tests were added or widened, and the other three changes were run again and are caught. The 22 were not run again after that.

## What is not checked

- Linux: not run.
- The tree's shape against a run of the C.
- `TestBitMath` and the first lines of `test_table.c` test `core.rs`, which no step owns. All rows of `ported/core.csv` are still `unchecked`.
- The full workspace tests, and the wrong changes of other steps.

## Changes other steps need

- **Step 13:** the friction cap in `contact_solver/solve.rs` stops a debug build. In the swarm without sleep, seed 12345, tick 329, the cap is 892,540,986,174 raw steps and its square does not fit. With the compare done in 128 bits (tried and taken out again) all three seeds pass 400 ticks in debug. When this is fixed, take `#[cfg(not(debug_assertions))]` off `long_swarms_have_the_right_pairs` in `tests/tree.rs`.
- **Whoever merges:** `tests/tree.rs` calls functions of `body`, `shape`, `joint`, `world`, `hull` and `height_field` with the module in front, for example `body::body_set_type`. The table check does not count such calls, so the tables of the other steps stay as they are.

## Next step

None for step 9: its done check passes. After step 13 is merged, do the change named there under "Changes other steps need".
