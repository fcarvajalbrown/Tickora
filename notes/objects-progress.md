# Objects that do something: progress

Branch `overnight/objects`, plan in `docs/design/objects.md`.

| Step | State | Check |
| --- | --- | --- |
| 1 | Merged | `docs/research/rhai-proof.md` |
| 2 | Done | `tickora-project` and `tickora-script` tests; the pinned hash of old levels in `tests/round_trip.rs` is unchanged |
| 3 | Done | `tests/design.rs` compares every event, action, reading, setting and default with the tables of the design; the messages in `tests/reading.rs`; the starter opens unchanged |
| 4 | Done | 1,000 random levels with lines in `tests/round_trip.rs`; 10,000 random commands with undo in `tests/commands.rs`; an agent gives lines and takes them back in `crates/tickora-mcp/tests/editing.rs` |
| 5 | Done | `tests/scripts.rs`: line and function are one step, undo and save leave the same bytes, a script changed by another program is not overwritten; undo in `crates/tickora-editor/tests/details.rs` and `crates/tickora-mcp/src/desk.rs` |

Not built yet, though the design puts it near: `tickora_read_script` and `tickora_write_script` (step 23, they need the checks of step 6), and the warnings that need the functions or the project file (steps 6 and 16). The warnings of a level reach an agent through `tickora_open_project` and `tickora_list_objects`; the editor does not show them yet (step 20).

## Checks of steps 2 to 5 together

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passes, before the last edit of `crates/tickora-editor/tests/menus.rs` |
| Debug tests of the workspace on Windows | Not finished: stopped in `tests/playtest.rs` because the disk was full. 1,066 passed, 1 failed |
| The one that failed | `real_results_match_the_output_schemas` of `tickora-mine-mcp`: "no reply from the server: timed out", while another build ran and the disk filled up. Not repeated alone yet, so the cause is not known |
| `tests/tools/test_package.py` | 10 pass |
| `cargo fmt --check`, release tests of `tickora-new`, the starter's editor test, Linux | Not run |

Next step: with room on the disk, repeat that one test alone, run the workspace tests from the start, then every check in the last row of the table (Linux: `tickora-project`, `tickora-script`, `tickora-level`, `tickora-mcp`, `tickora-editor`, with `TICKORA_LINUX_TREE` set). Then step 6, `crates/tickora-script/src/check.rs`.
