# Graphs: functions drawn with boxes and wires

Plan for 0.17.0. The file, the checks, the runner, waits and the panel are built; and the box that ran lights up; part of the tools for agents is not. "What is built, and what is not" and "The panel, as built" say how far it is and where the build left this plan. It rests on ADR 0009 (a graph is a text file that is the graph itself), ADR 0015 (scripts and graphs side by side) and `objects.md`, whose section "Graphs, 0.17.0" and steps 29 to 33 it works out. Where it departs from that section, "Changes to `objects.md`" says so. Choices that are Felipe's are in the last section but one; the plan assumes the recommended answer to each.

## Short answer

- A graph is one more way to write a function. An object's `on` line names it, exactly as it names a script function.
- One new kind of file, one new panel in the editor, one new runner. The runner calls the same `Hands` as Rhai does, so events, actions and readings come from the one table in `engine_kinds.rs`.
- Eight kinds of box: do, ask, check, set, wait, say, run, cancel. One wire out of each exit.
- A graph never stops in the middle except at a wait box, and that is a waiting call like the one `after` makes. So a save at any tick holds everything.
- The plan assumes `egui-snarl` 0.14 for drawing (question 1). Our file stays the graph; the library only shows it.
- Done when a door scare drawn as a graph is changed while the game runs, with no build, and its scenario passes.

## What is built, and what is not

Steps G1 to G6 are in the code, with the parts of G2 that need no editor and the sample of G16. Nothing here needs the panel.

| Step | Where | The test that shows it |
| --- | --- | --- |
| G1, the file | `crates/tickora-project/src/graph.rs` | Its own tests: 1,000 graphs written, read and written with the same bytes; the file of this page; one moved box; unknown members; a name twice; `2` and `2.0` |
| G2, in a project | `script.rs`, `project.rs`, `folder.rs` of `tickora-project` | `a_graph_lies_beside_its_level_or_in_the_folder_of_graphs`; the starter reads its graph from the folder |
| G3, checks | `crates/tickora-script/src/graph_uses.rs`, `check.rs`, `uses.rs` | `mistakes_in_a_graph_are_told_before_play_with_the_box_and_in_plain_words` in `crates/tickora-objects/tests/graphs.rs` |
| G4 and G5, the runner | `crates/tickora-script/src/graph.rs`, `language.rs`, `mistake.rs` | `what_goes_wrong_in_a_graph_names_its_box_and_what_goes_wrong_in_a_script_its_line`, same file |
| G6, waits and saves | `waiting.rs`, `stages.rs`, `functions.rs` of `tickora-objects` | `a_save_made_while_a_wait_counts_goes_on_the_same_after_loading`; `graphs_give_one_hash_everywhere_and_a_load_on_every_tick_changes_nothing`; two tests in `waiting.rs` for the hash and the bytes of a call without a box |
| The sample | `templates/starter/levels/graph_room.level.json`, `graph_room.graph.json`, `scenarios/door_scare.json` | `templates/starter/tests/graphs.rs` |

**Where the build left the plan, and why:**

| The plan | Built | Why |
| --- | --- | --- |
| A command `Edit::Graph` and a second list of files in the project | A graph file is one more text of functions. `Edit::Script` changes it, with a path that ends in `.graph.json`. `Project::scripts()` lists the scripts, `graphs()` the graphs, `texts()` both | Undo, saving, reading again from disk, the copy that Play starts from and the wire form came with it, with no second copy of that code. The panel changes a graph with `Edit::Script` and the whole file |
| `Language::run` takes the box | `Language::run_from` and `Functions::run_from` take it; `run` stays as it was | No test or game that calls `run` had to change |
| A wire that leads to a box that is gone ends the function with a message | It ends the function; the message comes from the check before play only | The runner cannot write to the trace |
| An entry of the trace gains the box | Not yet. A mistake names its box in its text | Only the panel reads it (G14) |
| The message of a stopped ring ends "at box do-k3f9" | `levels/cellar.graph.json, "door_scare", box do-k3f9: was stopped after 10000 operations` | One form for every mistake of a graph, while running and before play |
| A function inside a function costs one level of the 8 | A `run` costs two, in a graph as in a script | Rhai counts the call of `run` and the function it runs. So a graph that runs itself is stopped at the fifth, as a script is |

**Checked on GitHub, on Windows and Linux, in debug and release:** the seven tests of `crates/tickora-objects/tests/graphs.rs`, the tests of the file, and the scenario of the starter, also in a game made new from it. The seeded graphs give the hash 405855086520284454 on both systems, pinned as `SAME_GRAPHS`. No scenario or hash that was there before had to change.

**Tested only by reading:** nothing in `crates/tickora-script/tests` runs a graph without `tickora-objects`; a graph in a project folder that is saved, undone and changed from outside has no test of its own; nobody has heard the sample.

**Not built:** parts of G2 in `tickora-mcp` (undo by an agent lists a graph under its old heading, `export_scenario` does not refuse a graph), the fingerprint of a recording, the table of pairs and the cost of G7. G8 to G15 are in "The panel, as built", with what is left of them. The cost of a graph beside the same script was not measured: nothing was run on this computer.

## The panel, as built

Steps G8 to G12 and the editor's half of G13 are in `crates/tickora-editor`. `egui-snarl` 0.14.0 draws the boxes, pins and wires, as ADR 0020 says. The first panel drew them with code of its own, against that record, and was thrown away.

| File | What it does |
| --- | --- |
| `graph.rs` | The panel: list of functions, what is chosen, keys, the list of boxes, and what becomes a step of undo |
| `graph_view.rs` | What the library is given: the look of a box, its pins, its place. Turns the library's wires back into changes of our file |
| `graph_fields.rs` | The fields of a box, with the lists and number fields of the Details panel |
| `graph_edits.rs`, `graph_menu.rs` | The new file from an act, and the list of boxes. They know no window |

What a run on GitHub has shown stands in "What the tests show" below, and nowhere else is a thing here called tested.

| What a person does | How | The test in `tests/graph.rs` |
| --- | --- | --- |
| Starts a graph from an event | Details, *When Something Happens*, **+ Add an event**, **New function**, **Graph**. The name may be left empty | `the_door_scare_is_built_with_the_mouse_alone` |
| Starts one in the panel | **Create** above the list of functions; without a name it is `function_1` | `a_new_function_makes_the_file_and_one_undo_takes_both_away` |
| Adds a box | Drags from a pin and lets go on empty ground, or right-clicks the ground: a list with a search field. The box is wired already | both door scare tests |
| Wires | Drags from an exit onto a box or its entry, or from an entry onto a box. Ctrl and a drag moves a wire | `a_wire_a_cut_...`, `a_wire_is_moved_to_another_box_with_ctrl_held` |
| Cuts | Right click on a pin or on a wire | the first; a click on the wire itself has no test |
| Chooses and moves several | A click chooses, Ctrl or Shift adds, a drag on empty ground draws a rectangle, Ctrl+A takes all. Places snap to 20 | `a_wire_a_cut_a_move_of_three_and_a_delete_are_each_one_step_of_undo` |
| Copies, cuts, pastes, doubles, deletes | Right click on a box, or Ctrl+C, X, V, D and Delete. The copy is text in the form of the file | `the_menu_of_a_box_...`, `boxes_are_copied_...` |
| Changes a field | Object, action, question, function and comparison from lists; seconds by dragging or typing; words by typing. A *cancel* box has *this object* or *all objects* | `a_box_is_told_another_object_...`, `a_cancel_box_is_told_whose_waits_stop` |
| Looks around | The wheel zooms at the pointer, from 0.1 to 2; a drag with the right or middle button moves the ground; Home fits all | `boxes_are_copied_...` |
| Sees a mistake | A red edge and the words of the check below the box; the function is red in the list | `a_box_whose_object_is_gone_says_so_and_undo_clears_it` |
| Goes to the object of a box | Double click, or *Show the Object* in its menu | none |

