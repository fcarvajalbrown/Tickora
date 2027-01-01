# Starter Game

A first-person horror game in one dark cellar. Your lamp runs down. Something in there hears you. There is one way out, behind a locked door, and its key lies under a lamp in the farthest room.

```
cargo run --release
```

| Key | Controller | Action |
| --- | --- | --- |
| W A S D, mouse | Sticks | Walk, look. The left stick walks at any speed |
| Shift | Left stick pressed | Run, loudly. On the stick, until it is let go |
| Space | Right shoulder | Jump. The landing is heard, farther the deeper the fall |
| Left control | B | Crouch: lower, slower and quieter. Press again to stand up, or run, or jump. *Hold to crouch* in the settings keeps him down only while the key is held |
| Key left of 1 | none | The developer console, while you make the game. `help` in it lists what it can do |
| E | A | Read the note, save, take the key and the lamp oil, open or shut the door, climb out |
| F | X | Lamp on or off |
| Tab | View | Pack: look at what you carry, use, combine or drop it |
| J | Y | Journal: every note you found, to be read again |
| R | View, at the end | Start again |
| Esc | Menu | Pause: go on, load, settings, controls, start again, main menu, quit. Arrows and Enter, the controller, or the mouse |

A game begins at its title. Given `--start`, `--seed` or `--skip-menu`, it begins at once. Settings are kept in `settings.txt` of the folder below. `src/screens.rs` holds the colours of all screens and which settings are offered. The store room behind the small room has two things to carry.

The menu's "Controls" page changes every key and button, except Esc and the controller's Menu button, and has two ready layouts for a controller. The words on the screen name the keys or the buttons of what you touched last. Changes are kept in `controls.txt` of the folder below. To add an action, add it to `Key` in `src/game.rs`.

You save at the lantern on the barrels of the first room, and the game saves by itself the first time you come to the key and the oil. Each of the two keeps its last save, in `saves/` of the folder below.

Twenty levels come with it. `cellar` is the game. `empty_room` is for building something of your own, and nothing hunts you there. The other eighteen are small examples: `small_room`, won with a key, and `store_room` behind it, `two_floors`, where a creature hunts up and down a stair, `workshop` with things to grab and throw, `hanging_room` with a model that moves, `machine_room` with a ladder, a lift, a lever and a wheel, `graph_room`, whose trigger runs a graph, `hiding_room`, where a creature walks its round and you hide with E, or slip into a passage it never enters, `drop_room` with a gap to jump over, a drop and a low passage, `breaking_room` with bottles, crates and boards that break, `dust_room` with dust under a lamp, smoke, steam, sparks, drips and embers, `glass_room` with a wall of glass, bottles and a dirty pane, `mirror_room` with an old mirror, a clean one and a lamp opposite, `stone_hall`, whose walls are lit by baked light, with stains and an echo, `hunting_room`, where a hunter walks its round and the music follows what it does, `flooded_room`, where you wade, swim and dive, `rail_room` with ropes, a chain, a winch, carts on rails and a trolley, and `socket_room`, where a crate snaps into its place and a switchboard is used from near. `--start` opens one of them:

```
cargo run --release -- --start empty_room
```

`--project samples/fear` plays a dark room with a meter: put the lamp out with F and fear changes the picture and is heard. `samples/fear/meters/fear.meter.json` says how.

`cargo editor` opens the game in the Tickora editor. Change the level there and press Play, or Alt+P, to walk in it at once, or Alt+Shift+P to walk in it in a window of its own; `README.md` of `crates/tickora-editor` in the engine has the keys. The first start builds the editor, which takes a while. The game itself never contains it.

On Linux, sound needs the ALSA headers and `--features alsa`, and controllers need the headers of `libudev` and `--features controllers`.

A release build saves its sessions and `log.txt` in `%LOCALAPPDATA%\Starter Game` on Windows and `~/.local/share/Starter Game` on Linux; `--data <folder>` changes that. The name of that folder is `FOLDER` in `src/game.rs` and `folder` in `Cargo.toml`: leave both as they are when the title changes, or players lose sight of their saves. A fault leaves a folder in `crashes/` there. To make an archive for players, run `python -I tools/package/package.py <this folder>` from the engine's folder. `icon.ico` is the icon of the Windows programs.

## Change it

Start with these two files. Neither needs you to understand the rest.

**`levels/cellar.level.json`** is the cellar: 356 objects, each with a name, in one folder for each room, the ceilings apart. `cargo editor` opens it. The walls, floors and ceilings are few models used many times:

