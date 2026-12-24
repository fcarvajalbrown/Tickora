# Solver progress

Read first, together with `docs/design/physics.md` (the numbered steps) and "Starting point for the port" in `docs/research/physics-solver.md`. Branch `overnight/solver`.

## Steps

| Step | Commit | Done check |
| --- | --- | --- |
| 1. Sources and import tool | `8042f8d` | `tests/tools/test_port_box3d.py`: 19 tests then, 22 now. `port_box3d.py verify` says both frozen sources are the same as recorded |
| 2. Numbers | `ffdccf5`, `00bc3eb` | `tests/numbers.rs`: 20 tests, 19 in release because one needs the debug checks |
| 3. Maths and inverse scale | `8f159c8` | `tests/maths.rs`: 25 tests then, 40 now |

Review of steps 1 to 3, all findings confirmed and fixed:

- `522bce4`: `linux-check.sh` finds the revision in the worktree it is called from and prints the hash.
- `79c940b`: exact tests for the maths, and `tools/mutation_check/mutation_check.py`, which catches 45 of 45 wrong changes in `crates/tickora-solver/tests/mutations.json`.
- `6cdd7d2`: tables for `real`, `wide` and `trig`, corrected rows, and `port_box3d.py check`, which prints 0 problems.

No fault was found in the ported code itself; the review changed tests, tables and tools only. `math_functions.csv` has 73 rows marked `rewritten`.

## Checked on Windows

Debug and release tests, formatting and lints of `tickora-solver`, and the Python tests of the three tools above. The full workspace tests were not run for the review fixes.

## Not checked

- **Linux: no record that it was ever run for steps 1 to 3, and it was not run for the review fixes**, because a game was open on the PC. When `HITMAN3.exe` is not in `tasklist`: `bash tools/build/linux-check.sh HEAD test -p tickora-solver`, then the same with `--release`. Write the hash it prints here.
- `linux-check.sh` was tested with a stand-in for `wsl`, not in WSL.

## Commands

- Tests: `CARGO_TARGET_DIR=C:/Projects/Tickora/target/solver bash tools/build/gnu-env.sh cargo test -j 2 -p tickora-solver --offline`
- Tables: `python -I tools/port_box3d/port_box3d.py check`
- Wrong changes, about 10 to 15 minutes, resumes when run again: `bash tools/build/gnu-env.sh C:/Projects/Tickora/.venv/Scripts/python.exe -I tools/mutation_check/mutation_check.py crates/tickora-solver --copy C:/Projects/Tickora/target/mutation_check`

## Next step

Step 4 of `docs/design/physics.md`: run `python -I tools/port_box3d/port_box3d.py import id id_pool --reference C:/Projects/Tickora/work/reference`, add both modules to `crates/tickora-solver/src/lib.rs`, make them compile, then go on with the other modules that step 4 lists.
