# What stands between Tickora and 1.0

Read from the code and docs, then checked by a second reader. Status here is the finding, not a schedule; what 1.0 requires is Felipe's decision. Sizes: S, M, L.

## Chosen by Felipe

**3D collision and physics is the next large piece.** Asked which big missing piece to design first for a real engine, Felipe chose it: "Free-form rooms, stairs and ledges, then objects you can grab, drag and throw". The design is `docs/design/physics.md`; Felipe approved building it once the web research he asked for is in, and nothing of it is built yet. It moves collision from "can follow 1.0" below to before 1.0. Animated creatures (skinned meshes) keep their place there.

- **1.0 is more than physics:** every item that makes the engine as usable as Unreal Engine 4 has to be reviewed with Felipe, visual scripting like Blueprints included. The lists below predate this and are not the final scope.

## Needed for a credible 1.0 (proposed)

Built since this list was written: named hosts in a registry, `--host` for the live server, a first-person default screenshot, `wind` in the schema, and saving, loading and exporting live sessions.

### No template and no documented path to a new game (L)

Evidence: A search of README.md and docs/ finds no 'getting started', 'new game' or 'template'; README.md goes from playing the mine to scenario files. crates/ holds only the engine crates plus the mine. docs/research/scripting-language.md:13 states tickora-mcp must be rebuilt for every new game. To start today a newcomer copies: the simulation shape (crates/tickora-mine/src/sim.rs:42-145), the input codec (crates/tickora-mine/src/command.rs:31-71), a 13-method Host written by hand (crates/tickora-mcp/src/mine.rs:95-230), the asset loading macros (crates/tickora-mine/src/look.rs:511-571) and the window crate (crates/coal-mine/src/app.rs, play.rs, session.rs, sound.rs, audio.rs, input.rs, settings.rs).

Work: After the engine extraction items below, add a small first-person starter game: one room, a lamp, one creature that hears noise, one exit, one passing scenario and its own .mcp.json. Add a `new-game <name>` command that copies it out as a standalone workspace with git or path dependencies. Write docs/making-a-game.md and an agent-facing CLAUDE.md/AGENTS.md inside the template. Done check: CI generates a game in an empty directory, builds it, runs its scenario and takes a screenshot.

Built: `templates/starter`, `cargo run -p tickora-new -- <name>` and `docs/making-a-game.md`. The CI step is in `ci.yml`; it has not run on the CI machines yet. Open: the licence of the template and of the games made from it.

### Adding a game means editing the engine: hosts are a closed enum and tickora-mcp depends on the demo (M)

Evidence: crates/tickora-mcp/Cargo.toml:13 depends on tickora-mine. HostKind is the closed enum Arena/Lighting/Mine at crates/tickora-mcp/src/scenario.rs:47-52 with a fixed parse list below it. The same match is repeated in crates/tickora-mcp/src/main.rs:92-96 and crates/tickora-mcp/src/tools.rs:283-287. Server<H: Host> is already generic (crates/tickora-mcp/src/server.rs:21-32), but the scenario path is not.

Work: Replace HostKind with a registry of named host factories passed to the server and the CLI. Expose one entry point, such as tickora_mcp::run(registry), so a game's own binary gets MCP and the scenario CLI in a few lines. Move MineHost and mine_bot out of tickora-mcp into a mine-side crate, and keep the arena and lighting as registered fixtures. Existing scenario files keep their host names.

### Live MCP simulation is always the arena, so an agent cannot drive a real game (M)

Evidence: crates/tickora-mcp/src/main.rs:30-31 serves only ArenaHost::new(0). docs/scenarios.md:107 says the live simulation is 'always the arena'. ROADMAP.md:60 lists one simulation per process. The agent can reach the mine only through whole scenario runs, not step, query, screenshot or listen.

Work: Add `--host <name>` to the server and a host argument to tickora_reset (or a tickora_list_hosts/select tool). Return the active host in tickora_state_hash. Add session tests that step, query, screenshot and listen on the mine over stdio.

### MCP surface is wrong for a first-person game: blank default screenshot, missing wind input (S)