| Model in `assets/meshes` | What it is |
| --- | --- |
| `floor.glb`, `ceiling.glb` | 2 m by 2 m. Their place is the middle |
| `wall.glb`, `wall_pipe.glb`, `wall_buttress.glb` | 2 m of wall, 2.5 m high. The place is the middle of its foot, and the arrow points into the room |
| `doorway.glb` | The frame of a door, across a passage 2 m wide. The door itself is an object of its own, at the same place |
| `hatch.glb`, `ladder.glb` | The way out, in place of a ceiling |

Places are in centimetres, and everything lies on a grid of 2 m: set the step for moving to 200 at the top of the 3D view. To see into the rooms from above, close the eye beside the folder `Ceilings` in the Outliner.

To make the oil room 2 m wider, select its four walls farthest from the start and move them by 200. Then copy (Ctrl+D) the row of floors, ceilings and end walls beside the gap and move the copies by 200 too. The same works for every room, but a wider first room gives the creature another way, and the recorded win then needs another `seed`, see below. To put a door in a passage, copy `Door frame` and `Door to the way out` from the folder `Doorway` together; `creature` of the door says whether it stops the creature. The copy is locked and opens with the same key. Take away its tick at *Locked*, above all on the way to the oil room, or the key lies behind the door it opens.

`levels/cellar.rhai` has the two sentences at the beginning, and puts out the lamp by the oil a moment after the key is taken: the key runs `the_lamp_fails` when it is *taken*. The words of the note are the setting `text` of `Note` in the folder `Start room`.

**`src/tuning.rs`** has the numbers: walking speed, how long the lamp burns and how far each noise carries. `MAY_JUMP` and `MAY_CROUCH` say whether the player can do either. Beside them are how fast he leaves the ground, his height standing and crouched, and his speed and steps while crouched. A passage has to be higher than `CROUCHED_CM`, and lower than `STANDING_CM` if he is to crouch in it. How fast the creature is and how far it sees are settings of the creature in the level.

`cargo test --release` then says whether the cellar can still be won: the door must stand between the start and the exit, the key must lie on the near side of it, and with the door open both the exit and the creature must have a way to the start. The creature may start behind the door. It also looks for gaps between the pieces. `scenarios/win.json` and `scenarios/lose.json` are two recorded games step by step, and `look.json` is the walk that takes the pictures. A changed room or a new speed makes them end in other hashes, and the tests fail until the new ones are written:

```
cargo run --release --bin starter-game-mcp -- scenario --record --new-hashes scenarios/win.json scenarios/lose.json scenarios/look.json
```

It writes nothing for a game that now goes another way, and says `FAIL`: a wall in the way, or a creature that hears him earlier. That one needs another `seed` or other inputs. This tries the seeds 1 to 40 and says which still win, without changing the file:

```
cargo run --release --bin starter-game-mcp -- scenario --seeds 40 scenarios/win.json
```

With `--new-hashes` it also writes the first of them into the file. When no seed wins, play it with the tools of `AGENTS.md`, or change the inputs by hand, and give the first command again.

## Levels

Every file `levels/<name>.level.json` is a level, and `--start <name>` begins there. One in a subfolder has the folder in its name: `--start deep/pit` is `levels/deep/pit.level.json`. `tickora.json` names the one the game begins with. The cellar is dark: Alt+3 in the editor shows a level without its lights, Alt+4 with them.

| Object | In this game |
| --- | --- |
| `start` | Where the player starts |
| `mesh` | A model from `assets/meshes`. It is solid: it stops the player and the creature with its own shape. The editor warns about a `meshes/floor.glb` that nobody can walk on because its `collision` is `none` |
| `box_shape`, `wedge_shape`, `stair_shape`, `cylinder_shape` | Simple shapes for a first rough version of a room, solid as they are seen. One with `hole` ticked is cut out of every other shape it reaches into |
| `spot_light` | A light that shines in a cone. Tick *Hangs* and the bulb of the starter hangs there on a wire, whichever way the light points; *Wire Length* says how far the wire goes up, and *Flicker* how much it wavers. The two lamps of the cellar are made so |
| `save_place` | Where the player can save with E, within 1.3 m and while he looks at it. It shows nothing itself, so put it at something he can see |
| `checkpoint` | A box that saves the first time the player walks in. `size` is the whole box, around its middle |
| `point_light` | A light with nothing to be seen around it. *Hangs* does the same as on a `spot_light`. With the model `meshes/things/hanging_lamp.glb` and the glow `meshes/things/hanging_lamp_glow.glb` it is a lamp on its wire, which shines down from under its shade and casts shadows |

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

Checkpoints save in all three, and one reached while a creature hunts you saves once the hunt is over. Whoever dies twice within ten seconds of loading the same checkpoint finds *Go back further* first in the menu: it loads the checkpoint before that one. A saved game fits only the level and the game it was made with. It does not load after you changed a solid thing, or added or took away a door, a key, a light or any other object that acts, and neither does one made before the game itself began to keep something new. The menu says that the save is from before a change, and `log.txt` in the folder below names the part that no longer fits. If you add a value to a component, give it `#[serde(default)]` and older saves still load.

