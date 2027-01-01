# The MCP server

Tickora's MCP server is a program that talks JSON-RPC over stdin and stdout. A client starts it, calls its tools and stops it by closing stdin. There are two binaries with the same commands: `tickora-mine-mcp` serves the coal mine and the two built-in hosts, `tickora-mcp` only the built-in ones. Both have the same 47 tools: 15 play, look at, listen to and save a running game, and 32 work on a project: its files, its settings, Play in the editor and its package. The scenario commands are in `docs/scenarios.md` and the screenshot arguments in `docs/screenshots.md`.

## Build once, then register the binary

Register a built binary, not `cargo run`. With `cargo run` a fresh clone compiles the renderer before the server can answer, and a client with a start-up time limit gives up first.

1. Build:

   ```
   cargo build --release -p tickora-mine-mcp
   ```

2. Copy the binary out of `target/`, so a later build does not collide with a running server (see below). `work/` is ignored by git. On Windows, in PowerShell:

   ```
   New-Item -ItemType Directory -Force work/mcp
   Copy-Item target/release/tickora-mine-mcp.exe work/mcp/
   ```

   On Linux:

   ```
   mkdir -p work/mcp
   cp target/release/tickora-mine-mcp work/mcp/
   ```

   The copy needs nothing beside it: meshes, textures and sounds are inside the binary.

3. Check it on this machine:

   ```
   work/mcp/tickora-mine-mcp doctor
   ```

4. Register it with the client. Most clients read a JSON file with an `mcpServers` object, such as a project's `.mcp.json`:

   ```json
   {
     "mcpServers": {
       "tickora": {
         "type": "stdio",
         "command": "C:/path/to/tickora/work/mcp/tickora-mine-mcp.exe",
         "args": ["--host", "mine"],
         "env": {}
       }
     }
   }
   ```

   Use the absolute path of the copy, without `.exe` on Linux. `--host` picks the live simulation: `mine`, `arena` or `lighting`. Without it the server opens the arena.

A packaged game brings its server already built; its `README.txt` has the entry.

The repository's own `.mcp.json` runs `python tools/mcp/start.py`, which starts the copy in `work/mcp`. The copy is not in git: `python tools/mcp/install.py` builds it and puts it there, once in each clone or worktree. On Windows without the Visual Studio tools, put `bash tools/build/gnu-env.sh` in front. Without the copy the client is told which command to run. The entry needs a program named `python` on the path.

`python tools/mcp/hold_talk.py` starts the entry as a client does, lists the tools, calls one and closes it.

## Updating on Windows: a running server locks its exe

Windows does not let a build replace a program that is running. While a client holds a server started from `target/release`, `cargo build --release` and `cargo test --release` stop with:

```
error: failed to remove file `...\target\release\tickora-mine-mcp.exe`

Caused by:
  Access is denied. (os error 5)
```

`cargo run --release` starts the program from the same folder, so a server registered that way has the same problem.

A server registered from the copy in `work/mcp` leaves `target/` free, and builds and tests work while it runs. The copy itself is locked instead, so to update it: build, disconnect the server in the client, copy the new binary over the old one, connect again. The client keeps talking to the old build until then; `doctor` prints the version.

## With the editor open

To join two levels, an agent places an `arrival` in one and, in the other, an `exit` whose `set` has `leads_to`, the file of that level, and `arrives_at`, the name of the arrival. `tickora_list_objects` gives the files of all levels under `levels`, and `"kind": "arrival"` lists the arrivals. A way that leads nowhere stands in its `warnings`, with the reason.

The tools that build levels (`tickora_open_project` to `tickora_level_picture`, those under "What happens in a level" and those for items and meters) work in two ways, and the agent calls them the same way in both.

- **No editor has the project open:** the server holds the project itself. Nothing reaches the disk before `tickora_save_project`. Before it writes over a file, the server keeps the old one in `work/editor/backups`, with the same code and limits as the editor, and the editor lists it under *File > Backups...*. When an editor stopped without closing, what was unsaved in it is kept there too, before the agent can change it. If a copy cannot be made, nothing is changed or saved, and the answer says why.
- **The Tickora editor has it open:** the server finds `work/editor/link.json` in the project and passes every change on to the editor. The person sees it at once, both share one list of steps, and `tickora_save_project` saves through the editor. `tickora_undo` takes back the last step only when the agent made it; after a step of the person it answers with that step's name and changes nothing.