Evidence: tickora_screenshot defaults to viewport top (crates/tickora-mcp/src/tools.rs:82, crates/tickora-mcp/src/shot.rs:185), and MineHost::scene returns an empty scene (crates/tickora-mcp/src/mine.rs:198-204), so a default shot of the mine would be a blank frame. MineHost accepts 'wind' (mine.rs:25,56) but its input_schema omits it (mine.rs:149-156), and so does the tickora_run_scenario description (tools.rs:71). The server instructions at server.rs:19 do not mention scenarios, screenshots or listening.

Work: Let the host declare its default viewport and make perspective the default for 3D hosts. Make the 2D scene() optional on Host. Add wind to the schema and the description, with a test that every accepted command validates against input_schema. Rewrite the server instructions around the step, look, listen, prove loop.

### Window, loop, sound device, sessions and settings live in the demo, typed to the mine (L)

Built: `crates/tickora-app`, see `docs/design/app-crate.md`. The menu's state moved, its drawing did not. The paths below are from before the move.

Evidence: Generic code sits in crates/coal-mine: fixed-step pacing (src/pacing.rs:8-23), resampler and ring buffer (src/sound.rs:11-54), audio device (src/audio.rs:22-70, typed to &Mine), window and mouse grab (src/app.rs:68-125), session save/load/replay (src/session.rs:79-123, typed to Command and Mine), overlay canvas and font (src/canvas.rs, src/font.rs), settings file (src/settings.rs). src/play.rs:50 mixes this with mine rules, menus and a backdrop tile fixed to one map (BACKDROP_TILE). No engine crate opens a window; only the render surface is shared (crates/tickora-render/src/renderer/window.rs:106).

Work: Create an engine crate (for example tickora-app) with a Game trait: tick, commands from input, scene and overlay, audio block, prompt. Move the loop, window, device audio, sessions, replay, settings store, canvas, font and base menus there, generic over the game. Port coal-mine onto it with unchanged state and replay hashes as the check.

### Horror gameplay building blocks live in tickora-mine, not the engine (L)

Evidence: First-person movement and sliding collision (crates/tickora-mine/src/movement.rs:18-100), tile grid with line of sight and pathfinding (src/grid.rs:32-222), monster senses and patrol/investigate/hunt/search (src/monster.rs:45-220), wall sound occlusion (src/occlusion.rs:47-60) and visible-tile culling (src/look.rs:454-495) are reusable but tied to the mine. Grid::parse accepts only the cells '#.oSLGFM' and requires exactly one S, L, G and M (src/grid.rs:58-79). The core offers only noise and hearing (crates/tickora-core/src/noise.rs).

Work: Extract a gameplay crate: a grid with a caller-defined cell legend, first-person mover, line of sight, path steps, a stalker state machine with tunable numbers, interaction prompts, and grid occlusion. Keep the mine as its first user. Done check: mine replay hashes unchanged and the starter game uses the same crate.

### No engine asset loader: every game hand-writes include_bytes tables and panics on bad files (M)

Evidence: Meshes and textures load through private macros with paths fixed to assets/gen/mine (crates/tickora-mine/src/look.rs:511-552), repeated in creature.rs:705-716, hands.rs:220-232 and objects.rs:33-45. Sounds are a hand-written constant list and match (crates/tickora-mine/src/sounds.rs:80-205). The layout.csv reader sits in the MCP crate and panics on a missing column or a bad number (crates/tickora-mcp/src/lighting.rs:400-429). Material shine is typed in code (look.rs:600-606).

Work: Add an asset set in the engine that reads a generated folder and its manifest: meshes, textures, normal maps, material values, sounds, layout.csv, with errors that name the file. Support a folder during development and an embedded pack for release builds. Move layout_rows into it and return Result.

### No public API docs and no guide to the asset tools (M)

Evidence: A grep finds zero comment or doc lines in crates/**/*.rs, against over 500 public functions and types in core, audio, render and mcp. No crate has a README. No README exists anywhere under tools/, which holds 25 or so tool folders. Existing user docs cover only docs/scenarios.md and docs/screenshots.md. CI has no `cargo doc` step (.github/workflows/ci.yml:57-60).

