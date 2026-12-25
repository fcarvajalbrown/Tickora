# Making a game

This page takes you from a copy of the engine to a small horror game of your own. You need [Rust](https://rustup.rs) 1.96 or newer. On Windows that includes the Visual Studio C++ Build Tools. Changing the art and sound also needs Python; nothing else here does.

## 1. Create it

From the engine's folder:

```
cargo run -p tickora-new -- drowned-chapel
```

This writes a folder `drowned-chapel` beside the engine's. `--path <folder>` puts it somewhere else. The command never writes into a folder that exists.

The new game is a workspace of its own. It uses this copy of the engine by path, so a change in the engine reaches the game on its next build. To use the engine from git instead, name the repository and the commit to stay on:

```
cargo run -p tickora-new -- drowned-chapel --git <repository url> --rev <commit>
```

## 2. Run it

```
cd ../drowned-chapel
cargo run --release
```

The first build compiles the engine and takes some minutes. Later ones take seconds. The game is one cellar: a lamp that runs down, a creature that comes to noise, a door, and a hatch out. `README.md` in the new folder has the keys.

Then run its tests, which play one game that is won and one that is lost:

```
cargo test --release
```

## 3. Change the map

Open `levels/cellar.level.json` and find `rows`. Each character is a 2 m square, and `README.md` lists what they mean. Turn some `#` into `.` and run the game again. Nothing has to be compiled.

The lamps and the fog are in the same file. To begin from nothing instead, start the second level, an empty room:

```
cargo run --release -- --start empty_room
```

If the map has a mistake, the game stops and says which: a missing start, a second door, an unknown character. `cargo test --release` also checks that there is a way out, that the door is in it, and that the creature can reach the start once the door is open. The creature may start behind the door.

A new map can break the two recorded games in `scenarios/`, because they are steps through the old one. Step 5 shows how to record new ones.

## 4. Change the numbers

Open `src/tuning.rs`. Good ones to start with:

- `LAMP_SECONDS` and `LAMP_STARTS_WITH_SECONDS`: how long the light lasts
- `WALK_LOUDNESS` and `RUN_LOUDNESS`: how far your steps carry, as a share of `CREATURE_HEARS_CM`
- `hunt_cm_per_tick` in `CREATURE`: 6.5 cm a tick is slower than running and faster than walking
- `sight_lit_cm`: how far it sees you in the light

The lamp in the player's hand and the light from the hatch are at the top of `src/look.rs`. The fog and the hanging lamps are in the level.

## 5. See and hear it without playing

The game comes with a second program that runs the same rules with no window. It draws pictures from a list in `scenarios/look.json`:

```
cargo run --release --bin drowned-chapel-mcp -- scenario --record scenarios/look.json
```

The pictures are in `work/look/`. It also describes the sound of a recorded game in words:

```
cargo run --release --bin drowned-chapel-mcp -- scenario --listen scenarios/lose.json
```

A coding agent works the same way through MCP. The game's `.mcp.json` registers the server, and `AGENTS.md` explains the loop: step, look, listen, prove. Build the server once before the agent starts it:

```
cargo build --release --target-dir target/mcp --bin drowned-chapel-mcp
```

The agent can play a game, save it with `tickora_export_scenario` and add what must be true at the end. That file is then a test. The format is in [scenarios.md](scenarios.md).

## 6. Change the art and sound

The game loads what is in `assets/`. Drop in your own files and they are found: GLB or glTF models in `assets/meshes`, PNG or JPEG pictures in `assets/textures`, and WAV, OGG, MP3 or FLAC sounds in `assets/audio`. A file that cannot be used is named when the game starts, and a chequered cube, a chequered picture or silence takes its place.

The files that come with the game are generated from the lists in `art/` by the engine's Python tools. Set them up once, as [assets.md](assets.md) describes, and run these from the engine's folder. Meshes come from `art/meshes/pieces.json`:

```
python -I tools/interior_kit/build_interior.py --spec ../drowned-chapel/art/meshes --out ../drowned-chapel/assets
```

Textures and sounds are made from CC0 recordings and photographs. Download the photographs into the game's `work/` folder and bake them:

```
python -I tools/cc0_textures/fetch_polyhaven.py --normals --dest ../drowned-chapel/work/cc0 --manifest ../drowned-chapel/art/cc0_textures.json plastered_stone_wall medieval_blocks_02 monastery_stone_floor weathered_brown_planks rough_linen rusty_metal_04
python -I tools/cc0_textures/psx_bake.py --spec ../drowned-chapel/art/psx_bake.json --root ../drowned-chapel
```

For the sounds, `art/bigsoundbank.json` lists the page of each recording. Download those you use, then level them. This step needs Keel, which [assets.md](assets.md) explains:

```
python -I tools/cc0_audio/fetch_bigsoundbank.py --dest ../drowned-chapel/work/bigsoundbank --manifest ../drowned-chapel/art/bigsoundbank.json <page> <page>
python -I tools/audio_bake/bake.py --root ../drowned-chapel --spec ../drowned-chapel/art/bake.json --out ../drowned-chapel/assets/audio
```

Write the credits again after changing a source:

```
python -I tools/credits/build_credits.py --root ../drowned-chapel --spec ../drowned-chapel/art/credits.json --out ../drowned-chapel/assets/CREDITS.md
```

## 7. Give it to someone

From the engine's folder:

```
python -I tools/package/package.py ../drowned-chapel
python -I tools/package/smoke.py ../drowned-chapel/target/package/drowned-chapel-0.1.0-windows-x86_64.zip
```

The first command writes one archive for the system you are on, with the game, its tool server, `assets`, `levels`, a readme with the controls, the credits and the third-party notices. The second unpacks it elsewhere and runs it without a window. [packaging.md](packaging.md) says what else is in it and where the game keeps its files. The icon is `icon.ico`; put your own there.

## How it is put together

| Crate | What the game gets from it |
| --- | --- |
| `tickora-app` | The window, the loop, keys and mouse, text, saved sessions |
| `tickora-play` | The map, walking, the creature's senses, prompts |
| `tickora-core` | State, fixed point numbers, noise, replay |
| `tickora-render` | Drawing |
| `tickora-audio` | Sound |
| `tickora-assets` | Loading `assets/` |
| `tickora-project` | Reading `tickora.json` and the levels |
| `tickora-level` | The lights, meshes and fog of a level, ready to draw |
| `tickora-mcp` | The tool server and the scenario runner |

The rules are one type, `Cellar`, with two traits. `Sim` steps it and hashes its state. `Playable` says how to start, draw and hear it, and with that `GameHost` serves it to the tools. Its `overlay` gives the text on the screen, so an agent's screenshot shows it; the window and `overlay` both call `words` in `src/game.rs`. `Game`, in `src/game.rs`, puts it in a window.

What the template does not have: a title menu, slopes and stairs, more than one door, and moving meshes other than stiff parts.
