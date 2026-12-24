# Tickora roadmap history

Finished work, moved from `ROADMAP.md`, newest first. Up to 0.7.0 a version was called a phase.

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
