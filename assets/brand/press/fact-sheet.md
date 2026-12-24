# Tickora fact sheet

| | |
| --- | --- |
| What it is | A game engine in Rust for first-person 3D horror games, built for coding agents |
| Made by | Felipe Carvajal Brown, Brøwn Marcó Studios, Santiago, Chile |
| Version | 0.7.0, in development, with a playable demo |
| Runs on | Windows (DX12) and Linux (Vulkan) |
| Demo | El Chiflón del Diablo, a short game set in the coal mine of that name in Lota, Chile |
| Source code | https://github.com/fcarvajalbrown/Tickora |

## In one sentence

Tickora is a Rust engine for first-person horror games that lets a coding agent play, look at, listen to and test a game before a person sits down with it.

## In one paragraph

Most engines expect someone in front of an editor window. Tickora has no editor. A coding agent talks to it through a built-in MCP server: it moves the game forward tick by tick, reads the state of any creature or object, asks for the frame the player would see and gets a written description of the sound. The same seed and the same inputs always give the same game, so a run can be saved as a test and repeated. Its demo, El Chiflón del Diablo, puts the player in a coal mine with a lamp that runs down, a generator short of fuel and a creature that comes to noise.

## Facts to check against

- The demo has a lamp room on the surface, a stair down, tunnels, a generator, a lift and one creature.
- The renderer has HDR lighting, spot light shadows, normal maps, specular highlights, distance fog, bloom and film grain. The demo's settings switch most of them on and off.
- The agent gets twelve MCP tools.
- Tickora takes ideas from HPL3, the Frictional Games engine behind SOMA and Amnesia: The Bunker. Frictional Games has no part in it.
- It is not on crates.io or on any store, and no frame rate has been measured on the GTX 1080 it is meant to run on.

## Pictures

Every picture in `screens/` was rendered by the engine and has not been retouched.

| File | What it shows |
| --- | --- |
| `title.jpg` | The demo's main menu |
| `lamp-room.jpg` | The lamp room, where the demo starts |
| `mine-mouth.jpg` | The way into the mine |
| `gallery.jpg` | A tunnel with the generator running |
| `generator.jpg` | The player reaching for the generator |
| `creature-tunnel.jpg` | The creature in a tunnel, posed for the picture |
| `creature.jpg` | The moment it catches the player |
| `engine-wireframe.jpg` | The demo's engine settings, with the wireframe view on |
| `starter-game.jpg` | The way out of the starter game that `tickora-new` writes |

The logos are in `logo/`, as SVG and PNG. `docs/brand/README.md` in the repository says how to use them.

## Contact

https://github.com/fcarvajalbrown/Tickora/issues
