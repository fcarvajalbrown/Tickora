# Objects that do something

Being built, step by step; `notes/objects-progress.md` says how far. It answers charges 1, 8 and 16 of `docs/research/engine-verdict.md`: in the editor a person can place models and lights, but nothing that works, so a level can be neither won nor lost.

Decided by Felipe and fixed here: ADR 0014 (saving), ADR 0015 (functions on objects), and the answers in `notes/overnight-decisions.md`, "Answers given earlier", on doors, keys, locked doors, notes, save places and letter maps. What he has not decided is in the last section and nowhere stated as decided.

## Short answer

- A door, a key, a note, a trigger, a creature and the rest are **placed objects**, like a mesh is today. Any number of each. The usual cases need settings only: a locked door names its key.
- Each kind of object has a short list of **events** (a door was opened), **actions** (open, lock, light) and **readings** (is it locked).
- For everything else an object names a **function** to run on an event: when *entered*, run `lights_out`. This is Amnesia's way.
- A function is a script in Rhai, from 0.11.0, or a drawn graph, from 0.17.0. Both live side by side in one level and use the same events, actions and readings. Neither turns into the other.
- The object stores only the event and the function's name. What happens, and to which object, is in the function.
- A person can make simple functions from lists without typing. An agent writes the text.
- Everything runs in ticks, in fixed point and in one fixed order, so a recording plays back the same and a save holds everything.
- Levels are made of placed pieces. The starter's letter map goes away.

## What this needs from other work

The code meant below is the one on `overnight/base`, which is ahead of `overnight/merge` in the simulation and behind it in the editor. **Both have to be merged before step 2.** Step 1 needs neither.

| Needed | State on `overnight/base` |
| --- | --- |
| A person's own models and sounds, with a stand-in for a broken file | Built, `docs/design/own-files.md` |
| The state of the simulation can be written and read back | Built, `docs/design/saving.md`: `Sim::save_state` and `load_state`, `World::save`, `Parts` |
| `save_place`, `checkpoint` and the project setting `saving` | Built, in the starter |
| Placed meshes are solid; the player walks among them | Built, `docs/design/physics.md` steps 22 to 25 and "As built in the starter" |
| A creature finds its way among placed things | Built, see "Creature" |
| Doors on a real hinge | Planned, `docs/design/physics.md` step 31. Nothing here waits for it |

Whoever builds a step reads the code it names first. Where a name here differs from what was built, what was built wins.

## Words

| Word | Meaning |
| --- | --- |
| Object | One thing placed in a level. It has an id that never changes and a name that may |
| Kind | What sort of thing it is: `door`, `key`, `trigger` |
| Working object | An object of a kind that has events or actions |
| Setting | A value the maker gives the object |
| State | What changes while playing: a door is open. State is saved, settings are not |
| Event | Something that happened to an object, in the past tense: `opened` |
| Action | Something an object can be told to do: `open` |
| Reading | A question to an object, answered yes or no or with a number: `is_locked` |
| Function | What to do, with a name. Written as script or drawn as a graph |
| Line | One entry under an object's `on`: when this event, run that function |
| The table | Values that functions remember, one table for each level |

## What exists elsewhere, and what we take

### Frictional: HPL2 and Amnesia

Read in the public source, `amnesia/src/game/` of `https://github.com/FrictionalGames/AmnesiaTheDarkDescent`. Its levels and level scripts are not in it.

| There | What it does | Here |
| --- | --- | --- |
| `RunCallbackFunc`, `RunInteractCallbackFunc` in `LuxEntity.cpp` | A placed object holds the names of functions. The engine runs `Name("object", "event")` in the script of the map | The same: `me`, `who` and a function name |
| `RecompileScript` in `LuxMap.cpp` | The script lies beside the map with the same name and another ending, `.hps` | The same: `cellar.rhai` beside `cellar.level.json` |
| `OnStart()` once, `OnEnter()` and `OnLeave()` at every visit, in `LuxMap.cpp` | Events of the map itself | `started` now, `entered` and `left` with several levels |
| `UpdateTimers` in `LuxMap.cpp` | Counts all timers down first, then runs those that are due, so a timer made by a timer waits for the next round. A time of 0 is made a little more | `after`, with the same rule |
| `SetLocalVar...`, `AddLocalVar...`, `SetGlobalVar...` in `LuxScriptHandler.cpp` | Values by name, for the map or the whole game. One that was never set reads as 0 or empty text | `get`, `set`. `get` always names what to answer when nothing is there, so a misspelt name is easier to see |
| `LuxSavedMap.cpp` | Saves variables, timers and item callbacks as data, never the script | The same |
| `LuxProp_SwingDoor.cpp` | `Locked`, `OpenAmount`, sounds for open, close, lock and a locked try (at most every half second). Closes by itself below 10 degrees when not held | Port the settings and the pause between locked sounds. The 10 degrees come with the hinge |
| `Breakable` and `DisableBreakable`, same file | The model of a door says whether it can break, and each placed door can switch that off | One setting on the placed door, `creature`, off by default as Felipe decided |
| `UpdateCheckStuckAtDoor` in `LuxEnemy.cpp`, `LuxEnemy_Grunt.cpp` | Ten times a second an enemy looks for a door it is facing and pressed against, then goes over to breaking it. It does not ask whether the door is locked | Ours knows the door from the path |
| `AddUseItemCallback` in `LuxMap.cpp`, `LuxPlayerState_UseItem.cpp` | The player takes the key out of the inventory and uses it on the door; a function named for that item and that door runs | Not taken: Felipe chose that a key in the pocket works by itself. One setting on the door |
| `LuxProp_LevelDoor.cpp` | A door to another map, with a locked text and sound at most every 2 seconds | Port as the `exit` |
| `LuxProp_Lamp.cpp` | `Lit`; the player can light it, not put it out; on and off sounds, a fade of 1 second, flicker | Port as state on our lights |
| `LuxProp_Item.cpp` | Things to pick up, notes (`NoteText`) and lamp oil among them. Gone from the world once taken, with a sound and a message | Port as `key`, `note`, `lamp_oil` |
| `LuxArea_Script.cpp`, `LuxEntity.cpp` | Boxes that tell when something enters (1) or leaves (-1), is looked at (checked every 0.3 seconds), or is used. Each can remove itself after the first time | Port as `trigger`, with named events in place of 1 and -1, and `once` on the line |
| `LuxJournal.cpp` | Opening the journal switches the game over to the journal, pauses voices and turns the world's sounds down | One of the two ways of the setting `reading` |
| `SetCheckPoint`, `LoadCheckPoint` in `LuxMap.cpp` | Remembers a name and a start position, not a save. After a death the player stands there and every enemy is switched off | Ours is a real save, by ADR 0014 |

### Frictional: HPL3, SOMA, Rebirth, The Bunker

| Found | Source |
| --- | --- |
| A trigger area is a box with functions for entering (1), leaving (-1), being looked at (with distance, delay, once) and being used (with an icon). The page is shared by SOMA, Rebirth and The Bunker | `https://wiki.frictionalgames.com/page/HPL3/Areas/Trigger_Area` |
| Naming the function moved out of script into the settings of the area to save work. The editor's Copy button gives an empty function to paste | `https://frictionalgames.com/?p=1355` |
| Scripts are read again while the game runs | the same post |
| A button can also open a door with no script, through "Connected Entities" | `https://oldwiki.frictionalgames.com/hpl3/community/other/door-button-interaction` |
| Script functions for doors: locked, closed, blocked, open amount. For lamps: lit, flicker with times. Each can be silent or heard | `https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Scripting/Scripting_Api/` (Entity, SwingDoor, Lamp) |
| Rebirth's save code has one automatic save with a "save checkpoint" flag | `https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Scripting/cLuxSaveHandler` |
| The order in which objects update cannot be known | `https://oldwiki.frictionalgames.com/hpl3/game/scripting/entities` |
| Locks open only with the right key; the creature smashes wooden doors, and players use that on purpose | From search quotes of player guides, not read in full |

The unknown update order is the one thing we must not copy. Ours is fixed.

**Not found**, after four times the searches: how The Bunker's own maps set up keys, padlocks, codes, breakable doors and the save lantern, and whether time stops there while the player reads a note.

### Unreal and others

| There | What it does | Here |
| --- | --- | --- |
| Unreal, trigger volumes (`https://dev.epicgames.com/documentation/en-us/unreal-engine/trigger-volume-actors-in-unreal-engine`) | A box in the level; its events are added to the Level Blueprint | Same feel: select the trigger, add an event from a list |
| Unreal, Level Blueprint and Blueprint class (`https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-best-practices-in-unreal-engine`) | The first belongs to one level and reaches its objects. The second is written once and used in many places | A level's own script, and shared scripts in `scripts/` |
| Source | Known trap: a "map loaded" relay fires again on every loaded save. From search quotes | `started` runs once and never after a load |
| Factorio | A test mode saves and loads on every tick | Our test for everything that has state |

`docs/research/object-scripts.md` compares the script languages and the other engines.

### Decision for each part

| Part | Decision | Why |
| --- | --- | --- |
| What each kind can do and its settings | Port from HPL2 | Proven in the same genre |
| The script language | Use Rhai 1.27, pinned to the exact version | ADR 0015 |
| When functions run, waiting, the table | Write our own, small, after `cLuxMap` | It has to be hashed, saved and in fixed order; HPL's order is that of a list in memory |
| Boxes that notice things | Use `AreaBox` in `tickora-core` | Already there |
| Hunting creature | Use `Stalker`, `Place` and `Nodes` in `tickora-play` | Already there and tested |
| Lamp oil | Use `Charge` in `tickora-play` | Already there |
| Choosing what Use does | Extend `interact` in `tickora-play` | Already there; its text must stop being fixed |
| Doors | New state on top of the physics body; the grid `Door` stays for the mine | The grid door is one tile and cannot stand in a room made of models |
| Kinds, settings, checks | Extend `Kinds` in `tickora-project` | Editor, agent and game already read it |

## Rules every working object follows

These hold for every kind below, so the kinds only state what differs.

**Settings.** Lengths in centimetres, time in seconds, angles in degrees, loudness and volume in percent, speed in centimetres a second. Two decimals. Seconds become whole ticks, 60 a second, rounded to the nearest; anything above 0 is at least 1 tick. "Needed" means there is no default and the level says so when it is empty.

**Settings every working object has.**

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | yes or no | yes | An object that is off does nothing and cannot be used. It is still drawn |

**Actions every working object has:** `switch_on`, `switch_off`. Below, "common" means these two. **Reading every working object has:** `is_on`.

**Use.** The player can use an object that is on, within 130 cm, no more than 30 degrees from the middle of the view, with nothing solid between. When several qualify, the one nearest the middle of the view wins, then the nearest, then the lowest id. One button, one prompt. The 130 cm count from the upright line between the feet and the eyes, or a key on the floor would be out of reach. Of a box the point nearest the middle of the view counts. A box that holds the eye, such as a way out around the player, gives way to everything he looks at. Nothing can be used once the game has ended.

**Prompts.** An `exit` and a `trigger` have a `prompt` setting. The prompts of the other kinds are fixed words of the engine for now: a door alone has five, and another language is the work of the language files of 0.15.0.

**State, hash and save.** State lives in components of the `World`. Entities are made in the order of the ids, and each carries a component `placed` with its id. Each tick hashes the state, never the settings: the level has its own fingerprint in the recording. `World::save` writes the components as it does today.

**Sounds.** Each sound setting takes any sound file the project can load. Empty means no sound. A file that is missing or broken plays silence and is named in the warnings. Loudness is separate from volume: it is what the creature hears, so an object without a sound file can still give the player away.

**Models.** A model that is missing or broken shows the stand-in block, magenta and dark, at its place, and the object goes on working. It is named in the warnings. A model setting left empty draws nothing in the game.

**In the editor.** An object with a model shows it. Every working object also has an icon at its place, so an empty one can be found and clicked. A selected one shows its box, its reach and a line to each object that its functions name. Invisible things (triggers, checkpoints) show their box as an outline, never in the game.

**Wrong settings.** A value outside its range is refused with the object's name and id, the setting and what is accepted, as today. A setting that makes no sense but can be played is a warning, and the level still opens. The tables list only the messages a kind adds.

## The kinds

New kinds: `exit`, `door`, `key`, `note`, `sound`, `animated_mesh`, `trigger`, `creature`, `lamp_oil`. Changed kinds: `point_light`, `spot_light`, `save_place`, `checkpoint`. `area` stays what it is, a named box for rules of place such as "no creature here".

`lamp_oil` is not on the list in the verdict, but the cellar has flasks and cannot become placed objects without it. A button or switch is not a kind of its own: it is a trigger with a prompt, placed over a model.

`save_place` and `checkpoint` exist on `overnight/base` and gain settings here. The others are new.

### Exit

Where the player gets out.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 100, 100, 200 | The box of the way out |
| `leave_by` | `use`, `walking_in` | `use` | How the player leaves |
| `prompt` | text | climb out | Shown with `use` |
| `locked` | yes or no | no | A locked exit cannot be used until a function unlocks it |
| `locked_text` | text | It will not open. | Shown when tried while locked |
| `ending` | text | You are out. | Shown on the end screen |
| `leads_to` | a level file | none | The level behind it. Without one it wins the game |
| `arrives_at` | text | empty | Name or id of an `arrival` in that level. Empty: its `start` |
| `followed` | yes or no | yes | Whether a creature that comes along can follow the player this way |
| `sound` | sound file | none | Played on leaving |

| | |
| --- | --- |
| Each tick | With `walking_in`: looks whether the player's feet are inside the box |
| Events | `used`, `tried_locked` |
| Actions | `lock`, `unlock`, `leave`, common |
| Readings | `is_locked` |
| State | locked, on |
| Seen and heard | The end screen. The exit draws nothing: the hatch or ladder is a mesh the maker places |
| Creature | Ignores it |
| Editor | A green outline and a door-with-arrow icon |
| Messages | Warning when a level has working objects other than lights, save places and checkpoints but no exit and no function calls `win`: "This level cannot be won. Place an exit." With step 6, which reads the functions. Lights alone do not count, or every level from before would warn |

An exit wins the game, or leads to another level when `leads_to` names one. The other end is an `arrival`: a place and an arrow, with a `sound` for who comes through. See `levels.md`.

### Door

How a door opens and whether it needs a key are the maker's choice for each door. The engine has no rule of its own.

The place of a door is the middle of its doorway, on the floor. Its front is the side its forward arrow points to, and it swings away from the front. It may be turned around its upright axis; a tilt is refused.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | One leaf. Its origin is at the hinge, on the floor |
| `frame` | model file | none | The part that does not move, origin in the middle of the doorway |
| `leaves` | `left`, `right`, `both` | `left` | Which side the hinge is on, seen from the front. `both` is a double door |
| `width` | cm, 20 to 400 | 130 | Width of the opening |
| `height` | cm, 20 to 400 | 245 | Height of the opening |
| `opens_to` | degrees, 5 to 170 | 96 | How far it swings |
| `swing_time` | seconds, 0.05 to 60 | 0.67 | Time from shut to open |
| `starts_open` | yes or no | no | |
| `opens_by` | `hand`, `drag`, `events` | `hand` | `hand`: one press of Use opens or shuts it. `drag`: the player takes hold of it and moves it with the mouse, for a door of one leaf; a double door set to `drag` opens by a press. `events`: only a function or the creature moves it, such as a gate with a lever |
| `locked` | yes or no | no | |
| `key` | a key in this level | none | The key that unlocks it. None: no key is needed, and if it is locked only a function can unlock it. Several doors may name the same key |
| `opens_with` | name of an item | empty | An item in the pack that unlocks it. It works in every level, a `key` only in its own |
| `takes_it` | yes or no | no | Whether that item is gone from the pack after it |
| `locked_text` | text | It is locked. | Shown when tried without the key |
| `creature` | `opens`, `breaks`, `stops` | `opens` | `opens`: opens it when it is not locked, and stops at it when it is. `breaks`: also smashes it when locked. `stops`: never gets through while it is shut. Whether the default lets it open unlocked doors is open question 2 |
| `holds_for` | seconds, 0.5 to 600 | 8 | How long it stands against a creature that breaks it |
| `loudness` | percent, 0 to 100 | 80 | How loud opening and shutting is to the creature |
| `open_sound`, `shut_sound`, `locked_sound`, `unlock_sound`, `break_sound` | sound file | none | |

