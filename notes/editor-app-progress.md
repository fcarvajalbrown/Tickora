# Editor step 12 progress

`tickora-app` runs a game that does not own a window, and levels are named starts. Current state only.

## What is there

- `Running<G>` in `crates/tickora-app/src/running.rs` is a game with its loop, sound, mouse, pause and session. The game window of `run` now holds one, so window and editor share one loop. The README's part "A game without a window of its own" says how a host uses it.
- It never touches a pointer: `key`, `click`, `focus` and `frame` answer with an `Action`, and the host says with `hold_mouse` what it did. A game that pauses itself inside a tick now also gives the pointer back, in the window too; before, it stayed held.
- `Game::starts` lists the names, `--start NAME` picks one, `Options::start` hands it to `Game::new`, and `Stage::started_at` keeps it for the session. A name that is not listed, a level that cannot be built, and a game that lists a start and begins elsewhere are errors in words.
- `Game::level(start)` gives the bytes a level is built from. The session's `.txt` keeps their hash as `level=`, and `--replay` says when the level has changed. Old sessions without that line read as before.
- `examples/one_room` has two levels, `room` and `hall`. The mine lists no starts, so its command line is as it was.
- The headless measure keeps its own loop, because it times each part.

## Checked

- `one_room` through `Running` gives replay hash `8637e8e649a5c18c`, the one the code before this step gave for the same keys. The test pins it.
- The mine, old build against new: `--help` the same; two sessions saved by the old build match in the new one; the 50 pictures of `coal-mine --example screens` are byte for byte the same; the test sessions have the same hashes. A test plays the mine through `Running` and gets the sidecar of the direct run.
- Frame time of the mine with `--headless` at 1920x1080, three runs of 8 s each in turns, other builds running: medians 4.33, 3.08, 3.75 ms before and 3.35, 3.22, 3.89 ms after. No difference can be seen.
- Thirteen faults put in on purpose each failed at least one test.
- Every scenario of the mine, the lighting room and the arena passes, `mine-look`, `mine-look-monster` and `lighting` with their stored pictures among them. The workspace tests do not run these files.
- The workspace tests in release on Windows and the graphics card: 1,098 passed, none failed, 1 ignored. Clippy over the workspace with `-D warnings` and rustfmt are clean.

## Not run

- A real window. `window.rs` was moved onto `Running` and is compiled, but no test drives it: taking and giving back the pointer, fullscreen, focus, and the frame time in a window are untried.
- The sound device: `open_sound` was not called.
- Linux, WARP, debug tests, a GTX 1080.

## Open

- **For steps 13 to 15:** a start is only a name, and the game finds its level itself. Play must begin from the level as it is now, saved or not, so the editor needs a way to hand over the text. Two ways: write the level to a folder under `work/editor/` and tell the game that folder through `Options`, or give `sim_at` and `level` the text. The first also serves the separate window of step 15.
- `Game::new` cannot fail, so `sim_at` runs once before it to give an error in words. A named level is therefore built twice.
- The tool server's games (`tickora_mcp::Playable`) start from a seed only. A scenario on a named level needs the same there.
- A game that puts a new `Stage` in place, as the mine's `begin_at` does, loses the level's mark; the mine has none.

## Next step

Step 12 is done. Step 13 of `docs/design/editor.md` comes next: give the starter in `templates/starter/src/game.rs` `starts`, `sim_at` and `level` that read `levels/<name>.level.json`, as `crates/tickora-app/examples/one_room/main.rs` does with its two maps, and keep its scenarios and pictures byte for byte.

When Felipe allows a window: `cargo run --release -p tickora-app --example one_room -- --start hall`, then the mine. Check that a click holds the mouse, Esc and Alt+Tab give it back, a click goes on, and the sound pauses with the game.
