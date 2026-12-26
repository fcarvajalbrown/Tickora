# Task board

**Target: Amnesia: The Bunker's look. Read the `game-production-steps` skill before any work on a game.**

**He sleeps: the computer is free once Ghidra has finished. First the trial of `night_builds.py`, then what GitHub cannot do (frame times).**

**While a game runs: agents only read, write and use git. No Python, tests or downloads, not even for seconds. Every brief says so. Hitman crashed at 03:32:37 while an agent repeated a memory-heavy Python test.**

**GitHub builds for us while he plays:** push to `overnight/playable-mine` (joined version) or `overnight/final` (final code) and watch the run. First run: the joined version compiles but for one test name and lint; the final code failed only in a test's cleanup.

How it works: the `supervised-agents` skill. States: ready, working, to check, to build, to merge, done, waiting for Felipe. Branches are `overnight/<name>` unless written.

**A lot of code has never been compiled. No new features until it is built, in the order below, one build at a time, never while Felipe plays, only while he plays nothing and is away (his answer).**

| Order | First build of | Head | How | Then |
| --- | --- | --- | --- | --- |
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
| The story is out of the public tree (ADR 0022), in `story/`. Left: clean history for the joined version, then a full copy here and deletion of the public branches that carry it | `git log --all -- docs/games` on GitHub finds nothing | running agents finish | main session | ready |
| Real surfaces | Before and after pictures, frame time, tests | builds, detail | `surfaces` 4bc489f | to build |
| Live editing with an agent (ADR 0021) | An agent's object appears in the open editor, tests | builds | `live` | to build |
| Polish the story version of El Chiflón: brackets are out | Builds, its tests and hashes pass, new pictures, then he plays it with headphones | builds | `pitch-mine` 3b135dc, list in its `docs/pitch-mine-polish.md` | to build |
| Mine: stunned by a falling roof, slider for the view with its number | Tests and bot runs | joined green for the merge | Opus, `mine-stun` in `work/trees/mine-tools` | working |
| New games: plain letters, effects on, lamp settings for bulb and flicker | Starter tests and picture | objects | | ready |
| Box around a lamp, every pixel of large screens | Tests, frame time | detail, surfaces | | ready |
| Build times | Several runs here and on the laptop, table in `docs/` | quiet computer | `tools/build/build_times.py` | to build |
| The new look, entrance `docs/design/bunker-look-order.md`. Step 1, tone and lamps, is built and drawn in five rounds (`look-1` bfd689e1): the grey veil is gone, still far from The Bunker: no edge, no shadows of posts, 0% black under a bulb | Seven stored pictures of the mine are recorded again after his look; the sheet `work/mine-look/round-5/sheets` | `joined` green | | waiting for Felipe |
| Steps 3 and 2 of the look: square light with an edge, true black, shadows from every lamp nearby | At least 15% black under a bulb, posts throw shadows, old stored pictures of the engine unchanged, time measured | | Fable, `look-2` in `work/trees/look` | working |
| Walls both ways in one gallery, for him to choose: three layers at 2,000 triangles, dense rock at 8,000 | Two pictures from the same camera and light, times beside them | step 1 of the look | | ready |
| Twelve smaller choices of the new look | He decides; logged | | | waiting for Felipe |
| Shine formula and shape of a spot lamp, from The Bunker | He decides; best with two pictures side by side | builds | | waiting for Felipe |
| Ghidra on The Bunker (step 3), by the same agent, commands in `research-private/bunker/NOTES.md` | Answers what the files do not say | Hitman closed and 9 GB of memory free to reserve (6.8 with Hitman open) | Fable a3a40515b01b2e089 | ready |
| The hunter's mind, step 0: bots measure today's hunter (`hunter-measures` 5d13c7f) | First results in `docs/playtests.md`, run on GitHub's computers | | Opus, `hunter-measures` in `work/trees/look-check` | working |
| The hunter's mind: he said yes, in grey boxes first. Left for him: search ahead of a runner, hold roofs early, vary its listening, creep on a held key, no pinning after four roofs | | | | waiting for Felipe |
| All pieces joined, `joined` 44fd8dc, page `docs/design/joining.md` there (build order by crate) | Builds after rows 1 to 9, or in their place if he prefers one build; `pitch-mine` stays apart | builds | `joined` | to build |
| The joined renderer: read, no fault found; what reading cannot prove is in `docs/design/joining.md`. The checksum of `meshopt-pure` 1.3.0 matches crates.io | First commands: `cargo fmt --check`, `cargo metadata --locked` in `work/trees/joined` (9888763) | builds | `joined` | to build |
| Three paints while loading so that meshes stay on the card; creatures posed only when drawn, later on the card | Design in `detailed-creatures.md` on `joined` | builds | | ready |
| Faults that belong to `objects`: `check.rs:821` (`runs`), starter `level.rs:490` and `:510` (`level_kinds`) | Seen in its build alone; already right on `joined` | builds | | ready |
| The mine's look, `docs/design/mine-look.md`: step 4, target picture, then the passes | Its tests run, ten "before" pictures taken, then the crushed gallery at final quality | builds of surfaces, detail, models | | to build |
| Ten screenshots of The Bunker, list in `docs/research/bunker-shots.md`, the three that matter most: 4, 5 and 9; into `work/bunker-shots` | In the folder | | | waiting for Felipe |
| Measure our pictures beside The Bunker's: `shot_luminance.py compare`, never run | Its tests run, then the "before" pictures against his ten | no game runs, his screenshots | main session | to build |
| Two fixed views that do not exist yet: `09_pillars_dark`, `04_crushed_gallery_close`, and one command for all ten | Cameras chosen from the map, on `joined` | | Opus, `look-views` in `work/trees/joined-rest` | working |
| The paid game as a journey, written and mended after a critique, in `story/` | He answers the open choices of `story/notes/decisions.md`: the name first, then the length, then the last board | | | waiting for Felipe |
| Its first prototype, `story/prototype/flame-people/play.cmd`, 14 tests pass | He plays it alone with headphones, then five people after its `TEST.md` | | | waiting for Felipe |
| `Objects::light_at`, what light falls on a point, `light-at-a-point` 4cad2a0f | Merged into the joined version | joined green | main session | to merge |
| A real miner in place of the dummy: one body, several men, poses of work and of rest | Judged in the mine's own light at 2, 4 and 8 m; nobody says doll | | Fable, `miner-body` in `work/trees/flame` | working |
| The paid game is the mine (his answer): step 3, prototype. Grey-box level for the flame and the hunter's knocking, `story/design/hunter-greybox.md` | A level that can be played by five people | `joined` green | | ready |
| The gas night in the story mine | He decides: a real gas explosion killed 21 miners in that coalfield in 1994, so the advice is to drop it (about 150 lines in 8 files; the list is in the checker's report on `pitch-mine`). Until then it is not worked on and not shown | | | waiting for Felipe |
| Story mine: "He is behind you" and four hints that name a thing | He decides whether they stay | | | waiting for Felipe |
| Knocking tested in grey boxes with five strangers, `story/design/hunter-greybox.md` | The page's yes, change or drop | hunter steps 0 to 3 built | | ready |
| Is the roof 2048 like the walls, or 1024 like the rest? | He decides (A3). Until then 1024, which is what he said; one plan page says 2048 | | | waiting for Felipe |
| Old wood for the gallery, `old-wood`: five rounds, passes its checks, the first picture near The Bunker (`work/cloud-art/wood-5/corner_views.jpg`, Blender) | He sees it; then it stands in the mine with the engine's light | corner colours, stains | | waiting for Felipe |
| Corner colours from the file to the shader, then `layers`, three surfaces mixed by them; one gallery made both ways for his choice | Old pictures of the engine unchanged, the old wood looks in the engine as in Blender, time measured | | Opus, `layers` in `work/trees/joined-rest` | working |
| Stains A1 and A2 of `bunker-air.md`: one that darkens, one that covers | Soot, chalk, damp and a crack on a bumpy wall at 0, 0.4 and 0.6 m, about 90 a tile measured | | Opus, `stains` in `work/trees/stains` | working |
| Stains, bounced light, grading, wall depth, dust: designed in `docs/design/bunker-air.md` | Slices A1 to E, each with a picture | A1: surfaces and detail built. B1 (baked light) and C1 (one grade): the final code built | | ready |
| Stain pictures: 112 variants listed, script and tests ready | In `work/trees/release`: `python -I tools/stain_sheets/stain_sheets.py --fetch` (179 MB), then with `--look`; judge whether dirt and soot show on coal, the rust's colour, hands and boots | he stops playing | | to build |
| Grading: sliders plus a strip, one file each | He decides; it may become an ADR | | | waiting for Felipe |
| The Hide surely startles once soon after the first can is taken, the Mare's hooves and a glimpse then (his answer) | Bots meet all three in far more than 25% of games | `joined` green, `hunter-measures` | | ready |
| Floor, roof, sets, shale, broken cap, jack: 27 pieces, `corner-kit` 71e0e2d, read and mended, mends never run | The checker's order: four test files, `corner_kit.py --measure` (the old "no crease" numbers are void), then meshes, then a look with textures. Floors and roofs repeat within 30 m | no game runs | `corner-kit` | to build |
| Boot for the target corner | A person or a generator makes it; Poly Haven `rubber_boots` is a weak substitute | | | ready |
| Frame time: the dense tunnel fits, by sums 21 of 33.3 ms in the slowest frames of a GTX 1080, about 12 ms left (`docs/design/frame-time.md`, "Measured") | Left: today's mine with card and processor apart, a real GTX 1080 | | | ready |
| `joined`: every changed file is read; the last four faults are mended in 45260cd, one of them would have stopped the build. The same private `context` (`tickora-editor/src/app.rs:85`) still stops `live` when built alone | Build `joined`, not `live` alone | builds | `joined` | to build |
| Shapes of the target corner, stain sheets and the creature trial made on GitHub's computers | One artifact of small sheets for each, looked at | | Opus, `cloud-art` in `work/trees/joined-rest` | working |
| Creatures' bakes, read and mended, on `joined`: 8 to 12, 6 to 12 and 4 to 8 minutes guessed | First the small trial of 3 to 5 minutes at the top of the list in `docs/design/detailed-creatures.md`; look at fingers (cage 12 mm, knuckles 11 mm apart) and seams | no game runs | main session | to build |
| Two frames in the queue: 2.6 to 5 ms saved here, the mouse answers a frame later; a reserve now, not a condition | He decides, best by feeling both | builds | | waiting for Felipe |
| Six choices on the look: when the Hide and the Mare are certain, lookalike galleries, broken cap, what is cut first, stains by hand | He decides; logged in `notes/overnight-decisions.md` | | | waiting for Felipe |
| The Add menu still hides doors, keys and creatures (`NOT_PLAYED_YET`, `tickora-editor/src/fields.rs:11`) though the starter plays them now | List emptied, editor tests pass | `joined` built | | ready |
| Faster tests on GitHub: on `main`, 40 minutes in place of 85 in the first run, without a cache yet | A run with the cache; about 20 jobs run at once, so older runs are cancelled | GitHub | main session | to check |
| 30 questions only he can answer, 33 he will want a say in, 114 small ones: `story/notes/open-questions.md` | Asked through the UI when he is back, the ten on top first | | | waiting for Felipe |
| One command for the night of first builds, `tools/build/night_builds.py`, its tests, rehearsal and first step passed here | Trial in four steps: its 26 tests, `--dry-run`, `--only final-format`, `--only final-build` with a touch of the mouse after a minute and no `cargo.exe` left; then `--take-heads` and the whole night | no game runs | main session, `work/trees/fixes` | ready |
| Disk: 24 GB free after clearing the old merge build (Felipe agreed to old compiler output) | Next if needed: `target/verify`, `target/creatures`, each looked at first | | main session | ready |
| Five faults that stopped a maker are mended on `joined` (editor-faults 2cda37f1). Left: Play in the 3D view keeps its first materials until a restart; no level leads to another | Eight things tried by hand | builds | `joined` | to build |
| First build of `joined` on GitHub, from the first error to green | All jobs green on `overnight/playable-mine`, golden pictures only listed | GitHub | Opus, `joined` in `work/trees/joined` | working |
| The Stooper's torn skin, then the Mare and the Hide in detail | Close sheets without holes, then in the mine's light | GitHub | Opus, `stooper-skin` in `work/trees/fixes` | working |
