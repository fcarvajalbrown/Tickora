# Starter Game

A first-person horror game in one dark cellar. Your lamp runs down. Something in there hears you. There is one door, and one way out behind it.

```
cargo run --release
```

| Key | Controller | Action |
| --- | --- | --- |
| W A S D, mouse | Sticks | Walk, look. The left stick walks at any speed |
| Shift | Left stick pressed | Run, loudly. On the stick, until it is let go |
| E | A | Open or shut the door, take the lamp oil, save, climb out |
| F | X | Lamp on or off |
| Tab | View | Pack: look at what you carry, use, combine or drop it |
| J | Y | Journal: every note you found, to be read again |
| R | View, at the end | Start again |
| Esc | Menu | Pause: go on, load, settings, controls, start again, main menu, quit. Arrows and Enter, the controller, or the mouse |

A game begins at its title. Given `--start`, `--seed` or `--skip-menu`, it begins at once. Settings are kept in `settings.txt` of the folder below. `src/screens.rs` holds the colours of all screens and which settings are offered. The store room behind the small room has two things to carry.

The menu's "Controls" page changes every key and button, except Esc and the controller's Menu button, and has two ready layouts for a controller. The words on the screen name the keys or the buttons of what you touched last. Changes are kept in `controls.txt` of the folder below. To add an action, add it to `Key` in `src/game.rs`.

You save at the crates in the first room, and the game saves by itself the first time you come to the oil. Each of the two keeps its last save, in `saves/` of the folder below.

There are three levels: the cellar, an empty room to build something of your own in, where nothing hunts you, and a small room that is won with a key. Its key is still drawn as a flask, because there is no model of a key yet.

```
cargo run --release -- --start empty_room
```

`cargo editor` opens the game in the Tickora editor. Change the level there and press Play, or Alt+P, to walk in it at once, or Alt+Shift+P to walk in it in a window of its own; `README.md` of `crates/tickora-editor` in the engine has the keys. The first start builds the editor, which takes a while. The game itself never contains it.

On Linux, sound needs the ALSA headers and `--features alsa`, and controllers need the headers of `libudev` and `--features controllers`.

A release build saves its sessions and `log.txt` in `%LOCALAPPDATA%\Starter Game` on Windows and `~/.local/share/Starter Game` on Linux; `--data <folder>` changes that. The name of that folder is `FOLDER` in `src/game.rs` and `folder` in `Cargo.toml`: leave both as they are when the title changes, or players lose sight of their saves. To make an archive for players, run `python -I tools/package/package.py <this folder>` from the engine's folder. `icon.ico` is the icon of the Windows programs.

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
| `mesh` | A model from `assets/meshes`. It is solid: it stops the player and the creature with its own shape. The editor warns about a `meshes/floor.glb` that nobody can walk on because its `collision` is `none` |
| `spot_light` | A lamp. One that points straight down hangs from the ceiling with a bulb and flickers |
| `save_place` | Where the player can save with E, within 1.7 m. It shows nothing itself, so put it at something he can see |
| `checkpoint` | A box, not turned, that saves the first time the player walks in. `size` is the whole box, around its middle |
| `point_light` | A light with nothing to be seen around it. With the model `meshes/things/hanging_lamp.glb` and the glow `meshes/things/hanging_lamp_glow.glb` it is a lamp on its wire, which shines down from under its shade and casts shadows |

You walk round what you place, slide along it, step onto things up to 30 cm high and stand on them. The creature goes round it too, cannot see you through it and is harder to hear behind it. Three settings of each `mesh` change that:

| Setting | Values |
| --- | --- |
| `collision` | `auto`, `triangles`, `convex`, `box`, or `none` to walk through it. A flat or open model stops you from both sides; a closed one from outside only, unless its material is double sided. For a model of many thousand triangles take `box` or `convex` |
| `collision_profile` | `block_all`, or `see_through` for a fence or a window: it stops bodies and not sight or sound |
| `physical_material` | What it is made of. Nothing in this game uses it yet |

`"saving"` in `tickora.json` chooses how the game is saved:

| Value | The player saves |
| --- | --- |
| `"places"`, or nothing | at a `save_place` |
| `"menu"` | from the menu, at any time while he lives |
| `"automatic"` | never himself |

Checkpoints save in all three, and one reached while a creature hunts you saves once the hunt is over. A saved game fits only the level and the game it was made with. It does not load after you changed the map or a solid thing, or added or took away a door, a key, a light or any other object that acts, and neither does one made before the game itself began to keep something new, as it did when levels without letters got doors, keys and functions. The menu says that the save is from before a change, and `log.txt` in the folder below names the part that no longer fits. If you add a value to a component, give it `#[serde(default)]` and older saves still load.

The game keeps the solid shapes in `levels/<name>.tkc` and makes that file again when the level or a model changed. Keep it with the level: start the game once in a level you changed before you share it. The crates, barrels and walls that come from letters stop you by whole squares, as before. A level with letters and no solid `mesh` uses only those squares.

In a level without letters you fall where there is no floor, and after a long fall you are back at the start.

The creature sees you from far when you stand near any light of the level. In a level drawn with letters, a creature, a door, oil and a way out come only from the letters, and no function runs. A save place there works without its `times`, `sound` and `enabled`, a checkpoint saves once whatever `once` says, and a light is always lit. The game names every thing and every setting that does nothing there.

A level without letters plays all of these, and its functions too. The *Add* menu of the editor lists them all; for a door, a key, a note, oil or a sound it asks for the model or the sound first. A door copied together with its key opens with the new key.

