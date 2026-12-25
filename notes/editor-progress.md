# Editor progress

The editor and its terminal are joined, and both were compiled and tested on Linux afterwards: see `notes/editor-terminal-progress.md`, which has the current next step. Lines below that say "not run on Linux" are from before.

Shared by everyone who builds `docs/design/editor.md`. Current state only; the history is in git.

## Steps

| Step | State |
| --- | --- |
| 1 | Done: `crates/tickora-project`, Windows and Linux |
| 2 | Done, in the same crate, Windows and Linux |
| 3 | Done, in `crates/tickora-render`, Windows and Linux |
| 4 | Done on the graphics card and on Linux: `crates/tickora-level`. On WARP its drawing tests fail, see "Open" |
| 5 | Done on the graphics card and on Linux: `crates/tickora-mcp`, with `ProjectFolder` in `crates/tickora-project` |
| 6 | Done on Windows: Rust 1.96 for the whole project, and `crates/tickora-editor` with five empty panels. Not run on Linux, and no real window opened yet |
| 7 | Done on Windows and the graphics card: the 3D view, the fly camera, drawn only after a change. Not run on Linux or WARP, and never in a real window |
| 8 | Done on Windows and the graphics card: Outliner and Details from the kinds, undo, redo, save, and a question before unsaved changes are lost. Not run on Linux or WARP, and never in a real window |
| 9 | Done on Windows and the graphics card: select in the view, handles, snapping, copy, delete, drop to the floor. Not run on Linux or WARP, and never in a real window |
| 10 | Done on Windows and the graphics card: three themes in text files, icons from a font, pictures at 1920x1080 and 3840x2160. Which look stays is Felipe's decision. Not run on Linux or WARP, and never in a real window |
| 11 | Works on Windows and the graphics card, and its done check passes. Not finished: three faults are caught by no test and eight were not tried, see "Next step". Not run on Linux or WARP, and never in a real window |
| 12 | Done on Windows and the graphics card: a game runs without a window of its own, levels are named starts. Not run on Linux or WARP; the changed game window was never opened |
| 13 | Done on Windows and the graphics card: the starter reads its cellar from a level file, and an empty room is its second level. Not run on Linux or WARP, and never in a real window |
| 14 | Done on Windows and the graphics card: Play inside the view with its own recording, Stop, and a game that panics leaves the editor alive. Not run on Linux or WARP, and never in a real window, so the mouse and the sound during Play are untried |
| 15 | Done on Windows and the graphics card, only with `--headless`: Play in a window of its own, `src/apart.rs`. The window itself was never opened. Not run on Linux or WARP |

## Step 1: what is there

- `Kinds` (tables of settings), `Level` and `Object`, `Level::read`, `Level::write`, `Level::warnings`. `Json` is the text tree behind both.
- The 10,000 levels are in `tests/round_trip.rs`, which also pins one hash of all their bytes. The same test passing on Linux is the proof that both systems write the same bytes.
- `AssetPath` moved from `tickora-assets` to `tickora-core`, so a level can check paths without the renderer. `tickora_assets::AssetPath` still works.
- `cargo run --release -p tickora-project --example time_level` times 10,000 objects.

## Step 2: what is there

- `Project` holds the levels by file and gives them out to read only. `run`, `undo` and `redo` are the only ways to change one. `Command` is a file and an `Edit`; `Step` has a name, an `Author` and its changes, each with the command that takes it back.
- The history is one timeline with a place in it, written again without HPL2's code. Commands are data; in a group each command is checked after the ones before it have run, and a refusal takes those back.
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
- Drawn: `mesh`, `point_light`, `spot_light` and the world. `area`, `start`, `tiles` and `prefab` draw nothing yet; they have a mark, a square that can be clicked. Step 9 draws the editor's icons in them.
- `tests/sample.rs` holds the done check. "Only its area" means: with shadows off, a hidden mesh changes only pixels where it was, and a lamp only pixels within its reach. With shadows on, also the pixels in the mesh's shadow.
- `cargo run --release -p tickora-level --example time_view`: 10,000 objects take 10.0 ms to turn into a scene and 0.7 ms for one click, on a busy PC.

## Step 5: what is there

- `tickora_project::ProjectFolder` reads and saves `tickora.json` and `levels/`. It saves only levels that differ from what was read, writes each through a second file, refuses to overwrite a file another program changed, and never deletes one.
- `desk.rs` in `tickora-mcp` is the open project; `editing.rs` is the eleven tools. They build commands and nothing else. Every game's tool server gets them, because they sit in `Session` beside the simulation, which they never touch.
- Undo and redo refuse a step a person made. No tool changes an existing `tickora.json` or deletes a file; `create` only works where there is none.
- `tickora_level_picture` gives `marks`, the pixel of each object that draws nothing itself, because the agent's picture has no icons. The assets are read again when a file in `assets/` changed.
- After the review of step 5: `tickora_level_picture` and `tickora_screenshot` write only `.png`, `tickora_listen` only `.wav` and a `.png` sheet, and `tickora_export_scenario` refuses `tickora.json` and `*.level.json`. A `.png`, `.wav` or `.json` in `assets/` can still be replaced by a call that names it.
- A number that JSON tools cannot hold, such as `1e999` in an unknown setting, is given as its text. The file keeps it as it was.
- `Lens::from_outside` in `tickora-level` stands where every mesh, area and place is in the picture, for any rotation, field of view and shape. The reach of a lamp does not count.
- `tiles`, `prefab` and unknown kinds give one warning each when a level is drawn. No tool checks yet that the file of a prefab exists.
- A save that fails halfway names the files it had written. One that wrote nothing starts with "nothing is saved".
- `tests/editing.rs` holds the done check. The random bad-message test now opens a project and fails if one of the eleven tools never worked.

