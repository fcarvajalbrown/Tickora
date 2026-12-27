# Many levels, one game: the details

`docs/design/remembering.md` is the plan of 0.19.0: the crossing step by step, the pack, the journal, the words of a script, the build steps. This page is its second half and no plan of its own. It holds what needed more room: the creature that follows, items and meters by exact example, notes in other languages, and which code exists. "R5" means build step 5 of that plan.

Decided by Felipe:

- Levels left behind stand still and remember everything. A creature marked for it can come along through the door, inside one running game (ADR 0018).
- Every item and every meter has one small text file of its own (ADR 0019).
- Creatures follow the way of Alien: Isolation: a director knows where the player is, the creature only senses.
- A checkpoint waits until a hunt is over, the one at a crossing too.
- A creature reaches a player over a low locked door.

Everything else here is a choice that is still open. Those met while building are under "Choices left open" at the end, the others in `notes/overnight-decisions.md`, "Many levels, one game".

## Short answer

- A level is put away whole and comes back whole. The proof is one number, the print, equal on both sides.
- A door names a level and a place in it. Nothing else.
- A creature that follows is **one creature with a body in each level it can visit**. It is in one place at a time, and the game knows which.
- It needs as long to come as its way to the door takes, and at least 3 seconds the first time. Its steps are heard behind the door all that time, nearer and nearer, from where it really is.
- Nobody tells it where the player went. It knows the door he used, because it saw or heard him use it. The rest it finds out with its eyes and ears.
- The director is one for the whole game and travels with the player. It decides when a calm creature comes to his level, and when it leaves him alone.
- Nobody stands right behind a door when the player opens it.
- An item and a meter are files; no Rust is written for either.
- A note keeps its words in the level. A language file may hold other words for it. The simulation never reads either.

## What was looked at

The tables in the plan cover Amnesia's map handler, inventory and journal, The Bunker's inventory, Unreal, and the Rust crates. This is what was read in addition, for the creature and for notes.

| Where | What it does | Here |
| --- | --- | --- |
| The Bunker, `AgentBlackboard.hps`, `SetupStalkerMapTransfer` and `DoStalkerMapTransfer` | Each map holds its own hunter. On leaving, its state, alertness and way to the player are noted; on entry the hunter of the new map gets them | Ported as an idea: a body in each level, a note that travels |
| The same, positions | The hunter stands at the same place beside the transfer area as before. That works because both maps contain the same piece of corridor | Not taken: our doors lead to places that need not look alike. The length of its way is kept instead |
| `agent_stalker.hps`, `SetupAfterMapTransfer` | One that hunts and is under 35 m away comes on at once. One that is over 25 m of way off, or was in the walls, starts in the walls and moves after 5 to 60 seconds; a calm one after 30 to 60 | A hunting one: the time follows from its way. A calm one: the director says when |
| The same, `State_MapTransfer_Update` | It runs to the door at 4 m a second through anything, with its senses off, and only then hunts, and is told where the player is | It is not in the level until it comes through, so it needs no running through walls. And it is told nothing: it searches from the door, after Alien: Isolation |
| The same, `OnTimer_PlayMapTransferEnterHoleSound` | A hunter that starts in the walls is heard going into them, 1 to 5 seconds after entry | Steps behind the door, from the first tick |
| `helper_game.hps`, `Game_DoMapChange` | 1 second of fade. A thing in the hands goes along by its name | 1 second. What is held is let go, as the plan assumes |
| `ItemHandler.hps`, `Combine`; `ItemCallbacks.hps` | A function of the map may answer first, then a table inside the game's own script | The pair stands in the item's file |
| `ItemHandler.hps`, `NameID`, `DescID`; `Prop_Readable.hps` | Items and notes hold the names of texts, never texts | Taken half: see "Notes on screen" |
| The Dark Descent, `LuxSavedGame.cpp` | An enemy is switched off when the player leaves, and still off on return | The same worry, solved by distance: see "Nobody behind the door" |
| The Dark Descent, `LuxJournal.cpp`, `LoadText` | Breaks a text into rows by the width of the page, and starts a new page at a row `[new_page]` | Ported |
| Half-Life, `dlls/triggers.cpp`, `ChangeList` | Takes along what can move, is visible from the landmark and stands in the transition volume. A thing with a `globalname` has a copy in each map, and all but one are dormant | The second half is our "one creature, many bodies", from a second game that shipped with it |
| Alien: Isolation, <https://www.gamedeveloper.com/design/the-perfect-organism-the-ai-of-alien-isolation> and <https://www.gamedeveloper.com/design/revisiting-the-ai-of-alien-isolation> | A director always knows the player and only ever names a general area. The alien "is never allowed to cheat". Out of sight in the vents it still moves, and is heard from where it is. When menace peaks it is called off. It jumps from place to place twice in the whole game, for cutscenes. **How it goes from one level of the game to the next was searched for and not found** | Both minds, the true sounds, no jumps. How it crosses is taken from The Bunker |

