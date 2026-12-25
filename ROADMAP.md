# Tickora roadmap

The order of work from 0.8.0 to 1.0.0. What 1.0.0 contains: `docs/research/engine-1.0-answers.md`. Every step and its check: `docs/research/roadmap-draft.md`, approved by Felipe.

Finished work: `docs/ROADMAP-HISTORY.md`. Decisions: `docs/adr/`. Releases: `CHANGELOG.md`.

## Open items for Felipe

- Which game proves 1.0.0: El Chiflón or the lighthouse. Needed before 0.19.0; both pitch demos are being built.
- Play the mine in its window (step 9.3).
- Find a person with a GTX 1080 to measure the speed, before 0.17.0 ends.
- Review the choices agents made alone: `notes/overnight-decisions.md`.
- Tags and releases.
- The price of the paid licence (`LICENSING.md`).

## Where the engine stands

- An audit counted 77 features on the 1.0 page: 1 built, 24 partly built, 52 missing (`docs/research/engine-verdict.md`).
- Felipe approved the audit's order. It goes before the version order below, and finished work takes the next free number:
  1. Own models and sounds, on `overnight/base`.
  2. Placed objects solid through physics, steps P22 to P25 (ADR 0013). No boxes.
  3. Saving, at places and by itself (ADR 0014).
  4. Objects that do something: exit, locked door, key, note, sound, trigger, lamp, creature.
  5. New Level, Open Project, New Project, and a backup in a conflict.
  6. All mouse buttons, then controllers.
  7. Tests that see: dark pictures, text in screenshots, speed on a recorded run.
  8. Renderer base, then skeletons, then grab and throw (P19 to P21, P28 to P37), then anti-aliasing and materials.
- The mine goes out soon as a playable demo, 0.10.0. Before that: a creature picked by Felipe from three, a lantern with a shutter (round light or beam), menus in English and Spanish. No saves in it. Its page says that the editor is not ready. Felipe releases it.
- The memory corruption of `many_renderers` is found and avoided: Windows' debug layer and wgpu 30 each have a fault (`docs/research/renderer-heap-corruption.md`). Look at the lock again when egui moves to wgpu 31. Still open: debug tests crash on software drawing on Felipe's PC.

## Rules

- A version ends in one thing you can see. A visible result raises the middle number, a fix raises the last. Work ready early takes the next free number.
- Done means the check passed on Windows and Linux and all earlier tests still pass. Drawing steps also report their frame time.
- New finds become new lines. They never join a version that has started.
- From 0.16.0 on, each new feature brings a sample room that is also its test, and each version starts with a short design.
- **P** steps are in `docs/design/physics.md`. **E** steps are in `docs/design/editor.md`, on the branch `overnight/editor`.
- Only one step at a time changes `tickora-render`.

## 0.8.0: the mine in its best light

Status: **In Progress**. Done when steps 8.1 to 8.4 pass.

| Step | What | Status | Done when |
| --- | --- | --- | --- |
| 8.1 | Merge `overnight/merge`: dressing, roof falls, lift bell, packaging, contact shadows at strength 3 with a menu switch | In Progress: merged; goldens recorded on both systems, CI pending | Full tests; with contact shadows off the pictures are as before; new goldens on both systems |
| 8.2 | Time per effect on the graphics card, with a limit that can fail a test | Not Started | A scene made too heavy fails; the mine passes |
| 8.3 | Fog and exposure areas in the mine | In Progress: dust from roof falls uses fog areas on `overnight/merge`; no exposure areas yet | Goldens; a scenario reads the exposure change between two areas |
| 8.4 | Baked light with bounces in the mine | Not Started; the baker exists | The bake gives the same bytes on both systems; cost under its limit |

## 0.9.0: the mine played from start to end

Status: **In Progress**. Done when steps 9.1 to 9.7 pass. Listed in working order.

| Step | What | Status | Done when |
| --- | --- | --- | --- |
| 9.4 | Rust 1.96 for the whole project | In Progress: done and tested on Windows on `overnight/editor`; Linux still to run, and CI follows the stable toolchain | `rust-version`, the build scripts and CI use 1.96; full tests on both systems |
| 9.5 | Bot playtest tool: many runs, one report of wins, losses and dead ends | In Progress: method in `docs/research/bot-playtests.md`; `mine_bot` plays the mine today | It stops and resumes; the same seeds give the same report; it finds the known dead end with no fuel |
| 9.1 | The monster hears the generator, with new balance | Not Started | Bots win and lose within the written range; the proof scenarios pass |
| 9.6 | Hand crank that calls the lift without fuel | Not Started | Bots with no fuel left can still win |
| 9.7 | Pickaxe, timber props and things to throw | Not Started | The test in `docs/research/bot-playtests.md` decides which stay; a tool that is not usable is removed |
| 9.2 | Goldens and scenarios from CI; the way in closes behind the player | In Progress: CI is green on `overnight/playable-mine`; the closing is on `overnight/merge` | CI green on both systems; a scenario starts outside and the way in shuts |
| 9.3 | A session played by hand in the window | Not Started | Its replay ends with the same hash; Felipe says how it feels |

## 0.10.0: a zip that anybody can run

Status: **In Progress**. The first public download, with the mine. Done when steps 10.1 to 10.5 pass and Felipe releases it.

