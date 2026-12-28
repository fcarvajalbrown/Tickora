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
| 10 | Done | `looked_at` in `crates/tickora-play/src/interact.rs`, `crates/tickora-objects/tests/hand.rs`: the one looked at wins, none through a wall |
| 11 | Done | `crates/tickora-objects/tests/doors.rs`: the order of the events, `events` ignores Use, 140,000 random ticks without an overlap, 40,000 ticks of the real `CharacterMovement` that never goes through a shut door, a load on every tick, pinned hashes |
| 12 | Done | `tests/lamps.rs`: a lamp put out by a function no longer lights the player, asked through `stalker::sees`; reach, wall, cone, fade, flicker. `tests/sounds.rs`: a missing sound finishes after 60 ticks, noises once a second, a load on every tick |
| 13 | Done | `tests/notes.rs` and `tests/oil.rs`, each with `stops` and `goes_on`: 600 ticks of an open note change no hash with `stops`, and a waiting call keeps its ticks; pinned hashes for both ways |
| 14 | Done | `crates/tickora-objects/tests/points.rs`: of three doors, locking one closes only its own points; points start from each placed creature; two floors above each other are told. The pinned hash of the letter cellar is unchanged |
| 15 | Done | `crates/tickora-objects/tests/creatures.rs`: stops, opens and breaks from both sides; eight give one pinned hash, also with a load on every tick; one walks to a sound object; 8,000 ticks with doors moved at random, no leaf meets a creature and none goes through a shut door |
| 16 | Done | `crates/tickora-objects/tests/saving.rs`, 13 tests: 1,000 saves, two saves also after a load, and saves with a call waiting, a door half open, a note read, a creature on its way, one that gave up on a door and one right after a door was locked, each with the same hashes afterwards |
| 17 | Done | `templates/starter/tests/things.rs` and the two `small_room` scenarios: won with the key, lost to the creature, saved ten times on the way with the same hashes afterwards; the letter cellar keeps its pinned hash |

What steps 8 and 9 leave open: no game calls `tickora-objects` yet, the starter does so in step 17. The fingerprint of a recording holds the kind files but not yet the scripts, which belongs there too. Save places and checkpoints are placed and can be switched, and their other actions only leave a line in the trace.

Not built yet, though the design puts it near: `tickora_read_script` and `tickora_write_script` (step 23), and the warnings that need the functions or the project file (steps 6 and 16). The warnings of a level reach an agent through `tickora_open_project` and `tickora_list_objects`; the editor does not show them yet (step 20).

## What the first compile of steps 10 and 11 showed

They compiled and passed clippy as written; `cargo fmt` changed two files.

- Events of Use ran in the same tick, against rule 1 of the design. The two random tests of the doors failed because of it. Mended in `stages.rs`: only the events of the last tick run (`events_of_the_last_tick`).
- The random test of the double door met the player too seldom for its own guard. The player now walks in a smaller room there; the guard is unchanged.
- `after` did not count calls that a full tick had put off, and functions of events had no limit. Both have one now, 256 and 4,096, with a mistake in the trace. Tests: `calls_that_a_full_tick_put_off_count_as_waiting_calls` in `tests/scripts.rs`, `events_pile_up_to_a_limit_and_the_trace_says_what_is_dropped` in `tests/order.rs`.
- The lamp is called `placed_lamp` in saves now, so it does not clash with the starter's `lamp`. Doors are `placed_door`, sounds `placed_sound`.
- Six pinned hashes, the same in debug and release on Windows: `SAME_SWITCHES`, `SAME_WALK`, `SAME_SCRIPTS`, and new `SAME_WANDER`, `SAME_WALKERS`, `SAME_NOTES`. Linux has not been run.

## What steps 12 and 13 leave to others

- No game draws, plays or fills anything yet: `brightness`, `playing`, `page` and `oil_ticks` are there for steps 17 and 18, `lights_the_player` for step 15.
- The game has to leave out physics, player and creatures while `Objects::stands_still`, and hold the player still while `is_reading`. The tests drive a small game of their own.
- `Setup::sound_ticks` has to come from the decoded files, through `ticks_of_samples`. No test reads a real sound file.
- The starter plays every kind, so the editor lists them all under *Add*.

## What steps 14 and 15 leave to others

