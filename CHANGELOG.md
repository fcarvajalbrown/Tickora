# Changelog

All notable changes to Tickora, an agent-native game engine in Rust for first-person 3D games, with a deterministic simulation core, a built-in MCP server, scenario tests and headless screenshots. The format follows Keep a Changelog and versions follow Semantic Versioning; each version is one phase of `ROADMAP.md`.

## [Unreleased]

### Added

- **Functions of graphs with values of their own** (`docs/design/graphs.md`): a function takes up to six values, objects too, and gives one. A box that runs it has a field for each, goes on at once or when the function is done, and *Compare a Value* splits by what it gave. Scripts hand values over with `run("scare", object("Lamp"), 1.5)`. A wrong kind or count is told before play, and the debugger steps into and over them.
- **Make a Function** in the Graph panel: chosen boxes become a function, a double click opens it, a new name reaches every caller, and *For every level* keeps it in `graphs/`. An agent has `tickora_change_function`.
- **Step over a function** in the debugger: *Step Over*, and `step_over` of `tickora_debug`, go past what a line calls; *Next Line*, and `step_into`, go into it.
- **Marks in the Graph panel**: a right click on a box marks it or takes the mark away, a dot shows it, and the box where the game stands is coloured.
- **Marks for the game an agent plays alone**: `tickora_debug` with `"game": "alone"` marks a line or a box, and `tickora_step` ends there and tells where it stands, with the values and who called. New games start their server with the feature `live-debugging`; the game itself has none of it.
- **Projects of an older Tickora** (`docs/design/old-projects.md`): the editor lists what would change and asks; a yes keeps a backup of the whole project, converts it and shows the list. An agent does the same with `tickora_open_project`, and `convert_project` without an editor, which also takes it back. Rooms drawn with letters become placed pieces. A project of a newer Tickora is refused and not touched.
- **A debugger** in the editor (`docs/design/live-debugging.md`): while a level plays, the *Debugger* panel lists the events and functions that run, shows and changes what scripts keep, items and meters, and reads the chosen object. A click left of a line in the *Script* panel, or F9, stops the game there, with its variables and how it was called; then the next line, the line before, the next tick or on. Boxes of a graph are marked by name. Agents do the same with `tickora_debug`. A game built without the editor has none of it.
- **A winch** (`docs/design/ropes-and-carts.md`): a rope is wound and let out by a wheel, a lever or a script, at a speed, between two ends with events. Its load holds when it is let go, or runs back. `rail_room` has one.
- **Using things near a zoom area** (`docs/design/stick-and-zoom.md`): buttons, levers, loose things and an item of the pack, by the middle of the view or by a pointer that mouse and controller move. `socket_room` has a switchboard.
- **A dark plate behind words** (`docs/design/fonts.md`): every prompt, notice and message has the plate that subtitles had, so it can be read over a bright wall. It is a little darker than before and follows *Text size*.
- **A developer console** (`docs/design/console.md`): the key left of 1 opens it over the running game. It goes to levels and objects, gives items, calls actions and functions, reads and sets values and meters, flies, goes through walls, freezes creatures, slows and stops time, draws ways and areas, and shows frame times, memory, the log and script mistakes, with completion and history. What it changes is recorded like a step of the player. A script or one line of Rust adds commands. `package.py` leaves it out of a finished game unless `tickora.json` has `"console": true`.
- **Stick and zoom areas** (`docs/design/stick-and-zoom.md`): a loose thing that fits snaps into a `stick_area` and is held, and a `zoom_area` brings the view near. `socket_room` in the starter shows both.
- **Ropes, chains, carts and trolleys** (`docs/design/ropes-and-carts.md`): a `rope` hangs from its place, swings when somebody walks into it, comes to rest, carries a loose thing, rings when it is pulled, and is cut or told to let go. A `cart` rolls on a track of `rail` points with slopes and switches, pushed, pulled, ridden or sent by a function, and stops for what stands in its way. A `trolley` rolls ahead on its own wheels. Creatures hear a cart and walk round it. `rail_room` in the starter shows them.
- **Water and swimming** (`docs/design/water.md`): a `water` is placed in the editor as a box. The player wades slower and louder the deeper it is, swims where he cannot stand, dives, and climbs out over a low edge. A meter falls `while` he is `under_water` or `in_water`. Light things float and heavy ones sink, marked lamps go out, and creatures wade but stay out of the deep. A function, a lift or a wheel raises and lowers it, and saves keep it. It darkens with depth, bends what lies in it, mirrors the room and has a view from below. The starter has a room to try it in, `--start flooded_room`.
- **Creatures on several floors** (`docs/design/objects.md`, "Floors above each other"): a creature walks, hunts, searches and loses the player in a house with stairs, and under a bridge as well as on it. Doors and no-go areas act on their own floor, and a noise on the floor above is no longer beside it. The warning that it uses only one of two floors is gone. The starter has a house to try it in, `--start two_floors`.
- **Headphones**, a setting of the player in the starter, off at first (`docs/design/headphones.md`). With it on, every placed sound comes from its direction: in front or behind, above or below, left or right, and it moves as the head turns and looks up. Music and sounds without a place stay as they are, and the simulation does not know it. `tickora_listen` takes `headphones` to hear it as a player does, and `Mixer::set_levels` switches it in a game's own code.
- **The Graph panel** in the editor: what happens in a level drawn as boxes and wires, with a list of boxes to search, lists for objects and actions, undo in the editor's one history, mistakes on the box they belong to, and the box that ran lit up during Play (`docs/design/graphs.md`). `egui-snarl` draws it.
- **Things that break** (`docs/design/breaking.md`): a loose thing with `breaks` breaks by a hard blow, by a creature in whose way it stands, or by the action `smash`. A maker sets the blow it stands, its sound, how far off it is heard, what it leaves and which item was in it. A board across a doorway is a loose thing that is `fixed`. It stays broken after a load and through an update, and no one is held up by the pieces. The starter has a room to try it in, `--start breaking_room`.
- **Hiding spots, no-go areas and path nodes** (`docs/design/hiding.md`), placed in the editor. The player hides with Use; a creature that did not see him go in does not know he is there, and one that saw him, hears him or sees his lamp pulls him out. No creature enters a no-go area, not even while it hunts. Path nodes give a creature its round. The starter has a room with all three, `--start hiding_room`.
- **Particles** (`docs/design/particles.md`): dust, smoke, steam, sparks, drips and embers under *Add > Particles*, each a ready set of the same settings to change. Lamps and the lantern light them with their shadows, fog darkens them, and they fade before walls. Functions and graphs switch them on and off or make them burst. They are only seen: no creature notices them and no saved game changes by them. Players choose all or half. The starter's `dust_room` shows all six.
- **Glass** (`docs/design/glass.md`): a material with `"drawn": "glass"` shows what is behind it, in its tint, from both sides. `clear` says how much is seen through, the alpha of its picture where it is dirty, `bend` how far bumps and curves shift what is behind. Lamps glint on it, its rim shines at a flat angle, light and baked light go through, and panes, bottles, smoke and fog lie in the right order. The material panel, the small pictures and the views of the editor show it, and a model's own blended material comes in as glass. The starter's `glass_room` has a wall of it.
- **Mirrors** (`docs/design/mirrors.md`): a material with `"drawn": "mirror"` on a flat side shows the room from its other side, with creatures, particles, glass, stains, fog and lamps in it. The alpha of its picture is dirt and rotten silver, bumps bend what is seen. It is drawn only while it is seen, at half size, one plane in a picture and none inside another. The editor shows it, and a player can switch mirrors off. The starter's `mirror_room` has an old one with a lamp opposite, and a clean one.
- **Two rooms of the starter for what had none**: `stone_hall` has baked light, stains and an echo zone, and `hunting_room` a hunter with a round, a passage no creature enters and music in layers that follows it.
- **Jumping and crouching** in the starter (`docs/design/jump-crouch.md`), on keys and controller, both can be changed. One press crouches and the next stands up, or *Hold to crouch* in the settings. Crouched steps are slower and quieter, a landing is heard by how far he fell, and no creature sees a crouched player over what he is behind. `src/tuning.rs` has the numbers and switches either off. The level `drop_room` has a gap, a drop and a low passage.
- **Bake Light** (`docs/design/bake-light.md`): a `light_box` laid around a room, a click in the editor, and the light that floor and walls throw back is in the picture, coloured by them and by each lamp. The World says when it is older than the level. `bake_light` does the same without the editor, the starter draws it, and packing stops when it is old.
- A placed creature can have the mind of the mine's hunter: set `mind` to `hunter`, and it notices by degrees, combs the places where it lost the player and moves on. Its numbers are settings, its behaviour tree is a text file to copy and change (`assets/trees/hunter.tree` in the starter), and `model` gives it a model that moves (`docs/design/placed-hunter.md`).
- **Backups** in the editor: when a project is opened, before each Play, before saving, and 10 seconds after a change that is not saved. After a crash the editor offers the unsaved work, and *File > Backups...* brings back an older copy. Both ask first and can be undone (`docs/design/editor.md`).
- A level changed in another program while the editor is open becomes one step that can be undone. When the same setting also has an unsaved change, the editor shows both and asks which one stays; the same now holds for scripts, materials, items and meters. `tickora.json` and languages are read again too.
- The cellar a new game begins with is a level like any other: walls, floors, lamps, door, oil and creature are 352 objects that are moved and copied in the editor, in a folder for each room (`docs/design/objects.md`, step 26). It was drawn from letters before. A game saved in the old cellar does not load.
- The cellar is won with a key: the door to the hatch is locked, a note beside the save lantern says where its key lies, and the lamp above the key goes out once it is taken. All of it is placed objects and a few lines of script (`docs/design/objects.md`, step 28).
- The starter has models of a rusty key, a handwritten note, a lit lantern where the player saves and a lamp with a bulb under an enamel shade, and sounds of a locked door, a lock turning, a key, paper and a match for saving. `tools/small_things` makes the models (`docs/assets.md`).
- Ladders, marked ledges, lifts, levers and wheels are placed in the editor and need only settings. The player climbs, rides, pulls and turns them with his hand, each tells events and scripts what happened, and a wheel holds a door or a lift as far open as it is turned. `pushes_things` of a level lets the player push loose things by walking; it is on in new levels. The starter has them all in `levels/machine_room.level.json` (`docs/making-a-game.md`).
- A meter shows: its file darkens the edges, adds grain, takes colour away and plays a sound as it moves, smoothly, and draws a bar only if asked to. The starter has a sample, `--project samples/fear` (`docs/design/meters-comfort.md`).
- *Head movement* in the settings, from 0 to 10, for the sway of walking, shake and the lean of the view. In the mine it steadies the view under a falling roof.
- *Colour-blind mode* in the settings: protanopia, deuteranopia and tritanopia, as the last step of the picture. Off, it costs nothing.
- A game that stops by a fault leaves one folder in `crashes/` with its log, its session and the facts about the computer, without the name of the user. Nothing is sent.
- `--limit MILLISECONDS` with `--measure` ends with an error when the slowest 1% of the frames take longer.
- A game uses any TTF or OTF font: `"font": "fonts/House.ttf"` in `tickora.json`, with no build step. Letters it lacks come from the built-in font (`docs/design/fonts.md`).
- A placed sound carries a `subtitle`, shown in the chosen language while it plays and can be heard. *Subtitles* in the settings is off, speech only, or speech and sounds.
- *Text size* in the settings, from 100% to 160%, for menus, notes, prompts and subtitles. Long pages scroll with keys, controller and mouse wheel.
- A game speaks several languages without Rust: one text file for each in `languages/`, chosen in Settings and kept. A text without words is shown in the first language and named in the editor's warnings and in the log. The starter has English and Spanish (`docs/design/words.md`).
- Rooms from simple shapes (`docs/design/room-shapes.md`): `box_shape`, `wedge_shape`, `stair_shape` and `cylinder_shape` are placed from the Add menu, sized by handles that move one side or by numbers, and any of them can be a hole that cuts a doorway through the others. A material keeps its picture's size in centimetres. What is seen is what stops the player, and the same level gives the same solid on Windows and Linux. `crates/tickora-shapes` does the cutting in whole numbers.
- A **Material** panel in the editor: a click on a surface or on a material opens it, sliders and pictures change it with a small lit view beside them, and the level changes while a value is dragged. New ones, copies, a material on one object only, undo, and mistakes with their line (`docs/design/materials-panel.md`). An agent does the same with `tickora_read_material` and `tickora_set_material`.
- Graphs, without their panel yet: a function can be a text file of boxes and wires beside the level, such as `levels/graph_room.graph.json` in the starter. It does, asks, checks, sets, waits, says, runs and cancels, with the same events, actions, limits and checks as a script, and each can run the other. A save made while a box waits goes on from that box (`docs/design/graphs.md`).
- The player takes hold of things with his hand: `loose_thing` is picked up, turned, thrown or dragged, `drawer` and `lid` follow the mouse, and so does a door whose `opens_by` is `drag`. Things that fall or are thrown make a noise by weight, speed and material, and the creature comes to look. The starter has a workshop to try it in (`--start workshop`, `docs/making-a-game.md`).
- **When Something Happens** in the editor's Details panel: a trigger, door, lamp or any other working object is told with clicks what to do to others, with undo and without a script. **Changed By** says who tells an object to do something, a dashed line shows it in the 3D view, and what is missing is told in plain words (`docs/making-a-game.md`).
- **Only if** in the steps of an event: a lamp is lit, the player has the key or carries an item, something happened before, with what is done if not. A step can take its object from a click in the 3D view or the Outliner.
- **Changes while the game plays** in the 3D view act at once: steps, names, prompts, lamps, speeds. Details names what waits for the next Play. A game takes part with `Game::change`, and a recording says in which tick it was changed (`docs/design/editor-events.md`).
- **Files of assets change while the game plays** in the 3D view, and in the 3D view without a game: a material, picture, model or sound that any program saves is seen or heard within about a second. A broken file keeps the last good one and says so. So does a deleted one until the game ends. What is solid waits for the next Play. A game takes part with `Game::wear` (`docs/design/editor-events.md`).
- **Models that move.** An *Animated Mesh* in a level plays the animations in its GLB or glTF file, once or in a loop; a model with animations that is dragged into the 3D view becomes one. One animation fades into the next. Events and scripts play and stop them and are told of a marked moment and of the end. No Rust. The starter shows it in `levels/hanging_room.level.json`.
- Panels **Item** and **Meter** in the editor: make, change, rename and delete what the player carries and what is counted, without a text file. A new name is followed in other items, levels and scripts, deleting asks first and keeps a backup, and a broken file is told with its reason (`docs/design/remembering.md`, "The panels").
- An exit follows an arrival that gets another name, in every level and in the same step.
- A **Script** panel in the editor with colours, the line of a mistake, and undo together with the level.
- Sounds and models in Details are chosen from lists, where a sound can be heard and a model seen.
- An agent makes items and meters (`tickora_set_item`, `tickora_set_meter`), a whole new game (`tickora_new_project`) and its package (`tickora_package`), and presses Play in the open editor (`tickora_play`). Items and meters are in the same list of steps as levels, for undo and saving, and what is not saved yet is in the next Play (`docs/mcp.md`).
- An agent makes a new level or a copy of one (`tickora_new_level`), copies objects inside a level or into another (`tickora_copy_objects`), lets one down to the floor, and reads and writes shared scripts and graphs. It plays a level in a window of its own after the person said yes in the editor; that window does not take the keyboard. `--in-background` does the same for a game started by hand (`docs/mcp.md`).
- An agent changes several objects in one step: `tickora_set_object`, `tickora_copy_objects` and `tickora_delete_object` take a list of ids or a whole folder, and move, turn, set, put into a folder, let down, copy or delete all of them or none (`docs/mcp.md`).
- The person decides in *Preferences* what an agent may do that deletes many objects of a level: *Allow*, *Ask* or *Deny*, above a number that begins at 50. The question names the level, the number and what is left. With no editor open it is refused (`docs/mcp.md`).
- An agent that saves without an editor open keeps the files it writes over as a backup, listed in the editor under *File > Backups...*, and is told when a level lost more than half its objects (`docs/mcp.md`).
- An agent looks through every view of the editor (`tickora_level_picture`: triangles, light only, culling, graphics cost, outlines of what is solid, of triggers and of creature senses), stands before chosen objects and leaves others out of a picture. It snaps objects to a grid, renames an item, a meter or an arrival so that all follows (`tickora_rename`), reads backups (`tickora_read_backups`) and asks the person to bring one back (`tickora_bring_back`). `docs/mcp.md` lists every action of the editor beside its tool.
- `scenario --new-hashes` writes new end hashes into a recorded game after a level was changed, when everything else in it still holds (`docs/scenarios.md`).
- `scenario --seeds 40` tries other seeds for a recorded game and says which still end as the file says; with `--new-hashes` it writes the first of them (`docs/scenarios.md`).
- An agent can delete a file (`tickora_delete_file`) or change a setting of the project (`tickora_set_project`) only after the person said yes in a window of the editor. With no editor open both are refused. The window says when the game starts in the level that would go. A no holds for a part of the same objects too.
- Before an agent deletes or writes over work the person has not saved, it is kept as a backup for 30 days while all backups are under 500 MB, and an agent's save that cannot keep what it writes over is refused. Many saves of an agent no longer push the person's versions out of the backups. What the person had undone is kept in the same way when an agent or another program ends Redo, and not when he does something new himself or closes the editor.
- `tickora_set_event`, `tickora_read_script`, `tickora_write_script` and `tickora_check`: an agent does the same through the same checks.
- The editor draws the models of placed doors, keys, notes, lamps and save places, and has an icon for every kind. The key of a door is chosen by name.
- A script follows an object that gets another name, and an object whose name is given to a second one, in the same step.
- A game can have several levels. An exit leads to an arrival in another level; the level that is left stands still and comes back as it was, proved by a hash of it. Saves and checkpoints hold every level. The starter has a store room behind a door of the small room.
- A creature with a name under "comes along" follows the player through the door while it hunts him. Its steps are heard first.
- Items: a thing to take that goes with the player into every level, and doors that open with it. Notes read and meters come along too.
- Every new game has its screens: a title, a pause, settings that are kept (volume, brightness, width of the view, screen, mouse), a pack and a journal. The pack uses, combines and drops things; the journal shows every note again, and a row `[new_page]` starts a new sheet. All by keys, mouse and controller. `docs/making-a-game.md` says how to change them.
- A light hangs on a wire when a maker ticks *Hangs*, and *Wire Length* says how long it is. The starter no longer hangs a bulb by itself from every light that points straight down; an older level gets a warning that says what to tick (`docs/design/objects.md`).
- Who dies twice within ten seconds of loading the same checkpoint finds *Go back further* first in the menu of the starter. It loads the checkpoint before (`docs/design/remembering.md`).
- `has`, `count_of`, `give` and `take_away` in scripts.
- "Loading" is drawn before a level is changed, so the picture never stands still without a word.
- In the editor, the level and the arrival of an exit are chosen from lists.
- Stains (`docs/design/bunker-air.md`). A `decal` in a level lays a stain on every wall, post or box its own box touches, clipped to the surface and with its bumps. A stain darkens, or covers with its own colour, bumps and roughness, as its material file says (`"drawn": "decal"`, `paints`, `opacity`, `cells`). No game uses them yet.
- `Objects::light_at` tells a game what light the lit lamps of a level throw on a place, as red, green and blue, so that a rule can depend on it. `Shine::falls_on` is the same rule for a light the game carries itself.
- In the mine, a roof that comes down on the Stooper stops on its back and holds it for six seconds. Then it backs out and the tunnel shuts behind it. `tickora-play` has the rule for any hunter (`Burden`, `Hunter::pin`).
- A slider for the width of the view in the settings of the mine, from 60 to 80 degrees.
- `docs/build-times.md` shows how long clean builds of the mine and the editor take on 2, 4 and 6 cores. `tools/build/build_times.py --shapes 2x2,4x2` times builds on smaller processors, imitated by hiding cores from the build.
- `tickora_app::pictures::play_in_pictures` plays a game with a bot while its pictures are drawn. It fails when a picture is refused, holds a value that is not a number, or stays one flat colour for too long. The mine is played with it from the lamp room to both endings, through every death, and through every menu page and setting in both languages; the starter and the rooms use it too.
- `Scene3::check` says whether the renderer would accept a scene, without drawing it, and `Renderer::unusable_light` counts the pixels whose light is not a number.
- *Creature Senses* in the editor shows how far each creature sees and hears.
- **Creature Minds** in the editor: while a game plays in the 3D view, lines and words show where each creature goes and why, whether it has the player in sight and by which light, what it heard, and where it last knew him; a panel tells it for one creature. An agent reads it with `tickora_creatures` and draws it with `minds` of `tickora_screenshot` (`docs/design/creature-minds.md`).
- A person in the editor and an agent work in one level at the same time. While the editor has a project open, the agent's tools change it inside the editor: each change shows at once in the 3D view, the Outliner and Details, the status bar says "Agent:" and offers Show, and both share one list of steps. The agent takes back the last step only when it made it. `docs/design/live-editing.md` has the plan and what is not built yet.
- `tickora-link`: the local link between the editor and an agent's program, on `127.0.0.1` with a secret word in `work/editor/link.json`.
- When the editor closes, the agent's program goes on with the files on disk; when the editor stops without closing, it keeps the levels it last saw as unsaved changes and gives them to the next editor as one step.
- Surfaces of metal and roughness (`docs/design/surfaces.md`). A material says how metallic, rough and shiny it is, whether it glows and whether its picture has holes, in code or in a text file of its own, `materials/<name>.material.json`. A glow lights nothing around it, and a surface with holes still throws a whole shadow.
- GLB and glTF models bring their own metal, roughness, shaded corners, glow and holes. Glass is still drawn solid, with a note.
- Colours painted on the corners of a model (`COLOR_0`) are drawn: they tint its picture, and their fourth part takes shine away. `paint` in a material file switches them off.
- A material file can be made of three others: `"drawn": "layers"`. The colour of each corner chooses between them, with colour, roughness and bumps, so one wall can be clean rock, broken rock and dust (`docs/design/surfaces.md`). A layer that is missing is named and another stands in.
- Smooth edges: a last pass that softens the stair steps along edges, off unless a game sets `Post::smooth_edges`.
- Two more switches in the settings of the mine: "Real surfaces" for wet rock, metal and skin, and "Smooth edges". Only the low preset has them off.
- `tickora_render::Detailed` makes simpler versions of a still mesh and takes the simplest that looks the same from where the camera is. `MeshInstance::hides` is a solid box inside a wall or door, and what lies behind it is not drawn. No game uses them yet (`docs/design/detail.md`).
- `FrameCost` counts the triangles drawn in the picture and in shadows, and the `detail_cost` example times a scene of many rocks.
- The editor's 3D view has six more views: Wireframe, Lit Wireframe, Triangles, Light Only, Culling and Graphics Cost. Collision and Triggers outline what is solid and what reacts, over any view.
- With several objects selected in the editor, Details shows the settings they share, and a change goes to all of them in one step.
- The editor opens each level as it was left, also after it was closed: view, outlines, grid, icons, step sizes and camera.
- `tickora-editor --picture` takes `--view` for one of the views and `--mark` for an outline.
- `tools/creatures/judge.py` checks the model of a creature in every clip: open edges, too many triangles, bad weights, stretched skin, and what differs from an older version.
- Files for things to carry and for meters such as health, `items/<name>.item.json` and `meters/<name>.meter.json`, read by `tickora-project`, with their rules in `tickora-objects`: a pack, combining two things, and meters that tell when a mark is reached. No game uses them yet (`docs/design/levels.md`).
- `tickora_objects::Away` puts a whole level away and brings it back, and refuses when anything in it differs. `following::Beings` keeps count of which level a creature is in and when it comes through a door after the player. No game uses them yet.
- Both endings of the mine, each with its last picture, words and sounds.
- The mine in English and Spanish, chosen under Settings, Display. Prompts and endings follow it.
- The mine's lantern has a shutter: a round glow or a beam. Creatures see each by what it really lights.
- The mine is played with a controller. No real one was tried yet.
- `coal-mine --start dream` opens the dream at once, and `surface` and `underground` the other beginnings.
- Kinds of objects list their events, actions and readings, and a level file can say under `on` what runs when something happens, with undo, for the editor and agents (`docs/design/objects.md`).
- `tickora-objects`: what placed objects do while any game runs, with the scripts of a level, delays, kept values and saving.
- Save places that can burn out after a number of uses, and checkpoints that save at the first visit or at every one and wait while a creature hunts, in `tickora-objects`.
- The starter plays the objects of a level: doors and keys, notes, creatures, exits, oil, triggers, save places and the level's scripts. `levels/small_room.level.json` is won with a key and lost to a creature. They are drawn and heard, a note opens as a sheet of paper, and what is said stays on the screen for 4 seconds.
- A placed creature reaches over a low locked door and catches who stands right behind it.
- A scenario of a game made from the starter can name its level with `start`.
- A project can have kinds of its own in files under `kinds/`, and a level's scripts are checked before play.
- Three creatures in the mine, made for it (`docs/design/creatures.md`). The Stooper hunts, comes to noise and learns what you get away with. The Hide, small and hung from the roof, startles you, puts your lantern out and calls the Stooper; it cannot kill. The Blind Mare hunts by ear in the dream.
- The dream after the lift: a last part drawn anew for each seed, with two ways past the Mare.
- Models with a skeleton, weights and clips are drawn and move through `tickora_render::SkinnedMesh`, as the mine's creatures do. One placed in a level stands still.
- Saving at any tick and loading again (`docs/design/saving.md`): `Runner::save` and `Runner::load` with the same hashes after it, saving by hand, at places and by itself at checkpoints in the starter, and `tickora_save_game` and `tickora_load_game` for agents. The mine demo has none.
- Play in the editor's 3D view hears every mouse button, the wheel and controllers, as the game's own window does. Saves and changed keys of a Play in the editor stay in the folder of that Play.
- `Hunter` walks any `Place`, so the points found by physics as well as tiles, and it can be saved with its `Director`.
- Controllers, read with `gilrs` (`docs/design/app-crate.md`): menus of every game work with one, and one that is unplugged lets go of its buttons and pauses the game. On Linux they need `--features controllers`; packages have it.
- Named actions in `tickora-app`: `Controls` and `ControlsPage`, a page on which the player changes every key, mouse button and controller button or picks a ready layout.
- The starter is played with a controller: the left stick walks at any speed, and prompts name the keys or buttons of what was touched last. Its menu has the "Controls" page.
- `tickora-physics` (`docs/design/physics.md`, step 22): bodies, traces, sweeps and overlaps over the solver, in centimetres and with a state hash.
- A walking player for `tickora-physics` (step 24): steps up to 30 cm, slopes up to 45 degrees, jump, crouch and fall.
- `rooms` (step 25), the first game on physics: a stair, a ramp, a ledge and a passage to crawl through. The starter and the mine still use the flat grid.
- The starter: placed models stop the player and the creature with their own shape, unless their `collision` is `none`. The player slides along them, steps onto low ones and stands on them; the creature goes round them; they block sight and muffle sound. The game renews a level's collision file by itself.
- `tickora-collision` in `crates/tickora-collision` (step 23) turns the placed models of a level into a collision file and names every object that cannot be made solid. Placed models have the settings `collision`, `collision_profile` and `physical_material`. Shapes in a model named `UBX_`, `USP_`, `UCP_` or `UCX_` are used for collision and no longer drawn.
- Your own models, pictures and sounds load (`docs/design/own-files.md`). GLB and glTF bring their own PNG or JPEG pictures; WAV, OGG, MP3 and FLAC are read at any usual rate and depth, and stereo music plays in stereo. Files in the asset folders are found without a list. A broken file is named and a placeholder stands in for it, and what the engine cannot show, such as a skeleton, is left out with a note.
- `AssetSet::load_what_works`, with `faults` and `dropped`, and `Playable::assets`, through which `doctor` names bad files and gives advice that fits.
- `crates/tickora-script`: the script language for objects, Rhai without floats, clock or lists, with limits that stop endless loops, recursion and growing texts. The same scripts give one hash on Windows and Linux (`docs/research/rhai-proof.md`).
- Cranking the mine's lift brings the player to the winch and turns the view to it, so an arm of normal length holds the handle. Letting go of E frees the player at once. `tickora_play::station` does it for any game.
- Timber props in the mine: carry one to a cracked roof to hold it, or knock one out to drop the roof behind you. `tickora_play::collapse` has a propped stage for any game.
- `tickora_play::breach` breaks grid tiles by blows, `load` counts what is carried and `toss` throws things that land with a noise, for any game. The mine's pickaxe and thrown coal that used them are out again, because bots won no more with them (`docs/research/mine-tools-test.md`).
- `tools/playtest/worth.py` compares playtests with a tool allowed, forbidden and absent, and bots can play on from a moment both with and without a tool.
- A hand crank on the mine's lift: holding E brings the cage down with no fuel and no power, slowly and loudly enough to call the monster, and what was done is kept when the player lets go. `tickora_play::crank` and `Hoist::haul` do it for any game, and the mine's scenarios and tool server take a `hold` input.
- Bots play the mine over many seeds and report wins, causes of death, dead ends, noise and tool use, with confidence intervals and a seed-by-seed comparison (`docs/playtests.md`). The runner is `crates/tickora-playtest` and works for any game. New bots: one that knows only what it has seen or heard, a hurried one, and one that wastes its fuel.
- The mine's monster hears the generator. Starting it calls the monster, and while it runs the monster lurks in the dark near it. `Senses::drone` and `StalkerTuning::drone_picks` in `tickora-play` do this for any game.
- The editor has a terminal (`docs/design/editor.md`, step 17) beside the 3D view, with tabs and every shell of the computer. It goes on while a game plays, and its shells end with the project or the editor.
- The editor has all moves of Unreal's mouse or Blender's, menus on a right click, New Project, Open Project and New Level, cut, copy and paste as text, and windows for its keys, preferences and version.
- What is hidden in the editor stays hidden for each level while the project is open.
- The editor plays a level in a window of its own (`docs/design/editor.md`, step 15), as a second process that cannot harm the editor: Play in Window, or Alt+Shift+P.
- `--headless --ticks N` plays a game with no window and prints its hashes, `--record PATH` chooses the session's file, and `--until-input-ends` ends a game with the program that started it.
- The starter game reads its levels from files (`docs/design/editor.md`, step 13): `levels/cellar.level.json` holds the map, lamps and fog, and `levels/empty_room.level.json` is an empty room to build in, started with `--start empty_room`. `tickora.json` makes the game a project the editor and the tools can open. `assets/layout.txt` is gone.
- `Source::parts` and `Source::empty_scene` in `tickora-level`: the meshes, lights and world of a level for a game that draws its own scene.
- `Grid::with_origin_column` and `light::reaches` in `tickora-play`: a map can start left of zero, and a lamp can stand anywhere.
- `tools/package/package.py` packs `tickora.json` and `levels/` with a game that has them.
- `tickora_screenshot` draws the game's prompts, hints and endings over the picture, from the same code as the window; `overlay` false gives the picture alone. `Playable::overlay` and `Host::overlay` give the text. The pause menu is not in it.
- `--measure SECONDS --headless --replay PATH` times a saved session as it plays, so lamps move and shadows are drawn again.
- Picture checks see the dark: every check compares a second time with both pictures brightened (`compare_brightened`, strength 2.2). `sees_dark` false in a tolerance object turns it off. The report gives the second comparison as `brightened`.
- The headless `--measure` gives the time of each effect on the graphics card: shadows, contact shadows, surfaces, fog, bloom, grade and text (`Renderer::time_effects`, with `wgpu-profiler`).
- Every mouse button, pressed and released, and the wheel reach a game through `Game::button` and `Game::wheel` (`docs/design/app-crate.md`). Buttons still down are let go when the game loses the focus.
- `tickora_app::Running` (`docs/design/editor.md`, step 12): a game that runs without owning a window. The game window now runs on it, and another program can hold one and supply time, keys, focus and mouse, with the same hashes.
- Named levels in `tickora-app`: `Game::starts` and `--start NAME`. A saved session keeps a short mark of its level, from `Game::level`, and `--replay` says when the level has changed since.
- `tools/mesh_gate` fails a mesh where more than 12 triangles meet at one point or that has too many long thin triangles, with its limits and named exceptions in `limits.json`. `tools/mesh_preview/wire_preview.py` draws two versions of a mesh as wireframes side by side, and `mine_shot --wire` draws the mine as one.
- `tickora-editor` (`docs/design/editor.md`, steps 6 and 7): the editor's window with five panels that can be moved and are kept, and a 3D view that shows the first level of a project and flies as in Unreal, with the right mouse button. The view is drawn again only after a change. `--picture` writes a picture of the editor and opens no window.
- `Renderer::submit3` takes an optional `Ground`, a grid with axes that meshes hide, in place of its overlay. A scene with more meshes than one buffer of the card holds is drawn from several, and one that needs too much returns an error, where both stopped the program before.
- `Renderer::resize_offscreen` gives a picture a new size without uploading its textures again.
- `tickora-project` (`docs/design/editor.md`, step 1): level files as JSON text and the kinds of object they hold. The same level always gives the same bytes, a bad file fails with the id of the object, and unknown settings are kept.
- `tickora-project`, step 2: every change to a level or a level file is a command in one list with undo and redo, ported from the action list of HPL2's editor. A group of commands is one step, and a refused one changes nothing.
- `tickora_project::ProjectFolder`: reads a project folder, which is `tickora.json` and `levels/`, and saves the levels that changed. It refuses to overwrite a file another program changed and never deletes one.
- `tickora-level` (`docs/design/editor.md`, step 4): a level file becomes a `Scene3`, and a pixel gives the objects under it, the nearest first, after the picker of HPL2's editor. Objects without a mesh, such as lamps, are found by a square around their place. What cannot be drawn becomes a warning, not a failure. `AssetSet::mesh_in` finds a mesh by its file.
- `tickora-mcp` edits levels with no window (`docs/design/editor.md`, step 5): `tickora_open_project`, `tickora_list_objects`, `tickora_describe_kind`, `tickora_place_object`, `tickora_set_object`, `tickora_set_level`, `tickora_delete_object`, `tickora_undo`, `tickora_redo`, `tickora_save_project` and `tickora_level_picture`. Every change is a step that can be undone, a save writes only the levels that changed, and the picture shows the level as it is before saving. Every game's tool server has them.
- `tickora_render::GraphicsDevice` (`docs/design/editor.md`, step 3): several renderers, or another wgpu library, can use one device. It allows textures as large as the card does, where 2048 pixels was the limit. `OffscreenSurface::view` lets another shader read a picture, and `Renderer::submit3` draws without waiting for the card, except on a software adapter. Pictures are unchanged.
- `tools/package/package.py` packs a game into one archive for Windows or Linux (`docs/packaging.md`): the program, its tool server, a readme with the controls, credits and the notices of every crate, the Rust standard library and the font. Linux packages have sound. `tools/package/smoke.py` unpacks an archive elsewhere and runs it without a window, and the `package` workflow does both by hand on GitHub without making a release.
- Packaged games open no console window on Windows. The game programs and the mine's server carry the icon.
- `log.txt` beside the sessions, a message box when a game without a terminal cannot start, and plain words when there is no graphics driver, desktop or sound device. `--data <folder>` chooses where a game keeps its files.
- `tickora-mcp doctor` checks each host's assets and the package it is in, says what to do about a failure and prints the registration for an MCP client.
- A starter game and the command that makes a new one (`docs/making-a-game.md`): `cargo run -p tickora-new -- <name>` writes a standalone first-person horror game with its own window, MCP server, scenarios, tests, art and sound, using the engine by path or from git. `templates/starter` is built and tested with the engine, and CI creates, builds and plays a new game.
- `tickora_mcp::GameHost`: a game describes its commands once (`Words`) and how it starts, draws and sounds (`Playable`), and gets the tool server's schema, JSON, saved inputs and scenarios. `Scene3::new(camera)` starts a scene, and `AssetSet::with_normal_maps()` shares normal maps by material name.
- `tools/audio_bake/bake.py --root` bakes the sounds of a game outside the repository, and `tools/interior_kit` copies a `materials.json` into the manifest.
- `tickora-app` (`docs/design/app-crate.md`): window, fixed-step loop, mouse, sound device, saved sessions and replay, settings files, canvas, font, menu state, headless measuring and the common command line, for any game that implements its `Game` trait. `examples/one_room` is a whole game on it.
- MCP tools `tickora_save_log`, `tickora_load_session` and `tickora_export_scenario`, and `--host <name>` to serve any registered host live.
- Brand kit around the canary logo (`docs/brand/README.md`): lockups for light and dark, a one-colour mark, README header, social preview, avatar, itch.io cover and banner, video thumbnail, and a press folder with a fact sheet and screenshots of the mine. `tools/brand/brand_kit.py` builds them from `specs/brand.json`, and `mine_shot --size` renders at any size.
- Canary logo in `assets/brand/`: SVG, `.ico`, favicon and PNG sizes, exported by `tools/icon/render_icon.py`. The Windows `tickora-mcp.exe` carries the icon.
- Playable coal mine (`docs/design/phase-9-playable-mine.md`): `cargo run --release -p coal-mine` opens a first-person game with a lamp, a monster that comes to noise and hunts on sight, a generator that burns limited fuel, a lift to reach and restart. Sessions are saved and `--replay` checks them against their hashes.
- `tickora-mine`, the mine's deterministic rules, meshes, lights and sounds, and the `"host": "mine"` scenario host with seven scenarios.
- The mine's player has visible arms: the lamp hand, the right hand holding a carried fuel can or reaching on Use, moving with the stride, and the beam and a small glow coming from the lamp. `mine_shot --hands` renders the poses.
- The mine's interface, under the title El Chiflón del Diablo: main menu over a slow view of the mine, pause menu, controls, credits, settings saved in `work/settings.txt` with a brightness calibration picture, a start card with the goal, fading key hints, prompts and fuel can count, and separate end screens for escape and capture. Text is the Special Elite typeface baked to anti-aliased overlay rectangles by `tools/font_bake`; `--skip-menu` starts playing at once.
- A tabbed settings menu in the coal mine: graphics presets and a switch per renderer effect, vsync and frame limit, and an engine tab with lit, unlit and wireframe views and a frame time, triangle, light, tick, state hash and adapter readout. `graphics_shots` renders and times every preset and switch.
- `tickora-render` draws to a window and to an offscreen target, with a pixel overlay.
- Normal maps from a GLB material's `normalTexture`, and per-scene sampling (`Scene3::sampling`) with trilinear and anisotropic filtering over CPU-built mip chains; nearest sampling stays the default (`docs/design/phase-8-normal-maps-filtering.md`). The mine uses both, with CC0 normal maps on rock, gravel, timber, rust and paint.
- Opt-in distance fog, beam haze, bloom, film grain, vignette and saturation (`docs/design/phase-8-air.md`). The mine uses them with a narrower, dimmer, near neutral torch beam, the coal-mine window holds one frame of latency, and turning no longer changes the lamp's shadows.
- Exposure areas and fog areas, after HPL3's (`docs/design/phase-8-exposure-fog-volumes.md`): `tickora_core::area` holds boxes with an exposure, a white point and a fixed point fade as simulation state, and `Scene3::fog_areas` draws fog inside up to 8 boxes. `tickora_screenshot` reports `fog_areas`, and the `air_areas` example shows both. The mine uses only the fog areas.
- Hemisphere light and irradiance probes, after HPL3's (`docs/design/phase-8-ambient-probes.md`): `Scene3::indirect` holds a sky and a ground colour and up to 96 boxes of baked bounced light, with a switch. `tickora_render::bake` bakes them on the processor, with the same bytes on Windows and Linux, and `ProbeField` reads and writes them as `.tkp` files with named sets. The `bounced_light` example shows a room with and without them. Nothing in the mine uses them yet.
- Screen-space ambient occlusion, after HPL3's but without its temporal pass, so a frame depends only on its scene (`docs/design/phase-8-ssao.md`): `Scene3::ssao` has a strength and a radius and is off by default, and `affected_by_ssao` on a point or spot light lets it dim that light too. The `soft_corners` example shows a room with and without it. Nothing in the mine uses it yet.
- `tools/build/gnu-env.sh` builds on Windows without the Visual Studio tools; `tools/build/linux-check.sh` runs cargo on a revision inside WSL.
- Mixer options that leave existing output unchanged: gain ramps across each block, and an `Occluder` that ducks and low-passes a source over 33 ticks in and 12 out.
- Coal-mine sound: rock muffles what is behind it, the mine creaks and drips every 8 to 25 s, heartbeat and breathing follow threat and running, the monster growls, snarls and exhales, the generator has a falling tone and sputters when nearly dry, loops fade under the end screen, and window output trims its rate, fades its edges and counts underruns and drops. `mine_bot listen` writes a lost and a won run as WAVs.

