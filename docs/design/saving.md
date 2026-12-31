# Saved games

The way of saving is ADR 0014. Everything else here is a choice still open to Felipe, listed in `notes/overnight-decisions.md`, "Saving and loading".

## What is saved

`Sim::save_state` and `load_state` are required, so a game that cannot be saved does not compile. A game writes its parts by name into `Parts`: usually its `World`, its physics and whatever else changes later ticks.

- **Components.** `Component` needs `Serialize` and `DeserializeOwned`. `World::save` writes one part for each component type, with field names, and the entity list with its generations.
- **Physics.** One part with the whole solver: bodies, contacts with their impulses, joints, sleep, id lists and trees. Triangle meshes are not in it. They are found by hash among those the level has just built. A height field is refused.
- **Map.** The tiles as they are now, with a print of the map as the level draws it.
- **Dice and inputs.** The random generator, and every input from tick 0. So sessions, replays and exported scenarios work after a load. The file grows with play.

A level, its lights and its models are not in the file. They are read again from the game.

## The file

`.tksave`: the letters `TKSV`, the format as a 32-bit number, the body in MessagePack (`rmp-serde`, MIT), and an 8-byte check of all before it.

| What is wrong | What happens |
| --- | --- |
| Other letters at the start | not a saved game |
| The check does not fit | damaged |
| A format after ours | made by a newer version |
| Another game or start | refused by name |
| A part missing, unknown or unreadable | the progress is laid over the new level; without progress, refused, the part named |
| The level or a thing in it changed | the same |
| The state hash differs from the saved one | the same; without progress it loads, and the log and the tool say so |

`save::file::write_beside` writes a `.tmp` next to the old file, flushes it to disk and renames it. Until the rename the old save is untouched.

The check finds damage, not cheating.

## After an update

[0029](../adr/0029-a-save-lives-through-an-update.md): a save loads exactly when nothing has changed. When something has, the new level opens and the progress is laid over it.

`Runner::open` decides. It tries the exact way first. When a part does not fit, or the state comes back with another hash than it was saved with, it takes the part `progress` of the save and asks the game for `Sim::with_progress`. `Loaded` says which way it went, with the reason and a line for each thing left out; both go to the log. The player reads "The game was updated. Your progress was kept." once. A save without `progress` is refused as before; if only its hash differs, it still loads and the log says so.

What counts as changed: the collision of the level, a working object that is new, gone, moved or of another kind, a setting of one that a running game does not take over at once, the names of the meters, and a part of the engine that no longer reads. A new text or light colour is not a change, nor is a script. Of the levels put away the same holds for each.

`crates/tickora-objects/src/progress.rs` writes and reads it, by level file and object id. Only what differs from how the level starts is written, so what the player never touched follows the new level. It has its own version, `PROGRESS_VERSION`. A new field has a usual value and needs no new version. A newer version than the game knows is refused. `templates/starter/tests/saves/first.tksave` is a save of the first version; a test opens it every time.

| Kept | How |
| --- | --- |
| The player | place, view, items, pages, meters with their marks used once, his lamp and its oil, and that he was caught or got out |
| Doors, drawers, lids, levers, wheels, lifts | locked, how far open, where they were going, broken |
| Keys, items, oil, notes | taken, used up, read, gone |
| Lights, placed sounds, animations | lit, playing and how far |
| Triggers, checkpoints, save places | that he stands inside, reached, times used |
| Creatures | asleep or awake, and in which level they are |
| Every object | switched on or off |
| Scripts | their table, what ran `once`, events and calls due in this tick |
| Things that broke | that they did, and where their pieces lie; how long a creature has struck a thing |
| Items on the floor | where they lie, or at the start of the level when there is no floor any more |
| Levels put away | all of the above |

| Not kept | What happens |
| --- | --- |
| Whole loose things, and what he holds | back where the level puts them |
| Creatures | at their start, and nothing hunts or follows him |
| Waiting calls (`after`, `wait`) | gone; the log names their functions |
| An open note or page | closed; `closed` happens |
| A ladder he climbs, a door to another level he was going through | he stands beside or before it |
| Objects that are gone or of another kind, items, meters and pages that are gone | left out, with a line in the log |
| The recorded inputs | the run counts on from its tick, but no session or scenario can be made of it |

