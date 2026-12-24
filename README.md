<img src="assets/brand/tickora.svg" width="128" height="128" alt="Tickora logo: a black canary on yellow">

# Tickora

A deterministic engine in Rust for first-person 3D horror games built with coding agents, with a built-in MCP server and no editor. The agent steps the game, looks at a frame, reads what it sounds like and proves the result with a scenario test. Then a person plays it.

![Status](https://img.shields.io/badge/status-in%20development-orange)
![Language](https://img.shields.io/badge/language-Rust-blue)
![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-blue)

<img src="scenarios/goldens/mine/walk-1/windows_dx12.png" width="640" alt="First-person view of a dark mine tunnel: a hand holds up a lit oil lantern in front of a rock wall">

The coal mine demo, rendered with no window by its own scenario test.

## The agent loop

This is the coal mine played over MCP by calls to its server, with real results, shortened. The run starts with `tickora_reset` and seed 1.

1. **Step.** `tickora_step` turns the player to the right and starts running, then a second call advances to tick 120, two seconds in. `tickora_get_entity` reads the monster: `mode` is `patrol`, `sees_player` is `false`.
2. **Look.** `tickora_screenshot` returns the frame the player would see at tick 120, with the camera `perspective 450 1950 170 0 90 0 80`. Nothing moves while the agent looks.
3. **Listen.** `tickora_listen` describes the same two seconds as text: -31.9 LUFS and four transients at ticks 25, 52, 78 and 106, two of them read as "knock, step or voice-band burst".
4. **Prove.** `tickora_export_scenario` writes the run as a scenario file with its inputs and hashes, and `tickora_run_scenario` replays it on a fresh simulation: `passed: true`, with the same state, replay and audio hashes.

The same seed and inputs always give the same state, so an agent can go back to any tick of a run. A person can hand over a session too: the game saves its inputs, and `tickora_load_session` opens them at the tick where something went wrong.

### Connect an agent

Build the server first. The first build compiles the renderer and takes minutes, which is longer than an MCP client may wait for an answer.

```
cargo build --release -p tickora-mine-mcp
```

Then give the binary to your MCP client as a stdio server, started from the repository root. In a `.mcp.json` it looks like this (on Windows the file ends in `.exe`):

```json
{
  "mcpServers": {
    "tickora-mine": {
      "type": "stdio",
      "command": "target/release/tickora-mine-mcp",
      "args": ["--host", "mine"]
    }
  }
}
```

The `.mcp.json` in this repository registers it through cargo as `tickora`, with the arena as the live game instead of the mine.

## Why

I work in Unreal and Godot. When an agent works on those engines it goes through the GUI or a bridge plugin, not the engine's own data, and every round trip is slow. Tickora is built for agents from the start, so the agent reads the game state directly and decides when the simulation steps.

## What works today

- A deterministic simulation core with a fixed tick, fixed-point numbers, a seeded RNG and input-log replay. Hashes of the state show when two runs differ.
- A first-person 3D renderer: HDR lighting, point and spot lights, spot light shadows, normal maps, specular highlights, distance fog, bloom and film grain.
- An offline audio mixer with distance, panning and muffling through rock.
- Noise events that a creature can hear, after Unreal's hearing sense.
- An MCP server over stdio and a command line runner for scenario files.
- Screenshots and audio with no window and no sound device.
- Scripts that build meshes, textures and sounds from JSON specs.

A game is a Rust crate. The state of its simulation lives in an ECS, and a small binary of its own gives it the MCP server and the scenario runner ([docs/scenarios.md](docs/scenarios.md), "Hosts and binaries").

What is missing: trigger volumes, skinned meshes, and movement on anything but a flat grid. The window, loop, sound device, sessions and settings files are engine code now (`tickora-app`), and so are grid movement and the monster's senses (`tickora-play`). Tickora is not on crates.io.

## Make your own game

```
cargo run -p tickora-new -- drowned-chapel
```

This writes a small first-person horror game beside the engine: a few dark rooms, a lamp that runs down, a creature that comes to noise, a door and a way out. It has its own window, tool server, scenarios and tests. Change `assets/layout.txt` and `src/tuning.rs` first. [docs/making-a-game.md](docs/making-a-game.md) goes from there to a game you can give to someone.

## Play the coal mine

A short first-person game built on the engine: fuel the generator, ring for the cage in the shaft and get out of an abandoned coal mine. Something else is down there. It comes to noise, and it hunts what it can see in the light.

```
cargo run --release -p coal-mine
```

You need the [Rust toolchain](https://rustup.rs), 1.88 or newer. On Windows that includes the Visual Studio C++ Build Tools. On Linux the game runs without sound unless you install the ALSA headers and add `--features alsa`.

The game opens on its main menu, under the title El Chiflón del Diablo, the mine in Lota, Chile, that it is set in. Menus take the arrows or W and S, Enter and Esc, or the mouse.

| Key | Action |
| --- | --- |
| W A S D | Walk |
| Mouse | Look |
| Shift | Run, which is loud |
| F | Lamp on or off; it hisses, and it makes you easy to see |
| E | Pick up fuel, pour it into the generator, start or stop the generator, ring for the lift's cage |
| R | Held during play, winds the lamp, which is loud and stops you running |
| Esc | Pause, and resume |
| R, after an ending or while paused | Restart; while paused it asks first |
| Q | While paused, quit; it asks first |

Settings has five tabs, changed with Q, E, Tab or the mouse. Graphics has Low, Medium, High and Epic presets and a switch for shadows, shadow edges, normal maps, specular, texture filtering, fog, light haze, bloom, film grain, vignette, colour grade and the beam pattern; Epic is the default look. Display has fullscreen, brightness with a calibration picture, vsync and a frame limit. Audio has volume, Controls has mouse sensitivity, inverted Y and hold or toggle run, and Engine switches between lit, unlit and wireframe views and shows frame time, triangles, lights, tick, state hash and adapter, on screen while playing if asked. Everything but the view is saved as `key=value` lines in `settings.txt` in your data folder (below), and command line options win over the file.

| Option | Effect |
| --- | --- |
| `--skip-menu` | Start playing at once; `--seed` and `--measure` do the same |
| `--seed N` | Seed of the run |
| `--sensitivity F` | Mouse sensitivity multiplier |
| `--windowed-size WxH` | A window of this size instead of fullscreen |
| `--mute` | Start silent |
| `--data FOLDER` | Keep settings, sessions and the log in this folder |

- The generator starts with 20 seconds of fuel. There are cans in the side tunnels, each worth a minute.
- While the generator runs, the monster patrols the unlit dead ends and ignores quiet noises. A loud noise still draws it into the light. In the dark it moves faster and drifts towards you.
- Lit tunnels also show you to the monster. In the dark it only sees you up close.
- The lift needs power. Ring its bell, one stroke and then three, and the cage comes down in 12 seconds; without power it stops where it is. The monster can hear the bell. Once it has landed it needs no power: step in and you are out.
- The way in falls shut behind you. Wait too long on the surface and it falls without you, after two bells and a warning.
- Three stretches of roof are cracked. They hold a walk. Run under one and it cracks, and a second and a half later it comes down and closes the tunnel.
- The lamp runs down after 40 seconds of light. Winding it brings it back.
- Walking is quiet. Running can be heard 24 m away, through rock.
- The lift is a red cage under a pale blue light, at the far end of the mine from where you start.

Settings, sessions and `log.txt` are in `%LOCALAPPDATA%\Tickora\coal-mine` on Windows and `~/.local/share/tickora/coal-mine` on Linux; a debug build uses `work/`. `cargo run --release -p coal-mine -- --replay <file>.tkil` plays the inputs of a saved session again with no window and checks that the game ends in the same state. `--help` lists the other options.

`python -I tools/package/package.py crates/coal-mine` packs the game, its tool server, the credits and the third-party notices into one archive that needs no Rust to run ([docs/packaging.md](docs/packaging.md)).

## Scenario files

A scenario is a JSON file with a seed, inputs at given ticks, a final tick and a list of assertions. An assertion can check the state or replay hash, the number of live entities, how many entities hold a component or a set of components, one field of one entity, a screenshot, or the audio of a tick range. `scenarios/arena.json` runs the demo arena for 600 ticks with 42 assertions: 14 screenshots and 12 audio checks.

```
cargo run --release -p tickora-mcp -- scenario scenarios/arena.json
```

The coal mine has its own binary with the same commands:

```
cargo run --release -p tickora-mine-mcp -- scenario scenarios/mine-win.json
```

The command exits 0 when every assertion passes, 1 when one fails and 2 when a file can't be read or parsed. `--json` prints the full report. Over MCP, `tickora_run_scenario` takes a path or the scenario inline and runs it on its own simulation, so the agent's live one is left alone. The format is described in [docs/scenarios.md](docs/scenarios.md).

## Screenshots

The engine renders the simulation offscreen with wgpu (DX12 on Windows, Vulkan on Linux) and no window opens. Over MCP, `tickora_screenshot` returns the frame as an image the agent can look at, plus the tick, state hash and a hash of the pixels. The camera is a first-person perspective view with a location, a rotation and a field of view, in Unreal's axes and centimetres. Every frame comes with a camera string that brings back the same view later, as BugItGo does in Unreal. A flat top view exists for debugging the arena.

Scenario files can check a frame against golden images, with the tolerance model of Unreal's screenshot comparer. In the top view, an NVIDIA RTX 2050, WARP and Mesa lavapipe rendered the demo arena to identical files, so those goldens must match exactly. First-person frames differ slightly between adapters and are compared with a small tolerance. Details are in [docs/screenshots.md](docs/screenshots.md).

## Hearing

An agent can't listen to a WAV, so Tickora describes the audio it renders. Over MCP, `tickora_listen` replays a range of ticks and returns which sounds started and stopped at which tick, how loud the mix is, its peaks, transients, tones and stereo width, a few lines of plain text, and a spectrogram with every sound start drawn on it. The measures and the wording come from `listen.py`, the audio description script from Corpofobia, ported to Rust. A test runs both on the same WAV and checks that the numbers and the text match.

Scenario files can check loudness, how many transients a range has and how many times a named sound started. On the CLI, `--listen` prints the text and `--sheet <path>` writes the image.

## Assets

Meshes, textures and sounds are built by Python scripts from JSON specs, so an agent can change them without an editor. [docs/assets.md](docs/assets.md) goes from a spec to a checked GLB, a texture, a sound and the credits, with every command and its output. Setting the loudness of a sound needs a separate project, Keel; building and running the engine does not.

## Crates

| Crate | What it holds |
| --- | --- |
| [tickora-core](crates/tickora-core/README.md) | Simulation, replay, ECS, noise events. No dependencies |
| [tickora-audio](crates/tickora-audio/README.md) | Sound bank, mixer and the text description of sound |
| [tickora-render](crates/tickora-render/README.md) | 3D scenes, headless screenshots, golden comparison |
| [tickora-app](crates/tickora-app/README.md) | Window, loop, sound device, saved sessions, settings files, text and menus for any game |
| `tickora-new` | The command that writes a new game from `templates/starter` |
| [tickora-project](crates/tickora-project/README.md) | Level files and kinds of object, for the coming editor. No game reads them yet |
| [tickora-level](crates/tickora-level/README.md) | A level file as a 3D scene, and the object under a pixel, for the coming editor |
| `tickora-play` | Grid movement, a stalking monster, light and sound through walls, prompts |
| `tickora-mcp` | MCP server and scenario runner for any registered game |
| `tickora-mine`, `tickora-mine-mcp`, `coal-mine` | The demo: its rules and look, its server, its screens |

The examples in the linked READMEs are compiled as tests. `crates/tickora-app/examples/one_room` is a whole small game: `cargo run --release -p tickora-app --example one_room`. `cargo doc --no-deps --open` builds the API reference. [docs/compatibility.md](docs/compatibility.md) proposes what would stay compatible from 1.0; until then anything can change.

## Inspired by HPL3

Tickora takes ideas from HPL3, the Frictional Games engine behind SOMA, Amnesia: Rebirth and Amnesia: The Bunker, for example how its main loop schedules fixed steps.

`tools/decompile-all` is a batch client for a pyghidra-mcp (Ghidra) server. It saves checkpoints and resumes when rerun.

## Roadmap

Tickora is for first-person 3D games in the style of Frictional Games. Phases 1 to 7 are done: core, MCP server, scenarios, screenshots, asset pipeline, 3D renderer and audio. Phase 8 is the look of Amnesia: The Bunker. Its lighting, shadows, normal maps, distance fog, bloom and grain are built. Exposure areas and fog areas are in the engine but not in the mine yet, and ambient occlusion and ambient light probes are not built. Phase 9 is the coal mine above, playable and in progress. A public release follows. Live status is in [ROADMAP.md](ROADMAP.md), every release is in [CHANGELOG.md](CHANGELOG.md), and [docs/research/road-to-1.0.md](docs/research/road-to-1.0.md) lists what stands between Tickora and 1.0.

Platforms are Windows and Linux. The game is meant to run on an NVIDIA GTX 1080, and the renderer asks only for wgpu's downlevel default limits, but no GTX 1080 has been tested yet.