Paths of The Bunker are in <https://github.com/roozerxc/HPL-Scripts>, of The Dark Descent in <https://github.com/FrictionalGames/AmnesiaTheDarkDescent>, of Half-Life in <https://github.com/ValveSoftware/halflife>. All were read, none was tried in a running game.

One correction to a common reading: a review says The Bunker "freezes whenever moving between areas". It means that the picture stutters, not that the monster stops.

**Use, port or write:**

| Part | Decision | Why the others do not serve |
| --- | --- | --- |
| Remembering | Use `World::save`, `PhysicsWorld::save`, `Objects::save` | Built and tested. Amnesia's own format leaves things out |
| Following | Port the way of The Bunker, write the code | Its code is script against engine calls we do not have, in floats. No Rust crate was found that moves creatures between levels |
| Items, meters, pack | Write | The crates are made for another entity system or do not save; compared in the plan |
| Pages of a note | Port `LoadText` | It is 30 lines and proven |
| Words in other languages | Use the files of step 16.6 of the roadmap | One way for menus and for notes |

## What a level keeps and what it forgets

| Kept, to the last bit | Forgotten |
| --- | --- |
| Every placed object: open, lit, taken, read, broken, how far a door has swung | Sounds that rang out in that tick |
| Loose bodies: place, speed, sleep, what touches what. A crate in mid-air is in mid-air on return | The line of text on the screen |
| Waiting calls, with the ticks they have left | The open note, which is closed before leaving |
| The table of the level, used-up lines, events that have not run | The list of what happened, which goes on in the new level |
| Things dropped there | What the player looked at |
| Creatures: place, mode, what they gave up on, their dice | Points a creature walks on, found anew from the files |

**Time does not pass** in a level that is left. A function that `after(30, ..)` put off waits those 30 seconds again from where it was. Makers will trip over this, so `tickora_check` says it for a level where such a call can be waiting when an exit is used: "waits in cellar until the player is back".

What travels with the player, and so is the same everywhere: pack, journal, meters, values of the whole game, and where each following creature is.

## How a door names its target

Two settings on `exit`, as in the plan. An exact example, in `levels/cellar.level.json`:

```json
{
  "id": "exit-k3vd",
  "kind": "exit",
  "name": "Stairs up",
  "at": [420, 0, 100],
  "set": {
    "leads_to": "levels/attic.level.json",
    "arrives_at": "Top of the stairs",
    "prompt": "go up",
    "sound": "audio/stair_door.wav"
  }
}
```

and in `levels/attic.level.json`:

```json
{
  "id": "arrival-p8sm",
  "kind": "arrival",
  "name": "Top of the stairs",
  "at": [0, 0, 0],
  "turn": [0, 90, 0],
  "set": {"sound": "audio/stair_door.wav"}
}
```

| Setting | On | Takes | Default | Meaning |
| --- | --- | --- | --- | --- |
| `leads_to` | `exit` | a level file | none | Empty: the exit wins the game, as today |
| `arrives_at` | `exit` | text | empty | Name or id of an `arrival`. Empty: the `start` of that level |
| `followed` | `exit` | yes or no | yes | Whether a creature can come after the player this way. No for a ladder, a fall, a crawlway |
| `sound` | `arrival` | sound file | none | Played there when somebody comes through: the player, and later the creature |

The level is named by its file, not by its title, so changing a title breaks nothing. Renaming the file in the editor changes every exit that names it, in one step of undo. A saved game made before a file was renamed does not open, and says so by name.

The creature comes in where the player came in, at the arrival. So a way of no return, with no exit beside it, needs nothing more.

## The creature that follows

### Two minds, over many levels

As in Alien: Isolation, and as `docs/design/creatures.md` built it for the mine:

| | Knows | Decides |
| --- | --- | --- |
| **The director** (`tickora_play::director`) | Where the player is, in which level, and how much he has suffered lately, its *menace* | Whether a calm creature is sent to his level, and to which **area** there. When it is called off |
| **The creature** | What it sees and hears, and the door it saw or heard him use | Everything else |