## Step 6: what is there

- `tools/build/gnu-env.sh` uses `1.96-x86_64-pc-windows-gnu` (1.96.1, with clippy and rustfmt), and `rust-version` is 1.96 in the workspace and the starter. CI stays on the stable toolchain.
- Clippy with `-D warnings` and rustfmt are clean on 1.96.1 and on the installed stable. `unknown_lints` is allowed in the workspace because `chunks_exact_to_as_chunks` exists only in the newer clippy; a misspelled lint name is therefore no longer reported.
- The workspace tests in release on 1.96.1, on Windows and the graphics card: 980 passed, none failed, 1 ignored.
- `crates/tickora-editor` with egui, eframe and egui_kittest 0.38.1 and egui_dock 0.23.0, all pinned with `=`. They were the newest on crates.io, and egui-wgpu still needs wgpu 30. The lock file keeps wgpu 30.0.1; `arrayvec`, `log` and `smallvec` moved up by a patch version.
- `EditorApp::show` draws everything into a `Ui`: menus, toolbar, status bar and the dock. `run` puts it in a window on our own `GraphicsDevice`; `picture::picture` draws the same thing with no window. `tickora-editor --picture FILE --size WxH` writes it, and `docs/design/editor-window.png` is that at 1920x1080.
- **The layout has its own file** (`layout.rs`), not egui_dock's. egui_dock 0.23 never stores where a floating panel is, and a layout it has not drawn yet cannot be read back. `dock.rs` turns one into the other. It takes the place of a floating panel from egui's memory, under the id egui_dock makes, `window SurfaceIndex(1)`. If an update changes that id, the two `a_panel_pulled_out` tests fail.
- The layout is written half a second after the last change, and on leaving. An unreadable file is not used and the status bar says why. Unknown panels in it are left out.
- egui_kittest is used without its `wgpu` feature, because that would switch on wgpu's OpenGL backend for every crate built with it.
- `tests/window.rs` holds the done check. Ten faults put in on purpose, such as a floating place that is not applied or no saving on exit, each failed at least one test.
- All workspace tests in release on Windows and the graphics card: 996 passed, none failed, 1 ignored. Clippy with `-D warnings` and rustfmt are clean.
- Not run: a real window (`run` is only compiled, its options and graphics device are tested), Linux, WARP, debug tests outside `tickora-editor`, a second screen or another scaling. The maximized state and window size come from egui's window data, which the tests without a window do not have.
- Before the editor crate, also not run on 1.96: Linux (the Rust in WSL is 1.100.1), debug tests, WARP, and the ignored `a_new_game_builds_plays_and_takes_a_picture` in `tickora-new`.

## Step 7: what is there

- `tickora-editor FOLDER` opens a project. `--picture` works with it, and `--from X,Y,Z,PITCH,YAW` says where the 3D view of that picture stands.
- `cargo run --release -p tickora-editor --example cellar -- work/cellar` writes a project to try: the sample level of step 4 with the starter's meshes. `docs/design/editor-view.png` is that project, from `-420,330,230,-16,-39`.
- `src/open.rs` is the open project. Its `run`, `undo` and `redo` are the only ways to change it and count a revision; the view compares that number, the camera and its size, and draws only when one differs. Whoever adds a way to change a level goes through it.
- `src/canvas.rs` is the renderer and its picture as an egui texture; `src/view.rs` is the panel and the mouse; `src/flight.rs` is the camera alone, without egui.
- Hold the right mouse button: the mouse turns, W, A, S and D fly, E and Q go straight up and down, the wheel changes the speed, which the status bar shows. Without the button the wheel moves forward and back. The first speed is 3 m/s. Losing the window or the panel gives the mouse back.
- The view starts at the level's `start`, 170 cm above it, and without one from outside, with everything in the picture. The place is not kept between two openings.
- `Renderer::resize_offscreen` is new: a panel that changes size gets a new picture, but no texture is uploaded again and no pipeline built again.
- A panel over 2048 pixels wide is drawn smaller and stretched.
- `ProjectAssets`, `start_camera` and `ProjectFolder::first_level` moved out of `tickora-mcp`, so the agent's tools and the editor share them. The editor reads the assets once, when it opens the project; watching them is step 18.
- What a level cannot draw is counted in the status bar, with the list on hovering.
- `Screenless` in `src/picture.rs` runs the whole editor with no window: `frame(events)`, then `picture()`. `tests/view.rs` uses it and holds the done check.
- **At a scale that is not whole, such as 1.5, egui_dock can draw its seam over the last column of the view.** It rounds the seam apart from the panels. The test allows that one column, only when all of it has the seam's colour.
- `cargo run --release -p tickora-editor --example time_panels -- work/cellar`, RTX 3060, 1920x1080, other builds running, middle of 300 frames, three runs: 0.14 to 0.19 ms on the processor when nothing moves, 0.53 to 0.65 ms when flying. Until the card is done, 1.3 to 1.8 ms and 1.2 to 1.4 ms: too close together to tell the 3D view's share. The cellar is a small level.
- The workspace tests in release on Windows and the graphics card: 1,013 passed, none failed, 1 ignored. Clippy with `-D warnings` and rustfmt are clean. Eight faults put in on purpose, such as a view that is always drawn or a change that is not noticed, each failed at least one test.
- Not run: a real window, so holding and hiding the real mouse is untried; Linux; WARP; debug tests; a GTX 1080. The frame time of the mine was not measured again, because the code that draws a frame did not change.

