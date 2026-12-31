# Tickora roadmap history

Finished work, moved from `ROADMAP.md`, newest first. Up to 0.7.0 a version was called a phase.

## Work finished since 0.7.0, not released

The version numbers from here down to 0.8.0 are those of the old order; `ROADMAP.md` ends with a table that translates them. All of it is on `main`. No version has been released since 0.7.0.

**Checks that hold for all of it:** all thirteen jobs of CI run 51954297829 passed on e0d0b988: format, clippy, the Python tools, every test in debug and release on Windows and Linux, the starter in its editor and a newly made game. Lines 11 to 20 below came later; for them it is run 52014435212 on 66ea6530, all thirteen jobs, and for lines 21 to 24 run 52352516085 on c6472148, all fifteen. For lines 26 to 31 it is run 52749115433 on 791c2689, every job. Line 25 came after it.

## Finished lines of today's roadmap

These carry the new version numbers.

1. 0.8.0: spot light shadows, normal maps, fog, bloom and contact shadows (`docs/design/phase-8-*.md`).
2. 0.8.0: materials of metal and roughness, one small text file each, with glow and cut-out (`docs/design/surfaces.md` steps 1 to 8, ADR 0011 and 0016). `crates/tickora-render/tests/materials.rs`. The mine has a switch for them.
3. 0.8.0: smooth edges, a last pass over the picture, with a switch in the mine (same tests).
4. 0.8.0: the Mare's head and body keep out of posts and walls (`crates/tickora-mine/src/creature/mare.rs`).
5. 0.8.0, engine part only: many copies of a mesh in one draw, nothing drawn that is out of view, simpler meshes with distance (`docs/design/detail.md`). What is left is in `ROADMAP.md`.
6. 0.9.0: three creatures, the dream, two endings, English and Spanish, the lamp's shutter and a controller in the mine; bot playtests, the generator that is heard, the hand crank and timber props. No person has played it and no real controller was tried.
7. 0.11.0: objects, steps 1 to 17: kinds, scripts, triggers, exits, doors, keys, notes, lamps, sounds, creatures, oil and save places, played by the starter in `small_room` (`templates/starter/tests/things.rs`).
8. 0.11.0: all views of the editor, several objects changed at once, levels opened as they were left, Esc stops Play (`crates/tickora-editor/tests/views.rs`, `play.rs`).
9. 0.12.0: the agent's changes appear in the open editor, with one list of steps for both (`tests/linked.rs` in `crates/tickora-editor` and `crates/tickora-mcp`, ADR 0021).
10. 0.12.0: scripts and materials changed by another program are read again (`crates/tickora-editor/tests/outside.rs`). Backups came later, line 24.
11. 0.8.0: lamps with an edge, shadows of several bulbs and black that is black, in the mine (`docs/design/bunker-look-order.md`, steps 1 to 3, with the frame time on an RTX 3060).
12. 0.8.0: the mine's three creatures in detail (`docs/design/detailed-creatures.md`, with their cost).
13. 0.9.0: bot win rates with the shutter, and again with the first fright (`docs/playtests.md`).
14. 0.9.0: a falling roof pins the creature for six seconds (`crates/tickora-mine/tests/events.rs`), and the creature that startles the player early (`tests/hide.rs`, `tests/passing.rs`).
15. 0.9.0: a slider for the width of the view in the mine, with its number (`crates/coal-mine/src/settings.rs`).
16. 0.11.0: events and steps made with clicks, a script panel, icons and models in the editor, objects steps 20 to 22 (`crates/tickora-editor/tests/when.rs`, `docs/design/editor-events.md`).
17. 0.12.0, in part: an agent writes events and scripts (`crates/tickora-mcp/tests/editing.rs`), and steps changed during Play in the 3D view act at once (`templates/starter/tests/wiring.rs`).
18. 0.13.0, in part: several levels that remember, a creature that follows, and a title, a pack and a journal in every new game (`templates/starter/tests/store_room.rs`, `follower.rs`, `screens.rs`).
19. 0.13.0: Felipe chose the paid game: El Chiflón, the mine.
20. 0.14.0, in part: things to grab, throw and drag, drawers, lids, doors that follow the mouse, and the noise of blows (`templates/starter/tests/workshop.rs`, `crates/tickora-objects/tests/holding.rs`).
21. 0.10.0: the zip built on GitHub, played on Windows and Linux without Rust (`.github/workflows/package.yml`; last run read: 52331049282, on `overnight/all-together`).
22. 0.10.0: one program, no `.com` beside the `.exe`, and a settings folder with the game's name; older files are copied there once (`docs/packaging.md`).
23. 0.12.0: an agent deletes files and changes project settings only after a yes in the editor, and *Preferences* says what holds for many objects (`crates/tickora-editor/tests/asking.rs`, `docs/mcp.md`). No person has answered it in a real window.
24. 0.12.0: automatic backups, and files changed by another program become one step (`crates/tickora-editor/tests/backups.rs`, `docs/design/editor.md` step 18). Not tried in a real window; small choices are open for Felipe.
25. 0.12.0: the agent can do all that a person can (objects step 23): 31 tools for projects, with every view, a grid, one rename that all follows, and backups that come back after a yes. *Bake Light* has no tool; an agent runs the program `bake_light` (`crates/tickora-mcp/tests/rest.rs`, `docs/mcp.md`). No person has answered a question or seen the game's own window open on a real screen.
26. 0.14.0, in part: ladders, ledges, lifts, levers and wheels to place (`templates/starter/tests/machine_room.rs`).
27. 0.15.0, in part: any font, subtitles, text size, colour-blind modes and less head movement (`templates/starter/tests/screens.rs`, `head.rs`).
28. 0.13.0 and 0.27.0, in part: a meter changes the picture and is heard, and a crash leaves a folder (`templates/starter/tests/meters.rs`, `crates/tickora-app/src/crash.rs`).
29. 0.20.0, in part: the hunter for a placed creature, by settings and a text tree (`templates/starter/tests/follower.rs`).
30. 0.23.0: four simple shapes for rooms, with holes cut in them (`crates/tickora-editor/tests/shapes.rs`, ADR 0027).
31. 0.8.0, engine part only: bounced light baked for any level (`crates/tickora-editor/tests/light.rs`, `templates/starter/tests/light.rs`).

