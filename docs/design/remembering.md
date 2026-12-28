# A game that remembers

Plan for 0.13.0: inventory, combining, journal, meters, separate levels, moving between them, and checkpoints. The starter plays two levels with it; what is built and what is not stands at the end of `levels.md`. It stands on `docs/design/objects.md`, `docs/design/saving.md`, ADR 0010 (separate levels), ADR 0014 (where one saves) and ADR 0015 (functions).

Questions 1, 5 and 8 at the end are answered, by ADR 0018 and ADR 0019. **Its second half is `docs/design/levels.md`:** the creature that follows, items and meters by exact example, notes in other languages, and which code exists. Where a section here is short on one of these, that page counts.

What Felipe has not decided is in "Open questions for Felipe". The plan assumes the recommended answer of each, and says "assumed, question N" where it does.

## Short answer

- A game is several levels. An `exit` may lead to another one. The level that is left is put away whole, and comes back whole: the pushed crate, the open door, the call that still waits.
- **The check of this version:** the print of a level when it is put away equals its print when it is taken out again. Both are kept in a list of crossings that lasts for the whole session, so a person, an agent and a test can compare them.
- Moving to another level happens inside the simulation, in one tick. So one recording covers a whole game, and a replay, a scenario and a save need nothing new to follow it.
- An item, a meter: one small file each. No Rust.
- What travels with the player is state of the player: what is carried, the journal, the meters, and values the whole game shares.
- A checkpoint is a save of everything, all levels included.

## Words

| Word | Meaning |
| --- | --- |
| Item | A sort of thing that can be carried, such as `cloth`. Described in a file |
| The pack | What the player carries |
| Page | A note that was read and is kept in the journal |
| Task | A line in the journal that says what to do, until it is done |
| Meter | A number that goes up and down: fear, oxygen, battery |
| Crossing | Going from one level to another |
| Put away, take out | Turning a level into bytes when it is left, and back |
| Print of a level | The hash of a level without the player |
| Arrival | A placed object: where the player stands after a crossing |

## What the maker sees

**Two rooms that remember.** In the level `cellar`, place an `exit`, set `leads_to` to `levels/attic.level.json` and `arrives_at` to "Top of the stairs". In `attic`, place an `arrival` with that name, and an exit back. Press Play. Knock things over, go up, come down: all is as it was left.

**An item.** New item "cloth" in the content browser. A panel asks for name, text, model and how many fit in one place. It is then in the list of things to place.

**Combining.** In the panel of `bandage`, under "Made from", choose cloth and cloth. In the game the player opens the pack, picks one, then the other.

**A meter.** New meter "oxygen": from 0 to 100, starts at 100, loses 2 a second in every `meter_area` called bad air, gains 10 a second elsewhere, darkens the edges below 40, breathes louder below 25, ends the game at 0. All of it is chosen from lists.

**The journal.** Nothing to do: every note that is read is in it. A note can be left out with one setting.

## What exists already

| Needed | There today | What is missing |
| --- | --- | --- |
| Turn the state into named bytes | `Parts` in `crates/tickora-core/src/save/mod.rs:64`. It is itself `Serialize`, so a level's parts fit inside a save | nothing |
| Save and load a world | `World::save`, `World::load`, `crates/tickora-core/src/ecs/world.rs:226` and `:235` | One entity alone: taking the player out and putting him into another world |
| Save and load physics, sleep and contacts included | `crates/tickora-physics/src/saving.rs:35` and `:48`. It refuses a level whose solid things changed, `:50` | Joints are saved but not hashed: `hashing.rs` never reads them |
| Read what happened | `Trace`, `crates/tickora-objects/src/trace.rs`: the last 256 entries, inside `Objects`, emptied by `Objects::load` | Lasting longer than one level |
| Start again | `Command::Restart`, `cellar.rs:307`: builds the level the player is in anew | Going back to the first level |
| Save and load objects, waiting calls, table | `Objects::save`, `Objects::load`, `crates/tickora-objects/src/stages.rs:232` and `:242` | A list of what was dropped |
| Know that the level still fits a save | `Plan::check`, `crates/tickora-objects/src/plan.rs`, called at `stages.rs:243` | The same for levels that are put away, when a save is opened |
| A way out | `exit`: `crates/tickora-objects/src/exit.rs:67` always ends the game, by `end(true, ..)` at `:74` | Leading elsewhere |
| The player is no part of physics | He is moved by `CharacterMovement` against the solids, `templates/starter/src/cellar.rs:386` | nothing; a level can be put away without him |
| One level for one game | `Cellar::at` opens one, `templates/starter/src/cellar.rs:188`. `Save::start` names it, `crates/tickora-core/src/save/mod.rs:121` | Several, and which one the player is in |
| The level's fingerprint in a recording | `saved_with`, `templates/starter/src/level.rs:366`, for one level | All levels that can be reached |
| A game asks for a save and the window writes it | `Wanted`, `cellar.rs:51`; `save_what_is_wanted`, `templates/starter/src/game.rs:541` | A second, older checkpoint file |
| Notes and keys as kinds | `crates/tickora-project/src/engine_kinds.rs:497` and `:540`. Doors and keys that work are on `overnight/objects`, not merged | Notes that open: step 13 of `objects.md` |
| One file for each project kind | `crates/tickora-project/src/kind_file.rs:19` | The same way for items and meters |
| A lamp that burns down | `Charge`, `crates/tickora-play/src/charge.rs:5`: whole ticks, only downwards by itself, stages counted with `stage` | Going up by itself, reasons, events, effects |
| Values of one level | `Table`, `crates/tickora-objects/src/table.rs:11` | Values of the whole game |
| Dark edges, grain, less colour | `Post`, `crates/tickora-render/src/atmosphere.rs:253` | Something that sets them from a meter |
| The sound starts afresh after a load | `Game::tick` answers "restarted", used in `crates/tickora-app/src/running.rs:165` | The same answer after a crossing |

## What was compared, and why this

### Amnesia: The Dark Descent (HPL2)

Read in the public source, `amnesia/src/game/` of <https://github.com/FrictionalGames/AmnesiaTheDarkDescent>.

