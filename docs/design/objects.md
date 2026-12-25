# Objects that do something

**To be revised.** ADR 0015 replaces the stored links of this document with functions on objects (`docs/research/object-scripts.md`). Felipe has also decided: each door says how it opens and whether it needs a key; a key in the pocket works by itself; the creature stops at a locked door unless the maker sets it to break; whether the world stops while a note is read is a project setting; save places have no limit by default; the starter ends without a letter map. Build nothing from this document before it is revised.

Design only. Nothing here is built. It answers charges 1, 8 and 16 of `docs/research/engine-verdict.md` (branch `overnight/merge`): in the editor a person can place models and lights, but nothing that works, so a level can be neither won nor lost.

## Short answer

- A door, a key, a note, a trigger, a creature and the rest are **placed objects**, like a mesh is today. Any number of each. No code.
- Each kind of object has a short list of **events** (a door was opened, a key was taken) and a short list of **actions** (open, lock, light, wake).
- A **link** joins them: when *this* happens to *this object*, do *that* to *that object*. Links are stored in the level file, on the object that sends. Two extras only: a delay, and "only once".
- Links are data, not a language: no conditions, no sums, no loops. When Blueprints come (ADR 0009) they use the same event and action names, so level files do not change.
- Everything runs in ticks, in fixed point and in the order of the object ids, so a recording plays back the same and a save holds everything.

The idea comes from Frictional's level editors, which join a button to a door with a "Connected Entities" setting and no script.

## What this needs from other work

| Needed | From | State when this was written |
| --- | --- | --- |
| A person's own models and sounds, with a stand-in for a broken file | `docs/design/own-files.md`, `overnight/base` | Built on that branch |
| The state of the simulation can be written and read back | `overnight/base`, saving | Planned there, not built |
| Placed meshes are solid; the player walks among them | `docs/design/physics.md`, steps 22 to 25 | Step 22 being written |
| A creature finds its way without a letter map | `docs/design/physics.md`, steps 33 and 34 | Planned |
| Doors on a real hinge | `docs/design/physics.md`, step 31 | Planned |

Whoever builds the first step reads those branches again first. Where a name here differs from what was built, what was built wins.

ADR 0009 to 0014, the verdict and `physics.md` as cited here are on `overnight/merge`.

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
| Link | When this event, do that action to that object |

## What exists elsewhere, and what we take

### Frictional: HPL2 and Amnesia

Read in the public source, `amnesia/src/game/` of `https://github.com/FrictionalGames/AmnesiaTheDarkDescent`.

| There | What it does | Here |
| --- | --- | --- |
| `LuxProp_SwingDoor.cpp` | `Locked`, `OpenAmount`, sounds for open, close, lock and a locked try (at most every half second). Closes by itself below 10 degrees when not held | Port the settings and the pause between locked sounds. The 10 degrees come with the hinge, physics step 31 |
| `LuxProp_LevelDoor.cpp` | A door to another map, with a locked text and sound at most every 2 seconds | Port as the `exit` |
| `LuxProp_Lamp.cpp` | `Lit`; the player can light it, not put it out; on and off sounds, a fade of 1 second, flicker | Port as state on our lights |
| `LuxProp_Item.cpp` | Things to pick up, notes (`NoteText`) and lamp oil among them. Gone from the world once taken, with a sound and a message | Port as `key`, `note`, `lamp_oil` |
| `LuxArea_Script.cpp`, `LuxEntity.cpp` | Boxes that tell when something enters (1) or leaves (-1), is looked at, or is used. Each can remove itself after the first time | Port as `trigger`, with named events in place of 1 and -1 |
| `ConnectionStateChange` in `LuxEntity.cpp` | A lever or button sends -1, 0 or 1 to every connected object; a door unlocks or locks, a lamp lights or goes out. Can be inverted | Take the idea, not the numbers: see below |
| `AddUseItemCallback` in `LuxMap.cpp` | A key opens a door through a script that names the item, the door and a function | Replace with one setting on the door |
| `SetCheckPoint` in `LuxMap.cpp` | A name, a start position and a function to run after a death | Port as `checkpoint` |
| `UpdateCheckStuckAtDoor` in `LuxEnemy.cpp` | Ten times a second a stuck enemy looks for a door it is facing, then breaks it | Port the behaviour. Ours knows the door from the path, as `physics.md` says |
| `cLuxMap::Update` | Timers, then removals, then objects in list order, then lamp links. Time is counted before any timer runs, so a timer made by a timer waits for the next round | Same rule here: an event raised by an action waits for the next tick |

Why events and actions by name and not -1, 0, 1: a maker reading "state 1" has to know what 1 means for a door and for a lamp. "When opened, light" needs no table. It also fits Blueprints, where each event is a node.

### Frictional: HPL3, SOMA, Rebirth, The Bunker