## Step 8: what is there

- `docs/design/editor-details.png` is the cellar with the cold lamp selected: `tickora-editor work/cellar --from -420,330,230,-16,-39 --select point_light-cld4 --picture FILE`. `--select world` selects the level itself.
- `src/fields.rs` turns the selected `Target` into sections and entries from the kinds, reads what is typed and builds the edit. It does not know egui. `src/details.rs` draws one control for each type of setting; `src/outliner.rs` makes the list (`rows`) and draws only the lines in sight.
- **When a change becomes a step:** text and numbers on Enter, Tab or a click elsewhere, a dragged number when the button is released, a colour when its picker closes. Until then `OpenProject::preview` shows it in the 3D view only. `Details::finish` makes a step of what is still open; saving, undo from a button and leaving call it first.
- `OpenProject::source` is the level with the preview, `level` is the stored one. `revision` counts steps and `previews` counts previews; the view looks at both.
- Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z go to the text while a text field has the keyboard. A decimal comma and the unit are accepted in numbers. A refused value changes nothing and the status bar says why.
- Settings and kinds that are not known are shown in orange, cannot be changed, and are saved as they were.
- Added beyond the step's line in the design, because a level can now be changed: Save (Ctrl+S) and the question when closing with unsaved changes.
- `monochrome_emoji_fonts` of egui is on, because the colour picker uses a sign that the plain fonts lack. In egui_kittest a missing sign stops the test; in the editor it would be a box.
- `tests/details.rs` holds the done check. Eleven faults put in on purpose, such as a change that is not previewed or a picker that makes a step each time, each failed at least one test, two of them after the tests were made stricter.
- `cargo run --release -p tickora-editor --example time_outliner`: for 10,000 objects the list takes 15 ms to make and a search 6.5 ms, on a busy PC. It is made again only after a step, a search or a folder that opens or closes.
- The workspace tests in release on Windows and the graphics card: 1,036 passed, none failed, 1 ignored. Clippy with `-D warnings` and rustfmt are clean.
- Not run: a real window, so the real mouse, the clipboard and the question on closing are untried there; Linux; WARP; debug tests; a GTX 1080. The frame time was not measured again.

## Step 9: what is there

- `docs/design/editor-handles.png` is the cellar with the head selected: `tickora-editor work/cellar --from -420,330,230,-16,-39 --select mesh-head --tool move --picture FILE`. `--tool` is `move`, `turn` or `size`.
- A click selects what is drawn there, a click on nothing clears it. Ctrl adds or takes away, Shift adds; in the Outliner Shift takes everything between. `Selection` in `src/selection.rs` keeps the order, and the last one is the main one: the handles stand on it and Details shows it.
- W, E and R choose move, turn and size. The button World or Object says whose axes the handles follow; size always follows the object. G hides the icons.
- `src/handles.rs` has the geometry of the handles, without input: `grip_at`, `motion` and `edits`. `src/view.rs` holds the drag. While it lasts, `OpenProject::preview` shows it; on release it is one step. Escape, a closed view and a change by someone else drop it. `src/sight.rs` turns places into points on the panel and back.
- **transform-gizmo is not used.** It brings egui 0.36's drawing library beside our 0.38, steps from where the object stands and not on the grid, and has no size for one side in centimetres. Our own is about 600 lines with its tests.
- Snapping is on: 10 cm, 10 degrees, 0.25 of a scale. A move along the world's axes ends on the grid; along the object's axes it goes in steps. Turning goes in steps from where the object was.
- A mesh has one `scale`, so its size handle is one piece. An area has three sides; pulling one makes it longer at both ends, because its place is its middle. Objects with neither have no size handle and the status bar says so.
- Dragging with Alt moves a copy. Ctrl+D makes a copy one step aside in X and Y. Delete deletes. End drops: `Source::fall` in `tickora-level` looks down from five places of the object's box and takes the highest surface; an object sunk into the floor comes up. Several are dropped from the lowest up, so a stack stays one. Only meshes hold something.
- Added beyond the step's line: icons for objects that draw nothing, because a light could not be found to click, and an orange box around what is selected. An icon behind a mesh is not drawn. Only the nearest 100 icons and 200 boxes are drawn.
- `Project::preview` takes several edits, `Object::copied` gives an object under another id, and `tickora_level::corners` gives the box of a mesh or an area. An area now turns with its rotation, also for `Lens::from_outside`.
- `tests/select.rs` holds the done check. Of thirteen faults put in on purpose, twelve failed a test at once; the thirteenth, a drag that outlives a closed view, failed after its test was made stricter.
- `time_panels` on the cellar, RTX 3060, 1920x1080, other builds running, two runs: 0.20 and 0.40 ms on the processor when nothing moves, 0.58 and 1.18 ms when flying. The quieter run is close to step 7's 0.14 to 0.19 and 0.53 to 0.65; too uneven to tell what the icons cost.
- The workspace tests in release on Windows and the graphics card: 1,063 passed, none failed, 1 ignored. One test and the greyed World button came after it; `tickora-editor` and `tickora-level` were run again and pass. Clippy with `-D warnings` and rustfmt are clean.
- Not run: a real window; Linux; WARP; debug tests; a GTX 1080. The renderer did not change.

