# The Tickora editor: first steps

Status: steps 1 to 17 are built; step 16, the live link, has a page of its own ([live-editing.md](live-editing.md)). The first 13 are in `crates/tickora-project`, `crates/tickora-render`, `crates/tickora-level`, `crates/tickora-mcp`, `crates/tickora-editor`, `crates/tickora-app` and `templates/starter`; some checks of step 11 are still open, and `notes/editor-progress.md` has the state of each step. It follows `docs/research/engine-1.0-answers.md`, which is fixed. Progress: 37 searches done, versions read from crates.io and GitHub; nine more searches on HPL3's map files.

Words used: a *level* is one place in a game, an *object* is one thing in a level, a *command* is one change to a project, a *kind* is a type of object with its list of settings, a *tick* is one simulation step (60 a second), the *agent* is a coding agent such as the one in the terminal panel.

## The short answer

- **Toolkit: egui, with eframe for the windows.** It is the only one of the four compared that uses our wgpu 30 and winit 0.30 today without a feature marked unstable, and docking, node graphs and tests without a window already exist for it.
- **The data comes before the window.** Steps 1 to 5 build the level file, the command list, the picture of a level and the agent's tools. They need no new library and no window, and an agent can furnish a level when they are done.
- **One command list for everybody.** The mouse, the agent and undo all go through it.
- **The editor is a library each game links**, as `tickora_app::run` is today. Projects without Rust use a ready-made editor program.

## What the first usable editor does

It is finished at step 18. A person can:

1. Open a project and see its level in 3D, with the list of objects on the right, the settings of the selected object under it, and the project's files below.
2. Fly around, click an object, move, turn and size it, copy it, delete it, and drag a mesh in from the files.
3. Press Play and walk the game in that same view, or in a separate window, then stop and find the level as it was.
4. Type `claude` in the terminal panel, ask for a change, and see it appear.
5. Undo any of it, whoever did it, and save.

Not in it: Blueprints, modelling, terrain, timeline, material and particle panels, Git panel. They come later as more panels on the same command list.