| Found | Source |
| --- | --- |
| A trigger area is a box with callbacks for entering (1), leaving (-1), being looked at (with distance, delay, once) and being used (with an icon). The page is shared by SOMA, Rebirth and The Bunker | `https://wiki.frictionalgames.com/page/HPL3/Areas/Trigger_Area` |
| The Bunker's glossary calls an area an "Invisible in-game cuboid… Used as an input-output systems for the levels" | `https://wiki.frictionalgames.com/page/HPL3/Amnesia:_The_Bunker/Glossary` |
| A button opens a door with no script: the button lists the door under "Connected Entities" | `https://oldwiki.frictionalgames.com/hpl3/community/other/door-button-interaction` |
| Scripts can connect two objects, invert what is sent, and turn use off. Doors: locked, closed, blocked, open amount. Lamps: lit, flicker with times. Each can be silent or heard | `https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Scripting/Scripting_Api/` (Entity, SwingDoor, Lamp) |
| Wiring moved out of script into settings of the areas to save work; one function serves enter and leave | `https://frictionalgames.com/?p=1355` |
| Rebirth's save code has one automatic save with a "save checkpoint" flag | `https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Scripting/cLuxSaveHandler` |
| The order in which objects update cannot be known | `https://oldwiki.frictionalgames.com/hpl3/game/scripting/entities` |
| Locks open only with the right key; the creature smashes wooden doors, and players use that on purpose | From search quotes of player guides, not read in full |

The unknown update order is the one thing we must not copy. Ours is fixed.

**Not found**, after four times the searches: how The Bunker's own maps set up keys, padlocks, codes, breakable doors and the save lantern; whether a key can open a door there without script; whether time stops while the player reads a note. The private notes in `research-private/` are not on this checkout and were not read.

### Unreal and others

| There | What it does | Here |
| --- | --- | --- |
| Unreal, trigger volumes (`https://dev.epicgames.com/documentation/en-us/unreal-engine/trigger-volume-actors-in-unreal-engine`) | A box in the level; its events are added to the Level Blueprint | Same feel: select the trigger, add an event from a list |
| Unreal, Event Dispatchers (`https://dev.epicgames.com/documentation/en-us/unreal-engine/event-dispatchers-in-unreal-engine`) | The sender owns a list of who listens | Links live on the sender too |
| Fortnite's editor, direct event binding (`https://dev.epicgames.com/documentation/en-us/fortnite-creative/getting-started-with-direct-event-binding-in-fortnite-creative`) | Each device has events and functions, joined by picking the other device in a list. It replaced numbered channels | The closest thing to this design that people already use without code |
| Source and Quake | An output with a target, an input, a delay and a number of uses. Known trap: a "map loaded" relay fires again on every loaded save. From search quotes and `docs/research/ue4-usability-scripting.md` | Take delay and once. "Already done" is saved state here |
| Bevy observers, Avian sensors, Fyrox messages (`https://fyrox-book.github.io/scripting/script.html`) | Events between objects in Rust code | Nothing to take: they need code, and none is data in a level file |

### Decision for each part

| Part | Decision | Why |
| --- | --- | --- |
| What each kind can do and its settings | Port from HPL2 | Proven in the same genre |
| Links | Write our own, after HPL's connections and Fortnite's binding | No library found gives links that are data, run in fixed point, and are hashed and saved |
| Events and delays | Write our own, small | Same reason. One waiting number per link is enough |
| Boxes that notice things | Use `AreaBox` in `tickora-core` | Already there, already hashed |
| Hunting creature | Use `Stalker` in `tickora-play` | Already there and tested |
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
| `on` | yes or no | yes | An object that is off does nothing and cannot be used. It is still drawn |

**Actions every working object has:** `switch_on`, `switch_off`. Below, "common" means these two.

**Use.** The player can use an object that is on, within 130 cm, no more than 30 degrees from the middle of the view, with nothing solid between. When several qualify, the one nearest the middle of the view wins, then the nearest, then the lowest id. One button, one prompt.

**Prompts.** Every prompt below is a default. A `prompt` setting replaces it, for another language or another word.

**State, hash and save.** State lives in components of the entity store. Entities are made in the order of the ids. Each tick hashes the state, never the settings: the level file has its own hash in the recording. A save writes the state next to the object's id, so a save still opens after another object is added to the level.

**Sounds.** Each sound setting takes any sound file the project can load. Empty means no sound. A file that is missing or broken plays silence and is named in the warnings. Loudness is separate from volume: it is what the creature hears, so an object without a sound file can still give the player away.

**Models.** A model that is missing or broken shows the stand-in block, magenta and dark, at its place, and the object goes on working. It is named in the warnings. A model setting left empty draws nothing in the game.

**In the editor.** An object with a model shows it. Every working object also has an icon at its place, so an empty one can be found and clicked. A selected one shows its box, its reach and a line to each object it is linked with. Invisible things (triggers, checkpoints) show their box as an outline, never in the game.

**For an agent.** The tools `describe_kind`, `place_object`, `set_object` and `list_objects` cover every setting with no new tool. `describe_kind` also lists events and actions. While playing, `list_components`, `query` and `get_entity` show the state in the table of each kind, with the object's id. A new tool `object_events` returns the last 256 events: tick, object, event, and for each link what it did or why it did nothing ("already used", "still waiting", "the door is locked").