## After the review of step 9

All ten findings were right and are fixed, each with a test. Thirteen faults put in on purpose, the old behaviour among them, each failed its test.

- **Large levels:** meshes that move go into blocks of 64 MB (`blocks.rs` in the renderer), so no buffer passes the card's limit. Above 1,024 MB of them `submit3` returns an error and the view shows it; Ctrl+Z works there. A drag that makes the level impossible to draw is dropped. Meshes that stand still are kept on the card up to 512 MB, 64 before.
- **Selecting:** a click takes a mesh, or a mark that has its icon in the picture. With icons off, or past the nearest 100, the mark is passed over.
- **Sizing in steps** changes the size by whole steps from what it was. A mesh of 0.1 cannot be made smaller with a step of 0.25; choose a smaller step or switch steps off.
- **Status bar:** a refused value and a failed save come before everything but flying and dragging. A layout problem is shown when there is nothing else, and is one of the warnings otherwise.
- **A drag ends** when the place, size or scale of the view changes. Escape drops a dragged number and a picked colour in Details.
- **Drop to Floor:** `Source::dropped` in `tickora-level` works out the floors once. 2,000 crates that overlap, with the new picture: 2.4 to 2.7 s, against 13.4 s for the old way in the same test. 1,000 mixed objects over 30 by 30 m: 0.13 to 0.17 s without the picture. It is still work in one frame, with no message.
- **Icons:** `LevelView::nearest_unhidden_marks` works out the bounds once and stops at the first mesh in front. 100 marks among 400 meshes: 1.9 ms, 13.1 ms before.
- **Lit and Unlit** (Alt+4, Alt+3) and **Grid** are in the toolbar; `--unlit` for pictures, `docs/design/editor-unlit.png`. The grid is `ground.rs` in the renderer, hidden by meshes, its pipeline made only when it is first drawn. Axes stand in the corner of the view, and an empty level says that it is empty.
- **Small windows:** the toolbar takes as many rows as it needs. In Details the numbers go under their name, or below each other, when they do not fit.
- `cargo run --release -p tickora-editor --example cellar -- FOLDER 1000 99` writes a cellar with 1,000 more crates and 99 more lights.
- `time_panels`, RTX 3060, 1920x1080, other builds running, until the card is done, middle of 300 frames of flying: the cellar 1.8 to 1.9 ms; 1,000 crates and 99 lights 8.1 to 8.7 ms, and 6.5 in one run with 512 MB kept; 4,000 crates and 100 lights 103 ms with 64 MB kept, 15 to 18 ms with 512 MB. The first 30 frames of a new large level, and dragging many meshes, still send them each frame and are slow.
- Frame time of the mine at 1920x1080, six runs of 12 s each in turns, old renderer against new: middle of the medians 2.79 and 2.99 ms, best run 2.68 and 2.66, wait for the card 1.55 and 1.57. The runs differ by up to 0.8 ms among themselves because other builds ran, so a cost of 0.2 ms on the processor is not ruled out. Repeat it on a quiet PC.
- The workspace tests in release on Windows and the graphics card: 1,082 passed, 1 ignored, and one failed, an example in the renderer's README with the old `submit3`; it was corrected and passes. `escape_drops_a_picked_colour` was in that run. Clippy with `-D warnings` on the three changed crates and rustfmt are clean.
- Not run: a real window; Linux; WARP; debug tests; a GTX 1080; a card with too little free memory, which still stops the program.

## Step 10: what is there

- `themes/canary.json`, `ash.json` and `iron.json` hold every colour and size; they are built into the program. `src/look.rs` reads them and `look::of(context)` gives the one in use. Ash is the default, see `notes/overnight-decisions.md`.
- `--theme NAME or FILE`; without it `editor-theme.json` in the data folder is used when it is there. A file names only what it changes and can start from another theme with `based_on`. A file with a mistake is not used and the status bar says why. It is read once, at the start; there is no menu for it.
- `docs/design/editor-looks.png` is the same screen in the three, `docs/design/editor-look-canary-4k.png` is 3840x2160 with `--scale 2`: `tickora-editor work/cellar --from -420,330,230,-16,-39 --select mesh-head --theme ash --picture FILE`, then `tools/contact_sheet`. `editor-look-canary-4k.png`, `editor-view.png`, `editor-unlit.png` and `editor-empty-room.png` show older looks and menus.
- At 3840x2160 the 3D view is wider than 2048 pixels, so it is drawn smaller and stretched, as step 7 says. Text and icons are sharp.
- Icons are the Phosphor font (`egui-phosphor`), text is Inter Medium. **They are two font families on purpose:** Inter has its own signs at Phosphor's numbers, and mixed in one family the toolbar showed letters. `every_sign_comes_from_the_icon_font_and_no_word_does` guards it.
- The toolbar has icons without words; hovering and screen readers give the name. What is switched on has a coloured icon, the tool in use a filled button.
- `tests/look.rs` holds the done check. The contrast is measured in the picture: `Screenless::texts` gives each text with its place and colour, and the test reads the pixels around it. It covers menus, the list of steps, hovered and selected lines, a refused number, disabled buttons and the question on closing, in all three themes, not texts over the 3D view. It does not open the colour picker, hover over buttons or show the texts that appear on hovering.
- Fifteen faults put in on purpose; fourteen failed a test. The other changed `panel_fill` in egui's own colours, which nothing shows because the dock paints over it.
- `time_panels` on the cellar, RTX 3060, 1920x1080, other builds running, two runs: nothing moves 0.24 ms on the processor and 1.40 ms until the card is done; flying 0.62 ms on the processor and 1.29 ms until the card is done; nothing moves 0.22 ms on the processor and 1.11 ms until the card is done; flying 0.71 ms on the processor and 1.52 ms until the card is done.
- The workspace tests in release on Windows and the graphics card: 1,093 passed, none failed, 1 ignored. Clippy with `-D warnings` on the workspace and rustfmt are clean.
- Not run: a real window, so nobody has seen the look on a screen with another scaling; Linux; WARP; debug tests; a GTX 1080. The renderer did not change.

