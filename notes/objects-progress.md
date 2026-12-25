# Objects that do something: progress

Branch `overnight/objects`, plan in `docs/design/objects.md`.

| Step | State | Check |
| --- | --- | --- |
| 1 | Merged | `docs/research/rhai-proof.md` |
| 2 | Done | `tickora-project` and `tickora-script` tests; the pinned hash of old levels in `tests/round_trip.rs` is unchanged |
| 3 | Done | `tests/design.rs` compares every event, action, reading, setting and default with the tables of the design; the messages in `tests/reading.rs`; the starter opens unchanged |
| 4 | Done | 1,000 random levels with lines in `tests/round_trip.rs`; 10,000 random commands with undo in `tests/commands.rs`; an agent gives lines and takes them back in `crates/tickora-mcp/tests/editing.rs` |
| 5 | Done | `tests/scripts.rs`: line and function are one step, undo and save leave the same bytes, a script changed by another program is not overwritten; undo in `crates/tickora-editor/tests/details.rs` and `crates/tickora-mcp/src/desk.rs` |
| 6 | Done | `crates/tickora-script/tests/check.rs`: each mistake of the first table with its file and line, the level still opens, the two examples give none |
| 7 | Done | `crates/tickora-project/tests/kinds.rs`, `crates/tickora-editor/tests/kinds.rs`, `crates/tickora-mcp/tests/editing.rs`, `templates/starter/tests/levels.rs`: `iron_door` is found by the editor, the agent and the game; without its file, open and save leave the same bytes |
| 8 | Done | `crates/tickora-objects/tests/order.rs`: 10,000 ticks with a fixed list, the same pinned hashes in debug and release, any order of the file, a load on every tick |
| 9 | Done | `crates/tickora-objects/tests/scripts.rs`: the lamp out 1 tick after entering, `door_slams` 90 ticks later, both limits, `once` after a load, a load on every tick, a pinned hash in debug and release |
| 10 | Written, not compiled | `looked_at` in `crates/tickora-play/src/interact.rs`, `crates/tickora-objects/tests/hand.rs`. The recordings of the mine still have to be run; its code did not change |

What steps 8 and 9 leave open: no game calls `tickora-objects` yet, the starter does so in step 17. The fingerprint of a recording holds the kind files but not yet the scripts, which belongs there too. Doors, keys, notes, sounds and creatures are placed and can be switched, and their other actions only leave a line in the trace.

Not built yet, though the design puts it near: `tickora_read_script` and `tickora_write_script` (step 23), and the warnings that need the functions or the project file (steps 6 and 16). The warnings of a level reach an agent through `tickora_open_project` and `tickora_list_objects`; the editor does not show them yet (step 20).

## Checks of steps 2 to 5 together

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed before the last edit of `crates/tickora-editor/tests/menus.rs`. Repeated at 9022cc9: not finished, the disk was full |
| Debug tests of the workspace on Windows | Not finished. First run, on the code of step 5: stopped in `tests/playtest.rs` because the disk was full, 1,066 passed, 1 failed. Second run, at 9022cc9: the disk was full while linking, no test ran |
| The one that failed | `real_results_match_the_output_schemas` of `tickora-mine-mcp`: "no reply from the server: timed out". Its test file repeated at 9022cc9: 3 passed, the same one failed with "the server did not stop", 132 s, while other builds ran. The cause is not known; it may be ours, because step 3 to 5 changed the MCP server and added three calls to `crates/tickora-mcp/tests/support/schema.rs` |
| `tests/tools/test_package.py` | 10 pass |
| `cargo fmt --check` | Passes at 9022cc9 |
| `cargo clippy -p starter-game --all-targets --features editor -- -D warnings` | Passes at 9022cc9 |
| Release editor test of the starter, release tests of `tickora-new`, Linux | Not run |

## Checks of steps 6 to 9

On Windows, two builds at a time. All builds were stopped because Felipe's game was too slow. The code at 648787e was compiled, by the clippy runs below; nothing but notes changed after it. The commits before it were not compiled one by one.

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passes at 648787e |
| `cargo clippy -p starter-game --all-targets --features editor -- -D warnings` | Passes at 648787e |
| `tickora-objects`, debug and release | 23 pass in each, with the same pinned hashes |
| `tickora-script`, debug | 33 pass, before `object()` asked for the calling file with `call_source` and before the last clippy mend |
| `tickora-project`, debug | 86 pass, on the code of step 7 |
| `starter-game`, debug: `levels`, `rules`, `saving`, `solid` | 44 pass, on the code of step 7 |
| One test file each of `tickora-editor` (`kinds`), `tickora-level` (`starter`), `tickora-mcp` (`editing`), debug | 1, 2 and 10 pass, on the code of step 7 |
| `tests/tools/test_package.py` | 10 pass |
| All debug tests of the changed crates and their users, together | Stopped while it was building, no test ran |
| `tickora-mine-mcp`, Linux | Not run |

Next step: when `HITMAN3.exe` is gone, run these in order from this folder, with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/verify`, `CARGO_INCREMENTAL=0`, `CARGO_PROFILE_DEV_DEBUG=0`, `CARGO_PROFILE_TEST_DEBUG=0` and 8 GB free. Then step 10.

```
bash tools/build/gnu-env.sh cargo fmt --check
bash tools/build/gnu-env.sh cargo test --no-fail-fast -p rooms -p tickora-assets -p tickora-collision -p tickora-editor -p tickora-level -p tickora-mcp -p tickora-objects -p tickora-project -p tickora-script -p starter-game
bash tools/build/gnu-env.sh cargo test --no-fail-fast -p tickora-mine-mcp
```

Then the tests of `tickora-project`, `tickora-script`, `tickora-objects`, `tickora-level`, `tickora-mcp` and `tickora-editor` on Linux, through `tools/build/linux-check.sh` with `TICKORA_LINUX_TREE=tickora-base`. The three pinned hashes of `tickora-objects` have to come out the same there. If `real_results_match_the_output_schemas` of `tickora-mine-mcp` fails again, time it alone here and at 0a3ce06, and mend it if it is ours.
