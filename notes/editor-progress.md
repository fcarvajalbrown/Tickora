# Editor progress

Shared by everyone who builds `docs/design/editor.md`. Current state only; the history is in git.

## Steps

| Step | State |
| --- | --- |
| 1 | Done: `crates/tickora-project`, Windows and Linux |
| 2 | Done, in the same crate, Windows and Linux |
| 3 | Done, in `crates/tickora-render`, Windows and Linux |
| 4 | Done on the graphics card and on Linux: `crates/tickora-level`. On WARP its drawing tests fail, see "Open" |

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

## Open

- **WARP is not usable on this PC at the moment.** Nearly every 3D test fails there with "frame readback failed" or an invalid buffer, in `tickora-render` and in `tickora-level`. The code of f1824b7 fails the same way (`render3`), and step 3 reported `tickora-render` passing there, bar one test, about an hour earlier, so the editor's code is not the cause. No run of `tickora-level` on WARP has passed yet. The number of failures changes from run to run. The processor was 70 to 80% busy; whether that is the cause is not known. Run `TICKORA_ADAPTER=software cargo test -p tickora-level -p tickora-render` again on a quiet PC.
- **`many_renderers` in `tickora-render` sometimes crashes on the graphics card** (heap corruption, 0xc0000374 in the one run that showed its code). 2 of 40 runs with this branch, 1 of 40 with f1824b7, so step 3 did not bring it. Cause not found. Six renderers open their own device at once there; the editor shares one.
- **Mine goldens:** `mine/walk-1` to `walk-4` in `scenarios/goldens` do not match this branch, nor does `mine/monster` on WARP. The code before step 3 draws the same bytes, so step 3 is not the cause; `notes/overnight-decisions.md` lists the walks as to be recorded at the merge.
- **For step 7:** a panel that changes size needs a new `OffscreenSurface`, which uploads its textures and builds its pipelines again. Nothing in `submit3` slows a caller that is faster than the card; egui's present has to.
- **A test that already failed before step 3, only on WARP:** `bloom_spills_light_around_a_source_above_the_threshold` in `tickora-render`. It fails the same way with the code of f1824b7.

- **For step 5:** `Project` does not know which files are saved, and `DeleteFile` works for anyone. The question to the person belongs to the tool. So does the agent undoing only its own last step: check `by()` on the last of `done()`.
- **For step 16 and 18:** commands cannot be written as text yet, and no command changes the unknown parts beside an object's settings. Creating an object of a kind that is not known is refused, which an outside change may need.
- **Prefab files** have no commands yet, only levels do.
- **The target folder:** never build another copy of the repository with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/editor`. Cargo then takes the other copy's library for ours. `cargo clean -p <crate>` repairs it.
- **Rust:** the installed one is now 1.100.1, no longer 1.93.1. Step 6 needs 1.96.

- **Not in the kinds yet:** specular colour, gobos, shadow bias, spot aspect, fog height and sky light. Add each when step 13 needs it. An added setting does not break old files.
- **A test that already failed before the editor:** `the_mine_folder_gives_every_mesh_the_mine_draws` in `tickora-assets` says "dress_chalk_0 never appears". It fails the same way on f63e7c9, so it came with the mine merges. It is not fixed here.
- **`tickora.json` and saving to disk** are not in step 1. Step 5 needs both.

## Next step

Step 5, the agent tools with no window, in `crates/tickora-mcp` (`docs/design/editor.md`, table of steps). It is alone in that crate. Start with reading and saving a project folder (`tickora.json`, `levels/`), which no crate does yet, then the tools on top of `Project` and `LevelView`. The first test to write is the done check: the built program over stdio in an empty folder places a lamp, takes a picture, undoes, saves, and the file is byte for byte as before.