**Wrong settings.** A value outside its range is refused with the object's name and id, the setting and what is accepted, as today. A setting that makes no sense but can be played is a warning, and the level still opens. The tables list only the messages a kind adds.

## The kinds

New kinds: `exit`, `door`, `key`, `note`, `sound`, `trigger`, `creature`, `lamp_oil`, `save_place`, `checkpoint`. Changed kinds: `point_light`, `spot_light`. `area` stays what it is, a named box for rules of place such as "no creature here".

`lamp_oil` is not on the list in the verdict, but the cellar has flasks and cannot become placed objects without it. A button or switch is not a kind of its own: it is a trigger with a prompt, placed over a model.

### Exit

Where the player gets out.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 100, 100, 200 | The box of the way out |
| `leave_by` | `use`, `walking_in` | `use` | How the player leaves |
| `prompt` | text | climb out | Shown with `use` |
| `locked` | yes or no | no | A locked exit cannot be used until a link unlocks it |
| `locked_text` | text | It will not open. | Shown when tried while locked |
| `ending` | text | You are out. | Shown on the end screen |
| `sound` | sound file | none | Played on leaving |

| | |
| --- | --- |
| Each tick | With `walking_in`: looks whether the player's feet are inside the box |
| Events | `used`, `tried_locked` |
| Actions | `lock`, `unlock`, common |
| State | locked, on |
| Seen and heard | The end screen. The exit draws nothing: the hatch or ladder is a mesh the maker places |
| Creature | Ignores it |
| Editor | A green outline and a door-with-arrow icon |
| Messages | Warning when a level has working objects but no exit and no link to `win`: "This level cannot be won. Place an exit." |

Later, with ADR 0010, one more setting names the level to go to. Empty means the game is won, so today's levels keep their meaning.

### Door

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
| `locked` | yes or no | no | |
| `key` | a key in this level | none | The key that unlocks it. Several doors may name the same key |
| `locked_text` | text | It is locked. | Shown when tried without the key |
| `creature` | `opens`, `breaks`, `stops` | `opens` | `opens`: unlocked doors only. `breaks`: also smashes locked ones. `stops`: never gets through while it is shut |
| `holds_for` | seconds, 0.5 to 600 | 8 | How long it stands against a creature that breaks it |
| `loudness` | percent, 0 to 100 | 80 | How loud opening and shutting is to the creature |
| `open_sound`, `shut_sound`, `locked_sound`, `unlock_sound`, `break_sound` | sound file | none | |

| | |
| --- | --- |
| Each tick | A moving leaf turns one step towards its goal. If the step would push into the player, a creature or a solid thing, it waits and tries again next tick |
| Events | `opened` (starts to open), `shut` (fully closed), `unlocked`, `tried_locked`, `broken` |
| Actions | `open`, `shut`, `toggle`, `lock`, `unlock`, common. `open` on a locked door does nothing and says so in `object_events`. `lock` on an open door locks it once it has shut |
| State | locked, goal, ticks of swing, ticks it has been struck, broken, ticks until the locked sound may play again |
| Seen and heard | The leaf swings, slow at both ends. A locked try plays its sound at most twice a second |
| Prompt | "open the door", "shut the door", "unlock the door" when the player has the key, "locked" when not, "something is in the doorway" |
| Using it with the key | The first use unlocks and opens in one go |
| Creature | Opens it on its way, with the noise. When it strikes a door, each blow is a noise of 100 percent, once a second. A door that breaks is gone and never comes back |
| Without a model | The stand-in fills `width` and `height`, so the way is still blocked |
| Editor | The leaf where it starts, and an arc on the floor for the swing. An open lock or a shut lock beside the icon |
| Messages | "locked, but it has no key and no link unlocks it, so nobody can open it" (warning). "its key is \"key-x7mp\", which is not in this level". "its key is \"note-42aa\", which is a note; a door takes a key" |

In the first build the leaf moves on a set path and is solid. With physics step 31 it gets a real hinge. The settings, events and state names stay.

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
| State | `lying`, `carried` or `gone` |
| Seen and heard | It leaves the world. A line of text, "You have the cellar key", for 3 seconds |
| Prompt | "take the cellar key" |
| Creature | Hears it being taken, never touches it |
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
| State | read or not, gone or not. Which note is open is state of the player |
| Seen and heard | A sheet of paper over a dimmed picture, title and text, scrolled with the wheel or the arrow keys. Use closes it |
| While open | The world stops: creature, doors, lamp and delays. Ticks go on being counted and hashed, so recordings hold. This is question 3 |
| Prompt | "read the letter" |
| Creature | Does not notice it |
| Without a model | The stand-in, 20 cm wide |
| Editor | Page icon. The text is a large box in the Details panel |
| Messages | "its text is longer than 4,000 letters" (refused) |

The inventory and journal of 0.19.0 collect every note that was read, from the same state.