- Roofs that fall in the coal mine: the way in closes behind the player, and three cracked roofs come down on anyone who runs under them. The engine side is `tickora_play::collapse`, with `hoist` for a lift called by signal and `timeline` for countdowns. Two endings, `crushed` and `shut_out`, and scenarios for both.
- Wind, a crackling stove and shift bells on the surface, and draughts and drips at fixed places in the mine.
- Recordings at 12, 16 and 24 kHz (`tickora_audio::wav::read_recording`), and a `sample_rate` per sound in bake specs.

### Changed

- Rooms are no longer drawn with letters: the kind `tiles` is gone. An old level with the letters of the starter is converted when the editor opens the project; any other still opens and stays as it is, and the editor, the game and the agent's tools say what to do. No released version had the kind. A floor whose `collision` is `none` can no longer be walked on. Saved games and recordings of the starter made before this do not fit any more (`docs/design/objects.md`, step 27).
- A game made earlier with `tickora-new` no longer compiles against this engine. To keep such a game, or one with a map of letters, as it is, stay on commit c6472148, the last with letters. Otherwise change its own files:
  - `ways::wrong_way(file, (level, kinds), &way, there)` is now `wrong_way(&way, there)`.
  - `Around::lights_up` is gone; `Objects::lights_the_player` says whether a placed lamp shines on the player.
  - `Nodes::only` is gone; pass the points to keep to `Nodes::new`.
  - `Added::too_dark_to_edit` is gone; delete the line.
  - `Situation` in `tickora_app::front` has one more field: write `may_go_back_further: false`, or take `further` from the `src/game.rs` of a new game to offer *Go back further*.
  - `Solids::new(level, rooms, person)` is now `Solids::new(level, person)`; `Muffling::new(physics, nodes, person, walls)` is now `Muffling::new(physics, share)`, the share of a sound that a wall takes.
