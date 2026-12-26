# Tickora roadmap

One order from today to 1.0.0, from top to bottom: looks, the mine's download, placed objects, live editing with an agent, levels that remember, then the rest with what others need first.

What 1.0.0 contains: `docs/research/engine-1.0-answers.md`. Finished work: `docs/ROADMAP-HISTORY.md`. Decisions: `docs/adr/`. Releases: `CHANGELOG.md`. What is built next, and in which order: `notes/task-board.md`.

## Open items for Felipe

- The open questions, sorted by what waits for them: `notes/open-questions.md`.
- Which idea becomes the paid game, before its first part in 0.13.0 (ADR 0017).
- Play the mine in its window with headphones and with a real controller (0.9.0).
- Find a person with a GTX 1080, at the latest before 0.16.0 ends.
- Tags, releases, the page on itch.io, and the price of the paid licence (`LICENSING.md`).

## How to read it

- **Done:** the code and its tests are on `overnight/merge`; a missing check is named. **In Progress:** begun; a branch is named when the work is not merged. **Not Started:** no code. **Felipe:** only he can do or decide it.
- A version ends in one thing you can see. Fixes raise the last number. Work ready early takes the next free number.
- A step is finished when its check passed on Windows and Linux and all earlier tests still pass. A drawing step also reports its frame time.
- Only one step at a time changes `tickora-render`. New finds become new lines, never part of a version that has started.
- From 0.11.0 on, each new feature brings a sample room that is also its test.
- Steps such as 25.1 and their checks are in `docs/research/roadmap-draft.md`. It uses the old version numbers; the table at the end translates them.
- **Missing for everything below that says Done:** the full Windows tests and the release tests of today's code. They wait for a free computer (`notes/run-state.md`).

## 0.8.0: a mine that looks close to Amnesia: The Bunker

All of it before the first download, over the whole mine, one pass after another. The passes: `docs/design/mine-look.md` on `overnight/mine-look`, being written.

| What | Status | Where |
| --- | --- | --- |
| Spot light shadows, normal maps, fog, bloom, contact shadows | Done | `docs/design/phase-8-*.md` |
| The mine's fog areas and baked light with bounces | In Progress: dust from falls uses fog areas; no exposure areas and no bake in the mine | `docs/design/phase-8-ambient-probes.md` |
| Far more triangles in a view, for a GTX 1080 | In Progress on `overnight/detail`: written, never compiled | `docs/design/detail.md` there |
| Metal and roughness materials, one small file each, with glow and cut-out | In Progress on `overnight/surfaces`: written, never compiled | `docs/design/surfaces.md` steps 1 to 8; ADR 0011, 0016 |
| Stains on walls, particles, dust in the beam | Not Started: design only. Particles need objects step 12 | same, steps 11 to 15 |
| Depth in walls (parallax mapping) and colour grading | Not Started, no design | `docs/research/bunker-look.md` |
| Varied shapes and tunnels, clutter, people who do not look like placeholders | Not Started | `notes/overnight-decisions.md`, "The look" |
| Smooth edges (anti-aliasing) | In Progress on `overnight/surfaces`: written, never compiled | same page, there |
| Scanned rock and models; pictures of 2048 pixels for walls and floor, 1024 for the rest | In Progress on `overnight/models`: list, plan and scripts | `docs/design/scanned-models.md` there |
| The three creatures in detail | In Progress on `overnight/monsters`: scripts; only clay views of the Stooper drawn | `docs/design/detailed-creatures.md` there |
| The Mare's head no longer goes into posts and walls | In Progress on `overnight/monsters`: written, never compiled | same |
| Lamps that do not shine through walls: a box around the lamp | Not Started | `notes/overnight-decisions.md`, answer 4.2 |
| Pictures as wide as the screen, with a setting to lower them | Not Started: 2048 pixels is the limit | same, answer 4.1 |
| Time per effect, with a limit that fails a test | In Progress: the timer is built, the limit is not | `crates/tickora-render/tests/frame_cost.rs` |

## 0.9.0: the mine played from start to end