Work: The project bans comments in code, doc comments included, so write one README per engine crate, pulled into rustdoc with #![doc = include_str!(...)], with compiled examples as doctests: Sim and Runner, Component, sound bank and mixer, Scene3, Host. Add docs/assets.md covering spec to GLB, texture bake, sounds, checks and credits. Cut the accidental public surface before 1.0 freezes it. Add cargo doc with warnings denied to CI.

### No packaged playable build (M)

Evidence: GitHub has seven tags and no release (gh release list is empty); ci.yml uploads only scenario frames (.github/workflows/ci.yml:70-75). Assets are already embedded with include_bytes, so the exe carries them, but settings and sessions use paths relative to the working directory: work/settings.txt (crates/coal-mine/src/settings.rs:8) and work/sessions (crates/coal-mine/src/main.rs:60). coal-mine has no build.rs, so no icon (only crates/tickora-mcp/build.rs sets one), and main.rs has no windows_subsystem setting, so a console window opens. Linux builds are silent unless built with --features alsa (README.md:32).

Work: Add a package command and a release workflow that builds Windows and Linux archives with the exe, a short readme, credits, the Special Elite licence text and a dependency notice list. Store settings and sessions in the user's data folder. Add the icon and hide the console in release. Build Linux with sound. Smoke test: run the packaged exe from another folder with --measure --headless and --replay. Make the command work for template games too.

### Licence is missing and the repository contradicts itself (S)

Evidence: README.md has no licence section, no LICENSE file is tracked at the root, no Cargo.toml has a license field, and GitHub reports licenseInfo null on a public repository. PRD.md:68 says MIT OR Apache-2.0; ROADMAP.md:55 says proprietary for now; assets/gen/mine/CREDITS.md says 'All rights reserved'. The closed-engine policy also differs: PRD.md:91 allows behaviour notes only with clean-room separation, while CLAUDE.md (Binary research) allows porting a function from decompiled logic.

Work: Blocked on Felipe's choice. Once chosen: add the licence files, the license field in every Cargo.toml, a README section that separates engine code, demo content and third-party assets, matching text in CREDITS.md and its generator spec, and one consistent policy in the PRD and CLAUDE.md. Add a CI check that every shipped asset has a licence record.

### The playable work is not on main and has never run in CI (M)

Evidence: HEAD is 148 commits ahead of main, and origin/overnight/playable-mine is 24 behind the local branch, so someone who clones the default branch gets no coal mine. CI triggers only on pushes to main and pull requests (.github/workflows/ci.yml:3-6). notes/overnight-decisions.md:7 records that the push changing the workflow was refused because the token lacks the workflow scope. The last CI run listed is on main at d10d2ad.

Work: Get CI green on the branch (needs the scope below), fix what it finds, then merge to main and push.

### Known renderer hang and crash with no cause, and GPU waits that never time out (M)

Evidence: notes/overnight-decisions.md:51: programs that create several renderers at once hang or crash in roughly 1 run in 12 to 50, cause not found. crates/tickora-render/tests/render.rs:9-12 still creates one renderer per call, unlike the shared ones in the other render tests. Frame readback waits forever (crates/tickora-render/src/renderer.rs:1194, renderer/window.rs:281). No device-lost or uncaptured-error handler exists in the crate. CI has no timeout-minutes (.github/workflows/ci.yml:9-14).

Work: Write a stress tool that creates renderers in parallel, find the cause, and either fix it or enforce one device per process inside the engine. Share the renderer in render.rs. Replace the endless waits with a timeout that returns an error, handle device loss (rebuild, or a clear message after saving the session), and add a CI job timeout. Done check: 200 clean stress runs.

### Unexplained 70 to 100 ms frames, and no GTX 1080 measurement (M)

Evidence: notes/overnight-decisions.md, 'Menus, light and fog': single frames near 100 ms appear in every measurement and are not explained. The same file (GTX 1080 entry) says no GTX 1080 has run the game; figures of about 6 ms at 1920x1080 come from an RTX 3060. docs/research/bunker-audits.md:54 records the monster and object change with frame time not measured.

Work: Add per-stage CPU and GPU timing to the measure mode, find the long frames (first texture upload, pipeline creation and scene rebuild are candidates to test), warm those up at load, and cache static level geometry. Report median, 99th percentile and worst frame, with a limit the measure command can fail on. The GTX 1080 run itself needs that card.

