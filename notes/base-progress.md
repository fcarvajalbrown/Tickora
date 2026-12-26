# Progress of the base work

## Item 1: a person's own models and sounds

What it does: `docs/design/own-files.md`. Choices for Felipe: `notes/overnight-decisions.md`, "Your own models and sounds".

Commands, from the worktree, with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/verify`, `CARGO_INCREMENTAL=0`:

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-audio -p tickora-render -p tickora-assets
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-level -p tickora-project -p tickora-mcp -p tickora-editor
bash tools/build/gnu-env.sh cargo run --release -p tickora-new -- own-files-trial --path work/own-files
```

The trial with real files is in `C:/Projects/Tickora/work/scratch/own-files/trial`: `cargo run --release --bin own-files-trial-mcp -- doctor`, and the scenario `scenarios/own.json` for the picture.

Open:

- The sound of MP3 and OGG has not been compared between Windows and Linux.
- Starting gets slower with big files. On a machine busy with other builds, a run of the trial took 14 to 30 seconds, and 6 to 31 without the added models and sounds (six runs each, middle values about 17 and 10). Five minutes of music alone made no difference that could be told from the noise. Measure again on a quiet machine, and a debug build too, which was not timed.
- Every file in the folders is loaded, used by a level or not.

Next step: time `AssetSet::load_what_works` on the trial's `assets` folder with nothing else running; if pictures are the cost, load only what the levels name or decode on several threads.

## Item 2: placed things become solid, physics steps 22 and 23

What it does: `docs/design/physics.md`. Choices for Felipe: `notes/overnight-decisions.md`, "Placed things become solid".

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-physics -p tickora-collision -p tickora-project
bash tools/build/gnu-env.sh cargo run --release -p tickora-collision -- templates/starter --check
```

The second says "missing or old" and fails, because the starter's files are not committed.

Open:

- The player and the creature in games still walk through placed things. Only the physics crate stops: a body as wide as the player, swept at the audit's cube, stops at 415 cm.
- Nothing of this item has run on Linux. The hash of the starter's empty room is pinned, so its test there tells whether the bytes match.
- The cellar's walls are a tile map, which the builder leaves out with a warning.
- Every wall of the starter gives the warning for places thinner than 5 cm. Nobody has checked whether those places matter.
- A trace against a triangle can be up to 0.16 cm off.
- `python -m unittest tests/tools/test_linux_check.py` fails on Windows. This item changed neither the test nor the script it tests; not looked into. The rest of `tests/tools` was not run, apart from `test_package.py`, which passes.
- The first run of the whole workspace had one failure, in `tickora-editor --test look`: a choice was taller than its row. After the fix all tests of the editor pass; the other packages were not run again.

Next step: physics step 24, `crates/tickora-physics/src/character/mod.rs` and `character/ground.rs`, starting with the tests listed in its row.

## Item 3: the walking player and rooms, physics steps 24 and 25

What it does: `docs/design/physics.md`, "The player and creatures". Choices for Felipe: `notes/overnight-decisions.md`, "The walking player and the game rooms".

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-solver -p tickora-physics -p rooms
bash tools/build/gnu-env.sh cargo run --release -p tickora-collision -- crates/rooms --check
```

From `crates/rooms`, `cargo run --release --bin rooms-mcp -- scenario --record scenarios/look.json` writes seven pictures to the ignored `work/rooms/`.

Open:

- Linux: not run. `HASH_AFTER_20_000_TICKS` in `crates/tickora-physics/tests/character.rs` and the two hashes in `crates/rooms/scenarios/round.json` come from Windows.
- Felipe has not walked through `rooms`. The window was not opened; its keys are tested without one.
- The starter, new games and the mine still let the player through placed things.
- Changing a level needs a run of `tickora-collision`. The game does not notice an old file, only the test does.
- `README.md` still says that there are no slopes and no jumping. Left for Felipe's writing pass.

Checked on Windows: the whole workspace in release, 1,893 passed, none failed, one ignored; `character.rs` in debug with 20,000 random ticks; the four wrong changes to `mover.rs` in `mutations.json` are caught; clippy and fmt clean.

Next step: physics step 26, `crates/tickora-physics/src/character/climb.rs`, starting with the tests in its row. Step 28 does not depend on it.

## Item 4: placed things stop the player and the creature in the starter

What it does: `docs/design/physics.md`, "As built in the starter". Choices for Felipe: `notes/overnight-decisions.md`, "Placed things stop the player and the creature in the starter".

`templates/starter` is no member of the workspace, so its tests run in a copy:

```
bash tools/build/gnu-env.sh cargo run --release -p tickora-new -- starter-game --path work/starter-check
cd work/starter-check && cargo test --release && cargo clippy --release --all-targets -- -D warnings
```

`cargo run --release -p tickora-collision -- templates/starter` renews the committed `empty_room.tkc`; the same with `crates/rooms`.

Open:

- Linux: not run. The bytes of the `.tkc` files and all hashes come from Windows.
- The creature exists only in levels of letters, since the level has no kind for it (charge 1). There it goes round placed models; in a level without letters there is none.
- The creature jumps up a step in one tick in the picture; the player's eye is smoothed, its body is not.
- A flask can be taken and the door opened through a placed wall.
- Its paths are found on one height for each square of 40 cm, so a bridge over a walkway gives it only one of the two.
- 60,000 points at most, about 100 by 100 m; beyond that it keeps to a part and the game says so.
- A tick with the creature took 0.41 ms at the 99th percentile on a busy machine; the design allows it 0.35. Step 29 measures properly.
- The packaging tool takes the `.tkc` files along, but does not notice an old one; the game then makes it again on the player's machine.

Checked on Windows: the audit repeated in the starter's empty room, a 1 m cube at x 500 and 150 ticks from x 150: he stops at 420, and with `collision` `none` he reaches 750. The whole workspace in release, 1,901 passed, none failed, one ignored; the starter's 32 tests in a copy; clippy and fmt clean on both.

Next step: physics step 26, `crates/tickora-physics/src/character/climb.rs`. For the starter first: step 27, a trace in `Cellar::action`, so that nothing is taken through a wall.

## Item 5: saving and loading

What it does: `docs/design/saving.md` and ADR 0014. Choices for Felipe, all open: `notes/overnight-decisions.md`, "Saving and loading".

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-core -p tickora-physics -p tickora-mine -p tickora-app -p tickora-mcp
```

The starter's tests run in a copy, as in item 4; `tests/saving.rs` there has the saves.

Open:

- Linux: not run. Whether a save made on Windows goes on the same there is not known.
- Nobody has played it in a window or heard the sound after a load. The menu was driven by tests and drawn without a window.
- The time to write a save, and the size of one after hours of play, were not measured. The window writes it between two ticks.
- The coal mine's state can be saved and loaded, in tests and by an agent, but its own menu has no Save or Load yet. The same goes for `rooms`.
- Nothing in the cellar shows where to save except the text.
- How HPL3 writes its save files was not looked up.
- The editor and level pictures draw a checkpoint as a box and a save place as an icon.

Checked on Windows: the audit's charge repeated, in the starter through its tool server: saved at tick 300, loaded in a new process, 600 ticks on, the same state and replay hash; a damaged copy refused by name and the running game untouched. In fresh processes, 600 ticks after a load at a random tick: 40 seeds in the core, 40 in the mine, 24 in the starter, with and without physics. No golden and no pinned hash changed. The whole workspace in release: 1,918 passed, one failed, one ignored. The failure was a count of the objects in the sample level, which has two more now; after the fix all editor tests pass, and the other packages were not run again. The starter's 44 tests, clippy and fmt pass.

Next step: the coal mine's menu. Put `Saves` and `Stage::load` behind Load in `crates/coal-mine`, as `templates/starter/src/game.rs` does, once Felipe has answered how the mine should save.

## Item 6: mouse buttons and the wheel; controllers wait for Felipe

What it does: `docs/design/app-crate.md`, "The mouse". Questions for Felipe: `notes/overnight-decisions.md`, "Controllers and changing keys, for Felipe to answer first".

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-app
```

Done: every mouse button down and up, and the wheel, reach a game through `Game::button` and `Game::wheel`. A test game holds, drags and lets go of a door, and its recording replays to the same hashes. With the old window code and without the release on lost focus, one test each fails.

Open:

- Controllers, changing keys and prompts by device: built later, in item 8.
- No shipped game uses `button` or `wheel` yet, so no recording of the starter or the mine holds them.
- Closed in item 9: the editor's Play hears every button and the wheel.
- Linux: not run. No real mouse was tried, since no window was opened.

Checked on Windows: the whole workspace in release, 1,923 passed, none failed, one ignored; the starter's 45 tests in a copy; clippy and fmt clean. No hash and no golden changed.

Next step: see item 8.

## Item 7: tests that can see (charges 10, 11, 12)

