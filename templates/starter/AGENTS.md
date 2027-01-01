# Working on Starter Game

Read `README.md` for the files. This page is about the loop: **step, look, listen, prove**. All of it runs with no window and no sound device.

## The loop

The program `starter-game-mcp` runs the same rules as the window. `.mcp.json` registers it as an MCP server. Build it once before a client starts it, or the client may give up while cargo compiles:

```
cargo build --release --target-dir target/mcp --features live-debugging --bin starter-game-mcp
```

It has its own target folder so that a running server does not lock your other builds on Windows. The server reads the code and the art when it starts: restart it after changing them. A level is read again at each `tickora_reset`.

The game's tools play the first level, the one `tickora.json` names. To play another there, name it in `tickora_reset`: `{"start": "small_room"}`. A scenario names its own with `"start": "small_room"`.

To change a level, open this folder with `tickora_open_project` and use the tools that go with it, or edit the file in `levels/`. While the editor has the game open, use only the tools: `tickora_set_event` and `tickora_write_script` for what happens in a level, `tickora_set_material`, `tickora_set_item` and `tickora_set_meter` for the rest. `tickora_play` presses Play there; with `"in": "window"` it asks the person and then plays in a window of its own. `tickora_delete_file`, `tickora_set_project` and `tickora_bring_back`, which takes a backup from the list of `tickora_read_backups`, ask the person in the editor first. `tickora_rename` gives an item, a meter or an arrival another name everywhere. A material, picture, model or sound saved in `assets/` is seen or heard in its 3D view within about a second, also while the game plays there; what is solid about a model waits for the next Play, and Play in Window has new files when it starts again. `README.md` lists what each object means in this game.

Several objects change in one step: `tickora_set_object`, `tickora_copy_objects` and `tickora_delete_object` take `ids`, or `in_folder` for all of a folder. To make a room 2 m wider, best the oil room first, because a wider first room ends the recorded win, move the walls of one side with `"move_by": [0, 200, 0]`, then copy the row of floors, ceilings and end walls beside the gap with the same `move_by`. For a door in a passage, copy `Door frame` and `Door to the way out` together, then set `locked` of the copy to false: it opens with the same key, which lies in the oil room. The room and the door are three changes, and `tests/wider_room.rs` of the engine makes them in the oil room. If one object does not fit, it is named and nothing changes. Deleting more than 50 objects within five minutes asks the person in the editor, or is refused when no editor is open; the person can choose another number, or allow or deny it.

To add a level, `tickora_new_level` makes an empty one, or a copy with `copy_of`, and `tickora_copy_objects` brings walls and lamps over from another. It needs a `start`. Put an `arrival` with a name in it, and in the other level an `exit` whose `set` has `leads_to`, the level file, and `arrives_at`, that name. `tickora_list_objects` warns of a way that leads nowhere. Save, `tickora_reset` with `start`, and walk through. `tickora_undo` and saving take a new level away again.

1. **Step.** `tickora_reset` with a seed, then `tickora_step` with inputs. 60 ticks are one second. The same seed and inputs always give the same game. When a function does not do what you expect, mark a line of it: `tickora_debug` with `{"game": "alone", "do": "mark", "file": "levels/cellar.rhai", "line": 3}`. `tickora_step` then ends where the line is reached and tells its values; `step_into`, `step_over` and `go_on` lead on.
2. **Look.** `tickora_screenshot` draws what the player sees. Give it `location` and `rotation` to look from anywhere. Open the picture and judge it; a number about a picture is not a look.
3. **Listen.** `tickora_listen` describes the sound of the ticks so far in words and lists each sound with its distance and level.
4. **Prove.** `tickora_export_scenario` saves what you just did as a file in `scenarios/`. Add what must be true to its `expect` list, then `tickora_run_scenario`. To come back to a moment without replaying, `tickora_save_game` and `tickora_load_game`.

Without MCP the same program does it from files:

```
cargo run --release --bin starter-game-mcp -- scenario scenarios/win.json scenarios/lose.json
cargo run --release --bin starter-game-mcp -- scenario --listen scenarios/lose.json
cargo run --release --bin starter-game-mcp -- scenario --record scenarios/look.json
cargo run --release --bin starter-game-mcp -- doctor
```

`--record` writes the pictures of `look.json` into `work/look/`. `look_store_room.json` does the same for a walk through two levels, and `look_hanging_room.json` for a model that moves. Without `--record` they are compared with the ones already there, which shows whether a change altered the picture.

## Inputs