- A release build keeps the player's files in a folder with the game's title, such as `%LOCALAPPDATA%\El Chiflón del Diablo`, no longer in `Tickora\coal-mine`. What is in the old folder is copied once and stays there too. `Game::FOLDER` gives another name, and `tickora-new` writes it into a new game once, so that a later title does not lose the saves.
- A packaged game for Windows has one program with its name. The `.com` for terminals is gone; the answer to an option typed in a terminal shows in a small window.
- `.mcp.json` starts the tool server through `tools/mcp/start.py`, which says what to run when the server is not built yet. `tools/mcp/hold_talk.py` holds a whole talk with it.
- A new game looks like the coal mine: smooth pictures instead of blocky ones, contact shadows, smooth edges, fog, bloom and the grade of the mine, lamps on wires that cast shadows, a patterned lamp beam, darker wood, and one material file for each surface. Its rules and recordings are the same.
- The light of the mine: lamps with an edge, up to five of them with shadows, a warmer lantern, and black that is black. A game can use the same with `SpotShape::Square`, `SpotLight::shadow_fade` and `Encode::Srgb`; without them its pictures stay as they were. Six spot lights can cast shadows in a picture, where it was four.
- The mine's three monsters have detailed skin, faces, hands and claws, with up to 50,000 triangles from near and a lighter mesh from afar. How they move, hear and hunt is the same.
- A mesh placed many times is on the graphics card once, and so is a picture that several materials use. What neither the camera nor a lamp reaches is not drawn, and the shadows of a lamp are drawn again only when the lamp or something in its light changed.
- Esc stops a game that plays in the editor, also while the game has the keyboard; Shift+Esc no longer does. The pause menu of a game is tried with Play in Window.
- The editor opens a dark level dark, as the game draws it, where it opened without lights before. Alt+3 shows it without lights.
- The engine now owns the kinds `door`, `key`, `note`, `sound`, `trigger`, `exit`, `creature` and `lamp_oil`. It also owns the settings `enabled`, `lit`, `fade`, `flicker`, `model`, `glow`, `by_hand`, `light_sound` and `out_sound` of lights, `enabled`, `model`, `times` and `sound` of `save_place`, and `enabled` and `once` of `checkpoint`. A level or game that used one of these names for something of its own has to rename it, for example `door` to `my_door`. A level that cannot be read for this reason says what to rename and is not changed. One whose values happen to fit opens with the engine's meaning.
- Spot light shadows use a new percentage-closer filter and bias, derived and measured for Tickora (`docs/design/phase-8-shadows-specular.md`). The three qualities stay; shadow edges change by a few pixels. The `shadow_bias` example repeats the bias measurement and `lighting_shots` draws the shadow views.
- Building Tickora needs Rust 1.96 or newer; 1.88 was enough before. The editor's libraries ask for it, and there is one version for the whole project.
- `tickora_screenshot` writes only to a path that ends in `.png`, and `tickora_listen` only to a `.wav` and a `.png` sheet. `tickora_export_scenario` refuses `tickora.json` and level files. Before, any of them could replace a file of the project.
- The mine's lift is called with its bell and comes down as a cage the player steps into, instead of a winch held for 25 s. State hashes changed again.
- A release build keeps settings and sessions in the player's data folder instead of `work/` in the working directory. Files already in `work/` are still found.
- A host registry replaces the closed list of scenario hosts: `tickora_mcp::run(registry)` gives any binary the MCP server and the scenario CLI. `tickora-mcp` no longer depends on the mine; the mine host and `mine_bot` moved to `tickora-mine-mcp`, which `.mcp.json` now registers.
- `coal-mine` runs on `tickora-app` and keeps only its screens, HUD, keys, graphics presets and settings. Its sessions, settings file, options and pictures are the same.
- Coal-mine rules tie light, noise and fuel together: the lift needs generator power and a 25 s loud winch, the generator starts with 20 s of fuel, a powered monster keeps to unlit dead ends and ignores quiet noise, an unpowered one drifts towards the player, the hand lamp runs down and is wound with R, and cans and the lamp switch make noise. State and replay hashes changed, so older sessions no longer replay to the same hashes. `wind` is a new input and the earlier inputs are encoded as before.