| | |
| --- | --- |
| Each tick | A moving leaf turns one step towards its goal. If the step would push into the player, a creature or a loose thing, it waits and tries again next tick. Somebody who leans on the side it turns away from does not hold it. A slow leaf moves a loose thing aside when there is room, and waits when there is none. The level itself does not stop it, or a frame that is a little too narrow would jam it. A quick door is checked every 2 degrees on its way, so it cannot jump over anybody. A wide leaf is checked more often still, so its tip never moves further than it is thick. Both leaves of a double door wait together. Use turns a door that waits back, or the player could be shut in with it for good |
| Events | `opened` (starts to open), `shut` (fully closed), `unlocked`, `tried_locked`, `broken` |
| Actions | `open`, `shut`, `toggle`, `lock`, `unlock`, common. `open` on a locked door does nothing and says so in `tickora_object_events`. `lock` on an open door locks it once it has shut |
| Readings | `is_open` (not fully shut), `is_locked`, `is_broken` |
| State | locked, goal, ticks of swing, whether it waits for something in the way, ticks it has been struck, broken, ticks until the locked sound may play again, who is shutting it |
| Solid | Each leaf is a box as wide and high as the opening asks and 6 cm thick, whatever the model looks like |
| Sounds | `open_sound` and its noise when it starts to open, `shut_sound` and its noise when it is fully shut |
| Seen and heard | The leaf swings, slow at both ends. A locked try plays its sound at most twice a second |
| Prompt | "open the door", "shut the door", "unlock the door" when the player has the key or carries the item of `opens_with`, "locked" when not. None with `events` |
| Using it with the key | With the key in the pocket the first use unlocks and opens in one go. The player picks nothing from a list |
| Creature | Opens it on its way, with the noise. When it strikes a door, each blow is a noise of 100 percent, once a second. A function on `opened` or `broken` gets the creature as `who`. A door that breaks is gone and never comes back |
| Without a model | The stand-in fills `width` and `height`, so the way is still blocked |
| Editor | The leaf where it starts, and an arc on the floor for the swing. An open lock or a shut lock beside the icon |
| Messages | "locked, but it has no key and no function unlocks it, so nobody can open it" (warning). "has a key but is not locked" (warning). "its key is \"key-x7mp\", which is not in this level". "its key is \"note-42aa\", which is a note; a door takes a key". "swings over all the room on one side, so a creature shut in there has no place to stand while it opens, and breaks it" (warning, when the level has a creature that can get there) |