| Input | Meaning |
| --- | --- |
| `{"type":"move","forward":1,"right":0}` | walk, -1 to 1 each, held until the next one |
| `{"type":"run","on":true}` | run, held |
| `{"type":"jump"}` | jump, from the ground only; who crouches stands up first |
| `{"type":"crouch","on":true}` | crouch until `"on":false`; he stays down while something is above him |
| `{"type":"look","yaw":9000,"pitch":0}` | turn by hundredths of a degree; positive yaw is right |
| `{"type":"lamp"}` | lamp on or off |
| `{"type":"use"}` | whatever the prompt offers |
| `{"type":"restart"}` | start again |

Walking goes 2 m in 50 ticks, running in 25, crouched in 100. A jump lasts 37 ticks and carries him 1.4 m walking and 2.9 m running. Yaw 0 looks towards the top of the map, 9000 towards the right. The player starts at yaw 15000.

## State worth asserting

Entity 0 is the player. The objects of the level that act come after it in the order of their ids: in the cellar the creature is 3, the door 4, the key 6, the note 8 and the lamp by the oil 12, all generation 0.

| Field | Values |
| --- | --- |
| `player.outcome` | `playing`, `escaped`, `caught` |
| `lamp.on`, `charge.left` | the switch, and ticks of light left |
| `placed_creature.mode` | `patrol`, `investigate`, `hunt`, `search` |
| `placed_creature.sees_quarry` | whether it sees the player now |
| `placed_door.opening`, `placed_door.locked` | true once it was opened, false when it is shut; whether it is locked |
| `key.state`, `note.read`, `placed_lamp.lit` | `lying`, `carried` or `gone`; whether the note was read; whether a lamp of the level burns |
| `character.blocked_by`, `character.on_ground`, `character.crouching` | what stops the player, whether he stands on something, whether he is down |

## Rules that keep it working

- `src/cellar.rs` decides the game. It uses `Fx` and integers, never floats, and the random numbers it is handed, never the clock. That is why a recorded game replays.
- `src/look.rs` and `src/game.rs` only read the state. They may use floats.
- `src/things.rs` plays the objects of a level: doors, keys, notes, creatures, triggers and the functions beside the level. `scenarios/small_room_win.json` and `small_room_lose.json` show it. `src/look.rs` draws them, `tickora-app` draws the note, pack, journal, title and settings; `src/screens.rs` has their colours.
- What is open on the screen is state, so it is recorded: the inputs `pack`, `journal`, `page`, `close`, `use_item`, `combine` and `drop`. They count rows from 0. Which row is chosen, the title, the pause and the settings belong to the window and never reach the simulation. `tests/screens.rs` goes through all of them.
- The hand: `use` takes hold of what `prompt` offers and `let_go` drops it. While a thing is held, `throw`, `turn` and `farther` move it; while a door, drawer or lid is held, `look` moves that and not the view. `scenarios/workshop.json` carries, pulls and throws; `tests/workshop.rs` is the bot that made it.
- A game of several levels is one recording. `Cellar::go_to_another_level` puts the level away and takes the other out; `tests/store_room.rs` goes there and back, `tests/follower.rs` is followed. What the player carries is a component of the player, never of a level.
- `solids` in `src/level.rs` holds the walls and placed things of a level. Nothing in a tick reads the floats of a model: they are rounded once, when the `.tkc` file is made. Commit that file with its level, so that every machine plays the same.
- All state of the game belongs in a component in `src/parts.rs`, with every field in both `hash_into` and `fields`. A field left out of `hash_into` can differ between two runs without anyone noticing.
- At most 4 lights cast shadows, and a scene holds 16 spot lights and 16 point lights.
- A change to the rules, the map or a speed moves the recorded games. Rerun them, look at what changed, and only if you meant it write their new hashes, with the command in `README.md`.

## Adding something

To add a thing the player can use, place an object that acts: an `item`, a `key`, a `trigger` or another kind, with a function for what happens. `README.md` lists them.

To add a sound, put a WAV, OGG, MP3 or FLAC in `assets/audio/` and add a row in `src/sounds.rs`. To add a model, put a GLB or glTF in `assets/meshes/` and place it in a level. No list needs editing. The doctor names files that cannot be used. Files `name_1`, `name_2` are takes of one sound.

## What the person played

Each Play in the editor (`cargo editor`) leaves a folder `work/editor/play/<number>` with the levels as they were and the recording, and `output.txt` with what the game printed when it ran in its own window. The highest number is the newest. Run it again and compare its hashes:

```
cargo run --release -- --project work/editor/play/<number> --replay work/editor/play/<number>/session.tkil
```

A game that broke saved the inputs of its last tick too, but the replay ends one tick before it.

## Before you call it done

```
cargo fmt
cargo clippy --release --all-targets -- -D warnings
cargo test --release
```

`tests/pictures.rs` plays the recorded games while they are drawn, and fails when a picture is refused, is not a number or stays one colour for too long. Add each new ending there.

`cargo test --release --features editor` also plays both levels inside the editor, with no window.
