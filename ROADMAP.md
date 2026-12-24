# Tickora roadmap

Tickora is for Frictional-style first-person 3D games (ADR 0002).

Finished phases: `docs/ROADMAP-HISTORY.md`. Decisions: `docs/adr/`. Findings: `docs/research/`. Releases: `CHANGELOG.md`.

Each phase is one `0.MINOR.0` release; its CHANGELOG entry and git tag use the same version.

## Open items

- Felipe decides: where the demo lives and the default host (phase 9).
- Felipe decides: the demo's game design (phase 9).
- Felipe decides: what counts as proof and whether CI runs it (phase 9).
- Felipe decides: project name, license and release scope (phase 10).

## Phases 1 to 7: core, MCP, scenarios, screenshots, asset pipeline, 3D renderer, audio

Status: **Done** (0.1.0 to 0.7.0). Full text in the history.

## Phase 8: Bunker-level visuals, 0.8.0

Status: **In Progress**. Builds on phase 6; visuals like Amnesia: The Bunker (PRD section 4).

1. Done. Study Amnesia: The Bunker's look; findings in `docs/research/bunker-look.md` before the rest of the list is fixed.
2. Done. Linear space and HDR (design `docs/design/phase-8-linear-hdr.md`, CI run 40891832875): 2.2 power decode of colour textures, 16-bit float light buffer, Hable's filmic curve with a white point, manual exposure, one gamma encode at the end.
3. Done. Spot lights with gobo textures (design `docs/design/phase-8-spot-lights.md`, CI run 40918042503, goldens from 40917327743): HPL3 frustum spots, HPL3 distance falloff for spots and points, tick-driven gobos, the lighting scene; `low` still passes.
4. Done. Shadows from spot lights, and specular highlights (design `docs/design/phase-8-shadows-specular.md`, CI run 41160246291, goldens from 41158610447): HPL3 shadow maps for casting spots, HPL3's spot shadow filter in place of the HPL2 jitter disk (Felipe's choice at step 5), Blinn-Phong specular, a second lighting room; `low` still passes.
5. Done, for review. Normal maps, mipmaps, filtered and anisotropic sampling (design `docs/design/phase-8-normal-maps-filtering.md`), on in the coal mine only; no CI run yet.
6. In Progress. Exposure areas: per-area exposure in sim volumes that fade from one value to another over ticks, as in HPL3; fog reuses the volumes. The engine part is built, for review (design `docs/design/phase-8-exposure-fog-volumes.md`, steps 1 to 4); the mine does not use it yet.
7. In Progress. Distance and height fog, with fog volumes. Both are built in the renderer, for review; the mine has distance fog and no fog areas yet.
8. In Progress. SSAO. The engine part is built, for review (design `docs/design/phase-8-ssao.md`, steps 1 to 6); a golden corner shot and the mine are open.
9. Not Started. Bloom and film grain seeded per tick.
10. In Progress. Sky and ground ambient, then irradiance probes. The engine part is built, for review (design `docs/design/phase-8-ambient-probes.md`, steps 1 to 4); the mine's bake waits for its new map.

## Phase 9: coal-mine demo, 0.9.0

Status: **In Progress**, on the branch `overnight/playable-mine` ahead of phase 8's rest. PRD section 5, design `docs/design/phase-9-playable-mine.md`; decisions made overnight for Felipe to review in `notes/overnight-decisions.md`.

1. Done, for review. Where the demo lives and the default host: crates `tickora-mine` and `coal-mine`; the arena stays the default host.
2. Done, for review. Demo game design and layout.
3. Done, for review. Mine tile grid built into meshes by the generators.
4. Done, for review. Miner: walk, run, lamp; running and the lamp make noise.
5. Done, for review. Monster: investigates noise, hunts on sight in light.
6. Done, for review. Pump generator burning limited fuel keeps tunnels lit.
7. Done, for review. Shaft lift as the exit: it needs the generator running (Felipe); rung for with a bell, it comes in 12 s.
8. In Progress. Seven proof scenarios pass on Windows and in WSL; goldens recorded locally until CI runs on the branch; whether CI runs them (Felipe decides). CI on the branch is blocked by the GitHub token's missing `workflow` scope.
9. In Progress. A window a human plays the game in, with audio and saved sessions. Built and tested headless; not yet checked: the open window, real mouse and keyboard, sound on a device, frame time in the window and on the RTX 2050.
10. Not Started. Exterior opening: the mine yard at night, before the way in closes behind the player.

## Phase 10: public release, 0.10.0

Status: **Not Started**. PRD sections 9 and 12.

1. Not Started. Project name (Felipe decides).
2. Not Started. License: Felipe says proprietary for now, the PRD says MIT OR Apache-2.0 (Felipe decides).
3. Not Started. What the public release covers (Felipe decides).

## Unscheduled

- MCP: one simulation per process; no `outputSchema`.
- ECS: derive macro, systems and schedules, `query3` and above, trig tables (ADR 0001).
- After v1: a scripting layer and a node editor for teammates who don't use agents, with graphs stored as text an agent can edit too (`docs/research/scripting-language.md`).
- Physics and 3D collision (ADR 0003): chosen by Felipe as the next large piece for 1.0; proposed design in `docs/design/physics.md`, waiting for approval.
- Anti-aliasing, after the coal-mine demo (Felipe), FXAA included; the tolerance table is measured again when it lands.
- Parallax mapping, decals and colour grading (`docs/research/bunker-look.md`).
- `front` and `side` viewports, reserved.