The creature stops at a locked door unless that door is set to `breaks`. When it can see over the door, it comes up to it and reaches over: a player within `catches_at` of it is caught (Felipe's answer, `tile_to_reach_over_a_door` in `creature.rs`). A creature whose way ends at such a door searches there and prowls on, as `Stalker` does today when its target is cut off.

A door that opens by a press moves on a set path and is solid. With `drag` it hangs on a real hinge: `docs/design/physics.md`, "As built: the hand". The other settings, events and state names are the same.

### Key

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | |
| `label` | text | the object's name | "cellar key", used in the prompt |
| `used_up` | yes or no | no | Gone after it has unlocked one door |
| `sound` | sound file | none | On taking it |
| `loudness` | percent, 0 to 100 | 5 | |

| | |
| --- | --- |
| Each tick | Nothing |
| Events | `taken`, `used` (it unlocked a door) |
| Actions | `take` (gives it to the player from anywhere), common |
| Readings | `is_carried`, `is_taken` (carried or used up) |
| State | `lying`, `carried` or `gone` |
| Seen and heard | It leaves the world. A line of text, "You have the cellar key", for 4 seconds like every other |
| Prompt | "take the cellar key" |
| Creature | Hears it being taken, never touches it |
| Reach | A box of 10 cm at its place, whatever the model looks like |
| Switched off | It cannot be taken, and one that is carried unlocks nothing |
| Without a model | The stand-in, 10 cm wide, so it can still be taken |
| Editor | Key icon. The Details panel lists the doors that name it |
| Messages | "no door uses this key" (warning) |

When physics makes it a loose thing, it returns to its first place if it is lost, as `physics.md` rules for anything needed to finish.

### Note

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | |
| `title` | text | the object's name | |
| `text` | lines of text | needed | Up to 4,000 letters |
| `voice` | sound file | none | Read aloud while it is open |
| `sound` | sound file | none | The paper |
| `stays` | yes or no | yes | Whether it is still there after reading |

| | |
| --- | --- |
| Each tick | Nothing |
| Events | `read` (opened), `closed` |
| Actions | `show`, common |
| Readings | `is_read` |
| State | read or not, gone or not. A note that does not stay is gone when it opens; `show` still opens it. Which note is open is the part `open_note`, because the crate does not know the player's entity |
| Several | One is open at a time. Another that is shown closes the first; with `stops` the functions wait, so notes shown by two functions follow each other |
| At the end of the game | An ending closes the note without `closed`, and none opens after it |
| Seen and heard | A sheet of paper over a dimmed picture, title and text, scrolled with the wheel or the arrow keys. Use closes it |
| While open | The project decides, see below |
| Prompt | "read the letter" |
| Creature | Does not notice it |
| Without a model | The stand-in, 20 cm wide. That is also the box that Use reaches |
| Editor | Page icon. The text is a large box in the Details panel |
| Messages | "its text is longer than 4,000 letters" (refused) |

`tickora.json` gets one more member, read like `saving`:

| `"reading"` | While a note is open |
| --- | --- |
| `"stops"` | Creature, doors, lamps, waiting functions and physics stand still. Ticks go on being counted and hashed, so recordings hold. A function on `read` runs once the note is closed |
| `"goes_on"` | Everything goes on. The player stands still. Being caught closes the note. A function on `read` runs in the next tick |

Every test of a note runs both ways. Which of the two holds when the member is missing is open question 5.

The inventory and journal of 0.13.0 collect every note that was read, from the same state.

### Sound

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `sound` | sound file | needed | |
| `volume` | percent, 0 to 200 | 100 | |
| `reach` | cm, 0 to 100,000 | 1,000 | Where it can no longer be heard. 0 is the same everywhere |
| `loop` | yes or no | no | |
| `starts_playing` | yes or no | no | |
| `subtitle` | text | empty | What the player reads while it plays, within its reach. A loop is read for its first 5 seconds |
| `speech` | yes or no | yes | Off is a sound: its text is shown only to a player who asks for it in Settings |
| `loudness` | percent, 0 to 100 | 0 | Above 0 the creature hears it, at the start and once a second while it plays |

| | |
| --- | --- |
| Each tick | Counts how long it has played |
| Events | `started`, `finished` (never for a loop) |
| Actions | `play` (from the start), `stop`, common |
| Readings | `is_playing` |
| State | playing or not, ticks played. One that is switched off is silent, stands still, and goes on from there |
| `started` | Comes with the first tick that it is heard, with nobody as `who`. Played and stopped in one function, it raises nothing |
| Creature | Goes to look when it hears one. This is how a maker lures it |
| With a missing file | Silence. It counts as 1 second long, so `finished` still happens |
| Editor | Speaker icon and a ring for the reach. A play button in the Details panel |
| Messages | "loops, so \"finished\" never happens, but \"next_song\" waits for it" (warning) |

Its length comes from the file in whole ticks, rounded up. It plays for exactly that many, and `finished` comes in the tick after the last. Played again or stopped in that very tick, it has still finished, so a function that plays it anew every time it is over hears of each end. The game reads the files and hands the lengths over when it opens the level (`Setup::sound_ticks`), so the crate itself decodes no sound. Changing the file can change how an old recording plays, as changing a model's collision does.

A creature hears the loudest noise of a tick, whether the player made it, a door, a key or a sound object (`Heard::loudest` in `crates/tickora-play/src/stalker.rs`). The stalker of the starter and of the mine still hears only what the player makes.

### Animated mesh

A model that moves with the animations in its file: bones, or whole parts that slide and turn. After the props of HPL2, where any entity plays the animations of its model.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `mesh` | model file | needed | |
| `scale` | number, 0.01 to 1,000 | 1 | |
| `starts_playing` | yes or no | yes | The first animation plays from the start. If not, its moment at `starts_at` is shown |
| `starts_at` | seconds | 0 | How far into the first animation it begins |
| `starts_anywhere` | yes or no | yes | A loop that plays from the start begins at a moment of its own, so that two of the same do not move in step |
| `fade` | seconds, 0 to 10 | 0.3 | Time in which one animation goes over into the next |
| `animation` | text | empty | Name in the file. Empty is the first there |
| `loop` | yes or no | yes | |
| `speed` | percent, 1 to 1,000 | 100 | |
| `mark` | seconds | 0 | A moment that is told, counted from the start of the animation. 0 is none |
| `animation_2`, `animation_3` | text | empty | Two more animations |
| `loop_2`, `loop_3` | yes or no | no | |
| `speed_2`, `speed_3` | percent, 1 to 1,000 | 100 | |
| `mark_2`, `mark_3` | seconds | 0 | |

| | |
| --- | --- |
| Each tick | Moves the animation on by its speed, and the fade |
| Events | `finished`, `finished_2`, `finished_3` (never for a loop), `marked`, `marked_2`, `marked_3` |
| Actions | `play`, `play_2`, `play_3` (from the start), `stop`, common |
| Readings | `is_playing`, `is_playing_2`, `is_playing_3` |
| State | For the animation that plays and for each that still fades out: which one, how far in ticks, its share of the pose, whether it runs. At most four. Fixed point |
| Playing what plays already | Changes nothing, so a loop is not thrown back to its start |
| At its end, or stopped | Keeps the pose it has |
| Switched off | Stands still, and goes on from there |
| While a note stops the world | Stands still |
| Creature, player | Walk through it. A door or an invisible solid mesh stops them |
| Without a model, or with an unknown animation | The stand-in, or the pose of the file. The animation counts as 1 second, so `finished` still happens |
| Editor | The model in the pose it begins with; it moves while playing |
| Messages | "has no animation \"wave\"; it has \"walk\", \"stand\"", "has no animation, so it stands still", "its \"mark\" is at 4 seconds, but the animation ends after 1.20" (warnings). A `mesh` whose file has animations is told too |

The pose is worked out for the picture and never hashed. The length comes from the file in whole ticks, and the game hands it over when it opens the level (`Setup::animation_ticks`), as it does for sounds. The state is there only in a level that has such an object, so the hashes and saves of others stay as they were.

| HPL2 and Amnesia | Here |
| --- | --- |
| `PlayPropAnimation(prop, animation, fade, loop, callback)` in `LuxScriptHandler.cpp` | `play`, `play_2`, `play_3`. Actions take no values, so names, loop and fade are settings, and the callback is the event `finished` |
| `iLuxProp::UpdateAnimation` in `LuxProp.cpp` calls back only for an animation that does not loop | The same |
| `cMeshEntity::PlayFadeTo` in `MeshEntity.cpp` fades every active animation out while the new one fades in | The same, with the last four |
| `cAnimationEvent` in `MeshEntity.cpp` fires when the time passes it, and plays a sound | One marked moment for each animation, told as an event, which can play a sound or do anything else |
| `RandomizeAnimationStart` in `LuxProp.cpp`, on by default, begins the first animation at a random moment | `starts_anywhere`, on by default. The moment comes from the id of the object and not from chance, so it is the same in every game and in the editor |

### Trigger

A box nobody sees that notices things.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 200, 200, 200 | The box may be turned around its upright axis. A tilt is refused |
| `who` | `player`, `creature`, `anyone` | `player` | Who counts for entering and leaving |
| `look_distance` | cm, 0 to 10,000 | 0 | Above 0: also notices being looked at from this near |
| `look_time` | seconds, 0 to 60 | 0.3 | How long the look has to last |
| `prompt` | text | empty | Not empty: the player can use it, and this is the text |
| `message` | text | empty | Shown for 4 seconds when the player enters or uses it |

| | |
| --- | --- |
| Each tick | Looks whose feet are inside, and whether the middle of the view meets the box with nothing solid before it |
| Events | `entered` (first one in), `left` (last one out), `looked_at`, `used` |
| Actions | common |
| Readings | `is_occupied` |
| State | who is inside, ticks looked at, whether this look has been told |
| Starting inside | Counts as entering, on the first tick |
| After loading a save | Who was inside is saved, so nothing happens twice |
| `looked_at` | Once for each look. Looking away and back tells it again |
| Seen and heard | Only the message |
| Editor | Yellow outline, target icon |
| Messages | "runs no function and has no message, so it does nothing" (warning). "waits for a creature, but this level has none" (warning) |

### Echo zone

A box in which sounds with a place echo while the player's ears are in it. `docs/design/echo-music.md` says how it sounds and what it costs.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 600, 600, 300 | The box may be turned in every direction |
| `ring` | seconds, 0.1 to 20 | 1.5 | How long a clap takes to fall by 60 decibels |
| `dullness` | percent, 0 to 100 | 30 | How much faster the high tones fade |
| `amount` | percent, 0 to 400 | 35 | How loud the echo is beside the sound. 0 is a room without one |
| `delay` | seconds, 0 to 0.1 | 0.01 | Time until the echo begins |
| `fade` | seconds, 0 to 60 | 1 | Time to change to this echo, and to none on the way out |
| `priority` | whole number, 0 to 100 | 0 | Where zones overlap the higher one counts, and of two alike the smaller box |

| | |
| --- | --- |
| Each tick | Nothing. The mixer asks which zone the ears are in |
| Events | none |
| Actions | common |
| Readings | common |
| State | on or off |
| Creature | Hears nothing of it |
| Editor | Outline with the triggers, an icon with waves |

### Particles

Small things in the air that are only seen. `docs/design/particles.md` says how they are drawn and what they cost. `dust`, `smoke`, `steam`, `sparks`, `drips` and `embers` are the same kind with other defaults.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `enabled` | yes or no | yes | Whether it gives them off at the start. When it is switched off, those in the air live on |
| `size` | width, depth, height in cm | 100, 100, 100 | The box they are born in; it may be turned |
| `amount` | 0 to 512 | 50 | How many are in the air at once. 0 leaves only the bursts |
| `burst` | 0 to 512 | 20 | How many the action `burst` throws at once |
| `life` | seconds, 0.1 to 60 | 4 | How long one is in the air |
| `pause` | seconds, 0 to 600 | 0 | How long until another takes its place |
| `uneven` | percent, 0 to 100 | 30 | How much they differ in life, speed and width |
| `seed` | whole number | 0 | Another number gives another cloud |
| `direction` | ahead, right, up | 0, 0, 1 | Where they fly, turned with the object |
| `speed` | cm a second, 0 to 5,000 | 10 | How fast they start |
| `spread` | degrees, 0 to 180 | 20 | Farthest angle to the direction. 180 is every way |
| `gravity` | percent, -200 to 200 | 0 | 100 falls as a stone, below 0 rises |
| `drag` | 0 to 50 | 0 | How much the air slows them |
| `wind` | cm a second along x, y, z | 0, 0, 0 | Carries all of them, not turned with the object |
| `sway` | cm, 0 to 1,000 | 0 | How far they wander to and fro |
| `spin` | degrees a second, 0 to 3,600 | 0 | How fast they turn, one way or the other |
| `look` | `speck` or `puff` | speck | Round, or with holes as smoke |
| `width` | cm, 0.01 to 1,000 | 1 | Width at birth |
| `width_at_end` | cm, 0.01 to 1,000 | 1 | Width at the end |
| `stretch` | seconds, 0 to 1 | 0 | A streak as long as its way in this time |
| `color` | colour | 1, 1, 1 | Colour at birth |
| `color_at_end` | colour | 1, 1, 1 | Colour at the end |
| `catches_light` | yes or no | yes | Lit by lamps and lantern, with their shadows |
| `glow` | 0 to 1,000 | 0 | Own light at birth |
| `glow_at_end` | 0 to 1,000 | 0 | Own light at the end |
| `opacity` | percent, 0 to 100 | 100 | How much of it is seen |
| `hides` | percent, 0 to 100 | 0 | How much it covers what is behind. 0 only adds light |
| `fades_in` | percent, 0 to 100 | 10 | Share of its life in which it comes into sight |
| `fades_out` | percent, 0 to 100 | 30 | Share of its life in which it goes |
| `soft` | cm, 0 to 500 | 5 | How near to a surface it fades |
| `seen_to` | cm, 50 to 20,000 | 3000 | Beyond this none is drawn |

| | |
| --- | --- |
| Each tick | One clock for the air of the level. No single particle is moved |
| Events | none |
| Actions | common, and `burst`, which also works while it is off |
| Readings | common |
| State | on or off. When it was switched and when it burst is saved, never hashed |
| Creature | Sees and hears nothing of it |
| Editor | Outline with the triggers. The picture shows the air at one moment; it moves in Play |

### Hiding spot

A place to hide in. `docs/design/hiding.md` says what a creature knows of a player who hides, and where each number comes from.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 80, 80, 200 | The place itself, turned around its upright axis alone. Its arrow points to where he looks out. As large as the furniture, or he cannot point at it |
| `eyes` | ahead, aside, up in cm | 0, 0, 60 | Where the camera is, from the middle of the box |
| `looks_around` | degrees, 0 to 180 | 60 | How far he may turn to each side of the arrow |
| `looks_up` | degrees, 0 to 90 | 30 | How far he may look up and down |
| `lets_out` | percent, 0 to 100 | 30 | How much of the noise he makes inside is heard outside |
| `breath` | percent, 0 to 100 | 4 | How loud his breath is outside, every 3 seconds. 4 is heard from 72 cm by a creature with the usual ears |
| `looked_into` | percent, 0 to 100 | 25 | The chance that a creature which lost him looks in here |
| `looked_into_within` | cm, 0 to 100,000 | 800 | Only a creature that lost him this near may look in |
| `seen_within` | seconds, 0 to 60 | 3 | A creature that hunts and saw him this short a time before he was hidden knows he is here |
| `prompt` | text | hide | Shown with `use` |
| `enter_sound`, `leave_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 0 | How loud going in and out is to the creature |

| | |
| --- | --- |
| Use | Hides him. Use again, or walking, brings him out. The prompt inside is "come out" |
| Events | `entered`, `left` (he came out by himself), `looked_into` (a creature looked in, whether he was there or not), `pulled_out` (it found him, and has caught him) |
| Actions | `let_out`, common. Switching it off lets him out too |
| Readings | `is_occupied` |
| State | While he hides: which spot, how long, how far in, whether he comes out. Each creature: how long ago it saw him, whether it knows, where it goes to look |
| Editor | Outline with the triggers, an icon of a crossed eye |

### No-go area

A box that no creature walks into, not even while it hunts.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 200, 200, 200 | The box, turned around its upright axis alone. Creatures keep 40 cm away from it |
| `lets_in` | id of a creature | none | The one creature that may walk in |

| | |
| --- | --- |
| Each tick | Its points are closed, as those of a shut door. A creature inside walks to the nearest place outside |
| Actions, readings | common |
| State | on or off |
| Editor | Outline with the triggers, an icon of a no entry sign |
| Messages | "stands in a no-go area with no way out, so it never moves", "has nowhere to walk: the no-go areas close every way", "cuts off every way from the creature to where the player starts" (warnings) |

### Path node

A point on the round of a creature. The creature names the first one in `path`.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `next` | id of a path node | none | The node after this one. Empty goes back to the first |
| `waits` | seconds, 0 to 600 | 1.5 | How long the creature stands here and looks around |

| | |
| --- | --- |
| Actions, readings | common. A node that is off, or that the creature cannot reach, is passed over |
| State | on or off. Each creature: the node it goes to |
| Editor | An icon of footprints |
| Messages | "is a path node that the creature on this path cannot reach" (warning) |

### Lights with a state

`point_light` and `spot_light` keep all their settings and gain these.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `lit` | yes or no | yes | |
| `fade` | seconds, 0 to 60 | 0 | Time to come on or go out |
| `flicker` | percent, 0 to 100 | 0 | How much it wavers. Only seen, never felt by the creature |
| `model` | model file | none | The lamp itself, origin where the light is |
| `glow` | model file | none | Drawn bright, only while lit |
| `hangs` | yes or no | no | It hangs on a wire. Without a model of its own the game draws its bulb there. Only seen |
| `wire_length` | cm, 10 to 1,000 | 84 | How far the wire goes up from the light. A wire that is longer than the way to the ceiling ends out of sight above it |
| `by_hand` | `nobody`, `light_it`, `both` | `nobody` | What the player may do. `light_it` is what Amnesia does |
| `light_sound`, `out_sound` | sound file | none | |
| `goes_out_in_water` | yes or no | no | It goes out when [water](#water) covers its place, and cannot be lit there |

| | |
| --- | --- |
| Each tick | Moves the fade |
| Events | `lit`, `put_out` |
| Actions | `light`, `put_out`, `toggle`, common |
| Readings | `is_lit` |
| State | lit or not, ticks of fade. The fade also ends while the lamp is switched off as an object |
| Prompt | "light the lamp", "put out the lamp" |
| Reach | A box of 20 cm at its place |
| Who stands in its light | A lit lamp lights the player when his eyes or the middle of his body are within `attenuation_radius`, inside the cone of a `spot_light`, with nothing solid between. A light with an `intensity` of 0 lights nobody |
| Creature | A player standing in the light of a lit lamp is seen from far, as in the cellar now. A light out does not count |
| Editor | As now. A light that starts out shows a crossed icon, and its light is off in the view |

**A lamp that hangs.** `hangs` and `wire_length` are only seen: nothing of them is state, so no hash and no recording changes. The starter draws them, in `templates/starter/src/hanging.rs`, in the game and in the view of the editor:

| Its `model` | What is drawn |
| --- | --- |
| None | The bulb of the starter under its shade, with its glow. On a `spot_light` it wavers slowly by `flicker`, as the bulbs of the cellar always did |
| `meshes/things/hanging_lamp.glb` | That model, upright, its own wire made as long as `wire_length` |
| Any other | The model as it is turned, and a bare wire from the light upwards |

Until now the starter hung a bulb from every `spot_light` without a model that points straight down. Now nothing hangs that was not told to. The cellar that comes with the engine has the settings and looks the same. The format of a level has no step that changes old files, so an older level is told: a warning on such a light says to tick `hangs` and to set `flicker` to 45.

It does not swing when something pushes it. A lamp has no body, and one that moves would move its light, which decides whom a creature sees; that is state of its own and a step of its own.

The brightness that is drawn is worked out for the picture and never hashed. Whether the lamp is lit, and its reach in centimetres, are fixed numbers, and only those reach the creature. `enabled` and `lit` are not the same: a lamp that is switched off as an object keeps its light as it is and ignores the player.

### Creature

The hunter of the starter, with its numbers as settings. ADR 0012 asks for a ready-made hunter; this is its placed form.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `asleep` | yes or no | no | Stands still, sees and hears nothing until woken |
| `prowl_speed` | cm a second, 0 to 2,000 | 132 | |
| `search_speed` | cm a second, 0 to 2,000 | 240 | Going to look at a noise. The player walks at 240 |
| `hunt_speed` | cm a second, 0 to 2,000 | 390 | The player runs at 480 |
| `hears_to` | cm, 0 to 100,000 | 1,800 | The loudest noise from this far |
| `sees_lit_to` | cm, 0 to 100,000 | 1,400 | A player in the light |
| `sees_dark_to` | cm, 0 to 100,000 | 220 | A player in the dark |
| `sees_wide` | degrees, 10 to 180 | 120 | |
| `gives_up_after` | seconds, 0 to 600 | 4 | Searching before it prowls again |
| `comes_along` | text | empty | A name. Creatures of one name in different levels are one creature, which follows the player through the door while it hunts him |
| `comes_after` | seconds, 0.5 to 60 | 3 | The least time between his arrival and its own |
| `catches_at` | cm, 20 to 500 | 95 | |
| `catch_ends` | yes or no | yes | Whether the game is lost when it catches the player. If not, only the event `caught` happens, and a function says what follows |
| `ending` | text | It found you. | |
| `alert_sound`, `breath_sound`, `caught_sound` | sound file | none | |
| `step_sound`, `step_sound_2`, `step_sound_3` | sound file | none | One at random each step |
| `mind` | `simple` or `hunter` | `simple` | Which mind it has. `simple` hunts what it sees and stands a while where it lost the player. `hunter` notices by degrees, combs and moves on, after its tree; see `placed-hunter.md`. The rows from here to `tree` are the hunter's |
| `notices_after` | seconds, 0 to 60 | 0.5 | How long the hunter has to see the player before it hunts him |
| `notices_at_once_within` | cm, 0 to 100,000 | 500 | Nearer than this it needs no time |
| `hunts_noise_within` | cm, 0 to 100,000 | 0 | A noise nearer than this makes it hunt at once. 0 is never |
| `when_lost` | `combs`, `looks_around` or `leaves` | `combs` | Where it lost the player: it looks around and then searches places nearby, or only looks around, or walks far away |
| `combs_places` | whole number, 0 to 20 | 3 | Places nearby that it searches |
| `combs_within` | cm, 0 to 100,000 | 1,800 | How far from where it lost him those places lie |
| `listens_for` | seconds, 0 to 60 | 1.5 | Standing and listening at each of them |
| `moves_on_after` | seconds, 0 to 3,600 | 30 | Staying around one place before it walks far away. 0 is for ever |
| `tree` | tree file | none | The hunter's tree as text, `assets/trees/hunter.tree` to copy. Empty is the ready-made one |
| `model` | model file | none | A model that moves, drawn where the creature is. Empty leaves its look to the game |
| `scale` | 0.01 to 1,000 | 1 | Size of the model |
| `still_animation`, `prowl_animation`, `search_animation`, `hunt_animation` | text | empty | Names of animations in the model: standing, walking around, going to look and searching, hunting. Empty is none |
| `path` | id of a path node | none | The first node of its round. Empty lets it walk around where it likes |
| `keeps_to_path` | percent, 0 to 100 | 100 | How often its next walk is to the path and not to a place of its own choice |

| | |
| --- | --- |
| Each tick | Hears, sees, chooses, walks, catches |
| Events | `noticed` (begins to hunt), `lost`, `caught`, `woke` |
| Actions | `wake`, `sleep`, common. A creature that is off is not in the world: not drawn, not solid, catches nobody |
| Readings | `is_awake`, `is_hunting` |
| State | place, facing, steps, asleep, what it is doing, where it is going, ticks waited, ticks that something held it up, the doors and points it leaves alone, how far it walked without getting on, its random numbers. A hunter also: how sure it is that it sees the player, places left to comb, where it lost him, how long it has stayed around one place |
| Seen and heard | The creature. On `caught` the game is lost, or goes back to the last save |
| Several | Each decides in the order of the ids. They ignore each other's noises: a noise that a creature made, a door it opened or struck included, calls no creature. They walk through each other |
| At a door | It stops where the leaf cannot reach it, opens it, and goes on when it stands open. In the way of the leaf, it steps aside first; with no room for that it breaks the door, whatever `creature` says. Held up by something in the doorway for as long as `gives_up_after`, it searches there and leaves that door alone for 10 seconds and until it has arrived somewhere |
| At a loose thing | It does not push it. Held up as long as at a door, it leaves the blocked points alone in the same way and takes another way or goes elsewhere |
| Touching a door or a loose thing | It walks out to the nearest free place on its own side |
| Solid | A door waits for it. The player does not bump into it |
| Its look | With `model`, that model, with the animation of what it does: a walk keeps time with its steps, and standing loops. One animation changes into the next at once. Without it the starter draws its own creature |
| Editor | A figure of its size, a fan for what it sees and a ring for what it hears |
| Messages | "stands where it cannot walk, so it never moves" (warning). "is slower than a walking player and will not catch anyone" (warning, when `hunt_speed` is under 240). "stands in a shut door with no room beside it, so it does not move until that opens" (warning) |

It finds its way on points, never on letters. As built in step 14:

- The points start from each placed creature and are found once, when the level opens (`Objects::place_creatures`). Creatures that can reach each other share them.
- They are found with every door standing open. So a door whose open leaf stands in front of another doorway closes that one, and a door that opens too little to pass leads nowhere.
- Each door knows the points that its shut leaf covers (`Gates` in `crates/tickora-play/src/nav.rs`) and the points its leaf sweeps over. The points of a door are closed while no creature may open or break it: locked, set to `stops` and shut, or switched off and not open.
- A door that is broken or open closes nothing.

What stays for `physics.md` step 33 is points kept in a file.

#### Floors above each other

A creature uses every floor it can walk to: a house with stairs, a bridge and the ground under it. A square of 40 cm holds one point for each floor, and `Tile` has a third number, `floor`, counted from the lowest point of its square. It names a point and says nothing about storeys: a landing with nothing under it is 0.

- **Apart** means 160 cm or more in height, the height of a standing person less the highest step (`CharacterTuning::floors_apart`). Nothing that can be stood on lies closer above something else that can. Nearer points of neighbouring squares are joined, and the search has tried that step both ways; farther ones never are.
- **Walking.** A straight line to a point ahead counts only when it ends on that point's floor. So nobody walks under a goal and takes it for reached.
- **Sight and hearing.** The level blocks sight as before. How far off a player or a noise is counts the height when it is on another floor, so a noise on the floor above is not beside the creature.
- **Staying and searching.** For places on another floor the way on foot counts. It searches upstairs only when the stairs are near.
- **Doors and no-go areas** close points by their own height, so each acts on its own floor.

| Others | How they do it | Taken |
| --- | --- | --- |
| HPL2 and Amnesia (`AINodeGenerator.cpp`, `AINodeContainer.cpp`, `AStar.cpp`, `LuxEnemyPathfinder.cpp`) | A ray from top to bottom every grid step leaves a node on each floor it goes through. A flat grid only finds the nodes near a place; each cell has a list of them. Nodes are joined when they differ little in height (0.41 m for an enemy of Amnesia) and the way is free. Distances count the height | A list for each square, joining by height and a free way, distances with height |
| Recast (`rcCompactHeightfield`) | Each column names its first span and their number. Each span keeps four neighbours, each with its layer, joined when the step is low enough and there is room to stand | This very layout: `first_of_column` and four neighbours for each point in `nav.rs` |
| Detour (`findNearestPoly`) | Above or below a polygon, only a height beyond the step counts as distance | The nearest floor in height is chosen first in each square |
| Crates: `rerecast`, `landmass`, `polyanya` | Navigation meshes | None. They would be a new library and a second kind of map, and creatures, doors, no-go areas and saves here all work on points |

Saves and recorded games: the lowest floor is written and hashed as before there were floors, so an old save reads and a level with one floor keeps its hashes. In a level where a creature can now walk to a second floor, it goes other ways than before: an old save loads and goes on from there, but a recording of it does not play the same. So it is too where a floor ends at a drop of 160 cm or more, because its edge has points now.

One limit stays: where a stair or a ramp is open at its side, the squares at its edge may have no points, as next to any ledge. Make it at least 120 cm wide.

| Points, on one floor | Search for them | Map built | First way | Ten steps of a known way | Tick of a simple creature | Tick of a hunter |
| --- | --- | --- | --- | --- | --- | --- |
| 918, before | 55 ms | 0.16 ms | 31 µs, 49 steps | 1.5 µs | 56 µs | 57 µs |
| 918, now | 42 ms | 0.53 ms | 41 µs | 1.9 µs | 30 µs | 26 µs |
| 8,667, before | 584 ms | 1.3 ms | 279 µs, 933 steps | 0.9 µs | 62 µs | 114 µs |
| 8,667, now | 701 ms | 3.4 ms | 435 µs | 1.1 µs | 38 µs | 39 µs |
| 33,337, before | 2,343 ms | 7.3 ms | 2.3 ms, 3,861 steps | 1.8 µs | 54 µs | 384 µs |
| 33,337, now | 1,861 ms | 13.3 ms | 1.6 ms | 1.0 µs | 36 µs | 40 µs |

One run of each on a computer that did other work too, so differences under a third say little. The map takes two to three times as long to build, once as a level opens, which is under 1% of the search before it. A hunter no longer floods the whole map every tick. `cargo test --release -p tickora-objects --test way_cost -- --ignored --nocapture` measures it again.

`crates/tickora-objects/tests/two_floors.rs` has a house and a bridge with both minds; `templates/starter/tests/two_floors.rs` and `scenarios/two_floors.json` play the level `two_floors`.

### Item

A thing for the pack: a fuse, a crowbar, a piece of cloth. What it is stands in its own file, `items/<name>.item.json`; see `levels.md`, "Items".

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `item` | name of an item | empty | Its file in `items/`, without folder and ending |
| `count` | 1 to 99 | 1 | How many lie here |
| `model` | model file | none | How it looks here |

What fits is taken and the rest stays. The pack goes with the player into every level. There is no picture of the pack yet, and nothing in it can be used by hand, combined or dropped in the game; a door that `opens_with` it finds it by itself.

### Loose thing

A crate, a brick, a bottle. It falls, tumbles and comes to rest, and the player picks it up, turns it, throws it or drags it. `docs/design/physics.md` says how.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | Origin in the middle of its underside |
| `shape` | `box`, `barrel`, `ball` | `box` | Its simple outline, which is what falls and rolls |
| `size` | three lengths, cm | 30, 30, 30 | Full size of the outline: depth, width, height |
| `weight` | kilograms, 0.05 to 1,000 | 5 | Up to 35 it is carried, above that dragged |
| `physical_material` | `default`, `wood`, `stone`, `metal`, `flesh` | `default` | Grip, bounce and how loud it lands |
| `can_be_held` | yes or no | yes | |
| `hit_sound` | sound file | none | When it strikes something, louder the harder it does |
| `hard_hit_sound` | sound file | none | In its place for a hard blow |
| `loudness` | percent, 0 to 100 | 100 | To the creature, beside what weight, speed and material give |
| `fixed` | yes or no | no | It stays where it is until it breaks, like a board across a doorway |
| `breaks` | yes or no | no | Whether it can break. Without it nothing below counts |
| `breaks_at` | 0 to 10,000 | 10 | A harder blow breaks it: kilograms times metres a second. 0 is never by a blow |
| `break_sound` | sound file | none | |
| `break_loudness` | percent, 0 to 100 | 100 | How far the breaking is heard, as a share of how far a creature hears |
| `creature_breaks` | yes or no | no | Whether a creature breaks it when it stands in its way |
| `holds_for` | seconds, 0.5 to 600 | 8 | How long it stands against that creature |
| `leaves` | `nothing`, `broken`, `pieces` | `nothing` | |
| `broken_model` | model file | none | For `broken`; its origin as in the whole model |
| `piece_model` | model file | none | For `pieces`; its origin in the middle of its underside |
| `piece_model_2` | model file | none | A second look |
| `piece_model_3` | model file | none | A third |
| `pieces` | 1 to 12 | 6 | A level keeps 64; the oldest go first |
| `piece_size` | three lengths, cm, 1 to 200 | 8, 8, 3 | |
| `pieces_fly` | cm a second, 0 to 2,000 | 300 | How fast they fly apart |
| `moves_for` | seconds, 0.5 to 60 | 6 | After this what is left lies still for good |
| `contains` | name of an item | empty | Lies on the floor when it breaks |

`docs/design/breaking.md` has the rules of breaking and where its numbers come from.

### Drawer

It slides out along its forward arrow. What lies in it moves along.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | Origin in the middle of its underside |
| `size` | three lengths, cm | 50, 45, 16 | Full size of the open box: depth, width, height |
| `opens_to` | cm, 1 to 300 | 35 | How far it slides out |
| `weight` | kilograms | 4 | |
| `starts_open` | yes or no | no | |
| `open_sound` | sound file | none | |
| `shut_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 40 | Opened or shut hard; gently is a fifth of it |

### Lid

It turns around the edge its place lies on and falls shut when it is let go before it stands upright.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | Origin in the middle of the edge with the hinge |
| `size` | three lengths, cm | 50, 80, 4 | Full size: depth from the hinge, width, thickness |
| `opens_to` | degrees, 5 to 170 | 100 | Past 90 it stays open |
| `weight` | kilograms | 6 | |
| `starts_open` | yes or no | no | |
| `open_sound` | sound file | none | |
| `shut_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 40 | Opened or shut hard; gently is a fifth of it |

### Ladder

It stands at the foot of a wall with its arrow towards the wall. The player takes hold with the key of use, from below or from above, climbs with the keys of walking, and lets go with the key of use. Prompt "climb".

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | none | Origin at the foot of the wall |
| `width` | cm, 20 to 1,000 | 60 | Where he can take hold |
| `height` | cm, 40 to 5,000 | 250 | From the foot to the floor above |
| `sound` | sound file | none | When he takes hold |
| `rung_sound` | sound file | none | At every rung, 35 cm apart |
| `loudness` | percent, 0 to 100 | 10 | Taking hold and each rung |

`let_go` comes when he leaves it before the top, also at its foot. What he holds in the hand is let go first.

### Ledge

A marked edge the player pulls himself up to. Placed as a ladder is. It has no model of its own unless it is given one; the editor draws its box with *Areas and triggers*.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | none | |
| `width` | cm, 20 to 1,000 | 80 | |
| `height` | cm, 40 to 5,000 | 150 | From the foot to the floor above |
| `depth` | cm, 30 to 300 | 45 | How far behind the edge he comes to stand |
| `sound` | sound file | none | When he takes hold |
| `loudness` | percent, 0 to 100 | 10 | |

### Lift

A platform between its place and a second one. It carries the player and loose things, and stops while the player is in its way.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | Origin in the middle of its underside |
| `size` | three lengths, cm | 160, 160, 10 | Full size: depth, width, thickness |
| `moves` | three lengths, cm | 0, 0, 250 | Along its arrow, to the right, up |
| `called_by` | `hand`, `events` | `hand` | `hand`: a press on the platform starts it. A wheel that drives it comes before both |
| `speed` | cm a second, 5 to 1,000 | 80 | |
| `gain` | cm a second in each second, 5 to 10,000 | 100 | |
| `starts_up` | yes or no | no | At its far end at the start |
| `start_sound` | sound file | none | |
| `moving_sound` | sound file | none | Goes on while it moves |
| `stop_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 40 | Setting off and arriving |

### Lever

A handle that goes down towards its front. The player holds it and moves the mouse, as for a drawer.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | The handle standing up, origin where it turns |
| `frame` | model file | none | The part that does not move |
| `size` | three lengths, cm | 8, 12, 40 | Where the hand takes hold: depth, width, length |
| `turns_by` | degrees, 5 to 170 | 80 | |
| `starts_pulled` | yes or no | no | |
| `springs_back` | yes or no | no | Goes back when it is let go. If not, it goes to the nearer end |
| `sticks` | yes or no | no | Locks itself once it was pulled |
| `locked` | yes or no | no | |
| `locked_text` | text | `It will not move.` | |
| `pull_sound` | sound file | none | |
| `back_sound` | sound file | none | |
| `locked_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 30 | When it reaches an end |

### Wheel

A wheel or valve. The player holds it and moves the mouse in circles, against the clock to open. It can hold a door, a lift, water or a rope: half open is half way.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | Origin in its middle, front along its arrow |
| `frame` | model file | none | |
| `size` | three lengths, cm | 10, 40, 40 | Where the hand takes hold: depth, width, height |
| `turns` | whole turns, 0.25 to 50 | 3 | From fully shut to fully open |
| `starts_at` | percent, 0 to 100 | 0 | |
| `drives` | a door, a lift, water or a rope | none | It is moved by this wheel alone. The hand, functions and creatures cannot open it; a locked door stays shut. A rope with `runs_back` turns the wheel back |
| `locked` | yes or no | no | |
| `locked_text` | text | `It will not move.` | |
| `turn_sound` | sound file | none | At every quarter turn |
| `end_sound` | sound file | none | Fully open or fully shut |
| `locked_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 15 | Every quarter turn and both ends |

### Stick area

A box that a fitting loose thing snaps into and is held in. [stick-and-zoom.md](stick-and-zoom.md) says how.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 40, 40, 40 | A thing snaps in when its middle is inside |
| `fits` | id of a loose thing | none | The one thing that fits. None asks `fits_named` |
| `fits_named` | text | none | Things with these words in their name fit. None lets every loose thing fit |
| `turns` | yes or no | yes | The thing is turned as the area is |
| `time` | seconds, 0 to 10 | 0.4 | Its way to the middle of the box |
| `lets_out` | yes or no | yes | Whether the player may take it out |
| `in_sound` | sound file | none | |
| `out_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 0 | How loud both are to the creature |

| | |
| --- | --- |
| Events | `went_in`, `came_out`; `who` is the thing |
| Action, reading | `let_out`, `is_full` |
| State | what it holds, and how far it has come |

### Zoom area

A box the view comes near to. Its arrow points to where the view comes from.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 40, 40, 40 | What he uses or looks at |
| `starts_by` | `use`, `look`, `action` | `use` | What brings the view near |
| `prompt` | text | look closer | With `use` |
| `look_time` | seconds, 0 to 60 | 0.5 | With `look` |
| `look_distance` | cm, 0 to 1000 | 200 | With `look` |
| `distance` | cm, 5 to 500 | 45 | From the middle of the box to the view |
| `view_width` | degrees, 10 to 120 | 50 | From side to side |
| `looks_around` | degrees, 0 to 60 | 6 | How far he may look away |
| `time` | seconds, 0 to 10 | 0.6 | There, and back again |
| `walking_leaves` | yes or no | yes | A walking key takes him back |
| `lasts` | seconds, 0 to 600 | 0 | Then it goes back by itself. 0 is never |
| `uses_by` | `crosshair`, `pointer`, `nothing` | `crosshair` | How he uses what is in the box: what the middle of the view is on, or a pointer that mouse and right stick move over a still view |
| `item` | name of an item | none | The item of his pack that he can use here |
| `takes_it` | yes or no | no | That item is then gone from the pack |

| | |
| --- | --- |
| Events | `came_near`, `item_used`, `went_back` |
| Actions, reading | `zoom_in`, `zoom_out`, `is_near` |
| State | of the player: which area, how near, whether he goes back, and where the pointer is |

### Water

A box full of water. Its top is where it stands when it is full. [water.md](water.md) has the rest.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 400, 400, 200 | Around its place. It turns only about the upright axis |
| `level` | percent, 0 to 100 | 100 | How full it is at the start |
| `low_level` | percent, 0 to 100 | 0 | How full it is after `sink`, or with its wheel or lift at the start of its way |
| `moves_at` | cm a second, 0.5 to 500 | 15 | How fast the surface rises and sinks |
| `follows` | a lift | none | It stands as high as the lift is. A wheel that `drives` it comes before this |
| `slows` | percent, 0 to 90 | 55 | What who wades loses of his speed where he can only just stand |
| `louder` | percent, 0 to 400 | 100 | How much louder a step there is to a creature. Under water everything is a quarter as loud |
| `creatures_wade_to` | cm, 0 to 1,000 | 120 | |
| `step_sound` | sound file | none | Every step and stroke, his and the creatures'. Empty keeps their own |
| `splash_sound` | sound file | none | He or a thing falls in |
| `color` | colour | 0.05, 0.085, 0.075 | Of the murk |
| `clear_to` | cm, 10 to 5,000 | 360 | How far one sees in it from under the surface. From above half as far, because the light goes down and up again |
| `waves` | percent, 0 to 400 | 100 | Only seen |
| `reflects` | yes or no | yes | Only seen |

| | |
| --- | --- |
| Events | `entered`, `left`, `went_under`, `came_up`, `full`, `low` |
| Actions | `rise`, `sink`, `stop`, common. With a wheel or a lift they do nothing and say so |
| Readings | `percent_full`, a number, `is_rising`, `is_sinking`, `is_occupied`, `is_under` |
| State | How full it is, where it goes, whether he and his eyes are in it |
| Things | A `loose_thing` floats when it weighs less than its size in water: 1 kg for 10 by 10 by 10 cm |
| Lamps | A light with `goes_out_in_water` goes out when the water covers its place. `water_puts_out_lamp` of the level does the same to the lamp in his hand |
| Meters | `"while": "under_water"` with his eyes, `"in_water"` with his feet |
| Switched off | It is no water: nobody swims in it, and it is not drawn |

### Ropes, rails and carts

[ropes-and-carts.md](ropes-and-carts.md) says how they move.

#### Rope

Hangs from its place. It turns only about the upright axis.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `look` | `rope`, `chain` | `rope` | Round, or links |
| `length` | cm, 20 to 3,000 | 200 | Longer than the way between its ends, it sags |
| `thickness` | cm, 0.5 to 20 | 3 | Of the rope, or the width of a link |
| `ends_at` | along, right, up in cm | 0, 0, -200 | Where its far end is at the start |
| `far_end` | `hangs`, `fixed` | `hangs` | `fixed`: fastened where it is |
| `holds` | a loose thing or a trolley | none | Hangs on the far end by the middle of its top. Comes before `ends_at` |
| `by_hand` | yes or no | yes | |
| `gives` | cm, 0 to 100 | 20 | How far it comes down at its place when it is pulled. 0 and it never tells `pulled` |
| `winds_to` | cm, 0 to 3,000 | 0 | How short a winch winds it. 0: it cannot be wound |
| `winds_at` | cm a second, 1 to 300 | 40 | Wound and let out |
| `runs_back` | cm a second, 0 to 1,000 | 0 | How fast the load pulls it out when the wheel is let go, or after `stop`. 0: it holds |
| `slows` | percent, 0.1 to 20 | 1 | Of its speed, each tick |
| `cuts_at` | percent, 0 to 100 | 30 | Where `cut` goes through it |
| `color` | colour | 0.3, 0.22, 0.13 | Where it has no material |
| `material` | material file | none | |
| `pull_sound`, `cut_sound` | sound file | none | `cut_sound` also when it lets go |
| `wind_sound` | sound file | none | Every 25 cm that it is wound or let out |
| `loudness` | percent, 0 to 100 | 20 | |

| | |
| --- | --- |
| Events | `grabbed`, `let_go`, `pulled`, `fully_wound`, `fully_out`, `cut`, `dropped` |
| Actions | `cut`, `drop`, `wind_up`, `let_out`, `stop`, common. The last three are refused while a wheel drives it |
| Readings | `percent_wound`, `is_fully_wound`, `is_held`, `is_pulled`, `is_cut`, `is_loaded` |
| State | Its points, where it is cut, whether it let go, how far it is pulled, how long it is wound |
| Switched off | It is not there: not drawn, and what it held falls |

#### Rail

A point of a track, on the floor. The rails go from it to `next`.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `next` | a rail | none | None ends the track |
| `other_way` | a rail | none | Makes it a switch |
| `starts_aside` | yes or no | no | |
| `gauge` | cm, 20 to 300 | 60 | Between the two rails |
| `drawn` | yes or no | yes | |
| `rail_material`, `sleeper_material` | material file | none | |
| `switch_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 30 | |

| | |
| --- | --- |
| Events | `passed`, `switched` |
| Actions | `switch_over`, `set_straight`, `set_aside`, common. They do nothing while a cart stands on the switch, and say so |
| Readings | `is_aside` |
| State | The side it is set to |

#### Cart

Stands on the nearest track within 100 cm of its place.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | none | None draws a plain one |
| `shape` | `tub`, `flat` | `tub` | |
| `size` | length, width, height in cm, from 20 | 130, 80, 90 | With its wheels, above the rails |
| `weight` | kg, 20 to 5,000 | 200 | |
| `material` | material file | none | Of a plain one |
| `by_hand` | yes or no | yes | |
| `starts_braked` | yes or no | no | |
| `slows` | cm a second, 1 to 500 | 15 | Lost in a second as it rolls. Holds it on one degree for each 17 |
| `brakes` | cm a second, 10 to 3,000 | 500 | Lost besides with the brake on |
| `fastest` | cm a second, 20 to 1,500 | 500 | |
| `shove` | cm a second, 5 to 1,000 | 150 | |
| `start_sound`, `moving_sound`, `stop_sound`, `bump_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 60 | At its fastest, and when it bumps |

| | |
| --- | --- |
| Events | `grabbed`, `let_go`, `started`, `stopped`, `bumped`, `reached_end` |
| Actions | `brake`, `release`, `shove_ahead`, `shove_back`, common |
| Readings | `is_held`, `is_moving`, `is_braked`, `is_ridden`, `speed`, a number |
| State | Where on the track, speed, brake |
| Switched off | It stands still |

#### Trolley

A loose thing with four wheels: the front ones turn, the back ones do not.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | none | None draws a plain one |
| `size` | length, width, height in cm, from 20 | 90, 55, 90 | Its handle is at its back |
| `deck_height` | cm, 12 to 200 | 24 | |
| `wheel_size` | cm, 6 to 80 | 14 | |
| `weight` | kg, 5 to 1,000 | 40 | It is never lifted, only pulled |
| `rolls` | percent, 0.1 to 100 | 2 | Of its weight, holds it back ahead |
| `grips` | percent, 0 to 200 | 70 | Of its weight, holds its back wheels against a push from the side |
| `physical_material` | as for a loose thing | `metal` | |
| `material` | material file | none | Of a plain one |
| `can_be_held` | yes or no | yes | |
| `hit_sound`, `hard_hit_sound` | sound file | none | |
| `loudness` | percent, 0 to 100 | 100 | Of its blows |

Events `grabbed`, `let_go`, `thrown`, `hit_hard`. Actions common. Reading `is_held`. State: as a loose thing.

### Lamp oil

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | |
| `seconds` | seconds, 1 to 36,000 | 60 | Light it gives. The starter's lamp holds 60 |
| `sound`, `loudness` | as for a key | none, 15 | |

Event `taken`. Actions common. Reading `is_taken`. State: there or gone. Prompt "fill the lamp". Used up at once, never carried. More than the lamp holds is lost. The box that Use reaches is 20 cm. The lamp belongs to the player of the game: `Objects::oil_ticks` says how much light was poured in this tick, and the game fills its `Charge` with it.

### Save place

Where the player saves by hand (ADR 0014). The kind exists without settings; every setting here may be left out, so the starter's `save_place-h8tw` stays valid.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | none | |
| `times` | whole number, 0 to 999 | 0 | How often it can be used. 0 is no limit |
| `sound` | sound file | none | |

| | |
| --- | --- |
| Events | `saved` |
| Actions | common |
| Readings | `times_used`, a number |
| State | times used |
| Prompt | "save the game", or "it has burned out" when `times` is reached |
| When | As built: the simulation only says that a save is wanted, and the window writes it after the tick. So the save holds a finished tick. A function on `saved` runs in the next tick, and so it also runs right after that save is loaded: at the moment it holds, the function had not run yet |
| Creature | Does not stop the player from saving. Saving while hunted is allowed, as built |
| Seen and heard | "Saved" for 2 seconds. If the file cannot be written, the reason. A save that fails gives its use back: the window puts "not saved" into the recorded input, so a replay does the same without asking the disk. What `saved` set off is not taken back |
| Messages | "does nothing: this project saves from the menu", or "saves only by itself" (warnings of `check`, which is given the `saving` of the project) |

### Checkpoint

A box that saves by itself. The kind exists with `size`.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 300, 300, 300, as built | |
| `once` | yes or no | yes, as built | No: at every visit |

Event `reached`. Actions `save_now`, common. Reading `is_reached`. State: reached or not, player inside or not. It writes `checkpoint.tksave`, apart from the player's own save, after the tick as above. It does not save while a creature is hunting (question 6, answered by Felipe). Blue outline, flag icon.

As built: `reached` happens at once, and a save that falls into a hunt waits until no creature hunts, wherever the player is by then. That a save waits is state, so it is still made after a load. `save_now` waits in the same way and does not count as a visit.

## When something happens: `on`

### In the level file

A new member of an object, beside `set`, and of the level itself, beside `objects`:

```json
{
  "id": "trigger-m4kd",
  "kind": "trigger",
  "name": "Half way",
  "at": [600, 200, 0],
  "on": [
    {"when": "entered", "run": "lights_out", "once": true}
  ]
}
```

| Member | Meaning | Left out means |
| --- | --- | --- |
| `when` | An event of this kind of object | Not allowed |
| `run` | The name of a function: small letters, digits and `_` | Not allowed |
| `once` | Only the first time | no |

- Several lines may wait for the same event. They run from top to bottom.
- The same `when` and `run` twice on one object is a mistake, because `once` is remembered by those two names.
- A kind file may have `on` too. It then holds for every placed object of that kind and runs before the object's own lines. A line of the object with the same `when` and `run` adds nothing: the one of the kind counts, with its `once`.
- The id `level` is reserved, and an object may not have it.
- A line for an event that the kind does not have is a warning on reading, and an edit that adds one is refused, as with an unknown setting. A line that was there already stays.
- A member of a line that this version does not know is kept and named in the warnings.

### Where functions live

| File | What is in it | May name objects of a level |
| --- | --- | --- |
| `levels/cellar.rhai` | Script functions of that one level | Yes |
| `scripts/<any name>.rhai` | Script functions for every level and for kind files | No, only `me` and `who` |
| `graphs/cellar.graph.json`, 0.17.0 | Graph functions of that one level | Yes |
| `graphs/<any name>.graph.json`, 0.17.0 | Graph functions for every level and for kind files | No |

A level sees its own functions and all shared ones as one list of names. Two with the same name are a mistake. A graph file whose name is that of a level belongs to that level.

A script whose bytes are not text, or one in `levels/` without a level of its name, is a warning and the project opens. A copy of a level made in the editor takes its script along, in the same step.

**On disk.** Saving writes the scripts that changed, and refuses when another program changed one of them. It never deletes a script that was there when the project was opened. One that this project saved first, and that was undone since, is taken away again, so undo leaves the folder as it was.

### Example: a lamp and a door

`levels/cellar.rhai`:

```rust
fn lights_out(me, who) {
    object("Corridor lamp").put_out();
    after(1.5, "door_slams");
}

fn door_slams(me, who) {
    object("Cellar door").shut();
}
```

The player steps into the box in tick 100. `lights_out` runs in tick 101 and the lamp goes out in that tick. `door_slams` runs 90 ticks later, in tick 191.

### Example: a door that wants more than a key

The usual locked door needs no function: `locked` yes, `key` Iron key. A function is for what this game does besides. This door has no `key` setting, so the function decides, and opening it wakes the creature.

```json
"on": [{"when": "tried_locked", "run": "try_cellar_door"}]
```

```rust
fn try_cellar_door(me, who) {
    if !object("Iron key").is_taken {
        say("It is locked.");
        return;
    }
    if !object("Corridor lamp").is_lit {
        say("It is too dark to find the lock.");
        return;
    }
    me.unlock();
    me.open();
    object("Creature").wake();
}
```

### The words of a script

A script file holds functions and nothing else. A function that an object runs takes exactly `me` and `who`. Other functions in the same file may take what they like and are called as usual.

| Word | What it does |
| --- | --- |
| `me` | The object whose event this is. For the level's own lines, the level |
| `who` | Who did it: the player, a creature, or `()` when nobody did, such as a sound that finished |
| `who.is_player`, `who.is_creature` | |
| `object("Corridor lamp")` | An object of this level, by id or by name. Only a text written out, no variable, so it can be checked on loading |
| `level()` | The level, for `level().win()` and `level().lose()` |
| `x.put_out()` | An action. It takes no value and gives nothing back |
| `x.is_lit` | A reading, without brackets |
| `x.setting("width")` | A setting of the object as it is in the level. Numbers with two decimals, whole numbers, yes or no, and text. Light strengths and colours are refused: they are ordinary floats and must not reach the simulation |
| `after(1.5, "door_slams")` | Runs that function later with the same `me` and `who`. 0 means the next tick |
| `cancel("door_slams")` | Drops the waiting calls of that function that this object started, with `after` or with the *wait* of a graph |
| `cancel_all("door_slams")` | Drops the waiting calls of that function, whoever started them |
| `run("door_slams")` | Runs a function of another file, or a graph, there and then with the same `me` and `who` |
| `get("levers", 0)`, `set("levers", 2)` | The table of the level. `get` names what to answer when nothing is there |
| `say("It is locked.")` | A line of text for 4 seconds. When games have language files (0.15.0), a text found there as a key is translated |
| `tell_game("weather", 3)` | Tells the game's own Rust code something: a name, and a number, a yes or no, a text or an object. The code reads it in the same tick with `Objects::told_to_the_game`. The other way, `Objects::set_in_the_table` keeps a value for `get`, and `Objects::run_next_tick` starts a function |
| `has("fuse")`, `count_of("fuse")` | Whether, and how many, the player carries |
| `give("fuse", 1)`, `take_away("fuse", 1)` | Answers how many it could. A name that is no item is a mistake, told when the function runs |
| `dice(6)` | 1 to 6, from the game's seed |
| `round(x)`, `floor(x)`, `min`, `max`, `abs` | |

**Not in the language:** clock, sleeping, files, network, chance without the seed, `eval`, `print`, lists, modules, custom syntax, roots and angles. Leaving something out can be changed later; taking it away cannot.

**Two traps**, told in the help of the editor and of the agent's tools: `3 / 2` is 1, because both are whole numbers, and `3.0 / 2` is 1.5. `is` alone is a reserved word of Rhai, so readings are `x.is_lit` and never `x.is("lit")`.

### Numbers

- Rhai is built without floats. `1.5` is a decimal number of up to 28 digits, calculated with whole numbers.
- A number that leaves the script, into `after`, `set` or a later action with a value, is rounded to two decimals, halves away from zero, exactly as a number in a level file. It becomes `Hundredths` and from there `Fx` through `Hundredths::to_fx`. One rule, no float on the way.
- The table keeps decimals as `Hundredths` and not as `Fx`. An `Fx` cannot hold 0.1 exactly, so `set("a", 0.1)` and then `get("a", 0) == 0.1` would be false.
- A number beyond 10,000,000 either way, or an overflow, is a mistake while running.

### Every event, action and reading

This is one table in `Kinds`. The editor's lists, the script's words, the boxes of the graphs, the messages and `tickora_describe_kind` all come from it. Nothing is listed twice.

| Kind | Events | Actions besides `switch_on` and `switch_off` | Readings besides `is_on` |
| --- | --- | --- | --- |
| `exit` | `used`, `tried_locked` | `lock`, `unlock`, `leave` | `is_locked` |
| `door` | `opened`, `shut`, `unlocked`, `tried_locked`, `broken` | `open`, `shut`, `toggle`, `lock`, `unlock` | `is_open`, `is_locked`, `is_broken` |
| `key` | `taken`, `used` | `take` | `is_carried`, `is_taken` |
| `note` | `read`, `closed` | `show` | `is_read` |
| `sound` | `started`, `finished` | `play`, `stop` | `is_playing` |
| `animated_mesh` | `finished`, `finished_2`, `finished_3`, `marked`, `marked_2`, `marked_3` | `play`, `play_2`, `play_3`, `stop` | `is_playing`, `is_playing_2`, `is_playing_3` |
| `trigger` | `entered`, `left`, `looked_at`, `used` | none | `is_occupied` |
| `echo_zone` | none | none | none |
| `hiding_spot` | `entered`, `left`, `looked_into`, `pulled_out` | `let_out` | `is_occupied` |
| `no_go_area`, `path_node` | none | none | none |
| `particles`, `dust`, `smoke`, `steam`, `sparks`, `drips`, `embers` | none | `burst` | none |
| `point_light`, `spot_light` | `lit`, `put_out` | `light`, `put_out`, `toggle` | `is_lit` |
| `creature` | `noticed`, `lost`, `caught`, `woke` | `wake`, `sleep` | `is_awake`, `is_hunting` |
| `lamp_oil` | `taken` | none | `is_taken` |
| `loose_thing` | `grabbed`, `let_go`, `thrown`, `hit_hard`, `broken` | `smash` | `is_held`, `is_broken` |
| `drawer`, `lid` | `grabbed`, `let_go`, `thrown`, `opened`, `shut` | `open`, `shut` | `is_held`, `is_open` |
| `ladder`, `ledge` | `taken`, `let_go`, `reached_top` | none | `is_climbed` |
| `lift` | `sent`, `arrived`, `blocked` | `go_up`, `go_down`, `toggle` | `is_up`, `is_moving`, `is_blocked` |
| `lever` | `grabbed`, `let_go`, `tried_locked`, `pulled`, `pushed_back` | `lock`, `unlock`, `pull`, `push_back` | `is_held`, `is_locked`, `is_pulled` |
| `wheel` | `grabbed`, `let_go`, `tried_locked`, `turned`, `fully_open`, `fully_shut` | `lock`, `unlock`, `open`, `shut` | `is_held`, `is_locked`, `is_open`, `is_shut`, `percent_open` |
| `water` | `entered`, `left`, `went_under`, `came_up`, `full`, `low` | `rise`, `sink`, `stop` | `percent_full`, `is_rising`, `is_sinking`, `is_occupied`, `is_under` |
| `stick_area` | `went_in`, `came_out` | `let_out` | `is_full` |
| `zoom_area` | `came_near`, `item_used`, `went_back` | `zoom_in`, `zoom_out` | `is_near` |
| `rope` | `grabbed`, `let_go`, `pulled`, `fully_wound`, `fully_out`, `cut`, `dropped` | `cut`, `drop`, `wind_up`, `let_out`, `stop` | `percent_wound`, `is_fully_wound`, `is_held`, `is_pulled`, `is_cut`, `is_loaded` |
| `rail` | `passed`, `switched` | `switch_over`, `set_straight`, `set_aside` | `is_aside` |
| `cart` | `grabbed`, `let_go`, `started`, `stopped`, `bumped`, `reached_end` | `brake`, `release`, `shove_ahead`, `shove_back` | `is_held`, `is_moving`, `is_braked`, `is_ridden`, `speed` |
| `trolley` | `grabbed`, `let_go`, `thrown`, `hit_hard` | common | `is_held` |
| `item` | `taken`, `not_taken` | `take`, `give` (one more like it), `take_away` (one like it) | `is_taken` |
| `save_place` | `saved` | none | `times_used` |
| `checkpoint` | `reached` | `save_now` | `is_reached` |
| the level | `started`, `entered`, `left` | `win`, `lose` | none |

These names are a promise. Once a release has them they are not renamed, because levels, scripts and graphs use them.

`started` runs in the first tick of a new game and never after a load.

### Rules

1. An event raised in one tick is acted on in the next. So two doors that open each other cannot hang the game; they take turns, a tick apart.
2. Inside a function, actions take effect at once and in the order written. A reading after an action sees the result.
3. An action that changes nothing raises no event. Opening an open door is silent. This ends most circles by itself.
4. A function keeps nothing between two runs. What must last goes in the table with `set`.
5. No function stops in the middle. Waiting is a new call through `after`. A save at any tick therefore holds everything.
6. `once` is used up when the function begins. That is saved, so loading a save never runs it again. It is also used up when the function then fails.
7. An object that is off raises no events and does nothing, except `switch_on`. A call that already waits still runs. It keeps what it knew, as in HPL2: a trigger that is switched off and on again with the player inside does not raise `entered` again, and one he left meanwhile raises `left` when it is switched on.
8. A mistake while running ends that function. What it did stays done. The other lines go on.

## A project's own kinds

One file for each kind, in the project folder: `kinds/<name>.kind.json`. One file each, so that two people or two agents do not write in the same file.

```json
{
  "format": "tickora-kind 0",
  "name": "iron_door",
  "help": "The heavy doors of the lower level",
  "from": "door",
  "set": {
    "model": "meshes/iron_door.glb",
    "creature": "stops",
    "swing_time": 2.5,
    "open_sound": "audio/iron_door_open.wav"
  },
  "on": [
    {"when": "tried_locked", "run": "rattle"}
  ]
}
```

- `from` names a kind of the engine. The new kind has its settings, events, actions, readings and behaviour. `set` gives new defaults.
- The functions of `on` are in `scripts/` or, later, in a shared graph file.
- It appears in the editor's list of things to place, in `tickora_describe_kind` and in the game, because all three read `Kinds`.
- A level writes only what differs from the default, as now. So changing `swing_time` here changes every iron door that did not set its own. That is the point of it.
- `"settings"` adds settings of its own, for a script to read with `me.setting(...)` or for a game's Rust code: name, `takes`, `unit`, `default`, `help`, in the words `tickora_describe_kind` already uses.
- `"from": "nothing"` makes a kind that only has its own settings. The engine keeps and shows it, and the game's code gives it meaning.
- A kind cannot build on another project kind in the first version.
- As built: the file is named after its kind, or it is told and not read. Wherever the engine asks what an object is, such as a door that takes a key or the limit of 8 creatures, it asks what the kind is built on. `ProjectFolder::open` reads the files, so the editor and the agent have them without a change; a game calls `level_kinds`. Copies of a project for playing and the package of a game take `kinds/` along, and the print of a level in a recording holds the files of the kinds it uses.
- `takes` in `"settings"` is one of the phrases of `tickora_describe_kind`, with `min`, `max`, `choices`, `endings` or `kinds` beside it. A file or an object may be left empty when its default is `""`.

| Mistake | What happens |
| --- | --- |
| A file that cannot be read | Warning with file and reason. Objects of that kind are kept as an unknown kind and nothing in the level is lost |
| The name of an engine kind | "door is a kind of the engine; choose another name" |
| `from` an unknown kind | Lists the kinds of the engine |
| A default that is not allowed | Names the setting and what is accepted |
| A file that no longer fits an object already in a level, such as a lower `max` or a new setting without a default | Warning with the file, the level, the object and the reason. The kind is not used, its objects are kept as an unknown kind in every level, and the project opens |

## The order inside a tick

It keeps the order that the starter and `physics.md` have and adds stages 2 and 8.

| Stage | What happens |
| --- | --- |
| 1 | The sounds and noises of the last tick are cleared. Inputs of the player: look, move, use. Use acts at once |
| 2 | Functions. First every waiting call counts one tick down. Then the calls that are due run, in the order in which they were made. Then the events of the last tick, in the order in which they happened; for each, the lines of the kind and then of the object, from top to bottom |
| 3 | Doors, lamps and sounds move one step, by id |
| 4 | Physics |
| 5 | The player moves; the lamp burns |
| 6 | Creatures, by id: hear, see, choose, walk, catch |
| 7 | Impacts and steps become noises, when physics brings them |
| 8 | Exits, triggers and checkpoints look who is where, by id |
| 9 | The end of the game, if any. The state is hashed. A save that was asked for is written |

- Events go into one list in the order they happened. Those raised in stages 3 to 8 come by id, because the stages go by id. The next tick's stage 2 reads that list. The list is state.
- What the player does with Use in stage 1 happens at once, but its events are new: stage 2 of the same tick passes over them and the next tick's reads them. So rule 1 holds for them too.
- A call made with `after` inside stage 2 waits for the next tick at least, even with 0. HPL2 does the same.
- `cancel` and `cancel_all` drop waiting calls, those put off to the next tick included, and never the lines of an event.
- A waiting call belongs to the `me` of the run that made it. `run`, and a function called with another object as its `me`, do not change it, and `who` plays no part. What an event of another object starts belongs to that object. The level is an owner of its own: its lines, and a function that an item or a meter runs, have the level as `me`, so `cancel` there stops their waits and those of the level's own lines, and no object's. A save keeps who owns each call.
- The first ending stands. A player who uses the exit in the tick in which the creature would catch him has won.
- While a note is open and `reading` is `stops`, only stages 1 and 9 run. Noises made in the tick in which it opened are kept, hashed and saved until it is closed, so a creature hears them then. A function that opens one ends stage 2 there; the functions after it wait in `late`. Waiting calls hold the ticks they have **left** and not the tick at which they are due, or a delay would run out while the player reads.
- Nothing depends on the order of the file, the time of day, the number of threads or on how a hash table is laid out.

## State that is hashed and saved

| Part | Where | Holds |
| --- | --- | --- |
| Objects | Components of `World` | The state row of each kind, `switched`, which says whether the object is on, and `placed` with the id and what its kind is built on |
| Events | The part `events` | Object, event, who, in order |
| Waiting calls | The part `waiting` | Ticks left, function, `me`, `who`, in order |
| The table | The part `table` | Name and value, sorted by name. A value is a whole number, a `Hundredths`, yes or no, a text or an object id |
| Used-up lines | The part `used_once` | Object id, event, function, sorted |
| Late calls | The part `late` | What the limit of a tick put off, in order. The next tick begins with it, before the calls that are due |
| The ending | The part `ending` | Won or lost, with its text. The first stands |
| Noises | The part `noises` | Only while an open note stops the world: what was heard just before. Otherwise empty |
| Open note | The part `open_note` | The id of the note that is open, if any. What is carried is state of the key |

- Hashed in this order each tick. All of it but the list of the last 256 traces for the agent, which is not state.
- **Never in it:** the text of a script or graph, compiled scripts, the points the creature may walk on. They come from the files again.
- **Fingerprint.** A recording already holds one of the level's bytes (`Window::level`, `saved_with` in the starter's `level.rs`). It grows by the scripts, graphs and kind files the level uses, sorted by name. If they changed, the replay says so.
- **After a load** the level is built from its files and then the state is put in. If the working objects in the save are not the ones in the level, the save is refused and the object named, as is done for solid things today. That is open question 7. A waiting call whose function is gone is dropped with a message.
- **The test** for every step that adds state: save and load on every tick of a scenario, and compare the hash with a run that did not.

## In the editor

### The section When

As built, with the choices made on the way, in [editor-events.md](editor-events.md).

The Details panel of a working object gets a section **When**, and so does the level when nothing is selected.

1. Select the trigger "Half way", press **+** under When.
2. Pick *entered* from the list of this kind's events.
3. Pick a function that exists, or **New function**, and give it a name. Until 0.17.0 it is a script; then the maker picks Script or Graph.
4. The function opens below as rows. Each row is picked from lists: *Corridor lamp*, *put out*. Then *wait*, *1.5* seconds. Then *Cellar door*, *shut*. Or *say*, with a text. An object is chosen by name with a search, or with a pointer button and a click in the view.
5. Tick *only once* if wanted.

- The editor writes the text. A row with *wait* ends the function and starts a second one with the rest, as in the first example. It proposes the name `lights_out_2`, and the maker may give a better one.
- **Rows show again only what they can say:** actions without conditions, `say` and `after`. A function with anything else, such as an `if`, is shown as text with a button to open it. The editor never rewrites a function that it did not understand in full.
- **Reached by**, a second list, shows the functions in this level that name this object. A click selects the object that runs them.
- One change is one step of undo, also when it touches the level and the script together, such as a new line with a new function.
- **Renaming an object** changes its name in `object("...")` in the level's own script, in the same step. It is found in the parsed script and not by searching text, so the same words inside a `say` stay.
- **Deleting an object** that functions name is allowed. The places are listed as mistakes, so undo or a new target repairs them.
- **Copies** of an object keep their lines and run the same function, which gets the copy as `me`.
- **Script files** show in the content browser with their own icon. Where the text itself is edited is open question 4.

### While playing in the editor

- A change to a function works at once: the new text is checked, and if it is good the next tick uses it. If it is not, the game goes on with the last good one and the panel shows file, line and reason.
- State is kept. Waiting calls go by name, so they meet the new version.
- A session in which a script was changed is marked with the first tick of the change. It replays the same only up to there.
- A change to `on`, to a setting or a place shows at the next Play, as now.

## For an agent

The game's `-mcp` program and the open editor offer the same tools.

| Tool | New or changed |
| --- | --- |
| `tickora_describe_kind` | Events, actions and readings, each with one line of help, came with step 4. Later one example function and, without `kind`, the words of the table above |
| `tickora_place_object`, `tickora_set_object` | Take `on`, since step 4 |
| `tickora_set_level` | Takes `on` for the level's own lines, since step 4 |
| `tickora_list_objects` | Shows `on`, since step 4 |
| `tickora_read_script` | New. A script file, or one function of it |
| `tickora_write_script` | New. Replaces one function or a whole file, as one step that can be undone. Text with a mistake is refused with file, line and reason. The same call may be given a line for an object, so function and line are one step |
| `tickora_check` | New. Checks a level without playing it: every message below, and for each function which objects run it |
| `tickora_object_events` | New. The last 256 entries: tick, object, event, the function that ran, each action with what it did, or why nothing happened ("already used", "the door is locked", "stopped at line 4") |
| `tickora_list_components`, `tickora_query`, `tickora_get_entity` | Unchanged. They show the state of each kind and `placed` |

So the loop is: place, write, check, save, `tickora_reset`, `tickora_step`, read `tickora_object_events`. The proof is a scenario: walk into the box, expect the lamp out 1 tick later and the door on its way 90 ticks after that.

## What a mistake reports

On loading, the level opens, the line or call does nothing, and the message names file, line and object. All are checked before play, none waits for the player to step in.

| Mistake | Message |
| --- | --- |
| No such event | "Half way" (trigger-m4kd) waits for "opened", which a trigger does not have; it has entered, left, looked_at and used |
| No such function | "Half way" (trigger-m4kd) runs "light_out", which is in no script; did you mean "lights_out"? |
| Two functions of one name | "rattle" is in levels/cellar.rhai line 12 and in scripts/doors.rhai line 3 |
| Wrong number of values | levels/cellar.rhai line 4: "lights_out" takes me; a function for an event takes me and who |
| Text that cannot be read | levels/cellar.rhai line 7: Unexpected '}'. None of its functions run until this is mended |
| Something outside a function | levels/cellar.rhai line 1: only functions may stand here |
| No such object | levels/cellar.rhai line 2: no object is called "Coridor lamp"; did you mean "Corridor lamp"? |
| Two objects of that name | levels/cellar.rhai line 2: two objects are called "Lamp": spot_light-a2b3 and spot_light-x9ke. Rename one or write its id |
| An object in a shared script | scripts/doors.rhai line 5: a shared script cannot name an object of a level; use me or who |
| No such action | levels/cellar.rhai line 2: the spot_light "Corridor lamp" cannot "open"; it can light, put_out, toggle, switch_on and switch_off |
| No such reading | the same, with the readings |
| Action on `me` that not every caller has | levels/cellar.rhai line 9: "lights_out" is also run by "Half way", a trigger, which cannot "open" |
| `on` that is not written as one | Refused like any wrong value today |

As built, `tickora_script::check(project, level, saving)` gives all of this together with the warnings of the level, and for each function who runs it.

- Two functions with one name in two files count as a mistake only when both take two values, because only those can be named by a line, `run` or `after`. Neither runs.
- `me` is followed through `after`, `run` and a direct call. The second value of a function that another calls directly is what the caller gives, so it counts as `who` only when every caller gives `who`. An object kept in a variable is followed as long as the variable is given one value. What cannot be followed, such as a value of the table, is a mistake only when no kind has that word.
- It also tells a word that does not exist, a wrong number of values, a setting that is not there or is an ordinary float, and a reading that a script tries to change.
- "This level cannot be won" and "nobody can open it" count only functions that something in the level runs, directly or through other functions of any number of values, and stay silent while a script cannot be read.

While running:

| Mistake | Message |
| --- | --- |
| A value of the wrong sort, `who` is nobody, an overflow | levels/cellar.rhai line 9, "try_lever": the reason |
| A function that never ends | "try_lever" in levels/cellar.rhai was stopped after 10,000 operations. Rhai gives no line for this |
| Too much text, too deep | The same without a line: "made a text longer than 4,000 letters" |
| The table or the waiting list is full | With the line |

A test scenario fails on any of these. In the editor they show in the panel. A player's game goes on and writes them to the log.

## Limits

First values, chosen by judgement. Step 24 measures them, and they change if the numbers say so.

| Limit | Value | What happens past it |
| --- | --- | --- |
| Working objects in a level | 1,000 | Play is refused, with the count, from step 8. The file still opens: lights are working objects too, and a level made before may hold more |
| Lines on one object, in a level | 64, 4,096 | Refused, in a file and in an edit |
| Functions in one script file | 500 | A mistake in that file |
| Operations of one function, with all it runs | 10,000 | It is stopped |
| Operations of all functions in one tick | 50,000 | No further function begins in this tick. The rest runs first in the next one, in the same order, and `tickora_object_events` says so |
| Functions inside functions | 8 deep, 16 before step 1: that could overflow the stack | It is stopped |
| Expressions and blocks inside each other | 32, about 8 `if` | Refused on reading, with the line |
| Variables of one function | 256 | It is stopped |
| Text inside a script | 4,000 bytes; ñ takes two | It is stopped |
| Waiting calls | 256, those that a full tick put off included | `after` is a mistake while running |
| Functions of events that a full tick put off | 4,096, as many as a level may have lines | The newest are dropped and never run. One mistake a tick says how many and names the first |
| Entries in the table | 256, a text up to 200 letters | `set` is a mistake while running |
| Creatures | 8 | The ninth is refused, in a file and in the editor |
| Text of a note | 4,000 letters | Refused |
| Keys carried | no limit | |
| Lights drawn at once | as now: the 12 nearest of each kind, two with shadows | The far ones are not drawn. Their state still counts |

All limits of Rhai are set by us, always. Its own defaults differ between a debug and a release build, so a script could stop in one and not in the other. The limit on operations alone is not enough: doubling a text in a loop asked for 12 GB before it was reached.

Measured once in a throwaway program on the Ryzen 5 5500 under Windows, busy with other work: 1.6 microseconds for a function with one action and one `after`, 0.21 ms for an endless loop until 10,000 operations. Step 1 measured it properly, in `docs/research/rhai-proof.md`: 1.6 microseconds for three actions, 0.3 to 0.9 ms for an endless loop, 1.5 ms for a tick filled to its limit by counting.

**Step 24, measured: the 2 ms are missed when functions fill the tick.** One level with 1,000 working objects, 4,096 lines, 256 waiting calls and 8 creatures, 900 ticks, Ryzen 5 5500 under Windows. The two runs that agree, with another agent's build (four compilers) beside them:

| What runs in every tick | Median ms | p99 ms | Of that p99, functions |
| --- | --- | --- | --- |
| No function | 0.72, 0.72 | 1.12, 1.22 | 0.02, 0.02 |
| Five endless loops that count, 50,000 operations | 2.42, 2.54 | 3.59, 3.57 | 2.24, 2.27 |
| Five endless loops that join long texts | 4.95, 4.93 | 10.29, 10.19 | 8.94, 8.86 |
| 1,137 small functions of 44 operations, more waiting | 13.16, 13.13 | 26.06, 25.95 | 23.63, 23.73 |

- The objects, lines, waiting calls and creatures fit. Creatures take the most of it, about 0.8 ms at p99.
- The 50,000 operations of a tick cost the rest. A word such as `object("Lamp")` or `.shut()` counts as few operations and costs far more than a sum. The language alone takes about 7 microseconds for such a small function, measured with words that do nothing.
- Finding an object by name walked the whole level. An index of names halved the last row, from 42 ms at p99.
- No limit has changed. What to do is an open question in `notes/overnight-decisions.md`.
- `cargo run --release -p tickora-objects --example cost` measures again. It counts all of a tick for the objects and its hash, but no walking player, sound or picture.

A model for a door or lamp costs what a mesh costs today. Nothing here adds work for the graphics card beyond the models and lights a maker places, so the GTX 1080 rule is not touched.

## Letter maps go away

Levels are built from placed pieces, as in Amnesia. No level, kind or message uses letters.

**Built (step 27).** The kind `tiles` is gone from the engine, and what read, drew, played, offered, saved and tested its letters from the starter, the editor and the tool server. A mesh floor whose `collision` is `none` carries nobody any more, and a level with nothing solid is refused.

**Letters that stay, on purpose:** the coal mine. Its map is text inside `crates/tickora-mine`, read by `Grid` of `tickora-play`; it is Rust code of one game, not a level file, and no maker writes one. `Nodes`, on which every creature walks, is built on `Grid` too.

**An old level with `tiles`** still opens in the editor and is written back byte for byte. The editor, the game and the agent's tools say that it is a map of letters which Tickora no longer plays, and what to do: build its rooms from placed pieces, then delete the `tiles` object, because the game refuses the level while it is there. A kind file built on `tiles` and an exit into such a level say the same. Nothing translates it, because no code to do so ever existed. No released version had the kind or the starter: 0.7.0 has neither. The last commit that plays letters is c6472148.

**The cellar, rebuilt.** First the same cellar: walls, floor, ceiling and stacks as meshes at the places where `look.rs` draws them now; start, creature, exit, door and flasks as working objects; the two lamps with their bulbs as `model` and `glow`. The door is set to `stops`, because a shut door stops the creature there today. It must be won and lost by the same ways. Its hashes and pictures are recorded anew, because the walls are now triangles and not boxes.

**Built (step 26).** 352 objects then, 341 of them pieces of ten kinds on a grid of 2 m, in a folder for each room; the ceilings have a folder of their own, so that one click opens the rooms from above. A test compared it with the letters piece by piece, until they went: the same places and turns. Three new walls (`wall`, `wall_pipe`, `wall_buttress`) are the old ones with two thin strips behind them, because the background showed through single pixels where a wall meets the floor or the ceiling; `tests/cellar.rs` looks for such gaps from every floor. The key and the note come with step 28, as written below.

**The second cellar, built (first half of step 28).** Four objects more, 356 in all, on the same map. The door to the hatch is locked. Its key lies on a plate on a crate in the oil room, under the hanging lamp, which is seen from the way in. A note beside the save lantern in the first room says so. The key's own event `taken` runs a function, and 1.5 seconds later the lamp over it goes out; no trigger is needed for that. The checkpoint stays by the oil, so it saves on the way to the key. The five sounds of step 25 play. `scenarios/win.json` reads, saves, takes the key, unlocks and climbs out. `tests/cellar.rs` lets a player be caught with the key, puts him back to the checkpoint and wins from there; a scenario file has no word for loading a save, so this one is a test.

Time, before and after, with no build running (`cargo run --release --example places -- ticks`, then `time 2`; Ryzen 5 5500, RTX 3060, 1920x1080, twice each): a tick 0.022 and 0.022 ms before, 0.024 and 0.025 after, 99th percentile 0.134 and 0.136 before, 0.126 and 0.149 after. A frame from 18 places of the cellar takes 2.9 to 5.0 ms at the median in both, and no place differs by more than 0.15 ms. 37,841 triangles became 41,049.

The models and sounds for that are made (step 25): `key`, `note`, `save_lantern`, `hanging_lamp` and `hanging_lamp_glow` in `meshes/things`, the last two with their origin at the light, and `door_locked`, `lock_turn`, `key`, `paper` and `save` in `audio`.

## Levels that exist already

- The format stays `tickora-level 0`. `on` and new settings may be left out, and their defaults keep today's meaning: lights are lit, areas do nothing.
- A level with nothing new is written back byte for byte the same. `crates/tickora-project` already pins such bytes in a test.
- An older Tickora that opens a newer level keeps the new objects and `on` and warns, because unknown kinds and members are kept today.
- The mine does not use any of this and its hashes must not change.

## A small room that can be won, in under ten minutes

The times are guesses. Step 28 measures them with a person who has not done it before.

| Minute | What the maker does |
| --- | --- |
| 0 | New project from the starter. Open the level "Empty room" |
| 1 | Delete one wall. Put a floor, a ceiling and three walls behind the gap |
| 3 | From the list, place a **door** in the gap. In Details: `model` door_leaf, `locked` yes |
| 4 | Place a **key** in the far corner. Back on the door, choose it under `key` |
| 5 | Place an **exit** behind the door |
| 6 | Place a **note** by the start and write "The key is in the dark corner." |
| 7 | Place a **trigger** around the key. Under When: *entered*, New function `darkness`, *Ceiling lamp*, *put out* |
| 8 | Press Play. Try the door: "It is locked." Take the key, open the door, leave: "You are out." |
| 9 | Save |

**For the person who measures it.** Open: nobody has done it yet. The clock starts at click 1 and stops at click 11. What is typed is in `code`.

Before, not counted: in the engine's folder `cargo run -p tickora-new -- ten-minutes`, `cd ../ten-minutes`, `cargo editor`, until the window is there.

1. *File > Open Level > levels/empty_room.level.json*. *File > Save Level As...*, `Ten minutes`, Enter.
2. Outliner, search `smc7`, click the wall it finds. Details: *Location* X `1000`. That opens the gap and closes the end of the passage.
3. The same for four pieces, each with Ctrl+D first and then *Location* of the copy: `ge2s` X `900` (floor), `fyw3` X `900` (ceiling), `kr3g` X `900` Y `200` (wall), `vcp4` X `900` Y `400` (wall). Clear the search.
4. *Add > Door > meshes/door_leaf.glb*. *Location* `800` `300` `0`, *Rotation* Yaw `180`, *Frame* meshes/doorway.glb, *Leaves* both, *Width* `172`, *Height* `212`, tick *Locked*.
5. *Add > Key > meshes/things/key.glb*. *Location* `650` `650` `1`.
6. Click the door. *Key*: choose the key.
7. *Add > Exit*. *Location* `920` `300` `100`.
8. *Add > Note > meshes/things/note.glb*. *Location* `20` `480` `130`. *Text*: `The key is in the dark corner.`
9. *Add > Trigger*. *Location* `650` `650` `100`, *Size* `300` `300` `200`. **+ Add an event**, *Entered*, tick *Only the first time*. **+ Do something**, *Light > Put Out*.
10. Alt+P, click in the view. Try the door, take the key, unlock the door with E, walk through, E.
11. "You are out." Esc, Ctrl+S.

| Who | Minutes | Slowest click | What was unclear |
| --- | --- | --- | --- |
| | | | |

An agent does the same with `tickora_place_object`, `tickora_set_object` and `tickora_write_script`, then plays it with `tickora_step` and reads `tickora_object_events`.

To lose there too, place a creature, or a trigger whose function calls `level().lose()`.

## Graphs, 0.17.0

A graph is a file that is the graph itself (ADR 0009). Boxes first, wires in their own list, places of the boxes at the end, so git shows a change of logic apart from a moved box.

```json
{
  "format": "tickora-graph 0",
  "functions": {
    "try_cellar_door": {
      "boxes": [
        {"id": "b1", "ask": "is_taken", "object": "key-x7mp"},
        {"id": "b2", "say": "It is locked."},
        {"id": "b3", "do": "unlock", "object": "me"},
        {"id": "b4", "do": "open", "object": "me"},
        {"id": "b5", "wait": 1.5},
        {"id": "b6", "do": "wake", "object": "creature-7hqa"}
      ],
      "wires": [
        ["start", "b1"],
        ["b1.no", "b2"],
        ["b1.yes", "b3"],
        ["b3", "b4"],
        ["b4", "b5"],
        ["b5", "b6"]
      ]
    }
  },
  "places": {
    "try_cellar_door": {"b1": [260, 0], "b2": [500, 120], "b3": [500, 0], "b4": [700, 0], "b5": [900, 0], "b6": [1100, 0]}
  }
}
```

- Objects are held by id, so renaming one changes nothing here. The panel and the messages show the name.
- Boxes of the first version: an action, a reading with yes and no, wait, say, set, compare a value of the table, and run a function. More comes with 0.18.0.
- A wait box writes a waiting call that holds the graph's function and the box that comes next. If that box is gone after a change, the call is dropped with a message.
- Boxes count as operations, against the same limits. A ring of wires without a wait is therefore stopped like an endless loop.
- Graph and script share the lines, the names, the table, the waiting list, the order and the messages. `run` goes both ways.

## Build steps

Each fits one agent sitting. "After" is what must be finished and merged. Two new crates:

- `crates/tickora-script`: Rhai, numbers, the words of the language, the checks. It knows kinds and levels but no game.
- `crates/tickora-objects`: state, order, what each kind does. On top of `tickora-core`, `tickora-physics`, `tickora-project` and `tickora-script`; `tickora-audio` and `tickora-play` join with the steps that need them. Why a crate: `tickora-play` must not read levels, `tickora-level` needs the renderer, and leaving it in the starter would copy it into every new project.

### 0.11.0: objects and scripts

| Step | After | What, and which files | The check that can fail |
| --- | --- | --- | --- |
| 1 | nothing | **The proof ADR 0015 asks for. Stop or go.** `crates/tickora-script`: `Cargo.toml` with `rhai = "=1.27.0"`, no default features, `std`, `no_float`, `decimal`, `no_time`, `only_i64`, `no_index`, `no_module`, `no_closure`, `no_custom_syntax`, `internals`; `src/language.rs` (`Engine::new_raw` with chosen packages, all limits, no optimiser), `src/number.rs` (decimal to `Hundredths` to `Fx`), `tests/same.rs`, `examples/cost.rs` | 100,000 calculations and 1,000 functions made from a seed, with `run` inside `run`, give one hash that is written in the test, in CI on Windows and Linux, debug and release. `sleep`, `timestamp`, `eval`, `print` are refused. An endless loop, endless recursion and a doubling text end in a message, and the operations of nested runs count together. Cost: under 10 microseconds for a function with three actions, under 1 ms until an endless loop is stopped. **If the hash differs, work stops and ADR 0015 goes back to Felipe** |
| 2 | base merged | **What a kind can do.** `crates/tickora-project/src/kind.rs`: events, actions and readings on `Kind`; a setting that names an object of given kinds; seconds, percent and speed as units. `settings.rs`, `read.rs` | The pinned bytes of old levels do not change. A kind with the same action twice, or a name that is a reserved word of Rhai, is refused |
| 3 | 2 | **The kinds of this design.** `crates/tickora-project/src/engine_kinds.rs` (new, taken out of `kind.rs`), `folder.rs` for `reading` | Every default is an allowed value. The table of events, actions and readings here is compared with the code word for word. A door whose key is a note gives the message above. The starter's `save_place` and `checkpoint` open unchanged |
| 4 | 3 | **`on` in the file.** `crates/tickora-project/src/line.rs` (new), `level.rs`, `read.rs`, `write.rs`, `command.rs` | Write and read back 1,000 random levels with lines. Undo restores them exactly. An older reader's rule holds: unknown members are kept |
| 5 | 4 | **Script files in a project.** `crates/tickora-project/src/script.rs` (new), `project.rs`, `folder.rs`, `command.rs`: found, read, written, changed by commands | A new line and its new function are one step; undo takes back both, and the files on disk are byte for byte as before. A script changed by another program is not overwritten |
| 6 | 1, 5 | **Checks before play.** `crates/tickora-script/src/check.rs` (new), over what `uses.rs` (new) finds in the parsed script | Each mistake of the first table gives its message with the right line, and the level opens. The two examples here give none |
| 7 | 4 | **A project's own kinds.** `crates/tickora-project/src/kind_file.rs` (new), `folder.rs`; those who ask for the kind of an object in the editor, `tickora-level`, `tickora-collision` and `tickora-mcp`; the starter's `level.rs` | `iron_door` is found by editor, agent and game. With its file deleted, open and save leave the level byte for byte the same |
| 8 | 4 | **Order and state, without scripts.** `crates/tickora-objects`: `lib.rs`, `stages.rs`, `events.rs`, `waiting.rs`, `table.rs`, `trace.rs`, `trigger.rs`, `exit.rs`, `plan.rs`, `volume.rs`. Functions are Rust closures in the tests | Two triggers that switch each other run 10,000 ticks with a fixed list. Debug and release give the same hash. Shuffling the objects in the file changes nothing. Save and load on every tick gives the same hash |
| 9 | 6, 8 | **Scripts run.** `crates/tickora-script/src/words.rs`, `crates/tickora-objects/src/functions.rs`, and in `lamp.rs` a lamp that is lit or out, which its example needs; step 12 gives it a reach and a picture | The lamp example: lamp out 1 tick after entering, `door_slams` 90 ticks later. The limits for a function and for a tick each stop what they should. `once` is not run again after a load. Save and load on every tick |
| 10 | 8 | **Use and prompts.** `crates/tickora-play/src/interact.rs` (text no longer fixed; `looked_at` chooses by the middle of the view) and `crates/tickora-objects/src/hand.rs`. The mine and the starter keep `choose`, by rank and distance, so `power.rs` does not change | Of two things in reach the one looked at wins; none through a wall. The replay fingerprint of the mine is unchanged |
| 11 | 10 | **Door and key.** `crates/tickora-objects/src/door.rs`, `key.rs`. What a creature does with a door is step 15; its state is there already | Locked, tried, key taken, unlocked, opened: the events in that order. A door with `events` ignores Use. A door never overlaps the player in 100,000 random ticks |
| 12 | 8 | **Lights and sounds.** `lamp.rs`, `sound.rs` in the same crate | A lamp put out by a function no longer lights the player for the creature. A missing sound still finishes |
| 13 | 10 | **Notes and lamp oil.** `note.rs`, `oil.rs` in the same crate | Each test runs with `stops` and with `goes_on`. With `stops`, 600 ticks of an open note change nothing but the tick count, and a waiting call has as many ticks left as before |
| 14 | 11 | **Points without letters.** `Solids`, `Paths` and `Around` move from the starter's `solid.rs` to `crates/tickora-objects/src/way.rs`; `crates/tickora-play/src/nav.rs`: each door knows the points it closes | Points start from the placed creature. Of three doors, locking one closes only its own points. The letter cellar keeps its hashes. Two floors above each other give the warning |
| 15 | 12, 14 | **Creatures in any number.** `crates/tickora-objects/src/creature.rs`; `crates/tickora-play/src/stalker.rs` hears placed sounds | It stops at a locked door, breaks one that is set to break, opens an unlocked one, never passes one that `stops`. Eight give the same hash twice. One walks to a sound object. The mine and the starter's stalker tests are unchanged |
| 16 | 9, 10 | **Save place and checkpoint.** `crates/tickora-objects/src/saving.rs`, taking over `pass_checkpoints` and the save spot of the starter's `cellar.rs` | `times` 0 saves 1,000 times, `times` 2 twice, also after a load. A save with a call waiting, a door half open and a note read loads and gives 600 ticks with the same hashes |
| 17 | 9, 11, 13, 15, 16 | **The starter plays them.** `templates/starter/src/cellar.rs`, `level.rs`, `tuning.rs`, a new `levels/small_room.level.json` with its `.rhai`, `scenarios/` | The small room is won with the key, and lost to the creature, by scenario. The letter cellar gives its old hashes |
| 18 | 17 | **On the screen.** The starter's `look.rs`, `game.rs`, `sounds.rs`: door leaves, bulbs, message line, the note, the endings | Headless pictures of a note, a locked door and both endings match the kept ones |
| 19 | 17 | **Change while playing.** `crates/tickora-app/src/session.rs`, `running.rs`; `play.rs` and `game.rs` of the editor | A function changed in tick 300 acts from 301 with the state kept. Broken text changes nothing and is told. The session is marked with 300 |
| 20 | 6 | **The section When.** `crates/tickora-editor/src/when.rs` (new), `details.rs`, `fields.rs` | Tests press through: add a line, choose a function, once, undo, a mistake in red, Reached by |
| 21 | 20 | **Functions from lists, and renaming.** `crates/tickora-editor/src/rows.rs` (new), `crates/tickora-script/src/rows.rs` (new) | Rows to text to rows gives the same rows, and the text the same bytes, for 1,000 random functions. A function with an `if` is left alone. Renaming the lamp changes the script, and one undo takes both back |
| 22 | 20 | **How they look in the editor.** `icons.rs`, `overlay.rs`, `placing.rs`, `menus.rs`, `content.rs` of the editor, `crates/tickora-level/src/pick.rs`: icons, outlines, lines to named objects, door arc, script files in the browser | Every kind has its own icon, and a click on it selects the object. A picture for Felipe to judge |
| 23 | 7, 17 | **For agents.** `crates/tickora-mcp/src/editing.rs`, `scripts.rs` (new), `schemas.rs`, `tools.rs` | A test builds the small room with tools only, wins it, and reads why a function did nothing |
| 24 | 17 | **Limits measured.** `crates/tickora-objects/examples/cost.rs` | 1,000 objects, 4,096 lines, 256 waiting calls and 8 creatures together under 2 ms a tick at the 99th percentile on the Ryzen, with the function limit reached. If not, the limits come down and this document says so |
| 25 | nothing | **Models and sounds.** `templates/starter/art/`, `assets/`: key, note, save lantern, bulb with its origin at the light; five sounds | Every file loads without a warning. A picture for Felipe to judge |
| 26 | 18, 22, 25 | **The cellar from placed pieces.** `templates/starter/levels/cellar.level.json`, `cellar.tkc`, `scenarios/` | Won and lost by scenario on the same ways. The creature reaches every room. Pictures from the same places beside the old ones, for Felipe. Time for a tick and a frame before and after |
| 27 | 26, question 8 | **Letters go. Built**, see "Letter maps go away". Delete `templates/starter/src/layout.rs` and what reads letters in `level.rs`, `solid.rs`, `cellar.rs`, `look.rs`, `added.rs` and the starter's tests. If question 8 says so, also the kind in `tickora-project`, its mentions in `tickora-collision`, `tickora-level` and the editor's `icons.rs`, and the `tiles` object of the sample level with its tests | No `tiles` is left in the starter. A new project from `tickora-new` builds, plays and packages. The mine's hashes are unchanged |
| 28 | 19, 21, 23, 27 | **The second cellar and the small room by hand.** The cellar's level, script and scenarios, `README.md`, `AGENTS.md` of the starter | A scenario wins by key, dies, returns to the checkpoint and wins. A person builds the small room and the minutes are written here. Over ten, the slowest part is fixed |

### 0.17.0: graphs

| Step | After | What, and which files | The check that can fail |
| --- | --- | --- | --- |
| 29 | 9 | **The graph file.** `crates/tickora-project/src/graph.rs` (new), `project.rs`, `folder.rs`; the checks in `crates/tickora-script/src/check.rs` | 1,000 random graphs are written and read with the same bytes. A moved box changes only `places`. Each mistake gives the message that a script would, with the box in place of the line |
| 30 | 29 | **Graphs run.** `crates/tickora-objects/src/graph.rs` | The lamp and the door, as script and as graph, give the same events and the same hash of the objects in each tick. A script runs a graph and the other way round. A ring without a wait is stopped |
| 31 | 29 | **Boxes and wires in the editor.** `crates/tickora-editor/src/graph.rs` (new) | Tests press through: add, wire, move, delete, undo, copy. A wire that makes no sense cannot be drawn |
| 32 | 30, 31 | **Change while playing, and the running box.** `play.rs`, `graph.rs` of the editor | As step 19, for a graph. The box shown is the one in `tickora_object_events` |
| 33 | 30 | **For agents.** `crates/tickora-mcp/src/scripts.rs` | An agent mends a graph with one wrong wire through the tools. The door scare of the ROADMAP is a graph with a passing scenario |

### Side by side

| Together | Why it works |
| --- | --- |
| 1, 25 and 2 | No shared files |
| 6, 7 and 8, after 5 | Different files. 7 waits for 5, because both change `folder.rs` |
| 11, 12 and 13 | Different files. 11 and 13 wait for 10 |
| 20 and 9, after 6 and 8 | Different crates |
| 21 and 22, after 20 | Different files |
| 18, 19, 23 and 24, after 17 | Different places |

The shortest way to a level that can be won and lost is 1 to 6, 8 to 17.

## Risks

| Risk | What we do |
| --- | --- |
| Rhai does not give the same result on both systems | Step 1 finds out before anything rests on it. Its book promises nothing |
| A new version of Rhai counts operations differently | The exact version is pinned. Changing it runs step 1 again and marks old recordings |
| `internals` of Rhai, used for the checks, may change in any version | The same pin. Only `language.rs`, `uses.rs` and `rows.rs` touch it |
| Physics, saving and this work change the same starter files | Steps 1 to 13 stay out of the starter, but for its `level.rs` in step 7 |
| The names of events, actions and readings cannot change later | They are few, and Felipe can read them all in one table above before step 3 |
| The rows of the editor grow into a language of their own | They show only what the list above says. Anything more is text or a graph |
| The cellar from meshes is slower than from boxes | Step 26 measures it. If it costs too much, the pieces get simple shapes named `UBX_` in the model, which `tickora-collision` reads already |
| The player is shut in by a function with no way out | Not checked. A check of whether a level can be won is a separate piece of work |

## Smaller choices made here

Each is easy to turn round before its step is built.

| Choice | Other way |
| --- | --- |
| A trigger is a new kind beside `area` | Give `area` the events |
| A button is a trigger with a prompt | A kind of its own |
| Lights gain a state | A separate lamp kind |
| Scripts call objects by name, and by id when a name is there twice | Only ids, which nobody can read |
| A shared script cannot name objects | It can, and is checked against each level |
| Actions take no values | "Dim to 40 percent" now |
| No lists in the language | Allow them, with a limit on their length |
| `reading` is one setting for the project | Also a setting on each note |
| An event acts one tick later | In the same tick, with a guard against circles |
| One file for each project kind | One file for all |

### Open choices about animated meshes

Built as recommended and open for Felipe. What Amnesia does is from its public source, HPL2.

| Choice | Built | Other options | Why | What Amnesia does | To undo |
| --- | --- | --- | --- | --- | --- |
| A kind of its own, or the kind `mesh` (architecture) | A kind `animated_mesh` | `mesh` gains the settings and becomes a working object | A working `mesh` would change the hash and the saves of every level, and a level holds 1,000 working objects at most | Every entity can play the animations of its model | Rename the kind in the levels that use it; the state and the drawing stay |
| How an action says which animation | Three numbered ones, each with settings: `play`, `play_2`, `play_3` | Actions with a value, `play("walk")`; or a list of any length | Actions take no values anywhere yet, and the editor and the agent offer these by themselves | The script names it: `PlayPropAnimation(prop, animation, fade, loop, callback)` | Add an action with a value beside them; `play` keeps its meaning |
| Where a loop begins | At a moment made from the object's id, `starts_anywhere` on | From the seed of the game; or at `starts_at`, with the flag off | Two copies are out of step without a thought, and the same in every run and in the editor | At random, `RandomizeAnimationStart` on by default | Change the default in `animated_kind.rs` |
| The pose after the end and after `stop` | It keeps the pose it has | Back to the pose of the file | Nothing jumps, and a lid that opened stays open | At its end the same. There is no action to stop a prop | One line in `animation.rs` |
| How many moments are told | One for each animation, set on the object | Moments written into the model or into a file beside it | Nothing else to edit | A list for each animation, in the file of the entity | The setting stays when a list comes |
| Whether it is solid | No | Its first pose as a solid shape; or boxes on its bones | Solid shapes that move with bones are work on physics | Bodies in the file of the entity, joined to bones | Nothing to undo |
| A model with animations dropped into the 3D view | It becomes an `animated_mesh` | A `mesh`, with a warning, as before | The maker drops in a model that moves, and it moves. *Add > Mesh* still makes a still one, and the warning says so there | Every entity of a model with animations can play them | One function, `kind_for` in `placing.rs` |

## Open questions for Felipe

Question 6 is answered: a checkpoint waits until the hunt is over. The others are not decided. The recommended answer comes first.

| # | Question | Options | What Amnesia does |
| --- | --- | --- | --- |
| 1 | When can an exit lead to another level? Needed before step 3 | **Later, with the work on several levels (recommended).** Exits win the game now and gain a "next level" setting then; no level has to change. / **In this work.** Games of several levels sooner, but remembering every level comes first and delays doors and keys | A door to another map is its own kind of object and names the map and the place where the player arrives |
| 2 | Does the creature open doors that are not locked? You decided what it does at locked ones. Needed before step 15 | **Yes, with a noise, unless the maker sets that door to stop it (recommended).** A shut door slows it down but is no safe place. / **No, any shut door stops it.** As in the cellar today; every door becomes a hiding place | An enemy pressed against a door goes over to breaking it, locked or not, if the door can break |
| 3 | Once doors hang on a real hinge, how does a new door open if the maker sets nothing? Needed with `physics.md` step 31 | **By dragging it with the mouse (recommended).** What people know these games for. Each door can still be set to a key press. / **By a key press.** Simpler to play, and dragging is there for those who want it | By dragging |
| 4 | Where does a maker read and change the text of a script? Needed before step 22 | **In a small text panel of the editor, with the mistake shown at its line (recommended).** Nothing else to install. / **In the text program of the PC.** Less to build, but the editor has to notice changes from outside first | A text file beside the map, changed in any text program |
| 5 | When a project does not say, does the world stop while a note is read? Needed before step 3 | **It stops (recommended).** Nobody dies while reading your story. / **It goes on.** More tension, and long notes become dangerous | The game switches over to the journal and pauses the voices |
| 6 | Does a checkpoint save while a creature is hunting? Needed before step 16 | **It waits until the hunt is over (recommended).** Nobody is caught in a save that is already lost. / **It saves at once.** As built now, and simpler; a save can hold the moment before death | Its checkpoint is a place and not a save. After a death the player stands there and all enemies are switched off |
| 7 | An update of a game adds or removes a working object in a level. Does an old save of that level still open? Needed before step 16 | **No, it says which object is the reason (recommended for now).** As built for solid things, and no save opens half wrong. To be looked at again before a game is sold. / **Yes, what fits is loaded and new objects start fresh.** Players keep their saves, and a level can end up in a state nobody tested | Creates the objects that are in the save; a saved light it cannot find is only a warning in the log |
| 8 | When the cellar is rebuilt, does the engine keep the kind of object that holds a letter map? Needed before step 27 | **It goes (recommended), built.** Nothing else uses it; the coal mine has its own map in code. An old level that has one still opens, keeps it and warns. / **It stays, but is not offered for new objects.** Old projects made from the starter keep working | It has no such thing |

## Next step

The twenty places of `cargo run --release --example places -- draw DIR` and the seven pictures of `scenarios/look.json` are byte for byte what they were before the bulb had its setting; `middle_room` shows a bulb. Nobody has looked at a wire of another length from near, nor at the setting in a window. In `templates/starter`:

1. `cargo editor`, open the cellar, choose *Lamp by the oil* and drag *Wire Length*. The wire in the view follows. Take the tick away from *Hangs*: the bulb is gone and the warning says how to get it back.
2. The second cellar is on `overnight/second-cellar`. Read GitHub run 52382949095 on fe19f2fe (`gh run view 52382949095`). If the job `games` fails, the reason is in `templates/starter/tests/cellar.rs` or in the changed levels of `crates/tickora-new/tests/new_game.rs`. If it is green, the branch can be merged.
3. A person builds the small room from the list under "For the person who measures it" and writes the minutes into its table. The clicks were not tried in a window; a level with the same values was won by a scenario.
4. Not looked at yet: the open note, the pack and the words on the screen in the new cellar, and the note in Spanish.
