# Task board

**Target: Amnesia: The Bunker's look. Read the `game-production-steps` skill before any work on a game.**

How it works: the `supervised-agents` skill. States: ready, working, to check, to build, to merge, done, waiting for Felipe. Branches are `overnight/<name>` unless written.

**A lot of code has never been compiled. No new features until it is built, in the order below, one build at a time, never while Felipe plays, only while he plays nothing and is away (his answer).**

| Order | First build of | Head | How | Then |
| --- | --- | --- | --- | --- |
| 1 | Final code for `main`, `merge` (code of eb44377) | | `cargo test --workspace --no-run` in `target/merge`, about 80 of 173 test programs exist; then the five groups, clippy, release on both systems, starter editor, `tickora-new`, Python | publish, then free `target/merge` if disk is short |
| 2 | Placed objects, `objects` | db79476 | ten commands in the checker's report, below | merge |
| 3 | Renderer detail, `detail` | aa8e41d | "To build and measure" in `docs/design/detail.md` | goldens, `detail_cost`, merge |
| 4 | Real surfaces, `surfaces` | merges detail first | its design page | pictures, frame time, merge |
| 5 | Creatures, `monsters` | 916ce28 | "To run, in this order" in `docs/design/detailed-creatures.md`: Rust, then bakes one at a time | `judge.py`, pictures for Felipe, merge |
| 6 | Textures and scans, `models` | 7fd47cf | tests, 2k sources, `rock` | picture for Felipe, merge |
| 7 | Editor views, `views` | 264983f | "To build and check" in `docs/design/editor.md` | conflicts with detail and live, merge |
| 8 | Levels, items, meters, `levels` | 4d1ad83 | `cargo test -p tickora-core -p tickora-project -p tickora-objects` | plan step 4 |
| 9 | Live editing, `live` | 57b5307 | its design page | merge |

Objects, first build in `work/trees/base` with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/verify`: touch the `lib.rs` files, `cargo fmt --check`, clippy and tests of tickora-app, -objects, -script, -project and starter-game with `-j 2`, release tests of -objects, `git status`, then Linux with `tickora-base`.

| Job | Done when | Waits for | Agent and branch | State |
| --- | --- | --- | --- | --- |
| README, rules and board on `main` (7c3ed17) | CI green, `main` moved | GitHub | main session, `docs/readme` | working. Then merge it here: conflicts in `README.md` and `gallery.jpg`, keep its two lines on the small creature and the dream |
| New roadmap in place, one short list of open questions | `ROADMAP.md` replaced, `notes/open-questions.md` holds only what is open | | Opus, `docs/roadmap` | working |
| Real surfaces | Before and after pictures, frame time, tests | builds, detail | `surfaces` 4bc489f | to build |
| Live editing with an agent (ADR 0021) | An agent's object appears in the open editor, tests | builds | `live` | to build |
| Polish the story version of El Chiflón: brackets are out | Builds, its tests and hashes pass, new pictures, then he plays it with headphones | builds | `pitch-mine`, list in its `docs/pitch-mine-polish.md` | to build |
| Check of editor views | Report, plain faults mended | | Opus checker, `views` | working |
| Both game ideas, side by side | `docs/games/` holds a plan Felipe can choose from | | Opus, `games` | working |
| Mine: stunned by a falling roof, slider for the view with its number | Tests and bot runs | final code published | | ready |
| New games: plain letters, effects on, lamp settings for bulb and flicker | Starter tests and picture | objects | | ready |
| Box around a lamp, every pixel of large screens | Tests, frame time | detail, surfaces | | ready |
| Build times | Several runs here and on the laptop, table in `docs/` | quiet computer | `tools/build/build_times.py` | to build |
| Study of The Bunker for the engine and the game | `docs/research/bunker-study.md`, private notes | public part now; Ghidra (`C:/tools/ghidra_12.1.4_PUBLIC`, Java `C:/tools/jdk-21.0.12.1+1`) when The Bunker is installed and he is away | Fable, `bunker-study` | working |
| Plan for the whole mine's look, pass by pass | `docs/design/mine-look.md` | | Opus, `mine-look` | working |
| Screenshots of The Bunker | About 10, outside the repository | The Bunker installed | | waiting for Felipe |