## Step 11: what is there

- `docs/design/editor-content.png` is the cellar with its meshes: `tickora-editor work/cellar --from -420,330,230,-16,-39 --folder assets/meshes --picture FILE`.
- `src/content.rs` is the list of files, folders, search and tree, without egui. Assets come from `ProjectAssets::files`, read once when the project opens; watching them is step 18. Levels come from the project.
- `src/browser.rs` is the panel. Only the rows in sight are drawn. While a tile has the keyboard, Delete, Ctrl+D, End and the tool keys do nothing in the level.
- `src/small.rs` makes the small pictures on one thread of its own, with its own renderer on the shared device, for the files in sight only. The renderer is dropped after 3 s without work. At most 1,000 pictures stay in memory. Files are named by a hash of the path and one of the size and date of the mesh and its textures, with the material values. Raise `DRAWN_AS` when the drawing changes. Textures are made smaller by our code, not by the renderer.
- `Screenless` waits for the small pictures before each frame, so its pictures are always the same; `do_not_wait_for_small_pictures` switches that off.
- `src/placing.rs` works out where a carried mesh stands; `LevelView::surface_under` in `tickora-level` gives the surface and the way it faces. The view previews it like a drag of a handle.
- `OpenProject::show_level` changes the level; undo and redo go to the level that their step changed.
- `tests/content.rs` has eight tests, the done check among them. All eight, all nine of `tests/look.rs` with the new states, and the rest of `tickora-editor` passed on Windows and the graphics card. The contrast test found the yellow links of the path too faint in Ash and Iron; they have the quiet text colour now.
- With 5,200 files in one folder and pictures being made: 0.5 ms for the middle frame on the processor, 0.9 ms for the longest, 1.7 ms for the first, in one run with other builds running. It did not measure very large meshes or textures: a small picture holds the lock of the graphics device while it is drawn, so a very large mesh can delay the 3D view.
- The faults that no test caught at first are caught since the review of step 15. `time_panels` was not run after this step.

## Step 12: what is there

- `Running<G>` in `crates/tickora-app/src/running.rs` is a game with its loop, sound, mouse, pause and session. The game window of `run` now holds one, so window and editor share one loop. The README's part "A game without a window of its own" says how a host uses it.
- It never touches a pointer: `key`, `click`, `focus` and `frame` answer with an `Action`, and the host says with `hold_mouse` what it did. A game that pauses itself inside a tick now also gives the pointer back, in the window too; before, it stayed held.
- `Game::starts` lists the names, `--start NAME` picks one, `Options::start` hands it to `Game::new`, and `Stage::started_at` keeps it for the session. A name that is not listed, a level that cannot be built, and a game that lists a start and begins elsewhere are errors in words.
- `Game::level(start)` gives the bytes a level is built from. The session's `.txt` keeps their hash as `level=`, and `--replay` says when the level has changed. Old sessions without that line read as before.
- `examples/one_room` has two levels, `room` and `hall`. The mine lists no starts, so its command line is as it was.
- The headless measure keeps its own loop, because it times each part.
- `one_room` through `Running` gives replay hash `8637e8e649a5c18c`, the one the code before this step gave for the same keys. The test pins it.
- The mine, old build against new: `--help` the same; two sessions saved by the old build match in the new one; the 50 pictures of `coal-mine --example screens` are byte for byte the same; the test sessions have the same hashes. A test plays the mine through `Running` and gets the sidecar of the direct run.
- Frame time of the mine with `--headless` at 1920x1080, three runs of 8 s each in turns, other builds running: medians 4.33, 3.08, 3.75 ms before and 3.35, 3.22, 3.89 ms after. No difference can be seen.
- Thirteen faults put in on purpose each failed at least one test.
- Every scenario of the mine, the lighting room and the arena passes, `mine-look`, `mine-look-monster` and `lighting` with their stored pictures among them. The workspace tests do not run these files.
- The workspace tests in release on Windows and the graphics card: 1,098 passed, none failed, 1 ignored. Clippy over the workspace with `-D warnings` and rustfmt are clean.

## Step 13: what is there

