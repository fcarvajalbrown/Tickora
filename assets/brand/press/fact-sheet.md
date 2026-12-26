# Tickora fact sheet

| | |
| --- | --- |
| What it is | A Rust engine for first-person horror, for people and coding agents |
| Made by | Felipe Carvajal Brown, Brøwn Marcó Studios, Santiago, Chile |
| Version | 0.7.0, in development, with a playable demo |
| Runs on | Windows (DX12) and Linux (Vulkan) |
| Demo | El Chiflón del Diablo, a short game set in the coal mine of that name in Lota, Chile |
| Source code | https://github.com/fcarvajalbrown/Tickora |

## In one sentence

Tickora is a Rust engine for first-person horror games, where a person makes and judges the game and a coding agent can play, look at, listen to and test it beside them.

## In one paragraph

A person makes the game, plays it and decides whether it works. A coding agent is a tool beside them. It talks to the engine through a built-in MCP server: it moves the game forward tick by tick, reads the state of any creature or object, asks for the frame the player would see and gets a written description of the sound. The same seed and the same inputs always give the same game, so a run can be saved as a test and repeated. Its demo, El Chiflón del Diablo, puts the player in a coal mine with a lamp that runs down, a generator short of fuel and a creature that comes to noise.

## Facts to check against

- The demo has a lamp room on the surface, a stair down, tunnels, a generator, a lift, three creatures, a dream at the end and two endings. Its menus are in English and Spanish.
- The renderer has HDR lighting, spot light shadows, normal maps, specular highlights, distance fog, bloom and film grain. The demo's settings switch most of them on and off.
- The agent gets 25 MCP tools. A game can also be made without an agent: in the editor you place rooms, a locked door and its key, lamps and a creature, and a short script says what happens.
- Coding agents help build Tickora: its code, the scripts that make its assets, and its documents. Felipe Carvajal Brown decides what gets built. No AI model runs inside the engine or the demo.
- A visual editor opens, changes and saves levels. It is in development, and the mine was not made with it.
- Tickora takes ideas from HPL3, the Frictional Games engine behind SOMA and Amnesia: The Bunker. Frictional Games has no part in it.
- It is not on crates.io or on any store, and no frame rate has been measured on the GTX 1080 it is meant to run on.

## Pictures

Every picture in `screens/` was rendered by the engine and has not been retouched.

| File | What it shows |
| --- | --- |
| `title.jpg` | The demo's main menu |
| `lamp-room.jpg` | The lamp room, where the demo starts |
| `mine-mouth.jpg` | The way into the mine |
| `gallery.jpg` | A tunnel with the generator running and the player's lamp out |
| `generator.jpg` | The player reaching for the generator |
| `creature-tunnel.jpg` | The Stooper, the creature that hunts in the mine, in the lamp's beam. Posed for the picture |
| `creature.jpg` | The Stooper closer up, with the lamp's shutter open. Posed for the picture |
| `engine-wireframe.jpg` | The demo's engine settings, with the wireframe view on |
| `starter-game.jpg` | The way out of the starter game that `tickora-new` writes |

The logos are in `logo/`, as SVG and PNG. `docs/brand/README.md` in the repository says how to use them.

## Contact

https://github.com/fcarvajalbrown/Tickora/issues