The director never hands over the player's place, only an area: a ring of walking distance around him with the near part left out. That rule has a test in the mine, and it holds across levels.

The director belongs to the game, not to a level. Its menace, its rest and what the creature has learned travel with the player. So walking through a door does not reset the fear he has built up, and three quick doors do not make a tired director fresh. There is one for each name under `comes_along`; a creature without a name has one in its level, which stands still with it.

Today's director counts on tiles (`Grid`). Placed creatures walk on points (`Nodes`), which have a grid of their own beneath (`Nodes::grid`), so the counting can stay. That placed creatures get a director at all is a step of its own, R17a.

### One creature, a body in each level

`creature` gets three settings.

| Setting | Takes | Default | Meaning |
| --- | --- | --- | --- |
| `comes_along` | text | empty | A name. Bodies with the same name in different levels are one creature. Empty: it never leaves its level |
| `comes_along_when` | `hunting`, `always` | `hunting` | `hunting`: only when it hunts or searches for the player. `always`: the director may also send it after him when it is calm |
| `comes_after` | seconds, 0.5 to 60 | 3 | The least time between the player's arrival and its own |

The body holds what belongs to that level: where it starts, its speeds, its sounds. The maker places one in every level the creature may enter. **Where there is no body it cannot come,** which is how a maker makes a safe place. The Bunker does this with its tunnels.

**It is in one place.** The game keeps, for each name, the level where the creature is now. A body in any other level is absent: not drawn, not heard, not solid, catches nobody. The first body the player meets is where the creature begins.

| The player | What happens |
| --- | --- |
| Slips past it while it prowls, `hunting` | It stays. The next level is empty of it until he comes back. Being quiet is rewarded |
| The same, with `always` | It stays until the director finds that he has had quiet for long enough, then it is sent |
| Is hunted through the door | It comes |
| Is hunted, but the next level has no body for it | It stays where it was, and is there on return |
| Comes back to a level that it has left | That level is empty of it, and its body there is absent |

An action on an absent body does nothing, and `tickora_object_events` says "it is in attic". `is_awake` and `is_hunting` answer no. To bring it back, a function calls `wake` in the level where it is.

### Does it come, and when

A hunting or searching one, worked out once, in the tick of the crossing, before the level is put away:

1. The creature is awake, on, here, and has a name. The exit has `followed`. The next level has a body of that name.
2. It knows that he went: it sees him in that tick, or the exit is within `hears_to` of it, because a door is heard. If neither, it goes on searching where it is and does not come. **Who has shaken it off before the door is rid of it.**
3. Its way to the exit is found on its own points, with the doors as they stand. No way, because a door is locked against it: it does not come. A low locked door is no shelter from its arms, but it still does not let it through.
4. Ticks = length of the way divided by its speed: `hunt_speed` when it hunts, `search_speed` when it searches. For each door on the way that it has to break, `holds_for` is added.
5. Never less than `comes_after`. More than 60 seconds: it lost the trail and does not come.
6. `comes_after` is a head start, and he gets it once. If the same creature set out after him less than 30 seconds ago, through any door, it needs only as long as its way takes, and at least 61 ticks, so that the door is heard one second before. Each time it sets out, the 30 seconds begin anew.

A calm one with `always`: nothing happens at the crossing. When the director, by its ordinary count of quiet ticks, wants to send it, and it is in another level, it sets out from where it stands. Its way is then the one noted at the crossing, to the exit the player left by, at `prowl_speed`, however long that takes. It never appears out of nothing: Alien: Isolation's creature moves without a jump all game but for two cutscenes, and so does ours.

The level it leaves stands still and is not touched, or its print would no longer agree. The length of each way out of it is noted at the crossing. **What the creature did on its way, doors opened or broken and its own body gone, is done when the player returns, right after the prints were compared.** So he sees which way it took.

Example: it hunts at 390 cm a second, 20 m from the stairs. 2,000 / 390 = 5.13 seconds, 308 ticks. The player has 5 seconds in the attic. Had it been 5 m away, 1.3 seconds would become 3.

### What the player hears first

A creature that comes through a door without a warning is unfair, and one that never comes is no threat. So the wait is audible from its first tick, and what is heard is true: in Alien: Isolation too the sounds in the vents come from where the alien really is, while it is not drawn.