## Finished parts of 0.18.0: objects that do something

Status: **Steps 1 to 17 built.** Step 18 lacks its kept pictures. Design in `docs/design/objects.md`.

1. The script language, Rhai without floats, clock or lists, gives one hash on Windows and Linux (`docs/research/rhai-proof.md`, ADR 0015).
2. Kinds with events, actions and readings; lines in a level that name a function; script files that belong to a project; a project's own kinds in files.
3. Scripts and lines are checked before play, with file and line in each message.
4. Triggers, exits and scripts that run in a fixed order and are saved (`crates/tickora-objects`). The starter uses them.

## Finished parts of 0.16.0: what every game needs

1. Saving at any tick and loading again (`docs/design/saving.md`, ADR 0014). The starter saves at a place and at a checkpoint. The mine has none.
2. Named actions, a page to change every key and button, and controllers. No real controller has been tried.
3. A person's own models, pictures and sounds, found without a list (`docs/design/own-files.md`).
4. Picture tests that see in the dark, prompts in screenshots, frame time on a recorded run.

## Finished parts of 0.11.0, 0.13.0 and 0.15.0: the editor

Status: **Steps 1 to 17 built, and 18, with backups.** Design in `docs/design/editor.md`.

1. Levels as text with undo, and eleven tools for an agent to edit them with no window.
2. The editor's window: 3D view, object list, details, handles, file browser, dragging a model in, New and Open Project.
3. Play in the view and in its own window, from a game's own editor. `tickora-editor` alone holds no game.
4. A terminal with every shell of the computer.

## Finished parts of 0.12.0: rooms of any shape

Status: **Steps 1 to 18 and 22 to 25 built.** Felipe has not walked through `rooms`. Design in `docs/design/physics.md`.

1. Our own solver with fixed-point numbers, ported from Box3D (ADR 0007).
2. A walking player: stairs, slopes, jump, crouch, fall; the small game `rooms`.
3. Placed models are solid in the starter, for the player, the creature, sight and sound (ADR 0013).

## More finished parts of 0.9.0 and 0.10.0: the mine

