<img src="assets/brand/tickora.svg" width="128" height="128" alt="Tickora logo: a black canary on yellow">

# Tickora

A deterministic game engine in Rust with a built-in MCP server, for building games with coding agents and no editor. The agent writes the game, the engine runs it headless and checks it against scenario tests, and then a person plays it.

![Status](https://img.shields.io/badge/status-in%20development-orange)
![Language](https://img.shields.io/badge/language-Rust-blue)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-blue)

## Why

I work in Unreal and Godot. When an agent works on those engines it goes through the GUI or a bridge plugin, not the engine's own data, and every round trip is slow. Tickora is built for agents from the start, so the agent reads the game state directly and decides when the simulation steps.

## Planned for v1

- A deterministic simulation core with a fixed tick, a seeded RNG and input-log replay. The same seed and inputs give the same state on Windows and Linux, and replay hashes prove it.
- An MCP server built in, talking over stdio, registered with one command.
- Scenario files with assertions, so a game can be tested without anyone playing it.
- Headless screenshots through wgpu offscreen rendering.

The data model is an ECS and game logic is written as Rust crates. There is no visual editor in v1.

## Play the coal mine

A short first-person game built on the engine: fuel the generator, run the shaft lift's winch and get out of an abandoned coal mine. Something else is down there. It comes to noise, and it hunts what it can see in the light.

```
cargo run --release -p coal-mine
```

You need the [Rust toolchain](https://rustup.rs). On Windows that includes the Visual Studio C++ Build Tools. On Linux the game runs without sound unless you install the ALSA headers and add `--features alsa`.

The game opens on its main menu, under the title El Chiflón del Diablo, the mine in Lota, Chile, that it is set in. Menus take the arrows or W and S, Enter and Esc, or the mouse.

| Key | Action |
| --- | --- |
| W A S D | Walk |
| Mouse | Look |
| Shift | Run, which is loud |
| F | Lamp on or off; it hisses, and it makes you easy to see |
| E | Pick up fuel, pour it into the generator, start or stop the generator, start the lift's winch |
| R | Held during play, winds the lamp, which is loud and stops you running |
| Esc | Pause, and resume |
| R, after an ending or while paused | Restart; while paused it asks first |
| Q | While paused, quit; it asks first |

Settings has five tabs, changed with Q, E, Tab or the mouse. Graphics has Low, Medium, High and Epic presets and a switch for shadows, shadow edges, normal maps, specular, texture filtering, fog, light haze, bloom, film grain, vignette, colour grade and the beam pattern; Epic is the default look. Display has fullscreen, brightness with a calibration picture, vsync and a frame limit. Audio has volume, Controls has mouse sensitivity, inverted Y and hold or toggle run, and Engine switches between lit, unlit and wireframe views and shows frame time, triangles, lights, tick, state hash and adapter, on screen while playing if asked. Everything but the view is saved as `key=value` lines in `work/settings.txt`, and command line options win over the file.

| Option | Effect |
| --- | --- |
| `--skip-menu` | Start playing at once; `--seed` and `--measure` do the same |
| `--seed N` | Seed of the run |
| `--sensitivity F` | Mouse sensitivity multiplier |
| `--windowed-size WxH` | A window of this size instead of fullscreen |
| `--mute` | Start silent |

- The generator starts with 20 seconds of fuel. There are cans in the side tunnels, each worth a minute.
- While the generator runs, the monster patrols the unlit dead ends and ignores quiet noises. A loud noise still draws it into the light. In the dark it moves faster and drifts towards you.
- Lit tunnels also show you to the monster. In the dark it only sees you up close.
- The lift needs power. Its winch takes 25 seconds with you beside it, is very loud, and keeps its progress when it stops.
- The lamp runs down after 40 seconds of light. Winding it brings it back.
- Walking is quiet. Running can be heard 24 m away, through rock.
- The lift is a red cage under a pale blue light, at the far end of the mine from where you start.

Every session is saved in `work/sessions/`. `cargo run --release -p coal-mine -- --replay work/sessions/<file>.tkil` plays its inputs again with no window and checks that the game ends in the same state. `--help` lists the other options.

## Scenario files

A scenario is a JSON file with a seed, inputs at given ticks, a final tick and a list of assertions. An assertion can check the state or replay hash, the number of live entities, how many entities hold a component or a set of components, one field of one entity, a screenshot, or the audio of a tick range. `scenarios/arena.json` runs the demo arena for 600 ticks with 42 assertions: 14 screenshots and 12 audio checks.

```
cargo run -p tickora-mcp -- scenario scenarios/arena.json
```

The coal mine has its own binary with the same commands, `cargo run --release -p tickora-mine-mcp -- scenario scenarios/mine-win.json`, and it is the one `.mcp.json` registers. Add `--host mine` to the server to step, query, screenshot and listen on the mine itself. The command exits 0 when every assertion passes, 1 when one fails and 2 when a file can't be read or parsed. `--json` prints the full report. Over MCP, `tickora_run_scenario` takes a path or the scenario inline and runs it on its own simulation, so the agent's live one is left alone. A live run is turned into a scenario with `tickora_export_scenario`, and a session played in the coal-mine window is loaded with `tickora_load_session`. The format is described in `docs/scenarios.md`.

## Screenshots

The engine renders the simulation offscreen with wgpu (DX12 on Windows, Vulkan on Linux) and no window opens. Over MCP, `tickora_screenshot` returns the frame as an image the agent can look at, plus the tick, state hash and a hash of the pixels. The camera copies Unreal's viewport model: a top orthographic view with a location and an ortho width, and a camera string that brings back the same view later, as BugItGo does in Unreal.

Scenario files can check a frame against golden images, with the tolerance model of Unreal's screenshot comparer. Shapes snap to whole pixels, and an NVIDIA RTX 2050, WARP and Mesa lavapipe all render the demo arena to identical files, so the goldens match exactly. Details are in `docs/screenshots.md`.

## Hearing

An agent can't listen to a WAV, so Tickora describes the audio it renders. Over MCP, `tickora_listen` replays a range of ticks and returns which sounds started and stopped at which tick, how loud the mix is, its peaks, transients, tones and stereo width, a few lines of plain text, and a spectrogram with every sound start drawn on it. The measures and the wording come from `listen.py`, the audio description script from Corpofobia, ported to Rust. A test runs both on the same WAV and checks that the numbers and the text match.

Scenario files can check loudness, how many transients a range has and how many times a named sound started. On the CLI, `--listen` prints the text and `--sheet <path>` writes the image.

## Inspired by HPL3

Tickora takes ideas from HPL3, the Frictional Games engine behind SOMA, Amnesia: Rebirth and Amnesia: The Bunker, for example how its main loop schedules fixed steps and drives Newton physics.

`tools/decompile-all` is a batch client for a pyghidra-mcp (Ghidra) server. It saves checkpoints and resumes when rerun.

## Roadmap

Tickora is built for first-person 3D games in the style of Frictional Games. Phases 1 to 7 are done: core, MCP server, scenarios, screenshots, asset pipeline, 3D renderer and audio. Phase 8, the look of Amnesia: The Bunker, has linear HDR lighting, spot lights, shadows and specular highlights; normal maps, exposure areas and fog come next. The coal mine above is phase 9, in progress and playable. A public release follows. Live status is in [ROADMAP.md](ROADMAP.md) and every release is in [CHANGELOG.md](CHANGELOG.md).

Platforms for v1 are Windows and Linux.
