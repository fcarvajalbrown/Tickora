# Tickora roadmap

One order from today to 1.0.0, from top to bottom: looks, the mine's download, placed objects, live editing with an agent, levels that remember, then the rest with what others need first.

What 1.0.0 contains: `docs/research/engine-1.0-answers.md`. How far each part of it is: `docs/research/what-1.0-still-needs.md`. Finished work: `docs/ROADMAP-HISTORY.md`. Decisions: `docs/adr/`. Releases: `CHANGELOG.md`. The order here is Felipe's decision, from top to bottom; a checker's other order, in [what to build, in order](docs/research/what-1.0-still-needs.md#what-to-build-in-order), was not taken.

## Open items for Felipe

- Play the mine in its window with headphones and with a real controller (0.9.0).
- Find a person with a GTX 1080, at the latest before 0.16.0 ends.
- Tags, releases, the page on itch.io, and the price of the paid licence (`LICENSING.md`).

## How to read it

- **Done:** on `main`, and its check was seen to pass on Windows and Linux. Done lines leave this page for `docs/ROADMAP-HISTORY.md` at once. **In Progress:** begun, with what is missing. **Not Started:** no code on `main` or a branch. **Felipe:** only he can do or decide it.
- "Finished on" a branch: every job passed there, and it is not on `main`. "Built on" a branch: the code is there, and something named in the line is missing.
- Last full run read for this page: 52042484348, all thirteen jobs, debug and release on both systems, on the code that is `main` today; only two ADRs came after it. ADR 0026 to 0028 are on `overnight/maker-tools`, not on `main`.
- A version ends in one thing you can see. Fixes raise the last number. Work ready early takes the next free number.
- A step is finished when its check passed on Windows and Linux and all earlier tests still pass. A drawing step also reports its frame time.
- Only one step at a time changes `tickora-render`. New finds become new lines, never part of a version that has started.
- From 0.11.0 on, each new feature brings a sample room that is also its test.
- Steps such as 25.1 and their checks are in `docs/research/roadmap-draft.md`. It uses the old version numbers; the table at the end translates them.

## 0.8.0: a mine that looks close to Amnesia: The Bunker

All of it before the first download, over the whole mine, one pass after another. The passes: `docs/design/mine-look.md`; the order: `docs/design/bunker-look-order.md`.

- **Step 4, the target picture:** an outside judge accepted one corner. Felipe has seen it with views of the roads: not realistic enough beside The Bunker yet, but close. So this step is still open.
- The new look is on branches. `overnight/mine-all` holds the renderer, the light and the first walls and floors of all roads; its only failing test compares 14 stored pictures that show the old look. Newer: wood and rock on `overnight/roads-floor` with `overnight/kit`, the lantern on `overnight/lantern-light`, the colour grade on `overnight/grade`. No branch holds all of them yet, no picture shows them together, and no judge has seen them. The kit of walls is switched off: a player gets today's walls. It goes into the project once, when Felipe accepts the look (ADR 0028).

| What | Status | Where |
| --- | --- | --- |
| Baked light with bounces, fog areas and exposure areas in the mine | In Progress: on `main` baked light and fog, fog areas for falls and the dream. Light baked with the new walls is built on `overnight/lantern-light`. No game uses exposure areas | `docs/design/phase-8-ambient-probes.md` |
| Far more triangles in a view, for a GTX 1080 | In Progress: engine part on `main`. The mine has far meshes of its own; no game uses the engine's simpler meshes or hiding walls | `docs/design/detail.md` |
| Walls made of three layers | In Progress: engine and an example on `main`; in all roads of the mine with the kit, on `overnight/roads-floor` | `docs/design/surfaces.md` |
| Stains on walls | In Progress: engine and editor on `main`; on walls, timber and floors of the mine with the kit, on `overnight/roads-floor` | `docs/design/bunker-air.md` |
| Particles, dust in the beam | In Progress: specks of dust under lamps on `overnight/mine-all`. No particles to place. Dust in the lantern's beam is not begun: Felipe decides whether it is wanted, The Bunker has none | same; `docs/design/surfaces.md` |
| Depth in walls (relief mapping) | In Progress: engine, material panel and a player's setting built on `overnight/mine-all`. No wall of the mine has a height picture | `docs/design/bunker-air.md` |
| Colour grading | In Progress: on `main` the grade only takes colour away. One grade for the whole mine is built on `overnight/grade`; its strength is open for Felipe. No file for a grade, no grade for each place | same |
| Varied shapes and tunnels, clutter | In Progress: walls, timber, floors and a track for every road on `overnight/kit` and `overnight/roads-floor`. What people left behind is begun in three roads there, not finished and not measured | `docs/design/mine-look.md` |
| Scanned rock and models; pictures of 2048 pixels for walls and floor, 1024 for the rest | In Progress: `main` has scripts and a list, its pictures are mostly 128 pixels. The kit uses scans, at most 1024 | `docs/design/scanned-models.md` |
| Lamps that do not shine through walls: a box around the lamp | In Progress: built on `overnight/mine-all`; the names of its settings are open for Felipe. No lamp of a game has one, and the flame in the player's hand does not heed it | `notes/overnight-decisions.md`, answer 4.2 |
| Pictures as wide as the screen, with a setting to lower them | In Progress: built and measured on `overnight/wide-pictures`; its checks have not all passed yet, and nobody has seen it in a window of 2560 or 3840 | same, answer 4.1 |
| Time per effect, with a limit that fails a test | In Progress: timer on `main`, the mine's limits on `overnight/mine-all`. A limit for any game: finished on `overnight/meters-comfort`, waits for Felipe | `crates/tickora-render/tests/frame_cost.rs` |

## 0.9.0: the mine played from start to end

| What | Status | Where |
| --- | --- | --- |
| Frame time with the lantern out, as a beam and as a glow | In Progress: measured on `overnight/mine-cost`, joined on `overnight/mine-all`, before the newest walls: every place under 33.3 ms, an estimate for a GTX 1080 from an RTX 3060. With the new lantern open the slowest place is over the aim for the card; all changes together are not measured | `docs/release/mine-0.10.0.md`, item 5 |
| Felipe plays it in its window with headphones | Felipe: no person has played it yet | same page, step 4 |
| 30 frames a second at 1920x1080 on a real GTX 1080 | Felipe finds the person; no GTX 1080 has run it | `docs/research/five-dollar-game.md` |

## 0.10.0: the mine as a download

Windows first, on itch.io and GitHub.

| What | Status | Where |
| --- | --- | --- |
| Zip built on GitHub | Done: built and played on Windows and Linux without Rust | `.github/workflows/package.yml` |
| One program, and a settings folder with the game's name | In Progress: finished on `overnight/ready-mended`. Felipe allowed it for `main` after an audit; the audit asks for mends, which are on `overnight/maker-tools` | `docs/packaging.md` |
| README and press pictures that match the published game | In Progress: the pictures need the new light | `README.md` |
| The agent's server connects from `.mcp.json` | In Progress: it names a built copy, which `python tools/mcp/install.py` makes. A start script that says when the copy is missing is finished on `overnight/ready-mended`, not on `main`. No real client has confirmed it | `docs/mcp.md` |
| Build times by number of cores, on two computers, as a table for people who build from source | In Progress: this computer is timed, the laptop is missing | [docs/build-times.md](docs/build-times.md) |
| Tag, page on itch.io, release | Felipe | `docs/release/mine-0.10.0.md` |

## 0.11.0: placed objects, drawn and heard

| What | Status | Where |
| --- | --- | --- |
| Seen and heard in the game (step 18) | In Progress: works in the starter; kept pictures missing | `docs/design/objects.md` |
| Settings for the hanging bulb and its flicker | In Progress: flicker and model are settings; the hanging is not | `notes/overnight-decisions.md`, answer 3.3 |
| New games look like the mine, with plain letters | In Progress: the look is on `overnight/maker-tools`, allowed for `main` after an audit whose mends are being checked. Letters are still typewriter; other fonts are finished on `overnight/ci-once`, waits for Felipe | same, answers 4.3 and 1.11 |
| Limits measured with many objects; models of a key and a note (steps 24, 25) | In Progress: models and five sounds, which no level plays yet, on `overnight/maker-tools`. Measured there too: over the 2 ms goal when functions fill a tick | `docs/design/objects.md` |
| The cellar from placed pieces, letter maps gone (steps 26 to 28) | In Progress: the cellar is built from 352 pieces on `overnight/maker-tools` (step 26). The letters are still in its tests; steps 27 and 28 are missing | same |

## 0.12.0: a person and an agent in one level

| What | Status | Where |
| --- | --- | --- |
| The agent asks before it deletes files or changes project settings | In Progress: on `overnight/maker-tools`, with a setting to allow, ask or deny when it deletes many objects. An audit found ways round a no and unsaved work that no backup kept; the mends are being checked. No person has answered it in a real window | `docs/design/live-editing.md` step 6 |
| The agent can do all that a person can (objects step 23) | In Progress: 17 tools on `main`, 28 on `overnight/maker-tools`, with new levels, copies, one change to many objects and Play in its own window. Backups, *Snap to Grid* and some views are missing | `docs/mcp.md` |
| Automatic backups | In Progress: on `overnight/maker-tools`. An audit found that an agent's saves could push the person's versions out; the mend is being checked. Not tried in a real window | `docs/design/editor.md` step 18 |
| All but Rust changes while the game runs; a Rust change comes back to the same moment | In Progress: on `main`, in Play in the 3D view, steps, scripts and many settings act at once. Models, sounds, pictures and materials do so on `overnight/live-assets`, two jobs of which ran out of time; waits for Felipe. Not in a game in its own window, nor in the mine. Nothing for Rust | `docs/design/editor-events.md` |

## 0.13.0: levels that remember

| What | Status | Where |
| --- | --- | --- |
| Several levels; the others stand still, a marked creature follows; checkpoints | In Progress: works in the starter; "Go back further" after two deaths is missing | `docs/design/remembering.md` steps 1 to 8, 14, 17b; ADR 0010, 0018 |
| Inventory, combining, notes and journal | In Progress: works in every new game; groups of pages, tasks and values of the whole game are missing | same, steps 9, 10, 12, 13 |
| Meters for health, fear, oxygen, battery | In Progress: files and rules are on `main`. Bar, effects on the screen, sound and a sample are finished on `overnight/meters-comfort`, waits for Felipe. No words for scripts | same, step 11; ADR 0019 |
| Items and meters in the editor and for an agent; limits measured | In Progress: on `main` an event can ask for, give and take an item, and a change of level is timed. Tools for an agent are on `overnight/maker-tools`. No panel makes either | same, steps 15 to 17 |
| The first part of the paid game, El Chiflón, made in the editor | Not Started | `docs/research/five-dollar-game.md` |

## 0.14.0 to 1.0.0

All Not Started unless the line says otherwise.

| Version | What | Status and needs | Where |
| --- | --- | --- | --- |
| 0.14.0 | Grab, throw, climb, hide; doors, drawers, levers and wheels that follow the mouse; breakables; areas; path nodes; prefabs | In Progress: grabbing, doors, drawers on `main`; climbing, levers, wheels finished on `overnight/machines`, waits for Felipe. Rest left | `docs/design/physics.md` |
| 0.15.0 | Every new game has title, settings, keys, any controller and languages | In Progress: all of it is in the starter; no real controller was tried | `docs/design/app-crate.md` |
| 0.15.0 | Subtitles, captions, text size, any font, all scripts, colour-blind modes, less camera shake | In Progress: finished on `overnight/ci-once` and `overnight/meters-comfort`, waits for Felipe; captions only when a player asks are decided (ADR 0026). Chinese, Japanese, Korean and Arabic are missing | steps 25.1 to 25.6 |
| 0.16.0 | Glass, reflections, basic mirrors, panels for materials, stains and particles | In Progress: the material panel is on `main`, water that mirrors on `overnight/mine-all`. Needs 0.8.0 | `docs/design/surfaces.md` steps 9, 10, 16 to 23 |
| 0.17.0 | The first graph: file, runner, boxes, changed while the game runs | In Progress: file and runner are on `main`. The panel on `overnight/graph-panel` breaks ADR 0020 and is to be drawn again. Needs 0.11.0 and 0.13.0 | `docs/design/graphs.md`; ADR 0009, 0015, 0020 |
| 0.18.0 | A whole game without Rust: functions, construction scripts, debugging, menus as graphs | Needs 0.17.0 | steps 21.1 to 21.6 |
| 0.19.0 | Characters: skeletons on placed models, FBX, blending, state machines as a graph | In Progress: on `main` a placed model plays and blends the animations of its glTF. No FBX, no state machines. Needs 0.17.0 | steps 22.1 to 22.4 |
| 0.19.0 | People from a small text file, made from free data; sliders in the editor if there is time | In Progress: four trial faces on `overnight/people`, judged only by their maker: three pass, the boy does not. No text file yet | `docs/research/people-maker.md` |
| 0.20.0 | Creatures that think: trees as text or graph, a hunter by settings, views of its plan | In Progress: the hunter for placed creatures, by settings and a text tree, finished on `overnight/hunter-placed`, waits for Felipe. No graph, no view of its plan. Needs 0.19.0 | ADR 0012 |
| 0.21.0 | Echo zones, music that reacts, mixer sliders, sound settings panel, 3D sound for headphones. The game's part with the hunter | In Progress: echo zones and music that reacts are on `main`, heard by no person yet. The rest is left | steps 24.1 to 24.5 |
| 0.22.0 | Water, swimming, ropes, carts and trolleys | Needs 0.14.0 and 0.16.0 | steps 26.1 to 26.4 |
| 0.23.0 | Simple shapes for rooms, with holes cut in them | In Progress: finished on `overnight/ci-once`; Felipe accepted the four shapes (ADR 0027). It waits there for his answer on fonts. Needs 0.16.0 | step 27.1 |
| 0.24.0 | SketchUp through glTF, OBJ, `.blend`, CSV | In Progress: glTF loads; its SketchUp step is not written | steps 28.5, 28.6 |
| 0.25.0 | Timeline for cutscenes. The game's beginning, end, voices and captions | Needs 0.17.0 to 0.19.0 | steps 29.1, 29.2 |
| 0.26.0 | Old projects converted with a backup, developer console | Needs file formats at rest | steps 30.2, 30.4 |
| 0.27.0 | Crash folder, game as `.exe` with pack files, optional encryption, engine copied into a new game | In Progress: a crash folder is finished on `overnight/meters-comfort`, waits for Felipe. Pack format on `main`, not used by packages | steps 10.2 to 10.5 |
| 0.28.0 | Editor as a zip without Rust, website with a guide, mods folder and custom stories | Only a plan for one program that plays any project, on `overnight/one-program` (ADR 0024). Needs 0.18.0 and 0.27.0 | steps 31.1, 31.3, 31.5 |
| 0.29.0 | Steam: store page, achievements, Steam Input, review for the Steam Deck | Needs 0.15.0 and 0.27.0, and a real Deck | `docs/release/steam-deck.md` |
| 0.30.0 | The paid game, El Chiflón, finished: about 2 hours, one weak weapon, Chilean Spanish voices, English and Spanish subtitles | Needs all it uses above | `docs/research/five-dollar-game.md` |
| 1.0.0 | Every feature that stayed passes on both systems, file formats become version 1, the game is worth 5 USD | Felipe approves | `docs/research/engine-1.0-answers.md` |

## After 1.0.0

- 1.x, moved out of 1.0 by Felipe: the car, outdoor ground and plants, the Git panel, Steam Workshop, plugins, modelling tools (automatic UVs, a model's origin), rare file types (PSD, KRA, EXR, HDR, TIFF, TGA, WebP, BMP, AIFF), signed programs.
- 1.5.0: ragdoll mixed with animation.
- 2.0.0: cloth, full destruction, material graph, polished mirrors; perhaps co-op. Sound graphs then or later, video after it.
- 3.0.0: feet and hands that reach (IK), animations shared between characters.
- No version yet: the endless mine, VR, a chat panel, leaning, several templates for new games, debug tests that crash with software drawing on Felipe's PC (`docs/research/renderer-heap-corruption.md`), ECS systems and schedules (ADR 0001).

## Old and new numbers

Accepted ADRs, research pages and the history keep the old numbers.

| Old | 0.11.0 to 0.13.0 | 0.14.0 | 0.15.0 | 0.16.0 | 0.17.0 | 0.18.0 | 0.19.0 | 0.20.0 | 0.21.0 | 0.22.0 | 0.23.0 | 0.24.0 | 0.25.0 | 0.26.0 | 0.27.0 | 0.28.0 | 0.29.0 | 0.30.0 | 0.31.0 | 0.32.0 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| New | mostly built | 0.14.0 | 0.12.0 | 0.15.0 | 0.8.0, 0.16.0 | 0.11.0 | 0.13.0 | 0.17.0 | 0.18.0 | 0.19.0 | 0.20.0 | 0.21.0 | 0.15.0 | 0.22.0 | 0.23.0 | 0.24.0 | 0.25.0 | 0.26.0 | 0.28.0, 0.29.0 | 0.30.0 |
