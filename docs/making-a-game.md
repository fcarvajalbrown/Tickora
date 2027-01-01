# Making a game

This page takes you from a copy of the engine to a small room that can be won and lost, and then to a folder you can give to someone. You place things in the editor and say with clicks what happens. A script is only needed for more than that. No Rust.

You need [Rust](https://rustup.rs) 1.96 or newer; on Windows that includes the Visual Studio C++ Build Tools. The last step also needs Python 3.11 or newer.

**The editor reads your files again** once you have saved a level, a script, a material, an item, a picture or a model in another program, and says so in the status bar. That is one step, which Ctrl+Z takes back; only a picture or a model is no step. If you changed the same setting in the editor and have not saved it, the editor shows both and asks which one stays. A picture, a model, a material or a sound is seen or heard at once, also while the game plays in the 3D view; a broken one keeps the last good one and the status bar says so, and so does one deleted while the game plays, until the game ends. Three things need more: what is solid about a changed model waits for the next Play, a file in `kinds/` is used when you open the project again, and *Play in Window*, Alt+Shift+P, has new files when you start it again.

**The editor makes backups by itself,** in `work/editor/backups` of your game: when it opens the project, before each Play, before it saves, and 10 seconds after a change you have not saved. If the editor or the PC stops, open the project again and choose *Bring It Back*; nothing is written to your files until you save. *File > Backups...* lists the older copies and brings one back, after a question. The newest 20 of your own stay, then the last one of each day for 30 days, and as many again of what an agent wrote and of what another program wrote. What an agent took away from your unsaved work, and what you deleted or renamed yourself in the panels *Item* and *Meter*, stays 30 days. All together it is up to 500 MB: above that the oldest go sooner, but one copy of each file and your own last version of it always stay. Pictures, models, sounds and Rust code are not in them: keep those in git.

**A project made with an older Tickora** opens after a question: the editor lists what it would change, and nothing happens before you press *Convert and Open*. A copy of the whole project, without its assets, is kept first and never removed by itself. A project of a newer Tickora is not opened and not touched. Without the editor, `convert_project` does the same ([old-projects.md](design/old-projects.md)).

**If your own Rust code never returns,** for instance from a loop that does not end, the editor freezes while the game plays in the 3D view, because nothing can safely stop it. End the program and open the project again: what you had not saved was kept when Play began, and *Bring It Back* returns it. *Play in Window*, Alt+Shift+P, runs the game as a program of its own, so only that one freezes; use it while you work on code that loops.

## 1. Make the game and open it

From the engine's folder:

```
cargo run -p tickora-new -- drowned-chapel
cd ../drowned-chapel
cargo editor
```

The first command writes the folder `drowned-chapel` beside the engine's. The last one builds the engine and the editor, which takes some minutes the first time, and opens the game's own editor.

**It worked when** a window shows a stone cellar in the 3D view, the list of its objects (the Outliner) and the settings of what is selected (Details).

**If Play is grey** and says "Only the editor of a game can play it", you opened `tickora-editor`, which knows no game. A game made with its *New Project...* is a normal one: close the window and run `cargo editor` in the game's folder. *An empty room* there opens that room once, and the game still begins in the cellar until you say otherwise ([step 9](#9-make-the-folder-to-share)).

## 2. Take the empty room as your own

The cellar is a finished level of 356 objects. Start from the empty room instead: it is easier to see what you did.

1. *File > Open Level > levels/empty_room.level.json*.
2. *File > Save Level As...*, name it `Flooded room`, press Enter.
3. Press Play, or Alt+P, and click in the view. Walk with W A S D and the mouse. Esc stops the game.

**It worked when** the status bar says "Saved levels/flooded_room.level.json" and you can walk in a lit room of 8 by 8 metres.

**If the keys do nothing** while the game runs, click in the view. Shift+F1 gives you the mouse back without stopping the game.

To fly in the 3D view, hold the right mouse button and use W A S D, E and Q. F goes to what is selected. F1 lists every key.

### A room of your own from simple shapes

You need no models for the first rough version of a room.

1. Right click on the ground, **Add**, **Box Shape**. Under **Size** in Details type 600, 600 and 20, and set **Location** Z to -20: a floor with its top at 0.
2. Add another box for a wall, 20 by 600 by 250. Or press the Size tool and pull a handle: that side moves in grid steps and the opposite side stays.
3. Add a third box where the doorway should be, thicker than the wall, 100 wide and 210 high, and tick **Hole**. It is cut out of the wall.
4. **Stair Shape** and **Wedge Shape** rise the way they face. Keep a step at 30 cm or lower, or the player cannot climb it.
5. Put a material on a shape as in step 6. **Picture Size** says how many centimetres one picture covers.

Press Play and walk through it. `docs/design/room-shapes.md` has all the settings.

### Light that comes back from the walls

A lamp alone leaves the corners black. Bake the light that floor and walls throw back:

1. Right click on the floor, **Add**, **Light Box**. Under **Size** type the size of the room, wall to wall and floor to ceiling.
2. **Edit**, **Bake Light**. You can go on working; the status line shows the share that is done.
3. Click the World in the Outliner. Its first line says `Light: baked`, and `Light: older than the level` after you moved a wall or a lamp. Then bake again.

`docs/design/bake-light.md` has the settings and the same as a command.

## A first scare, with clicks only

The player walks in, the door falls shut, the lamp goes out and something sounds. No text file is touched.

What you add lands where the middle of the 3D view looks, or under the mouse with a right click on that place.

1. Look at the floor two metres from where the player starts. *Add > Trigger*. An orange box shows: nobody sees it in the game, and it notices who walks into it. Press F2 and name it `Trap`.
2. *Add > Door > meshes/door_leaf.glb*, on the floor elsewhere in the room. In Details, name it `Door` and tick *Starts Open*. The lamp called `Light` is there already.
3. *Add > Sound > audio/lamp.wav*, anywhere. Name it `Bang`.
4. Select `Trap`. In Details, under **When Something Happens**, press **+ Add an event** and choose *Entered*. Tick *Only the first time*.
5. Press **+ Do something**, then *Door > Shut*. Again **+ Do something**, *Light > Put Out*. Again, *Bang > Play*.
6. Press Play and walk into the box.

**It worked when** the door swings shut, the room goes dark and the sound plays as you walk in. In the 3D view, a dashed line goes from the selected trigger to each thing it changes, with what it does written on it.

![The trigger Trap in the editor, with its steps in Details and a line to each thing it changes](design/editor-events.png)

The steps run from top to bottom. *Wait* puts off all that stands below it, *Show words* shows the player a line for 4 seconds, and *The player* ends the game. *Only if* lets what stands below it happen only when a lamp is lit, a door is shut, the player has the key, carries an item, or something happened before, and *If not, do* says what is done instead. Both lists of a step can be changed, the cross-hair beside the first takes a click on the thing itself, where it stands, the small arrow moves it up and the cross removes it. Select the door, and *Changed By* says who moves it; a click there goes to it. Ctrl+Z takes back one change at a time. All this can be changed while the game plays in the 3D view: it acts at once, and Details names what waits for the next Play.

**If a step is yellow**, what it names is no longer in the level, and the words under it say so. Choose another in its list. A new name for an object is followed by itself.

## 3. A door with a key, a way out, a creature and a trigger

*Add* in the right-click menu lists all of these. A door, a key, a note, lamp oil and a sound ask for their file first, and the rest is set in Details. To save you some clicks, paste them this time. What you copy in the editor is text, and this is such a text: a short passage behind the east wall, a locked door, a key in the far corner, a way out, a sleeping creature, and a box around the key that notices the player.

1. Type `smc7` in the Outliner's search field. Select the one wall it finds and press Delete. Clear the search.
2. Copy this whole block, click in the 3D view, and press Ctrl+V:

```json
{
  "format": "tickora-level 0",
  "objects": [
    {"id": "mesh-aaaa", "kind": "mesh", "name": "Doorway", "folder": "Passage", "at": [800, 300, 0], "set": {"mesh": "meshes/doorway.glb"}},
    {"id": "mesh-aaab", "kind": "mesh", "name": "Floor", "folder": "Passage", "at": [900, 300, 0], "set": {"mesh": "meshes/floor.glb"}},
    {"id": "mesh-aaac", "kind": "mesh", "name": "Floor", "folder": "Passage", "at": [1100, 300, 0], "set": {"mesh": "meshes/floor.glb"}},
    {"id": "mesh-aaad", "kind": "mesh", "name": "Ceiling", "folder": "Passage", "at": [900, 300, 0], "set": {"mesh": "meshes/ceiling.glb"}},
    {"id": "mesh-aaae", "kind": "mesh", "name": "Ceiling", "folder": "Passage", "at": [1100, 300, 0], "set": {"mesh": "meshes/ceiling.glb"}},
    {"id": "mesh-aaaf", "kind": "mesh", "name": "Wall", "folder": "Passage", "at": [900, 200, 0], "turn": [0, 90, 0], "set": {"mesh": "meshes/wall_a.glb"}},
    {"id": "mesh-aaag", "kind": "mesh", "name": "Wall", "folder": "Passage", "at": [1100, 200, 0], "turn": [0, 90, 0], "set": {"mesh": "meshes/wall_a.glb"}},
    {"id": "mesh-aaah", "kind": "mesh", "name": "Wall", "folder": "Passage", "at": [900, 400, 0], "turn": [0, -90, 0], "set": {"mesh": "meshes/wall_a.glb"}},
    {"id": "mesh-aaaj", "kind": "mesh", "name": "Wall", "folder": "Passage", "at": [1100, 400, 0], "turn": [0, -90, 0], "set": {"mesh": "meshes/wall_a.glb"}},
    {"id": "mesh-aaak", "kind": "mesh", "name": "Wall", "folder": "Passage", "at": [1200, 300, 0], "turn": [0, 180, 0], "set": {"mesh": "meshes/wall_a.glb"}},
    {"id": "door-aaaa", "kind": "door", "name": "Door", "at": [800, 300, 0], "turn": [0, 180, 0], "set": {"model": "meshes/door_leaf.glb", "leaves": "both", "width": 172, "height": 212, "locked": true, "key": "key-aaaa", "open_sound": "audio/door_open.wav", "shut_sound": "audio/door_close.wav"}},
    {"id": "key-aaaa", "kind": "key", "name": "Door key", "at": [650, 650, 5], "set": {"model": "meshes/things/key.glb", "label": "door key"}},
    {"id": "exit-aaaa", "kind": "exit", "name": "Way out", "at": [1140, 300, 100]},
    {"id": "creature-aaaa", "kind": "creature", "name": "Sleeper", "at": [120, 680, 0], "turn": [0, -45, 0], "set": {"asleep": true, "alert_sound": "audio/creature_alert.wav", "breath_sound": "audio/creature_breath.wav", "step_sound": "audio/creature_step_1.wav", "step_sound_2": "audio/creature_step_2.wav", "step_sound_3": "audio/creature_step_3.wav"}},
    {"id": "trigger-aaaa", "kind": "trigger", "name": "Around the key", "at": [650, 650, 100], "set": {"size": [300, 300, 200]}, "on": [{"when": "entered", "run": "darkness", "once": true}]}
  ]
}
```

3. Press Play. Walk to the door and press E, take the key in the far corner, come back, press E, go to the end of the passage and press E.

**It worked when** the door first says "It is locked.", then opens, and the end screen says "You are out."

Every paste gives each object a new id. A door that is copied together with its key opens with the new key; a door that is copied alone keeps the key it had. *Key* in the Details of a door lists the keys of the level by name.

**If the passage stands a little beside the gap**, the old wall was still there. Ctrl+Z, delete the wall, paste again.

`levels/small_room.level.json` is almost the same room, finished, to compare with. Every kind and setting is in [objects.md](design/objects.md#the-kinds); the help of each field shows when the mouse rests on its name.

## 4. A lamp

1. Right-click the floor near the key, *Add > Point Light*. It hangs one metre above that place.
2. Press F2 and name it `Corner lamp`.
3. In Details, pick a *Color* and raise *Intensity* to 3.

**It worked when** the corner takes that colour at once.

**If nothing changes**, the view is drawn without lights: Alt+4 brings them back.

## 5. A script

The trigger already runs steps called `darkness` when the player enters, and Details says that they are in no script yet. *Start them here* begins them with clicks, as in the first scare. This time write them as text, which can also count. *Window > Script* shows it in the editor, with colours and the line of a mistake.

1. Press Ctrl+S.
2. In a text program, make the file `levels/flooded_room.rhai`, beside the level and with the same name:

```rust
fn darkness(me, who) {
    object("Light").put_out();
    object("Corner lamp").put_out();
    say("The lamps are out.");
    after(4, "it_wakes");
}

fn it_wakes(me, who) {
    object("Sleeper").wake();
}
```

3. Save it and go back to the editor. The status bar says "Read levels/flooded_room.rhai again". Press Play and go to the key.

**It worked when** both lamps go out, the line shows for 4 seconds, and then the creature wakes. F lights your own lamp, E on the door still gets you out, and if it catches you the end screen says "It found you."

**If nothing happens**, read the terminal in which you typed `cargo editor`. It names the file, the line and what is wrong. The usual one is a name: `object("Corner lamp")` needs an object with exactly that name, and `Light` is the lamp that was in the room from the start. A script changed while the game runs in the 3D view acts at once, unless it has a mistake.

Select the trigger again: these two functions are simple enough that Details shows them as steps, and you can go on there. A function that says more than steps can, such as a sum, is only named there, with its file and line, and never rewritten. The words of a script are in [objects.md](design/objects.md#the-words-of-a-script), and what each kind can do and tell in [this table](design/objects.md#every-event-action-and-reading).

### Something that moves

A model whose file holds animations moves where you place it. It needs no script, and no bones either: a lid that turns is enough. In Blender, give each animation a name and export as GLB.

1. Drag `bundle` from `assets/meshes/moving` in the Content Browser into the 3D view, or *Add > Animated Mesh > meshes/moving/bundle.glb*, and move it up under the ceiling. Set *Scale* to 0.4. In *Animation* write `hang`. Name it `Bundle`.
2. Press Play. It breathes there.
3. In *Animation 2* write `shrink`. That one plays once.
4. *Add > Trigger* on the floor below it. *+ Add an event*, *Entered*, *+ Do something*, *Bundle > Play 2*.
5. Select `Bundle`. *+ Add an event*, *Finished 2*, *+ Do something*, *Bundle > Play*.
6. Press Play and walk under it.

**It worked when** the bundle pulls itself together as you come, and then goes back to hanging, without a jump.

| Setting | What it does |
| --- | --- |
| *Animation*, *Animation 2*, *Animation 3* | The names in the file. Empty in the first is the one that comes first there |
| *Loop* | Whether it starts again when it ends. The first does unless you change it, the others do not |
| *Speed* | In percent |
| *Mark* | A moment in seconds at which *Marked* happens: a foot comes down, a hand reaches the lamp |
| *Starts Playing*, *Starts At* | Whether the first plays from the start, and how far in it begins. A lever waits with *Starts Playing* off |
| *Starts Anywhere* | Copies of one model are not in step. Switch it off when two should be |
| *Fade* | Seconds in which one goes over into the next. 0 is at once |

In a script the same is `object("Bundle").play_2()`, `.stop()` and `object("Bundle").is_playing`.

**If it stands still**, rest the mouse on the warnings in the status bar. They name an animation that is not in the file, and which there are, and a model that was added as a *Mesh*, which never moves. A model with animations that you drag in becomes an *Animated Mesh* by itself.

You walk through it. Put a *Mesh* or a door where the player has to stop. `levels/hanging_room.level.json` is this scene, finished, with a lamp that goes out at a marked moment.

## 6. A surface for the walls

1. Click a wall, then click it again. The panel **Material** opens beside Details. The walls use the material `rock`.
2. If it says that the surface has no file yet, press *Make Its Material*. The walls look nearly as before: the file begins with the surface they had.
3. Drag *Color Green* up or *Color Red* down, and drag *Roughness* to about 0.3. The walls change while you drag, and so does the ball in the small view.
4. Press Ctrl+S. It writes `assets/materials/rock.material.json`, a text file you can also change by hand.

**It worked when** the walls are greenish and shine wet near a lamp in the 3D view. *Play in Window*, Alt+Shift+P, shows it in the game; Play in the 3D view needs the editor started again first.

This changes everything made of `rock`, the walls of the other levels too. **For one wall that differs**, press *Copy*, give the copy a name, press *Create*, choose the wall and press *Put on Wall*. *Take Off* gives the wall its old surface back.

A picture of your own goes into `assets/textures`; then choose it under *Color Picture*. If a file you wrote by hand has a mistake, the panel shows the line. [surfaces.md](design/surfaces.md#material-file) lists what the file can say, [materials-panel.md](design/materials-panel.md) what the panel does, and [own-files.md](design/own-files.md) which models, pictures and sounds load.

## 7. A second level

1. With your room open, press Ctrl+S, then *File > Save Level As...*, name it `Dry room`. Its script is copied with it.
2. Change something you will recognise. Select "Way out" and write another *Ending*, such as `The air is cold here.`
3. Ctrl+S and Play. Play always plays the level that is open.

**It worked when** that ending shows after you leave through the passage.

**If you began with *New Level...*** instead, the level is empty and the game cannot play it before it has a *Start* from the *Add* menu and a floor.

### A door between the two

1. In `Dry room`, right-click the floor where the player should come in, *Add > Arrival*. Name it `From the flooded room`. Its arrow says where he looks. Ctrl+S.
2. Open `flooded_room`. Select "Way out". In Details, *Leads To* is a list of your levels: choose `dry_room`. *Arrives At* is a list of the arrivals there: choose `From the flooded room`.
3. For the way back, place an arrival in `flooded_room` and an exit in `Dry room` that leads to it. Ctrl+S in both.
4. Play `flooded_room` and leave through the passage.

**It worked when** the picture goes dark, says "Loading", and you stand in the other room. Go back: the doors stand as you left them, what you took is gone, a lamp that was out is still out. A level you are not in stands still, its waiting functions too.

**If the exit says "It will not open."**, it leads nowhere. The status bar of the editor counts it as a warning, and the warning says why: no such level, or no arrival with that name and which there are.

**To take something along**, make an item: open *Window > Item*, press *New*, write `fuse`, choose the model `meshes/flask.glb` and press *Create*. That is the file `items/fuse.item.json`. Place an *Item* and write `fuse` in its *Item*; give a locked door in any level `fuse` under *Opens With*. A key works only in its own level. [The pack](#the-pack-the-journal-and-the-title) shows what is carried.

**To be followed**, give a creature in each of the two levels the same name under *Comes Along*. They are then one creature. If it hunts you when you leave, you hear its steps behind the door, and then it is there. Where no creature of that name stands, it cannot come. *Followed* of the exit switches it off for one door, such as a ladder.

`levels/small_room.level.json` and `levels/store_room.level.json` are joined in this way; play them with `--start small_room`.

### Things to pick up, a drawer, a lid and a door to pull

Play the example first: `cargo run --release -- --start workshop`. Hold the left mouse button or E to take hold of a thing and let go to drop it. The right button throws it, the wheel moves it nearer or farther, and Q with the mouse turns it.

**A thing that can be picked up:**

1. In the editor, choose *Add*, then *Loose Thing*, and its model. The origin of the model is the middle of its underside.
2. In Details, set `size` to the depth, width and height of the model, and `shape` to `box`, `barrel` or `ball`. This outline is what falls and rolls.
3. Set `weight` in kilograms. Up to 35 the player carries it, slower from 10 on; above 35 he drags it. A light thing flies far, a heavy one falls at his feet.
4. Set `physical_material`, and a sound under `hit_sound`. A second one under `hard_hit_sound` is played for hard blows. The harder, heavier and more ringing the blow, the louder it is, and the creature comes to look. `loudness` 0 makes it silent for the creature.
5. Place it a little above the floor or on another thing. Nothing else is needed: no script, no code.

```json
{"id": "loose_thing-aaaa", "kind": "loose_thing", "name": "Crate", "at": [300, 300, 1], "set": {"model": "meshes/loose_crate.glb", "size": [40, 40, 40], "weight": 9, "physical_material": "wood", "hit_sound": "audio/thud_soft.wav", "hard_hit_sound": "audio/thud_hard.wav"}}
```

**A drawer** is the kind `drawer`. It slides out along its arrow by `opens_to`. The cabinet around it is an ordinary mesh. A loose thing placed inside the drawer moves along with it. **A lid** is the kind `lid`: its place is the edge with the hinge, and it falls shut when it is let go too early. **A door** follows the hand when `opens_by` is `drag`; it needs one leaf, so `leaves` is `left` or `right`.

**A thing that breaks** is a loose thing with `breaks` ticked. Try `--start breaking_room`: throw the bottle, the stone at the boards, and a crate, for one has a flask of oil in it.

1. `breaks_at` is the blow it stands: its weight times its speed in metres a second. 10 suits a bottle, 35 a crate; what is thrown by hand flies at up to 12 metres a second. Drop it from a table to see whether it holds.
2. Choose a `break_sound`. `break_loudness` says how far off a creature hears it.
3. Set `leaves` to `pieces` and choose a `piece_model`, or to `broken` with a `broken_model`. Nobody trips over what is left.
4. `contains` is an item that lies on the floor afterwards.
5. **A board across a doorway:** tick `fixed` as well. With `creature_breaks` a creature that wants through beats it down in `holds_for` seconds.

A step can do it too: the action `smash` breaks a thing, and `broken` starts what follows.

Under *When Something Happens* these can start something: `grabbed`, `let_go`, `thrown`, `hit_hard`, `broken`, `opened`, `shut`.

Leave room: a crate in a doorway keeps the player and the creature out, and nothing the player needs should lie where he can shut himself in.

### Ladders, ledges, lifts, levers and wheels

Play the example first: `cargo run --release -- --start machine_room`. No script and no Rust is needed for any of these but the call from a lever to a lift, which is one line under *When Something Happens*.

1. **A ladder.** *Add*, *Ladder*, at the foot of a wall. Turn its arrow towards the wall and set `height` to the floor above. Without a model it still works. **A ledge** is placed the same way, for an edge the player pulls himself up to. *Areas and triggers* in the view menu draws both.
2. **A lift.** *Add*, *Lift*, and its platform. `size` is what one stands on, `moves` how far it goes: along its arrow, to the right, up. A press on the platform starts it. With `called_by` set to `events` only something else does.
3. **A lever.** *Add*, *Lever*, and the handle, standing up, its arrow towards the player. Under *When Something Happens* choose `pulled`, then the lift and `go_up`. `springs_back` makes it a switch that returns, `sticks` one that is pulled once.
4. **A wheel.** *Add*, *Wheel*, its arrow towards the player. `turns` says how many it takes. Choose a door or a lift in `drives`, and it follows the wheel: half turned is half open. The player holds the wheel and moves the mouse in circles.

`pushes_things` in the settings of the level lets the player push loose things by walking into them and weigh on what he stands on. New levels have it on.

### The pack, the journal and the title

Your game has them already. Tab opens the pack, J the journal, Esc the pause, and a game begins at its title.

1. In the panel *Item*, choose `fuse`. Write "It is still good." under *Text*, which is shown under the list, and 3 under *Most in One Place*.
2. To make it usable, write `try_the_fuse` under *Run*, and write the function in the script of the level. Using it closes the pack and runs it:

```rust
fn try_the_fuse(me, who) {
    if has("fuse") {
        take_away("fuse", 1);
        say("It fits.");
    }
}
```

3. `"made_from": [{"of": ["wire", "glass"]}]` lets the player combine two other items into it. `"can_drop": false` keeps him from putting it down.
4. Place a *Note*. A row of its text that is only `[new_page]` starts a new sheet. Once read, it stays in the journal.

**It worked when** Play shows the fuse in the pack, and Enter on *Use* says "It fits."

**If Use is grey**, the item has neither `run` nor `gives`. Then it is only for doors and for combining.

What the title says is `"name"` in `tickora.json`. Whether the pause offers *Save* is `"saving": "menu"` there. Colours and the list of settings are in `src/screens.rs`, a short file of Rust: take a line out of `SETTINGS` and that setting is gone.

| To change | Where |
| --- | --- |
| The name on the title | `name` in `tickora.json` |
| Whether time stands still while the pack or a note is open | `"reading": "stops"` or `"goes_on"` in `tickora.json` |
| Colours, which settings are offered, how wide the view can be | `src/screens.rs` |
| Keys and buttons at the start | `KEYS` and `LAYOUTS` of `Key` in `src/game.rs` |
| A screen of your own | Draw it in `write` of `src/game.rs`; `tickora_app::list_page` is a list with actions |

### Other languages

Your game speaks English and Spanish, and *Language* in its settings changes it at once. The words are in `languages/es.json`: on the left the text as your level, script or item has it, on the right what is shown.

1. Write the words of your own texts there, such as `"It is still good.": "Todavía sirve."`. A note has one entry for each row.
2. For another language, copy the file to a new name, such as `languages/fr.json`, change `"name"` to what the player should read, and translate the right side.

**It worked when** the new language can be chosen in Settings.

**If a text stays in English**, start the game in a terminal: it prints a list such as `languages/es.json has no words for "It is still good."`. The editor counts the same among its warnings. A text has to be the same on both sides, with its full stop.

To keep to one language, delete `languages/es.json`, and *Language* is gone from the settings. [words.md](design/words.md) has the rest.

### A meter: fear, air, health

A meter is a number that goes up and down by rules and changes what the player sees and hears. Try the one that comes with your game first:

```
cargo run --release -- --project samples/fear
```

Press F to put the lamp out and wait. The edges go dark, the colours fade and a heart is heard. Press F again and it all goes away.

1. Copy `samples/fear/meters/fear.meter.json` into a folder `meters/` of your game, or make one in *Window > Meter*. A meter there counts in every level.
2. `moves` says what changes it, in points a second. `"while"` is `always`, `in_the_dark`, `in_the_light`, `running`, `lamp_is_on`, `creature_near` (with `"within"`, in cm), `hunted`, `in_water` (his feet) or `under_water` (his eyes).
3. `shows` says what it does. Each entry grows from nothing at `from` to its `strength`, at most 100, at `to`. The effects are `dark_edges`, `grain`, `less_colour` and `sound`, which needs a `file`, played in a loop.
4. `marks` makes something happen at a number: `{"at": 100, "going": "up", "ends": "You ran from your own shadow."}` ends the game, and `"run": "faint"` in place of `ends` runs a function of your script.
5. For a bandage or a flask of air, give an item `"gives": [{"meter": "health", "by": 30}]`.

**It worked when** the picture changes as you play.

**If nothing changes**, read the terminal: a mistake in the file is named there.

Nothing is drawn on the screen for it, as in Amnesia. `"on_screen": "when_it_moves"` or `"always"` adds a thin bar. [meters-comfort.md](design/meters-comfort.md) has the rest.

### Water to wade, swim and dive in

Play it first: `cargo run --release -- --start flooded_room`. Wade in, swim to the lever on the left wall, pull it, and dive under the wall that the water has closed.

1. Build a hollow in the floor, deeper than 140 cm where he should swim.
2. *Add*, *Water*. Lay its box into the hollow, from the bed up to where the water stands when it is full.
3. *Clear To* says how far one sees in it, *Color* what hides the rest.
4. To raise it, call `object("Water").rise()` and `.sink()` in a script or a graph, name a lift in *Follows*, or name the water under *Drives* of a wheel. *Level* is where it stands at first, *Low Level* where it sinks to.
5. For breath, copy `meters/breath.meter.json` of the starter. It is in the game only where a level has water.
6. Tick *Goes Out In Water* on lamps the water should put out, and *Water Puts Out Lamp* in the World for the lamp in his hand.

**It worked when** he floats with his eyes over the water, and the edges go dark while he dives.

**If he only walks on the bed**, the water is less than 140 cm deep there. A passage under water needs 190 cm of height, because he swims upright.

[water.md](design/water.md) has the rest.


### A place a thing snaps into, and a closer look

*Add*, *Stick and Zoom* has both. `--start socket_room` shows them.

1. Put a *Stick Area* where the thing belongs, for example on top of a block. Its box is where the thing has to come to, and its middle is where it ends up.
2. In *Details*, set `fits` to the loose thing, or `fits_named` to a word that all fitting things have in their name.
3. Give the event `went_in` a function that opens something, and `came_out` one that shuts it. Take `lets_out` away if it has to stay.
4. Put a *Zoom Area* on a plate, a dial or a picture, and turn its arrow towards the player. `distance` and `view_width` say how near the view comes.
5. Put buttons (triggers with a *Prompt*), levers or a stick area inside the box of the zoom area, and he uses them while he is there. *Uses By* `pointer` gives him a pointer for small things close together. *Item* names an item of his pack that belongs there: run a function on `item_used`.

**It worked when** the thing leaves your hand and sits straight, and when E at the plate brings the view near and E again takes it back.

### Ropes, chains and carts

Play it first: `cargo run --release -- --start rail_room`. Walk through the rope, pull the two levers on the left, then jump on the flat cart and pull the rope that hangs beside it.

**A rope.** *Add*, *Ropes and Carts*, *Rope*, and move it up to where it hangs from. *Look* makes it a chain. *Holds* names a loose thing or a trolley that hangs on it: place the thing below, no farther than *Length*. For a rope between two hooks set *Far End* to `fixed` and *Ends At* to where the other hook is, and make it longer than the way. For a bell, run a function on `pulled`.

**A winch.** Give the rope a thing it *Holds* and set *Winds To*, the shortest it gets. Place a *Wheel* near it, and choose the rope in *Drives*. With *Runs Back* above 0 the load falls when he lets go. For a lever, run `object("Rope").wind_up()` on `pulled` and `.let_out()` on `pushed_back`.

**A track.** *Add*, *Ropes and Carts*, *Rail* for each point, on the floor, and name the following one in *Next*. Curves want a point every few metres, slopes one where they begin and one where they end. *Other Way* makes a point a switch.

**A cart.** *Add*, *Ropes and Carts*, *Cart*, less than a metre from the track, its arrow along it. Without a model a plain one is drawn. Park it on a slope with *Starts Braked*.

A function moves the rest:

```
fn lets_the_tub_go(me, who) { object("Tub cart").release(); }
fn sets_the_switch(me, who) { object("Switch").set_aside(); }
fn drops_the_crate(me, who) { object("Chain").drop(); }
```

**A trolley** needs nothing but a floor.

Carts carry him and give way to his body as they are. For a trolley to do so, switch on *Pushes Things* of the level.

**It worked when** the cart stands on the rails as you press Play.

**If it stands still beside them**, the terminal says that no rail is within 100 cm. [ropes-and-carts.md](design/ropes-and-carts.md) has the rest.

### The same scare with another lamp: a function that takes values

1. Draw the scare once in the *Graph* panel: a lamp goes out, a wait, a door shuts. Choose the boxes, with Ctrl and a click or a rectangle, right click one and take *Make a Function*. One box, *Run a Function*, stands in their place.
2. Right click that box and take *Open the Function*, or double click it. Type a name under *Rename This Function*; all that runs it follows. *Back to ...* above the list returns.
3. Under *Values It Takes* type `lamp`, leave *an object*, and press *Add a Value*. In the box of the lamp, the small list at the right of *object* now offers *lamp*.
4. Back in the first graph, the *Run a Function* box has a field *lamp*. Choose the lamp there. Another *Run a Function* box gets another lamp.
5. *goes on: when it is done* holds the box until the function has ended, its waits included.

**To ask something:** choose *yes or no* under *Value It Gives* and end each way with a *Give a Value* box. After the *Run a Function* box put *Compare a Value*, and take what the function gives from the small list at its *value*.

**For every level:** tick *For every level* before *Create*. The function goes to `graphs/`, where all levels can run it. It cannot name an object, so give it one as a value.

A script does the same with `run("scare", object("Lamp"), 1.5)`, and `if run("enough", 2) { ... }`. A value of the wrong kind, or one too few, is told under the box before you play. [graphs.md](design/graphs.md) has the rest.

### The debugger

When something in a level does not happen, or happens twice, play the level in the editor and open *Window > Debugger*.

- *What Ran* says whether the event came and the function ran, when and how often.
- Click left of a line in the *Script* panel, or press F9 on it. The next time the line is reached the game stands still and shows the variables, what scripts keep and who called. *Next Line* goes on by one, also into a function that the line calls; *Step Over* goes past that function; *Go On* goes to the next mark.
- In the *Graph* panel, right click a box and take *Mark This Box*. The game stands still just before the box runs, and the panel shows which one it is.
- An agent that plays the game alone marks lines too: `tickora_debug` with `"game": "alone"`. `tickora_step` then ends at the mark.
- *Values* changes what scripts keep, items and meters while the game plays.

More is in [live-debugging.md](design/live-debugging.md).

### The developer console

Press the key left of 1 while you play. *Controls* gives it another key.

| Type | And |
| --- | --- |
| `help` | every command is listed; `help act` explains one |
| `level small_room`, `go "Way out"` | you are there |
| `give oil_flask`, `meter breath 20` | the pack and the meters change |
| `act Gate open`, `run opens_the_gate`, `read Gate` | an object does, a function runs, an object answers |
| `fly`, `noclip`, `freeze` | you fly, go through walls, and the creatures stand |
| `time 0.25`, `pause`, `step 10` | time runs slower, stands, goes on by ten ticks |
| `show all`, `stats` | ways of creatures, no-go areas and triggers are drawn; frame time and memory |
| `log`, `mistakes` | the log, and what scripts did wrong |

Tab completes names, Up brings back a line, Page Up scrolls. Names with a space stand in quotes.

A command of your own is one line. In a script of the level, a function whose name begins with `console_` is one: `fn console_flood(me, who) { object("Pool").rise(); }` is called with `flood`, and words after it are in `get("console", "")`. In Rust it is an entry of `OURS` in `src/console.rs`.

The console is not in the archive of `package.py`. `"console": true` in `tickora.json` keeps it there.

### Your own font

1. Put a `.ttf` or `.otf` file in a folder `fonts/` of your game.
2. Add `"font": "fonts/House.ttf"` to `tickora.json`, with the name of your file.

**It worked when** the title is written in it. Letters the font does not have come from the built-in one.

### Subtitles

Select a placed sound and write what is said into *Subtitle*. For a sound that nobody speaks, such as water, turn *Speech* off: its text is then shown only to players who choose *Speech and sounds* in the settings. [fonts.md](design/fonts.md) has the rest.

The player's settings have *Volume* over everything and three sliders under it. *Voices* turns the placed sounds that have *Speech* on and words in *Subtitle*, *Music* turns the music of the level, and *Effects* turns every other sound. *Headphones* lets a placed sound be heard in front, behind, above and below; it is off until he turns it on ([headphones.md](design/headphones.md)).

### Light, stains, echo, music and a hunter, finished

Two rooms of the game show these. Play them with `--start stone_hall` and `--start hunting_room`, and open them in the editor to see the settings.

| What | Where to see or hear it | How to make one |
| --- | --- | --- |
| Baked light | `stone_hall`: two lamps shine at the floor of the hall, and the walls are lit by what the floor throws back. Put your own lamp out with F | *Add*, *Light Box* around the room, then *Edit*, *Bake Light*, [as above](#light-that-comes-back-from-the-walls) |
| A stain | `stone_hall`: soot on the wall over the stove, two hands on the boards of the small room | *Add*, *Decal*, with its box reaching into the wall; write `marks/soot` or `marks/hand` in *Material*. More sheets are in `assets/gen/stains` of the engine: copy the material and its pictures into `assets` |
| An echo zone | `stone_hall`: your steps ring in the hall and not in the small room before it. Throw the stone | *Add*, *Echo Zone*, as large as the room. *Ring* is in seconds, *Amount* says how loud the echo is |
| Music | `hunting_room`: a slow beat, louder while the creature searches, with a second layer while it hunts you | Copy `assets/music/hunt.music.json`, name your recordings in it, all of one length, and choose the file under *Music* of the World |
| A hunter | `hunting_room`: it walks a round, hunts who it sees, and searches where it lost you. No creature comes into the low passage you start in | *Add*, *Creature*, set *Mind* to `hunter` and *Path* to the first of some *Path Nodes* |

To begin in a level without the editor, name it:

```
cargo run --release -- --start dry_room
```

## 8. Let a coding agent place something while you watch

1. Build the game's tool server once, in the game's folder. An agent started before that may give up while it compiles:

```
cargo build --release --target-dir target/mcp --bin drowned-chapel-mcp
```

2. Open `flooded_room` in the editor. Click the Terminal panel, which the *Window* menu also lists, and start your coding agent there. It finds the server in the game's `.mcp.json`; say yes if it asks whether to use it.
3. Ask it: "Open this project with tickora_open_project. In levels/flooded_room.level.json place meshes/crates.glb near the start, but not in the way to the door."

**It worked when** the crates appear by themselves, and the status bar says "Agent:" with the name of the step, a *Show* button and "Agent linked". Ctrl+Z takes the step back like one of yours.

**If the agent has no such tools**, build the server and start the agent again. **If it says that it is done and you see nothing**, it probably worked in the first level of the game, the cellar: name the level file in the request.

The agent can also say what happens, with `tickora_set_event`, and you see its steps in Details as if you had chosen them. [mcp.md](mcp.md#with-the-editor-open) says who saves what. `AGENTS.md` in the game's folder tells the agent how to play and test the game.

## 9. Make the folder to share

1. In `tickora.json`, let the game begin in your room: `"first_level": "levels/flooded_room.level.json"`.
2. Run `cargo run --release` once. This also writes `levels/flooded_room.tkc`, the solid shapes of the level. Do the same with `--start` for each other level you changed.
3. From the engine's folder:

```
python -I tools/package/package.py ../drowned-chapel
```

**It worked when** it prints the name of an archive in `drowned-chapel/target/package`. Unpacked, it is a folder with the game, its levels and a readme, and it runs without Rust.

It also prints how large the game is and what takes the room, and which files in `assets` it left out because the engine does not read them.

**If it says "the game names files it does not have"**, a level or an item asks for a model or a sound that is gone. The line names both. Bring the file back or choose another in the editor.

4. Try it as a player would. This unpacks the archive elsewhere and plays it without a window:

```
python -I tools/package/smoke.py ../drowned-chapel/target/package/<the archive>
```

**It worked when** the last line is `passed`. Then unpack it yourself on another computer and play it: only a person can say whether the window opens and the sound is heard.

The archive is for the system you made it on. A Windows game is made on Windows, a Linux game on Linux.

**If a player lands in the cellar**, `first_level` was not changed. After changing it, some tests of `cargo test --release` fail, because they were written for the cellar as the first level.

[packaging.md](packaging.md) says what is in the archive, how to check it and where to put your icon.

## 10. See that every picture can be drawn

A bot that plays without drawing does not notice when a picture cannot be drawn, and a picture test that does not play never reaches the place where it happens. One function does both:

```rust
use tickora_app::pictures::{hold, play_in_pictures};

let mut running = Running::<Window>::start(1, &Options::default())?;
running.focus(true);
let shown = play_in_pictures(&mut running, 3_600, |running, tick| {
    if tick == 30 {
        hold(running, KeyCode::KeyW, true);
    }
    running.game().stage().sim().outcome()
})?;
```

The second value is how many ticks to play, 60 a second. The bot is called before each tick; it presses keys, or follows a recording as `tests/pictures.rs` does in your game's folder. What it returns names the part of the game: when that changes, every tick from 20 before to 20 after is drawn, and one in 60 elsewhere. The other ticks are not drawn, but the renderer is asked whether it would accept them.

It fails, and names the part and the tick, when a picture is refused, when a place, a colour or the light of a pixel is not a number, and when the picture is one flat colour for more than two seconds. `Screen` and `Showing` change these numbers, the size of the pictures, or play several games with one renderer.

**It worked when** `cargo test --release --test pictures` passes. Add a recording to its list for each level and each ending you make.

## Where to go next

| You want to | Read |
| --- | --- |
| Change speeds, the player's lamp and other numbers, or the cellar's map | `README.md` in the game's folder |
| Know the editor better | [its README](../crates/tickora-editor/README.md) |
| Test the game without playing it | `AGENTS.md` in the game's folder, and [scenarios.md](scenarios.md) |
| Rebuild or change the art and sound that came with the game | [assets.md](assets.md#the-art-of-a-new-game) |
| Use the engine from git instead of a folder | `cargo run -p tickora-new -- --help` |
