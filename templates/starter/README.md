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

On Linux, sound needs the ALSA headers and `--features alsa`.

A release build saves its sessions and `log.txt` in `%LOCALAPPDATA%\Tickora\starter-game` on Windows and `~/.local/share/tickora/starter-game` on Linux; `--data <folder>` changes that. To make an archive for players, run `python -I tools/package/package.py <this folder>` from the engine's folder. `icon.ico` is the icon of the Windows programs.

## Change it

Start with these two files. Neither needs you to understand the rest.

**`assets/layout.txt`** is the map, one character for each 2 m square:

| Character | Means |
| --- | --- |
| `#` | rock |
| `.` | floor |
| `S` | where the player starts, one |
| `M` | where the creature starts, one |
| `D` | the shut door, one, with rock on two opposite sides |
| `E` | the hatch out, one |
| `l` | a hanging lamp, which lets the creature see far |
| `o` | a flask of lamp oil |
| `x` | crates or barrels, which block the way but not the view |

**`src/tuning.rs`** has the numbers: walking speed, how long the lamp burns, how far each noise carries, how fast the creature is and how far it sees.

`cargo test --release` then says whether the map can still be won: the door must stand between `S` and `E`, and with it open both `E` and `M` must have a way to `S`. The creature may start behind the door. `scenarios/win.json` and `scenarios/lose.json` are two recorded games step by step, so a new map or a new speed usually needs new ones.

## Where things are

| File | Holds |
| --- | --- |
| `src/cellar.rs` | The rules: what happens in one tick |
| `src/layout.rs` | What each character of the map means |
| `src/parts.rs` | The state of the player, lamp, door and creature |
| `src/command.rs` | What the player can do |
| `src/look.rs` | Meshes, lights, fog and the creature's pose |
| `src/sounds.rs` | Which sounds there are and how far they carry |
| `src/game.rs` | Keys, text on the screen, pause |
| `src/bin/starter-game-mcp.rs` | The tool server and the scenario runner |
| `assets/` | Meshes, textures and sounds, ready to load |
| `art/` | What `assets/` is generated from |

`AGENTS.md` explains how to work on the game without opening a window. It is written for a coding agent and works for people too.

Sources of the art and sound: `assets/CREDITS.md`.