| What | Status | Where |
| --- | --- | --- |
| Three creatures, dream, two endings, English and Spanish, lamp shutter, controller | Done; no person has played it, no real controller was tried | `docs/design/creatures.md` |
| Bot playtests, generator that is heard, hand crank, timber props | Done; bot win rates to be measured again with the shutter | `docs/playtests.md` |
| A falling roof stuns the creature for some seconds, with new bot runs | Not Started | `notes/overnight-decisions.md`, answer 1.8 |
| A slider for the width of the view; every slider shows its number or what it means | Not Started | same, answer 1.10 |
| Frame time with the lantern out, as a beam and as a glow | Not Started | `docs/release/mine-0.10.0.md`, item 5 |
| Felipe plays it in its window with headphones | Felipe | same page, step 4 |
| 30 frames a second at 1920x1080 on a real GTX 1080 | Felipe finds the person | `docs/research/five-dollar-game.md` |

## 0.10.0: the mine as a download

Windows first, on itch.io and GitHub.

| What | Status | Where |
| --- | --- | --- |
| Zip built on GitHub | In Progress: the workflow exists and has never run | `.github/workflows/package.yml` |
| One program, and a settings folder with the game's name | Not Started | `docs/packaging.md` |
| README and press pictures that match the published game | In Progress on `docs/readme` for `main` | `README.md` |
| The agent's server connects from `.mcp.json` | In Progress on `overnight/live`: starts a built copy; not run | `notes/audit-goals.md`, finding 7 |
| Build times by number of cores, on two computers, as a table for people who build from source | In Progress: the script and its 7 tests exist; no build timed | `tools/build/build_times.py` |
| Tag, page on itch.io, release | Felipe | `docs/release/mine-0.10.0.md` |

## 0.11.0: placed objects, drawn and heard

| What | Status | Where |
| --- | --- | --- |
| Kinds, functions in scripts, triggers, exits (steps 1 to 9) | Done; the tests of steps 6 to 9 together and their fixed hashes on Linux not run on `overnight/merge` | `docs/design/objects.md`; ADR 0015 |
| Doors, keys, notes, lamps, sounds, creatures, save places, played by the starter (steps 10 to 17) | In Progress on `overnight/objects`: built, Linux tests passed before the last mends | `notes/objects-progress.md` there |
| Seen and heard in the game (step 18) | In Progress on `overnight/objects`: written, not compiled; kept pictures missing | same |
| Settings for the hanging bulb and its flicker | Not Started | `notes/overnight-decisions.md`, answer 3.3 |
| New games look like the mine, with plain letters | Not Started | same, answers 4.3 and 1.11 |
| In the editor: events and functions, icons, models, limits (steps 20 to 22, 24, 25) | Not Started | `docs/design/objects.md` |
| The cellar from placed pieces, letter maps gone (steps 26 to 28) | Not Started | same |
| All views of the editor, several objects changed at once, dark levels remembered, Esc stops Play | In Progress on `overnight/views`: written, never compiled | `docs/design/editor.md` there |

## 0.12.0: a person and an agent in one level

| What | Status | Where |
| --- | --- | --- |
| The agent's changes appear in the open editor, one undo list for both | In Progress on `overnight/live`: steps 1 to 4 written, never compiled | `docs/design/live-editing.md` there |
| The agent asks before it deletes files or changes project settings | Not Started: step 6 of the same design; no tool of the agent does either yet | same |
| The agent can do all that a person can, scripts too (objects step 23) | In Progress: 11 editing tools, none for scripts | `docs/mcp.md` |
| Files changed by another program are read again; automatic backups | Not Started | `docs/design/editor.md` step 18 |
| All but Rust changes while the game runs; a Rust change comes back to the same moment | Not Started; only the script part is designed | `docs/design/objects.md` step 19 |

## 0.13.0: levels that remember