| Tool | What it does |
| --- | --- |
| `tickora_new_level` | `{"name": "Coal store"}` adds an empty level, `levels/coal_store.level.json`, as *New Level* in the editor does. With `copy_of`, a level file, it begins as a copy of that level with its script and graph, as *Save Level As* does, but is not on the disk before `tickora_save_project`. A name that is taken is refused. A copy is refused too when a script or graph of that name was left behind; an empty level takes such a script or graph as its own |
| `tickora_copy_objects` | Copies the objects in `ids` inside their level, or `to` another one, as *Duplicate* and *Paste* do: new ids, the next number in a name that is taken, and a door copied with its key opens with the copy. They stand where the first ones are, 10 cm aside where one stands already, or moved by `move_by` |
| `tickora_set_object` with `"drop_to_floor": true` | Lets an object down to the surface below it, as *Drop to Floor* does |
| `tickora_set_object`, `tickora_copy_objects` and `tickora_delete_object` with `ids` or `in_folder` | One change to several objects, as one step, see below |

When `tickora.json` names no `first_level`, the game starts in the first level by name, so a new level can take that place, made by a person or an agent. `tickora_open_project` tells it as `first_level`. Every game from the starter names one.

**Taking a level back.** A level, script, graph, material, item or meter that was made and saved since the project was opened leaves the disk again when its making is undone and the project is saved; redo and saving bring it back. The same holds for a level brought back from a backup after another program deleted it, and an agreed deletion can be undone and done again by the person, with a save after each. A backup of it is made before, by the editor or the server that saves. Its solid shapes, `<name>.tkc`, stay: the game wrote them and makes them again when they do not fit. Nothing is saved, and the reason and the way out are told, when the file was there before, another program changed it, a person saved work into what the agent made, or `tickora.json` names it as the first level. Then redo brings it back, or `tickora_delete_file` asks the person, or somebody deletes the file itself.

**Several objects at once.** `ids` lists them; `in_folder` means every object in a folder of the list and in the folders inside it. What a person does with several chosen is one step here too, and one `tickora_undo` takes it back:

| Wanted | Arguments |
| --- | --- |
| Move them together | `"move_by": [0, 200, 0]`. The distances between them stay |
| Turn them together | `"turn_by": [0, 90, 0]`, one of pitch, yaw and roll at a time, about the axes of the level. They turn about the last object in `ids`, as with the rings of the editor, or about the point in `about`; with `in_folder` that point is needed. Turned first, then moved |
| Line them up | `"at": [null, null, 0]`: null leaves a part as it is. Three numbers are refused, because all would stand in one place |
| The same setting | `"set": {"intensity": 3}`. Every object must have it; null gives the default back |
| Another folder | `"folder": "House/Cellar"`. With `in_folder` the folders inside keep their names below the new one, for `tickora_copy_objects` too |
| Down to the floor | `"drop_to_floor": true`, the lowest first, so a pile stays a pile |

- **All or nothing.** An id that is not there, a setting one object does not have, a turn its kind does not allow or no floor below it: the object is named and nothing changes. A name and `on` belong to one object and are refused for several.
- **Nothing snaps unless asked.** The numbers are taken as they are. `"snap_to_grid": 10` puts each object on the nearest step of a grid of 10 cm, after the other changes and before `drop_to_floor`, as *Snap to Grid* does. It says nothing about the grid of the person's handles, which stays as it is.
- **Nothing belongs to another object.** Objects have no parents, so nothing moves along that was not named: a door and its frame are two ids. A door keeps its key when either moves. After a delete, whatever pointed to a deleted object still names it, as in the editor, and `mistakes` says where.
- **Nothing in the editor locks an object,** and one the person has hidden is changed all the same.
- **Deleting many asks the person,** see below. **Undo brings them back only for a while:** the agent's list of steps goes when the server ends or an editor opens the project, and the editor's list goes when it closes. After that a saved deletion comes back from a backup, *File > Backups...* in the editor.
- A copy or a deletion that leaves the level without a start, or with two, is told in `mistakes`: a game does not open it.
- The answer shows the first 100 objects under `objects` and the number of all under `total`. A copy shows them all.