- `templates/starter` is a project: `tickora.json`, `levels/cellar.level.json` and `levels/empty_room.level.json`. `assets/layout.txt` is gone. `Game::starts` lists the files in `levels/`, so a level someone adds can be started at once. With no `--start` the one named in `tickora.json` is played.
- `Plan` in `src/level.rs` is a level checked for this game: the map, the start, the places of the lights. `Plan::new` takes a `Level` and `Plan::read` its bytes, so step 14 can hand over an unsaved one: `Cellar::new(Arc::new(plan), rng)`. Starting again with R uses the plan it has and reads no file.
- A level has letters (`tiles`) or a `start` object, never both. With letters all marks are needed, as before. Without them the player walks where `meshes/floor.glb` lies at height 0, and there is no creature, door or exit.
- The cellar's lamps are `spot_light` objects, and the creature sees by any light of the level. The letter `l` is gone.
- `Source::parts` and `Source::empty_scene` in `tickora-level` give a game the parts of a level; `LevelView` uses them too. `Grid::with_origin_column` and `light::reaches` are new in `tickora-play`.
- `package.py` packs `tickora.json` and `levels/`.
- The game uses only the engine's kinds, so nothing has to be handed to the agent's tools. The starter's tool server opens its own folder with `tickora_open_project`.
- The pictures: 26 of the starter, from `look.json` and from `win.json` and `lose.json` with a picture every 97 ticks, drawn by the program built before this step and by the new one: same bytes. The two scenarios are unchanged and end with the same state hashes, `10822267129859232627` and `4760525334845555186`.
- `crates/tickora-level/tests/starter.rs`: both files are as the editor writes them, and the empty room opens with no warning and draws the same bytes twice. `templates/starter/tests/levels.rs`: the player walks in it and its walls stop him.
- Thirteen faults put in on purpose. Twelve failed a test at once; one, in `Grid::touches`, failed none, so the test of `with_origin_column` now compares every line of sight and catches it.
- Frame time of the cellar with `--headless` at 1920x1080, four runs of 5 s each in turns, other builds running: medians 4.32, 8.03, 4.68, 5.55 ms before and 4.24, 4.41, 8.08, 5.50 ms after. No difference beyond the noise. An earlier set of three runs of 6 s was too disturbed to use: 5.26, 7.28, 4.90 ms before and 15.23, 5.07, 15.70 ms after. The time to build the scene was the same in both sets, 0.11 to 0.18 ms. Repeat it on a quiet PC.
- The workspace tests in release on Windows and the graphics card: 1,112 passed, none failed, 1 ignored. Clippy over the workspace with `-D warnings` and rustfmt are clean.
- The ignored test `a_new_game_builds_plays_and_takes_a_picture` passes with the map in the level file, 93 s.
- `lighting` and `arena` pass, and all 13 mine scenarios, `mine-look` and `mine-look-monster` with their stored pictures among them.

## Steps 10 to 13 joined

- The branch `overnight/editor-app` is merged here. The only conflict was the list of exports in `crates/tickora-level/src/lib.rs`.
- The joined tree in release on Windows and the graphics card: 1,136 passed, none failed, 1 ignored (`a_new_game_builds_plays_and_takes_a_picture`, not run again). Clippy over the workspace with `-D warnings` and rustfmt were clean.
- After that run one test was added to `crates/tickora-editor/tests/content.rs`. That file was run again, 9 of 9, and rustfmt is clean; clippy and the workspace were not run again.
- All 13 mine scenarios, `lighting` and `arena` pass, `mine-look`, `mine-look-monster` and `lighting` with their stored pictures among them; the two `arena-wrong-*.fail` files fail as they should. The starter's `win.json` and `lose.json` end with `10822267129859232627` and `4760525334845555186`, as before.

## Step 14: what is there