| When | What |
| --- | --- |
| From the first tick in the new level | Its steps, at the pace of its speed, from **behind the arrival**: as many cm back, against the direction of the arrow, as it has still to walk. Distance and walls make them faint and dull at first, then loud. No new kind of sound is needed |
| While it hunts | Its breath, from the same place |
| One second before | `sound` of the arrival: the door opens. Its noise reaches other creatures as a door does |
| It is there | It stands at the arrival, or the nearest free point within 100 cm |

- With `comes_after` the steps are slowed so that they end at the door in the last tick. Where it really is and where it is heard are then the same.
- The new level is shown before its first tick runs, so the 3 seconds are 3 seconds of play. At 240 cm a second the player walks 7 m in that time and runs 14.
- The arrival's arrow points into the room, so "behind" is always outside it.
- With captions on, "steps behind the door" stands for the sound. That comes with the captions of the roadmap, step 25.4.

### What it does when it is there

It comes through **searching, from the arrival**, also when it hunted. It has lost sight of him, and nobody tells it more.

- If it sees or hears him, it hunts at once, with `alert_sound`.
- If not, it searches around the door, and then the director may give it an area, as for any calm creature. After `gives_up_after` it prowls.
- One that the director sent goes to the area it was given.

So the 3 seconds are worth something: who gets out of sight and is quiet has escaped for now, and who stands in the light in front of the door has not. The Bunker does otherwise here. Its hunter is told where the player is when it comes through. Felipe chose the way of Alien: Isolation for creatures, so that is not taken.

**When the director calls it off,** because menace has reached its top, a creature withdraws to a far dark place in this level, as in the mine. It does not leave through a door, because the player would meet an empty level and a full one behind him without knowing why. One that is on its way when that happens still arrives, and then withdraws: its steps were heard, so it has to come.

### If the player does not wait for it

| He | Then |
| --- | --- |
| Goes back through the same door while it is on its way | He meets it. It stands on its way to the door where it had got to, in the mode it had, but never nearer than 400 cm |
| Goes on to a third level | It follows on by the same rules: it has to know that he went, and that level needs a body. Its ticks are what was left, plus its way from the arrival to the exit |
| It cannot follow to the third | It comes through and stays behind in the second, searching at the arrival |
| Reads a note, with `reading` on `stops` | It waits too: no tick passes for anybody |
| Saves by hand | The save holds it on its way. After loading it is as near as before |
| Reaches a checkpoint, the one of the crossing included | It waits until the hunt is over, as Felipe decided. **A creature on its way counts as hunting,** or he could be loaded into the same death again and again |

### Nobody behind the door

A level is put away as it is, with a creature perhaps one step behind the player. On return it would catch him in the first tick, before the picture is clear. So on **every** arrival, for every creature in that level, followed or not:

- One that is awake and has less than 400 cm to walk to the arrival is set back along its way to the nearest point that is 400 cm or more off. If there is none, to its farthest point.
- If it hunted, it now searches, and has to see or hear him anew.

This is done after the prints were compared, like the arrival of a follower. It is a change that the player never sees happen, and it is written in `tickora_object_events`.

The case "goes back while it is on its way" is the exception to the second line: that creature keeps hunting, because he heard it and went to meet it.

### For the maker, before play

| Mistake | Message |
| --- | --- |
| A name with only one body | "comes along as \"mare\", but no other level has a creature of that name, so it never leaves" (warning) |
| Two bodies of one name in one level | "cellar has two creatures that come along as \"mare\"; one creature has one body in a level" (refused) |
| It cannot stand at an arrival | "\"Top of the stairs\" in attic is where nobody named \"mare\" can walk, so it cannot follow there" (warning) |
| It is slower than a walking player | As today |
| `comes_along_when` or `comes_after` without a name | "has no name under \"comes_along\", so it stays in its level" (warning) |
| The arrow of an arrival points into a wall within 50 cm | "faces a wall; the player will look at it, and steps behind the door will come from inside the room" (warning) |

## Items

One file each, `items/<name>.item.json`. The members are those of the plan. Three exact examples.

`items/cloth.item.json`:

```json
{
  "format": "tickora-item 0",
  "label": "piece of cloth",
  "text": "Clean enough.",
  "model": "meshes/cloth.glb",
  "at_most": 6
}
```

`items/bandage.item.json`, made from two cloths, and used up on a meter:

```json
{
  "format": "tickora-item 0",
  "label": "bandage",
  "text": "Stops the bleeding.",
  "model": "meshes/bandage.glb",
  "at_most": 3,
  "gives": [{"meter": "health", "by": 35}],
  "made_from": [{"of": ["cloth", "cloth"]}],
  "sound": "audio/cloth.wav",
  "loudness": 10
}
```

