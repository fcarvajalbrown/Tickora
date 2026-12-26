# Tickora roadmap, draft

A draft for Felipe. `ROADMAP.md` stays as it is until he has read this. It is one order, from top to bottom: looks, the mine's download, placed objects, live editing with an agent, levels that remember, then the rest of 1.0 with what others need first.

What 1.0.0 contains: `docs/research/engine-1.0-answers.md`. Finished work: `docs/ROADMAP-HISTORY.md`, with the additions in `notes/roadmap-history-draft.md`. Decisions: `docs/adr/`.

## How to read it

- **Done:** the code and its tests are on `overnight/merge`. A check that is still missing is named. **In Progress:** begun; a branch is named when the work is not merged. **Not Started:** no code. **Felipe:** only he can do or decide it.
- A version ends in one thing you can see. Fixes raise the last number. Work ready early takes the next free number.
- A step is finished when its check passed on Windows and Linux and all earlier tests still pass. A drawing step also reports its frame time.
- Only one step at a time changes `tickora-render`. New finds become new lines, never part of a version that has started.
- From 0.11.0 on, each new feature brings a sample room that is also its test.
- "Was" gives the number of the same work in `ROADMAP.md`, because the design documents use the old numbers.
- **Missing for everything below that says Done:** the full Windows tests and the release tests of today's code. They wait for a free computer (`notes/run-state.md`).

## 0.8.0: a mine that looks real

| What | Status | Where |
| --- | --- | --- |
| Spot light shadows, normal maps, fog, bloom, contact shadows | Done | `docs/design/phase-8-*.md` |
| The mine's fog areas and baked light with bounces | In Progress: dust uses fog areas; no exposure areas and no bake in the mine | `docs/design/phase-8-ambient-probes.md` |
| Far more triangles in a view, for a GTX 1080 | In Progress on `overnight/detail`: written, never compiled | `docs/design/detail.md` there |
| Metal and roughness materials, one small file each, with glow | Not Started: design only | `docs/design/surfaces.md` steps 1 to 7; ADR 0011, 0016 |
| Scanned rock and models, sharper textures | In Progress on `overnight/models`: list, plan and download tool | `docs/design/scanned-models.md` there |
| The three creatures in detail | In Progress on `overnight/monsters`: scripts; only clay views of the Stooper drawn | `docs/design/detailed-creatures.md` there |
| The Mare's head no longer goes into posts and walls | In Progress on `overnight/monsters`: cause and plan known, a test written and not compiled | `notes/run-state.md` |
| Lamps that do not shine through walls: a box around the lamp | Not Started | `notes/overnight-decisions.md`, answer 4.2 |
| Pictures as wide as the screen, with a setting to lower them | Not Started: 2048 pixels is the limit | same, answer 4.1 |
| Anti-aliasing | Not Started, no design | `docs/research/bunker-look.md` |
| Time per effect, with a limit that fails a test | In Progress: the timer is built, the limit is not | `crates/tickora-render/tests/frame_cost.rs` |

## 0.9.0: the mine played from start to end

| What | Status | Where |
| --- | --- | --- |
| Three creatures, dream, two endings, English and Spanish, lamp shutter, controller | Done; no person has played it, no real controller was tried | `docs/design/creatures.md` |
| Bot playtests, generator that is heard, hand crank, timber props | Done; bot win rates to be measured again with the shutter | `docs/playtests.md` |
| Frame time with the lantern out, as a beam and as a glow | Not Started | `docs/release/mine-0.10.0.md`, item 5 |
| Felipe plays it in its window with headphones | Felipe | same page, step 4 |
| 30 frames a second at 1920x1080 on a real GTX 1080 | Felipe finds the person | `docs/research/five-dollar-game.md` |

## 0.10.0: the mine as a download