| What | Status | Where |
| --- | --- | --- |
| Several levels; the others stand still, a marked creature follows; checkpoints | In Progress on `overnight/levels`: some rules written, never compiled | `docs/design/remembering.md` steps 1 to 8, 14, 17b; ADR 0010, 0018 |
| Inventory, combining, notes and journal | In Progress on `overnight/levels`: rules of the pack only | same, steps 9, 10, 12, 13 |
| Meters for health, fear, oxygen, battery | In Progress on `overnight/levels`: files and rules | same, step 11; ADR 0019 |
| Items and meters in the editor and for an agent; limits measured | Not Started | same, steps 15 to 17 |
| Which idea becomes the paid game | Felipe, before the next line | ADR 0017 |
| The paid game's first part, made in the editor | Not Started | `docs/research/five-dollar-game.md` |

## 0.14.0 to 1.0.0

All Not Started unless the line says otherwise.

| Version | What | Status and needs | Where |
| --- | --- | --- | --- |
| 0.14.0 | Grab, throw, climb, hide; doors, drawers, levers and wheels that follow the mouse; breakables; areas; path nodes; prefabs | In Progress: solver, walking player and solid things are Done; steps 26 to 37 left | `docs/design/physics.md` |
| 0.15.0 | Every new game has title, settings, keys, any controller and languages | In Progress: keys, controllers and saving are in the starter; languages only in the mine | `docs/design/app-crate.md` |
| 0.15.0 | Subtitles, captions, text size, any font, all scripts, colour-blind modes, less camera shake | In Progress: head movement can be turned down in the mine only | steps 25.1 to 25.6 |
| 0.16.0 | Glass, reflections, basic mirrors, panels for materials, stains and particles | Design only. Needs 0.8.0 | `docs/design/surfaces.md` steps 9, 10, 16 to 23 |
| 0.17.0 | The first graph: file, runner, boxes, changed while the game runs | Design only. Needs 0.11.0 and 0.13.0 | `docs/design/graphs.md`; ADR 0009, 0015, 0020 |
| 0.18.0 | A whole game without Rust: functions, construction scripts, debugging, menus as graphs | Needs 0.17.0 | steps 21.1 to 21.6 |
| 0.19.0 | Characters: skeletons on placed models, FBX, blending, state machines as a graph | In Progress: skeletons move from Rust only. Needs 0.17.0 | steps 22.1 to 22.4 |
| 0.20.0 | Creatures that think: trees as text or graph, a hunter by settings, views of its plan | In Progress: the hunter is Done in Rust, its tree is a short list. Needs 0.19.0 | ADR 0012 |
| 0.21.0 | Echo zones, music that reacts, mixer sliders, sound settings panel, 3D sound for headphones. The game's part with the hunter | In Progress: mixer without sliders | steps 24.1 to 24.5 |
| 0.22.0 | Water, swimming, ropes, carts and trolleys | Needs 0.14.0 and 0.16.0 | steps 26.1 to 26.4 |
| 0.23.0 | Simple shapes for rooms, with holes cut in them | Needs 0.16.0 | step 27.1 |
| 0.24.0 | SketchUp through glTF, OBJ, `.blend`, CSV | In Progress: glTF loads; its SketchUp step is not written | steps 28.5, 28.6 |
| 0.25.0 | Timeline for cutscenes. The game's beginning, end, voices and captions | Needs 0.17.0 to 0.19.0 | steps 29.1, 29.2 |
| 0.26.0 | Old projects converted with a backup, developer console | Needs file formats at rest | steps 30.2, 30.4 |
| 0.27.0 | Crash folder, game as `.exe` with pack files, optional encryption, engine copied into a new game | In Progress: log and saved session; pack format exists, packages do not use it | steps 10.2 to 10.5 |
| 0.28.0 | Editor as a zip without Rust, website with a guide, mods folder and custom stories | Needs 0.18.0 and 0.27.0 | steps 31.1, 31.3, 31.5 |
| 0.29.0 | Steam: store page, achievements, Steam Input, review for the Steam Deck | Needs 0.15.0 and 0.27.0, and a real Deck | `docs/release/steam-deck.md` |
| 0.30.0 | The paid game finished: about 2 hours, one weak weapon, Chilean Spanish voices, English and Spanish subtitles | Needs all it uses above | `docs/research/five-dollar-game.md` |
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
