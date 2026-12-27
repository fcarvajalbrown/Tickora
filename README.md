<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/promo/readme-header-dark.svg">
    <img src="assets/brand/promo/readme-header-light.svg" width="640" alt="Tickora. A Rust engine for first-person horror, for people and coding agents">
  </picture>
</p>

<p align="center">
  <img src="https://github.com/fcarvajalbrown/Tickora/actions/workflows/ci.yml/badge.svg?branch=main" alt="Build status of the main branch">
  <img src="https://img.shields.io/badge/status-in%20development-C98500" alt="Status: in development">
  <img src="https://img.shields.io/badge/rust-1.96%2B-1C1B1A" alt="Rust 1.96 or newer">
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20Linux-1C1B1A" alt="Platforms: Windows and Linux">
</p>

Tickora is a game engine in Rust for first-person 3D horror, in the style of Amnesia and SOMA. You make the game, play it and judge whether it is any good. A coding agent can work beside you: it plays through a built-in MCP server, looks at a frame, reads a description of the sound and saves the run as a test. You can also use Tickora without one.

A visual editor comes with it. Open a project, place objects in the 3D view and change their settings. `cargo run --release -p tickora-editor -- FOLDER` starts it. A game you make with Tickora has an editor of its own that also plays it: run `cargo editor` in the game's folder and press Play.

![A timbered mine tunnel with rails, a lit bulb at the far end and a hand holding an unlit lantern](assets/brand/press/screens/gallery.jpg)