### Fixed

- `cancel` in a script or a *cancel* box of a graph stops only the waits that the same object started; it stopped those of every object with that function. A game that relies on that writes `cancel_all`, or `"of": "all"` in the box.
- A game goes on when the graphics driver restarts: it waits without a picture, makes the graphics again and shows the pause menu in the same tick. After 30 seconds without success, or when the card is lost again and again, it keeps the progress and closes as before. The editor closes with a message, and the next start offers what was not saved (`docs/design/saving.md`).
- The picture an agent takes of a level (`tickora_level_picture`) shows the leaves of doors and the models of lamps, keys, notes and other placed things, as the editor does.
- A new level that was saved and then undone no longer stops every later save of the project. Its file goes with the next save, and Redo brings it back. When it has to stay, the message says why and what to do. The same holds after a level was brought back from a backup, and when an agreed deletion is undone, saved and done again.
- *Save Level As* in the editor copies the graph of the level too. The copy named functions that it did not have.
- With the editor open, an agent's program knows the graphs of the project. It took their functions for missing.
- Games load faster. The smaller levels of each picture are made on every thread and are the same to the byte, and pictures on their way to the card are let go every 64 MB. The mine loads in about 4 s in place of 8 (`docs/design/mine-speed.md`).
- Stains and walls of layers no longer stop the picture when they are first seen: what they need goes to the card while loading.
- A game no longer ends at once when the renderer refuses one picture. The last good picture stays, the reason goes to the log and once to the console, and the game ends only after a whole second of refused pictures.
- The editor reads scripts, materials, models, pictures and sounds again when their files change. It read them only when it started.
- Details in the editor shows what an object or a level runs when something happens, and names the file it is written in.
- The *Add* menu of the editor lists doors, keys, exits, creatures, triggers, notes, lamp oil and sounds, which games play. It hid them.
- *New Project* with "An empty room" opens that room and leaves the first level of the game alone. It changed `tickora.json`, and the tests of the new game failed.
- A door copied together with its key in the editor opens with the new key. It kept the id of the old one, so the copy never opened.
- The Blind Mare no longer stands across a narrow gallery with her head or rump in the wall. Her body keeps along the way, and only her neck turns.
- Save Level As in the editor refuses a name whose script is already there. It wrote over that script without asking.
- A kind file that no longer fits an object of a level is a warning, and the project and the game open. It stopped both.
- A script file with an unsuitable name is a warning and no longer stops the project from opening.
- An object added in the editor keeps the `rows` that its kind brings.
- The check of scripts follows helper functions of any number of values, so a win or an unlock in one counts, and the second value of a helper is what its callers give. It keeps the lines of functions after a text with `${...}`.
- Creatures placed in a level no longer get stuck at very wide doors, in closets, at crates or in a door that shut on them; a level warns where a door leaves them no room.
- Eight creatures in a hall of 96 m cost under 1 ms a tick at the 99th percentile, where it was 26 ms.
- A flat or open model, and one marked double sided, stops the player from both sides; he walked through it from behind. `box` and `convex` work on flat models, and a start inside a closed model is refused by name.
- A detailed model placed many times is stored once in the collision file. Twelve statues of 180,000 triangles take about a second and 4 MB. Models over 20,000 triangles are named, and long work shows its progress.
- A game in a window could stop for a moment every 10 seconds, longer the more had been played, because it waited for the disk. Recordings and saved games are now written by threads of their own.
- A new game gets the editor's repaired terminal library; before, it took the one that can freeze, and did not build without the internet.
- The editor's terminal no longer offers `screen` and `tmux` as shells on Linux.
- Several renderers built at the same moment in one process no longer corrupt its memory. Windows' debug layer for Direct3D 12 and wgpu 30 each have a fault that this set off; Tickora now opens devices and builds pipelines one at a time, egui's in the editor's hidden windows included.
- No thin dotted dark line runs along the joint of rock and plaster on the mine's walls: one wall piece had a ledge seen exactly edge-on. A test now refuses such a face.
- The mine's picture check of the monster shows the monster, and a test fails when it is hidden or outside the picture.
- The generated meshes of the mine, its surface and the starter game no longer have dozens of thin triangles meeting at one point: at most 11 meet where the walls had 30 and the winch 60. Hidden backs are small flat faces, and round ends and faces with openings are cut into even triangles. What the player sees keeps its shape, and `tickora-mine` finds a hidden back by its plane.
- A screenshot of a first-person host without arguments is a perspective frame instead of a blank top view; each host declares its default viewport.
- The mine's input schema lists `wind`.
- `meshkit` tube start caps and bent tubes were wound inwards.