**Layout and look.** The 3D view has several views, see "Views", and a ground grid, because most levels of a horror game are too dark to build in. UE4's places: toolbar on top, 3D view in the middle, Outliner and Details on the right, content browser below, and the terminal beside the 3D view at full height, as Felipe asked. UE4's keys: W, E and R for move, turn and size, End to drop to the floor, Ctrl+D to copy, Alt+P to play ([Epic's list](https://www.unrealengine.com/en-US/tech-blog/designer-s-guide-to-unreal-engine-keyboard-shortcuts), [snapping](https://dev.epicgames.com/documentation/en-us/unreal-engine/actor-snapping-in-unreal-engine)). The style is flat and dark, one accent colour, thin line icons, no gradients. Every colour, size and space lives in one text file, as Rerun does in its [design tokens](https://docs.rs/crate/re_ui/latest/source/src/design_tokens.rs): `crates/tickora-editor/themes/`.

## Crates and who owns what

| Crate | Owns | Must not know |
| --- | --- | --- |
| `tickora-project` (new) | Project and level files, kinds, commands, undo, comparing two versions of a file, backups | Windows, graphics, egui, MCP |
| `tickora-level` (new) | Turning a level into a `Scene3`, finding the object under a pixel, outlines and icons | egui, undo |
| `tickora-editor` (new) | Windows, panels, input, the terminal, the link to the agent, Play | What any one game does |
| `tickora-mcp` (grows) | The agent's editing tools; they build commands and nothing else | egui |
| `tickora-app` (grows) | A game that runs without owning a window, for Play inside the editor | The editor |
| `tickora-render` (grows) | A renderer on a device it is given, and a picture another library can show | egui |

Only `tickora-editor` depends on egui. If egui turns out wrong, that crate is what we lose.

**How a game gets its editor.** A third small program beside `main.rs` and the `-mcp` one, whose `main` calls `tickora_editor::run::<MyGame>(folder)`. `tickora-new` writes it. It sits behind the feature `editor`, so building the game itself never compiles the editor, and `cargo editor` in the game's folder starts it. The editor then knows the game's own kinds and can run its Rust rules. This is how [Fyrox](https://fyrox-book.github.io/beginning/scripting.html) works: the editor crate is part of each project and links the game. The download holds the same editor linked with the engine's built-in game, for projects without Rust.

## The project on disk

```
tickora.json                 name, format version, first level, settings
levels/cellar.level.json     one level
prefabs/wall_lamp.prefab.json
graphs/                      Blueprints, later
assets/                      as today, with manifest.json
src/                         only if the game has Rust
work/editor/                 this PC only, ignored by git: panel layout, backups, agent link
```

### A level

```json
{
  "format": "tickora-level 0",
  "name": "Cellar",
  "world": {
    "ambient": [0.0022, 0.0026, 0.0032],
    "fog_end": 2200
  },
  "objects": [
    {
      "id": "point_light-k3f9",
      "kind": "point_light",
      "name": "Lamp by the stairs",
      "folder": "Lights",
      "at": [420, 150.5, 198],
      "set": {
        "attenuation_radius": 640,
        "color": [1, 0.72, 0.4],
        "intensity": 4.6
      }
    }
  ]
}
```

Rules that keep changes small and easy to read in Git:

- **One writer, one way to write.** The same level always gives the same bytes. Settings are in a fixed order, short lists stay on one line, and a value equal to its default is left out.
- **Objects are sorted by `id`,** and an id never changes. Moving a lamp changes one line. Two people adding things rarely touch the same lines. Godot added [lasting ids to its scene files](https://docs.godotengine.org/en/stable/tutorials/migrating/upgrading_to_godot_4.6.html) in 4.6, so that nodes survive being moved or renamed.
- **An id is the kind plus four random characters,** so a person can read it. Names are free text and may repeat.
- **`at` is the place and `turn` is pitch, yaw and roll.** Size belongs to the kind: `scale` on a mesh, `size` on an area.
- **Positions are centimetres and angles are degrees, both with at most two decimals,** kept in memory as whole hundredths. `Fx::from_ratio(n, 100)` turns them into simulation numbers, so no float reaches hashed state (ADR 0001). Finer input is rounded when it enters, not when it is saved. Colours and light strengths stay ordinary numbers, because only the renderer reads them.
- **Unknown settings and kinds are kept, shown as a warning and written back.** A newer level opened by an older editor loses nothing. Only a file with a higher format version is refused.
- **Version 0 means the format may still change.** It becomes 1 when the first real game uses it. From then on, the editor converts old files after a backup.

### How HPL3 stores a map

Found after nine more searches, and by reading the source of tools that write these files.

- **It is XML text.** [A Blender add-on](https://github.com/cadehaley/BlenderHPL3export/blob/master/__init__.py) reads and writes it with an ordinary XML library, and a modder tells another to [change a map in a text editor](https://forum.frictionalgames.com/thread-56176-post-365556.html).
- **One map is several files, split by type of object:** `sample_map.hpm`, `sample_map.hpm_Entity`, `sample_map.hpm_Light`, `sample_map.hpm_StaticObject` and more, [kept in one folder](https://wiki.frictionalgames.com/page/HPL3/SOMA/Getting_Started/Edit_Your_First_Map). Terrain adds [pictures](https://forum.frictionalgames.com/thread-56176-post-365556.html) such as `.hpm_Terrain_diffusecolorblend.png`. HPL2 kept [everything in one file](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/NewEditors/Common/EdScnWorld.cpp), in one section for each type.
- **Inside a file are named sections.** Each has its own numbered list of asset paths and its own objects. The add-on keeps its objects in a section called `Blender@HPL3EXPORT`, and the main file of one SOMA map has a list called `RegisteredUsers`. The log of that map, in the same forum thread, loads its asset lists many times over. That looks like one section for each person at each PC; I found no text from Frictional that says so.
- **An object is one element with named settings:** `ID`, `Name`, `CreStamp` and `ModStamp` (times made and changed), `WorldPos`, `Rotation`, `Scale`, `FileIndex` (a number in the asset list) and the settings of its type.
- **Ids are numbers.** When an id is taken, HPL2 [gives the object a new number while loading](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/NewEditors/Common/EdWorld.cpp). HPL3 does so too [when it opens an HPL2 map](https://forum.frictionalgames.com/thread-31080-post-328768.html).

| HPL3 | Tickora | Why |
| --- | --- | --- |
| Text, objects with named settings, place and rotation on every object | The same | It is simple and it works |
| Split by type of object | One file for each level for now | One file is simpler, and an agent reads a room in one go. If saving gets slow, we split as HPL3 does |
| Objects point to a numbered list of assets | Each object holds the path itself | Adding one asset would change numbers all over the file |
| Times on each object | None | Git has them, and the same level would no longer give the same bytes |
| Ids are numbers, and a taken one is replaced | Ids with random characters, and a clash is an error | Two people adding objects do not meet |

### Kinds

A kind is a table: name, settings, and for each setting its type, unit, limits, default and one line of help. The engine brings `mesh`, `point_light`, `spot_light`, `area`, `start`, `save_place`, `checkpoint` and `prefab`. A game adds its own from Rust, such as `creature`. The same table draws the Details panel, checks files, and tells the agent what it may set.

### How it maps onto the Rust games we have

| Today | In a level | When |
| --- | --- | --- |
| The starter's `layout.txt` | 352 placed objects in `levels/cellar.level.json`. Between the two it was one `tiles` object with rows of letters; that kind is gone (step 27 of `objects.md`) | Done |
| Numbers at the top of the starter's `look.rs`: fog, ambient, bulbs | `world` settings and light objects | Done, step 13 |
| `layout.csv` placements | `mesh` objects, through a one-time importer | After step 18 |
| `Game::sim(seed)` | `sim_at(seed, start)`, which exists: the level's name is the start | Step 12 |
| `collision.json` from the physics design | `collision`, `collision_profile` and `physical_material` on `mesh` objects; `crates/tickora-collision` reads the level. Shape objects are not made yet | Done for meshes, physics step 23 |
| The coal mine | Stays as it is until Felipe moves it to physics | His decision |

**The two first levels** are in `templates/starter/levels`. Both are made of placed objects, so the editor shows them whole: `docs/design/editor-empty-room.png`. The player walks on what is solid. [editor-cellar.png](editor-cellar.png) is the cellar when its rooms were still letters.

A game keeps its rules in Rust and reads where things are from the level. A saved session stores a short fingerprint of its level, so an old recording warns instead of quietly ending differently.

## One command list for mouse, agent and undo

Every change is a command. Nothing else may touch a project.

- **Few commands:** create, delete, set a value, rename or move to a folder, and the same for whole files. A group of them is one step with a name, such as "Move 3 lamps".
- **Each step stores the old and the new value, who did it (person, agent, or a change from outside) and its name.** Undo writes the old value back.
- **A command is checked before it runs.** A wrong one changes nothing and says why.
- **One list.** Ctrl+Z takes back the last step, whoever made it. A new step after an undo drops what was undone.
- **A drag is one step.** The view follows the mouse, and the command is made when the button is released. `Project::preview` gives the level as a command would leave it, without running it; Details uses it for dragged numbers and picked colours, and the handles of step 9 do too.

The history is one line of steps with a place in it: undo moves the place back, redo moves it on, and a new step drops what lay ahead. It is written for Tickora and shares no code with Frictional's editor, so it can go under all of Tickora's licences. Unreal groups changes too: [a transaction opens and closes around a change](https://dev.epicgames.com/documentation/unreal-engine/API/Editor/UnrealEd/FScopedTransaction). Ours differs in one way: steps are data, not code, so they can be saved, sent by the agent, listed in a panel and compared.

**The three ways in:**

1. **Panels and mouse** build commands directly.
2. **The agent's tools** build the same commands. When the editor is open, it listens on `127.0.0.1` with a random port and a secret word, both written to `work/editor/link.json`. The `-mcp` program the agent starts finds that file and passes its changes on. When no editor is open, it opens the project by itself, with no window. The agent sees the same tools either way, and stays on stdio. Plain local web servers are open to [attacks from web pages](https://cheatsheetseries.owasp.org/cheatsheets/MCP%5FSecurity%5FCheat%5FSheet.html); a secret word and no HTTP avoid that.
3. **Files changed by another program.** The editor looks at the changed times of the project's files once a second while it is in use, and a thread of its own looks at `assets/` twice a second, also while the editor rests. It compares old and new by id and adds the differences as one step, marked "from outside", which can be undone. If the same setting also has an unsaved change, the editor asks which one to keep. See "Files from outside and backups".

**What asks the person:** deleting a file, deleting many objects of a level, and changing `tickora.json`. The editor shows a question, and the tool's answer is yes, no, or "still waiting" with a number to ask again. With no editor open, all are refused. Deleting a few objects inside a level is an ordinary step that can be undone, so it does not ask; above which number it asks is in *Preferences*.

This covers the editor's tools only. An agent in the terminal can also run any program on the PC, and the editor cannot stop that. Its own rules and the automatic backups are the guard there.

## Files from outside and backups

Step 18. The code is `outside.rs`, `both.rs` and `backup.rs` in `tickora-project`, and `outside.rs` and `backups.rs` in `tickora-editor`.

### Which files

| Files | Changed outside | Backed up |
| --- | --- | --- |
| Levels, scripts, graphs, materials, items, meters | One step for all that changed between two looks. A new file is no step, because undoing it would delete a file. A file that is gone is a step, and Undo brings it back | Yes |
| `tickora.json`, languages | Read again, no step, because the editor has no command for them | Yes |
| `kinds/` | Not used until the project is opened again; a warning says so | Yes |
| Pictures, models, sounds | Read again on a thread of their own, also while the game plays | No |
| `scenarios/`, `src/` and all else | Not looked at | No |

### When both sides changed something

- Different objects, or different settings of one object: both stay, and nothing is asked.
- The same setting: the editor shows both values and asks *Keep Mine*, *Take the Other* or *Decide Later*. After *Decide Later* saving asks again, and until then the file on disk is not touched.
- A script, a graph, a material, an item or a meter counts as one setting. So does an object that one side deleted.
- When both changes together would make a level that cannot be read, the whole file is asked about.
- A file that cannot be read, or is gone or empty, is looked at a second time before it counts, because another program may be in the middle of writing it. A broken one is a warning, the editor keeps what it had, and saving refuses to write over it.
- While the game plays in the 3D view, or a value is being dragged or typed, the look waits. Material files and the files of assets do not wait for the game to end ([editor-events.md](editor-events.md#files-of-assets-while-it-plays)).

### What an agent may delete

*Preferences* has a setting for an agent that deletes many objects of a level: *Allow*, *Ask* or *Deny*, and the number above which it counts as many, 50 at first. It is `agent_deletes` in `editor-settings.json`, beside the mouse and the look. `Guard` in `crates/tickora-link/src/many.rs` holds the rule and what was deleted in the last five minutes; the editor asks it for every step that comes over the link, and the agent's server asks it when no editor is open. The status bar names the level, "Agent: Delete 40 objects in Cellar", and *Show* goes to that level. `docs/mcp.md` has the rest.

### Backups

A backup is a folder in `work/editor/backups/` with plain copies of the files, named after its time in UTC and its reason, `<year>-<month>-<day>_<hour>-<minute>-<second>_before-play`. When all in it was written by an agent or by another program, the name ends in `_agent` or `_another-program`. A person can open and copy them without the editor. One small file lies beside them, `last-written-by.txt`: who wrote each file of the project last, with a print of what was written. Without it everything counts as the person's. A backup does not say that a file was deleted.

| When | What is copied |
| --- | --- |
| The project is opened | Files that differ from their newest copy |
| Before each Play | The same, with what is not saved yet. Nothing changed: no new backup |
| Before saving, and before a change from outside is taken | The files that are written over or changed |
| Before a backup is brought back | What is there now |
| Before a project of an older Tickora is converted | The whole project without its assets. It is never removed by itself (`old-projects.md`) |
| Before an agent deletes or writes over something the person changed and did not save, before a deletion he agreed to | All that is not saved, and what goes |
| Before the person deletes or renames an item or a meter | The same, under its own reason, "Before you deleted or renamed something" |
| Before Redo ends while it holds steps the person took back, by anything but his own next change: an agent's step, an agreed deletion, a file that another program changed, a backup brought back | The files as Redo would make them. The status bar says so. A change that makes no step, an agent's save and Play leave Redo as it is. When no copy can be made, the step of the agent is refused, and the change of the other program waits and the status bar says why |
| Never | Steps the person took back, when he does something new himself or closes the editor, as in every editor |
| 10 seconds after a step that is not saved | All unsaved files, and what they looked like when saved. Each new one takes the place of the one before, and saving removes it |
| The person leaves without saving | The same, kept in the list |

- **After a crash** the copy of unsaved work is still there, and the editor offers it when it opens the project. It comes back as one step that can be undone, and no file is written until the person saves. If a file on disk was changed since, the same question as above is asked, so an old backup never wins by itself. Said no, it stays in the list.
- **File > Backups...** lists them. *Bring Back...* asks first. Levels, scripts, graphs, materials, items and meters come back as one step. The other files are written at once, after a backup of what they hold now, so that can be brought back too.
- **What is kept:** the newest 20, then the last one of each day for 30 days. This is counted four times: for what the person wrote, for what an agent wrote, for what another program wrote, and for what was kept before it went away. So a night of an agent's saves leaves the person's last versions there. What went away, by an agent, by another program or by the person himself, stays 30 days, however many copies that is, while all backups together are under 500 MB. Above that the oldest go first, the agent's before the person's. The person's last version of each file is never removed. The newest copy of a file is never removed, nor is unsaved work that was not answered yet. Only folders in `work/editor/backups/` whose name is that of a backup are ever removed.
- **No half files.** A backup is written under another name, pushed to the disk and then renamed. A file of the project is saved in the same way, one after the other, so a crash in between leaves some old and some new, each whole; the unsaved copy brings the rest back.
- **The server of an agent** that saves without an editor makes the "before saving" copy too, by the same code (`Backups::keep_before_saving`). Of its own unsaved work it keeps nothing; what an editor that stopped had not saved, it keeps at once.
- **A second editor** on the same project does not offer the work of the first.

### Tests

| Part of the check | Test |
| --- | --- |
| A file edited by another program becomes one step | `a_level_edited_by_another_program_becomes_one_step`, `a_script_is_read_when_it_is_written_and_again_when_it_changes` |
| A save by the editor makes none | `a_save_by_the_editor_makes_no_step` |
| The same setting changed on both sides asks | `the_same_setting_changed_on_both_sides_asks_which_one_stays` |
| A killed editor offers its last backup | `a_killed_editor_offers_what_was_not_saved`: a second process works without a window and is killed |
| No half file | `a_program_killed_while_it_writes_leaves_no_half_file_and_no_half_backup`: killed twelve times while it writes |

Not tried: a power cut, a full disk, and a project on a network drive.

### Open choices for Felipe

The first option is the one built.

| Question | Options | Undo |
| --- | --- | --- |
| How changes are noticed | a. Changed times, once a second while the editor is in use, and twice a second for `assets/` on a thread of its own (recommended: no new library, and a game's files are few). b. The libraries `notify` and `notify-debouncer-full`, named in "What we reuse": the editor would also notice while it lies idle in the background | `watch_files` in `outside.rs` |
| A script or material changed on both sides | a. Ask, as for a setting (recommended: neither text is lost without a word). b. The text on disk wins and Undo brings yours back, as it was before | `Joining::text` in `both.rs` |
| One answer for all | a. One answer for everything in the question (recommended: short, and rare). b. One for each setting | `Asks::Outside` |
| How often unsaved work is copied | a. 10 seconds after a step (recommended: little is lost, and a level is a small file). b. After each step. c. Every minute | `SECONDS_UNTIL_KEPT` |
| How many backups stay | a. 20, then one a day for 30 days, 500 MB (recommended). b. More, for a long project without git. c. A setting in Preferences | `NEWEST_KEPT`, `DAYS_KEPT`, `MOST_BYTES` |
| When a backup cannot be written | a. Saving and Play go on, with a warning in the status bar; an agent's step or save is refused (recommended: a full disk must not stop a save that still fits). b. Stop and ask | `back_up` in `open.rs` |

## Game view and Play

### One graphics device for both

Tickora's `Renderer` makes its own private device today. The editor needs one device for panels and 3D view, or every picture would have to pass through main memory.

- **Who makes it:** `tickora-render`, so the adapter choice stays in one place. eframe takes it through [`WgpuSetup::Existing`](https://docs.rs/egui-wgpu/latest/egui_wgpu/struct.WgpuSetupExisting.html).
- **How a picture reaches a panel:** the renderer draws into an `OffscreenSurface`, as it does now for tests, and egui shows that texture through [`register_native_texture`](https://docs.rs/egui-wgpu/latest/egui_wgpu/struct.Renderer.html).
- **Colours should match with no conversion.** Our pictures are `Rgba8Unorm`, already gamma encoded. [egui's shader](https://github.com/emilk/egui/blob/0.38.1/crates/egui-wgpu/src/egui.wgsl) expects exactly that. Step 7 proved it: the pixels in the panel are the renderer's own.

Four things in `tickora-render` must change, all found by reading the code:

| Today | Needed |
| --- | --- |
| The device asks for `downlevel_defaults`, which stops at 2048 pixels | The size limit the card really has; an editor window is often 2560 or 3840 wide |
| `OffscreenSurface` cannot be read by another shader | One more texture use, and access to its view |
| `draw3` waits until the card has finished | A way to draw without waiting |
| A picture is at most 2048 pixels a side (`MAX_SIZE`) | Can stay at first: the 3D view is drawn smaller and stretched, as the game window does now |

wgpu 31 is out, but [egui-wgpu 0.38.1](https://crates.io/crates/egui-wgpu/0.38.1) needs 30. **Tickora stays on wgpu 30 until egui moves.**

### Play and the simulation

- **Play makes a new simulation from the level as it is now,** saved or not. The simulation never sees the project, and the project never sees the simulation. Stop throws the simulation away. Unreal also [plays a copy](https://forums.unrealengine.com/t/pie-editor-how-to-change-a-variable-value-without-resetting-the-actor/265477).
- **The same loop runs it.** `Stage`, `Pacer` and `advance` from `tickora-app` do the ticks. The panel only supplies time, keys and mouse. So a game played in the editor has the same replay hash as the same keys played with no window. That is the test of step 14.
- **Every Play is recorded** as a `.tkil` session, so the agent can replay what the person just did. It lies in `work/editor/play/<number>` beside a copy of the levels as they were, and the game reads that copy: `Options::project`, `--project` on the command line. The separate window of step 15 is given the same folder.
- **A change while playing** shows at the next Play for now. Later: looks (lights, materials, meshes without collision) show at once. A change to rules or places starts a new simulation and replays the keys to the same tick. That is exact, and slower the longer you play; it uses saved states once the engine has them.
- **A Rust change** builds a new editor program under another file name, because Windows locks a running one. The editor saves its undo list, panel layout and session, starts the new program, and that one replays to the same tick.
- **Separate window:** the same program started again with `--game`, the folder of that Play, the level and the seed. It is a process of its own, so a crash there does not touch the editor. It ends when the editor closes the pipe to it, so it never outlives the editor. Godot runs [every game this way](https://docs.godotengine.org/en/stable/tutorials/editor/game_embedding.html) for that reason.
- **A panic inside the editor's Play** is caught, shows its message and stops Play. The copy of the levels is the backup of unsaved work.
- **Mouse:** a click in the view gives it to the game, Shift+F1 takes it back, Esc stops, as in Unreal. The game in the view never gets Esc; its pause menu is tested in the separate window, where Esc keeps its normal work. Every button and the wheel go to `Running::button` and `Running::wheel`, as in a window; the events of controllers go to `Running::pad` before each frame, with or without a click.
- **When nothing moves, nothing is drawn.** The view is redrawn only after a change, so the editor leaves the card free.

## What we reuse

Versions and minimum Rust are from crates.io.

| Need | Looked at | Decision and reason |
| --- | --- | --- |
| A whole editor | [HPL2's editors](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/tree/master/HPL2/tools/NewEditors) (C++), [Fyrox](https://github.com/FyroxEngine/Fyrox), [Godot](https://docs.godotengine.org/en/stable/tutorials/editor/game_embedding.html), [Bevy's prototype](https://github.com/bevyengine/bevy_editor_prototypes), [Jackdaw](https://docs.rs/crate/jackdaw/latest) | **Adapt HPL2's logic**, write the panels ourselves. Each of the others edits its own engine's scenes. HPL2's code for undo, selection, grid and edit modes is small and close to our games |
| Window toolkit | [egui](https://github.com/emilk/egui) 0.38.1 (wgpu 30, Rust 1.95), [Slint](https://docs.slint.dev/latest/docs/rust/slint/wgpu_29/) 1.19.1 (wgpu 30, marked unstable), [iced](https://crates.io/crates/iced_wgpu) 0.14.0 (wgpu 27), [gpui](https://docs.rs/gpui-pre-wgpu/0.3.0/) (wgpu 29 in the snapshot found), [dear-imgui-rs](https://crates.io/crates/dear-imgui-wgpu) 0.24 (wgpu 30, C++, Rust 1.97) | **Use egui with eframe.** Same wgpu, all Rust, and the most ready parts for editors. eframe brings windows, clipboard, typing in other scripts and lost-screen handling. Its loop can be [wrapped](https://docs.rs/eframe/latest/eframe/fn.create_native.html), so a game gets raw keys |
| Docking | [egui_dock](https://github.com/anhosh/egui_dock) 0.23, [egui_tiles](https://github.com/rerun-io/egui_crates) 0.19, [egui_dockspace](https://docs.rs/egui_dockspace/latest/egui_dockspace/) 0.11 | **Use egui_dock.** Tabs, splits, floating panels, saved layout. egui_tiles is well kept but has no floating panels that I found. egui_dockspace can pull a panel out to a second screen, but went from 0.4 to 0.11 in about ten days; look again later. Found in step 6: egui_dock 0.23 stores floating panels without their place, and a layout never drawn cannot be read back, so the editor has its own layout file |
| Move, turn and size handles | [transform-gizmo](https://github.com/urholaukkarinen/transform-gizmo) 0.11 (Rust 1.96), HPL2's `EdEditModeSelectTool*` | **Our own, in `tickora-editor`.** transform-gizmo is two egui versions behind and brings a second copy of egui's drawing library, steps from where the object stands and not on the grid, and cannot size one side in centimetres |
| Icons | [egui-phosphor](https://github.com/amPerl/egui-phosphor) 0.15, [egui-lucide](https://crates.io/crates/egui-lucide) 0.2, [egui_material_icons](https://crates.io/crates/egui_material_icons) 0.10 | **Use egui-phosphor.** A font of thin line icons for egui 0.38, under MIT or Apache, so an icon takes a colour and a size as text does. I saw the other two only in the list of crates.io and tried only this one. Its helper that mixes icons into text is not used: the text font has signs of its own at the same numbers |
| Node graphs | [egui-snarl](https://github.com/zakarumych/egui-snarl) 0.14 (egui 0.38) | **Use later, for drawing only.** Our file stays the graph. Not needed for the first editor |
| Terminal | [alacritty_terminal](https://crates.io/crates/alacritty_terminal) 0.26, [egui_term](https://github.com/kemokempo/egui_term) (egui 0.35 on its main branch, tested on Windows by its author; the published 0.1.0 is on egui 0.31), [vt100](https://crates.io/crates/vt100), [portable-pty](https://crates.io/crates/portable-pty) 0.9 | **Use alacritty_terminal, adapt egui_term's drawing and keys.** The first holds both the screen and the [Windows and Linux shell connection](https://github.com/alacritty/alacritty/blob/master/alacritty_terminal/src/tty/windows/conpty.rs), so portable-pty is not needed |
| Watching files | [notify](https://github.com/notify-rs/notify) 9.0.1 with its [debouncer](https://docs.rs/notify-debouncer-full) 0.8 | **Not used yet.** Asking for the changed times does it without a library. Adding both is an open choice, see "Files from outside and backups" |
| Undo | HPL2's action list, [undo](https://crates.io/crates/undo) 0.52, [json-patch](https://docs.rs/json-patch/) 6.0 | **Write our own.** HPL2's code is under the GPL alone, which the small studio and paid licences cannot include. The `undo` crate stores code-like edits. json-patch names list items by position, which breaks when objects are sorted, and I found no way back in it. Ours is a few hundred lines on ids |
| Git | [git2](https://crates.io/crates/git2) 0.22, [gix](https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md) 0.91, the `git` program | **Use git2, without its network parts.** gix lists checkout, reset, stash and merge as not done. The `git` program may not be on a player's PC |
| Backups | Unreal's [autosave and recovery](https://dev.epicgames.com/documentation/en-us/unreal-engine/recovery-hub-in-unreal-engine) | **Write our own.** Project files are small text, so a dated copy of the changed ones is enough |
| Tests of panels | [egui_kittest](https://docs.rs/egui_kittest) 0.38.1, [egui_mcp](https://github.com/rerun-io/kittest_inspector/tree/main/crates/egui_mcp) | **Use egui_kittest.** It clicks and takes pictures with no window. egui_mcp can later let an agent drive the panels themselves |
| Level file | `serde_json`, already in the workspace | **Use for reading, own writer.** Its writer puts every number of a list on its own line |

I checked that these libraries resolve together with one wgpu (30.0.2), one winit (0.30.13) and one egui (0.38.1), plus the second drawing library noted above. Step 6 compiled egui, eframe, egui_dock and egui_kittest with Rust 1.96, on wgpu 30.0.1. The versions above were still the newest on crates.io then, and egui-wgpu still needed wgpu 30.

## Mouse, menus and keys

Taken from Unreal, looked up in [its viewport controls](https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-controls-in-unreal-engine). Every act of the editor stands once in `ACTS` (`src/acts.rs`) with its name, its key and what it needs. The menus, the right click, the toolbar, the tooltips and the window *Keys and Mouse* are all made from that table, so none of them can say something the code does not do. The moves of the mouse stand in `MOVES` (`src/moves.rs`) in the same way.

- **A right click is a menu until it drags.** The pointer may tremble by 4 points. Past that, or when a flying key or the wheel is used, it is a look around and no menu comes.
- **The pointer is held** from the first movement of a drag and put back where it was, so a drag never ends at the edge of the screen.
- **Speeds follow the distance** to the surface under the mouse, or to the selection.
- **The clipboard holds a level file** with the copied objects in it. The same reader checks it, so a broken paste changes nothing.
- **New Project** uses `tickora-new` and offers the horror game and the empty room. The empty room is only the level that opens first in the editor: `first_level` in `tickora.json` stays the cellar, which the tests and `win.json` of the game play.
- **Folders are chosen** in the system's own window, through [rfd](https://github.com/PolyMeilex/rfd).

Nothing of this part is ported from HPL2.

Pictures: [the start](editor-joined-start.png), [the cellar and a live terminal](editor-joined-cellar.png), [the menu of a lamp](editor-joined-menu.png), [a game playing in the view](editor-joined-play.png), [the menu of an object](editor-menu.png), [Keys and Mouse](editor-keys.png), [About](editor-about.png).

## Views

Decided by Felipe: all of them, a level opens dark the first time and then as it was left, and a change with several objects selected goes to all.

| | HPL2's level editor | Godot | Unreal | Tickora |
| --- | --- | --- | --- | --- |
| Where | *View > Render mode* | A list in the view | A list in the view | The button that names the view, and the View menu |
| With lights | Shaded | Default | Lit | Lit |
| Without | none | Unshaded | Unlit | Unlit |
| Edges | Wireframe | Wireframe | Wireframe, Lit Wireframe | Wireframe, Lit Wireframe |
| Light alone | none | Lighting | Lighting Only, and Detail Lighting with normal maps | Light Only, with normal maps |
| Cost | none | Overdraw | Shader Complexity, Light Complexity | Graphics Cost |
| Triangles, culling | none | Occluders | none found for whole objects | Triangles, Culling |
| Collision | none in the editor | not looked up | Player Collision | Collision, over any view |

Read in [HPL2's viewport](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/editors/common/EditorWindowViewport.cpp), [Godot's list](https://straydragon.github.io/godot-csharp-api-doc/4.4-stable/main/Godot.RenderingServer.ViewportDebugDraw.html) and [Unreal's viewport modes](https://dev.epicgames.com/documentation/en-us/unreal-engine/viewport-modes-in-unreal-engine). Frictional has two views in the editor and keeps the rest in a second program, [its map viewer](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/mapview/MapView.cpp), with check boxes such as "Draw physics info", "Draw occlusion debug info", "Render sounds" and "Render path nodes". The names and keys here are Unreal's where it has one.

**One view, and outlines over it.** Only one view can be on. Collision, triggers and senses are switches, so a trigger can be seen in the lit level.

**How each is drawn.** The renderer's own passes are not changed.

- Triangles, Light Only and Culling draw the same scene with other colours and no textures (`shades.rs`).
- Lit Wireframe, Graphics Cost and the outlines are drawn over the finished picture by `Inspector` in `tickora-render` (`renderer/inspect.rs`). It keeps its own copy of the positions, made again only when a mesh moved.
- Graphics Cost counts how often each pixel is really coloured, with the depth test and the order of the objects in the level. The engine draws repeated meshes together and leaves out what a wall hides, so its own count can be a little different. The times come from the card's own clock for the lit picture. It waits for the card, in this view only.
- Culling asks the renderer's own test. `skipped` in `renderer/skipped.rs` and `record3` both use `Sight::of` and `Solid::of`, walls that hide included. The camera is held from the moment the view is chosen, and is not remembered.
- Collision reads the same parts as the game's collision file (`tickora_collision::parts`), so it shows the solid shapes and not the models. It is made again after a step, not during a drag.
- Creature Senses draws `sees_lit_to`, `sees_dark_to`, `sees_wide`, `hears_to` and `catches_at` where the creature starts, as if there were no walls.
- Creature Minds draws over the playing game, see [creature-minds.md](creature-minds.md).
- The Debugger stops the playing game at a line or box and shows what runs, see [live-debugging.md](live-debugging.md).

**Left out until they are true.** `Shade::is_offered` and `Act::is_offered` keep a view out of every menu.

- Culling is offered only while the renderer leaves something out.

**What is remembered** is in `work/editor/levels/views.json` in the project (`remembered.rs`), written half a second after the last change and on leaving. Pictures and tests write nothing unless they ask for it.

### To build and check

This section is built, and its tests pass on Windows and Linux.

1. `cargo clippy --workspace --all-targets`. `Cargo.lock` was changed by hand: `tickora-editor` now needs `tickora-collision`.
2. `cargo test -p tickora-physics outline`, `-p tickora-collision`, `-p tickora-render --test inspect` and its unit tests.
3. `cargo test -p tickora-editor`: `views` is new; `play`, `apart`, `together` and `menus` changed for Esc and the views.
4. The starter's `editor` test: the cellar now opens lit.
5. By eye: Lit Wireframe on a slanted wall, for edges that flicker or sink in (the depth offset in `inspect.rs` is a guess); the key over a small view; *Multiple Values* in a narrow panel.
6. Measure: flying with Lit Wireframe and with Collision in the mine; dragging a number with 2,000 objects selected; opening Collision in a large level, because it reads the models from the disk.
7. Light Only on a level with metal and glowing surfaces: it must be grey, with the real surfaces joined in.
8. By hand: Esc while the game has the mouse, and close and open the editor on a level left in another view.

## Steps

Each is one sitting. "Alone" means nothing else may change that crate at the same time. No check opens a window.

| # | Step | Needs | Parallel | Done when |
| --- | --- | --- | --- | --- |
| 1 | `tickora-project`: kinds, level, reader and writer | none | with 3 | 10,000 random levels from a seed are written, read and written again with the same bytes; a file with shuffled lines comes out the same; each kind of bad file fails with the object's id; Windows and Linux write the same bytes |
| 2 | Commands and undo in it | 1 | with 3, 4 | 10,000 random commands, all undone, give the first bytes, and all redone, the last; a refused command changes nothing |
| 3 | `tickora-render`: device given or shared, larger window limit, readable offscreen picture, draw without waiting | none | with 1, 2; alone in its crate | All golden pictures unchanged; two renderers on one device draw the same bytes as one; a second shader reads the picture and gives the same bytes; the mine's frame time is unchanged |
| 4 | `tickora-level`: level to `Scene3`, object under a pixel | 1 | with 2, 3 | A sample level with the starter's meshes draws twice with the same bytes; hiding an object changes only its area; a click in the middle of each object finds its id |
| 5 | Agent tools with no window: open, list, describe a kind, place, set, delete, undo, redo, save, picture of the level | 2, 4 | alone in `tickora-mcp` | The built program, over stdio in an empty folder: place a lamp, take a picture, undo, save, and the file is byte for byte as before; the existing random bad-message test covers the new tools |
| 6 | Rust 1.96 for the whole project, then `tickora-editor`: egui, empty panels, layout saved | decision 1 | alone | Clippy and the tests of the whole workspace pass with 1.96; egui_kittest finds every panel by name; closing and opening gives the same layout |
| 7 | The 3D view in its panel, fly camera, redraw only on change | 3, 4, 6 | with 8 | Pixels of the 3D view in the editor's picture equal the renderer's own; 100 idle frames draw the scene once |
| 8 | Outliner and Details, built from kinds | 2, 6 | with 7 | A test types a new strength for a lamp: one step in the list, right value in the file, Ctrl+Z brings it back |
| 9 | Select in the view, handles, snapping, copy, delete, drop to floor | 7, 8 | with 10, 11 | A test drags a handle by a known amount: the object is where it should be, in one step |
| 10 | Theme file and icons | 6 | with 7 to 9 | Pictures at 1920x1080 and 3840x2160 for Felipe; text contrast at least 4.5 to 1, checked by a test |
| 11 | Content browser: files, small pictures, drag into the view | 7 | with 9, 10 | A test drags a mesh into the view: a new object, one step |
| 12 | `tickora-app`: a game that runs without owning a window; levels as named starts | 1 | with 6 to 11 | The mine's hashes, screens and frame time unchanged; `one_room` runs through the new path with the same hash |
| 13 | Both first levels: the starter, a small horror game, reads its level from a file, and an empty room | 5, 12 | with 9 to 11 | The starter's win and lose scenarios pass unchanged with the converted level, and its pictures are byte for byte the same; the empty room opens without warnings, draws the same bytes twice, and a player can walk in it |
| 14 | Play inside the view, stop, record; panics caught | 7, 12, 13 | with 15 | Same keys in the editor's Play and with no window give the same replay hash; after Stop the project's bytes are unchanged; a game made to panic leaves the editor alive |
| 15 | Play in a separate window | 12 | with 14 | Tested with `--headless`: the second process gets the unsaved level and returns the same hash |
| 16 | The live link: port, secret word, agent steps in the same list, questions to the person | 5, 8 | with 14, 17 | Two processes: the agent places a lamp, the panel lists it, Ctrl+Z removes it; a wrong word is refused; deleting a file waits for an answer |
| 17 | Terminal panel | 6 | with 14, 16 | A shell prints a line and it is on the grid; a recorded run of a full-screen program, resized ten times, leaves the same screen as a fresh one; no process is left after closing |
| 18 | Watching files, one step per outside change, backups | 2, 6 | with 14 to 17 | A file edited by another program becomes one step; a save by the editor makes none; the same setting changed on both sides asks; a killed editor offers its last backup |

After 18, each its own design: prefabs, areas and event rules, Blueprints, creature and collision views, frame time panel, sound and mixer panels, timeline, importers, project conversion. After 1.0: Git panel, modelling, terrain.

**Steps 1 to 5 can start now.** They add no library. Nothing depends on the format yet, so throwing it away costs only these crates.

## Risks

| Risk | What we do |
| --- | --- |
| egui changes often, and its add-ons follow at their own pace | Exact versions; one upgrade at a time; everything egui in one crate |
| egui may look plain, or like a tool and not a product | Step 10 comes early and Felipe judges pictures. Rerun shows how far a theme file goes. The three looks of step 10 are ready for him |
| Arabic is only partly laid out by egui, according to [one small project's notes](https://docs.rs/crate/smtp-test-tool/0.1.5/source/src/fonts.rs); I found nothing official | The editor's own text is English at first. Text in games is a separate system. Test before promising an Arabic editor |
| Claude Code drew [double frames in Zed's terminal](https://github.com/zed-industries/zed/issues/52184), which also uses `alacritty_terminal`. The report was closed without a named cause | The recorded run in step 17, with resizing, is there for this. Then Felipe tries it by hand |
| Holding the mouse on Linux: a Wayland desktop [may refuse](https://docs.rs/winit/0.30.13/winit/window/enum.CursorGrabMode.html) | The game window has the same problem today. Try locked, then confined; the separate window is the way round |
| A game stuck in an endless loop freezes the editor | Play in the separate window; backup before each Play |
| A very large level: comparing and writing it all on each save | Step 1 also times 10,000 objects. Measured with a game running on the PC: 71 to 81 ms to make the text, 133 to 150 ms to read it, 2.6 MB. If a save takes over 100 ms, split the file by kind, as HPL3 does |
| Editor and physics both change what a level is | Physics steps 23 and later read this file. Whoever arrives second adapts |
| Editor and game share a GTX 1080 | The view is drawn once per change. Measured in step 7 on an RTX 3060 with a small level: panels and 3D view together are done in under 2 ms at 1920x1080. No GTX 1080 has been tried yet |

## Decisions for Felipe

The first option is the recommended one. Work goes on with it until he decides. Decisions 2, 6 and 7 are made.

1. **Toolkit.** *When: before step 6.*
   - **egui (recommended):** fits our graphics version today and has the most parts ready, so the editor arrives sooner.
   - Slint: smoother design tools, but its link to our graphics is marked unstable, and docking and node graphs would be ours to write.
   - Our own, on Tickora's renderer: exactly our look, and years of text boxes, menus and scrolling first.
2. **Newer Rust. Decided by Felipe: Rust 1.96 for the whole project.** egui needs 1.95 and the handles 1.96. There is one number to remember, and people with an older Rust have to update.
3. **Where a game with Rust runs when you press Play.** *Before step 14.*
   - **Inside the editor, with the separate window as the second button (recommended):** real panels over the running game, one graphics device, and the debug views need no extra link.
   - Always in its own process, as Godot: safest against crashes, but placing its window inside ours is fragile on Linux, and each debug view must be sent across.
4. **One file for each level, or one for each object.** *Before the format becomes version 1.*
   - **One for each level (recommended):** an agent reads a room in one go and a change shows as a few lines.
   - One for each object, as UE5: two people never touch the same file, but a room becomes hundreds of files. Unreal users complain that [changes get hard to read](https://forums.unrealengine.com/t/feature-request-one-file-per-actor-include-actor-name-in-external-actor-file-names/243514).
5. **May the agent undo your steps?** *Before step 16.*
   - **Only its own last step (recommended):** it cannot take back your work by mistake. You can undo everything.
   - Anything in the list: simpler, and risky while you both work.
6. **First levels. Decided by Felipe: both, as in Unreal.** The horror starter is small, tested, and shows a whole game. The empty room is for beginning from nothing. New Project offers the two.
7. **The look. Decided by Felipe: Ash, for now.** Neutral grey and blue. The yellow of Canary is easily taken for the box round what is selected. Canary and Iron stay as theme files. The same screen in the three: [editor-looks.png](editor-looks.png). In Ash the selection box, the warnings, the accent, the held handle and the three axes are tested to be far apart in colour.

## Decision records this would need

Listed only; none is written or changed here.

- **A visual editor is part of 1.0, built on egui.** The PRD names an editor as a non-goal, so its sections 4 and 7 change too.
- **Project and level files:** JSON, ids, whole hundredths. It builds on 0001 and does not change it.
- **One command list, and the local link** between the agent's program and an open editor. The PRD speaks only of stdio.
- **A game is linked into its editor;** Play makes a fresh simulation.
- **0003 needs a follow-up** when objects stop following the tile grid. Physics needs the same one.
- 0002 stays: top, front and side views in the editor are for building, never a game's view. 0004 stays.

## What I could not check

- The editor has been drawn without a window only; no real window has been opened yet. So holding the mouse while flying or playing, and sound during Play, are not tried either.
- How it feels on Linux, on a GTX 1080, or on two screens with different scaling.
- The inside of an HPL3 map file from Rebirth or The Bunker. What is written under "How HPL3 stores a map" comes from SOMA's editor, a public tool that writes its files, and forum posts.
- UE4's Shift+F1 and the default places of UE5's panels: from general knowledge; no page I opened confirms them.