| There | What it does | Here |
| --- | --- | --- |
| `cLuxMapHandler::CheckMapChange`, `LuxMapHandler.cpp` | Picture fades out in 1.5 seconds. `OnLeave()` runs, then the old map is saved, the new one loaded, its saved data put in, `OnStart()` the first time, `OnEnter()` every time | The same order |
| `cLuxSavedGameMap`, `LuxSavedGame.cpp` | What a map keeps when the player leaves. **Not everything.** Whole state only for objects marked `FullGameSave`; for the others only whether they are on, locked, lit, taken. **An enemy is switched off when you leave and is still off when you return**: `FromEnemy` writes `mbActive = false`, with the real value commented out. Only its patrol points are kept. Variables and timers are kept | Everything, always: that is Felipe's answer for 1.0. One format, the one saves use |
| `cLuxSavedMap`, `LuxSavedMap.cpp` | A second, fuller format, for the map the player is in when he saves | Not taken. Two formats for one thing are two places for a bug |
| `SetCurrentMap`, `LuxMapHandler.cpp` | Sets a checkpoint named `_auto` at each entry | A crossing asks for a checkpoint; assumed, question 3 |
| `LoadCheckPoint`, `LuxMap.cpp` | After a death the player stands at the place, enemies are switched off, and a function gets the number of deaths | Ours is a real save, by ADR 0014 |
| `cLuxInventory::AddItem`, `LuxInventory.cpp` | Counted sorts pile up, to 99. There is no limit on different things | Limit chosen by the maker; assumed, question 2 |
| `AddCombineCallback`, `GetCombineCallback`, same file | Two item names and a function. Order does not matter. The function takes and gives the items itself | The pair is in the item's file, so the usual case needs no function |
| `cLuxItemType_Health`, `_Sanity`, `_LampOil`, `LuxItemType.cpp` | Using an item raises a number of the player and removes one. Nothing happens when it is full already | The same, for any meter |
| `LuxJournal.cpp` | Notes in the order found, diaries grouped, and "quest notes": hints that a script adds and switches off | Pages, groups and tasks; tasks assumed, question 7 |
| `LuxPlayer.cpp`, `UpdateTerror` and `cLuxPlayerSanity` in `LuxPlayerHelpers.cpp` | Terror rises near enemies and sinks elsewhere, and is the volume of a sound. Low sanity warps the picture; the weaker it is, the stronger the effect | The model for a meter, with the numbers in a file |
| `SetGlobalVar...`, `LuxScriptHandler.cpp` | Values for the whole game beside those of the map | `get_everywhere`, `set_everywhere` |
| Inventory and journal are containers of the updater | The game stands still while they are open | Follows `reading` of the project; assumed, question 4 |

### HPL3: SOMA, Rebirth, The Bunker

Paths in the table are files in <https://github.com/roozerxc/HPL-Scripts>, a public copy of the script files of the three games. They are readable text. What is said from them was read, not tried in the running games.

| Found | Source |
| --- | --- |
| **The Bunker: the hunter comes along.** Each level that has him holds its own copy. At the way out the game notes whether he is active, what he is doing, how alert and how badly hurt he is, and where he stands beside the way through. On entry the copy there is put at the matching place and goes on from that. If he was hunting and near, he hunts on; if he was in the walls or far off, he mostly starts in the walls and moves after up to a minute. The tunnels have no copy, so he is not there | `amnesia/bunker/script/custom/modules/AgentBlackboard.hps`, `.../agents/agent_stalker.hps`. Frictional's own notes: "bugs related to the Stalker's behavior when moving between maps", <https://frictionalgames.com/?p=2449>. A player: he "does follow them through loading", <https://steamcommunity.com/app/1944430/discussions/0/3808406410968520048> |
| The rest of a level is not seen to go on: nothing in the scripts read makes up for time away. A level's script is active only while its map is loaded | <https://wiki.frictionalgames.com/page/HPL3/Scripting/User_Modules_Overview> |
| What must go on everywhere belongs to no level. The generator is such a part: its fuel burns in whichever level the player is, and not during a map change | `amnesia/bunker/script/custom/modules/GeneratorModule.hps` |
| **Kept in The Bunker:** the data of each map, and full state for marked things: lamps, things to pick up, and whatever the player has used. So not everything, as in HPL2. A switch that forgot its state was mended as a bug | `amnesia/bunker/script/player/PlayerState_Normal.hps`; the notes of Frictional above. In HPL2 the mark means all of a thing is saved on leaving, <https://wiki.frictionalgames.com/page/HPL2/TDD/Entity_Types> |
| **Loading:** the central level of The Bunker asks for the five other sections and the last level ahead of time. SOMA loads the next one ahead, clears the old one but for a transfer area, and changes when the next is ready | `amnesia/bunker/maps/officer_hub/officer_hub.hps`; <https://wiki.frictionalgames.com/page/HPL3/SOMA/Scripting/Level_Streaming> |
| Many levels of Rebirth forget all earlier ones when they start. No handing over of a monster was found in Rebirth or SOMA | `amnesia/rebirth/maps`, for one `chapter_01/01_02_caves/01_02_caves.hps` |
| A transfer area keeps the player and things in it across the change. In The Bunker a thing held or pushed is taken up again on the other side | <https://wiki.frictionalgames.com/page/HPL3/SOMA/Areas/MapTransfer_Area>; `amnesia/bunker/script/helpers/helper_game.hps` |
| **The Bunker stops for the pack**, where notes are read too. One setting, "Game not paused while in inventory", switches that off for both. A note picked up opens nothing: it goes into the pack, and the pack opened within 8 seconds shows it. Dog tags are read in the hand, and nothing there stops the game | `amnesia/bunker/script/custom/modules/SketchbookUIHandler.hps`, `amnesia/bunker/script/props/Prop_Readable.hps`; the notes of Frictional above |
| **Rebirth stops for its pack and sketchbook**, but not for a note just picked up and held; only fear stands still then. "Fear is no longer increased while reading notes". The note then goes into the sketchbook, to be read again | `amnesia/rebirth/script/custom/modules/SketchbookUIHandler.hps`, `amnesia/rebirth/script/player/PlayerState_Interact_Read.hps`; <https://www.gog.com/forum/amnesia_rebirth/changelog>; <https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Tutorials/Notes> |
| **SOMA stops only for its menu.** Its row of items, its notes and its terminals do not stop the game | `soma/script/modules/InventoryHandler.hps`, `MenuHandler.hps`; `soma/script/player` |
| Items are described in one file, `config/Inventory.cfg`, apart from the things in the level. An item may be used on things of the world | <https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Tutorials/Inventory_items> |
| The Bunker: 6 places at the start, more through bags, a storage box, and dropping. Five things to make. Drag one item on another; what fits gets an outline. A petrol bomb can be made in two ways, a bandage from two of the same | <https://primagames.com/tips/how-to-increase-your-inventory-size-in-amnesia-the-bunker>, read as a search extract; <https://gameranx.com/features/id/467205/article/amnesia-the-bunker-all-crafting-recipes/> |

**Not found,** after 55 searches in three rounds, 25 of them in the last: a text by Frictional on why they chose either; whether the engine itself moves anything in a level that is left but still in memory; whether every small loose thing keeps its place; a player's report on time during reading in SOMA or Rebirth. `research-private/bunker/NOTES.md` was not found in the project folder. How the recipes of The Bunker are written was not found either; no question rests on it.

