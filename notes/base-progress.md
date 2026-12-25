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