`items/fuse.item.json`, needed to finish the game:

```json
{
  "format": "tickora-item 0",
  "label": "fuse",
  "model": "meshes/fuse.glb",
  "can_drop": false
}
```

- The name of the file is the name of the item: small letters, digits and `_`. It is not written inside, so the two cannot disagree.
- `label`, `text` and a note's words are what a translation replaces.
- Members are read strictly. A member that this version does not know is kept and named in the warnings, as in a level.
- Comparing all items at once is a table in the editor that reads and writes these files. ADR 0019 names it as what one file each costs. It comes with R15.

A maker who wants another key than `key` uses an item: `door` has `opens_with`, which works in every level, while `key` names a key of its own level.

## Meters

One file each, `meters/<name>.meter.json`. `meters/health.meter.json`:

```json
{
  "format": "tickora-meter 0",
  "label": "Health",
  "from": 0,
  "to": 100,
  "starts_at": 100,
  "marks": [
    {"at": 30, "going": "down", "run": "bleeding"},
    {"at": 0, "going": "down", "ends": "You bled to death."}
  ],
  "shows": [
    {"effect": "less_colour", "from": 50, "to": 0, "strength": 70},
    {"effect": "sound", "file": "audio/heart.wav", "from": 40, "to": 0}
  ],
  "on_screen": "when_it_moves"
}
```

`meters/fear.meter.json`:

```json
{
  "format": "tickora-meter 0",
  "label": "Fear",
  "from": 0,
  "to": 100,
  "starts_at": 0,
  "moves": [
    {"while": "in_the_dark", "by": 2.5},
    {"while": "in_the_light", "by": -4},
    {"while": "creature_near", "within": 900, "by": 8}
  ],
  "marks": [{"at": 80, "going": "up", "run": "hears_things"}],
  "shows": [{"effect": "dark_edges", "from": 30, "to": 100, "strength": 60}],
  "on_screen": "never"
}
```

- `by` is a second. The value is kept as whole 6,000ths, so 2.5 a second adds exactly 250 a tick and nothing is ever rounded.
- A mark is reached when the value was on one side before the tick and is on it, or past it, after. Marks are told in the order in which the value passes them. A value that starts on a mark has not reached it.
- `once` on a mark: only the first time in the whole game.
- While a creature is on its way through the door it is not in the level, so `creature_near` does not count it. `hunted` does: the player is still being hunted.

A creature's catch still ends the game. Whether it takes health instead is a choice for the game that is made, and needs a setting of `creature` that is not in this plan.

## The pack and combining

Rows, places, using, dropping, keys and the screen are as in the plan. What had to be exact to write the code:

- A row is one place. It holds one item, up to its `at_most`. Seven cloths at 6 are two rows.
- Taking fills rows that have room, first to last, then opens new ones at the end. If only part fits, that part is taken.
- Taking away empties the last row of that item first, so the order on the screen changes least.
- **Combining works on a copy.** The two are taken away, the result is put in, and only if it fits does the copy replace the pack. So no failure can lose a thing. A result may use the place that its parts have just freed.
- Two that are the same need two of it, in one row or in two.
- What is in `keeps` has to be there, and stays.
- Two results from one pair: neither works, and both files are named when the project is opened, not when the player tries.

## Notes on screen

| | |
| --- | --- |
| What is state | Which note is open (exists), which pages the journal holds. Never the words, the page number or how far it is scrolled |
| Words | In the level, as today: `title` and `text` of the note. This is the language the maker writes in |
| Other languages | A language file may hold other words for it. The window looks them up when it draws |
| Rows | Broken by the window to the width of the sheet, in the font and size the player chose |
| Pages | A row that is only `[new_page]` starts a new sheet, as in Amnesia. A sheet that is too full scrolls |

**Built in another way:** the key is the text itself, not its place. `words.md` says how and why, and lists it as a choice left open. What follows is the older plan.

A language file, as step 16.6 plans it, one for each language, `languages/es.json`:

```json
{
  "format": "tickora-words 0",
  "words": {
    "attic/note-42aa/title": "Carta del capataz",
    "attic/note-42aa/text": ["No bajes al tercer nivel.", "", "[new_page]", "El caballo sigue ahí."],
    "items/bandage/label": "venda",
    "meters/health/label": "Salud"
  }
}
```