1. The monster hears the generator (9.1), the hand crank (9.6) and Rust 1.96 (9.4).
2. Pickaxe, props and thrown coal were built and tested by bots (9.7). The props stayed (`docs/research/mine-tools-test.md`).
3. Bots that play many seeds, stop and go on, and write one report (9.5, `docs/playtests.md`).
4. The Stooper, the Hide and the Blind Mare, with skeletons and animations, the dream and both endings (`docs/design/creatures.md`). No person has played or heard them.
5. English and Spanish, the lamp's shutter, a controller in the mine.
6. The way in closes behind the player (part of 9.2).
7. A command that packs a game for Windows or Linux (`docs/packaging.md`). The workflow that does it on GitHub has never run, so 10.1 stays open.

## Finished parts of 0.9.0: the mine to play

Status: **Built, version not finished.** The tests and the picture and proof scenarios pass in CI on Windows and Linux (run 51526735126). How it feels to play is Felipe's to judge. What is left is in `ROADMAP.md`. Design in `docs/design/phase-9-playable-mine.md`.

1. The mine lives in the crates `tickora-mine` (rules and look) and `coal-mine` (window and menus); the arena stays the default host.
2. Game design, layout and tile grid turned into meshes by the generators.
3. The miner: walk, run, hand lamp; running and the lamp make noise.
4. The monster: goes to noise, hunts on sight in light.
5. A generator that burns limited fuel keeps the tunnels lit; the lift needs it running and takes 25 s to come.
6. Ten scenarios for the mine, two of them with pictures recorded on Windows and Linux.
7. The way in: lamp room, yard, stair and vault, with a scenario that starts on the surface and wins (`scenarios/mine-surface-win.json`). The way in closing behind the player is on `overnight/merge` and not finished.
8. A window with menus, settings, sound and saved sessions, built and tested without opening it. The open window is still to be checked by hand.

## Finished parts of 0.8.0: the mine in its best light

Status: **Built, version not finished.** Tests pass in CI on Windows and Linux (run 51526735126, except where another run is named). What is left is in `ROADMAP.md`.

1. Study of the look of Amnesia: The Bunker (`docs/research/bunker-look.md`).
2. Linear space and HDR: 16-bit float light buffer, Hable's filmic curve, manual exposure, one gamma encode at the end (`docs/design/phase-8-linear-hdr.md`, CI run 40891832875).
3. Spot lights with gobo textures: HPL3 frustum spots and distance falloff, gobos driven by ticks (`docs/design/phase-8-spot-lights.md`, CI run 40918042503, goldens from 40917327743).
4. Shadows from spot lights, and specular highlights, with HPL3's shadow filter (`docs/design/phase-8-shadows-specular.md`, CI run 41160246291, goldens from 41158610447).
5. Normal maps, mipmaps, filtered and anisotropic sampling, used by the mine (`docs/design/phase-8-normal-maps-filtering.md`).
6. Distance and height fog, beam haze, bloom, film grain seeded per tick, vignette and saturation, used by the mine (`docs/design/phase-8-air.md`).
7. Exposure areas and fog areas, engine part only (`docs/design/phase-8-exposure-fog-volumes.md`).
8. Sky and ground light and irradiance probes with their baker, engine part only (`docs/design/phase-8-ambient-probes.md`).

## Phase 7: audio, 0.7.0

Status: **Done** (0.7.0, CI green on Windows and Linux, run 40764387479). Designs in `docs/design/phase-7-noise.md`, `phase-7-audio-output.md`, `phase-7-sounds.md` and `phase-7-hearing.md`; prior art in `docs/research/agent-hearing.md`.

1. Done. Noise as simulation state: events with position and loudness the monster can hear (`docs/design/phase-7-noise.md`, CI run 40697705009).
2. Done. Headless audio output a scenario can check; Keel for mixing and mastering (`docs/design/phase-7-audio-output.md`, CI run 40717357273).
3. Done. CC0 and generated sounds through the phase 5 tools (`docs/design/phase-7-sounds.md`, CI run 40731326989).
4. Done. Agent hearing: Corpofobia's `audio_listen` describes rendered audio in text through `tickora_listen` and the scenario CLI (`docs/design/phase-7-hearing.md`, CI run 40764387479).

## Phase 6: grey-box 3D renderer, 0.6.0

Status: **Done** (0.6.0, CI green on WARP and lavapipe, run 40619161517). ADRs 0002 and 0003; design in `docs/design/phase-6-renderer.md`; tolerance measurement in `docs/research/tolerance-presets.md`.