**Deleting many objects.** The person decides what an agent may do: *Edit > Preferences* in the editor has *Allow*, *Ask* and *Deny*, and the number that counts as many. It begins with *Ask*, above 50 objects in one step.

- With *Ask* the editor shows "Delete 352 of 352 objects in Cellar?", what is left, and *Delete* and *Keep*. `tickora_delete_object` answers with `answer` and `question` as `tickora_delete_file` does. A no holds two minutes: nobody asks again about many objects of that level, and none of the objects it was about can be deleted in a smaller step. The same holds for them while the question waits. After a no to deleting a level, no object of that level can be deleted for as long. `tickora_undo` and `tickora_redo` do not get round it, nor does closing the editor for the agent that was told no; another agent's server does not know of it then.
- Deletes within five minutes count together, so three times 40 asks as well, with every agent that is linked. A deletion done again with `tickora_redo` counts, and above the number it is refused. After a yes the count begins anew.
- With *Deny* it is refused, and so it is with *Ask* when no editor has the project open: nobody can answer. The refusal says so.
- The setting is the person's and not the project's. It is in `editor-settings.json` in the data folder of the editor (`%LOCALAPPDATA%\Tickora\editor`, `~/.local/share/tickora/editor`). `tickora_open_project` tells it as `many_deletes`. No tool changes it, none writes to a file of that name, and one inside the project is not read. When it cannot be read and no editor is open, no object can be deleted, and the answer names the file.
- Unsaved deletions that a server made alone are counted when it hands them to an editor. Above the number the rest stays undeleted, and `news` says so.

All of these are one step each, made by the same code as in the editor. `templates/starter/tests/agent.rs` makes a second level with them, joins it to the first and walks from one to the other.

`tickora_save_project` names in `warnings` each level that has less than half the objects it was last saved with, with both numbers, with or without an editor.

A result holds `editor` when there is something to say: `linked` is true while an editor holds the project, and `news` says in words when an editor joined, was closed, or stopped without closing.

- Changes the agent made before an editor opened go to that editor as one step, "Changes from before the editor opened". A part that no longer fits is named in `news`.
- After the editor was closed, the server opens the files on disk again.
- After the editor stopped without closing, the server keeps the levels as it last saw them, as unsaved changes. `tickora_save_project` writes them, and refuses when a person saved the same file after the server last looked.

The link is on `127.0.0.1` only and needs the secret word from `link.json`, which is new each time the editor opens a project. `docs/design/live-editing.md` says how it works and what its limits are.

## What happens in a level

| Tool | What it does |
| --- | --- |
| `tickora_set_event` | Says what is done when something happens to an object or the level: `{"id": "trigger-m4kd", "when": "entered", "once": true, "do": [{"object": "door-n7qe", "action": "shut"}, {"wait": 1.5}, {"object": "Lamp", "action": "put_out"}]}`. `{"only_if": {"object": "Lamp", "reads": "is_lit"}, "otherwise": [{"say": "Too dark."}]}` ends the steps there when it is not so, and `{"remember": "the bang"}` is asked for with `{"only_if": {"remembered": "the bang"}}`. `{"only_if": {"has": "fuse", "least": 2}}` asks what the player carries. It writes the function and the line under `on` as one step. The Details panel of the editor makes the same change through the same code, so both refuse the same things |
| `tickora_read_script`, `tickora_write_script` | The script of a level as text, or one function of it, for what is more than a list of steps. With `file` they read and write a script that all levels share, such as `scripts/doors.rhai`, or a graph, such as `levels/cellar.graph.json`; `files` lists them all |
| `tickora_change_function` | Changes a function of a graph with all that runs it, as one step: `rename_to`; `boxes` and `name` make a new function of some boxes; `take`, `take_no_more` and `gives` change its values. `by_hand` names files that still have the old name. `tickora_check` lists what each function takes and gives |
| `tickora_check` | Every mistake in a level with file, line and object, and who runs each function |
| `tickora_read_material`, `tickora_set_material` | The materials of the project and every value one can hold; new ones, copies and changed values, each one step |