- The starter calls none of it yet (step 17). It has to call `place_creatures` before the first tick and before loading, and `move_creatures` between its own moves and `look_around`.
- `Objects::sounds` names files without a place. Doors and creatures need one once the starter plays them, so step 17 has to add it.
- The warnings of `place_creatures` reach the game only. The editor and an agent see them when the points are found there too.
- What the review of steps 10 to 13 found is mended, see the table in `notes/review-objects.md`. `using_the_save_place_writes_a_file_that_loads_back` was a fault of the test alone: "Saved." is said only after the file is whole, but the test counted all text on the screen, and the opening words, 6 seconds long, were gone when a loaded computer wrote slowly. It now looks only where the words about a save are written.
- Eight creatures cost 0.14 ms a tick in release on the Ryzen 5 5500, in four rooms of 1,000 squares in all, while other work ran (`what_eight_creatures_cost_in_a_tick`). The cost grows with the points of a level, because each creature looks over all of them.

## Step 16, save places and checkpoints

Built in `crates/tickora-objects/src/saving.rs`, with its tests in `tests/saving.rs`. Before it, the debug tests of `tickora-objects` ran on the branch that joins both sets of mends: 103 pass, 0 fail, 1 ignored, and no pinned hash moved.

- `Objects::wanted_saves` says what to write after the tick. The starter still uses its own `pass_checkpoints` until step 17.
- A save during a hunt waits (open question 6, taken as recommended and logged in `notes/overnight-decisions.md`).
- Saves tried by loading into a freshly opened level and comparing 600 ticks: a call waiting with a door half open and a note read, also with the note open; a creature on its way; one that gave up on a door; a door locked or unlocked in that very tick. The distances kept between ticks change nothing after a load.
- The components of save places and checkpoints are registered only when a level has them, so no pinned hash changed.
- The test game in `tests/support` now saves the physics too, as a game does. `it_gives_up_on_a_door_that_something_holds` no longer puts its crate back by hand after a load.
- `tickora_script::check` takes the `saving` of the project. The editor and the agent do not call `check` yet.

## Step 17, the starter plays them

`templates/starter/src/things.rs` holds the placed objects of a level and calls the stages; `cellar.rs` runs them in the order of the design. A level drawn with letters plays its old code and keeps its hashes, and names other things that do nothing there. The new level is `levels/small_room.level.json` with `small_room.rhai`; `scenarios/small_room_win.json` and `small_room_lose.json` win and lose it.

- `Objects::sounds` gives each sound with its place now.
- `scripts_for` in `tickora-project` reads the scripts a level can use. The print of a level in a recording holds them.
- `check` runs when the starter opens a level, and what it finds is among the warnings of the level.
- A level without letters whose floors have no shape gets walls and ground from its squares once a door, key or other thing is placed in it.
- Finding the points of the creatures is done again at every restart (R), inside that tick. It was not measured.

Left to step 18: nothing of `Objects` is drawn or heard. That is door leaves, lamps going out (`brightness`), the creature, keys, notes (`page`), lines (`said`), the text of an ending, `sounds` and `playing`. The editor's `NOT_PLAYED_YET` stays until then. The key and the note of the small room have models of their own since step 25.

## Checks of steps 16 and 17

On Windows, on the code of step 17. `cargo fmt --check` and clippy with `-D warnings` on the six crates below pass. No pinned hash was changed.

| Tests | Result |
| --- | --- |
| `tickora-objects`, debug and release | 116 pass, 1 ignored, in each |
| `tickora-play`, `tickora-script`, `tickora-project`, `tickora-mcp`, debug | 70, 34, 87 and 132 pass |
| `starter-game`, debug | 67 pass, and 5 of `editor` with `--features editor` |
| `tickora-new`, `tickora-editor`, `tickora-mine-mcp`, and everything on Linux | Not run |

## Checks of the mended creatures

Faults 1, 2, 3, 4 and 6 of `notes/review-creatures.md`; causes, mends and the cost are there. On Windows, at the last code of branch `overnight/creature-mends`.

| Check | Result |
| --- | --- |
| `cargo fmt --check`, clippy with `-D warnings` on `tickora-physics`, `-play`, `-objects`, `-mine` and `starter-game` | Pass |
| Debug tests of the same five, `tickora-script` and `tickora-project` | 564 pass, 0 fail, 1 ignored |
| `tickora-objects` in release | 96 pass, 0 fail, 1 ignored |
| Pinned hashes | `SAME_EIGHT` is new, because the saved state of a creature holds more. No hash of the mine or the starter changed |
| Linux | Not run |