- The key is where the text stands: level file without folder and ending, id, setting. It is made by the engine, never typed, and it survives moving or renaming the note.
- No words for a key: the original is shown. The check names what is missing in each language.
- Room: sheet, prompt and pack rows are laid out for a text half as long again as the original. A translation may have 8,000 letters where the original has 4,000.
- Nothing in the simulation depends on the language. A recording made in Spanish replays in English to the same hash. `say` in a script passes its text on, and the window translates it.

Amnesia keeps a name in the map and all words in language files, the first language included. We keep the first language in the level because a person or an agent who opens the level then reads what the note says. The price is that a corrected original can leave an old translation behind. The check compares a print of the original kept beside the translation when that is written by the editor.

## In a save, in the hash, in a replay

Beside the parts of the plan (`where`, `levels`):

| Part | Holds |
| --- | --- |
| `beings` | For each name: the file of the level it is in |
| `on_the_way` | For each creature that follows: name, mode, ticks left, speed, and the level it goes to, sorted by name |
| `head_starts_spent` | Inside `Beings`: for each name that set out lately, the ticks until `comes_after` counts again |
| `ways_out` | For each creature with a name in a level that was left: the length of its way to the exit he used, and the doors on it |
| `directors` | For each name: the director, with its menace, its rest and what it learned |

- All are of the whole game, not of a level. An absent body leaves the state of its level untouched, so **the print still agrees**. Without this rule the first follower would break the proof of the whole version.
- Hashed each tick, and only when not empty, so hashes from before stay.
- Whether it comes is worked out from state alone, in fixed point. The director uses dice of its own, so nobody else's change.
- A replay needs nothing new. The recording holds "used the exit in tick N", and all the rest follows.
- Drawn and heard only: the place of the steps behind the door. It is worked out from the ticks left.

## Limits

| Limit | Value | Past it |
| --- | --- | --- |
| Creatures on the way at once | 8, as in a level | The ones with the most ticks stay behind |
| Bodies of one name | one in a level, any number of levels | Refused |
| The longest way | 60 seconds | It does not come |
| The nearest on arrival | 400 cm of way | It is set back |

The others are in the plan.

Speed: the level that is left costs nothing. Finding one way to the exit is one search of the kind each creature does while hunting. No work for the graphics card is added, so the rule of the GTX 1080 is not touched.

## Reviewed as an opponent

What an unfriendly reader found in the first draft, and what became of it.

| Fault | Mended by |
| --- | --- |
| With a body in each level, a creature that prowls in the cellar also prowls in the attic: two monsters | One place for each name; the others are absent |
| Making a body absent by switching it off would change the state of a level that is put away, and its print | It is kept outside the level |
| Coming back to a level where the hunter was a step behind means death in the first tick | "Nobody behind the door" |
| Stepping back through the door would make the follower vanish or stand in both levels | He meets it, 400 cm off or more |
| A checkpoint at the crossing with a hunter 3 seconds behind is a loop of dying | It waits until the hunt is over |
| A way of no return has no door for the creature to come through | It comes in at the arrival |
| Steps from "behind the door" sound from inside the room if the arrow is wrong | A warning before play |
| A shut locked door in the old level would stop it there, yet it came through | The way is found with the doors as they stand |
| Combining with a full pack could eat both parts | It works on a copy |
| A player can step to and fro through one door and gain 3 seconds each time | The head start is given once in 30 seconds: point 6 of "Does it come, and when". Bots should still measure whether it is a way to win |
| A maker changes one level and every save is refused | **Not mended here.** Question 7 of `objects.md` |
| Two bodies of one creature can have different speeds | Allowed. The old body's speed counts until it is through |
| A calm creature sent after an hour would have to open doors in a level that stands still, which breaks ADR 0018 and the print | Its way is noted at the crossing; doors are opened on return, after the prints agreed |
| Being told where the player is makes hiding useless | It is told nothing and searches from the door |
| A director in each level would forget his fear at every door | One for the whole game |

## Tests

| Test | What fails it |
| --- | --- |
| Lift the player out of 1,000 random worlds and put him back | Another hash, another order of any query |
| Put away and take out, with a crate in mid-air, a waiting call, a lamp out | Another print; or the same print after the crate was moved 1 cm |
| 600 ticks after a return against 600 ticks of a copy that never left | Another hash in any tick |
| 100,000 random takes, uses, combinings and drops | Any item that appears or vanishes against a plain count |
| A meter that loses 0.01 a second for 100 minutes | Anything but exactly 60 less |
| 1,000 random item and meter files, written and read | Other bytes |
| Hunted at 20 m and 390 cm a second | It comes in any tick but the 308th. At 5 m: any but the 180th |
| To and fro through one door, five times | It needs 3 seconds again before 30 seconds have passed |
| Steps on the way, tick by tick | One that is farther than the one before, or none in the last second |
| The follower is given nothing but the arrival and an area. The player hides out of sight and hearing | It hunts, or its goal is ever his place |
| Slip past, go on, come back | It is anywhere but where it was; it is drawn or heard in two levels |
| Every pair of levels, every creature, 10,000 random crossings | A catch within 60 ticks of an arrival |
| Follower on its way, save and load on every tick | Another hash |
| A recording made in Spanish, replayed in English | Another hash |