| | |
| --- | --- |
| ![The mouth of the mine, with a painted sign of two miners pushing coal carts](assets/brand/press/screens/mine-mouth.jpg) | ![A tall, thin creature under a lit bulb in the mine, and the player's hands with a lantern and a fuel can](scenarios/goldens/mine/monster/windows_dx12.png) |
| ![The lamp room, a timber cabin with a lit stove](assets/brand/press/screens/lamp-room.jpg) | ![The game's engine settings over a wireframe view of the tunnel](assets/brand/press/screens/engine-wireframe.jpg) |

These are frames from the coal mine demo, rendered by the engine without opening a window.

## Quick start

You need [Rust](https://rustup.rs) 1.96 or newer. On Windows that includes the Visual Studio C++ Build Tools. The first build compiles the renderer and takes some minutes.

```
git clone https://github.com/fcarvajalbrown/Tickora
cd Tickora
```

Play the coal mine:

```
cargo run --release -p coal-mine
```

Make a game of your own, in a new folder beside the engine:

```
cargo run -p tickora-new -- drowned-chapel
```

If you work with an agent, build the tool server and check that it works on your machine:

```
cargo build --release -p tickora-mine-mcp
target/release/tickora-mine-mcp doctor
```

On Linux, games are silent unless you install the ALSA headers and add `--features alsa`, and hear no controller unless you install the headers of `libudev` and add `--features controllers`.

## People and agents

You can make a game without an agent. `tickora-new` gives you a small one that runs. In its editor you place rooms, a locked door and its key, lamps and a creature, and say with clicks what happens. A short script can say more. [docs/making-a-game.md](docs/making-a-game.md) goes from nothing to a small room you can win or lose, step by step.

An agent works on that same game through the tool server. It can play the same twenty seconds again after every change and check that nothing else moved. It cannot tell you whether the game is frightening. For that, someone has to play it.

Coding agents also help build Tickora: its code, the scripts that make its assets, and its documents, this one included. I decide what gets built. No AI model runs inside the engine or the demo, and the creature in the mine follows fixed rules.

## How an agent uses it

The steps below play the inputs of [scenarios/mine-lose.json](scenarios/mine-lose.json) over MCP. They start with `tickora_reset`, seed 0, underground. The tests play that file too, and check the mode and the sound named here.

1. The agent steps. `tickora_step` sends the player running through the tunnels with the lamp lit, up to tick 1141, about 19 seconds in. `tickora_get_entity` reads the monster: `mode` is `hunt`. The same answer says whether it sees the player, and where and when it last heard a noise.
2. It looks. `tickora_screenshot` returns the picture at that tick, with the game's prompts, hints and endings over it. The pause menu belongs to the window and is not in it. The game does not move while the agent looks.
3. It listens. `tickora_listen` describes the last second as text: how loud it is in LUFS, its transients, and what it sounds like in plain words. It also lists every sound that starts, here `monster_alert`, the creature's cry when it begins to hunt.
4. It proves. `tickora_export_scenario` writes the run to a file with its inputs and hashes, and `tickora_run_scenario` plays that file on a fresh simulation: `passed: true`, with the same state, replay and audio hashes.

The same seed and inputs always give the same state, so an agent can go back to any tick. People can hand over a session too. The game saves its inputs, and `tickora_load_session` opens them at the tick where something went wrong.

To connect a client, register the built server. On Windows the file ends in `.exe`:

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

[docs/mcp.md](docs/mcp.md) covers updating a running server, `doctor`, and which files the tools may touch.

## What works today

| What | Where to check it |
| --- | --- |
| Simulation with a fixed tick, fixed-point numbers, a seeded generator and input replay, checked with hashes | [tickora-core](crates/tickora-core/README.md) |
| Renderer with HDR lighting, point and spot lights, spot light shadows, normal maps, surfaces of metal and roughness that can glow or have holes, stains on walls, contact shadows, distance fog, bloom and film grain | [tickora-render](crates/tickora-render/README.md), [golden frames](scenarios/goldens) |
| Fog areas, exposure areas and baked light with bounces. The coal mine reads its baked light from a file and uses fog areas, for example for the dust of a falling roof. It has no exposure areas | [fog and exposure](docs/design/phase-8-exposure-fog-volumes.md), [probes](docs/design/phase-8-ambient-probes.md) |
| Audio mixer with distance, panning and rock that muffles, and a text description of any stretch of sound | [tickora-audio](crates/tickora-audio/README.md) |
| The editor: a 3D view that moves as in Unreal or Blender, undo, a browser for your files, Play inside the view and a terminal | [tickora-editor](crates/tickora-editor/README.md) |
| Your own models, pictures and sounds: GLB, glTF, PNG, JPEG, WAV, OGG, MP3 and FLAC. A model with a skeleton loads standing still; moving it takes Rust code, as the mine's creatures do | [own files](docs/design/own-files.md) |
| Physics with fixed-point numbers, and a player who takes stairs and slopes, jumps, crouches and falls. The small game `rooms` uses it | [physics](docs/design/physics.md) |
| Things to pick up, turn, throw or drag, and drawers, lids and doors that follow the mouse, in the starter's workshop. The creature hears a thrown stone and comes to look | [the hand](docs/design/physics.md#as-built-the-hand) |
| What happens in a level, set with clicks in the editor or written as a script: a trigger shuts a door, puts out a lamp and plays a sound. Steps changed during Play in the 3D view act at once | [events in the editor](docs/design/editor-events.md) |
| Several levels in one game. The one you leave stands still and is as you left it when you come back. A creature that hunts you can follow you through the door | [levels that remember](docs/design/remembering.md) |
| A title, a pause, settings, a pack where things are used and combined, and a journal of the notes you have read, in every new game | [the guide](docs/making-a-game.md#the-pack-the-journal-and-the-title) |
| Saving at any tick and loading again. In the starter you save at a place in the level, a checkpoint saves by itself, and the menu loads | [tickora-core](crates/tickora-core/README.md) |
| Controllers, and a page where the player changes every key and button | [tickora-app](crates/tickora-app/README.md) |
| Creatures that hear noise and see better in the light, drawn with a skeleton and animations | [tickora-play](crates/tickora-play/src/stalker.rs), [scenarios/mine-noise.json](scenarios/mine-noise.json), [the mine's three](docs/design/creatures.md) |
| MCP server with thirty-one tools, seventeen of them for the levels, scripts and materials of a project, and a command line runner for scenario files. While the editor has the project open, what the agent places shows there at once, and you can undo it | [docs/mcp.md](docs/mcp.md), [docs/scenarios.md](docs/scenarios.md) |
| Window, menus, settings files, saved sessions and their replay | [tickora-app](crates/tickora-app/README.md) |
| A command that writes a new game, with its own server and tests | [docs/making-a-game.md](docs/making-a-game.md) |
| Scripts that build meshes, textures and sounds from JSON files | [docs/assets.md](docs/assets.md) |
| A command that packs a game into one archive that runs without Rust | [docs/packaging.md](docs/packaging.md) |

A scenario file has a seed, inputs at given ticks and a list of things that must be true: a field of an entity, a hash, a picture, or how loud a second of sound is. This one plays the coal mine from the lamp room to the lift and checks 14 of them:

```
target/release/tickora-mine-mcp scenario scenarios/mine-surface-win.json
```

It exits 0 when everything passes, so CI can run it. Picture checks compare a frame with a stored one, with the tolerance rules of Unreal's screenshot tests ([docs/screenshots.md](docs/screenshots.md)). Each check with a tolerance compares a second time with the dark raised, so a fault in the black is seen too.

## The coal mine

El Chiflón del Diablo is a short game set in the mine of that name in Lota, Chile. You take a lamp, go down, find fuel for the generator and ring for the lift out. Something is down there with you. It comes to noise, and it hunts what it can see.

- The lift needs power. Ring its bell and the cage comes down in 12 seconds, but the creature can hear the bell.
- The generator starts with 20 seconds of fuel. Each can you find adds a minute.
- While the generator runs, the creature keeps to the dark dead ends unless a loud noise draws it out. Lit tunnels also show you to it.
- Three stretches of roof are cracked. They hold a walk, and come down on whoever runs under them.
- The way in falls shut behind you.
- The lamp has a shutter. Closed, it throws a narrow beam ahead, and that is how it starts. Open, it glows all round, and gives you away from any side.
- The lamp runs down after 40 seconds. Winding it brings it back, and makes noise.
- A smaller creature hangs from the roof. It cannot kill you. It startles you, puts your lamp out and calls the one that can.
- The lift is not the end. After it comes a dream, drawn anew for each seed, with a blind creature that hunts by ear.

| Key | Action |
| --- | --- |
| W A S D, mouse | Walk, look |
| Shift | Run, which is loud |
| E | Take, pour, start, stop, ring, set a prop or knock it out |
| Hold E | Crank the lift when there is no power |
| F | Lamp on or off |
| Q or right mouse button | Lamp shutter: narrow beam or round glow |
| R, held | Wind the lamp |
| Esc | Pause |

A controller works too, and `--help` lists its buttons. Nobody has tried a real one yet.

The demo is there to show the engine, so its settings let you switch shadows, contact shadows, normal maps, specular, fog, bloom and the other effects one by one. An Engine tab changes between lit, unlit and wireframe views and shows frame time, triangles, lights and the state hash while you play.

Settings and sessions are saved in `%LOCALAPPDATA%\Tickora\coal-mine` on Windows and `~/.local/share/tickora/coal-mine` on Linux. `--replay` plays one again without a window and checks that it ends in the same state, and `--help` lists the other options.

## The starter game

![A stone cellar with a ladder in a shaft of pale light from a hatch](assets/brand/press/screens/starter-game.jpg)

`tickora-new` writes a small horror game: a dark cellar, a lamp that runs down, a creature that comes to noise, a door and a way out. The map is in a level file, `levels/cellar.level.json`, where each character is a 2 m square, and the speeds and distances are in one file, `src/tuning.rs`. Four more levels are made of placed objects: an empty room to build in, a small room you win with a key, the store room next to it, and a workshop with things to pick up, drag and throw. The game comes with its own window, tool server, scenarios and tests. [docs/making-a-game.md](docs/making-a-game.md) goes from there to a game you can give to someone.

## Limits

- The player of the coal mine still walks on a flat grid. In the starter's levels without letters he walks with physics and takes steps up to 30 cm, but he cannot jump or crouch; that is only in `rooms`. Walking into a loose thing does not push it.
- Only the coal mine has baked light. No command bakes a level made in the editor yet.
- The only anti-aliasing is a last pass that smooths edges in the finished picture. It does nothing for a wire thinner than a pixel.
- Game rules are written in Rust. Scripts of a level run in the starter, in its levels without letters; the coal mine has none.
- The coal mine has no saved games. It is a short demo.
- The engine is meant to run on an NVIDIA GTX 1080, and asks the graphics card only for wgpu's downlevel default limits and the texture size it already supports. Nobody has tested it on that card yet.
- It is not on crates.io, and until 1.0 anything can change in any release. [docs/compatibility.md](docs/compatibility.md) has a proposal for what would stay stable after that.

## Project layout

| Folder | What it holds |
| --- | --- |
| `crates/tickora-core`, `-audio`, `-render`, `-assets` | Simulation, sound, drawing, and loading a game's files |
| `crates/tickora-app`, `-play` | Window and menus; grid movement, creature senses, doors and prompts |
| `crates/tickora-project`, `-level` | Level files with undo, and a level as a 3D scene |
| `crates/tickora-link` | The local link that lets an agent's tools work inside an open editor |
| `crates/tickora-solver`, `-physics`, `-collision` | The physics solver, bodies, the walking player and what his hand holds, and solid shapes from a level's models |
| `crates/tickora-shapes` | Boxes, wedges, stairs and cylinders for building rooms, and the holes cut in them |
| `crates/rooms` | A small game on physics |
| `crates/tickora-playtest` | Bots that play a game many times and report how it went |
| `crates/tickora-script` | The script language for objects, its words, and the check of a level's scripts; the starter runs them |
| `crates/tickora-objects` | State, events and functions of placed objects: doors, keys, notes, creatures, lamps, triggers, exits, sounds, oil, save places, checkpoints, items, loose things, drawers and lids. Also the pack, the journal, meters and levels that remember; the starter plays them in levels without letters |
| `crates/tickora-editor` | The visual editor |
| `crates/tickora-mcp`, `-new` | Tool server and scenario runner; the new-game command |
| `crates/tickora-mine`, `tickora-mine-mcp`, `coal-mine` | The demo: rules and look, tool server, screens |
| `templates/starter` | The game that `tickora-new` copies |
| `scenarios` | Scenario files and their golden pictures |
| `tools`, `specs` | Asset scripts and the JSON files they read |
| `docs` | Guides, designs, decisions and research |
| `assets/brand` | Logo, promotional images and press kit; [docs/brand](docs/brand/README.md) says how to use them |

`cargo run --release -p tickora-app --example one_room` runs a whole small game in one example, and `cargo doc --no-deps --open` builds the API reference. [ROADMAP.md](ROADMAP.md) says what is being built and [CHANGELOG.md](CHANGELOG.md) what changed.

## Why

I work in Unreal and Godot. When an agent works on those engines it goes through the GUI or a bridge plugin instead of the engine's own data, and every round trip is slow. In Tickora the agent reads the game's state directly and decides when time moves.

Many of its ideas come from HPL3, the Frictional Games engine behind SOMA and Amnesia: The Bunker, for example how its main loop schedules fixed steps. The camera, the screenshot tests and the hearing model follow Unreal.

## Credits

Made by Felipe Carvajal Brown, Brøwn Marcó Studios.

The demo's sounds and textures are made from CC0 recordings and photographs or generated by the scripts in `tools`, which agents help write. The sources are listed with their authors in [assets/gen/mine/CREDITS.md](assets/gen/mine/CREDITS.md). Text in the games is set in Special Elite by Astigmatic, and the logo's lettering is Barlow Condensed by The Barlow Project Authors. [docs/licences](docs/licences/README.md) records both.

## Licence

The engine is open source under the [GNU General Public License 3.0](LICENSE). To keep the code of your game closed, people and studios with an income under 200,000 US dollars a year can use the [Small Studio Licence](LICENSE-SMALL-STUDIO.md) for free. Larger companies need a paid licence for a closed game: open an issue to ask. The coal mine demo, the name and the logo are not open source. [LICENSING.md](LICENSING.md) says what covers each folder.