1. Done. GLB reader dependency, approved by Felipe: `gltf =1.4.1` (MIT OR Apache-2.0), default features off, only `utils` and `names`.
2. Done. `perspective` viewport (Unreal `ELevelViewportType`) and an eye-height camera string. Arena default `perspective -2500 0 170 0 0 0 90`, 170 cm from Lyra (Felipe); CI run 40615790132.
3. Done. Depth buffer and mesh drawing: reversed-Z `Depth32Float`, `Scene3` instances from meshkit GLBs, `unlit` and `wireframe`; 6 render tests pass on RTX 2050 and WARP locally and in CI run 40599315260 (WARP, lavapipe).
4. Done. Textures from the PSX bake: by material name, nearest and repeat, no mipmaps; a checker through `checker_maps` and `psx_bake` renders its exact texels on RTX 2050 and WARP locally and in CI run 40599885889 (WARP, lavapipe).
5. Done. Point lights with distance falloff (lamp, generator): `lit` view mode, up to 16 lights, Karis 2013 equation (9); 5 lighting render tests pass on RTX 2050 and WARP locally and in CI run 40602838231 (WARP, lavapipe).
6. Done. Tolerance presets `low`, `medium`, `high`: Unreal's 16, 24, 32 per channel, block 0.10, frame 0.02 (Felipe); `low` passes all four adapters in `docs/research/tolerance-presets.md`; CI run 40618435179.
7. Done. 3D goldens in scenarios: ten arena perspective shots (lit, unlit, wireframe) with `low`, goldens from CI (WARP, lavapipe); the top shots kept as the debug view; CI run 40619161517.

## Phase 5: asset pipeline, 0.5.0

Status: **Done** (0.5.0, CI green with 67 tool tests on Windows and Linux). Tools listed in `docs/research/demo-toolkit.md`; ADR 0003.

1. Done. CC0 texture fetchers (ambientCG, Poly Haven, Texture.ninja, `fetch_missing`, `fetch_cc0`) in `tools/`, manifest committed under `specs/`; 10 tests, live ambientCG fetch checked.
2. Done. CC0 sound search and fetchers (BigSoundBank, Freesound CC0, Red Library, Commons, OpenGameArt) in `tools/cc0_audio/`, manifests under `specs/audio/`; live search and Freesound fetch checked.
3. Done. `meshkit`, `interior_kit` and the mesh checks (`check_mesh`, `mesh_gate`, `uv_check`, `coplanar_check`, `canonical_glb`) in `tools/`; 45 tool tests; a probe tunnel piece built, gated and rendered with F3D.
4. Done. `psx_bake` and `contact_sheet` in `tools/cc0_textures/`; 47 tool tests; the fetched ambientCG rock baked to a 64 px PSX texture and sheeted.
5. Done. `docs/licences/` for non-CC0 records and `build_credits` (with `song_licences`); 67 tool tests; credits built from real ambientCG and Freesound manifests.
6. Done. Python dependencies approved by Felipe and pinned in `tools/requirements.txt` (numpy 2.5.4, Pillow 12.3.0, soundfile 0.14.0, trimesh 5.1.1); repo `.venv` imports all four.

## Phase 4: screenshot capture, 0.4.0

Status: **Done**. `tickora-render` with wgpu offscreen (DX12, Vulkan), Unreal-style top camera, golden comparer and per-bucket goldens, the `tickora_screenshot` tool, screenshot assertions; four adapters render identical frames (`docs/screenshots.md`).

## Phase 3: scenario files and assertions, 0.3.0

Status: **Done**. JSON scenarios with hash, count, query and field assertions (`docs/scenarios.md`), the `tickora-mcp scenario` CLI with exit codes, the `tickora_run_scenario` tool on a fresh host.

## Phase 2: MCP server over stdio, 0.2.0

Status: **Done**. `tickora-mcp` serving both MCP eras (2026-07-28 and legacy `initialize`), `Host` trait, demo arena, six tools; registered in Claude Code with one command in `.mcp.json`.

## Phase 1: repository and simulation core with replay, 0.1.0

Status: **Done**. Cargo workspace; `tickora-core` with PCG32 RNG, FNV-1a state hash, tick-indexed input log (`TKIL` v1), `Runner` with chained replay hash, `Fx` Q32.32 fixed point (ADR 0001), sparse-set ECS with field introspection; CI on Windows and Linux in debug and release.