## What is built

Built and tested in `tickora-project`, `tickora-objects`, `tickora-app` and the starter:

| Part | Where | Tests |
| --- | --- | --- |
| An `exit` with `leads_to`, `arrives_at`, `followed` and the action `leave`; the kind `arrival`; `entered` and `left` of the level; plain words for a way to nowhere | `tickora-project`: `engine_kinds.rs`, `ways.rs` | `tests/ways.rs` |
| The crossing: noted in one tick, done in the next, after the functions on `used` and `left` | `tickora-objects`: `exit.rs`, `crossing.rs`, `stages.rs`; the starter's `cellar.rs` | `tests/crossing.rs` |
| Levels put away with their prints, in the hash and in a save | `shelf.rs`, `away.rs` | `tests/crossing.rs`, the starter's `tests/store_room.rs` |
| Pack, pages read and meters of the player, in every level; the kind `item`; a door that `opens_with` an item | `item.rs`, `journal.rs`, `meter.rs` | the starter's `tests/carried.rs` |
| A creature that comes along while it hunts, heard before it is there; nobody behind the door | `coming.rs`, `following.rs` | the starter's `tests/follower.rs` |
| Use, combine, drop, read again; what is open on the screen; `has`, `count_of`, `give`, `take_away` | `tickora-objects`: `carry.rs`, `dropped.rs`; `tickora-script`: `words.rs` | `tests/carry.rs` |
| Title, pause, saves, settings, pack, journal, sheets of a letter, by keys, mouse and controller | `tickora-app`: `front.rs`, `settings.rs`, `pack_page.rs`, `journal_page.rs`, `sheet.rs`, `screens.rs`; the starter's `screens.rs` and `game.rs` | the starter's `tests/screens.rs` |
| "Loading", drawn before the long tick; no tick caught up after it | `tickora-app`: `game.rs`, `stage.rs` | `running.rs` |
| The lists for level and arrival in Details | `tickora-editor`: `leads.rs`, and the two lines in `details.rs` that call it | `tests/details.rs` |

**Not built:** groups and marks for new pages, the voice of a page read again, a limit of places set by the maker, item names in scripts checked before play, what a meter shows on the screen, words of a script for meters, values of the whole game, tasks, the calm creature that a director sends (`comes_along_when`), its breath behind the door, the doors it opened on its way in the level it left, "Go back further", joints in the print, loading ahead.

## Choices left open

Each was taken by the recommended way, so that work could go on. None is decided.

| # | Question | Taken, and why | Others | To undo |
| --- | --- | --- | --- | --- |
| 1 | What is new in the hash and in a save? | The crossing, the levels put away, who is where, and pack, pages and meters are hashed and saved **only when there are any**. So a game of one level keeps its hashes and its old saves | Always hashed: simpler, and every old save is refused | `Shelf::hash_into`, `Objects::hash_into`, `Cellar::in_level` |
| 2 | A level behind an exit is missing or cannot be read | The game is played, the warning is told at the start, and the exit is like a locked one. A maker can try a half-finished game | Refuse to start | `know_where_the_exits_lead` in the starter's `level.rs` |
| 3 | When are the other levels read? | All that can be reached are opened when the game starts, so a door is quick and a step never reads the disk. The start takes longer with each level | Only the bytes at the start, each level built when it is entered | `open_all` in the starter's `level.rs` |
| 4 | Does a level keep an own copy of what a creature did on its way out? | No: the doors it went through look untouched when the player comes back | Opened on return, after the prints were compared | nothing to undo |
| 5 | How dark, how long? | 0.3 seconds to black, half a second back to light. Amnesia takes 1.5 and HPL3 1 second | Longer hides more and tires sooner | `DARK_AFTER` in `stage.rs`, `LIGHT_AGAIN_TICKS` in the starter's `game.rs` |
| 6 | Which sound is heard in the new level? | That of the arrival, or that of the exit when the arrival has none, because the sound of the old level ends with it | Both | `arrive` in the starter's `cellar.rs` |
| 7 | Which level does "Start again" begin? | The first level of the game, as the plan says | The level he is in | `Command::Restart` in `cellar.rs` |
| 8 | A checkpoint on arrival | Yes, unless the project saves only from the menu; it waits for the end of a hunt | Only where the maker placed one | `saves` in `go_to_another_level` |
| 9 | A key | It opens doors of its own level only, also when the player comes back with it. For another level there is `opens_with` and an item | Keys work everywhere | nothing to undo |