### Sound

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `sound` | sound file | needed | |
| `volume` | percent, 0 to 200 | 100 | |
| `reach` | cm, 0 to 100,000 | 1,000 | Where it can no longer be heard. 0 is the same everywhere |
| `loop` | yes or no | no | |
| `starts_playing` | yes or no | no | |
| `loudness` | percent, 0 to 100 | 0 | Above 0 the creature hears it, at the start and once a second while it plays |

| | |
| --- | --- |
| Each tick | Counts how long it has played |
| Events | `started`, `finished` (never for a loop) |
| Actions | `play` (from the start), `stop`, common |
| State | playing or not, ticks played |
| Creature | Goes to look when it hears one. This is how a maker lures it |
| With a missing file | Silence. It counts as 1 second long, so `finished` still happens |
| Editor | Speaker icon and a ring for the reach. A play button in the Details panel |
| Messages | "loops, so \"finished\" never happens, but a link waits for it" (warning) |

Its length comes from the file in whole ticks. Changing the file can change how an old recording plays, as changing a model's collision does.

Today the stalker hears only noises made by the player. It needs one change: a sound object counts as somebody worth a look.

### Trigger

A box nobody sees that notices things.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 200, 200, 200 | |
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
| State | who is inside, ticks looked at, whether this look has been told |
| Starting inside | Counts as entering, on the first tick |
| After loading a save | Who was inside is saved, so nothing happens twice |
| `looked_at` | Once for each look. Looking away and back tells it again |
| Seen and heard | Only the message |
| Editor | Yellow outline, target icon |
| Messages | "nothing is linked to it and it has no message" (warning). "waits for a creature, but this level has none" (warning) |

### Lights with a state

`point_light` and `spot_light` keep all their settings and gain these.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `lit` | yes or no | yes | |
| `fade` | seconds, 0 to 60 | 0 | Time to come on or go out |
| `flicker` | percent, 0 to 100 | 0 | How much it wavers. Only seen, never felt by the creature |
| `model` | model file | none | The lamp itself, origin where the light is |
| `glow` | model file | none | Drawn bright, only while lit |
| `by_hand` | `nobody`, `light_it`, `both` | `nobody` | What the player may do. `light_it` is what Amnesia does |
| `light_sound`, `out_sound` | sound file | none | |

| | |
| --- | --- |
| Each tick | Moves the fade |
| Events | `lit`, `put_out` |
| Actions | `light`, `put_out`, `toggle`, common |
| State | lit or not, ticks of fade |
| Prompt | "light the lamp", "put out the lamp" |
| Creature | A player standing in the light of a lit lamp is seen from far, as in the cellar now. A light out does not count |
| Editor | As now. A light that starts out shows a crossed icon, and its light is off in the view |

The brightness that is drawn is worked out for the picture and never hashed. Whether the lamp is lit, and its reach in centimetres, are fixed numbers, and only those reach the creature. `on` and `lit` are not the same: a lamp that is off keeps its light as it is and ignores the player.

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
| `catches_at` | cm, 20 to 500 | 95 | |
| `ending` | text | It found you. | |
| `alert_sound`, `breath_sound`, `caught_sound` | sound file | none | |
| `step_sound`, `step_sound_2`, `step_sound_3` | sound file | none | One at random each step |

| | |
| --- | --- |
| Each tick | Hears, sees, chooses, walks, catches |
| Events | `noticed` (begins to hunt), `lost`, `caught`, `woke` |
| Actions | `wake`, `sleep`, common. A creature that is off is not in the world: not drawn, not solid, catches nobody |
| State | place, facing, what it is doing, where it is going, ticks waited, its random numbers |
| Seen and heard | The creature. On `caught` the game is lost, or goes back to the last save |
| Several | Each decides in the order of the ids. They ignore each other's noises |
| Its look | The starter draws its own creature in every one of them. A model setting comes with moving skeletons |
| Editor | A figure of its size, a fan for what it sees and a ring for what it hears |
| Messages | "stands where it cannot walk, so it never moves" (warning). "is slower than a walking player and will not catch anyone" (warning, when `hunt_speed` is under 240) |

Until `physics.md` step 33 it finds its way on the letter map. In a level without letters the floor is an open plain to it, so walls made of models stop its body but not its plans. The warning says so: "finds its way only on a letter map for now".

### Lamp oil

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | |
| `seconds` | seconds, 1 to 36,000 | 60 | Light it gives. The starter's lamp holds 60 |
| `sound`, `loudness` | as for a key | none, 15 | |

Event `taken`. Actions common. State: there or gone. Prompt "fill the lamp". Used up at once, never carried. More than the lamp holds is lost.

### Save place

Where the player saves by hand (ADR 0014).

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `model` | model file | needed | |
| `times` | whole number, 0 to 999 | 0 | How often it can be used. 0 is no limit |
| `sound` | sound file | none | |

| | |
| --- | --- |
| Events | `saved` |
| Actions | common |
| State | times used |
| Prompt | "save", or "it has burned out" when `times` is reached |
| When | The save is written at the end of the tick, so it holds a finished tick. Links on `saved` run in the next tick, and so they also run right after that save is loaded: at the moment it holds, they had not run yet |
| Creature | Does not stop the player from saving. Saving while hunted is allowed |
| Seen and heard | "Saved" for 2 seconds. If the file cannot be written: the reason, and the save is kept in memory and tried again. The use stays counted, because a full disk must not change a recording |
| Messages | "this project saves from the menu, so this place does nothing" (warning) |

