# Editor progress

Shared by everyone who builds `docs/design/editor.md`. Current state only; the history is in git.

## Steps

| Step | State |
| --- | --- |
| 1 | Built on Windows: `crates/tickora-project`. Not run on Linux yet |
| 2 | Built on Windows, in the same crate. Not run on Linux yet |

## Step 1: what is there

- `Kinds` (tables of settings), `Level` and `Object`, `Level::read`, `Level::write`, `Level::warnings`. `Json` is the text tree behind both.
- The 10,000 levels are in `tests/round_trip.rs`, which also pins one hash of all their bytes. The same test passing on Linux is the proof that both systems write the same bytes.
- `AssetPath` moved from `tickora-assets` to `tickora-core`, so a level can check paths without the renderer. `tickora_assets::AssetPath` still works.
- `cargo run --release -p tickora-project --example time_level` times 10,000 objects.

## Step 2: what is there

- `Project` holds the levels by file and gives them out to read only. `run`, `undo` and `redo` are the only ways to change one. `Command` is a file and an `Edit`; `Step` has a name, an `Author` and its changes, each with the command that takes it back.
- What we took from HPL2's `EdActionHandler.cpp`: check, run, a done and an undone list, a limit on their length, an action made of several. What differs: commands are data; in a group each command is checked after the ones before it have run, and a refusal takes those back.
- `Edit::World` and `Field::Setting` with `None` go back to the default. With an unknown setting, `None` removes it. A setting that is needed cannot be cleared.
- A step that changes nothing is not kept and does not drop what was undone.
- Two level files whose names differ only in capitals are refused, because Windows would make them one file.
- `tests/commands.rs` has the 10,000 random commands, compared with the stored state after every undo and redo.

## Open

- **For step 5:** `Project` does not know which files are saved, and `DeleteFile` works for anyone. The question to the person belongs to the tool. So does the agent undoing only its own last step: check `by()` on the last of `done()`.
- **For step 16 and 18:** commands cannot be written as text yet, and no command changes the unknown parts beside an object's settings. Creating an object of a kind that is not known is refused, which an outside change may need.
- **Prefab files** have no commands yet, only levels do.
- **The target folder:** never build another copy of the repository with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/editor`. Cargo then takes the other copy's library for ours. `cargo clean -p <crate>` repairs it.
- **Rust:** the installed one is now 1.100.1, no longer 1.93.1. Step 6 needs 1.96.

- **Linux:** `tools/build/linux-check.sh overnight/editor test -p tickora-project` was not run, because a game was running on the PC.
- **Defaults:** the defaults of lights and world are typed in `kind.rs` from `tickora-render`. Step 4 should test that they still match.
- **Not in the kinds yet:** specular colour, gobos, shadow bias, spot aspect, fog height and sky light. Add each when step 4 or 13 needs it. An added setting does not break old files.
- **A test that already failed before the editor:** `the_mine_folder_gives_every_mesh_the_mine_draws` in `tickora-assets` says "dress_chalk_0 never appears". It fails the same way on f63e7c9, so it came with the mine merges. It is not fixed here.
- **`tickora.json` and saving to disk** are not in step 1. Step 5 needs both.

## Next step

Step 4, `tickora-level`: a level to `Scene3`, and the object under a pixel (`docs/design/editor.md`, table of steps). Step 3 in `tickora-render` does not depend on it and may go first. Before either, if no game is running, do the Linux check above; it covers steps 1 and 2.