### Choices about the screens

Taken by the recommended way as well. None is decided. Amnesia's public source was read first: its inventory stops the world, one double click uses a thing, dragging one onto another combines them, and nothing can be dropped.

| # | Question | Taken, and why | Others | To undo |
| --- | --- | --- | --- | --- |
| 10 | **Architecture.** Is an open pack or journal part of the simulation? | Yes, as an open note is: a recording has it, an agent sees it, and `reading` decides whether the world stops. It is hashed and saved only while open | The window stops the game, as in Amnesia; then an agent and a recording know nothing of it | `on_screen` in `stages.rs`, and seven commands at the end of the starter's `Command` |
| 11 | What does the chosen row belong to? | The window. Moving through a list changes no hash | State, so that an agent sees the choice | `Hints` in the starter's `game.rs` |
| 12 | A list of words or pictures? | Words, as planned; pictures need art for each item | A picture of the model beside the list | `pack_page.rs` |
| 13 | How is a thing used and combined? | Choose a row, then Use, Combine, Drop or Close. The same for keys, mouse and controller | Double click and dragging, as in Amnesia | `pack_page.rs` |
| 14 | Using an item with a function | Closes the pack, so that what happens is seen | It stays open and the function waits | `use_carried` in `carry.rs` |
| 15 | How many are dropped? | One, 70 cm ahead, or at his feet if a wall is there. It lies still | The whole row; a loose body | `drop_carried`, `place_to_drop` |
| 16 | The View button | Opens the pack; at the end it starts again. R stays | Start again on the button, the pack elsewhere | `LAYOUTS` in the starter's `game.rs` |
| 17 | Leaving a run | Start again, Main menu and Quit ask once, as in the mine | Quit at once, as before | `Page::Ask` in `front.rs` |
| 18 | Continue on the title | Goes on from the newest of the two saves; not shown without one | Always the checkpoint | `Saves::newest` |
| 19 | Does a new game begin at its title? | Yes. With `--start`, `--seed` or `--skip-menu`, and in the editor, it begins at once | Only when switched on in `tickora.json` | `HAS_MENU` and `opened` in the starter's `game.rs` |
| 20 | What does the starter carry? | A flask of oil that lights a lamp again and an empty one, both in the store room, because the only small model is a flask | Nothing, and an empty pack | `items/`, `store_room.level.json` |
| 21 | Items in a level drawn with letters | None: its player has no pack, so its recordings keep their hashes | A pack there too | `in_level` in the starter's `cellar.rs` |
| 22 | Giving and taking away in the event lists of the editor | The kind `item` has the actions `give` and `take_away`, beside `take`, so the lists and an agent's tools offer them for a placed item. `has` is a question, and the lists hold no questions yet | Rows of their own that name any item, also one that lies nowhere; that is work in the editor | the two actions in `engine_kinds.rs` |

## What a change of level costs

Measured with `what_a_change_of_level_costs` in the starter's `tests/store_room.rs`, release build, 1920x1080, on the development machine and not on a weak one. "Large" is two levels of 1,600 floors, 200 crates, 200 lamps and a creature.

| | Starter | Large |
| --- | --- | --- |
| Opening both levels at the start of the game | 121 ms | 1,830 ms |
| The tick of the change | 1.3 to 2.0 ms | 26 to 32 ms |
| The first picture of the new level | 5 to 11 ms | 3 to 5 ms |
| A usual picture | 4 ms | 3 ms |
| A save of both | 10 KB | 33 KB |

The limit in the plan is 250 ms for the tick. Before the ways of the creatures were kept with the level, the tick of the large one took 1,100 ms. "Loading" is on the screen for all of it, whatever it takes. In both, the levels use the same few models, so a level with models of its own will take longer over its first picture; that is not measured. The renderer had drawn the first level before.

## Next step

What a meter shows on the screen, with a bar and the effects of `shows` (step 11 of the plan), then `meter` and `move_meter` for scripts, and item names in scripts checked before play. After that a scene with models of its own on each side, to measure the first picture.
