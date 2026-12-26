# Task board

**Target: Amnesia: The Bunker's look. Read the `game-production-steps` skill before any work on a game.**

**While a game runs: agents only read, write and use git. No Python, tests or downloads, not even for seconds. Every brief says so. Hitman crashed at 03:32:37 while an agent repeated a memory-heavy Python test.**

How it works: the `supervised-agents` skill. States: ready, working, to check, to build, to merge, done, waiting for Felipe. Branches are `overnight/<name>` unless written.

**A lot of code has never been compiled. No new features until it is built, in the order below, one build at a time, never while Felipe plays, only while he plays nothing and is away (his answer).**

| Order | First build of | Head | How | Then |
| --- | --- | --- | --- | --- |
| 1 | Final code for `main`, `merge` (code of eb44377) | | `cargo test --workspace --no-run` in `target/merge`, about 80 of 173 test programs exist; then the five groups, clippy, release on both systems, starter editor, `tickora-new`, Python | publish, then free `target/merge` if disk is short |
| 2 | Placed objects, `objects` | db79476 | ten commands in the checker's report, below | merge |
| 3 | Renderer detail, `detail` | aa8e41d | "To build and measure" in `docs/design/detail.md` | goldens, `detail_cost`, merge |
| 4 | Real surfaces, `surfaces` (has detail aa8e41d inside) | 95d9751 | nine commands: check, then tests of -render, -assets, -mine, coal-mine, workspace, clippy, `graphics_shots -- --out work/surfaces 60` | pictures, frame time, merge |
| 5 | Creatures, `monsters` | 916ce28 | "To run, in this order" in `docs/design/detailed-creatures.md`: Rust, then bakes one at a time | `judge.py`, pictures for Felipe, merge |
| 6 | Textures and scans, `models` | 4e2317e | `scan_import --only walls --largest 1024` first and look at ten walls under a side lamp, then the rest, 2k sources (110 MB), `surface_bake`: commands in its design page | picture for Felipe, merge |
| 7 | Editor views, `views` (alone) or `views-detail` 3819c99 (with culling, after detail) | 8f02337 | "To build and check" in `docs/design/editor.md` | conflicts with detail and live, merge |
| 8 | Levels, items, meters, `levels` | 4d1ad83 | `cargo test -p tickora-core -p tickora-project -p tickora-objects` | plan step 4 |
| 9 | Live editing, `live` | 57b5307 | its design page | merge |

Objects, first build in `work/trees/base` with `CARGO_TARGET_DIR=C:/Projects/Tickora/target/verify`: touch the `lib.rs` files, `cargo fmt --check`, clippy and tests of tickora-app, -objects, -script, -project and starter-game with `-j 2`, release tests of -objects, `git status`, then Linux with `tickora-base`.

