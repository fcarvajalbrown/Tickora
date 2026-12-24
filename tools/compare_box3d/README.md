# compare_box3d

Runs the solver and the frozen C (`fixed3d`) on the same seeded inputs and names the first value that differs. Every value is a raw whole number, so equal means equal to the last bit.

```
python -I tools/compare_box3d/compare_box3d.py
python -I tools/compare_box3d/compare_box3d.py triangle world-mesh --full --seed 2
python -I tools/compare_box3d/compare_box3d.py world-field --case 16
python -I tools/compare_box3d/compare_box3d.py hull --case 3376 --asserts
python -I tools/compare_box3d/compare_box3d.py capsule-piles --count 800 --timeout 60
```

With no options it runs the quick counts of all suites except `capsule-piles`. `--help` lists the suites and options.

## What it needs

- The frozen C in `work/reference/fixed3d` of the main checkout. Its hash is checked against the record of `tools/port_box3d`. `--sources` gives another folder.
- A C compiler: `--cc`, else the `gcc` in `work/toolchain/w64devkit` of the main checkout, else one on the PATH.
- The Rust toolchain of the repository.

The C is built once into `target/compare_box3d/`. When the sources or the compiler are missing, it prints `NOT COMPARED` with the reason and leaves with code 2. Code 1 means a difference or a program that stopped, code 0 means all equal.

It is not part of CI.

## Reading a difference

For a world, the tool runs both sides again and prints the state after the last equal tick and after the first different one. `--debug` runs the Rust side with its asserts, `--asserts` the C with its own, which prints the line where it stops.

The C crashes or never ends on a few hulls that nearly touch themselves. Where Rust gives no hull for the same points, the tool counts that case apart and does not call it a difference.

The speed limit of the C can wrap for bodies above about 11.9 million m/s; the solver's cannot. When a world differs, the tool runs it again on a second build of the C in which only the two tests of that limit in `solver.c` are changed. A world that is then equal is counted as `equal only when the speed limit of the C cannot wrap`, and is not called a difference.

## Stored cases

`--store` writes a few cases with the results of the C to `crates/tickora-solver/tests/box3d_cases.txt` and `box3d_results.txt`. The test `tests/box3d.rs` compares the solver with them, without a compiler. `STORED` in `compare_box3d.py` lists them by seed, suite and case. Run `--store` again after a change to `cases.py` or `reference.c`.

## Files

- `cases.py`: the seeded inputs.
- `reference.c`: runs the cases on the C.
- `crates/tickora-solver/tests/common/box3d_cases.rs`: runs the cases on the solver, for the example `compare_box3d` and the test.
- `compare_box3d.py`: builds, runs and compares.