He stands where he stood if there is room and floor within 3 m below, otherwise beside it, then at the nearest save place or checkpoint he has reached, then where he came in, then at the start. A place within 4 m of a creature that is awake is taken only when every one is. If his level is gone he begins the first one with his things.

A maker still has to try an update with old saves. An object with a new id is a new object: a key taken under its old id lies there again. A function that gets another name can run `once` again. A script that waits with `after` before it opens the only way out leaves the player stuck when the update comes in between; let the way open by an event as well. A thing moved to where the player no longer comes cannot be reached.

## Off the thread of the game

The game's thread never writes a file while it plays. `Saves::write_behind` hands the save to a thread of its own, which packs it, writes it and waits for the disk. `Saves::written` says how each one ended, so "Saved." appears when the file is on the disk. `Saves::read_the_newest` and the end of the game wait for what is still being written. Of several saves with one name waiting together, only the last is written.

The recording of a session goes to another thread every 10 seconds, only the inputs since the last time. It replaces the file without waiting for the disk, so a power cut can lose it; a crash of the game cannot damage it.

For two hours with the mouse moving every tick, 9.3 MB, on a busy machine: handing over the recording takes 0.03 ms, at worst 0.08, and the player's save 4.0 ms, at worst 6.1. Writing the same bytes and waiting for the disk took from 32 ms to 5.5 seconds. `cargo test --release -p tickora-app --test save_cost -- --ignored --nocapture` measures it again.

## In the starter

`crates/tickora-project` has the kinds `save_place` and `checkpoint` and the setting `saving` of `tickora.json`. `Cellar` says each tick what should be saved, and the window writes it: `hand.tksave` or `checkpoint.tksave`. The simulation touches no files, so a replay writes nothing.

`checkpoint_before.tksave` is the checkpoint before the last one, for "Go back further"; [remembering.md](remembering.md), "Checkpoints", says when it is offered. `Saves::write_behind_over` keeps it.

The checkpoints passed are part of the state and of its hash once there is one. Level files without checkpoints keep their hashes.

## When the graphics stop

A graphics driver that restarts takes everything the game had on the card with it. The window then makes the graphics again and the game goes on in the same tick, with the same state.

1. **The loss is heard.** The card reports it to `GraphicsDevice::loss`. A picture that fails or waits too long asks once more with `find_loss`. A card out of memory and a fault of our own do not count: those end the game as before, with their reason.
2. **The game waits in the dark.** `Running::lose_the_picture` does what a lost focus does: the game pauses, buttons are let go, the mouse is free, the sound stops. No tick runs, no press is heard, and the time away is not game time.
3. **The graphics are made again.** The first try comes after a quarter of a second, the next ones after longer waits, up to 4 seconds. A game that ran on a real card waits for a real card and does not go on with slow software drawing. Meshes, textures and baked light are sent again from ordinary memory.
4. **The player finds the pause menu.** Nothing moves until he goes on himself. `log.txt` has one line for the loss and one for the return, each with its tick.

After 30 seconds without success, or at the fourth loss within a minute, the window gives up. The waits and the limits are in `comeback.rs`, which knows no card and is tested alone.

When it gives up, the window asks the game to keep the player's progress (`Game::keep_progress`) before it closes. The starter saves only where the player could have pressed Save: `saving` is `menu`, the player is playing, and it is not the title screen. It writes `hand.tksave` and moves the older one to `hand_before.tksave`, which no menu shows. Otherwise it writes nothing and says that the earlier saves are kept.

The editor cannot do this: its window belongs to eframe, which has no way to change the card. It keeps the unsaved work as a backup, says why, and closes. The next start offers the work. A game played in its own window from the editor returns by itself.

## For an agent

`tickora_save_game` and `tickora_load_game`, with a path that ends in `.tksave` inside the server's folder. `loaded` says `exactly`, `with_progress` or `differently`; `why` and `left_out` say the rest. After a load the sound begins at that tick; what came before cannot be listened to.

## Taken from others

No code was ported. `serde` and `rmp-serde` do the writing. HPL3 is the model for a place to save by hand; how it writes its files was not looked up.