### MCP registration compiles the engine before it can answer (S)

Evidence: .mcp.json starts the server with `cargo run -q --release -p tickora-mcp`, so a fresh clone builds wgpu before the handshake. In this session the tickora server failed with 'Connection closed'; I did not find the cause, but notes/overnight-decisions.md:21 says the default toolchain cannot link here while drive D: is missing. README.md:18 promises one-command registration and the README never gives the command. A running server also locks the exe and breaks `cargo test --release` (notes/session-notes.md).

Work: Document two steps: build, then register the built binary, with the exact command. Ship tickora-mcp in the release archives so it can be registered without Rust. Add a `tickora-mcp doctor` check for adapter, assets and version. Test the handshake from a clean clone in CI.

### README, PRD and ROADMAP claims that are false or out of date (S)

Evidence: README.md:98 says normal maps and fog come next; CHANGELOG.md:15-16 lists both as built. README.md:82 says all adapters render the arena identically and goldens match exactly; docs/screenshots.md:61 limits that to the top view, and the 3D shots use the low tolerance. README.md:80 describes only the top camera, though the perspective one exists (tools.rs:80). README.md:15-20 lists shipped features as 'Planned for v1'. ROADMAP.md:30,32 marks distance fog, bloom and grain Not Started. docs/design/phase-9-playable-mine.md:37 says a second Esc quits; README.md:44-46 has Esc resume and Q quit.

Work: Correct each claim, lead the README with the agent loop on a first-person game and a short clip or frames, and link the new-game guide. Add a check that README commands and named files exist.

### Versions: no 1.0 defined, wrong minimum Rust version, no stability promise (S)

Evidence: PRD.md:122 and ROADMAP.md:50 end at 0.10.0; no document says what 1.0 requires. The workspace is still 0.7.0 (Cargo.toml:6) while phases 8 and 9 sit under Unreleased (CHANGELOG.md:5). rust-version is 1.87 (Cargo.toml:9), but crates/coal-mine/src/app.rs:366-367 and play.rs:445-446 use `if let ... && ...` chains, which became stable in Rust 1.88. CI uses only the current stable toolchain (.github/workflows/ci.yml:46), so it cannot notice.

Work: Set rust-version to 1.88 and add a CI job on that version. After Felipe confirms the 1.0 criteria, write them into ROADMAP with a check for each. Document what stays compatible: the scenario format, MCP tool names, the input log format and the public API, and state that state hashes may change between versions.

### The window has never been verified by a person (S)

Evidence: notes/overnight-decisions.md:9: mouse and keyboard input, a session played in the window, window frame time and sound on a device are not verified. The Sound section of that file says nobody has listened to any of the audio, and the Rules section says no person has played the balance. ROADMAP.md:47 lists the same open checks.

Work: Prepare a short playtest checklist and a build: focus loss, mouse capture, resize, fullscreen, sound device change, both endings, replay of the saved session. Fix what it finds. An agent can prepare and fix; the playing and listening need Felipe.

### MCP screenshot, listen and run-scenario tools accept any path (S)

Evidence: `path` and `sheet` in `crates/tickora-mcp/src/tools.rs` go to disk unchecked for these three tools, while `tickora_save_log`, `tickora_load_session` and `tickora_export_scenario` accept only relative paths without `..`. That check reads the text only, so a link inside the working directory is followed.

Work: use one path check for all six tools and resolve links before opening. Tests that write to a temporary folder must start the server there.

## Can follow 1.0 (proposed)

### Bloom draws nothing on the Windows 10 software renderer (S)

Evidence: with `TICKORA_ADAPTER=software` on Windows 10, `bloom_spills_light_around_a_source_above_the_threshold` fails and the settings tests count 0 changed pixels for bloom. The same tests pass on hardware, on the CI Windows runner's software renderer and on lavapipe. Code from before the speed pass fails too.

Work: find which bloom stage comes out black there and use a form that renderer draws, or name the limit in the docs.

### Remaining CI gaps (M)