- **Every act is one step of undo, in the list of the level.** One exception: Ctrl and a drag of a wire's start onto empty ground, with a box then picked, is two.
- **While the game plays** a changed graph goes to it as a changed script does (`graph_texts` in `play.rs`); moving a box does not, because places are left out of what is compared.
- **The box that ran lights up (G14).** The runner tells the room each box it takes (`Hands::ran`); the room keeps function and box, each pair once, at most 1,000, outside the hash and the save, until `Objects::take_boxes_run` empties the list. A game hands them out through `Game::boxes_run` together with the waits and their ticks left. The panel puts a bright glow around such a box for half a second and "1.2 s left" above a wait. The three joined in one running editor have no test, and a game played in a window of its own lights nothing.
- **For agents** the script tools read and write a graph through their `file` argument.
- **Below half size** the fields are left out, below 4 points the letters. A box off the screen keeps its frame and pins, which the library lays out in any case.

**What `egui-snarl` 0.14.0 does not give, checked in its source, and what we do:**

| Missing, and where | What we do |
| --- | --- |
| A click chooses only with Shift held (`src/ui.rs`, `draw_node`), and `SnarlState`, which holds the chosen boxes, is not public | Our own list of chosen boxes, drawn through the `node_frame` hook. Clicks and drags are read from the box's own response, found by the id the library makes, `("snarl-node", node)` then `"frame"`. A new version may change that id; the tests of choosing and moving then fail |
| The rectangle needs Shift (`show_snarl`) | Our own rectangle, painted on the library's layer |
| No keys | Our own, in `graph.rs` |
| Zoom with the wheel needs Ctrl, and any button pans | The hook `current_transform` lets us give the view; the library's own is not used |
| It moves only the box under the pointer when its own list is empty | Places are set by us each frame, for all chosen boxes |
| A wire let go on a box beside its pin is dropped | We look for the box under the pointer and wire it |
| Ctrl and a drag takes wires away without asking the viewer (`draw_inputs`, `draw_outputs`) | After each release our file is compared with the library's wires |
| A wire takes clicks from the boxes and pins above it (`show_snarl`) | While the pointer is on a box or a pin the wire has no place for the pointer. It is found by the id the library makes from its two pins |
| Every box is laid out each frame | Off the screen and at small sizes our part of a box is only its size |
| Letters above normal size are stretched, not drawn again (`crisp_magnified_text` scales the style, not the places) | Nothing. Above zoom 1 letters are less sharp |
| Fields inside a moved layer tell a screen reader places in the graph, not on the screen; that is egui, not the library | Boxes and pins are named a second time at their true place. Fields are not |

**Where the panel left the plan, and why:**

| The plan | Built | Why |
| --- | --- | --- |
| The panel opens beside the Viewport | Below it, above the Content Browser | A graph grows sideways, and the game stays in view above it while it plays |
| A click on the name of an object selects it | A double click on the box | A single click chooses the box |
| A box lands where the wire was let go | Its entry lands there, snapped to 20 | A graph drawn by hand stays in rows |
| Keys in `keys.rs` | In the panel; the editor's own keys rest while the panel has the keyboard, but for undo, redo, save and play | Delete, copy and paste mean boxes there, and objects everywhere else |

### What the tests show

Run 52984528728, on GitHub's computers, Windows and Linux: the lint is clean, and 10 of the 13 tests of `tests/graph.rs` passed. The three that failed found two faults of the panel, both mended since and not run again yet:

- **A short drag from a pin opened no list.** The panel asked for 8 points of movement where egui calls 6 a drag. It asks egui now. The boxes are also 10 narrower, so that two of them side by side leave room for a wire.
- **A wire under the pointer took the click, also where it lies behind a box or ends at a pin.** So a right click on a pin with two wires cut one of them, and a click on a box could miss it. The library puts its wires above everything for clicks (`show_snarl` in `src/ui.rs`). While the pointer is on a box or a pin, the panel takes the place away from the wire (`leave_the_pointer_to_the_box`). `a_box_with_a_wire_behind_it_is_chosen_and_its_wire_is_not_cut` is new for it.

**300 boxes cost 2.4 to 6.2 ms a frame, by the computer**, measured on GitHub's computers in a release build and without the graphics card: only layout and shapes, the median of 200 frames, less the time of a frame without boxes. On Linux 2.39 ms with all boxes fitted (zoom 0.14) and 2.56 ms at zoom 1. On a computer half as fast it was 5.3 and 6.2 ms. The test fails when the 300 boxes cost more than 28 times a frame without them, which is about 4 ms on the faster ones. The drawing of our own that was thrown away cost 1.4 and 1.0 ms there. Nothing was measured on a GTX 1080.

**The pictures** (`graph-panel-Linux`), looked at once by the agent that built it. Titles, lists, pins, wires and the words of a mistake read well. Beside Unreal's Blueprint editor these are worse:

- every kind of box has the same grey head; Unreal gives events, actions and questions a colour each
- a box has no picture of its object's kind
- a pin of the order is a round dot; Unreal draws an arrow for order and dots for values
- at zoom 0.14 the boxes are plain grey bars and nothing tells one from another
- a wire that leads back to an earlier row runs behind the boxes between, and is hard to follow

**Not built:** from G15 the boxes in `tickora_describe_kind`, the box in `tickora_object_events`, and the count of ten repairs by an agent. A function is removed and renamed by a button. The *point at it* button of the Details panel is not beside the object of a box.

## Functions with values of their own

A function of a graph can take up to six values and give one. Any graph or script that reaches it can run it. In the panel, chosen boxes become a function.

### What others have, and what a small horror game does with it