The game keeps the solid shapes in `levels/<name>.tkc` and makes that file again when the level or a model changed. Keep it with the level: start the game once in a level you changed before you share it.

You fall where there is no floor, and after a long fall you are back at the start.

The creature sees you from far when a burning light of the level shines on you with nothing in between.

A level plays all of these, and its functions too. The *Add* menu of the editor lists them; for a door, a key, a note, oil or a sound it asks for the model or the sound first. A door copied together with its key opens with the new key.

| Object | In this game |
| --- | --- |
| `door`, `key` | Opened, shut and unlocked with E. A door swings away from its front, where its arrow points |
| `exit` | Wins the game, or leads to the `arrival` of another level when `leads_to` names one. `levels/small_room.level.json` and `store_room.level.json` are joined like this |
| `item` | Goes into the pack, which comes along into every level. A door with `opens_with` finds it there. Tab shows what is in it |
| `animated_mesh` | A model that moves with the animations in its file. You walk through it. `levels/hanging_room.level.json` has two: `--start hanging_room`, and walk under the nearer one. Its model is the far mesh of the bat of the engine's mine, made with `tools/creatures` there |
| `creature` | Hunts, and reaches over a low locked door. Caught is lost. Up to 8. Two with the same `comes_along` in two levels are one, which follows you through the door. With `mind` set to `hunter` it searches the places where it lost you; `assets/trees/hunter.tree` is its tree |
| `loose_thing` | Hold E or the left button to take hold of it, let go to drop it. The right button throws, the wheel moves it nearer or farther, Q with the mouse turns it. A heavy one is dragged. `levels/workshop.level.json` has crates and stones. With `breaks` it breaks by a hard blow, by a creature or by the action `smash`, and leaves pieces nobody trips over; with `fixed` it is a board across a doorway. `levels/breaking_room.level.json` has both: `--start breaking_room` |
| `drawer`, `lid`, a `door` with `opens_by` `drag` | Held in the same way; the mouse and your steps move them |
| `ladder`, `ledge` | Stand at the foot of a wall, their arrow towards it. E takes hold, the keys of walking climb, E lets go. `levels/machine_room.level.json` has all of these: `--start machine_room` |
| `lift` | Goes between its place and `moves` away from it. A press on the platform starts it, or a function |
| `lever`, `wheel` | Held like a drawer. A lever follows the mouse towards you; a wheel turns when the mouse goes in circles, and `drives` names a door, a lift or water that follows it |
| `note` | E reads it and closes it, the wheel or the arrow keys scroll it. `reading` in `tickora.json` says whether the world stops meanwhile. Its `voice` is not heard yet |
| `lamp_oil` | Fills the lamp |
| `trigger`, `sound` | Run the functions named under `on`. A sound is heard, and calls the creature. Its `reach` is rounded up to 6, 12, 24 or 48 m, and 0 is heard everywhere |
| `water` | A box full of water. You wade where it is shallow and swim where it is deep: look down or hold C to dive, Space is a stroke up, and pushing against a low edge climbs out. `rise` and `sink` are what a function can tell it, `follows` names a lift and a wheel `drives` it. `levels/flooded_room.level.json` has all of it: `--start flooded_room`. While your head is under, `meters/breath.meter.json` runs out |
| `rope`, `rail`, `cart`, `trolley` | A rope or chain hangs, carries a thing, is pulled by hand, and is `cut` or told to `drop`. A cart rolls along points of rail: push it, take hold of it or ride it; `release` and `brake` are its brake, `set_aside` moves a switch. A trolley needs no rails. `levels/rail_room.level.json` has all of it: `--start rail_room` |
| `stick_area`, `zoom_area` | The one holds a loose thing that fits, and tells it with `went_in` and `came_out`. The other brings the view near while you look at something, and lets you use what is there with the middle of the view or a pointer. `levels/socket_room.level.json` has both: `--start socket_room` |
| `echo_zone` | A box in which your steps and every sound with a place echo while you are in it. `ring` is how many seconds a clap takes to fade: 0.4 for a small room, 1.8 for a hall, 4.5 for a cave |
| `light_box` | Laid around a room, it holds the light that floor and walls throw back, once you choose *Bake Light* in the editor. The game reads it from `levels/<name>.light.tkp`, and it goes out with its lamp |
| `save_place`, `checkpoint` | As above |
| `decal` | A stain on what its box touches. Its `material` is one with `"drawn": "decal"`; this game brings none yet |
| `hiding_spot` | A place to hide in with E; E or walking brings you out. A creature that did not see you go in does not know you are there. One that saw you, hears you or sees your lamp pulls you out. `looked_into` is the chance that a creature which lost you looks in all the same. `levels/hiding_room.level.json` has one: `--start hiding_room` |
| `no_go_area` | A box no creature enters, not even while it hunts. `lets_in` names one that may |
| `path_node` | A point on the round of a creature: the creature names the first one in `path`, and each node names the `next` |
| `dust`, `smoke`, `steam`, `sparks`, `drips`, `embers`, `particles` | Small things in the air, only to be seen. Each kind is a ready set of the same settings: how many, how long they live, where they fly, how they look. `switch_on`, `switch_off` and `burst` are what a function can tell them |
| `area` | Nothing here: it is a named box for the Rust code of a game. For something that happens in a place, take a `trigger` |