Evidence: .github/workflows/ci.yml:52-60: Python tests run first, so a failure there skips the Rust steps (noted in notes/sessions/chat-18.md:14). Clippy and tests never build the alsa feature, the only path with Linux sound. There is no dependency cache, no licence or advisory check, no replay of a saved session across the two systems, and actions are pinned to moving tags.

Work: Split into jobs: Python tools, Rust lint, tests per system, the alsa build, docs, minimum Rust version, dependency check, template smoke test. Add caching and timeouts. Replay one committed session file on both systems and compare hashes. Upload failed frames next to their goldens.

### Sound tool needs a separate project at a fixed Windows path (S)

Evidence: tools/audio_bake/bake.py:24 defaults to C:\Projects\Keel and loads its meters from there (lines 29-31,133). An outside developer cannot level sounds without obtaining Keel, and no document in tools/ or docs/ explains it.

Work: Document how to get Keel and set the KEEL variable, drop the machine path as default, and fail with a clear message. If Felipe agrees, fall back to pyloudnorm, already in tools/requirements.txt, when Keel is absent. Cover it in docs/assets.md.

### Agent cannot export or replay the live session (M)

Evidence: ROADMAP.md:60: no input-log export or replay tool and no outputSchema. MineHost keeps the log (crates/tickora-mcp/src/mine.rs:98,118) and coal-mine writes .tkil files (crates/coal-mine/src/session.rs:79), but the MCP server can neither read nor write them. A bug a person hits while playing cannot be handed to the agent as a live state.

Work: Add tools to save the live log, load a session up to a tick, and turn a live run into a scenario file with its hashes. Add outputSchema to the tools that return structured data.

### Levels are limited to flat 3 m tiles and creatures to unrigged meshes (L)

Evidence: Movement and sight work only on the tile grid (crates/tickora-mine/src/movement.rs, grid.rs:6-7), with one floor height. ROADMAP.md:63 leaves 3D collision unscheduled under ADR 0003. The mesh reader rejects skins and morph targets (CHANGELOG.md:60), so the monster is built from posed meshes. The world has no built-in doors, triggers or notes, which Frictional-style games rely on.

Partly replaced: collision and slopes now come before 1.0, see "Chosen by Felipe" and `docs/design/physics.md`.

Work: For 1.0, state the tile-grid limit plainly in the docs and add doors, triggers and readable notes to the gameplay crate. After 1.0, design fixed-point box collision and ramps, then skinned meshes; each needs a design and an ADR with Felipe.

### Rest of phase 8: exposure areas, fog volumes, ambient occlusion, ambient light (L)

Evidence: ROADMAP.md:29-33 lists exposure areas, fog volumes, SSAO and ambient probes as not started. Distance fog, bloom and grain already exist as scene settings (CHANGELOG.md:16).

Work: Build exposure areas first, as they matter most for moving between dark and lit rooms, then SSAO with a deterministic pattern. Report the frame time of each and make each a setting. Fog volumes and probes can follow 1.0.

## Corrections from the check

- 'Mine golden images are stale': no longer true. Commit 0d9883e re-recorded all 12 mine goldens on both platforms while this workflow ran. Still true: they are local recordings, not CI ones, and CI's record step skips the mine files. I did not run the scenario tests.
- 'The playable work is not on main and has never run in CI': the main point holds, but its numbers are out of date. HEAD is now 151 commits ahead of main, not 148, and origin/overnight/playable-mine is level with the local branch, not 24 behind.
- 'Unexplained 70 to 100 ms frames': two parts are out of date. The merged monster and object change is now measured (docs/research/bunker-audits.md: median 6.9 ms at 1920x1080 on the RTX 3060, 99th percentile 9.5 and 9.9 ms), and the worst single frames are now 122 to 126 ms. measure.rs already reports median, 95th, 99th percentile and worst frame. Still open: the cause, per-stage timing, a failing limit and a GTX 1080 run.
- 'Sound tool needs a separate project': the claim that no document in docs/ explains it is false. docs/design/phase-7-sounds.md explains the KEEL variable, the default path and why meters.py is imported. The fixed default path and the missing user-facing guide are real.
- 'Versions': the Rust 1.87 problem is real but understated. The same `if let ... &&` chains are also in crates/tickora-render/src/renderer/scratch.rs, crates/coal-mine/src/settings.rs and a tickora-audio test, so the engine crate itself needs 1.88, not just the demo.
- 'No template and no documented path to a new game': docs/research/scripting-language.md says tickora-mcp must be rebuilt for every new game, but marks it as the author's reading and not a finding. The code supports it, so the gap stands.
- Main evidence confirmed for: closed HostKind enum, live MCP always the arena, blank default mine screenshot, wind missing from the schema and descriptions, demo-bound window and session code, the fixed grid legend, no asset loader, no API docs, missing licence, the PRD and CLAUDE.md contradiction, endless GPU waits, no device-lost handler and stale README and ROADMAP claims. I did not check every line number, or investigate the renderer hang or the MCP connection failure.

