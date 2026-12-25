# Starter Game

A first-person horror game in one dark cellar. Your lamp runs down. Something in there hears you. There is one door, and one way out behind it.

```
cargo run --release
```

| Key | Action |
| --- | --- |
| W A S D, mouse | Walk, look |
| Shift | Run, loudly |
| E | Open or shut the door, take the lamp oil, climb out |
| F | Lamp on or off |
| R | Start again |
| Esc | Pause |

There are two levels: the cellar, and an empty room to build something of your own in. Nothing hunts you there.

```
cargo run --release -- --start empty_room
```

`cargo editor` opens the game in the Tickora editor. Change the level there and press Play, or Alt+P, to walk in it at once, or Alt+Shift+P to walk in it in a window of its own; `README.md` of `crates/tickora-editor` in the engine has the keys. The first start builds the editor, which takes a while. The game itself never contains it.

On Linux, sound needs the ALSA headers and `--features alsa`.

A release build saves its sessions and `log.txt` in `%LOCALAPPDATA%\Tickora\starter-game` on Windows and `~/.local/share/tickora/starter-game` on Linux; `--data <folder>` changes that. To make an archive for players, run `python -I tools/package/package.py <this folder>` from the engine's folder. `icon.ico` is the icon of the Windows programs.

## Change it

Start with these two files. Neither needs you to understand the rest.

**`levels/cellar.level.json`** is the cellar. Its object of the kind `tiles` holds the map in `rows`, one character for each 2 m square:

| Character | Means |
| --- | --- |
| `#` | rock |
| `.` | floor |
| `S` | where the player starts, one |
| `M` | where the creature starts, one |
| `D` | the shut door, one, with rock on two opposite sides |
| `E` | the hatch out, one |
| `o` | a flask of lamp oil |
| `x` | crates or barrels, which block the way but not the view |

The lamps are the other objects, of the kind `spot_light`, and `world` holds the fog and the faint light everywhere. Places are in centimetres. The lower left corner of the map is 0, 0; the first number grows towards the top row, the second to the right. "Levels" below has the rest.

**`src/tuning.rs`** has the numbers: walking speed, how long the lamp burns, how far each noise carries, how fast the creature is and how far it sees.

`cargo test --release` then says whether the map can still be won: the door must stand between `S` and `E`, and with it open both `E` and `M` must have a way to `S`. The creature may start behind the door. `scenarios/win.json` and `scenarios/lose.json` are two recorded games step by step, so a new map or a new speed usually needs new ones.

## Levels

Every file `levels/<name>.level.json` is a level, and `--start <name>` begins there. One in a subfolder has the folder in its name: `--start deep/pit` is `levels/deep/pit.level.json`. `tickora.json` names the one the game begins with. `cargo editor` shows the rooms, the door, the oil and the creature that the `rows` of the cellar stand for, without ceilings so you can look in, and opens it without its lights because it is dark; Alt+4 shows them. That comes from `src/added.rs`. `tickora-editor` alone does not know this game and shows only the lamps.

| Object | In this game |
| --- | --- |
| `tiles` | The map in letters, one for each level. It stays at 0, 0, 0 |
| `start` | Where the player starts, in a level without letters |
| `mesh` | A model from `assets/meshes`. In a level without letters the player can walk where a `meshes/floor.glb` lies at height 0, or at most 10 cm above or below, one 2 m square for each: the square its middle is in. The editor warns about each floor that is not walked on where it is seen. No other mesh stops him yet |
| `spot_light` | A lamp. One that points straight down hangs from the ceiling with a bulb and flickers |
| `point_light` | A light with nothing to be seen around it |

The creature sees you from far when you stand near any light of the level. A creature, a door, oil and a way out come only from letters. The game draws the 12 nearest lights of each kind, two of them with shadows.

## Where things are

| File | Holds |
| --- | --- |
| `src/cellar.rs` | The rules: what happens in one tick |
| `src/level.rs` | Reads a level and says what is wrong with it |
| `src/layout.rs` | What each character of the map means |
| `src/parts.rs` | The state of the player, lamp, door and creature |
| `src/command.rs` | What the player can do |
| `src/look.rs` | Meshes, lights and the creature's pose |
| `src/sounds.rs` | Which sounds there are and how far they carry |
| `src/game.rs` | Keys, text on the screen, pause |
| `src/added.rs` | What the editor shows of a level beside its objects |
| `src/bin/starter-game-editor.rs` | The editor with this game in it |
| `src/bin/starter-game-mcp.rs` | The tool server and the scenario runner |
| `levels/`, `tickora.json` | The levels, and which one comes first |
| `assets/` | Meshes, textures and sounds, ready to load |
| `art/` | What `assets/` is generated from |

`AGENTS.md` explains how to work on the game without opening a window. It is written for a coding agent and works for people too.

Sources of the art and sound: `assets/CREDITS.md`.