- `src/game.rs`: `LinkedGame::new::<G>(home)` is a game linked into its editor, `Guest` is `Running<G>` without its type, and `guarded` runs a call and turns a panic into its words and its line of code.
- `src/play.rs`: one Play. `step` runs at the start of every frame of the editor: it hands over the events, removes from egui what the game took, and calls `Running::frame` with the time since the last frame. `show` draws the game into a `Canvas` of its own, so the level's picture and camera stay.
- `src/keys.rs` turns egui's keys into winit's. egui keeps left and right Shift apart. egui turns Ctrl+C, Ctrl+X and Ctrl+V into copy, cut and paste, so a game in the editor does not see C, X or V while Ctrl is held.
- `src/command.rs` is the command line, before in `main.rs`. `tickora_editor::run::<G>(home)` starts the editor of a game, and opens that game when no folder is named.
- **The level is handed over as a folder.** `ProjectFolder::write_copy` writes `tickora.json` and all levels as they are now to `work/editor/play/<number>`; `Options::project` and `--project FOLDER` tell a game with `HAS_PROJECT` to read there. `Game::starts`, `sim_at` and `level` now get a `Place` or the folder. The recording `session.tkil` lies beside the levels, so it can be replayed after the level has changed. Models still come from the game's own `assets/`.
- The starter has the feature `editor` with `src/bin/starter-game-editor.rs` and `tests/editor.rs`, and `cargo editor` in `.cargo/config.toml`. `tickora-new` copies and renames them. The workspace run does not build them, so CI has a step for it.
- `Renderer::submit_with_overlay` is `submit3` with the game's text on top. `Canvas` now frees its texture in egui when it is dropped.
- Sound is opened only by `with_sound`, which only the real window calls. `Screenless` never does; a test counts how often the game is asked for its sound.
- `Screenless::set_frame_seconds`: with the usual 0.1 s each frame reaches the limit of 5 ticks, and a clock running twice as fast went unnoticed.
- `tests/play.rs` holds the done check with a small game of its own, `templates/starter/tests/editor.rs` the same with both levels of the starter, changed and not saved. `docs/design/editor-play.png`: `cargo editor --picture FILE --size 1920x1080 --play 90` in `templates/starter`; `--replay` of that recording says "match".
- Thirteen faults put in on purpose, in five builds; each failed a test. A clock twice as fast was missed at first and is caught since the frames of the test are 25 ms.
- The workspace tests in release on Windows and the graphics card: 1,152 passed, none failed, 2 ignored (`a_new_game_builds_plays_and_takes_a_picture`, run apart, 173 s, passes with the editor in it; and an example in the editor's README). Clippy with `-D warnings` over the workspace and over the starter with its editor, and rustfmt, are clean.
- All 13 mine scenarios, `lighting` and `arena` pass, the stored pictures among them. The starter's `win.json` and `lose.json` end with the same hashes as before.
- Not run: a real window, sound, Linux, WARP, debug tests, a GTX 1080, frame times with a game in the view, `package.py` on the starter, the new CI step.
- Not tested: the seed from the clock in the button, only that it plays.

## Step 15: what is there

- `src/apart.rs`: `Apart` is the second process. It is the editor's own program with `--game` as its first word; `LinkedGame::run` then hands the other words to `tickora_app::run_from`. So every option of the game works there too.
- `Handover::write` in `src/play.rs` writes the copy of the levels for both kinds of Play. The process gets `--project`, `--start`, `--seed`, `--record` into that folder and `--until-input-ends`. What it prints goes to `output.txt` there.
- **Stop** closes the pipe to the game (`leash.rs` in `tickora-app`); the game leaves its loop and saves. After 3 s the editor ends it by force. If the editor itself is gone, the game ends by itself 5 s after the pipe closes, even when stuck in a tick.
- The editor looks at the process ten times a second while it runs, and reads ticks from `session.txt` and the reason of a failure from the end of `output.txt`.
- **No test can open a window by mistake:** `EditorApp` plays `Shown::Unseen` unless `open_window` tells it `Shown::InAWindow`.
- `--headless --ticks N` in `tickora-app` plays without keys and prints the hashes. A panic in any game now names its line of code in the message.
- `crates/tickora-editor/tests/apart.rs` holds the done check with the small game. It has `harness = false`, because the test program is also the second process; it takes a part of a name as filter. `templates/starter/tests/editor.rs` does the same with the real editor program of the starter, both levels.
- Thirteen faults put in on purpose, each failed a test. Seven of them ran while a wrong seed was in the code too, committed by mistake in 0e6c87d and taken out in 552615c; each of those seven also failed a test that the wrong seed does not touch.
- The workspace tests in release on Windows and the graphics card: 1,167 passed, none failed, 2 ignored. Clippy with `-D warnings` over the workspace and over the starter with its editor, and rustfmt, are clean. All 13 mine scenarios, `lighting` and `arena` pass, the stored pictures among them.
- The ignored test `a_new_game_builds_plays_and_takes_a_picture` was run apart and passes, 314 s; it renames the starter and its editor program.
- To run the starter's editor program without cargo, set `CARGO_MANIFEST_DIR` to `templates/starter`; otherwise it looks for `assets` beside itself.
- Not tested, because it needs a window: that the loop of the game window sees the closed pipe, that `open_window` asks for a window, sound and focus of the second window.
- On a very busy PC a healthy game may need more than 3 s to save after Stop and be ended by force; it then loses at most 10 s.

## After the review of step 15

All six findings were right and are fixed, each with a test that fails without it.

- **A game that breaks:** `Runner` keeps the hashes of the last whole tick, and `Stage::step` keeps the reason as `broke=` in the session's `.txt`. `--replay` runs that tick too and says `broke in tick N: reason`; the same reason is a match. Tested with two events in the breaking tick in the view, and with a tick that breaks halfway in the second process. Recordings of broken games made before this still give a mismatch.
- **`Added`** in `tickora-level` is what a game adds to a level: meshes, warnings, and whether it is too dark to edit. `LinkedGame::adding` or `run_adding` hands the function to the editor; `OpenProject::add` runs it again after each step and preview. The starter's is `src/added.rs`. `docs/design/editor-cellar.png`: the starter's editor program with `--picture FILE --size 1920x1080 --from 200,900,1100,-48,32`.
- **Floors:** a mesh whose top is at its origin lies level with open ground. The starter walks on floors within 10 cm of height 0 and warns about each floor that is ignored, off the 200 cm squares, or beside letters.
- **Lit or unlit** belongs to each level now, like its camera (`View::change_level`). `--lit` is new beside `--unlit`.
- **Level names** come from `tickora_project::level_names`, subfolders included. `level_name` and `level_file` turn one into the other.
- **Faults:** all misses of the review now fail a test, `towards_the_eye` in `pick.rs` too. 21 faults put in on purpose, each run against the tests meant for it, and each failed at least one.
- `what_is_told_is_in_the_log_and_a_new_run_starts_it_again` in `tickora-app` failed once in a while, because other tests write to the same log; it no longer minds them.
- The workspace tests in release on Windows and the graphics card: 1,185 passed, none failed, 3 ignored (two examples in READMEs, and `a_new_game_builds_plays_and_takes_a_picture`, run apart, passes). The five tests of the starter with its editor pass. Clippy with `-D warnings` over the workspace and over the starter with its editor, and rustfmt, are clean. All 13 mine scenarios, `lighting` and `arena` pass, the stored pictures among them; the starter's `win.json` and `lose.json` end with the same hashes as before.
- Not run: a real window, sound, Linux, WARP, debug tests, a GTX 1080, frame times. The starter's own pictures in the game were not compared with those from before; the order in which it draws is the same.

## Open

- **Kinds of a game:** the tools know only the engine's kinds. The starter needs no others. A game that adds its own needs a way to hand them to `Desk::open` and `describe`, for example through `Registry`.
- **A second level** cannot be made by a tool yet, nor can a level be renamed as a file. Step 5's list does not name them; `Edit::CreateFile` and `MoveFile` exist.

- **WARP is not usable on this PC at the moment.** Nearly every 3D test fails there with "frame readback failed" or an invalid buffer, in `tickora-render` and in `tickora-level`. The code of f1824b7 fails the same way (`render3`), and step 3 reported `tickora-render` passing there, bar one test, about an hour earlier, so the editor's code is not the cause. No run of `tickora-level` on WARP has passed yet. The number of failures changes from run to run. The processor was 70 to 80% busy; whether that is the cause is not known. Run `TICKORA_ADAPTER=software cargo test -p tickora-level -p tickora-render` again on a quiet PC.
- **`many_renderers` in `tickora-render` sometimes crashes on the graphics card** (heap corruption, 0xc0000374 in the one run that showed its code). 2 of 40 runs with this branch, 1 of 40 with f1824b7, so step 3 did not bring it. Cause not found. Six renderers open their own device at once there; the editor shares one.
- **Mine goldens on WARP:** `mine/monster` did not match there when last tried. On this PC's card every mine scenario passes.
- **From step 10:** the seams between panels have no name for screen readers, because egui_dock gives none; egui_kittest's check for that is off in `tests/window.rs`. Text in scripts that Inter and egui's own fonts lack, such as Chinese, needs eframe's `system_fonts`, which is off.
- **Text over the 3D view** (the letters of the axes, "This level is empty") is not in the contrast test, because the level behind it can have any colour.
- **For a large level:** each picture while flying makes the whole scene again, 10 ms for 10,000 objects (step 4's measurement).
- **A test that already failed before step 3, only on WARP:** `bloom_spills_light_around_a_source_above_the_threshold` in `tickora-render`. It fails the same way with the code of f1824b7.

- **For step 16 and 18:** commands cannot be written as text yet, and no command changes the unknown parts beside an object's settings. Creating an object of a kind that is not known is refused, which an outside change may need.
- **Prefab files** have no commands yet, only levels do.
- **The target folder:** never build another copy of the repository with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/editor`. Cargo then takes the other copy's library for ours. `cargo clean -p <crate>` repairs it.

- **Not in the kinds yet:** specular colour, gobos, shadow bias, spot aspect, fog height and sky light. Add each when step 13 needs it. An added setting does not break old files.
- **Details changes one object** when several are selected, the last one chosen, and says so. Unreal changes them together.
- **Snapping, axes, icons, grid and unlit** go back to their defaults when the editor starts; they are not in the layout file.
- Dragging an object into a folder is not possible; the folder is typed in Details.

- **After step 14:** changes to the level while playing show at the next Play. The design wants looks at once and rules by replaying to the same tick; no step has that yet.
- **A game that never returns from a tick** freezes the editor when it plays in the view; its own window is the way round.
- `Game::new` cannot fail, so `sim_at` runs once before it to give an error in words. A named level is therefore built twice.
- The tool server's games (`tickora_mcp::Playable`) start from a seed only. A scenario on a named level needs the same there.
- A game that puts a new `Stage` in place, as the mine's `begin_at` does, loses the level's mark; the mine has none.
- Only the editor of a game draws the letters of `tiles`. `tickora-editor` alone and the agent's `tickora_level_picture` do not know the game and still give one warning.
- No wall stops the player in a level without letters, only the end of the floor. A floor laid beside the empty room is reached through the wall. The starter's README says so.
- With the ceilings left out, a mesh cannot be hung from the ceiling of the cellar by dragging.
- **After a stuck tick** ended by force the recording holds only what was saved before, at most 10 s old, and no mark of the tick that hung.
- The editor does not know that this game hangs a bulb under a lamp that points down, so it shows the light only.
- The tool server plays the first level only. A level that cannot be played stops the game with a message; in the tool server that ends the program, as a broken `layout.txt` did.
- `tickora-editor` begins with the first level of a project; a double click in the Content Browser opens another. The test `both_levels_of_the_starter_game_open_from_the_browser` does it with the starter.

## Next step

Step 16 of `docs/design/editor.md`, after its row in the table. Use `CARGO_TARGET_DIR=C:/Projects/Tickora/target/editor` and `CARGO_INCREMENTAL=0`, through `tools/build/gnu-env.sh`, with at least 6 GB free on C:.

Decision 7, the look, is made: Ash, for now. It is `DEFAULT` in `src/look.rs`.

When Felipe allows a window, first Play: `cargo editor` in `templates/starter`, then Alt+P. Check that a click takes the mouse, that it turns without stopping at the edge of the screen, that Shift+F1 and Escape give it back, that there is sound and that it stops with the game. Then Alt+Shift+P: a second window appears with sound, Shift+Esc in the editor closes it, closing it by its own button is told in the status bar, and closing the editor closes it too.

Then `cargo run --release -p tickora-editor -- work/cellar`. Check that it appears, closes and comes back in the same place, that holding the right mouse button hides the pointer, turns without stopping at the edge of the screen and puts the pointer back, that a number can be dragged and typed, that a handle can be dragged and Alt makes a copy, and that closing with a change asks first.

Then the game window: `cargo run --release -p tickora-app --example one_room -- --start hall`, the mine, and `cargo run --release -p starter-game -- --start empty_room`. Check that a click holds the mouse, Esc and Alt+Tab give it back, a click goes on, and the sound pauses with the game.