| What | Status | Where |
| --- | --- | --- |
| Zip built on GitHub | In Progress: the workflow exists and has never run | `.github/workflows/package.yml` |
| One program, and a settings folder with the game's name | Not Started | `docs/packaging.md` |
| README and press pictures that match the published game | In Progress on `docs/readme` for `main` | `README.md` |
| The agent's server connects from `.mcp.json` | In Progress: it fails today, cause not known | `notes/audit-goals.md`, finding 7 |
| Build times by number of cores, measured several times on two computers, as a table for people who build from source | In Progress: the script and its 7 tests exist; no build timed | `tools/build/build_times.py` |
| Tag, page on itch.io, release | Felipe | `docs/release/mine-0.10.0.md` |

## 0.11.0: placed objects, drawn and heard (was 0.18.0)

| What | Status | Where |
| --- | --- | --- |
| Kinds, functions in scripts, triggers, exits (steps 1 to 9) | Done; the tests of steps 6 to 9 together and their fixed hashes on Linux not run on `overnight/merge` | `docs/design/objects.md`; ADR 0015 |
| Doors, keys, notes, lamps, sounds, creatures, save places, played by the starter (steps 10 to 17) | In Progress on `overnight/objects`: built, Linux tests passed before the last mends | `notes/objects-progress.md` there |
| Seen and heard in the game (step 18) | In Progress on `overnight/objects`: written, not compiled; kept pictures missing | same |
| Settings for the hanging bulb and its flicker | Not Started | `notes/overnight-decisions.md`, answer 3.3 |
| In the editor: events and functions, icons, models, limits (steps 20 to 22, 24, 25) | Not Started | `docs/design/objects.md` |
| The cellar from placed pieces, letter maps gone (steps 26 to 28) | Not Started | same |
| Editor views: wireframe, cost, culling, light only, collision, triggers, what a creature sees and hears | In Progress: lit and unlit exist | `docs/design/editor.md` |
| Several objects changed at once, World as first line, Esc stops Play | Not Started as answered | `notes/overnight-decisions.md`, answers 2.3 to 2.10 |

## 0.12.0: a person and an agent in one level (was part of 0.15.0)

| What | Status | Where |
| --- | --- | --- |
| The agent's changes appear in the open editor, one undo list for both | In Progress on `overnight/live`: steps 1 to 4 have commits; no test results found | `docs/design/live-editing.md` there |
| The agent asks before it deletes files or changes project settings | Not Started: step 6 of the same design; no tool of the agent does either yet | same |
| The agent can do all that a person can, scripts too (objects step 23) | In Progress: 11 editing tools, none for scripts | `docs/mcp.md` |
| Files changed by another program are read again; automatic backups | Not Started | `docs/design/editor.md` step 18 |
| All but Rust changes while the game runs; a Rust change comes back to the same moment | Not Started; only the script part is designed | `docs/design/objects.md` step 19 |

## 0.13.0: levels that remember (was 0.19.0)

| What | Status | Where |
| --- | --- | --- |
| Several levels; the others stand still, a marked creature follows; checkpoints | Not Started: design only | `docs/design/remembering.md` steps 1 to 8, 14, 17b; ADR 0010, 0018 |
| Inventory, combining, notes and journal | Not Started: design only | same, steps 9, 10, 12, 13 |
| Meters for health, fear, oxygen, battery | Not Started: design only | same, step 11; ADR 0019 |
| Items and meters in the editor and for an agent; limits measured | Not Started | same, steps 15 to 17 |
| Which idea becomes the paid game | Felipe, before the next line | ADR 0017 |
| The paid game's first part, made in the editor | Not Started | `docs/research/five-dollar-game.md` |

## 0.14.0 to 1.0.0

All Not Started unless the line says otherwise. A line marked **1.0?** is one Felipe keeps or moves after 1.0: `notes/one-point-zero-choices.md`.

