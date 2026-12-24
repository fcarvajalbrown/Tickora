# Editor steps 12 and 13 progress

`tickora-app` runs a game that does not own a window, and the starter reads its levels from files. Current state only.

## Step 12: what is there

- `Running<G>` in `crates/tickora-app/src/running.rs` is a game with its loop, sound, mouse, pause and session. The game window of `run` now holds one, so window and editor share one loop. The README's part "A game without a window of its own" says how a host uses it.
- It never touches a pointer: `key`, `click`, `focus` and `frame` answer with an `Action`, and the host says with `hold_mouse` what it did. A game that pauses itself inside a tick now also gives the pointer back, in the window too; before, it stayed held.
- `Game::starts` lists the names, `--start NAME` picks one, `Options::start` hands it to `Game::new`, and `Stage::started_at` keeps it for the session. A name that is not listed, a level that cannot be built, and a game that lists a start and begins elsewhere are errors in words.
- `Game::level(start)` gives the bytes a level is built from. The session's `.txt` keeps their hash as `level=`, and `--replay` says when the level has changed. Old sessions without that line read as before.
- `examples/one_room` has two levels, `room` and `hall`. The mine lists no starts, so its command line is as it was.
- The headless measure keeps its own loop, because it times each part.

## Step 12: checked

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

## Step 13: checked

- The pictures: 26 of the starter, from `look.json` and from `win.json` and `lose.json` with a picture every 97 ticks, drawn by the program built before this step and by the new one: same bytes. The two scenarios are unchanged and end with the same state hashes, `10822267129859232627` and `4760525334845555186`.
- `crates/tickora-level/tests/starter.rs`: both files are as the editor writes them, and the empty room opens with no warning and draws the same bytes twice. `templates/starter/tests/levels.rs`: the player walks in it and its walls stop him.
- Thirteen faults put in on purpose. Twelve failed a test at once; one, in `Grid::touches`, failed none, so the test of `with_origin_column` now compares every line of sight and catches it.
- Frame time of the cellar with `--headless` at 1920x1080, four runs of 5 s each in turns, other builds running: medians 4.32, 8.03, 4.68, 5.55 ms before and 4.24, 4.41, 8.08, 5.50 ms after. No difference beyond the noise. An earlier set of three runs of 6 s was too disturbed to use: 5.26, 7.28, 4.90 ms before and 15.23, 5.07, 15.70 ms after. The time to build the scene was the same in both sets, 0.11 to 0.18 ms. Repeat it on a quiet PC.
- The workspace tests in release on Windows and the graphics card: 1,112 passed, none failed, 1 ignored. Clippy over the workspace with `-D warnings` and rustfmt are clean.
- The ignored test `a_new_game_builds_plays_and_takes_a_picture` passes with the map in the level file, 93 s.
- `lighting` and `arena` pass, and all 13 mine scenarios, `mine-look` and `mine-look-monster` with their stored pictures among them.

## Not run

- A real window. `window.rs` was moved onto `Running` and is compiled, but no test drives it: taking and giving back the pointer, fullscreen, focus, and the frame time in a window are untried.
- The sound device: `open_sound` was not called.
- Linux, WARP, debug tests, a GTX 1080.
- `package.py` on the starter: only its own tests ran.

## Open

- **For steps 14 and 15:** a start is only a name, and the game finds its level itself. Play must begin from the level as it is now, saved or not, so the editor needs a way to hand over the text. Two ways: write the level to a folder under `work/editor/` and tell the game that folder through `Options`, or give `sim_at` and `level` the text. The first also serves the separate window of step 15.
- `Game::new` cannot fail, so `sim_at` runs once before it to give an error in words. A named level is therefore built twice.
- The tool server's games (`tickora_mcp::Playable`) start from a seed only. A scenario on a named level needs the same there.
- A game that puts a new `Stage` in place, as the mine's `begin_at` does, loses the level's mark; the mine has none.
- The editor does not draw the letters of `tiles`; the cellar shows its lamps on an empty grid and one warning. A game would have to say what a letter looks like.
- The editor does not know that this game hangs a bulb under a lamp that points down, so it shows the light only.
- The tool server plays the first level only. A level that cannot be played stops the game with a message; in the tool server that ends the program, as a broken `layout.txt` did.
- `tickora-editor` opens the first level of a project. There is no way in its window yet to open the second one: to see the empty room, name it in `tickora.json`.

## Next step

Step 13 is done. Step 14 of `docs/design/editor.md` comes next: Play inside the view. Begin with a failing test in `crates/tickora-editor/tests/` that plays the starter through `tickora_app::Running` from a changed, unsaved level and compares its replay hash with the same keys played with no window. First add the way to hand over the level, see "Open".

When Felipe allows a window: `cargo run --release -p tickora-app --example one_room -- --start hall`, then the mine, then `cargo run --release -p starter-game -- --start empty_room`. Check that a click holds the mouse, Esc and Alt+Tab give it back, a click goes on, and the sound pauses with the game.