A function that is more than a list of steps is told without `do`, and `tickora_set_event` refuses to replace it. A new name for an object, by either tool or person, is followed in the script of its level in the same step.

## Items, meters and whole projects

| Tool | What it does | Without an editor |
| --- | --- | --- |
| `tickora_read_item`, `tickora_set_item` | The items of the project and every value one can hold; a new one, or changed values, each one step | The same |
| `tickora_read_meter`, `tickora_set_meter` | The same for meters, such as fear or air | The same |
| `tickora_rename` | Another name for an item, a meter or an object such as an arrival, followed wherever it is used, see [Another name](#another-name) | The same |
| `tickora_open_project` with `"convert": true` | Opens a project of an older Tickora. Without it the answer is a refusal with the list of what would change. A backup of the whole project comes first, and `converted` tells what changed ([old-projects.md](design/old-projects.md)). Refused while an editor has the project open | The same |
| `tickora_read_backups` | The backups of the project, what is in one, and one file as it was | The same |
| `tickora_bring_back` | Brings back a whole backup. The person is asked first, see [Bringing a backup back](#bringing-a-backup-back) | Refused |
| `tickora_new_project` | A whole new game from the engine's starter, through the same code as *New Project* in the editor, and opened in the server. It is on the disk at once. An editor that is open keeps its own project | The same |
| `tickora_delete_file` | Deletes a level with its script, graph and baked light, or one script, graph, material, item or meter. The person is asked first | Refused |
| `tickora_set_project` | Changes settings in `tickora.json`: name, first level, saving, reading, language, font. The person is asked first. `tickora_open_project` tells how they are set | Refused |
| `tickora_play` | `{"do": "start"}` presses Play in the editor on the level it shows, `stop` ends it, `look` tells whether it runs, its ticks and where the recording is. A material, picture, model or sound the agent writes to `assets/` with its own file tools while the game runs is seen or heard within about a second; what is solid waits for the next Play. With `"in": "window"` it plays in a window of its own, see below | Refused; the game's own server plays it with `tickora_step` |
| `tickora_package` | Runs `tools/package/package.py` on the open project ([packaging.md](packaging.md)). It takes minutes: `state` is `building` until it is `done`, and a second call looks again | The same |

A refusal says what the agent can do in its place.

**Work of the person that is not saved yet** is kept as a backup before an agent deletes it or writes over it, asked or not, so it is there when Undo no longer is. Before a deletion the person agreed to, what goes is always kept. When that backup cannot be written, the step is refused and nothing changes. An agent's save is refused in the same way when the files it writes over cannot be kept first; the person's own save goes on, with a warning.

**How the person is asked.** The editor shows a window that names every file or setting, with *Delete* and *Keep*, or *Change* and *Leave as It Is*, or *Bring Back* and *Not Now*. Esc is a no; Enter and a click beside the window are nothing. The tool waits up to `wait_seconds` (20 unless told otherwise, 50 at most) and answers `yes`, `no` or `waiting`. After `waiting`, call it again with the same arguments and the number in `question`. After a no the same is refused for two minutes without a window; for Play in its own window that holds for every level. A question comes half a second after the one before, whatever either is about, and also after a question of the editor itself, so a double click answers only one. When the file is the level the game starts in, the window says so and what follows: with `first_level` in `tickora.json` naming it, the game does not start until another is named there; without it, the game starts in the next level by name. With no editor open the refusal says the same. What cannot be done, such as deleting the only level, is refused without asking.

After a yes, a deleted file is one step of the agent that anyone can undo, and it leaves the disk when the project is saved. A setting is written at once and is no step: undo does not take it back.

**Play in its own window.** `{"do": "start", "in": "window"}` is *Play in Window*. The editor asks the person first, with *Play* and *Not Now*, and the tool answers as above with `answer` and `question`. `level` names a level that the editor does not show; the person's view stays where it is. The window opens without taking the keyboard and never fills the screen at first, and the game waits in it until the person clicks it. On Linux the desktop decides whether a new window gets the keyboard. The status bar says that the agent started it. `{"do": "stop"}` ends it as it ends Play in the 3D view, and answers when it has ended.

`tickora_new_project` and `tickora_package` need the folder of the engine on the same computer. They look for it in the `Cargo.toml` of the game, above the server's program and above its working directory. A package needs Rust and Python too, and what it prints is kept in `work/package/` of the game. One game is packed at a time; the end of one is told when its project is open and `tickora_package` is called again, also after another game was packed. When the server is stopped while a package is built, the build goes on to its end by itself.

`python tools/mcp_run/new_game.py <built tickora-mcp>` walks the whole path: a new game, an item, a meter, a placed thing, saved, packed, unpacked, and played by the server in the package.

## What a person does, and what an agent does

Every action of the editor, by where it is, beside the tool that does the same. The last table is what stays with the person on purpose, with the reason.

### Files

| In the editor | Tool |
| --- | --- |
| *New Project...* | `tickora_new_project`; the editor that is open keeps its own |
| *Open Project...*, *Open Recent* | `tickora_open_project`, for the agent's server only |
| *New Level...*, *Save Level As...* | `tickora_new_level`, with `copy_of` for the second |
| *Save* | `tickora_save_project` |
| *Backups...*: the list and what is in one | `tickora_read_backups` |
| *Backups...*: *Bring Back* | `tickora_bring_back`. The person is asked |
| Deleting a file | `tickora_delete_file`. The person is asked |
| Settings of the project | `tickora_set_project`. The person is asked |

### Objects

| In the editor | Tool |
| --- | --- |
| *Add*, dragging a file into the 3D view | `tickora_place_object` |
| *Undo*, *Redo* | `tickora_undo`, `tickora_redo`, for the agent's own steps |
| *Copy*, *Cut*, *Paste*, *Paste Here*, *Duplicate*, *Alt* and a handle | `tickora_copy_objects`, also into another level; `tickora_delete_object` after it for *Cut* |
| *Delete* | `tickora_delete_object`. Above the number in *Preferences* the person is asked |
| *Rename* | `tickora_rename`, or `name` of `tickora_set_object` |
| Handles that move, turn and size; every field of *Details*; folders of the *Outliner* | `tickora_set_object` |
| *Drop to Floor* | `drop_to_floor` of `tickora_set_object` |
| *Bake Light* | None. An agent runs the program `bake_light` ([bake-light.md](design/bake-light.md)), and the editor reads the file it writes |
| *Snap to Grid* | `snap_to_grid` of `tickora_set_object`, with the size of the grid |
| *Reset Turn and Size* | `"turn": [0, 0, 0]` with `"set": {"scale": null}` |
| *Select All of This Kind*, *with This Mesh*, search in the *Outliner* | `tickora_list_objects` with `kind` or `folder`; every tool then takes the ids |
| Settings of the world and the name of a level | `tickora_set_level` |

### Events, scripts, materials, items and meters

| In the editor | Tool |
| --- | --- |
| *When Something Happens*, *Changed By* | `tickora_set_event`, `tickora_read_script` |
| *Script* | `tickora_read_script`, `tickora_write_script`, graphs too |
| *Graph*: *Make a Function*, *Rename This Function*, *Add a Value* | `tickora_change_function` |
| Warnings at the bottom | `tickora_check` |
| *Material*: change, *New*, *Copy*, *Make Its Material*, *Take Off* | `tickora_set_material`, and the setting `material` of an object |
| *Item*, *Meter*: change, *New*, rows of a list | `tickora_set_item`, `tickora_set_meter` |
| *Item*, *Meter*: *Rename* | `tickora_rename` |
| *Item*, *Meter*: *Delete* | `tickora_delete_file`. The person is asked |
| Lists of the models, pictures and sounds a setting can hold | `tickora_describe_kind` tells the endings; the agent lists the folder `assets/` with its own file tools |

### Looking and playing

| In the editor | Tool |
| --- | --- |
| Flying through the 3D view | `location`, `rotation` and `fov` of `tickora_level_picture` |
| *Go To* | `look_at` of `tickora_level_picture` |
| *Hide*, *Show All* | `hide` of `tickora_level_picture`, for one picture |
| *Lit* to *Graphics Cost*, eight views | `view_mode` of `tickora_level_picture` |
| *Collision*, *Triggers*, *Creature Senses* | `outlines` of `tickora_level_picture` |
| *Creature Minds*, *Only the Chosen Creature* and their panel | `minds` of `tickora_screenshot`, and `tickora_creatures`, for the game the agent plays itself. It does not look into the game that a person plays |
| *Icons* | `marks` in the answer: the pixel of each object without a model |
| *Play*, *Stop* | `tickora_play` |
| *Debugger*, and marks in the *Script* and *Graph* panels | `tickora_debug`, see [live-debugging.md](design/live-debugging.md). With `"game": "alone"` it marks the game the agent plays itself, and `tickora_step` ends at a mark |
| *Play in Window* | `tickora_play` with `"in": "window"`. The person is asked |

### On purpose only a person

| In the editor | Why |
| --- | --- |
| Answering a question of the editor, about an agent or about files another program changed | An agent that answers its own question asks nobody |
| *Preferences*: what an agent may delete, and the rest | They protect the person from the agent |
| Undoing a step the person made | It is the person's work |
| *Open Project...*, *Open Level*, *Exit* in the person's editor | It takes away what the person is looking at. Every tool names the level it works in |
| What is selected, hidden and shown in the 3D view, the tool in the hand, the size and switch of the grid, *Grid*, *Mouse*, panels and layout | The person's own view. An agent chooses its own in each call |
| *Terminal* | It is the person's own; an agent has one of its own |
| Keys and mouse in a Play of the editor | The person plays there. The game's own server plays with `tickora_step` |
| Listening to a sound, *Keys and Mouse*, *About* | Nothing is changed by them |

### Views in a picture

`view_mode` takes `lit`, `unlit`, `wireframe`, `lit_wireframe`, `triangles`, `light_only`, `culling` and `cost`. `legend` in the answer says what the colours mean. With `cost`, `milliseconds` has the time of each part of the lit picture on this graphics card, or null when the card does not tell. With `culling`, `culled_from` takes a camera string: what is skipped from there is red in a picture from anywhere else. The same code draws these views in the editor.

`look_at` stands where all the named objects are in the picture, turned by `rotation`. A wall between can hide them; `hide` leaves it out.

### Another name

`{"what": "item", "name": "rag", "to": "cloth"}` moves the file and follows the name in other items, in levels and in scripts, as one step. `what` is `item`, `meter` or `object`; an arrival is an object, and the exits that lead to it follow. `by_hand` names what was left as it is and may still have the old name: a script or graph with the name in backticks, in two pieces such as `"ra" + "g"`, or in a text; an item file that cannot be read; a level with letters, which is no longer played, whose item or exit names it. When another object has the new name already, it is named there too, with the scripts that may mean either. Nobody looks at the Rust code of the game, at recorded games, at saved games and at names a script makes from variables: they may still have the old name, a recorded game may end with another hash, and `not_looked_at` says so in every answer. The person is not asked, because nothing is lost: what the file held is in the new one, and the old one is kept as a backup. After a no to deleting an item, it cannot be renamed for two minutes. After an undo in the editor, call the tool again: `tickora_redo` does not take a file away there. A rename made with no editor open and not saved leaves the old file in place when an editor opens, and `news` says so.

### Bringing a backup back

`tickora_read_backups` lists the backups with their age and who wrote them. With `backup` it compares each file in it with the project as it is now, and with `file` too it reads that file, so an agent can take over one object by hand.

`tickora_bring_back` asks the person. The window says first how many objects go away, then when the backup was made and which files change: levels with the number of objects now and then, those that lose most first, then scripts, items and meters, and assets last. It names eight files and says how many more there are, and how many objects those lose. The settings that change in `tickora.json` are named too; a backup whose first level would not be there is refused. A no holds for every backup for two minutes.

What a backup takes away is a deletion too. After a no to deleting objects or a level, and while such a question waits, a backup that takes one of those objects away is refused. With *Deny* in *Preferences* it is refused when it takes away more objects than the number there.

After a yes:

- Everything as it is now is kept first, with what the person has not saved and what was undone. If that cannot be written, nothing changes.
- The files come back as one step of the agent, which either can undo. They are written with the next save.
- When one of the files that are written at once cannot be written, the answer says what was done before it.
- `tickora.json`, own kinds and languages are written at once and are no step, as when the person does it. The window names them.
- Baked light is in no backup. When a level comes back otherwise than it was baked, the editor says that its light is older than the level, and the person chooses *Bake Light*.
- A file that is not in the backup stays. In a backup of work that was never saved, what changed since then stays as it is now. To take the backup's version there, the person uses *File > Backups...*, which asks about each.

With no editor open it is refused, because nobody can be asked.

## A game that cannot start

A game whose first level is faulty does not end its server. Every call about the running game answers with the reason, in the words the game itself uses, the tools that build levels work as always, and `tickora_reset` starts the game once the level is mended.

## Doctor

`doctor` checks that the binary can do its work on this machine. It reports the version, the protocol versions, the graphics adapter and every registered host, and for each host it loads the assets of the first scene and renders one test frame and one block of sound. It opens no window and plays nothing.

A frame fails if it cannot be rendered or is one flat colour. A sound block fails if it has the wrong length or if replaying it gives different samples. A silent block is not a failure. A model, picture or sound of yours that cannot be used is named and fails; parts of a file the engine does not show, such as a skeleton, are only notes.

For a part that failed, a `to do` line says in plain words what usually helps. `register` is the entry for a client's JSON file, with the path of this binary.

In a packaged game ([packaging.md](packaging.md)) `doctor` also reads `package.json` beside the binary and fails if the game was packaged with another version of the engine.

The exit code is 0 when everything passed, 1 when something failed and 2 for a wrong option. `doctor --json` prints the same report as one JSON object, with `passed` at the top and on the package, the adapter and each host's assets, frame and sound, and `error` on a part that failed.

`TICKORA_ADAPTER` picks the adapter: `auto`, `hardware` or `software`.

## Files

Every file argument of the tools (`path`, `sheet`, and the golden folder a scenario's `screenshot` names) goes through one check in `crates/tickora-mcp/src/paths.rs`:

- The path is relative, without `..`.
- It stays inside the server's working directory after links are resolved. A link that leads outside is refused, and so is one whose target is missing.
- It is not a folder, a device or a pipe.
- On Windows, names the system reads as something else are refused: devices such as `CON`, streams such as `a.txt:b`, and names ending in a dot or a space.

A refused path is a tool error, so the agent can read the reason and try again. The working directory is the folder the client starts the server in, normally the project.

The check runs just before the file is opened, so it does not protect against another program swapping a file for a link in between. Hard links cannot be told apart from ordinary files and are followed.

The command line has no such limit: `scenario`, `--wav` and `--sheet` take any path.

## Protocol versions and output schemas

The server speaks two eras of the protocol on the same connection: 2026-07-28, where each request carries its version in `_meta`, and the older versions that begin with `initialize` (2025-11-25, 2025-06-18, 2025-03-26 and 2024-11-05).

Every tool returns `structuredContent` and declares its shape in `outputSchema`, in JSON Schema 2020-12, with the same JSON repeated in a text block. Output schemas entered the protocol in 2025-06-18, so a client on an older version gets the tool list without them. Every schema has an object at its root, which the versions before 2026-07-28 need. A tool error has `isError: true`, a message and no `structuredContent`.

The schemas are in `crates/tickora-mcp/src/schemas.rs`. They list every field a result can hold, but do not forbid others, so a client with a cached list accepts a newer server.

## Tests

`crates/tickora-mcp/tests/hardening.rs` and `crates/tickora-mine-mcp/tests/hardening.rs` start the built binaries in a temporary folder:

- A handshake in both eras: open, list the tools, call one, stop, with a time limit.
- Real results from every tool that needs neither an editor nor a build, checked against the schemas the server lists.
- Malformed messages and arguments from a seeded generator, among them broken JSON, wrong types, extreme numbers, hostile paths and damaged session files. After each one the server must still answer a ping, and nothing may be written outside its folder.

The tools that need an editor are tested in `crates/tickora-mcp/tests/linked.rs`, and with the real editor in `crates/tickora-editor/tests/asking.rs` and `templates/starter/tests/agent.rs`.

`TICKORA_FUZZ_SEED=<number>` moves the generator to other seeds. A failure prints the seed, the case and the message that caused it.