### Libraries

| Looked at | What it gives | Why not |
| --- | --- | --- |
| `game_inventory`, Rust (<https://docs.rs/game_inventory>) | Traits for item, item instance and slot, and functions on a list of slots | Its page shows no recipes and no saving. Ours is a short sorted list that must be hashed; the traits would be more code than the list |
| `bevy_gauge`, Rust (<https://docs.rs/crate/bevy_gauge/0.5.1>) | Stats and modifiers | Made for Bevy's own entities, which we do not have |
| `bevy_save` (<https://docs.rs/bevy_save>), `moonshine-save` (<https://docs.rs/moonshine-save>) | Saving and snapshots | The same. We have `World::save` |
| Unreal, Lyra's inventory (<https://dev.epicgames.com/documentation/en-us/unreal-engine/lyra-inventory-and-equipment-in-unreal-engine>) | A definition of an item apart from its copies, a stack count, parts that add abilities | The split is taken: file and count. The rest is for a shooter with equipment |
| Unreal, attributes (<https://dev.epicgames.com/documentation/en-us/unreal-engine/gameplay-attributes-and-attribute-sets-for-the-gameplay-ability-system-in-unreal-engine>) | Numbers changed by effects, with a call on each change. No clamping built in | A meter is always kept in its range by us |
| Unreal, saving (<https://dev.epicgames.com/documentation/en-us/unreal-engine/saving-and-loading-your-game-in-unreal-engine>) | An object that the maker fills by hand and writes | Remembering a level would be the maker's work |

### Decision for each part

These are the choices the plan is written with. Those with a number are open.

| Part | Choice | Why |
| --- | --- | --- |
| Remembering a level | Use `World::save`, `PhysicsWorld::save`, `Objects::save` into `Parts` | Tested already with a load on every tick |
| Order of a crossing | Port from `CheckMapChange` | Proven, and functions of makers depend on it |
| Pack, combining, journal | Write our own after `LuxInventory.cpp` and `LuxJournal.cpp` | No library has them hashed and saved; each is a small list |
| Meters | Write our own after `cLuxPlayerSanity`; `Charge` stays for the mine | `Charge` counts whole ticks and has no reasons, and its hash is fixed in the mine's scenarios |
| Item and meter files | Same reader, writer and messages as `kind_file.rs` | One way to describe things |

## Several levels

### The exit

Two settings more. Left empty, an exit ends the game as today, so older levels keep their meaning and their bytes.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `leads_to` | a level file | none | The level behind this way out |
| `arrives_at` | text | empty | Name or id of an `arrival` in that level. Empty: its `start` |
| `followed` | yes or no | yes | Whether a creature can come after the player this way |

One action more: `leave`, which sends the player through from wherever he is, for a floor that gives way. A locked exit refuses `leave` too. With `leads_to` set, `ending` is not used, and a value there is a warning. An exit to its own level only moves the player, as in HPL2.

New kind `arrival`: a place, a direction and a `sound` for who comes through. It has no state, so adding one does not make a save unfit. In the editor it is an arrow on the floor.

The level gets two events, `entered` and `left`, at every visit. `started` stays the first visit only, and comes before `entered`.

| Mistake | Message |
| --- | --- |
| No such level | "leads to levels/attic.level.json, which is not in this project" |
| No such arrival | "arrives at \"Top\", but attic has no arrival with that name; it has \"Top of the stairs\"" |
| Two with one name | "attic has two arrivals called \"Top\"" |
| Arrival in a wall | Warning; the player stands at the nearest free place, or at the start if there is none within 100 cm |
| No exit leads back | Nothing is said. A way of no return is allowed |
| The level behind the exit is an old one, drawn with letters | "leads to a level that cannot be played: tiles-a is a map of letters, ...", with what to do instead. The editor, the game and the agent's tools say it |

### A crossing, step by step

Say the exit is used in tick N.

1. Tick N goes on as usual to its end. The state holds "crossing: attic, Top of the stairs". A second exit in the same tick changes nothing: the first stands. An ending in the same tick wins over a crossing.
2. The window sees the crossing, fades the picture and draws "Loading". The simulation knows nothing of this; no tick passes.
3. Tick N+1, stage 1: inputs are read, but Use, pack and movement do nothing. Starting again works, and forgets the crossing.
4. Stage 2: functions run as always, so a function on `used` still finds the level it belongs to. Then the level's lines for `left`. **If the game has ended by now**, by `win` or `lose` in any of these functions, the crossing is dropped, the player stays, and the tick goes on with stage 9. The window shows the ending instead of the new level.
5. Sounds and noises of one tick are cleared. The player is lifted out of the world. The others keep their order, and his place in each list is written down (see below).
6. The level is put away: world, physics, objects and what was dropped become `Parts`. Its print is taken and written in the list of crossings.
7. The other level is built from its files. If it was visited, its parts are put in, its print is taken again and written beside the first. **The two prints have to be equal.** If they are not, the game stops with both numbers, as a broken tick does today.
8. The player is put in at the arrival, standing still, looking level. Every `walking_in` exit whose box he stands in is marked `arrived_inside`, so he is not sent straight back. A creature that comes along is placed now, after the prints were compared (ADR 0018; below).
9. The level gets `started`, the first time only, and `entered`. They run in tick N+2.
10. The tick ends: hash, and the checkpoint if one is wanted.

Stages 3 to 8 are left out in tick N+1. Events that functions raise in step 4 stay in the level's list and run at the first tick after the return. A trigger that held the player keeps that; on the first tick back it raises `left` or nothing, by its ordinary rule. Neither is a special case.

**The player is always the first entity of a world.** That holds in the starter today (`cellar.rs:97`) and becomes a rule, checked when a level is opened. So he has the same number in every world, and what points to him stays right.

**Order is state.** A store keeps its rows in a list, and hash, save and queries follow that list. `SparseSet::remove` moves the last row into the hole and `insert` adds at the end (`store.rs`), so taking the player out with them and putting him back would change the hash and the order of queries for everyone. So `lift` closes the hole without changing the order of the rest, and tells the position the player had in each store. The positions stay with the level and are in its print. `put_in` puts him back at that position; where none is written, as on a first visit or for a component he got since, at the front. The order for `despawn` stays as it is, so old hashes do not change.

**Walking in, the new rule.** Today `look` in `exit.rs` lets an unlocked exit act on every tick the player is inside, so being "inside already" stops nothing. `arrived_inside` is a new value of the exit:

| Case | What happens |
| --- | --- |
| He arrives in the box, exit locked or not | Nothing, and no "locked" text, until he has stepped out once |
| It is unlocked, or switched off and on, while he still stands where he arrived | Nothing until he steps out and in |
| It is unlocked or switched on while he stands in it after walking in | It acts at once, as today |

The mark is taken away in the first tick he is outside the box, also when the exit is off. It is hashed only when set, so hashes from before stay.

**What outlives a level.** The trace is handed from one `Objects` to the next, and an entry gets the file of its level. It still keeps 256 entries, so the prints have a list of their own beside it: file, tick, print out, print in, for the last 1,000 crossings. Both are for people and agents, not state: not hashed, not saved, empty after a load. The print of a level that is put away is in the save, so a return after a load still compares.

### Starting again

`Restart` is an input, in any level and also after an ending. In that same tick the level of `Save::start` is built from the files in memory. The shelf of levels put away, the crossing, pack, journal, meters, values of the whole game and what was dropped are all emptied. The dice go on from where they are, as today. Saves on disk stay.

### What the print holds, and what it does not

| In the print | Not in it |
| --- | --- |
| Every entity but the player's components, with its number and generation | The player: place, view, lamp, pack, pages, meters |
| Physics: places, speeds, sleep, contacts; joints once step 5 hashes them | The dice of the game, the history of sounds |
| Objects: state, events, waiting calls, late calls, table, used-up lines, `ending` (always none: an ended game is not left) | The tick |
| What was dropped here, and the player's positions in the lists | Prints of other levels |

It is taken by the same function both times. While the player is elsewhere the bytes are not touched, and nothing in a level that is put away moves: a waiting call has as many ticks left, a creature stands where it stood, unless it came along. A body in mid-air is in mid-air on return.

**A creature that comes along** (ADR 0018) is one creature with a body in each level it may enter, and is in one place at a time. `creature` gets `comes_along`, a name, with `comes_along_when` and `comes_after`. What it does on the way is worked out from state at the crossing, and is done to the level it left only on return, after the prints were compared. So what is put away stays whole and its print still agrees. When it comes, what is heard of it, and its director are in `levels.md`, "The creature that follows".

**A print that is equal only shows that bytes came back.** So there are two more tests: moving a crate by 1 cm before leaving has to change the print, and 600 ticks after the return have to equal 600 ticks of the same level that was saved and loaded but never left, with its player set at the same arrival, and the same dice and inputs.

### Where the other levels are

- At the start of a game the files of all levels that exits can reach, from the first level on, are read into memory as bytes: level, collision, scripts, kinds, items, meters. Only the level the player is in is built. A step of the simulation never reads the disk. These bytes, sorted by path, make the fingerprint in a recording; a level no exit reaches is not in it. A level that cannot be read is told when the game starts, not when the player gets there.
- The models and sounds of the next level are loaded by the window while "Loading" stands. Loading ahead, as SOMA and The Bunker do, comes later if the wait bothers.

### In a save

| Part | Holds |
| --- | --- |
| `where` | The file of the level the player is in, and a crossing that is asked for |
| `levels` | For each level put away: file, print, what has to fit, `Parts`. Sorted by file |
| the rest | As now, for the level the player is in |

`Save::start` keeps its meaning: where the game began. Loading opens the level of `where`, not of `start`.

"What has to fit" is the list of working objects with their kinds, and the print of the solid things. When a save is opened, it is compared for **every** level, not only for the present one. Otherwise a changed attic would be found an hour later, on the stairs. The answer is the one of question 7 in `objects.md`: refused, with the level and the object named.

Each tick hashes `where` and, for each level put away, its file and its print. The bytes are not hashed again.

## The pack

### An item file

`items/cloth.item.json` (ADR 0019):

```json
{
  "format": "tickora-item 0",
  "label": "piece of cloth",
  "text": "Clean enough.",
  "model": "meshes/cloth.glb",
  "at_most": 6
}
```

| Member | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `label` | text | needed | What the player reads |
| `text` | text, 400 letters | empty | Under the list, when chosen |
| `model` | model file | needed | How it lies in a level |
| `at_most` | 1 to 99 | 1 | How many in one place of the pack |
| `can_drop` | yes or no | yes | No, for what the game cannot be finished without |
| `gives` | list of `meter`, `by` | none | Using it moves these meters and takes one. Nothing happens, and none is taken, if no meter would change |
| `made_from` | list of pairs | none | See "Combining" |
| `run` | a function in `scripts/` | none | Runs when it is used. With neither `gives` nor `run`, it cannot be used by itself |
| `sound`, `loudness` | as for a key | none, 5 | On taking, making and dropping |

### In a level

New kind `item`: `item` (needed), `count` (1 to 99, default 1), `enabled`. Events `taken`, `not_taken` (no room). Action `take`. Reading `is_taken`. If only part fits, that part is taken and the rest stays.

`door` and `trigger` get settings, so that the pocket does the work, as Felipe decided for keys (extending it to items is assumed, question 6):

| Kind | Setting | Meaning |
| --- | --- | --- |
| `door` | `opens_with`: an item | Unlocks it, in any level. `key` stays as it is: a key of this level |
| `trigger` | `wants`: an item, `wants_count` | Using it works only with that in the pack |
| both | `takes_it`: yes or no, default no | Whether it is gone after |
| `trigger` | `wants_text`, "Something is missing." | Shown without it |

A `trigger` without the item raises `lacked` instead of `used`. A fuse box is therefore a trigger that wants a fuse.

A carried key is listed in the pack beside the items, with its level. The pack is the only place that says a key is carried; the key itself only knows whether it still lies there. Today's `KeyState::Carried` on `overnight/objects` becomes that.

### On the screen

A list of names and numbers over the dimmed picture, with the chosen item's text, and what can be done: use, combine, drop. Keyboard, mouse and controller. The key is Tab, the button Back, as in Amnesia (`docs/research/amnesia-controls.md`). Back starts again today, in both layouts of the starter's `game.rs`. It keeps that only on the ending screen, where no pack opens; during play, "Start again" becomes a row of the pause menu. R stays. Each press is an input of the simulation, by the number of the row, so a recording has it.

Things combine from the list: choose one, "combine", and only those that fit stay bright.

**Dropping** puts it on the floor in front of the player, or at his feet if there is a wall. It stays in that level, and is state of the level. Dropped things have ids such as `drop:12`, which no placed object can have, because `:` is not allowed there. They run no functions.

## Combining

A result says what it is made from:

```json
"made_from": [
  {"of": ["fuel_bottle", "cloth"]},
  {"of": ["bottle_with_cloth", "fuel_can"], "keeps": ["fuel_can"]}
]
```

- Always two. The order does not matter. The same item twice needs two of it.
- One of each is taken, except those in `keeps`. One result is given.
- Without room for the result nothing is taken, and the player is told.
- `on_made`, a member beside `made_from`, may name a function in `scripts/` that runs after.
- Two results from the same pair are a mistake, with both files named, and neither works.
- A pair that is not listed: "These do not go together."

## The journal

| Setting of `note` | Default | Meaning |
| --- | --- | --- |
| `keep` | yes | Whether it goes in the journal once read |
| `group` | empty | Pages with the same group stand together, as Amnesia's diaries |

State is a list of level and id, in the order they were read, and the tasks. The words come from the level's file, which is in memory for every level. So a corrected spelling shows in an old save, and a page costs a few bytes. Reading a note twice adds nothing.

A page opens like the note itself, voice included. New pages have a mark until opened. The key is J, the button Y.

Tasks: `add_task("Find a fuse.")` and `finish_task("Find a fuse.")`. A finished one stays, struck through. The text is the name; with language files it is a key, as for `say`.

## Meters

`meters/oxygen.meter.json`:

```json
{
  "format": "tickora-meter 0",
  "label": "Air",
  "from": 0,
  "to": 100,
  "starts_at": 100,
  "moves": [{"while": "always", "by": 10}],
  "marks": [
    {"at": 25, "going": "down", "run": "gasp"},
    {"at": 0, "going": "down", "ends": "You could not breathe."}
  ],
  "shows": [
    {"effect": "dark_edges", "from": 40, "to": 0, "strength": 80},
    {"effect": "sound", "file": "audio/breath.wav", "from": 40, "to": 0}
  ],
  "on_screen": "when_it_moves"
}
```

| Member | Values |
| --- | --- |
| `while` | `always`, `in_the_dark`, `in_the_light`, `running`, `lamp_is_on`, `creature_near` (with `within`, cm), `hunted`. All that hold are added up. `by` is a second, two decimals |
| `marks` | Reached once each time the value passes it in that direction. `run` a function in `scripts/`, or `ends` the game with that text. `once` as for a line |
| `effect` | `dark_edges`, `grain`, `less_colour`, `sound`, and later more. Nothing at `from`, full at `to`, straight between |
| `on_screen` | `never`, `when_it_moves`, `always`: a bar |
| `is_the_lamp` | At `from` the player's lamp goes out, and `lamp_oil` fills this one. One meter at most |

New kind `meter_area`: `size`, `meter`, `by`. While the player is inside, `by` is added, and `instead` (yes or no, default no) leaves out the meter's own `moves`. So bad air needs no function.

**Exact numbers.** `by` is hundredths a second and a tick is a sixtieth, so the value is kept as a whole number of 6,000ths: each tick adds `by` as it is written. No rounding, ever, and a script reads the value rounded to two decimals.

**Three files, no code:** fear (`in_the_dark`, `creature_near`), oxygen (above) and battery (`lamp_is_on`, `is_the_lamp`) are the test of this section.

**Effects** use dark edges, grain and colour that the renderer draws already, so no new pass is added. What they cost when switched on is measured in step 11. The warped picture of Amnesia would be a new pass and is not in this version.

## Functions started by a meter or an item

A meter and an item are not placed objects, so `me` cannot be one of them.

- `me` is the level the player is in and `who` is the player, for a mark, for `run` of an item and for `on_made` alike.
- They do not go through the list of events, which only finds lines of placed objects. They push a `Call` straight into the list `late`, and it runs in stage 2 of the next tick.
- Only functions in `scripts/` are found, as for lines of a kind. `me.setting("..")` reads a setting of the level. The trace names the meter or item where a line would have its event.
- `once` of a mark is kept with the meter, not in the level's used-up lines, so it holds in every level.
- A call pushed in the tick before a crossing runs before the player leaves. What it starts with `after` belongs to that level and waits there until he is back. For a wait that must go with him, use a meter.

## Words of a script

| Word | What it does |
| --- | --- |
| `has("fuse")`, `count_of("fuse")` | Whether, and how many, are in the pack |
| `give("fuse", 1)`, `take_away("fuse", 1)` | Answers how many it could |
| `meter("fear")`, `move_meter("fear", -10)` | Read, and move within its range |
| `get_everywhere("met_her", false)`, `set_everywhere("met_her", true)` | As `get` and `set`, for the whole game |
| `add_task`, `finish_task` | See "The journal" |

Names of items and meters are written out, never made up from parts, so they are checked before play, as `object("...")` is. An object kept in the values of the whole game is refused: its id means something in one level only.

## Checkpoints

ADR 0014 stands. New is what a save holds, and dying.

- `checkpoint.tksave` holds every level. So does the player's own.
- A crossing asks for a checkpoint, in the tick after the arrival (assumed, question 3). If a creature hunts, it waits. In a project that saves only from the menu it does not.
- **No loop of dying.** Before a new checkpoint replaces the old one, the old one is kept as `checkpoint_before.tksave`. If the player dies twice within 10 seconds after loading the same checkpoint, the screen offers "Go back further" first. This is done by the window; the simulation knows nothing of it.
  As built: the new file is written first, then the old one is copied, then the new one takes its name, so neither a full disk nor a held file costs one of the two. "Go back further" is the first row of the menu after such a death (Esc, or Start on a controller); *Save*, which a dead player cannot use, makes room for it. The checkpoint he went back to stays the one before until he reaches the next but one, so the one that killed him is never offered. The first checkpoint after a new game, a new start of the program or the loading of a save by hand takes away the one before, because nothing says that it is of the same game. Only a checkpoint he has just loaded, or written since, is kept as the one before. It costs him one checkpoint: after such a load "Go back further" needs two new ones. When the file cannot be deleted it stays, and could then be offered. When the new file cannot take its name at the end, the older of the two is put back. The count is in `crates/tickora-app/src/further.rs`.
- A checkpoint waits until no creature hunts, the one of a crossing too (decided by Felipe). A creature that is on its way through the door counts as hunting.

## Order in a tick, and state

Added to the table in `objects.md`:

| Stage | What is new |
| --- | --- |
| 1 | Starting again, before all else. Pack and journal: open, choose, use, combine, drop, close. They act at once |
| 2 | Unchanged. In the tick of a crossing it is followed by the crossing, and stages 3 to 8 are left out |
| 5 | After the player moved and the lamp burned: meters, by name. All reasons are added, then the value is kept in its range, then marks are looked at, from the one nearest the old value on. A mark pushes its call for the next tick |
| 8 | Exits may ask for a crossing |
| 9 | First an ending, else a crossing is noted, and an ending takes away one already noted. Then the hash, then saves |

While pack or journal is open and `reading` is `stops`, only stages 1 and 9 run, as with a note. With `goes_on` the player stands still and the rest goes on; being caught closes them.

| State | Where | Travels with the player |
| --- | --- | --- |
| Pack: rows of item or key, count, in the order taken | Component `pack` of the player | yes |
| Journal: pages, which are new, tasks | Component `journal` | yes |
| Meters: name and value, used-up marks, sorted by name | Component `meters` | yes |
| Values of the whole game | Component `everywhere` | yes |
| What is open on the screen, chosen row | Component `open_page` | closed by a crossing |
| Dropped things: number, item, count, place | Part `dropped` of the level | no |
| Which level, which crossing | Part `where` | |
| Levels put away | Part `levels` | |

Because all that travels is components of one entity, hashing, saving and carrying it over are the same code, and a new component cannot be forgotten by one of them. This holds only because `lift` and `put_in` keep the order of the lists.

## Limits

First values, by judgement. Step 17 measures them.

| Limit | Value | Past it |
| --- | --- | --- |
| Levels that can be reached | 64 | Play is refused, with the count |
| Items, meters in a project | 256, 16 | Refused, the file named |
| Places in the pack | `pack_places` in `tickora.json`, 1 to 99; left out is no limit of the maker's, 256 of ours | "You cannot carry more." |
| Pairs of one item, marks of one meter | 16, 16 | Refused |
| Things dropped in one level | 256 | Dropping is refused; nothing is lost |
| Pages, tasks | 1,000, 64 | The oldest finished task goes. A page past the limit is not kept, and the trace says so |
| Values of the whole game | 256, as the table | A mistake while running |
| Putting away and taking out, without models | 250 ms on the Ryzen 5 5500 | This document says so, and loading ahead is planned |
| All levels put away, together | 64 MB in memory | Measured, not enforced |

A tick that crosses takes longer than a sixtieth of a second. The window restarts its clock after it, so no ticks are caught up.

## Risks

| Risk | What we do |
| --- | --- |
| Something of the player is left behind in a world, such as a noise he made | Step 5 fails if any component of the player is in a level that is put away |
| An entity of a level is named by the player's components | A crossing compares: no entity number but his own may be in them. Held things are let go first |
| A save grows with every level | Measured in step 17, with 8 levels of 200 loose bodies each |
| A maker changes one level and all saves are refused | Question 7 of `objects.md`, to be looked at again before a game is sold |
| Two levels name each other's arrivals and one is renamed | The editor changes the name in every exit that uses it, in the same step of undo |
| A joint comes back wrong and nobody sees it | Step 5 hashes joints before doors hang on them (`physics.md` step 31) |
| 0.11.0 is not finished | Steps 1 to 4 need only what is merged. The rest says what it waits for |

## Smaller choices made here

| Choice | Other way |
| --- | --- |
| A result lists its pairs | One file for all pairs, or a function for each |
| The pack is a list of words | Pictures; they fit the menu graphs of 0.18.0 |
| No storage box | A kind `box` that holds items, as in The Bunker. Easy to add later |
| Dropped things lie still | Loose bodies, once grabbing works |
| Tab and J | Any others; both can be changed by the player |
| Back opens the pack; "Start again" goes to the pause menu | The pack on another button, and Back stays |
| "Go back further" after two deaths in 10 seconds | Always, or never |

## Build steps

Each fits one sitting. "O" before a number is a step of `objects.md`. Each step that adds state also saves and loads on every tick of its test and compares the hashes.

| Step | After | What, and which files | The check that can fail |
| --- | --- | --- | --- |
| 1 | nothing | **One entity alone.** `crates/tickora-core/src/ecs/world.rs`, `store.rs`: `lift` takes an entity's components out as `Parts`, `put_in` puts them into another world with the same components. Both keep the order of the others and the player's position | 1,000 random worlds, with components shared by the player and at least two others, and the player first, in the middle and last: lift and put back gives the same hash and the same order of every query. With `swap_remove` in its place the test fails. Into a world that lacks one of the components: refused, named. Old hashes unchanged |
| 2 | nothing | **Item files.** `crates/tickora-project/src/item_file.rs` (new), `folder.rs`, `project.rs`: found, read, written, changed by commands with undo | 1,000 random items keep their bytes. Two results from one pair name both files. A broken file does not stop the project from opening |
| 3 | 2 | **Meter files.** `crates/tickora-project/src/meter_file.rs` (new), `folder.rs` | The same. A mark outside the range, a second lamp and an unknown `while` each give their message |
| 4 | nothing | **Kinds and settings of a crossing.** `crates/tickora-project/src/engine_kinds.rs`, `kind.rs` with a type for a level; `tests/design.rs`: `leads_to`, `arrives_at`, `leave`, `arrival`, `entered`, `left`. What belongs to items, meters and notes comes with steps 9 to 12, so no name is promised before its question is answered | The tables under "The exit" and the code agree word for word; steps 9 to 12 add their own to this test. Each mistake gives its message. Pinned bytes of old levels do not change |
| 5 | 1, O8 | **Put away, take out.** `crates/tickora-objects/src/away.rs` (new): the print, `Parts` of a level, what has to fit. `crates/tickora-physics/src/hashing.rs`: joints | A level with a crate in mid-air, a waiting call and a lamp out: same print. The crate 1 cm further: another print. A component of the player inside: fails. One changed joint impulse or motor value: another print. A world without joints hashes as before |
| 6 | 4, 5, O9 | **The crossing.** `crates/tickora-objects/src/crossing.rs`, `shelf.rs` (new, the files in memory and the list of crossings), `exit.rs`, `stages.rs`, `trace.rs` | A function on `used` and one on `left` run before the level goes. Each of them, and a waiting call that is due, calls `win`: the game ends here and no level is built. `started` once in 100 visits, `entered` 100 times. Two `walking_in` exits facing each other do not bounce, and each case of "Walking in" has its test. After 600 busy ticks elsewhere both prints are still listed, and a mistake in `left` is still in the trace. The same list of events in debug and release |
| 7 | 6 | **Several levels in a save.** `crates/tickora-objects/src/shelf.rs`, `away.rs`; the starter's `level.rs` for the fingerprint | Saved in each of three levels and loaded: 600 ticks, same hashes. A changed level that the player is not in is refused at once, by name |
| 8 | 7, O17 | **The starter has two levels.** `templates/starter/src/cellar.rs`, `level.rs`, `game.rs`; `levels/small_room.level.json`, the room of O17, whose door and lamp are working objects; `levels/attic.level.json`; `scenarios/disorder.json`. Not the cellar, which was still drawn with letters when this was planned. The starter has no loose thing yet, so this step also puts three crates in the room as loose bodies | **The check of 0.13.0:** crates pushed over, door half open, lamp out, call waiting; 600 ticks in the attic; back. Same print, and then 600 ticks equal to the copy that never left. Starting again in the attic, with a full shelf, gives the hash of a new game in the small room with the same dice. On Windows and Linux |
| 9 | 2, 4, 6, O10 | **The pack.** The kind `item`, with a type for an item, in `engine_kinds.rs`, `kind.rs`; `crates/tickora-objects/src/pack.rs`, `item.rs` (new), `stages.rs`; the words in `crates/tickora-script/src/words.rs`, `check.rs` | 100,000 random takes, uses and drops: nothing appears or vanishes. A full pack leaves the rest lying. Dropped in one level, still there after a crossing. `run` of an item gets the level and the player |
| 10 | 9, O11 | **Doors, triggers, keys and combining.** Their settings and `lacked` in `engine_kinds.rs`; `door.rs`, `trigger.rs`, `key.rs`, `combine.rs` (new) | A key taken in one level is in the pack in another, and still opens its door on return. Every pair of the test project works in both orders; every other pair is refused and changes no hash |
| 11 | 3, 9, O12, O15 | **Meters.** The kind `meter_area`, with a type for a meter, in `engine_kinds.rs`, `kind.rs`; `crates/tickora-objects/src/meter.rs`, `meter_area.rs` (new); `gives` of an item in `pack.rs` | Fear, oxygen and battery are three files, and `git diff` shows no Rust for them. -0.01 a second for 100 minutes is exactly -60. A mark is told once for each passing. Its function gets the level and the player; an `after` in it waits in that level. An item that `gives` to a full meter is not used up. The cost of the effects at 1920x1080, in ms |
| 12 | 7, O13 | **The journal and values of the whole game.** `keep` and `group` in `engine_kinds.rs`; `journal.rs`, `everywhere.rs` (new), `note.rs`, the words | Pages from three levels keep their order after a load. A corrected text shows in an old save. An object in `set_everywhere` is refused |
| 13 | 8 to 12 | **On the screen.** The starter's `game.rs`, `command.rs`, `look.rs`; `crates/tickora-app/src/pack_page.rs`, `journal_page.rs` (new): fade, "Loading", pack, journal, bar, by keyboard, mouse and controller. "Start again" in `pause.rs` | Headless pictures of each match the kept ones. A recording with pack, combining and crossing gives the same hash. No tick is caught up after a crossing. Back opens the pack during play and starts again after an ending |
| 14 | 8, O16 | **Checkpoints.** `crates/tickora-objects/src/saving.rs`, the starter's `game.rs`, `pause.rs` | Death in the attic returns to the attic with the small room as it was left. A checkpoint saved one step from the creature: after two deaths "Go back further" is first, and works. The disk full: the older one survives |
| 15 | 2, 3, 8, 11, O20 | **In the editor.** `crates/tickora-editor/src/items.rs`, `meters.rs` (new), `details.rs`, `icons.rs`, `overlay.rs`, `play.rs`: panels, arrows, a list of arrivals to choose from | Tests press through: new item, a pair, a meter, an exit and its arrival, undo of each. Renaming an arrival changes the exits of other levels. A picture for Felipe |
| 16 | 8 to 12, O23 | **For an agent.** `crates/tickora-mcp/src/editing.rs`, `schemas.rs`, `tools.rs`: items, meters, "which level", the list of crossings with both prints in `tickora_object_events` | An agent makes two levels, an item and a meter with tools only, and reads there that both prints agree, also after 600 busy ticks in between |
| 17 | 8 to 14 | **Limits measured.** `crates/tickora-objects/examples/crossing_cost.rs` | 8 levels, 200 loose bodies each: time to put away and take out, size of a save, time the save takes from the thread of the game. Each over its limit is written here with what follows |
| 17a | O15 | **A director for placed creatures.** `crates/tickora-play/src/director.rs` on the grid of the points, `crates/tickora-objects/src/creature.rs` | The creature is only ever given an area; its goal is never the place of the player unless it sees or hears him. Without a director the hashes do not change |
| 17b | 6, O14, O15, and 17a for a calm one | **A creature that comes along.** The settings in `engine_kinds.rs`; `following.rs` and `crossing.rs`, `creature.rs`: absent bodies, doors on its way, steps behind the door, nobody behind the door. Before 9 if it can be: it most needs to be played | The tests of `levels.md` that name a creature. Without the setting no hash changes |
| 18 | all | **The first part of the game.** Its levels, items, notes and scenarios. Its own short plan first, since it is more than one sitting | Bots finish it, in several levels, and a session of theirs replays to the same hash |

The game of step 18 is El Chiflón del Diablo (`docs/research/engine-1.0-answers.md`; made in the editor, `docs/adr/0017-the-paid-game-is-made-in-the-editor.md`).

**Built:** 1, 4, 5 (without joints), 6, 7, 8 (without loose crates), 15 (without the picture for Felipe and without "All items at once"), 17b for a creature that hunts, and parts of 2, 3, 9, 10, 11, 12, 14. The end of `levels.md` says which parts, and "The panels" below what step 15 does.

**Side by side:** 1, 2 and 4 at once. After 2, 3 beside 5. After 6, 7 beside 9. After 7, 8 beside 12. After 9, 10 beside 11. 7 and 9 to 12 all change `stages.rs`, the kinds or the words, so they are merged one at a time. 15, 16 and 17 at once, when what each names is done.

**The shortest way to the check of this version** is 1, 4, 5, 6, 7, 8.

## The panels

Step 15. **Item** and **Meter** are two panels beside Details. *Window > Item* or *Window > Meter* opens them, and so does a click on an item or a meter in the Content Browser, in the folders `items` and `meters`. Both are one panel in `crates/tickora-editor/src/carried.rs`; `items.rs` and `meters.rs` say what each file holds. The fields are those of Details and of the panel Material.

| What | How |
| --- | --- |
| New | A name, and for an item a model, because the file needs one. "Wet Cloth" becomes `items/wet_cloth.item.json` |
| Change | Every member of the two formats has a field; a list has a row for each entry, with *Add* and *Remove*. Only the changed member is written, all else in the file stays as it is. A value the file cannot hold is refused with the reason |
| Rename | The name is followed in `made_from` and `gives` of other items, in placed items and doors of every level, and in `has`, `count_of`, `give` and `take_away` of every script. One step. Where it may still be named, such as in a script that keeps it in a variable, a graph or a file in `kinds/`, the panel says so. An old level drawn with letters is never changed; the panel names it |
| Delete | Asks first and names the files that use it. What goes is kept as a backup. Undo, redo and saving after each work on the disk too |
| Two at once | While a value is written and an agent changes the same member, the agent's stays and the panel says what was written. Another member: both stay. Another program: the question of `editor.md`, "When both sides changed something" |
| A broken file | A warning in the status bar, and in the panel the line or the reason. A file that is JSON can be mended in the fields |

An exit follows an arrival that gets another name, in every level and in the same step, for the person and for an agent: `exits_that_follow` in `crates/tickora-project/src/ways.rs`. Its level and its arrival were chosen from lists before. An exit in an old level drawn with letters stays as it is, and the list of warnings says that it arrives nowhere.

The panel Meter says beside *On Screen* and *Effects* that the game does not show them yet, because step 11 is not finished.

### Choices left open

Each was taken by the recommended way. None is decided. HPL3 describes all items in one text file, `config/Inventory.cfg` (see "HPL3" above). The research in `docs/` says nothing of a panel for items or of any of these six.

| Question | Options | Taken, and why | To undo |
| --- | --- | --- | --- |
| Where are items and meters edited? | a. Two panels of their own (recommended: each opens beside Details and stays while a level is worked on). b. One panel for both. c. In Details, when one is chosen | a | `Panel::Item`, `Panel::Meter` in `panel.rs` |
| May a person delete one in the editor? Until now nobody could delete a file there but an agent, after a yes | a. Yes, after a question that names where it is used, with a backup (recommended: who makes one must be able to be rid of it). b. Only by deleting the file | a | `Want::Delete` in `carried.rs`, `agreed_deletions` in `deletion.rs` |
| What follows a new name? | a. Other items, levels and scripts, in one step (recommended: a renamed item otherwise breaks doors in levels nobody has open). b. Only the file, with warnings for the rest | a | `followed` in `items.rs` |
| An agent changes the same value while it is written | a. The agent's stays and the person's words are told (recommended: nothing is written over without a word). b. The person's wins, and undo brings the agent's back, as in the panel Material | a | `write` in `carried.rs` |
| What does a new item need at once? | a. Name and model (recommended: the file is not valid without them). b. Only a name, with a stand-in model | a | `new_file` in `carried.rs` |
| Which name does an exit get when the new name of its arrival is taken or empty? | a. The id of the arrival (recommended: it still leads to the same place). b. The rename is refused | a | `name_to_arrive_at` in `ways.rs` |

**Not built:** all items at once in a table, a list of items in Details for a placed item or a door (its name is typed), a list of the functions to run, and renaming for an agent with one tool.

## Open questions for Felipe

1, 5 and 8 are answered; the others are not decided. The recommended answer comes first. The research owed for 1 and 4 is done (see "HPL3").

| # | Question | Options | What Amnesia does |
| --- | --- | --- | --- |
| 1 | **Answered, ADR 0018: it stands still, and a marked creature comes along.** Asked was: does anything happen in a level while the player is in another? | **No, it stands still, but a creature the maker marks comes along (recommended).** You find the level as you left it, a door is no sure escape from a hunter, and this is how The Bunker does it. The print still proves the return, because the creature is moved after it is compared. It costs one more setting and step 17b. / **No, and nothing comes along.** The simplest. A chase ends at every way out, which players will learn to use; a maker can still wake a creature with a function on `entered`. / **It stands still, and creatures are switched off when you come back.** As The Dark Descent: coming back is safe until a function switches one on | The Bunker: the hunter comes along, with what he was doing; no sign was found that the rest of a level goes on. The Dark Descent: stands still, and an enemy is off when you return unless marked `FullGameSave`. SOMA and Rebirth: no handing over found |
| 2 | How much can the player carry when the maker says nothing? Needed before step 9 | **Everything (recommended).** Nobody gets stuck for lack of room, and one number in the project makes it tight. / **Six places.** Choosing what to leave is part of the fear, but every game then has to be planned around it | The Dark Descent: no limit on different things, 99 of a sort. The Bunker: six places at first, more through bags, and a storage box |
| 3 | Does going to another level save the game by itself? Needed before step 14 | **Yes, as a checkpoint, unless the project saves only from the menu (recommended).** Dying never sends the player back a whole level. / **No, only at checkpoints the maker placed.** The maker controls every one, and can forget one | It sets a checkpoint by itself at every entry to a map. That is a place to stand up again, not a save |
| 4 | Does the world stop while the pack or the journal is open? Needed before step 9 | **The same as for notes: the setting `reading` of the project (recommended).** One rule to learn, and The Bunker too has one setting for its pack and the notes in it. / **A setting of its own for the pack.** A game can stop for one and stay dangerous during the other, as Rebirth does with a note just found | The Dark Descent and Rebirth stop for both. The Bunker stops for both too, unless its setting is off, as in Shell Shock. SOMA stops for neither. A note just found: The Bunker puts it away unread; Rebirth shows it while the game goes on |
| 5 | **Answered, ADR 0019: one small file for each.** Asked was: where are items and meters described? | **One small file for each (recommended).** Two people or two agents never write in the same one, as with your own kinds of objects. / **One list for the whole project.** All in one view, and every change meets every other in git | HPL3 has one file for all items, `Inventory.cfg` |
| 6 | You decided that a key in the pocket works by itself. Is it so for every item used on something in the world? Needed before step 10 | **Yes (recommended).** One button, no searching with a monster behind you. / **The player chooses the item, then the thing.** Lets him try wrong ones and makes puzzles harder; needs another state of the hand | The player takes it from the inventory and uses it on the thing |
| 7 | Does the journal also hold tasks, such as "Find a fuse"? Needed before step 12 | **Yes, when a function adds one (recommended).** Who comes back after a week knows what to do; a maker who wants none adds none. / **No, only pages.** The player has to remember | Yes, short hints that a script adds and switches off |
| 8 | **Answered, ADR 0018: yes, inside one running game.** Asked was: does a crossing happen inside one running game? | **Yes, in one tick (recommended).** One recording, one replay and one hash for the whole game; all level files are read into memory at the start. / **The window ends one level and starts the next.** Less memory and simpler levels, but every level is its own recording and nothing proves a whole game | The map handler outside the maps saves the old one and loads the new. It has no recordings |
| 9 | Can the player carry a thing in his hands, such as a crate, through an exit? Needed before step 6 | **No, it is let go in front of the exit (recommended).** Each thing belongs to one level, and only the pack travels. / **Yes, the held one.** Freer play, but a level can lose a thing it needs | HPL3 has an area whose contents go along to the next map. In The Bunker a thing held or pushed through it is in the hands again on the other side. In the map change of The Dark Descent nothing of the kind was found |

Question 7 of `objects.md` also weighs here: whether an old save opens after a level was changed.

## Next step

"Go back further" is tested without a window. Somebody should see it once, with a keyboard and with a controller: in `templates/starter`, `cargo run --release -- --start small_room --skip-menu`, take the key, so that the creature wakes; go into the store room and back, which saves two checkpoints; be caught; load the checkpoint (Esc, *Load*) and be caught within ten seconds, twice. Esc then shows *Go back further* on top, and in Spanish *Volver más atrás* (*Settings*, *Language*).
