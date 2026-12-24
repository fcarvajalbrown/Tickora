# Editor progress

Shared by everyone who builds `docs/design/editor.md`. Current state only; the history is in git.

## Steps

| Step | State |
| --- | --- |
| 1 | Built on Windows: `crates/tickora-project`. Not run on Linux yet |
| 2 | Built on Windows, in the same crate. Not run on Linux yet |
| 3 | Built on Windows, in `crates/tickora-render`. Not run on Linux yet, and the mine's frame time is not measured |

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

## Step 3: what is there

- `GraphicsDevice` is the card opened once, with `instance`, `adapter`, `device` and `queue` for eframe's `WgpuSetup::Existing`. `Renderer::on_device` makes a renderer on it; `Renderer::new` still opens its own.
- The device allows textures as large as the card does. `MAX_SIZE` for one picture stays 2048.
- `OffscreenSurface::view` is the picture for another shader. `submit3` is `draw3` without the wait.
- **On a software adapter `submit3` waits.** With two renderers in flight on one device, WARP drew the first picture with the frame uniforms of the second, every time. The graphics card did not. Keeping the bind group alive did not help, so I take it for a fault of WARP, not proven. Only waiting cured it.
- Renderers on one device share a lock, one frame at a time. egui's own drawing does not take that lock.
- `tests/shared_device.rs` holds the done check. All 42 golden pictures were recorded before and after, on the card and on WARP: same bytes.

## Open

- **For step 3, still to do when no game is running:** the Linux check, and the mine's frame time at f1824b7 against this branch: `coal-mine --measure 20 --headless --windowed-size 1920x1080` built with `--release`, several times each, in turns.
- **Mine goldens:** `mine/walk-1` to `walk-4` in `scenarios/goldens` do not match this branch, nor does `mine/monster` on WARP. The code before step 3 draws the same bytes, so step 3 is not the cause; `notes/overnight-decisions.md` lists the walks as to be recorded at the merge.
- **For step 7:** a panel that changes size needs a new `OffscreenSurface`, which uploads its textures and builds its pipelines again. Nothing in `submit3` slows a caller that is faster than the card; egui's present has to.
- **A test that already failed before step 3, only on WARP:** `bloom_spills_light_around_a_source_above_the_threshold` in `tickora-render`. It fails the same way with the code of f1824b7.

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

If no game is running, first finish step 3: the frame time above, and the Linux check for steps 1 to 3 with `tools/build/linux-check.sh overnight/editor test -p tickora-project -p tickora-render`. Then step 4, `tickora-level`: a level to `Scene3`, and the object under a pixel (`docs/design/editor.md`, table of steps).