### Checkpoint

A trigger that saves by itself.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `size` | width, depth, height in cm | 200, 200, 200 | |
| `once` | yes or no | yes | |

Event `reached`. Actions `save_now`, common. State: reached or not, player inside or not. It writes to its own slot, apart from the player's saves, at the end of the tick as above. After being caught the game offers the newest of both. A checkpoint does not save while a creature is hunting: it waits until the hunt ends, so nobody is trapped in a lost game. Blue outline, flag icon.

## Links: one object makes another do something

### In the level file

A new member of an object, beside `set`. This lamp goes out when the player steps into the trigger, and a door slams a second and a half later, once.

```json
{
  "id": "trigger-m4kd",
  "kind": "trigger",
  "name": "Half way",
  "at": [600, 200, 0],
  "links": [
    {"when": "entered", "to": "spot_light-a2b3", "do": "put_out"},
    {"when": "entered", "to": "door-p9wq", "do": "shut", "after": 1.5, "once": true}
  ]
}
```

| Member | Meaning | Left out means |
| --- | --- | --- |
| `when` | An event of this object | Not allowed |
| `to` | The id of an object, or `level` | Not allowed |
| `do` | An action of that object | Not allowed |
| `after` | Seconds to wait, 0 to 3,600 | 0: the next tick |
| `once` | Only the first time | no |

The level itself has two actions, `win` and `lose`. So any event can end the game: a pit is a trigger linked to `lose`. The id `level` is reserved, and an object may not have it.

Links hold ids, so renaming an object breaks nothing. The editor and all messages show the name.

### Every event and action

| Kind | Events | Actions besides `switch_on` and `switch_off` |
| --- | --- | --- |
| `exit` | `used`, `tried_locked` | `lock`, `unlock` |
| `door` | `opened`, `shut`, `unlocked`, `tried_locked`, `broken` | `open`, `shut`, `toggle`, `lock`, `unlock` |
| `key` | `taken`, `used` | `take` |
| `note` | `read`, `closed` | `show` |
| `sound` | `started`, `finished` | `play`, `stop` |
| `trigger` | `entered`, `left`, `looked_at`, `used` | none |
| `point_light`, `spot_light` | `lit`, `put_out` | `light`, `put_out`, `toggle` |
| `creature` | `noticed`, `lost`, `caught`, `woke` | `wake`, `sleep` |
| `lamp_oil` | `taken` | none |
| `save_place` | `saved` | none |
| `checkpoint` | `reached` | `save_now` |
| the level | none | `win`, `lose` |

These names are a promise. Once a release has them they are not renamed, because level files and Blueprints use them.

### Rules

1. An event raised in one tick is acted on in the next. So two doors that open each other cannot hang the game; they take turns, a tick apart.
2. An action that changes nothing raises no event. Opening an open door is silent. This ends most circles by itself.
3. A link waits for one thing at a time. If its event comes again while it waits, that one is ignored and `object_events` says so. So a link needs one number of state, and nothing can pile up.
4. `once` is used up when the link begins to wait. That is saved, so loading a save never runs it again.
5. An object that is off sends nothing and does nothing, except `switch_on`. A link that already waits still runs.
6. No action takes a value. "Dim to 40 percent" is for Blueprints, or for two lamps.

### Editing links

- The Details panel gets a section **When**. Each row reads as a sentence: "When *entered*, *put out* *Corridor lamp* after *0* seconds, *only once*". Each part is a list of what is allowed, so a wrong pair cannot be picked.
- The object is chosen by name with a search, or with a pointer button and a click in the view.
- A second list, **Reached by**, shows links that come from other objects. A click selects the sender.
- One change to the links is one step of undo.
- Deleting an object that others are linked to is allowed. The links stay and are shown in red, so undo or a new target repairs them.
- Copies: links between objects copied together point to the copies. Links to anything else stay as they were.

### What a wrong link reports

A wrong link is a warning, the level opens, and that link does nothing.

| Mistake | Message |
| --- | --- |
| No such object | the link 2 of "Half way" (trigger-m4kd) goes to "door-p9wq", which is not in this level |
| No such event | … waits for "opened", which a trigger does not have; it has entered, left, looked_at and used |
| No such action | … tells the spot_light "Corridor lamp" to "open"; it can light, put_out, toggle, switch_on and switch_off |
| A kind nobody knows | … goes to "Statue", of the unknown kind "statue" |

A link that is not written as a link at all, such as text for `after`, is refused like any wrong value today.

### The way to Blueprints

