# Editor progress

Shared by everyone who builds `docs/design/editor.md`. Current state only; the history is in git.

## Steps

| Step | State |
| --- | --- |
| 1 | Built on Windows: `crates/tickora-project`. Not run on Linux yet |

## Step 1: what is there

- `Kinds` (tables of settings), `Level` and `Object`, `Level::read`, `Level::write`, `Level::warnings`. `Json` is the text tree behind both.
- The 10,000 levels are in `tests/round_trip.rs`, which also pins one hash of all their bytes. The same test passing on Linux is the proof that both systems write the same bytes.
- `AssetPath` moved from `tickora-assets` to `tickora-core`, so a level can check paths without the renderer. `tickora_assets::AssetPath` still works.
- `cargo run --release -p tickora-project --example time_level` times 10,000 objects.

## Open

- **Linux:** `tools/build/linux-check.sh overnight/editor test -p tickora-project` was not run, because a game was running on the PC.
- **Defaults:** the defaults of lights and world are typed in `kind.rs` from `tickora-render`. Step 4 should test that they still match.
- **Not in the kinds yet:** specular colour, gobos, shadow bias, spot aspect, fog height and sky light. Add each when step 4 or 13 needs it. An added setting does not break old files.
- **A test that already failed before the editor:** `the_mine_folder_gives_every_mesh_the_mine_draws` in `tickora-assets` says "dress_chalk_0 never appears". It fails the same way on f63e7c9, so it came with the mine merges. It is not fixed here.
- **`tickora.json` and saving to disk** are not in step 1. Step 5 needs both.

## Next step

Step 2: commands and undo in `crates/tickora-project`, ported from HPL2's `EdActionHandler.cpp`. Commands go through `Level::insert`, `Level::remove`, `Object::set` and `Level::set_world`, which check before they change anything. Before it, if no game is running, do the Linux check above.
