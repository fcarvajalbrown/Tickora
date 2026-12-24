# Editor progress

Shared by everyone who builds `docs/design/editor.md`. Current state only; the history is in git.

## Steps

| Step | State |
| --- | --- |
| 1 | Done: `crates/tickora-project`, Windows and Linux |
| 2 | Done, in the same crate, Windows and Linux |
| 3 | Done, in `crates/tickora-render`, Windows and Linux |
| 4 | Done on the graphics card and on Linux: `crates/tickora-level`. On WARP its drawing tests fail, see "Open" |
| 5 | Done on the graphics card and on Linux: `crates/tickora-mcp`, with `ProjectFolder` in `crates/tickora-project` |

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

- Frame time of the mine at 1920x1080 on an RTX 3060, eight runs of 20 s each in turns, f1824b7 against b1c99a4: the middle of the medians is 1.83 ms before and 1.86 ms after, the wait for the card 0.882 ms in both. Single runs differ far more (1.61 to 2.33 ms), because other builds ran at the same time. No difference can be seen; one under a tenth of a millisecond would not show.

## Step 4: what is there

- `LevelView::new(Source, Lens)` gives the `Scene3`, the marks and the warnings. `under(pixel)` gives all objects there, the nearest first; `object_at` gives the first. `Source::hidden` is the set of ids not drawn.
- `AssetSet::mesh_in` finds a mesh by its file. `exposure`, `white_point`, `fog_falloff`, `falloff_pow` and `spot_falloff_pow` can no longer be 0, which the renderer refuses. That changed the pinned hash in `round_trip.rs`.
- The renderer takes 16 point lights, 16 spots and 4 shadows. The nearest that can reach the picture are used, and a warning says how many are not.
- Drawn: `mesh`, `point_light`, `spot_light` and the world. `area`, `start`, `tiles` and `prefab` draw nothing yet; they have a mark, a square that can be clicked. The editor's icons and outlines are not made.
- `tests/sample.rs` holds the done check. "Only its area" means: with shadows off, a hidden mesh changes only pixels where it was, and a lamp only pixels within its reach. With shadows on, also the pixels in the mesh's shadow.
- `cargo run --release -p tickora-level --example time_view`: 10,000 objects take 10.0 ms to turn into a scene and 0.7 ms for one click, on a busy PC.

## Step 5: what is there

- `tickora_project::ProjectFolder` reads and saves `tickora.json` and `levels/`. It saves only levels that differ from what was read, writes each through a second file, refuses to overwrite a file another program changed, and never deletes one.
- `desk.rs` in `tickora-mcp` is the open project; `editing.rs` is the eleven tools. They build commands and nothing else. Every game's tool server gets them, because they sit in `Session` beside the simulation, which they never touch.
- Undo and redo refuse a step a person made. No tool changes an existing `tickora.json` or deletes a file; `create` only works where there is none.
- `tickora_level_picture` gives `marks`, the pixel of each object that draws nothing itself, because icons are not made yet. The assets are read again when a file in `assets/` changed.
- After the review of step 5: `tickora_level_picture` and `tickora_screenshot` write only `.png`, `tickora_listen` only `.wav` and a `.png` sheet, and `tickora_export_scenario` refuses `tickora.json` and `*.level.json`. A `.png`, `.wav` or `.json` in `assets/` can still be replaced by a call that names it.
- A number that JSON tools cannot hold, such as `1e999` in an unknown setting, is given as its text. The file keeps it as it was.
- `Lens::from_outside` in `tickora-level` stands where every mesh, area and place is in the picture, for any rotation, field of view and shape. The reach of a lamp does not count.
- `tiles`, `prefab` and unknown kinds give one warning each when a level is drawn. No tool checks yet that the file of a prefab exists.
- A save that fails halfway names the files it had written. One that wrote nothing starts with "nothing is saved".
- `tests/editing.rs` holds the done check. The random bad-message test now opens a project and fails if one of the eleven tools never worked.

## Open

- **For step 13:** the tools know only the engine's kinds. A game that adds its own needs a way to hand them to `Desk::open` and `describe`, for example through `Registry`.
- **A second level** cannot be made by a tool yet, nor can a level be renamed as a file. Step 5's list does not name them; `Edit::CreateFile` and `MoveFile` exist.

- **WARP is not usable on this PC at the moment.** Nearly every 3D test fails there with "frame readback failed" or an invalid buffer, in `tickora-render` and in `tickora-level`. The code of f1824b7 fails the same way (`render3`), and step 3 reported `tickora-render` passing there, bar one test, about an hour earlier, so the editor's code is not the cause. No run of `tickora-level` on WARP has passed yet. The number of failures changes from run to run. The processor was 70 to 80% busy; whether that is the cause is not known. Run `TICKORA_ADAPTER=software cargo test -p tickora-level -p tickora-render` again on a quiet PC.
- **`many_renderers` in `tickora-render` sometimes crashes on the graphics card** (heap corruption, 0xc0000374 in the one run that showed its code). 2 of 40 runs with this branch, 1 of 40 with f1824b7, so step 3 did not bring it. Cause not found. Six renderers open their own device at once there; the editor shares one.
- **Mine goldens:** `mine/walk-0` to `walk-4` in `scenarios/goldens` do not match this branch, nor does `mine/monster` on WARP. The code before step 3 draws the same bytes, so step 3 is not the cause, and the hashes of 2848c9b show that step 5 is not either. `walk-0` differs in 704 pixels on this PC's card, although the note of the merge says it passes; `notes/overnight-decisions.md` lists the walks as to be recorded at the merge.
- **For step 7:** a panel that changes size needs a new `OffscreenSurface`, which uploads its textures and builds its pipelines again. Nothing in `submit3` slows a caller that is faster than the card; egui's present has to.
- **A test that already failed before step 3, only on WARP:** `bloom_spills_light_around_a_source_above_the_threshold` in `tickora-render`. It fails the same way with the code of f1824b7.

- **For step 16 and 18:** commands cannot be written as text yet, and no command changes the unknown parts beside an object's settings. Creating an object of a kind that is not known is refused, which an outside change may need.
- **Prefab files** have no commands yet, only levels do.
- **The target folder:** never build another copy of the repository with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/editor`. Cargo then takes the other copy's library for ours. `cargo clean -p <crate>` repairs it.
- **Rust:** the installed one is now 1.100.1, no longer 1.93.1. Step 6 needs 1.96.

- **Not in the kinds yet:** specular colour, gobos, shadow bias, spot aspect, fog height and sky light. Add each when step 13 needs it. An added setting does not break old files.
- **A test that already failed before the editor:** `the_mine_folder_gives_every_mesh_the_mine_draws` in `tickora-assets` says "dress_chalk_0 never appears". It fails the same way on f63e7c9, so it came with the mine merges. It is not fixed here.
- **Three workspace tests fail, all before the fixes of step 5's review too:** the one above, `chalk_arrows_turn_the_way_the_lift_lies` in `tickora-mine` and `every_mine_scenario_has_its_expected_outcome` in `tickora-mine-mcp` (the five walk pictures). They fail the same way on 9434fea, with the same number of differing pixels.

## Next step

Step 6: a new crate `tickora-editor` with egui, empty panels and a saved layout (`docs/design/editor.md`, table of steps). It asks for Rust 1.96 in its own `Cargo.toml` while the rest stays at 1.88; Rust 1.100.1 is installed. Open decisions 1 and 2 in the design go on with egui and with "only the editor". The first test to write is the done check: egui_kittest finds every panel by name.