| Step | What | Status | Done when |
| --- | --- | --- | --- |
| 10.1 | Packages built in CI | In Progress: the workflow is on `overnight/merge` | The unpacked zip starts and plays headless on both systems |
| 10.2 | Crash folder with log, PC details and session | Not Started; an error log is on `overnight/merge` | A game made to crash leaves all three; the session replays |
| 10.3 | A game as `.exe` plus pack files | Not Started | It runs with no loose assets; one changed byte is refused by name |
| 10.4 | Optional encryption, a new key for each game | Not Started | Off by default; when on, no file header can be found in the pack and pictures are equal |
| 10.5 | `tickora-new` can copy the engine into the game's folder | Not Started | The new game builds offline with the engine's folder renamed |

## 0.11.0 to 1.0.0

Not Started unless the line says otherwise. Each version gets its steps here when it is two versions away.

| Version | What you will see | Done when |
| --- | --- | --- |
| 0.11.0 | An agent furnishes a room (E1 to E5). In Progress: E1 to E3 are built on `overnight/editor`, tested on Windows only | An agent places a lamp, takes a picture, undoes it and saves; the file is as before |
| 0.12.0 | Walk through rooms of any shape (P4 to P18, P22 to P27). In Progress: P1 to P6 are built on `overnight/solver`, to be merged | A scenario climbs a stair, drops and crawls in the game `rooms`, with one hash on both systems |
| 0.13.0 | The editor opens (E6 to E11). Needs 9.4 | Open a project, fly, pick, move, copy, and drag a glTF model in, each checked by a test |
| 0.14.0 | Grab, throw and hide (P19 to P21, P28 to P37) | A thrown bottle draws the creature; doors, drawers and valves follow the mouse; Felipe has played it |
| 0.15.0 | Play inside the editor or in its own window, beside the agent (E12 to E18, 15.1, 15.2). E13 makes two first levels: the horror starter and an empty room | The starter's scenarios pass from its level and the empty room opens and plays; every editor command has an agent tool |
| 0.16.0 | Every new game has a title, saves, settings, key remapping, any controller and two languages | Saved at random ticks and loaded in three games, then 600 ticks with equal hashes |
| 0.17.0 | Real surfaces and air: PBR, cut-out, glow, glass, decals, particles, basic mirrors | Goldens for each; at least 30 fps at 1920x1080, measured on a real GTX 1080 |
| 0.18.0 | Ready-made objects that only need settings, scripts on objects ([ADR 0015](docs/adr/0015-scripts-and-graphs-on-objects.md)), prefabs, areas and hand-placed path nodes | Doors, drawers, levers, wheels, lamps, notes, pickups and breakables work by settings alone and after a load |
| 0.19.0 | A game that remembers: inventory, combining, journal, meters, separate levels, checkpoints. First part of the 5 USD game | Leave a room in disorder and return to the same hash; bots finish the game's first part |
| 0.20.0 | The first Blueprint: graph file, runner, boxes and panel | A door scare is changed while the game runs, with no build, and its scenario passes |
| 0.21.0 | A whole game without Rust: Blueprint objects, functions, construction scripts, debugging, menus | The starter's win and lose scenarios pass on a machine without Rust |
| 0.22.0 | A creature with a moving body: glTF and FBX skeletons, blending, state machines | Walk, run and attack follow the creature's mode, with the same hash |
| 0.23.0 | A creature that thinks: behaviour trees, a ready-made hunter, views of what it senses | Three creatures from three settings files; bots escape within the written range |
| 0.24.0 | Rooms you can hear: echo zones, mixer, music that reacts, 3D sound for headphones. The game's part with the hunter | Fade times and loudness measured in two rooms; the same sound hash on both systems |
| 0.25.0 | Everybody can play it: all scripts and fonts, captions, text size, colour-blind modes, less camera shake | No missing letter or caption, and no cut text at the largest size |
| 0.26.0 | Water, swimming, ropes, carts and a simple car. The game's part with water or its own set piece | Wood floats, a bot swims out, a rope rests at the right length, a car drives a set course |
| 0.27.0 | Build a place by hand: shapes with holes, automatic UVs, ground and plants | The player walks through a cut door hole and over a shaped hill; each stroke is one undo |
| 0.28.0 | Drop any file in: pictures, sounds, models and CSV. PSD and KRA as one flat picture, `.blend` through Blender | Each kind gives the same result as its reference file |
| 0.29.0 | A cutscene made in a timeline window. The game's beginning, end, voices and captions | A cutscene saved in the middle ends the same; moving a key is one undo |
| 0.30.0 | Projects that last: Git panel, project conversion, plugins, console, New Project with both first levels | Projects from each version since 0.13.0 open, with an equal backup |
| 0.31.0 | Anyone downloads the editor: zip, Steam Deck, mods, Workshop, website, signed programs | On a clean machine: unpack, new project, play and package |
| 0.32.0 | The finished game, about 2 hours, with one weak weapon and Chilean Spanish voices with English and Spanish subtitles | About a million bot playtests and Felipe's own playtest pass; no crash and no way to get stuck |
| 1.0.0 | The full engine and a game worth at least 5 USD on Steam | Every feature in `engine-1.0-answers.md` passes on both systems, the file formats become version 1, and Felipe approves |

## After 1.0.0

- 1.5.0: ragdoll mixed with animation.
- 2.0.0: cloth, full destruction, material graph, polished mirrors and reflections; perhaps co-op. Sound graphs then or later, video after it.
- 3.0.0: feet and hands that reach (IK), animations shared between characters.
- No version yet: the endless mine (after the story), VR, a chat panel, leaning.

## Unscheduled

- MCP: one simulation per process; no `outputSchema`.
- ECS: derive macro, systems and schedules, `query3` and above, trig tables (ADR 0001).
- Anti-aliasing, FXAA included; the tolerance table is measured again when it lands.
- Parallax mapping and colour grading (`docs/research/bunker-look.md`).
- `front` and `side` viewports, reserved.