Whether you push loose things by walking and weigh on them is `pushes_things` of the level's world, on in every new level of the editor.

Music that follows the creatures is a text file in `assets/music`, named by the `music` of the level's world. `docs/design/echo-music.md` of the engine shows one.

The functions are in a file beside the level with the same name, such as `levels/small_room.rhai`, and those for every level in `scripts/`. A function that fails while you play is named in the terminal and in `log.txt`, once for each mistake, and the game goes on. What is wrong with a level, such as a missing model or a mistake in its script, is named in both as the level opens. The game draws the 12 nearest lights of each kind, two of them with shadows.

## How it looks

The game is drawn with the light of the engine's coal mine: mostly dark, and what is lit is worth looking at. A new level starts without it. Copy the `world` of `levels/cellar.level.json` into it: exposure, fog, bloom, grain, darker corners and weaker colours.

What is the same in every level is in `src/look.rs`: smooth pictures, contact shadows, smooth edges, the beam of the lamp and the faint light at the eye. The pattern of the beam is `assets/gobos/lamp.png`; without that file the beam is plain. How metallic, rough and shiny a surface is stands in `assets/materials/`, one file each; `glass.material.json` there is clear glass, for a pane whose `collision_profile` is `see_through`, `mirror.material.json` a clean mirror and `dirty_mirror.material.json` an old one, whose picture `mirror_dirt.png` fits a `picture_size` as large as the mirror.

## Small things to place

| File in `assets/` | How to place it |
| --- | --- |
| `meshes/things/key.glb` | Model of a `key`. It lies flat, its origin on what it lies on |
| `meshes/things/note.glb` | Model of a `note`. It hangs upright, its origin in the middle of the sheet and at its back, and faces where the arrow points. Turn it by 90 degrees to lay it on a table |
| `meshes/things/save_lantern.glb` | Model of a `save_place`. It glows but lights nothing, so the creature does not see you by it |
| `meshes/things/hanging_lamp.glb` and `hanging_lamp_glow.glb` | `model` and `glow` of a lamp 170 cm or higher under a ceiling of 250 cm. The bulb is where the light is. Its wire is 84 cm long; with *Hangs* ticked, *Wire Length* makes it shorter or longer |
| `meshes/things/enamel_plate.glb` | A `mesh` for a small dark thing to lie on, 0.6 cm above its origin, so that it is seen from across a room |
| `audio/door_locked.wav`, `lock_turn.wav` | `locked_sound` and `unlock_sound` of a `door` |
| `audio/key.wav`, `paper.wav`, `save.wav` | `sound` of a `key`, a `note` and a `save_place` |

The cellar uses all of these. A sound that plays is part of the state, so naming one in a level changes the hashes of recordings made there.

## Where things are

| File | Holds |
| --- | --- |
| `src/cellar.rs` | The rules: what happens in one tick |
| `src/level.rs` | Reads a level and says what is wrong with it |
| `src/things.rs` | Doors, keys, creatures and other placed objects, played by `tickora-objects` |
| `src/added.rs` | What the game says about a level in the editor |
| `src/parts.rs` | The state of the player and his lamp |
| `src/command.rs` | What the player can do |
| `src/look.rs` | Meshes, lights and the creature's pose |
| `src/screens.rs` | Colours and settings of the title, pause, pack and journal, which `tickora-app` draws |
| `items/` | What can be carried, one file each |
| `languages/` | The words of every other language, one file each. What is missing is printed when the game starts |
| `src/sounds.rs` | Which sounds there are and how far they carry |
| `src/game.rs` | Keys, text on the screen, and which screen is open |
| `src/bin/starter-game-editor.rs` | The editor with this game in it |
| `src/bin/starter-game-mcp.rs` | The tool server and the scenario runner |
| `levels/`, `tickora.json` | The levels, and which one comes first |
| `assets/` | Meshes, textures and sounds, ready to load |
| `art/` | What `assets/` is generated from |

`AGENTS.md` explains how to work on the game without opening a window. It is written for a coding agent and works for people too.

Sources of the art and sound: `assets/CREDITS.md`.