What it does: `docs/screenshots.md` ("The text of the game", "Golden screenshots"), `docs/research/tolerance-presets.md` ("The dark"), `crates/tickora-app/README.md` ("Command line"). Choices: `notes/overnight-decisions.md`, "Tests that can see (base item 7), for Felipe to confirm".

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-render -p tickora-app -p tickora-mcp -p tickora-mine-mcp -p coal-mine -p rooms
coal-mine --measure 60 --headless --windowed-size 1920x1080 --replay PATH
```

The audit's evidence, repeated:

- Dark: 63.2% of the creature's picture painted black. The scenario now fails, "in the dark, seen with both pictures brightened". The unpainted pictures of the mine, the arena and the lighting room pass on this PC's card.
- Text: the agent's picture in the mine shows "E Stop generator" and the fuel cans; `overlay` false gives the picture alone. In the starter the text equals the window's at every tick of the winning run.
- Speed, RTX 3060, 1920x1080, a recorded run of 1,353 ticks to the creature: median 5.5 ms, 99th percentile 9.6 ms, hashes equal. Making the shadow casters takes the processor 0.559 ms, against 0.000 standing still. On the card: shadow maps 0.019 ms, contact shadows 0.523, surfaces 1.153, fog 0.225, bloom 0.084, grade 0.072, text 0.007. Another program was compiling, so these are rough.

Open:

- Nothing was measured on a GTX 1080. These figures do not show that the mine reaches 30 frames a second there.
- On the software adapter of this PC the glow around lamps is missing, so `mine-look` and `mine-look-monster` fail there. They fail the old comparison too, and the bloom test already failed there before this branch. Cause not found.
- Subtitles do not exist in the engine. The pause menu, settings and title are not in the agent's picture.
- Linux: not run. Its goldens were only compared with the Windows ones.

Checked on Windows: the whole workspace in release, 1,934 passed, none failed, one ignored; the starter's 45 tests in a copy; clippy and fmt clean on both. No golden, scenario or pinned hash changed. At the starter's door the agent's picture shows "E open the door".

Next step: see item 8. Also open: look for the missing glow on the software adapter: `TICKORA_ADAPTER=software`, test `bloom_spills_light_around_a_source_above_the_threshold` in `crates/tickora-render/tests/atmosphere.rs`, code in `crates/tickora-render/src/renderer/post.rs`.

## Item 8: the second list of findings

What it does: `docs/design/saving.md`, `docs/design/physics.md`, `docs/design/app-crate.md` ("Controllers and named actions"). Choices: three headings with "(base item 8)" in `notes/overnight-decisions.md`.

```
bash tools/build/gnu-env.sh cargo test --release -j 3 -p tickora-app -p tickora-play -p tickora-physics -p tickora-collision
coal-mine --measure 600 --headless --windowed-size 1920x1080 --replay PATH
```

| Finding | Result |
| --- | --- |
| The game stands still while it writes the recording | right, repaired. At two hours of play the tick spends 0.03 ms on it, 0.08 at worst, where waiting for the disk took 31.6 ms and 5.5 s at worst |
| A flat wall is solid from one side | right, repaired. The player stops on both sides, with `auto`, `box` and `convex`; a start inside a closed model is refused by name |
| Detailed models placed several times | right, repaired in part. Twelve statues of 180,000 triangles open in 1.2 s, against 71.8 s in the audit, with a different statue. Walking against one still takes 15 to 16 ms a tick, so the build warns above 20,000 triangles |
| No controllers | right, built. Felipe answered through the UI, `notes/overnight-decisions.md`, "Answers given earlier" |
| No reading on a GTX 1080 | right, blocked: there is no such card here |
| Four faults no test caught | right. With all four put back, the four new tests fail |

Open:

- No real controller was tried, and no window was opened. The dead zone and the look speed of the stick were never felt by hand.
- A controller works only the menus of the coal mine and of `rooms`. No vibration.
- The reading on a GTX 1080: run the second command above there with a saved session of the mine.
- Linux: not run, so `--features controllers` was never built there.
- `python tools/package/package.py` was not run after it learned about controllers.

Checked on Windows: the whole workspace in release, 1,962 passed, none failed, two ignored; the starter's 53 tests in a copy; clippy and fmt clean on both. No golden, scenario or pinned hash changed. Without the release on unplugging, two tests fail.

Next step: Felipe plays the starter with a real controller and says whether the dead zone (20%) and the look speed (180 degrees a second) feel right. Then give the coal mine named actions, `KEYS` and `key` in `crates/coal-mine/src/play.rs`, as `templates/starter/src/game.rs` does.

## Item 9: joined with the editor and the mine

`overnight/merge` is merged up to 2f417fe. Choices: "The engine base joined with the editor" in `notes/overnight-decisions.md`.

| What | Result |
| --- | --- |
| Play in the editor's view | hears every mouse button, the wheel and controllers. Tests hold the same hash in the view, in its own window and in the replay |
| A floor dragged beside the starter's room | the walls are solid now, so he stops at them (770). With two walls taken out he walks onto the new floor and falls off its end |
| `Hunter` | walks any `Place`. The mine hands over its tiles, as before |
| Saves | hold the hunter, the director, the Hide, props, crank and belt; `crates/tickora-mine-mcp/tests/saving.rs` saves and loads eight scenarios at 24 ticks each |
| A level changed in the editor | its solids are built again on each change. In the starter's empty room, in release, the frame after a change took 12 to 19 ms with everything in it |

Changed pins: only the solid file and fingerprint of the starter's empty room, because `overnight/merge` generates the walls and barrels with other triangles. No scenario hash changed. `crates/tickora-render/tests/pictures/creature_in_the_dark` keeps the old picture of the monster, on which the test of the dark was measured; the new monster stands in the light.

Open:

- The solid build of a large level at each change in the editor was not measured, only the starter's.
- `Hunter` on the points of physics has no test and no game that uses it.
- `--features controllers` was never built on Linux: `libudev-dev` is missing in the WSL here.
- egui names five mouse buttons, so further ones reach a game only in its own window.

Checked at d241217; after it only the notes and eight rows in the solver's tables changed.

| Check | Windows | Linux |
| --- | --- | --- |
| Whole workspace, debug | 2,256 passed, none failed, 4 ignored | 2,261 passed, 1 failed, 4 ignored |
| Whole workspace, release | 2,262 passed, 1 failed, 4 ignored | 2,260 passed, none failed, 4 ignored |
| New game built, played and drawn (ignored test) | passed | not run |
| The starter's editor test | 5 passed | not run |
| Python tools | 258 run, 3 skipped, none failed | not run |

- Windows release: `a_full_screen_program_resized_ten_times_looks_like_a_fresh_one` in the editor's terminal failed once, with other builds running. It passed in 4 later runs of that file. vi missed the last change of size; the cause was not looked for.
- Linux debug: `two_thousand_objects_are_dropped_without_a_long_wait` took 33.6 s where 20 are allowed, during a Windows run. It passed alone.
- An earlier Linux pass was thrown away: another check had switched the shared folder, and the log came from the branch of the dream. Send a log through `| cat` too, since `wsl.exe` writes both outputs over each other in a file.

Done in item 10: the dream and the Mare.

## Item 10: joined with the dream and the Mare

`overnight/merge` is merged up to d871d0d.

| What | Result |
| --- | --- |
| Saves | hold the dream as one part inside the mine's save: the number its layout is drawn from, the lamp's charge, its world, map and sounds. `saving.rs` has `mine-dream` in its list, and saves at every change of state: in the cage, while she sleeps, walks, rears, hunts, after she falls, with the gate open and after he wakes, and while he falls asleep after `mine-win` |
| The demo's menu | has no Save or Load, as Felipe chose |
| The agent's screenshots with text | drew the end screen over the whole dream, because they took the win of the mine for the end. They now match the window, which `overlay.rs` compares |
| `Hunter` | the ear that hunts at once, on any `Place` |
| Pipelines outside the lock | one, in the test `shared_device.rs`, now under `GraphicsDevice::build`. The engine had none |
| Controllers on Linux | a step in the debug job of `ci.yml`, not proven until GitHub runs it. GitHub runs only `main`, `overnight/playable-mine` and pull requests |

No hash and no golden changed in the join. The pairs of pictures in `dark.rs` went from 44 to 50, for the six of the dream.

Checked at 97ed9af; after it only notes changed. No test failed, so none was repeated.

| Check | Windows | Linux |
| --- | --- | --- |
| Whole workspace, debug | 2,293 passed, none failed, 4 ignored | 2,289 passed, none failed, 4 ignored |
| Whole workspace, release | 2,291 passed, none failed, 4 ignored | not run |
| New game built, played and drawn (ignored test) | passed | not run |
| The starter's editor test | 5 passed | not run |
| Python tools | 260 run, 3 skipped, none failed | not run |

In history, 64d7ec0 holds empty copies of `ci.yml` and `shared_device.rs` by a mistake in how the join was split into commits; 56e748f and 97ed9af put them back whole. When bisecting, skip 64d7ec0 and f1c1ffc.

Next step: none for the join. When GitHub runs `ci.yml`, read the step "Lint and test the controllers on Linux".