| Version | What | Status and needs | Where |
| --- | --- | --- | --- |
| 0.14.0 | Grab, throw, climb, hide; doors, drawers, levers and wheels that follow the mouse; breakables; areas; path nodes; prefabs | In Progress: solver, walking player and solid things are Done; steps 26 to 37 left | `docs/design/physics.md` |
| 0.15.0 | Every new game has title, settings, keys, any controller and languages | In Progress: keys, controllers and saving are in the starter; languages only in the mine | `docs/design/app-crate.md` |
| 0.15.0 | Subtitles, captions, text size, any font, all scripts, colour-blind modes, less camera shake | In Progress: head movement can be turned down in the mine only | `docs/research/roadmap-draft.md` 25.1 to 25.6 |
| 0.16.0 | Cut-out, glass, decals, particles, basic mirrors, panels; new games that look like the mine | Design only. Needs 0.8.0 | `docs/design/surfaces.md` steps 8 to 22 |
| 0.17.0 | The first graph: file, runner, boxes, changed while the game runs | Design only. Needs 0.11.0 and 0.13.0 | `docs/design/graphs.md`; ADR 0009, 0015, 0020 |
| 0.18.0 | A whole game without Rust: functions, construction scripts, debugging, menus as graphs | Needs 0.17.0 | `docs/research/roadmap-draft.md` 21.1 to 21.6 |
| 0.19.0 | Characters: skeletons on placed models, FBX, blending, state machines as a graph | In Progress: skeletons move from Rust only. Needs 0.17.0 | same, 22.1 to 22.4 |
| 0.20.0 | Creatures that think: trees as text or graph, a hunter by settings, views of its plan | In Progress: the hunter is Done in Rust, its tree is a short list. Needs 0.19.0 | ADR 0012 |
| 0.21.0 | Echo zones, music that reacts, mixer sliders, sound settings panel, 3D sound for headphones. The game's part with the hunter | In Progress: mixer without sliders | `docs/research/roadmap-draft.md` 24.1 to 24.5 |
| 0.22.0 | Water, swimming, ropes, carts. **1.0?** car | Needs 0.14.0 and 0.16.0 | same, 26.1 to 26.5 |
| 0.23.0 | Shapes with holes. **1.0?** outdoor ground and plants, modelling tools with automatic UVs | Needs 0.16.0 | same, 27.1 to 27.4 |
| 0.24.0 | SketchUp through glTF, OBJ, `.blend`, CSV. **1.0?** rare file types | In Progress: glTF loads; its SketchUp step is not written | same, 28.1 to 28.6 |
| 0.25.0 | Timeline for cutscenes. The game's beginning, end, voices and captions | Needs 0.17.0 to 0.19.0 | same, 29.1, 29.2 |
| 0.26.0 | Old projects converted with a backup, developer console. **1.0?** Git panel, plugins | Needs file formats at rest | same, 30.1 to 30.5 |
| 0.27.0 | Crash folder, game as `.exe` with pack files, optional encryption, engine copied into a new game | In Progress: log and saved session; pack format exists, packages do not use it | `ROADMAP.md` 10.2 to 10.5 |
| 0.28.0 | Editor as a zip without Rust, website with a guide, mods folder and custom stories. **1.0?** Workshop, signed programs | Needs 0.18.0 and 0.27.0 | `docs/research/roadmap-draft.md` 31.1 to 31.6 |
| 0.29.0 | Steam: store page, achievements, Steam Input, review for the Steam Deck | Needs 0.15.0 and 0.27.0, and a real Deck | `notes/one-point-zero-choices.md`, last part |
| 0.30.0 | The paid game finished: about 2 hours, one weak weapon, Chilean Spanish voices, English and Spanish subtitles | Needs all it uses above | `docs/research/five-dollar-game.md` |
| 1.0.0 | Every feature that stayed passes on both systems, file formats become version 1, the game is worth 5 USD | Felipe approves | `docs/research/engine-1.0-answers.md` |

## After 1.0.0

- 1.x: what Felipe moves out of 1.0. 1.5.0: ragdoll mixed with animation.
- 2.0.0: cloth, full destruction, material graph, polished mirrors; perhaps co-op. Sound graphs then or later, video after it.
- 3.0.0: feet and hands that reach (IK), animations shared between characters.
- No version yet: the endless mine, VR, a chat panel, leaning.

## No version yet

- Debug tests crash with software drawing on Felipe's PC (`docs/research/renderer-heap-corruption.md`).
- ECS: derive macro, systems and schedules, `query3` and above (ADR 0001). Parallax mapping and colour grading. `front` and `side` viewports.