- A Blueprint gets one node for each event and one for each action, made from the same table in `Kinds`. Nothing is listed twice.
- It listens beside the links. It does not replace them and it is not stored in the object, so level files stay as they are.
- In a tick the links go first, then the Blueprints, in the order of their file names. Actions from both go through the same door, so the rules above hold for both.
- An editor command can later turn the links of one object into a Blueprint, for a maker who has outgrown them.
- What links cannot do on purpose, and Blueprints will: conditions, counting ("both levers"), random choice, values.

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
  }
}
```

- `from` names a kind of the engine. The new kind has its settings, events, actions and behaviour. `set` gives new defaults.
- It appears in the editor's list of things to place, in `describe_kind` and in the game, because all three read `Kinds`.
- A level writes only what differs from the default, as now. So changing `swing_time` here changes every iron door that did not set its own. That is the point of it.
- `"settings"` adds settings of its own, for a game's Rust code or a later Blueprint to read: name, `takes`, `unit`, `default`, `help`, in the words `describe_kind` already uses.
- `"from": "nothing"` makes a kind that only has its own settings. The engine keeps and shows it, and the game's code gives it meaning.
- A kind cannot build on another project kind in the first version.

| Mistake | What happens |
| --- | --- |
| A file that cannot be read | Warning with file and reason. Objects of that kind are kept as an unknown kind and nothing in the level is lost |
| The name of an engine kind | "door is a kind of the engine; choose another name" |
| `from` an unknown kind | Lists the kinds of the engine |
| A default that is not allowed | Names the setting and what is accepted |

## The order inside a tick

It follows the order in `physics.md` and adds two stages, 2 and 8.

| Stage | What happens |
| --- | --- |
| 1 | Inputs of the player: look, move, use. Use acts at once |
| 2 | Links: every object by id, every link by its place in the list. Waiting links count down and act. Then links whose event was raised in the last tick act or begin to wait |
| 3 | Doors, lamps and sounds move one step, by id |
| 4 | Physics |
| 5 | The player moves; the lamp burns |
| 6 | Creatures, by id: hear, see, choose, walk, catch |
| 7 | Impacts and steps become noises for the next tick |
| 8 | Exits, triggers and checkpoints look who is where, by id |
| 9 | The end of the game, if any. The state is hashed. A save that was asked for is written |

- Events of stages 1 to 8 go into one list, in the order they happened. The next tick's stage 2 reads that list. The list is state: hashed and saved.
- The first ending stands. A player who uses the exit in the tick in which the creature would catch him has won.
- While a note is open only stages 1 and 9 run.
- Nothing depends on the order of the file, the time of day or the number of threads.

If physics settles on another order when it is built, stages 4 to 7 follow it. Stages 2, 8 and 9 keep their places around them.

## Levels that exist already

- The format stays `tickora-level 0`. Links and new settings may be left out, and their defaults keep today's meaning: lights are lit, areas do nothing.
- A level with nothing new is written back byte for byte the same. `crates/tickora-project` already pins such bytes in a test.
- An older Tickora that opens a newer level keeps the new objects and the links and warns, because unknown kinds and members are kept today.
- Letter maps go on working. The letters M, E, D, d and o make the same working objects at load, with ids from the map and the tile, such as `tiles-map-r3c7`. A level may mix both. Letters no longer need exactly one door.
- A door that stands on a letter map also closes the tile under it, so the creature's path knows it.
- A menu entry, "Turn letters into objects", replaces those letters with placed objects in one step of undo. Rock and floor stay letters.
- Recordings made before this do not play in the new starter, because its state is different. The starter's three scenarios are recorded again. The mine does not use any of this and its hashes must not change.

## Limits

First values, chosen by judgement. Step 15 measures them, and they change if the numbers say so.

| Limit | Value | What happens past it |
| --- | --- | --- |
| Working objects in a level | 1,000 | Refused, with the count |
| Links on one object | 64 | Refused |
| Links in a level | 4,096 | Refused |
| Creatures | 8 | Refused |
| Text of a note | 4,000 letters | Refused |
| Keys carried | no limit | |
| Lights drawn at once | as now: the 12 nearest of each kind, two with shadows | The far ones are not drawn. Their state still counts |

A model for a door or lamp costs what a mesh costs today. Nothing here adds work for the graphics card beyond the models and lights a maker places, so the GTX 1080 rule is not touched.

## A small room that can be won, in under ten minutes

The times are guesses. Step 17 measures them with a person who has not done it before.

| Minute | What the maker does |
| --- | --- |
| 0 | New project from the starter. Open the level "Empty room" |
| 1 | Delete one wall. Put a floor, a ceiling and three walls behind the gap |
| 3 | From the list, place a **door** in the gap. In Details: `model` door_leaf, `locked` yes |
| 4 | Place a **key** in the far corner. Back on the door, choose it under `key` |
| 5 | Place an **exit** behind the door |
| 6 | Place a **note** by the start and write "The key is in the dark corner." |
| 7 | Place a **trigger** around the key. Under When: "When entered, put out Ceiling lamp" |
| 8 | Press Play. Try the door: "It is locked." Take the key, open the door, leave: "You are out." |
| 9 | Save |

An agent does the same with `place_object` and `set_object`, then plays it with `step` and reads `object_events`.

To lose there too, link a trigger to `lose`. A creature belongs in this room only once it finds its way without letters (`physics.md`, step 33).

## The cellar as placed objects

First the same cellar: rock, floor and stacks stay letters; the start, the creature, the exit, the door and every flask become placed objects at the same places, and the two lamps get their bulbs as `model` and `glow` in place of the starter's code. It must be won and lost by the same routes as before.

Then a second change shows what the engine can do, since every new project begins here: the door is locked and its key lies elsewhere, a note says where, one lamp goes out by a trigger, a save place stands near the start and a checkpoint lies behind the door.

Missing for that, and to be made: models of a key, a note and a save lantern; sounds of a locked door, a lock turning, a key, paper and saving. The bulb and its glow are exported again with their origin at the light.

## Build steps

Each fits one agent sitting. "After" is what must be finished and merged. The behaviour goes in a new crate, `crates/tickora-objects`, on top of `tickora-core`, `tickora-audio`, `tickora-play` and `tickora-project`. Why a crate: `tickora-play` must not read levels, `tickora-level` needs the renderer, and leaving it in the starter would copy it into every new project.

| Step | After | What, and which files | The check that can fail |
| --- | --- | --- | --- |
| 1 | own files merged | **Kinds.** `crates/tickora-project/src/kind.rs`, `settings.rs`, `read.rs`: a setting that names another object of a given kind; seconds, percent and speed as units; events and actions on a kind; all kinds of this design | The pinned bytes of old levels do not change. Every kind's defaults are allowed values. A door whose key is a note gives the message above |
| 2 | 1 | **Links in the file.** `crates/tickora-project/src/link.rs` (new), `level.rs`, `read.rs`, `write.rs`, `command.rs` | Write and read back 1,000 random levels with links. Each mistake in the table gives its message and the level opens. Undo restores the links exactly |
| 3 | 1 | **A project's own kinds.** `crates/tickora-project/src/kind_file.rs` (new), `folder.rs`; the callers of `Kinds::engine()`: `crates/tickora-editor/src/open.rs`, `crates/tickora-mcp/src/desk.rs`, `editing.rs`, `templates/starter/src/level.rs` | `iron_door` is found by editor, agent and game. With its file deleted, open and save leave the level byte for byte the same |
| 4 | 2 | **Links run.** `crates/tickora-objects`: `lib.rs`, `links.rs`, `stages.rs`, `trigger.rs`, `exit.rs`, `trace.rs` | Two triggers that switch each other run 10,000 ticks with a fixed list. Two runs, and debug and release, give the same hash each tick. Shuffling the objects in the file changes nothing |
| 5 | 4 | **Use and prompts.** `crates/tickora-play/src/interact.rs` (text no longer fixed, choice by the middle of the view), `crates/tickora-objects/src/hand.rs`, and the callers in `crates/tickora-mine` | Of two things in reach the one looked at wins; none through a wall. The replay fingerprint of the mine is unchanged |
| 6 | 5 | **Door and key.** `crates/tickora-objects/src/door.rs`, `key.rs` | Locked, tried, key taken, unlocked, opened: the events in that order. A door never overlaps the player in 100,000 random ticks |
| 7 | 5 | **Lamp, sound, note, oil.** `lamp.rs`, `sound.rs`, `note.rs`, `oil.rs` in the same crate | A lamp put out by a link no longer lights the player for the creature. With a note open nothing but the tick count changes. A missing sound still finishes |
| 8 | 4 | **Creatures in any number.** `crates/tickora-objects/src/creature.rs`; `crates/tickora-play/src/stalker.rs` hears placed sounds | Eight creatures give the same hash twice. One walks to a sound object. The mine and the starter's stalker tests are unchanged |
| 9 | 6, 7, 8; physics 22 to 25 for rooms made of models | **The starter plays them.** `templates/starter/src/cellar.rs`, `level.rs`, `layout.rs`, `parts.rs`, `tuning.rs`, `levels/cellar.level.json`, `scenarios/` | The converted cellar is won and lost by scenario. The old letter cellar gives the same outcome at the same tick as the converted one |
| 10 | 9 | **On the screen.** `templates/starter/src/look.rs`, `game.rs`, `sounds.rs`: door leaves, bulbs, message line, the note, the endings | Headless pictures of a note, a locked door and both endings match the kept ones |
| 11 | 2 | **Links in the editor.** `crates/tickora-editor/src/details.rs`, `fields.rs`, `links.rs` (new) | Tests press through: add, choose by click, delay, once, undo, delete the target, copy both |
| 12 | 11 | **How they look in the editor.** `icons.rs`, `overlay.rs`, `placing.rs`, `menus.rs` of the editor, `crates/tickora-level/src/pick.rs`: icons, outlines, link lines, door arc, "Turn letters into objects" | Every kind has its own icon. Converting the letters of the cellar gives the level of step 9. A picture for Felipe to judge |
| 13 | 9 | **For agents.** `crates/tickora-mcp/src/editing.rs`, `schemas.rs`, `tools.rs`: events and actions in `describe_kind`, `object_events` | A test builds the small room of this document with tools only, wins it, and reads why a link did nothing |
| 14 | 9, and saving on `overnight/base` | **Save place and checkpoint.** `crates/tickora-objects/src/saving.rs`, the starter's `game.rs` | Save with a link waiting, a door half open and a note read; load; 600 ticks with the same hash each tick. No trigger or `once` link runs twice |
| 15 | 9 | **Limits measured.** `crates/tickora-objects/examples/cost.rs` | 1,000 objects, 4,096 links and 8 creatures together under 1 ms a tick on this machine. If not, the limits come down and this document says so |
| 16 | nothing | **Models and sounds.** `templates/starter/art/`, `assets/`: key, note, save lantern, bulb with its origin at the light; five sounds | Every file loads without a warning. A picture for Felipe to judge |
| 17 | 10, 12, 14, 16 | **The second cellar and the small room.** `templates/starter/levels/`, `scenarios/`, `README.md` | A scenario wins by key, dies, returns to the checkpoint and wins. A person builds the small room and the minutes are written here. Over ten, the slowest part is fixed |

Side by side:

| Together | Why it works |
| --- | --- |
| 1 and 16 | No shared files |
| 2 and 3, after 1 | Different files, except `lib.rs` of the crate |
| 4 and 11, after 2 | Different crates |
| 5 and 8, after 4 | Both touch `tickora-play`, different files |
| 6 and 7, after 5; 8 may still run | Different files |
| 10, 13 and 15, after 9 | Different places |
| 12 and 14 | 14 waits until 10 is merged, because both change the starter's `game.rs` |

If saving is merged before step 4, every step from 4 on also writes and reads its own state and tests it, and step 14 shrinks to the two kinds.

The shortest way to a level that can be won and lost is 1, 2, 4, 5, 6, 7, 8, 9.

## Risks

| Risk | What we do |
| --- | --- |
| Saving, physics and this work change the same starter files | Steps 1 to 8 stay out of the starter, but for one line in step 3. Step 9 begins after the others are merged |
| A creature in a room made of models walks at walls until physics step 33 | A warning in the editor. The cellar keeps its letter map until then |
| The names of events and actions cannot change later | They are few, and Felipe can read them all in one table above before step 1 |
| Links grow into a bad programming language | The six rules. Anything more goes to Blueprints |
| The player is shut in by a link with no way out | Not checked. A check of whether a level can be won is a separate piece of work |

## Smaller choices made here

Each is easy to turn round before its step is built.

| Choice | Other way |
| --- | --- |
| A trigger is a new kind beside `area` | Give `area` the events |
| A button is a trigger with a prompt | A kind of its own |
| Links are a list of sentences in Details | A drawn graph with lines and boxes |
| Lights gain a state | A separate lamp kind |
| A checkpoint waits until a hunt is over | Saves at once |
| An event acts one tick later | In the same tick, with a guard against circles |
| One file for each project kind | One file for all |

## Questions for Felipe

None of these is decided.

**1. How does the player open a door?**

- **A key press first, dragging by hand once doors have real hinges (recommended).** You get doors that work soon. Later the player pulls them with the mouse as in Amnesia, and your levels stay the same.
- **Only ever a key press.** Less to build, but one of the things people know Amnesia for is missing.
- **Dragging from the start.** Nothing is done twice, but no level can use a door until physics step 31.

**2. What does the creature do at a locked door?**

- **It stops, unless the maker sets that door to break (recommended).** A locked door is safe by default, and you choose the doors that are not. Player guides describe both kinds in The Bunker.
- **It always breaks doors in the end.** More fear, but no safe room anywhere.
- **It never breaks them.** Simplest and fair, and easy for a player to abuse.

**3. Does the world stop while the player reads a note?**

- **It stops (recommended).** Nobody dies while reading your story, and slow readers are not punished.
- **It goes on.** More tension, and long notes become dangerous. We could not find out what The Bunker does.
- **Each project chooses.** One more setting, and both ways to test for good.

**4. How is a key used?**

- **By itself: with the key in the pocket, using the door unlocks it (recommended).** It works before there is an inventory, and nobody searches a list with a monster behind them.
- **The player takes it out and uses it on the door, as in Amnesia: The Dark Descent.** Closer to that game and allows wrong keys, but has to wait for the inventory of 0.19.0.

**5. How often can the player save at a save place?**

- **As often as they like, and the maker can set a number (recommended).** Kind to a first game, and a strict one is a single setting away.
- **A few times by default.** Each save becomes a choice, but a new project may frustrate the first person who tries it.

**6. What happens to the letter map of the cellar?**

- **Walls and floor stay letters; everything that works becomes a placed object (recommended).** The creature needs the letters to find its way until physics step 33.
- **No letters at all, once step 33 is there.** The first level people open is then built just as they would build theirs. More work, and the cellar is redone twice.

**7. When does an exit lead to another level?**

- **Later, with the work on several levels (recommended).** The exit wins the game now and gains a "next level" setting then. No level has to change.
- **In this work.** Games of several levels sooner, but remembering every level needs saving finished first, and it delays the doors and keys.