## Felipe decides

- Project name: keep Tickora or change it, before the crate names and the template freeze it (ROADMAP.md:54).
- Licence of the engine code: PRD.md:68 says MIT OR Apache-2.0, ROADMAP.md:55 says proprietary for now. Without a choice, the public-release items stay blocked.
- Licence of the demo content (mine meshes, generated art, the logo, El Chiflón del Diablo as a game), which CREDITS.md now marks 'All rights reserved', and whether template games may reuse those assets.
- Closed-engine policy: PRD.md:91 (behaviour notes only) or CLAUDE.md (functions may be ported from decompiled logic). The two texts disagree.
- What 1.0 means and which items above are required for it; the ROADMAP stops at 0.10.0.
- When to merge overnight/playable-mine into main, and approval of the phase 9 items marked 'Done, for review' and of notes/overnight-decisions.md.
- Granting the GitHub token the workflow scope (gh auth refresh -s workflow), so CI can be changed and run on the branch.
- Whether CI runs the mine's proof scenarios and what counts as proof (ROADMAP.md:13).
- Which game the live MCP server opens by default: the arena, the mine or the starter template (ROADMAP.md:11).
- Version tags and GitHub releases, including whether to publish 0.8.0 and 0.9.0 before 1.0.
- Whether to publish to crates.io (publish = false today) or stay with git dependencies and release archives.
- Whether the audio tool may use pyloudnorm when Keel is not installed.
- Playing the game and listening to it, and access to a GTX 1080 to confirm the minimum hardware.
- New crates and dependencies: the PRD requires his approval for each dependency, and any ADR on collision or skinned meshes needs his input.

## Build order for the renderer designs

- 1. Exposure and fog areas, steps 1 to 4: core area module, FogArea, the air pass and its cost. First because it touches atmosphere.rs, renderer/air.rs and Scene3 but not MESH_SHADER, so it cannot collide with the other two. Compare arena and lighting bytes, then commit.
- 2. Ambient probes, steps 1 and 2: ambient module, frame group binding 3, the starting-light parameter on `lit`, probed entry points. Before SSAO, because SSAO multiplies that starting light and must compile the probed entry points. This departs from the ROADMAP numbering (SSAO is 8, probes are 10).
- 3. Ambient probes, steps 3 to 5: file format, baker, mine bake. Mostly new files. The one shared file is look.rs.
- 4. SSAO, steps 1 to 7: occlusion module, light flags, Scratch formats, prepass, blur, bind group 2, and MESH_SHADER compiled twice over the final set of entry points. Compare arena and lighting bytes again.
- 5. Mine state changes together: Generator::level from the probes, plus ExposureState and the exhaust fade. All of them change the mine's state hash, so saved sessions break once instead of twice.
- 6. effect_cost variants for all three. Its `only` function must reset fog_areas, probes, hemisphere and SSAO in every other variant. Run it on the RTX 3060 and name the adapter. A GTX 1080 figure needs that card.
- 7. Mine tuning last, in this order: probes and glow lights, then SSAO flags on the fill lights, then exposure and fog values. Felipe judges the contact sheets. Record mine goldens once, at the end.
- 8. After ROADMAP 9.10: vault and surface areas, and a new probe bake for the new map.
- Shared edit points at every step: each new Scene3 field means updating every full Scene3 literal (demo.rs, lighting.rs, look.rs and the render tests), and each PointLight field the 19 lines a search finds with `PointLight {`. Build in sequence on one branch, not in parallel.