| Object | In this game |
| --- | --- |
| `door`, `key` | Opened, shut and unlocked with E. A door swings away from its front, where its arrow points |
| `exit` | Wins the game, or leads to the `arrival` of another level when `leads_to` names one. `levels/small_room.level.json` and `store_room.level.json` are joined like this |
| `item` | Goes into the pack, which comes along into every level. A door with `opens_with` finds it there. There is no picture of the pack yet |
| `animated_mesh` | A model that moves with the animations in its file. You walk through it. `levels/hanging_room.level.json` has two: `--start hanging_room`, and walk under the nearer one. Its model is the far mesh of the bat of the engine's mine, made with `tools/creatures` there |
| `creature` | Hunts, and reaches over a low locked door. Caught is lost. Up to 8. Two with the same `comes_along` in two levels are one, which follows you through the door |
| `loose_thing` | Hold E or the left button to take hold of it, let go to drop it. The right button throws, the wheel moves it nearer or farther, Q with the mouse turns it. A heavy one is dragged. `levels/workshop.level.json` has crates and stones |
| `drawer`, `lid`, a `door` with `opens_by` `drag` | Held in the same way; the mouse and your steps move them |
| `note` | E reads it and closes it, the wheel or the arrow keys scroll it. `reading` in `tickora.json` says whether the world stops meanwhile. Its `voice` is not heard yet |
| `lamp_oil` | Fills the lamp |
| `trigger`, `sound` | Run the functions named under `on`. A sound is heard, and calls the creature. Its `reach` is rounded up to 6, 12, 24 or 48 m, and 0 is heard everywhere |
| `echo_zone` | A box in which your steps and every sound with a place echo while you are in it. `ring` is how many seconds a clap takes to fade: 0.4 for a small room, 1.8 for a hall, 4.5 for a cave |
| `save_place`, `checkpoint` | As above, but a save place is reached from 1.3 m, and a checkpoint may be turned |

Music that follows the creatures is a text file in `assets/music`, named by the `music` of the level's world. `docs/design/echo-music.md` of the engine shows one.

The functions are in a file beside the level with the same name, such as `levels/small_room.rhai`, and those for every level in `scripts/`. A function that fails while you play is named in the terminal and in `log.txt`, once for each mistake, and the game goes on. The game draws the 12 nearest lights of each kind, two of them with shadows.

## How it looks

The game is drawn with the light of the engine's coal mine: mostly dark, and what is lit is worth looking at. A new level starts without it. Copy the `world` of `levels/cellar.level.json` into it: exposure, fog, bloom, grain, darker corners and weaker colours.

What is the same in every level is in `src/look.rs`: smooth pictures, contact shadows, smooth edges, the beam of the lamp and the faint light at the eye. The pattern of the beam is `assets/gobos/lamp.png`; without that file the beam is plain. How metallic, rough and shiny a surface is stands in `assets/materials/`, one file each.

## Small things to place

| File in `assets/` | How to place it |
| --- | --- |
| `meshes/things/key.glb` | Model of a `key`. It lies flat, its origin on what it lies on |
| `meshes/things/note.glb` | Model of a `note`. It hangs upright, its origin in the middle of the sheet and at its back, and faces where the arrow points. Turn it by 90 degrees to lay it on a table |
| `meshes/things/save_lantern.glb` | Model of a `save_place`, or a `mesh` beside one in a level with letters. It glows but lights nothing, so the creature does not see you by it |
| `meshes/things/hanging_lamp.glb` and `hanging_lamp_glow.glb` | `model` and `glow` of a lamp 170 cm or higher under a ceiling of 250 cm. The bulb is where the light is |
| `meshes/things/enamel_plate.glb` | A `mesh` for a small dark thing to lie on, 0.6 cm above its origin, so that it is seen from across a room |
| `audio/door_locked.wav`, `lock_turn.wav` | `locked_sound` and `unlock_sound` of a `door` |
| `audio/key.wav`, `paper.wav`, `save.wav` | `sound` of a `key`, a `note` and a `save_place` |

No level plays these five sounds yet. A sound that plays is part of the state, so naming one in a level changes the hashes of recordings made there.

## Where things are

| File | Holds |
| --- | --- |
| `src/cellar.rs` | The rules: what happens in one tick |
| `src/level.rs` | Reads a level and says what is wrong with it |
| `src/things.rs` | Doors, keys, creatures and other placed objects, played by `tickora-objects` |
| `src/solid.rs` | What placed things do to steps, sight and sound |
| `src/layout.rs` | What each character of the map means |
| `src/parts.rs` | The state of the player, lamp, door and creature |
| `src/command.rs` | What the player can do |
| `src/look.rs` | Meshes, lights and the creature's pose |
| `src/screens.rs` | Colours and settings of the title, pause, pack and journal, which `tickora-app` draws |
| `items/` | What can be carried, one file each |
| `languages/` | The words of every other language, one file each. What is missing is printed when the game starts |
| `src/sounds.rs` | Which sounds there are and how far they carry |
| `src/game.rs` | Keys, text on the screen, and which screen is open |
| `src/added.rs` | What the editor shows of a level beside its objects |
| `src/bin/starter-game-editor.rs` | The editor with this game in it |
| `src/bin/starter-game-mcp.rs` | The tool server and the scenario runner |
| `levels/`, `tickora.json` | The levels, and which one comes first |
| `assets/` | Meshes, textures and sounds, ready to load |
| `art/` | What `assets/` is generated from |

`AGENTS.md` explains how to work on the game without opening a window. It is written for a coding agent and works for people too.

Sources of the art and sound: `assets/CREDITS.md`.