## [0.7.0]

Audio: noise as simulation state a monster can hear, a headless integer mixer that renders one block per tick, CC0 and generated sounds levelled with Keel, and agent hearing, which describes rendered audio in text and checks it in scenarios.

### Added

- Noise and hearing in `tickora-core` after Unreal's hearing sense (`docs/design/phase-7-noise.md`): `Location`, `Noise`, `Hearing` and `HeardNoise` in Unreal centimetres, heard when `distance <= HearingRange * Loudness` (plus `MaxRange * Loudness` when set), loudest noise wins, ties to the lower entity index; all of it hashed state.
- `tickora-audio`, an offline integer mixer after Unreal's offline render (`docs/design/phase-7-audio-output.md`): 48,000 Hz, 800 samples per tick, 24-bit stereo; sine, square, noise and PCM sources with envelopes, seeded gain and pitch variation, linear attenuation, a mix graph with submixes, 64 voices with equal-power panning by listener yaw, per-tick capture with a hash and dBFS meters, and a WAV writer.
- Takes picked with MetaSound's No Repeats or the Sound Cue's without-replacement mode, with integer weights; the pick history is hashed.
- Audio assertions in scenarios and `--wav <path>` on the scenario CLI, which writes the whole run by replaying its input log.
- MCP tool 9, `tickora_listen`: measures a range of ticks, optionally writes a WAV.
- The arena plays sounds: a listener at the default camera, a generated `spawn` sound and three BigSoundBank punch takes for `hit`, through an `sfx` submix (`docs/design/phase-7-sounds.md`).
- `tools/audio_bake` levels sounds with Keel's meters (sustained sounds to -18 LUFS momentary max, transient takes by a shared trim); `tools/sfx_synth` generates sounds from a JSON spec; `tools/listen_batch` joins candidate takes into one numbered listening file; `build_credits` writes Markdown when the output ends in `.md`.
- Agent hearing (`docs/design/phase-7-hearing.md`): `tickora_listen` lists which sounds started and stopped at which tick and describes loudness, true peak, spectrum, onsets, tones, stereo width, voice likeness, seams and loops in a few lines of text, with ticks beside seconds, plus a spectrogram sheet with every sound start drawn on it. The measures and wording are a Rust port of Corpofobia's `listen.py`, kept in `tools/audio_listen/` with a test that checks both agree on the arena run.
- `--listen` and `--sheet <path>` on the scenario CLI, and scenario checks on heard loudness (`loudness_lufs`), onset count and named sound starts. `scenarios/arena.json` now has 42 assertions, 12 of them on audio.