| Job | Done when | Waits for | Agent and branch | State |
| --- | --- | --- | --- | --- |
| Newer rules, roadmap, ADR 0021 and engine plans on `main` | CI green, `main` moved. README and rules of 7c3ed17 are out, all four runs green | GitHub | main session, `docs/readme` | working |
| The plot of the paid game stands in a public repository, on branches `games` and `merge`: `docs/games/`, `docs/design/hunter-mind.md`, `notes/open-questions.md` | He decides: keep it public or move it out. Not put on `main` until then | | | waiting for Felipe |
| Real surfaces | Before and after pictures, frame time, tests | builds, detail | `surfaces` 4bc489f | to build |
| Live editing with an agent (ADR 0021) | An agent's object appears in the open editor, tests | builds | `live` | to build |
| Polish the story version of El Chiflón: brackets are out | Builds, its tests and hashes pass, new pictures, then he plays it with headphones | builds | `pitch-mine` 3b135dc, list in its `docs/pitch-mine-polish.md` | to build |
| Mine: stunned by a falling roof, slider for the view with its number | Tests and bot runs | final code published | | ready |
| New games: plain letters, effects on, lamp settings for bulb and flicker | Starter tests and picture | objects | | ready |
| Box around a lamp, every pixel of large screens | Tests, frame time | detail, surfaces | | ready |
| Build times | Several runs here and on the laptop, table in `docs/` | quiet computer | `tools/build/build_times.py` | to build |
| Study of The Bunker, `docs/research/bunker-study.md`: public part done | Its text files and program read, ten changes ranked again | download complete (Steam pauses it while a game runs): wake agent a3a40515b01b2e089 | Fable, `bunker-study` | waiting |
| The hunter's mind, `docs/design/hunter-mind.md` | Step 0: bots measure deaths without a sign, hidden player found, length of a hide, quiet stretch, on today's mine | final code built | | ready |
| The hunter's mind: knock and listen, learning, putting out lamps | He reads the two minute hunt and says yes or no, then five choices: search ahead of a runner, hold roofs before the turn, vary its listening, creep on a held key, no pinning after four roofs | | | waiting for Felipe |
| All pieces joined, `joined` 44fd8dc, page `docs/design/joining.md` there (build order by crate) | Builds after rows 1 to 9, or in their place if he prefers one build; `pitch-mine` stays apart | builds | `joined` | to build |
| The joined renderer read as compiler and driver, cost of posing a creature | Faults mended on `joined`, what reading cannot prove is listed | | Fable, `joined` | working |
| Faults that belong to `objects`: `check.rs:821` (`runs`), starter `level.rs:490` and `:510` (`level_kinds`) | Seen in its build alone; already right on `joined` | builds | | ready |
| The mine's look, `docs/design/mine-look.md`: step 4, target picture, then the passes | Its tests run, ten "before" pictures taken, then the crushed gallery at final quality | builds of surfaces, detail, models | | to build |
| Screenshots of The Bunker | About 10, outside the repository | The Bunker installed | | waiting for Felipe |
| Which game (ADR 0017): step 1, idea | He reads `docs/games/choose.md` and picks; the pages recommend the mine. Then step 3: a grey-box test, do five people stop when the flame stands up? | | | waiting for Felipe |
| The gas night in the story mine | He decides: a real gas explosion killed 21 miners in that coalfield in 1994, so the advice is to drop it (about 150 lines in 8 files; the list is in the checker's report on `pitch-mine`). Until then it is not worked on and not shown | | | waiting for Felipe |
| Story mine: "He is behind you" and four hints that name a thing | He decides whether they stay | | | waiting for Felipe |
| Knocking tested in grey boxes with five strangers, `docs/design/hunter-greybox.md` | The page's yes, change or drop | hunter steps 0 to 3 built | | ready |
| Is the roof 2048 like the walls, or 1024 like the rest? | He decides (A3). Until then 1024, which is what he said; one plan page says 2048 | | | waiting for Felipe |
| Stains, bounced light, grading, wall depth, dust: designed in `docs/design/bunker-air.md` | Slices A1 to E, each with a picture | A1: surfaces and detail built. B1 (baked light) and C1 (one grade): the final code built | | ready |
| Stain pictures: 112 variants listed, script and tests ready | In `work/trees/release`: `python -I tools/stain_sheets/stain_sheets.py --fetch` (179 MB), then with `--look`; judge whether dirt and soot show on coal, the rust's colour, hands and boots | he stops playing | | to build |
| Grading: sliders plus a strip, one file each | He decides; it may become an ADR | | | waiting for Felipe |
| Monsters met in a normal game | The Hide startles in about half of the bots' games and the Mare appears only after a win. All three are met in 25% of 2,000 human-like bot games, at most 43% with the plan as written; the checker's better moment (the first can taken) is logged as open | builds | | ready |
| Floor, roof, sets, shale, broken cap, jack: 27 pieces, `corner-kit` 71e0e2d, read and mended, mends never run | The checker's order: four test files, `corner_kit.py --measure` (the old "no crease" numbers are void), then meshes, then a look with textures. Floors and roofs repeat within 30 m | no game runs | `corner-kit` | to build |
| Boot for the target corner | A person or a generator makes it; Poly Haven `rubber_boots` is a weak substitute | | | ready |
| Frame time, `docs/design/frame-time.md`: card and processor add up to 20 to 52 ms | Three runs of a minute: today's mine with processor and card apart, a dense test tunnel, `detail_cost` at 300, 1,000 and 2,000 thousand triangles. Before any art is made in number | first build of surfaces | | to build |
| Program for the dense test tunnel, `gallery_cost.rs` on `dense-tunnel` 85adf38 | Commands under "Run 2" in its `docs/design/frame-time.md`, 14 rows in about a minute; surfaces up to 7.0 ms on the RTX 3060 passes | builds of `joined` | Opus checker reads it, `dense-tunnel` | working |
| Two frames in the queue: 8 ms or more saved, the mouse answers a frame later | He decides, best by feeling both | builds | | waiting for Felipe |
| Six choices on the look: when the Hide and the Mare are certain, lookalike galleries, broken cap, what is cut first, stains by hand | He decides; logged in `notes/overnight-decisions.md` | | | waiting for Felipe |
| Joined code outside the renderer: read, one fault mended (e0439cb), nothing found that stops the build. First build `tickora-mcp --test linked` | Schema gap, changelog entries, false statements in docs | | Opus, `joined-rest` | working |
| 30 questions only he can answer, 33 he will want a say in, 114 small ones: `notes/open-questions.md` | Asked through the UI when he is back, the ten on top first | | | waiting for Felipe |
| One command for the night of first builds | A script that runs the board's builds in order, stops when a game starts or he comes back, saves each result, continues | | | Opus, `night-builds` in `work/trees/fixes` | working |