| Engine | Functions | Used again | Waits inside, several ways out |
| --- | --- | --- | --- |
| Unreal, [best practices](https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-best-practices-in-unreal-engine), [function libraries](https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-function-libraries-in-unreal-engine) | Values in and out | Function libraries; macros need a macro library | A function has no waits and ends at once ([Epic](https://www.unrealengine.com/en-US/blog/managing-complexity-in-blueprints)). A macro may wait, and may have several ways in and out |
| Godot's VisualScript, [3.5 pages](https://docs.godotengine.org/en/3.5/tutorials/scripting/visual_script/nodes_purposes.html), removed in 4.0 because [too few used it](https://godotengine.org/article/godot-4-will-discontinue-visual-scripting) | Values in, a *Return* box that ends it | Not looked into | Waits suspend the function. A condition has the exits *true*, *false* and *done* |
| HPL2, [execution flow](https://wiki.frictionalgames.com/page/HPL2/ScriptReference/Execution_Flow) | Text. A function is a callback that the map or a timer calls by name | No include of its own; makers copied code from map to map or ran a preprocessor ([forum](https://forum.frictionalgames.com/printthread.php?tid=31236)) | A timer calls another function later |

These were read as the pages or as what a search told of them. No project was opened.

What such a game needs is our own judgement: the same scare with another lamp and door, "flicker, then go on", "does he carry enough of it", a door that slams in six rooms. So a function takes objects, may wait, and can answer yes or no.

### What a maker draws

| | In the file | What it does |
| --- | --- | --- |
| Takes | `"takes": [{"name": "lamp", "kind": "object"}]` in the function | Up to 6 values, each `object`, `number`, `yes_or_no` or `text`, in the order a script gives them |
| Gives | `"gives": "yes_or_no"` in the function | One value, of the same four kinds |
| *Give a Value* | `{"give": true}` | Ends the function with that value |
| *Compare a Value* | `{"compare": 0, "is": "more", "to": 2}` | Exits *yes* and *no* |
| *Run a Function* | `"with": {"lamp": "point_light-w8de"}` | What the function gets, one field each |
| The same, *goes on when it is done* | `"until": "done"` | The box goes on only when the function has ended, its waits included |
| A value led into a field | `"values": {"do-k3f9.object": "start.lamp", "compare-m2pq.compare": "run-c8rt"}` in the function | The field takes what the function was given, or what that *run* box gave. What is written in the field rests |

- A script writes `run("enough", 2)` and gets the value back. An object is given as `object("Lamp")`.
- Values are kept through a wait, in the save and in the hash, with the waiting call. Its box is then written with its way in, `run-a2b3:flicker/wait-k3f9`.
- *cancel* goes by the function that was begun, so `cancel("scare")` also ends a wait inside what *scare* runs until it is done.
- A graph in `graphs/` may still name no object. It takes one, which is why objects are a kind of value.

### Where functions for every level lie

`graphs/<name>.graph.json` was there: every level reads all of them, and their functions are in its one list of names. New is *For every level* in the panel, which puts a new function in `graphs/functions.graph.json`.

### Macros: a function does their work

| A macro of Unreal | Here |
| --- | --- |
| Waits inside, and the caller goes on after | *goes on when it is done* |
| Several ways out | The function gives *yes* or *no*, or a number or text, and *Compare a Value* splits. Making a function of boxes with two ways out draws both by itself |
| Keeps something from run to run, such as *only once* | *Remember* and *Check Something Remembered* |
| Takes any sort of value | No. One kind for each value, so that a mistake can be told |

So there is no second sort of thing to learn, and no macro was built. A way out that the caller is led to while the function goes on running is the one thing left out.

### Limits

- Functions inside functions are 8 deep at most, and a *run* counts two, with values and without. 10,000 operations hold for all of them together. A function that runs itself is stopped, also when it waits each time: each round lies one deeper.
- Only functions of graphs take values. One of a script can give a value to a graph, and its kind is not checked before play.
- Whether the object that is given can do what the function tells it is found while playing, not before.
- A text that is handed over has up to 200 letters.
- No sums in a graph, as before: a script does them.
- A value is led into a field with a small list beside it, not with a wire. The list shows only where there is something to lead in.
- The lines that show in the Viewport what acts on what do not follow an object that is given as a value.
- Marks of the debugger go by the name of a function, so a mark in a renamed function is lost.

### What was added to the file

Members only; the format line is the same, and a graph without values is written with the same bytes. An older Tickora reads such a file, keeps what it does not know and says so. It runs the function without the values, and a *give* or *compare* box is a mistake there when it is reached.

`values` was the name kept for this in "The file" above. The test for unknown members used that word as one nobody knows; it uses `remarks` now.

## Choices taken while Felipe was away

All open. Each was built as recommended so that the work could go on.

| # | Taken | Other options | What Amnesia does | How to undo |
| --- | --- | --- | --- | --- |
| 2 | The graph of a level lies beside it, `levels/cellar.graph.json`; shared ones in `graphs/` | All in `graphs/` | The script lies beside the map with the same name | `graph_of` and `check_name` in `crates/tickora-project/src/script.rs`, and move the starter's file |
| 3 | Wires carry only the order | Values on wires now | Text only | Nothing to undo: `values` is a fourth list that an older file lacks |
| 4 | A wait entered twice counts twice | The second is ignored; or the count starts again | A second timer is added beside the first | `Room::wait_for` in `stages.rs`: look for a call with the same function and box first |
| 6, 7 | Our own runner, in `tickora-script` (ADR 0020 has the runner; where it lies was open) | In `tickora-objects` | Running scripts is part of the engine's core | Move `graph.rs`; `run_inside` in `language.rs` is the one place a script reaches it |
| 8 | Boxes and wires by name, places apart | Lists; wires inside the boxes | No graph file | `GraphFile::read` and `to_json` in `graph.rs` of `tickora-project`; the format line says `tickora-graph 0` |
| 9 | A waiting call keeps the wait box; in the hash, the byte 2 and its id | The next box; the whole graph | A timer keeps a name and the time left | `Call::at` and `Tour::walk`; old saves load either way |
| Smaller | A box is 10 operations. `2` and `2.0` are two sorts of number. One wire out of each exit. An unreached box is only told | See "Smaller choices, open" | | `limits::OPERATIONS_OF_A_BOX`; `Number` in `graph.rs` |
| New | A graph is changed by `Edit::Script`, not by a command of its own | `Edit::Graph` | | Add the command and a second list; the file form stays |
| New | The sample is a level of its own, `graph_room`, a copy of the small room without key and crossing | Change the small room | | Delete the three `graph_room` files, the scenario and the test |
| New | The list of boxes that ran is always kept by the room, up to 1,000 pairs, and every game may hand it out | Kept only while the panel is open, as the plan had it | Its debugger is apart from the game | `Hands::ran` in `words.rs` and its call in `Tour::walk`; `Game::boxes_run` has an empty default |
| Panel | The wires of an exit moved with Ctrl and a drag, as in Unreal | Only a new wire | | `picked_up` in `graph.rs` |
| Panel | A right click on a box opens a menu with copy, cut, double and delete, as in Unreal | Keys only | | `show_node_menu` in `graph_view.rs` |
| Panel | The list of boxes begins with what the chosen object can do, then the plain boxes, then the other objects | By kind, in groups that open, as in Unreal | | `offers` in `graph_menu.rs` |
| Panel | A wire let go on empty ground, then Escape: nothing changed | The wire is gone | | `offer` in `graph.rs` |
| Panel | The panel opens below the Viewport | Beside it; a tab with it | | `Panel::Graph` in `Layout::with`, `layout.rs` |
| Panel | Places snap to 20 | No snapping; Unreal snaps to 16 | | `GRID` in `graph.rs` |
| Panel | The wheel alone zooms, as in Unreal; the right or middle button moves the ground | Ctrl and the wheel | | `look_closer` in `graph.rs` |
| Panel | A drag on empty ground draws the rectangle that chooses, as in Unreal | It moves the ground | | `ground` in `graph.rs` |
| Panel | A right click on an entry takes all wires into it; on an exit, its wire | A menu first | | The two `secondary_clicked` in `graph.rs` |
| Panel | **New function** in *When* shows for an event whose list of steps is empty, takes a name, and the name of the event's steps if none is typed | A choice of Script or Graph each time an event is added | The maker types the name of a function into the level editor | `offer_a_graph` and `draw` in `when.rs` |
| Panel | Words for comparing: *is*, *is not*, *is less than*, *is at most*, *is more than*, *is at least*; a kept value typed as *yes* or *no* is yes or no, a number is a number, anything else a text | Signs; a list for the sort of value | | `WAYS` and `value` in `graph_edits.rs` |
| Panel | Deleting a box takes its wires and joins nothing | The wire in goes on to the box behind, as some editors do | | `Act::Delete` in `graph_edits.rs` |

## What the maker sees

1. Select the trigger "Half way". Under **When**, press **+**, pick *entered*, then **New function**, name it `door_scare`, and pick **Graph**.
2. The panel **Graph** opens beside the Viewport. It holds one box, *Start*.
3. Drag from the exit of *Start* and let go on empty ground. A list opens with a search field. Type "lamp": *Corridor lamp: put out*. The box appears, already wired.
4. Drag on from there: *Wait*, 1.5 seconds. Then *Cellar door: shut*. Then *Ask: is Creature hunting*, which has two exits, *yes* and *no*. From *no*: *Whisper: play*.
5. Press Play and walk into the box. The box that ran lights up, and the wait box counts down.
6. Without stopping, change 1.5 to 0.5 and walk in again. The door shuts sooner.

```
 Start --> Corridor lamp --> Wait  --> Cellar door --> Is Creature --no--> Whisper
           put out           1.5 s     shut            hunting?            play
                                                          |yes
                                                          (nothing)
```

- A box shows the object by its name, with the icon of its kind. A click on the name selects the object in the level.
- A mistake shows in red on its box, with the same words as in the list of mistakes.
- Boxes that nothing leads to are drawn pale.
- Undo takes back one act: a wire, a box, a move, a number. It is the same undo list as for the level.
- Keys: Delete, Ctrl+C, Ctrl+V, Ctrl+D, Ctrl+Z, Home to fit all in view. Ctrl and the wheel zoom.

## What exists already

| Part | Where | What graphs do with it |
| --- | --- | --- |
| Events, actions, readings, with one line of help each | `crates/tickora-project/src/engine_kinds.rs`, for example `light` and `door`; types `Word`, `Answers`, `Reading` in `kind.rs:163` | The list of boxes is made from it. Nothing is listed twice |
| What a function may do to the world | `Hands`, `crates/tickora-script/src/words.rs:47`; done for real in `impl Hands for Room`, `crates/tickora-objects/src/stages.rs:478` | The runner calls it. It gains two methods: one for the wait box, one that finds an object by id only |
| Values that can be kept | `Kept`, `words.rs:39` | The values in *check* and *set* |
| What runs a function by name | `Functions`, `stages.rs:40`; `Scripts`, `functions.rs` in the same crate | `run` gains the box to begin at |
| Order in a tick, late calls | `Room::gather`, `stages.rs:399`, and `Room::run_functions`, `stages.rs:426` | Unchanged |
| Waiting calls | `Call`, `crates/tickora-objects/src/waiting.rs` | Gains the box that waits |
| `after` and `cancel` | `stages.rs:504` and `stages.rs:522` | `cancel` goes by the function's name and the object that started the wait, `cancel_all` by the name alone; both drop the waits of a graph too |
| Counting operations, `run` inside a script | `Running`, `crates/tickora-script/src/language.rs:48`; `run`, `:167`; `run_inside`, `:208` | Graphs share the count and the depth. Today `run` finds only scripts |
| Checks before play | `check.rs:696` over the `Use` list of each function, `uses.rs:44` | A graph gives the same list, so who runs what, "cannot open" and "nobody can open it" work with no second copy |
| Texts of functions in a project, with undo | `Edit::Script`, `crates/tickora-project/src/command.rs:23`; `project.rs:277`; reading and saving in `folder.rs:421` and `:595` | The pattern for `Edit::Graph` |
| Ids nobody else picks | `ObjectId::fresh`, `crates/tickora-project/src/id.rs` | Ids of boxes |
| JSON that keeps numbers as text and prints members sorted | `crates/tickora-project/src/json.rs` | Reads and writes the graph file |
| Trace of what ran | `crates/tickora-objects/src/trace.rs` | An entry gains the box |
| Panels | `Panel`, `crates/tickora-editor/src/panel.rs:5`; `dock.rs`; an unknown panel in a saved layout is passed over, `layout.rs:74` | One more panel |
| Tests that press through the editor without a window | `egui_kittest` in `crates/tickora-editor/Cargo.toml` | The same |

**Not there yet.** In `objects.md`, steps 1 to 9 are in the code; steps 10 and 11 are waiting for a compiler. Graphs need more than that: the door (11), lamps and sounds (12), the starter playing these objects (17), change while playing (19), the section When (20) and the agent's script tools (23). The steps below name them as "objects 11" and so on. The file, the checks, the runner and the drawing need none of them and can begin now.

## What was compared

### Amnesia and HPL3

| Found | Here |
| --- | --- |
| Level logic is text. No graph of functions was found in the HPL2 source read for `objects.md`, nor in [Frictional's post on HPL3 scripting](https://frictionalgames.com/?p=1355), which describes AngelScript | Nothing to port for the drawing. The behaviour under it does come from there |
| `cLuxMap::AddTimer` puts a new timer at the end of a list each time, also when one with that name is there. `UpdateTimers` counts all down first and then runs those due, so a timer made by a timer waits for the next round ([`LuxMap.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMap.cpp)) | A wait box does the same, through the waiting calls we have |
| HPL3 has step sequences: a helper keeps the current step as a whole number, outside the function ([same post](https://frictionalgames.com/?p=1355)) | The same idea. The waiting call keeps the box, the graph keeps nothing |
| Three ways to try a change without closing the game: F5 reads the level again; the script can be read again on switching back to the game's window, if wanted; or the game is left running and picks up changes in the script file by itself, which the post calls handy with two screens ([same post](https://frictionalgames.com/?p=1355)) | Question 5. The third is the recommended answer |
| Scripts run in AngelScript, wrapped in the engine's core ([`SqScript.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/impl/SqScript.cpp)); the map asks it to run a function by name (`LuxMap.cpp`, above) | Questions 6 and 7 |
| A save holds the timers and the values of the map as data ([`LuxSavedGame.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxSavedGame.cpp)). A timer names a function, never a place inside one (`LuxMap.cpp`) | Question 9 |
| `AddLocalVar...` adds to a value kept by name (`objects.md`) | *Set* can also add |

### Unreal

| Found | Here |
| --- | --- |
| Dragging from a pin to empty ground opens a list of only the boxes that fit, and wires the new one ([Graph Editor](https://dev.epicgames.com/documentation/en-us/unreal-engine/graph-editor-for-the-blueprints-visual-scripting-editor-in-unreal-engine)) | The same |
| `Sequence` runs several exits in order ([Epic](https://dev.epicgames.com/documentation/unreal-engine/BlueprintAPI/Utilities/FlowControl/Sequence)) | Not in 0.17.0. A row of boxes does it |
| `Retriggerable Delay` starts its count again when it is run while counting ([Epic](https://dev.epicgames.com/documentation/unreal-engine/BlueprintAPI/Utilities/FlowControl/RetriggerableDelay)). The plain Delay ignores the second run, says a search quote of the 4.26 page, which could not be opened | Question 4 |
| A Delay is not allowed inside a function, only in an event graph ([forum](https://forums.unrealengine.com/t/why-cant-i-add-a-delay-node-to-a-function/284366)) | Allowed everywhere, because nothing is kept but the box |
| Breakpoints, watched values and a list of boxes that ran ([Blueprint Debugger](https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-debugger-in-unreal-engine)) | The box that ran in 0.17.0. The rest is 0.18.0 in the ROADMAP |

### Something to run a graph

| Candidate | Verdict | Why |
| --- | --- | --- |
| [VisualScriptEngine](https://github.com/kovacsv/VisualScriptEngine), C++ | No | Made to embed, but in C++, with nodes that work out values. Its page names no waiting, saving in the middle or fixed-point numbers |
| [Breadboard](https://github.com/alexames/breadboard), C++ | No | Closest in purpose, boxes for game actions. A second language in the build, for a walk that is small in Rust |
| [Flow Graph](https://github.com/mfkiwl/FlowGraph), C++ | No | A plugin of Unreal |
| [gantz](https://github.com/cdrn/gantz), Rust | No | Turns graphs into Steel, a Scheme. A second script language, and ADR 0009 says no translation |
| [oxygengine-script-flow](https://docs.rs/crate/oxygengine-script-flow/latest), Rust | No | Part of another engine; its last release was in 2021 (`docs/research/scripting-language.md`) |
| [node_engine](https://docs.rs/node_engine/latest/node_engine/graph/index.html), [animgraph](https://docs.rs/crate/animgraph/latest/source/README.md), Rust | No | For shaders, geometry and animation |

**The plan assumes our own (question 6).** The reason the others do not serve: a runner here has to count operations together with Rhai, call `Hands`, go into the save and the hash, and be the same on every machine. What is left after that is a walk from box to box, a few hundred lines.

The pages above were read as search results, not the code behind them.

### Something to draw it: node editors for egui

The editor uses egui 0.38.1. Versions and what they need come from crates.io; the code of egui-snarl was read in part, and of jellyflow-egui, egui-rflow, egui_graph, nodez and triq-snarl only the README and the size. Nothing was compiled.

| Crate | Newest | Needs egui | Who holds the graph | Verdict |
| --- | --- | --- | --- | --- |
| [egui-snarl](https://crates.io/crates/egui-snarl) | 0.14.0 | **0.38** | The library, `Snarl<T>`, with calls we can answer ourselves | **Fits** |
| [jellyflow-egui](https://crates.io/crates/jellyflow-egui) | 0.19.2 | **0.38** | A document engine of its own | Fits the version, too large |
| [egui-rflow](https://crates.io/crates/egui-rflow) | 0.2.0 | **0.38** | We do | Too little: moves and zooms a ground and draws lines; no pins, no wiring |
| [egui_graph](https://crates.io/crates/egui_graph) | 0.19.1 | 0.36 | We do | Best shape for us, wrong version. Would have to be ported |
| [pautinka-egui](https://crates.io/crates/pautinka-egui) | 0.2.0 | **0.38** | We do | For looking at large networks, not for wiring |
| [egui_graphs](https://crates.io/crates/egui_graphs) | 0.33.0 | **0.38** | A `petgraph` | The same |
| [egui_node_editor](https://crates.io/crates/egui_node_editor) | 0.11.0 | 0.36 | The library | Wrong version |
| [nodez](https://crates.io/crates/nodez) | 0.9.0 | 0.36 | The library | Wrong version, and it wants to run the graph too |
| [knobs](https://crates.io/crates/knobs), [triq-snarl](https://crates.io/crates/triq-snarl) | 0.0.9, 0.2.0 | 0.37 | The library | Wrong version. The second is a changed egui-snarl |
| [egui-graph-edit](https://crates.io/crates/egui-graph-edit) | 0.9.1 | 0.35 | The library | Wrong version |
| [hanabi_node_graph](https://crates.io/crates/hanabi_node_graph) | 0.1.0 | 0.34 | We do; it gives back a list of acts | Good shape, wrong version, one release |
| [egui_xyflow](https://crates.io/crates/egui_xyflow), [egui_node_graph2](https://crates.io/crates/egui_node_graph2), [egui_nodes](https://crates.io/crates/egui_nodes) | | 0.31, 0.29, 0.14 | | Too old |

**Three ways, in short:**

| Way | For | Against |
| --- | --- | --- |
| **Use egui-snarl** | Right version now; the most used of those that let one wire boxes and fit; 6,400 lines, unsafe code refused. Has pins, wires, zoom, choosing several, a menu for a wire let go on empty ground (`show_dropped_wire_menu`), own colour for each wire's pin | One main author. Gaps below |
| Adapt egui_graph to 0.38 | We hold the graph, which suits ADR 0009 better; it can also place boxes by itself | A port of 10,500 lines that we then keep up |
| Draw it ourselves on egui | No dependency, exactly our keys and looks | Pins, wires, zoom, choosing and hit tests all to be written and kept up by us |

**How far behind egui it runs.** egui 0.38.0 came three weeks before egui-snarl 0.14.0, and egui 0.37.0 six weeks before 0.13.0. So an update of egui in the editor waits some weeks for it, as it may for `egui_dock`.

**Gaps found in egui-snarl 0.14.0, and what we do:**

| Gap | What we do |
| --- | --- |
| It keeps its own graph with numbers for ids | Ours is the truth. The shown one is made again after each change, and a table from our ids to its numbers keeps what was selected |
| A wire between two pins is made at once in its own graph | We answer `connect`, `disconnect`, `drop_outputs` and `drop_inputs` ourselves and only note what was asked. The last two come from a right click on a pin and take away all its wires; without our answer the wires would go from the screen and stay in the file |
| No keys in it: no Delete, copy or paste | Ours, on `get_selected_nodes` |
| Selecting from outside is [asked for](https://github.com/zakarumych/egui-snarl/issues/88), not there | Only wished for: a click on a mistake moves the view to the box and frames it, without selecting |
| Zoom only with Ctrl and the wheel ([issue](https://github.com/zakarumych/egui-snarl/issues/98)) | Lived with |
| A wire back to its own box runs behind it ([issue](https://github.com/zakarumych/egui-snarl/issues/96)) | Lived with |
| Pins have no name for tests or screen readers | Our own pin type writes down where it was drawn, so a test can drag from one to the other |

A repair that others could use is offered to the project first, after Felipe's yes, as `CLAUDE.md` says. All use of the library stays in one file, so changing it later touches that file only.

## The file

This form is what the plan assumes (question 8). `levels/cellar.graph.json`, for the scare above:

```json
{
  "format": "tickora-graph 0",
  "functions": {
    "door_scare": {
      "boxes": {
        "ask-w3np": {
          "ask": "is_hunting",
          "object": "creature-7hqa"
        },
        "do-c8rt": {
          "do": "play",
          "object": "sound-v5kd"
        },
        "do-k3f9": {
          "do": "put_out",
          "object": "spot_light-a2b3"
        },
        "do-m2pq": {
          "do": "shut",
          "object": "door-n7qe"
        },
        "wait-h6xs": {
          "wait": 1.5
        }
      },
      "wires": {
        "ask-w3np.no": "do-c8rt",
        "do-k3f9": "wait-h6xs",
        "do-m2pq": "ask-w3np",
        "start": "do-k3f9",
        "wait-h6xs": "do-m2pq"
      }
    }
  },
  "places": {
    "door_scare": {
      "ask-w3np": [840, 0],
      "do-c8rt": [1080, 60],
      "do-k3f9": [200, 0],
      "do-m2pq": [620, 0],
      "start": [0, 0],
      "wait-h6xs": [420, 0]
    }
  }
}
```

- **Boxes, wires and places are three lists.** A moved box changes only `places`. In one study a language model got 75% of whole graphs right with boxes first and the wires in a list of their own, and 49% with wires inside the boxes ([paper](https://arxiv.org/pdf/2510.13163), in `docs/research/object-scripts.md`).
- **A wire is one line:** exit on the left, box on the right. A box with one exit needs no name for it; one with two writes `.yes` or `.no`. Many wires may lead into one box.
- **No name twice.** One wire out of each exit, and one box for each id, hold only if no name stands twice in one list. JSON allows it, our reader (`json.rs`) keeps both, and a merge in git can easily make it. So the graph file is asked with `Json::repeated_name`, as levels and kind files are, and is refused with the name that is there twice.
- **Objects by id.** Renaming an object changes nothing here. Scripts may also write a name, and their lookups (`Check::object`, `Plan::find`) take both. A graph has its own lookup, by id only, in the check and in the runner before `Hands` is called: `Hands` gains `object_by_id`, on `Plan::row`. A name in a box is a mistake that offers the id. `me`, `who` and `level` are the other three words. An object whose id is `me` or `who` cannot be named, and the check says so.
- **Ids of boxes** are the kind and four random letters, as for objects, so two people adding a box do not both write `b7`. An agent may write any id of the same form, such as `lamp_out`. `start` is reserved.
- **Sorted by name,** numbers with at most two decimals. The same graph always gives the same bytes.
- **Members and kinds of box that this version does not know are kept,** named in the warnings and shown grey. Running such a box is a mistake.
- **A file that cannot be read** stays on disk untouched, the project opens, and none of its functions run, as with a script.
- **A box without a place** is put in a column by its distance from *Start*. So an agent need not think of places. They are written at the next save after the maker moved something.
- Places are whole numbers from -100,000 to 100,000.
- **Values** are a fourth list, `values`, from a field of a box to what feeds it, see "Functions with values of their own".

### Where graph files lie

| File | What is in it | May name objects |
| --- | --- | --- |
| `levels/cellar.graph.json` | Functions of that level, beside `cellar.rhai` | Yes |
| `graphs/<any name>.graph.json` | Functions for every level and for kind files | No: only `me`, `who` and `level` |

That is question 2. All functions of a level, scripts and graphs, are one list of names. The same name twice is a mistake, and neither runs, as now (`functions.rs`).

### The boxes

| Box | Members | Exits | The same in a script |
| --- | --- | --- | --- |
| Start | none; not in the file but as `start` | one | `fn door_scare(me, who)` |
| Do | `do`, `object` | one | `object("Cellar door").shut()` |
| Ask, yes or no | `ask`, `object` | `yes`, `no` | `if object("Creature").is_hunting` |
| Ask, a number | the same with `is` and `to` | `yes`, `no` | `if me.times_used >= 2` |
| Check | `check`, `is`, `to`, `missing` | `yes`, `no` | `if get("levers", 0) >= 2` |
| Set | `set` and `to`, or `set` and `add` | one | `set("levers", get("levers", 0) + 1)` |
| Wait | `wait`, seconds | one | `after(1.5, ...)` |
| Say | `say`, text | one | `say("It is locked.")` |
| Run | `run`, a function | one | `run("rattle")` |
| Cancel, of this object | `cancel`, a function; `"of": "me"` or no `of` | one | `cancel("door_scare")` |
| Cancel, of all | the same with `"of": "all"` | one | `cancel_all("door_scare")` |

- `is` is one of `equal`, `not_equal`, `less`, `at_most`, `more`, `at_least`. Texts and yes or no can only be equal or not. An order with a text or yes or no in `to` is refused before play. If the value found while running is of another sort than `to`, the answer is *no*, and *yes* for `not_equal`, because Rhai answers so; whole and other numbers are compared by value.
- `missing` in *check* must be written, as `get` demands it. *Set* with `add` counts a missing value as the whole number 0. It adds numbers only: a text to add is refused before play, and adding to anything kept that is not a number is a mistake while running. A script can join texts with `+`; a box cannot.
- **Numbers are of the sort they are written in,** as in a script: `2` is whole, `2.0` and `1.5` are `Hundredths`. The file and the number field keep the point, so `2.0` stays `2.0`. A sum of two whole numbers is whole; a sum with a `Hundredths` in it stays one, so 1.5 and 0.5 give 2.0, not 2. This matters because the hash tells the two apart (`table.rs`). Past 10,000,000 is a mistake, as in `Kept::from_script`. No float reaches the simulation.
- *Ask* on `who` also offers `is_player` and `is_creature`, which are *no* when it is nobody. Any other question or action on nobody is a mistake while running, with the words the script gives.
- An exit without a wire ends the function. So does a wire that leads to a box that is gone, with a message.
- **Run** goes there and back: the called function runs, then the next box. If the called one has a wait, only its part before the wait has run by then.
- **Not in 0.17.0:** `dice`, `setting`, sums, comments, boxes made from boxes. Functions with values of their own came later, see above. What needs them is written as a script function and called with *run*. That is what standing side by side is for.

## The runner

The plan assumes `crates/tickora-script/src/graph.rs`, beside the language, and not `tickora-objects` as `objects.md` has it (question 7): the count of operations, `run` and `Hands` are all there, and a script that runs a graph must reach it from inside Rhai.

- `Language` keeps scripts and graphs under one list of names. Today `files` and `owners` hold only compiled scripts; each entry becomes a script or a graph, and `read`, `knows`, `forget`, `run` and `run_inside` handle both. `Language::run` takes the function and, for a wait that is over, the box to go on from.
- It walks: do what the box says through `Hands`, find the exit, follow the wire, until there is no wire, or a wait, or a limit, or a mistake.
- The world is borrowed for one box at a time and never while another function runs, because `run` may go from graph to script and back while `Scripts` holds the room (`functions.rs`).
- **Each box counts as 10 operations,** as `run` does today, not as one. Otherwise a ring of boxes could do 10,000 actions in one function, each with an entry in the trace. Step G7 measures it.
- **Depth is counted across both.** Rhai counts its own depth from where it was started. Script to graph to script would start again at zero and could go round until the stack is full. The level is handed on through the stored context, whose `global.level` is open to us in the pinned Rhai 1.27.0. Step G4 does this before any graph runs.
- **A mistake keeps its box on the way through Rhai.** An error of Rhai has room for a line and no more. So the runner writes file, function and box into `Running` where the mistake happens, and `Mistake::new` reads them there. `Language::run` empties it at the start. A script cannot catch an error (`try` is left out), so what stands there belongs to the mistake that ended the run. If a script that a graph ran fails, the runner writes nothing and hands the error on, and the message names the line of that script.
- A graph is not turned into anything first, but wires are looked up once on reading, into places in a list, so a box costs no search by name.

## The order in a tick, and what is state

What a wait keeps is question 9; the plan assumes the recommended answer. Nothing changes in the nine stages of `objects.md`. Graphs run in stage 2, among the scripts, in the order of the lines.

- Actions take effect at once, in the order of the boxes. An event they raise is acted on in the next tick.
- **A wait** makes a waiting call with the ticks left, the function, `me`, `who` and the id of the **wait box**. It counts and comes due with those of `after`. 0 seconds means the next tick.
- When it is over, the function goes on along the wire that leaves the wait box **then**. So a box put in behind a wait while it counts is run.
- Entered twice, a wait makes two calls (question 4).

| State | Change |
| --- | --- |
| Waiting calls, late calls | `Call` gains `at`, the wait box. Left out in an old save means none |
| Everything else | None. A graph, its places and what is selected are never state |

- **The hash of levels without graphs must not change.** A call has either a line or a box, never both. The byte that today says whether there is a line (0 or 1, `waiting.rs`) becomes 2 for a box, followed by its id.
- **Fingerprint of a recording:** it takes in the graphs a level uses, as planned for scripts, but without `places`. Moving a box does not mark a recording as old.

### Changed while the game runs

- The editor hands the running game the whole changed graph file, by the way that objects 19 makes for scripts. The next tick uses it.
- What is checked first: that the file can be read. A box that names a missing object is told and stops only there, as in a script.
- A wait that is counting goes on. If its box is gone, or is no longer a wait, the call is dropped when due, and the trace says so.
- A changed time counts from the next time the box is entered, not for the wait under way.
- Places alone are not handed over and do not mark the session. Anything else marks it with the tick, and it replays the same only up to there.

## What a mistake reports

The words are those of the script checks. In place of a line stands the box: its id for an agent, its title in the editor.

| Mistake | Message |
| --- | --- |
| A name twice in the file | levels/cellar.graph.json: "ask-w3np.no" is there twice (a wire or a box; the file is not used until it is mended) |
| No such object | levels/cellar.graph.json, "door_scare", box do-m2pq: no object has the id "door-n7qe" |
| A name where an id belongs | the same place: "Cellar door" is the name of an object; write its id, "door-n7qe" |
| No such action or reading | the same place: the door "Cellar door" cannot "light"; it can open, shut, toggle, lock, unlock, switch_on and switch_off |
| Object in a shared graph | a shared graph cannot name an object of a level; use me, who or level |
| Reading of the wrong sort | "times_used" answers with a number; say what to compare it with |
| Wire to or from nothing | wire "do-k3f9" leads to "wait-1", which is not there |
| Exit that is not there | box ask-w3np has the exits yes and no, not "maybe" |
| Never reached | box do-c8rt: nothing leads here (a warning) |
| Ring that cannot end | boxes a and b run each other with no wait and no question between them |
| The same name twice | "door_scare" is in levels/cellar.graph.json and in levels/cellar.rhai line 12 |
| While running, too much | "door_scare" in levels/cellar.graph.json was stopped after 10,000 operations, at box do-k3f9 |

`Found` and `Mistake` hold a line today. They gain the box as a second, separate member, so nothing that reads the line changes.

## In the editor

- **One panel, Graph,** with the functions of the open level's graph and of the shared ones on its left. Which function is shown is not part of undo.
- **New function** stands above that list from the first version of the panel: a name, then *Create*. It makes the graph file if there is none, and the function with its *Start*, in one undo step. The section When calls the same act later (G12).
- **The list of boxes** comes from the kinds of the objects in the level: for each object its actions and yes-or-no readings, then the plain boxes. The selected object stands first. In a shared graph only what `me` can be: the actions of the kinds that run it, and all when nobody does yet.
- **Changes go through one command,** `Edit::Graph`, with the whole file, as `Edit::Script` does. The pure functions that make the new file from an act (`wire`, `add`, `move`, `delete`, `paste`) lie apart from the drawing and are tested without egui.
- A move is one undo step when the mouse is let go. The rest of the time only the shown copy moves.
- A wire that makes no sense cannot be drawn: into *Start*, from exit to exit. A new wire from an exit that has one takes its place.
- Copy and paste use text in the form of the file, so a box can be pasted into a chat with an agent and back. Pasted boxes get new ids; wires among them are kept.
- **The box that ran:** the game keeps a list of function and box, each pair once, since the panel last took it, and at most 1,000 pairs. Taking it empties it. One drawn frame can hold up to 5 ticks (`pacing.rs`), so a list of the last tick alone would lose boxes. It is not state, and it is kept only while the panel is open. The panel lights those boxes and fades them over half a second. Waits read their time from the waiting calls.
- Save As copies the graph of a level along with its script, in the same step. Saving one level saves its graph too, and the copy that Play starts from holds all graphs.

## For an agent

| Tool | What |
| --- | --- |
| `tickora_read_script`, `tickora_write_script` (objects 23) | Also take a graph file, or one function of one. A graph that cannot be read is refused with the box. One step, one undo |
| `tickora_check` | Reports graphs with scripts, and which objects run each function |
| `tickora_describe_kind` | Without `kind`, also lists the boxes with one example |
| `tickora_object_events` | Each entry names the box |

No tool that adds one box or one wire: the whole function is short text. In [CraftBench-UE](https://arxiv.org/pdf/2609.23142) agents repaired small Unreal graphs well (97.1%) and built whole features badly. [Another paper](https://arxiv.org/pdf/2510.13163) had models write whole graphs as JSON text; its numbers are under "The file". No measurement was found of mending a graph kept as text, or of game graphs like ours, so step G15 makes one of our own, small.

## Limits

First values, by judgement. G7 and G8 measure them.

| Limit | Value | Past it |
| --- | --- | --- |
| Boxes in one function | 500 | Refused, in a file and in an edit |
| Functions in one graph file | 500, as in a script | A mistake in that file |
| Boxes run in one go, with all it runs | 1,000: 10,000 operations at 10 each | Stopped |
| Boxes run in one tick, if nothing else runs | 5,000: 50,000 operations | The rest waits for the next tick |
| Functions inside functions, scripts and graphs together | 8 | Stopped |
| Waiting calls | 256, shared with `after` | The wait box is a mistake while running |
| Text in *say* | 4,000 bytes | Refused |
| Name in *check* and *set*, text kept | 200 letters | Refused |

Nothing here touches the graphics card in a game, so the GTX 1080 rule is not affected. The panel is drawn only in the editor.

## Build steps

"objects 11" is step 11 of `objects.md`. Every step ends with a commit.

| Step | After | What, and which files | The check that can fail |
| --- | --- | --- | --- |
| G1 | questions 3 and 8 | **The graph as data.** `crates/tickora-project/src/graph.rs` (new), `lib.rs`: `GraphFile`, boxes, wires, places, read and write | 1,000 random graphs are written, read and written with the same bytes. Moving one box changes one line, inside `places`. An unknown member and an unknown box survive. The file in this document reads without a warning. A file with one wire twice, and one with a box id twice, are refused with that name. `2` and `2.0` are both written back as they were |
| G2 | G1, question 2 | **Graphs in a project.** `command.rs`, `project.rs`, `folder.rs` (reading, `save_level`, `write_copy`); what looks at file endings or copies a script: `open.rs`, `orders.rs` of the editor, `editing.rs`, `saved.rs` of `tickora-mcp` | A new line and its graph are one step, and undo leaves the folder byte for byte as before. A file with a mistake is not touched by a save. One changed by another program is not overwritten. `write_copy` and `save_level` write the graph. Save As gives the new level its graph in the same step, and one undo takes back both. Undo by an agent lists a graph under `graphs`, not `levels`. `export_scenario` refuses a `.graph.json` |
| G3 | G2 | **Checks before play.** `crates/tickora-script/src/uses.rs`, `check.rs`: a graph gives the list of what it uses | Each row of "What a mistake reports" but the first and the last gives its message, at the right box where it has one. A box that holds an object's name is a mistake that offers the id. A locked door that only a graph unlocks gives no warning. The tests of scripts pass unchanged |
| G4 | nothing | **One count for both.** `crates/tickora-script/src/language.rs`: a second runner can stand behind `run`; operations and depth go through it | With a stand-in runner that only calls back: script, runner, script and so on is stopped at 8 deep, in debug, on a thread with 1 MB of stack. The pinned hash in `tests/same.rs` does not change |
| G5 | G1, G4, questions 6 and 7 | **The walk.** `crates/tickora-script/src/graph.rs` (new), `language.rs`, `mistake.rs`, `lib.rs`, `words.rs` (`object_by_id`) and its `impl` in `stages.rs` of `tickora-objects`: every box but wait, graphs in `Language`, the box in `Mistake` | 1,000 graphs made from a seed, with `run` both ways, give one hash that is written in the test, on Windows and Linux, debug and release. A ring is stopped and names its box. A script runs a graph that fails: the message names the graph file and the box. A graph runs a script that fails: it names the script and the line |
| G6 | G5, objects 9, questions 4 and 9 | **Waiting, state and saving.** `words.rs`; `waiting.rs`, `stages.rs`, `functions.rs`, `trace.rs` of `tickora-objects` | Save and load on every tick of a graph with three waits gives the same hashes. `SAME_SCRIPTS` in `tests/scripts.rs` does not change. A save made before this step loads. `cancel` from a script ends a graph's wait |
| G7 | G6 | **Script and graph are equal.** `crates/tickora-objects/tests/graphs.rs`, `examples/graph_cost.rs` (new) | A table of pairs, one script and one graph for each row of "The boxes", with the same events, actions and full state hash after each tick. Among them: 1.5 + 0.5; 2 against 2.0, kept and compared; a missing value; texts, yes or no, and two sorts compared; *ask* with a number; *say*; *run* both ways; *cancel* of a script's wait. For *wait* the waiting calls differ by design, so the hash is compared without them while one waits and in full after. A function of three actions costs under 10 microseconds and a tick filled with boxes under 2 ms, on the Ryzen. If not, the weight of a box goes up and this document says so |
| G8 | G2, question 1 | **The panel shows a graph.** `crates/tickora-editor/src/graph.rs`, `graph_view.rs` (new), `panel.rs`, `dock.rs`, `layout.rs`, `Cargo.toml`, `libraries.txt` | From a layout saved before this step, opening Graph puts it beside the Viewport, and the layout saved then opens again with it in the same place. A graph without places shows no two boxes on top of each other. 300 boxes take under 4 ms a frame in release. A picture for Felipe to judge |
| G9 | G8 | **Wire, move, delete.** `graph_edits.rs` (new), `graph_view.rs`; **New function** in the panel | From a level without a graph file, New function makes file and function, and one undo takes both away. Tests press through: drag from pin to pin, right click an entry with two wires (the file loses both in one step, undo brings both back), move three boxes at once, delete one in the middle, and undo each. After 1,000 random acts and as many undos, the file has its first bytes |
| G10 | G9 | **The list of boxes and their fields.** `graph_menu.rs` (new), `graph_view.rs` | From a level without a graph file, the scare in this document is built by clicks alone, and the file equals the one above but for the random ids. The list for a trigger offers no "open" |
| G11 | G10 | **Copy, paste, keys, fit.** `graph_edits.rs`, `keys.rs` | Pasting twice gives different ids and the same wires. Text that is not a graph changes nothing. Delete in a number field deletes a digit and not the box |
| G12 | G3, G10, objects 20 | **Joined to the rest of the editor.** `when.rs`, `content.rs`, `icons.rs`, `graph.rs`: Script or Graph for a new function, mistakes on boxes, a click on an object's name | From an empty level, When, Graph and one box, all by keys and clicks. A deleted object turns its boxes red, and undo clears them |
| G13 | G6, objects 19, question 5 | **Change while playing.** The files of objects 19, for graphs | A time changed in tick 300 counts from the next entry, with the state kept. A box put in behind a wait under way is run. Moving a box does not mark the session |
| G14 | G10, G13 | **The box that ran.** `stages.rs`, `game.rs` of `tickora-app`, `game.rs`, `play.rs` and `graph_view.rs` of the editor | The boxes that light up are those in the trace since the last frame. In one frame of 5 ticks, a box that runs only in the first tick lights up. With the panel shut, the list costs nothing that can be measured. The hash is the same with it open and shut |
| G15 | G3, G6, objects 23 | **For agents.** `crates/tickora-mcp/src/scripts.rs`, `schemas.rs`, `tools.rs` | A test mends a graph with one wrong wire through the tools and sees it run. Then an agent does ten small repairs, and the number that worked is written here |
| G16 | G12 to G15, objects 11, 12, 17 | **The door scare.** A level of the starter with its `.graph.json`, `scenarios/door_scare.json`, `docs/making-a-game.md`, `CHANGELOG.md` | The lamp and the door, as script and as graph, give the same hash as in G7. The scenario passes: lamp out 1 tick after entering, the door on its way 90 ticks later. Then, in a running game, 1.5 becomes 0.5 with no build, and a second scenario finds the door on its way after 30 |

### Side by side

| Together | Why it works |
| --- | --- |
| G1 and G4 | Different crates |
| G3, G5 and G8, after G2 and G4 | `check.rs` and `uses.rs`; the language and its runner; the editor |
| G9 to G11 and G6, G7 | Different crates |
| G13 and G15 | Different crates |

G1 to G11 need only objects 1 to 9. G1, G2, G8, G9, G10 is the shortest way to something Felipe can try, and it shows **drawing only**: he makes a function, wires it and saves it, and nothing runs. A drawn graph runs in tests after G5, with waits after G6. It first runs in a game he can start once objects 17 has the starter play these objects, on top of G6, and changes while he plays after G13.

## Changes to `objects.md`

G1 mends that section when it is built.

| There | Here | Why |
| --- | --- | --- |
| Wires as pairs in a list, boxes in a list | Both by name (question 8) | One line for a wire; our printer puts a pair of texts on four lines. Two wires from one exit are found by the check for repeated names that levels have |
| `b1`, `b2` | `do-k3f9` | Two people do not take the same id |
| The waiting call holds the next box | It holds the wait box (question 9) | A box put in behind a wait is run |
| `graphs/cellar.graph.json` for a level | `levels/cellar.graph.json` | Question 2 |
| The runner in `tickora-objects` | In `tickora-script` (question 7) | A script must reach it |
| Compare a value of the table | The same, called *check*; *cancel* and adding are new | `after` and `AddLocalVar` have them |

## Risks

| Risk | What is done |
| --- | --- |
| egui-snarl falls behind egui, or stops | One file uses it. egui_graph and our own drawing are the ways out |
| The boxes grow into a language | What is missing is a script function and a *run* box. New boxes only with 0.18.0 |
| Objects 11 to 23 come late | Eleven of the steps do not need them |
| Rhai's stored context changes in a new version | The version is pinned, and G4 is the test |
| Large graphs become a tangle | Small functions and *run*. Comments and folded groups in 0.18.0 |
| Values on wires do not fit the file later | `values` is a list of its own. Tried on paper only, until 0.18.0 |

## Smaller choices, open

The plan assumes the first column. Each is easy to turn round before its step. They are logged as open in `notes/overnight-decisions.md` when built, for Felipe to answer.

| Assumed | Other way |
| --- | --- |
| The maker reads "Graph" | "Blueprint", which is Unreal's name |
| One wire out of each exit | Several, run in a written order |
| One panel that shows one function at a time | A tab for each function |
| `2` and `2.0` are two sorts of number, as in a script | The editor and file know one sort, and a value without a fraction is always whole; then a graph and a script can give different hashes |
| A box is 10 operations | 1, or a weight for each kind |
| A moved box does not mark a recording as old | It does, as any changed byte |
| An added or changed box works at once, one never reached is only a warning | Every graph must be free of warnings before it runs |

## Open questions for Felipe

None of these is decided. The recommended answer comes first, and the plan assumes it.

| # | Question | Options | What Amnesia does |
| --- | --- | --- | --- |
| 1 | What draws the boxes and wires in the editor? Needed before G8 | **The library egui-snarl (recommended).** It fits our egui today, and the panel can be tried soon. Its author has to follow each new egui. / **Our own drawing.** Looks and keys exactly as we want, and much more to build. / **Port egui_graph to our egui.** Leaves the graph with us, and 10,500 lines to keep up | No graphs of functions were found; it uses text |
| 2 | Where does the graph file of a level lie? Needed before G2 | **Beside the level, as its script does: `levels/cellar.graph.json` (recommended).** One place for all that belongs to a level, and a shared graph can never turn into a level's own because a level got its name. / **In `graphs/`, as `objects.md` has it.** All graphs in one folder | The script lies beside the map with the same name |
| 3 | Do wires carry values in 0.17.0, such as a number from one box into another? Needed before G1 | **No, only the order; values come in 0.18.0 (recommended).** Few boxes, quick to learn, and a script does the sums until then. / **Yes, now.** Closer to Unreal from the first day; the file, runner, checks and panel all grow | A function in text can calculate; there is no drawn form |
| 4 | The player walks in again while a wait is still counting. What happens? Needed before G6 | **It counts twice, and what follows happens twice (recommended).** As `after` does in our scripts. *Only once* on the line, or a *cancel* box first, prevents it. / **The second time is ignored.** Safer for beginners, and different from scripts. / **The count starts again** | A second timer is added beside the first |
| 5 | When does a changed graph reach the running game? Needed before G13 | **At once, with each change (recommended).** As planned for scripts, and nothing to press. A half-finished change can also run. / **When you press Apply.** You finish first; and you can forget to press it | HPL3 has three ways: F5 reads the level again, switching back to the game reads the script again, or the game is left running and picks up script changes by itself. The last is the recommended answer |
| 6 | What runs a graph? Needed before G5 | **Our own small runner (recommended).** Shares the limits, the save and the hash with scripts; a few hundred lines to keep up. / **Embed a C++ one, Breadboard or VisualScriptEngine.** Written already, but a second language in the build, and waits, saves and fixed-point numbers still to be added. / **A Rust one, gantz.** Brings a second script language and turns the graph into it; ADR 0009 says no translation to code | Uses a finished language, AngelScript, for its text. No runner of graphs was found |
| 7 | Where does the runner lie? Needed before G5 | **In `tickora-script`, beside Rhai (recommended).** A script reaches a graph directly, and both share one count. / **In `tickora-objects`, as `objects.md` has it.** The language stays only a language; a hook has to lead from Rhai back up to the runner | Running scripts is part of the engine's core; the map only names the function |
| 8 | What form does the graph file have? Needed before G1 | **Boxes and wires by name, places apart (recommended).** One line for a wire, small differences in git. / **Boxes and wires as lists, as in `objects.md`.** Wires can keep an order, so one exit could have several later; more lines for each. / **Wires inside the boxes.** One place to look for a box; in the one study found, models wrote it worse | No graph file was found; a map's functions are one text file beside it |
| 9 | What does a wait keep, in the save and in the hash? Needed before G6 | **The wait box (recommended).** After a change while playing, the function goes on along the wire as it is then. / **The box that comes next, as in `objects.md`.** What was drawn when the wait began is what happens; a box put in behind the wait is passed over. / **The whole graph as it was.** Changes never touch a wait under way; large saves | The timer keeps its name, the time left and the name of a function, and a save holds it as data |

Answers to 1, 2, 3, 6, 7, 8 and 9 are architecture (main library, structure, file format, kept state), and each becomes an ADR when Felipe gives it. 4 and 5 are how it behaves and go to `notes/overnight-decisions.md`.

## Next step

Functions with values: the code, its tests and these pages were written without a compiler. Run 53181350318 of `bug/graph-functions` is the first that compiles them, on Windows and Linux.

1. `gh run view 53181350318 -R fcarvajalbrown/Tickora --log-failed`. *Layout* prints what rustfmt would change; put that in first.
2. Mend what does not compile, then what fails, in this order: `tickora-script`, `tickora-objects` (`graph_functions.rs`, `live_functions.rs`), `tickora-mcp`, `tickora-editor` (`graph.rs`). `SAME_GRAPHS` in `tests/graphs.rs` has to stay as it is.
3. Look at `graph-panel-values.png` in the run's files: the small lists beside the fields and the values that are led in.
4. Only when the run is green, fill row 57 of `docs/research/what-1.0-still-needs.md` with the names of the tests.

Without a test: a double click on a *Run a Function* box, the list *Value It Gives*, *For every level*, and functions with values in a level of the starter. The random calls of `tickora-mcp` are not asked to make `tickora_change_function` succeed.