### Changed

- The arena's state and replay hashes were re-pinned twice, once for its listener and sound entities and once for the hashed takes; positions, hp and all 14 screenshots are unchanged.
- `Arena::new` takes the seed for its audio random stream, and `Host` gains `audio()` and `write_wav()`.

## [0.6.0]

Grey-box 3D renderer: perspective camera after Unreal's viewport, GLB meshes, depth buffer, PSX textures, lit point lights, the arena in first-person 3D, Unreal's low, medium and high screenshot tolerances, and 3D goldens checked on four adapters.

### Added

- Tolerance presets `low`, `medium` and `high` from Unreal's `FAutomationScreenshotOptions`: 16, 24 and 32 per channel, block 0.10, frame 0.02, neighbour search on. Chosen by Felipe after measuring the arena's 3D shots on four adapters (`docs/research/tolerance-presets.md`); `low` passes every pair.
- `scenarios/arena.json` checks ten 3D shots with the `low` preset: the default camera, an elevated overview and a close view of entity 0, each lit, unlit and wireframe at tick 1, and the default camera at tick 600. Goldens recorded by CI on WARP and lavapipe; the four top shots stay as the debug view.
- `tools/tolerance_table`: compares the goldens of labelled adapter folders with `tickora_render::compare`, with and without the neighbour search, and sweeps per-channel tolerances.
- `perspective` viewport after Unreal's `LVT_Perspective`: camera string `perspective <x> <y> <z> <pitch> <yaw> <roll> <fov>` in BugItGo order, Unreal axes (centimetres, Z up, X forward), horizontal field of view, reversed-Z projection with an infinite far plane and a 10 cm near plane.
- GLB mesh reader on `gltf` 1.4.1: meshkit's metres, Y up, map to Unreal centimetres, Z up; skins, morph targets, sparse accessors and external buffers are rejected by name.
- Depth buffer (`Depth32Float`, reversed Z) and mesh drawing: `Scene3` of mesh instances with location, rotation, scale and colour override, drawn per material in `unlit` or `wireframe` (triangle edges as a line list), with `off_screen` counted against the view frustum.
- Textures by material name from `psx_bake` output, uploaded without mipmaps and sampled nearest-neighbour with repeat; the texel multiplies the material colour. RGB PNGs now read as opaque RGBA.
- `lit` view mode with up to 16 point lights after `UPointLightComponent`: diffuse Lambert plus ambient, distance falloff from Karis 2013 equation (9) with distance in metres, attenuation radius as the window. `lit` on the `top` viewport is an error.
- `Renderer` draws one frame at a time behind a lock, so it can be shared across threads. Many WARP devices rendering in parallel crashed with an access violation (21 of 25 runs), and one device shared without the lock hung; the 3D render tests now share one renderer.
- `tools/checker_maps`: checker test patterns written as ambientCG-style colour maps for `psx_bake`; 3 tool tests.
- `specs/render_fixtures/` and its meshes under `assets/gen/render_fixtures/`, built with `interior_kit` and passing `mesh_gate`.
- The arena in 3D: `Host::scene3`, with one arena unit as 25 cm, a 1 m cube per entity coloured by hp, the textured floor and two point lights; the default camera stands at eye height 170 cm (Epic's Lyra sample, capsule half-height 90 plus `BaseEyeHeight` 80). `tickora_screenshot` and scenario screenshots take `viewport: "perspective"` with `location`, `rotation` and `fov`, or a perspective `camera` string, and `view_mode: "lit"`.

## [0.5.0]

Asset pipeline: CC0 sourcing with SHA-256 manifests, seeded mesh generators and checks, PSX texture bake, credits.

### Added

- ADR 0002: every Tickora game targets first-person 3D, in the style of Frictional Games.
- ADR 0003: grey-box 3D first, with meshes and textures from generators.
- `ROADMAP.md`, `docs/ROADMAP-HISTORY.md` and this changelog.
- `docs/research/demo-toolkit.md`: the tools available for the coal-mine demo.
- ADR 0004: assets in plain git without LFS; `.gitattributes` with binary, diff and generated attributes.
- Pinned Python dependencies for the asset tools in `tools/requirements.txt`.
- CC0 texture fetchers for ambientCG, Poly Haven and Texture.ninja, `fetch_missing` and `fetch_cc0`, with a `--manifest` option that writes the SHA-256 record under `specs/`.
- CC0 sound search across BigSoundBank, Freesound CC0, the Red Library, Wikimedia Commons and OpenGameArt, per-source fetchers with manifests under `specs/audio/`, and `find_blows` for cutting single impacts.
- `meshkit` and `interior_kit`: seeded GLB pieces from JSON specs and a `layout.csv` in Unreal's convention; mesh checks `check_mesh`, `mesh_gate`, `uv_check`, `coplanar_check` and `canonical_glb`.
- `psx_bake` (CC0 maps to PSX-size albedo with occlusion and height shading) and `contact_sheet`.
- `docs/licences/` for records of assets that are not CC0, and `build_credits`, which builds credits from the asset manifests.

### Changed

- PRD: genre focus and phase order (asset pipeline, 3D renderer, audio, demo, release).

### Fixed

- `build_credits` no longer fails on a source record that has a title and no name, such as a Freesound sound.

## [0.4.0]

Screenshot capture without a window.

### Added

- `tickora-render`: wgpu offscreen renderer, DX12 on Windows and Vulkan on Linux, with an Unreal-style top orthographic camera and camera string.
- Golden comparer with Unreal's tolerance model, and goldens per platform and backend.
- MCP tool `tickora_screenshot` and scenario `screenshot` assertions, with `--record` on the CLI.
- CI renders on pinned software adapters (WARP, Mesa lavapipe).

## [0.3.0]

Scenario files with assertions.

### Added

- JSON scenario format with hash, entity and component count, query and field assertions.
- `tickora-mcp scenario` CLI with exit codes 0, 1 and 2, and `--json`.
- MCP tool `tickora_run_scenario` on a fresh host.

## [0.2.0]

MCP server over stdio.

### Added

- `tickora-mcp` serving both MCP eras (2026-07-28 and legacy `initialize`).
- `Host` trait, demo arena, and tools `tickora_step`, `tickora_state_hash`, `tickora_list_components`, `tickora_query`, `tickora_get_entity`, `tickora_reset`.
- Registration in Claude Code with one command.

## [0.1.0]

Deterministic simulation core with replay.

### Added

- `tickora-core`: PCG32 RNG, FNV-1a state hash, tick-indexed input log, `Runner` with chained replay hash.
- `Fx` Q32.32 fixed point (ADR 0001) and a sparse-set ECS with field introspection.
- CI on Windows and Linux in debug and release.

[Unreleased]: https://github.com/fcarvajalbrown/Tickora/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/fcarvajalbrown/Tickora/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/fcarvajalbrown/Tickora/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/fcarvajalbrown/Tickora/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/fcarvajalbrown/Tickora/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/fcarvajalbrown/Tickora/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/fcarvajalbrown/Tickora/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/fcarvajalbrown/Tickora/releases/tag/v0.1.0