## Checks of steps 14 and 15

On Windows, at the code of ae4e945; only notes changed after it.

| Check | Result |
| --- | --- |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| Debug tests of `rooms`, `starter-game`, `coal-mine`, `tickora-assets`, `-collision`, `-editor`, `-level`, `-mcp`, `-mine`, `-objects`, `-physics`, `-play`, `-project`, `-script` | 1,098 pass, 1 fails, 3 ignored |
| `ctrl_c_stops_a_program` of `tickora-editor`, the one | Passes when `tools/build/with_ctrl_c.py` starts the test program itself; through `bash` and `cargo` it still fails from a shell that ignores Ctrl+C |
| Debug tests of `tickora-app`, `-playtest`, `-mine-mcp` | 133 pass, 1 ignored |
| `tickora-objects` in release | 87 pass, 1 ignored, with the same pinned hashes as in debug |
| `tests/tools/test_package.py` | 10 pass |
| Linux | Not run |

## Checks of steps 10 to 13

On Windows, at the code of 2a9bcb7; only notes changed after it.

| Check | Result |
| --- | --- |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` | Pass |
| `tickora-objects`, debug and release | 65 pass in each, with the same pinned hashes |
| Debug tests of `rooms`, `starter-game`, `tickora-assets`, `-collision`, `-editor`, `-level`, `-mcp`, `-mine`, `-objects`, `-play`, `-project`, `-script` | 938 pass, 2 fail, 2 ignored. The recordings of the mine are among those that pass |
| `ctrl_c_stops_a_program` of `tickora-editor`, one of the two | Passes through `tools/build/with_ctrl_c.py`; the shell of the first run ignored Ctrl+C |
| `using_the_save_place_writes_a_file_that_loads_back` of `starter-game`, the other | Not mended. Failed once at line 394 while other builds ran, then passed 8 times out of 8 run by itself. It compares how much text is on the screen before and after a save of unknown length; the likely cause is that other text faded meanwhile. The starter does not use `tickora-objects` |
| `tickora-mine-mcp`, Linux | Not run |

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

## Mends after the second review

The two faults and their causes are in `notes/review-objects.md`. A door held from both sides at once, and slow doors against loose things, are now tried in `crates/tickora-objects/tests/doors.rs`. On Windows `cargo fmt --check` and clippy of `tickora-objects` pass, the debug tests of `tickora-objects`, `tickora-script`, `tickora-project` and `starter-game` pass (270, 1 ignored), and `tickora-objects` in release (94, 1 ignored), with no pinned hash changed. Linux was not run.

Then the tests of `tickora-project`, `tickora-script`, `tickora-objects`, `tickora-level`, `tickora-mcp` and `tickora-editor` on Linux, through `tools/build/linux-check.sh` with `TICKORA_LINUX_TREE=tickora-base`. The three pinned hashes of `tickora-objects` have to come out the same there. If `real_results_match_the_output_schemas` of `tickora-mine-mcp` fails again, time it alone here and at 0a3ce06, and mend it if it is ours.

## Mends of the review before main

On `overnight/fixes`, for "files 0" to "files 4" and "scripts 1" to "scripts 3" of `notes/review-before-main.md`. "scripts 0" is not part of it. Each test failed before its mend.

| Fault | Test |
| --- | --- |
| files 0 | `save_as_never_writes_over_a_script_that_is_already_there`, `crates/tickora-editor/tests/menus.rs` |
| files 1 | `a_kind_file_that_no_longer_fits_an_object_is_told_and_the_project_opens`, `crates/tickora-project/tests/kinds.rs`; the game in `templates/starter/tests/levels.rs` |
| files 2 | `an_object_of_a_name_the_engine_took_says_what_to_rename`, `crates/tickora-project/tests/kinds.rs` |
| files 3 | `a_script_file_with_an_unsuitable_name_is_told_and_the_project_opens`, `crates/tickora-project/tests/scripts.rs`. Two names that differ in case are tested in `src/script.rs` without a disk |
| files 4 | `an_added_object_keeps_the_rows_its_kind_brings`, `crates/tickora-editor/tests/menus.rs` |
| scripts 1 | `a_helper_that_a_running_function_calls_wins_and_unlocks`, `crates/tickora-script/tests/check.rs` |
| scripts 2 | `the_second_value_of_a_helper_is_what_its_callers_give` and `an_object_given_to_a_helper_may_be_what_it_unlocks`, same file |
| scripts 3 | `functions_keep_their_lines_after_a_text_with_a_value_inside`, same file |

Debug tests on Windows of `tickora-project`, `tickora-script`, `tickora-editor`, `tickora-mcp`, `tickora-level` and `starter-game`: 599 pass, 1 fails, `ctrl_c_stops_a_program`, because the shell that ran them ignores Ctrl+C. Run directly under `tools/build/with_ctrl_c.py` it passes. `tickora-objects`, `tickora-collision` and `rooms`: 42 pass. Clippy with `-D warnings` on the changed crates and the starter, and `cargo fmt --check`, pass. Linux and release builds were not run.
`C:/Projects/Tickora/target/verify` is shared by several worktrees, and cargo may take a crate that another tree compiled there for this one's. It happened here: tests ran against an older `sound.rs`. Touch the `src/lib.rs` of the crates before a build there, or give each tree a target folder of its own.

## Mends of steps 16 and 17, and step 18

Written while builds were stopped: first the game, then a computer short of memory. **Nothing of it was compiled or tested after the mends.** One test run came before them and shows that the new tests failed on the old code: 5 in `templates/starter/tests` (`things.rs` 4, `saving.rs` 1), 1 in `tickora-objects` (`saving.rs`) and 1 in `tickora-script` (`check.rs`). Three of those also had faults of their own, mended since: the notes had no `model`, so the two note tests never reached what they check, and what `started` runs after "Start again" comes one tick later. The two tests of a use given back, `a_function_that_fails_while_playing_is_told_once`, `tests/drawn.rs`, `tests/shown.rs` and the tests in `page.rs` never ran.

Not done of step 18: the kept headless pictures of a note, a locked door and both endings; the voice of a note; the stand-in for a missing model has one size for everything; a placed creature is drawn at its place of the last tick, not between two. A key still looks like a flask.

Read once by somebody else, still before any build. Mended: `SoundId` was not imported in `sounds.rs`, so the starter could not compile; a placed sound with `reach` 0 was heard to 6 m and not everywhere; a sound that is no loop repeated for as long as a note stopped the world, and did not start over when it was played again. Built on Felipe's answers: a checkpoint among letters waits for the end of a hunt as well, and a creature reaches over a low locked door. Their tests never ran either. Not mended: the number of a placed sound is hashed and depends on which files lie in `assets/audio`, so a recording made before a sound file was added gives other hashes.

Next step: `cargo fmt`, then clippy with `-D warnings` and the tests of `tickora-app`, `tickora-objects`, `tickora-script`, `tickora-project` and `starter-game`, and mend what they find. Look whether `levels/small_room.tkc` changed. Then the pictures of step 18, and the Linux tests of `tickora-project`, `-script`, `-objects`, `-play`, `-physics`, `-level`, `-mcp`, `-editor` and `starter-game` through `tools/build/linux-check.sh` with `TICKORA_LINUX_TREE=tickora-base`; the pinned hashes have to come out the same.

## Step 27: the letters are gone (`overnight/no-letters`)

Done: code, tests, docs and new hashes. Run 52338466889 passed on 5064034c.

Mended after the check by a fresh reader: what to do with an old map is said to the end, also for kinds built on it and exits into it; a level whose floors all have `collision` `none` is told so; the test of muffled sound asks the game's own `Cellar::muffling`; boxes made from letters and the way round for sound left `tickora-objects`. A creature may again stand still for only 30 ticks in `a_creature_among_many_things_never_stands_in_one_and_never_stops_for_good`: 150 had no good reason, since its waiting timer can be read from its state.

## The panels Item and Meter

On `overnight/item-panels`, step 15 of `docs/design/remembering.md`; what they do and the six open choices are there under "The panels". All tests of run 52353789705 pass on Windows and Linux; that run failed only at `cargo fmt --check`, mended since. No picture of the panels and no real window has been seen.

Next step: a picture of each panel for Felipe, then a list of items in Details for `item` of a placed item and `opens_with` of a door, in `offer_lists` of `crates/tickora-editor/src/leads.rs`.
