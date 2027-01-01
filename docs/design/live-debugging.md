# Live debugging

While a level plays in the editor, its maker sees which events and functions run, what scripts keep, and can stop the game at a line of a script or a box of a graph. It works in the editor's Play and for an agent. A game built alone has none of it.

## How others do it

| Engine | What it has | What we take |
| --- | --- | --- |
| [Unreal, Blueprint Debugger](https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-debugger-in-unreal-engine) | Breakpoints on nodes, which pause the game just before the node runs; watched values; call stack; a list of the nodes that ran, newest first. Breakpoints are kept in the user's settings of the project, not shared with others | The same parts in one panel, newest first. Marks are the maker's own and not in the project's files |
| [Godot, script debugger](https://docs.godotengine.org/en/stable/tutorials/scripting/debug/overview_of_debugging_tools.html) | A click left of a line number sets a breakpoint. Break, Continue, Step Into, Step Over. A changed script reaches the running game | The click left of the number. F9 |
| HPL2, [debugging scripts](https://wiki.frictionalgames.com/page/HPL2/Tutorials/Scripts/Debugging) | The page names no breakpoint, no step and no view of values: reload the script with F2, and read the file, line and column in the error window. The game's own [`LuxDebugHandler.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/amnesia/src/game/LuxDebugHandler.cpp) shows the output of scripts in a window | Changed scripts reach the running game already (`live-editing.md`). Nothing to follow for stops, so Unreal leads |
| [Rhai, `debugging`](https://rhai.rs/book/engine/debugging/index.html) | A callback before each statement and expression, with the variables and the stack of calls. Its page says nothing about its cost, so it was measured here | Used, as a feature that only the editor switches on |

Our own code joins these; no crate and no format of the project is new.

## How a stop works

The editor and the game share one thread, and a tick cannot be left in the middle without holding up the editor. So the tick is finished and its lines are written down:

1. Before a tick the game is handed a `Debugger` (`tickora-core/src/debugging.rs`).
2. When a marked line or box is reached, the debugger writes down the place, the variables of the function, all kept values, and how it was called. From there it writes down every line and box of that tick, up to 1,000.
3. At the end of the tick the game stands. The panel shows the first of them.
4. *Next Line* and *Line Before* walk through what was written down. *Step Over* goes to the next one that has no more callers than now, or to a mark before it. After the last, both let the game run until the next line of any function. *Go On* goes to the next mark, in this tick or a later one.

| What follows from it | |
| --- | --- |
| Nothing waits inside the game | Stop, another level, another project and closing the editor need no care: there is no held thread to free |
| One can step backwards | Unreal and Godot, as far as their pages say, do not offer it |
| The recorded hashes stay | No tick is cut, repeated or changed |
| The picture, readings, items and meters are of the **end of that tick**, at most a sixtieth of a second later than the line | *Here* says so; what it lists itself is from the line |
| A changed value counts from the next tick | It goes the road of the console, `value`, `give`, `take`, `meter`, `act`, and is in the recording |

## For makers

1. Open the *Script* panel and click left of a line number, or press F9 on the line. A dot shows. On a line where nothing runs, the mark goes to the next one that does. A second click takes it away.
2. Play. When the line is reached, the mouse is given back, the *Debugger* panel opens and the line is coloured.
3. *Here* tells the object and event that began it, who did it, each function that called, the variables, and what scripts kept at that line.
4. *Go On*, *Next Line*, *Step Over*, *Line Before*, *Next Tick*. Without a stop: *Stand Still*. At a line that calls another function, *Next Line* goes into it and *Step Over* past it, unless a mark is in there.
5. *What Ran* lists events and functions, newest first, with time, tick, object and how often. Click the object to select it, the function to see it. *Only the chosen object* hides the rest.
6. *Values*: type a new one and press Enter. With an object chosen its readings show, and *Do* does one of its actions.
7. A box of a graph: right click on it in the *Graph* panel, *Mark This Box*. A dot shows on its corner; *Take Its Mark Away* takes it back. When the box is reached, its graph opens, the box is coloured and says *The game stands here*. The *Debugger* panel has the same under *Marks*, *Mark a Box of a Graph*.

Esc ends a standing game as it ends a running one.

Marks are kept in `work/editor/debugger/marks.json` of the project, which git leaves out. A mark follows its line when others are written above it.

## For agents

`tickora_debug`, with `do`: `look`, `mark`, `take_away`, `stand_still`, `go_on`, `step_into`, `step_over`, `line_before`, `next_tick`, `say`. `next_line` is the older name of `step_into` and still works. It looks into the game in the editor's 3D view, so `tickora_play` comes first.

With `"game": "alone"` the same tool is about the game that the agent plays itself with `tickora_step`, without an editor:

1. `{"game": "alone", "do": "mark", "file": "levels/cellar.rhai", "line": 7}`. The marks are the server's own, stay through `tickora_reset` and are gone when it ends.
2. `tickora_step` ends after the tick in which a mark is reached. `stands_at` tells the line or box, its function and values, and who called; `tick` tells how far it came.
3. `step_into`, `step_over`, `line_before` and `go_on` walk through that tick. Past its end, the next `tickora_step` goes on to where they lead. `look` has the values.

`tickora_reset`, `tickora_load_session` and `tickora_load_game` begin without a stop, and a scenario never stops. `stand_still`, `next_tick` and `say` are refused there: the game moves only with `tickora_step`, and a line of the console is one of its inputs.

The server needs the feature `live-debugging`, which `.mcp.json` of a new game asks for. Without it `mark` is refused with the reason. A game made earlier adds `live-debugging = ["tickora-objects/live-debugging"]` under `[features]`, `"--features", "live-debugging"` in its `.mcp.json`, and `be_watched`, `script` and `values` of `Playable`, as `cellar.rs` of the starter has them.

## What it costs

`tickora-objects/examples/cost.rs`, the fullest level there can be, release build, this computer, four runs each, two for the last. The median in ms of the part that runs functions:

| | Loops that count | Loops that join texts | Small functions, more than fit |
| --- | --- | --- | --- |
| Before this work | 1.45 to 1.46 | 4.04 to 4.21 | 10.45 to 10.98 |
| A game built alone | 1.45 to 1.48 | 4.09 to 4.13 | 10.97 to 11.11 |
| In the editor's program, nobody looking | 1.53 to 1.55 | 4.26 to 4.31 | 11.24 to 11.31 |
| In the editor, listing what runs | 1.54 to 1.62 | 4.24 to 4.61 | 21.76 to 21.84 |
| In the editor, with a mark that is never reached | 4.06 to 4.09 | 6.63 to 6.68 | 28.05 to 28.07 |

- **A game built alone** has no `debugging` of Rhai: `cargo tree -p starter-game -e features` does not name it, and with `--features editor` it does. What is left is a look at an empty place for each event and each `run`. The difference lies within that between runs.
- With the feature on and nobody looking, scripts take 2 to 6 percent more. That is why the game alone does not have it.
- The last column is of a level that does more than a tick has room for, thousands of entries a tick, so the list is at its dearest.
- Lines are looked at only while there is a mark or *Next Line* was pressed.

Hashes are the same in all of them.

**The game an agent plays alone** was not measured. Without a mark, `GameHost::step` asks once a tick whether there is one and hands no debugger to the game. Built with `live-debugging` the server has Rhai's `debugging` as the editor's program has, so the third row of the table is what to expect of it.

## In the Graph panel

`GraphPanel::show` takes the marks of the function from `Stops::boxes_of` and the place of the stop from `Play::stands_at`, and `graph_view.rs` draws both. A right click leaves a wish that `do_as_the_debugger_wishes` follows, as for a click beside a line. A box of a graph that belongs to another level than the open one is only named in the status line.

## Limits

- Play in the 3D view and the game an agent plays alone. Play in Window is another program, see below.
- Marks of the game an agent plays alone stay at their line number when the script changes; those in the editor follow their line.
- A function called straight, `louder(1)`, is not in *What Ran*; one called with `run` is. *Next Line* goes into both.
- There is no step out of a function; a mark after the call does it.
- A call that runs more than 1,000 lines cannot be stepped over in its tick: the rest is not written down, so *Step Over* stops in a later tick.
- After 1,000 lines in one tick the rest of that tick is not written down.
- A script with a mistake cannot be marked until it is mended. While the game goes on with the script from before a mistake, a mark counts in that older text.
- A game in Rust of its own has to hand the debugger on, as `be_watched` and `values` of the starter do. Without it the panel stays empty.
- While the game stands there is no sound.

## Play in Window

It is not reached yet. `apart.rs` starts the editor's own program with `--game` and a copy of the project, so the game in the window does have `debugging`. But between the two there is only this: the standard input, whose end tells the game to stop (`leash.rs` of `tickora-app` throws away what it reads), a file for what the game prints, and the recording. Nothing goes to the game while it runs, and nothing comes back.

What it would take:

| Part | Work |
| --- | --- |
| A line to the game | Marks, orders, `value` and `act`, one JSON object a line, through the standard input that is there. `Debugging` of `tickora-link` writes and reads them already. `Leash` has to keep its lines, and `window.rs` to follow them once a frame |
| A line back | `Debugged` of `tickora-link` is written but never read: a reader for moments, rows and values. The standard output is the file of messages now, so a pipe or a local connection of its own |
| The panel | It reads `Play` straight. It needs one trait that `Play` and `Apart` both have, and the editor's game keeps a copy of what the other program told last |
| The window | While it stands it gives the mouse back and keeps drawing, and the editor comes to the front |
| Who decides | `tickora-app` does not know `tickora-link`. Either it does from then on, or the editor's program wraps the run. That is a question of structure, so it is Felipe's |

The rest, `Running::be_watched` and a game that stands while frames go on, is there. This is about the size of the link of agents to the game in the 3D view, not a small piece, so it was left.

## Next step

Step over, marks in the Graph panel and marks for the game an agent plays alone are written on `overnight/step-over` and were compiled and tested nowhere before run 53173014164 of GitHub (branch `bug/step-over`, Windows and Linux).

1. Read that run: `gh run view 53173014164 -R fcarvajalbrown/Tickora --log-failed`. Mend what is red. Its step *Layout* only shows what `cargo fmt` would change.
2. Look at its pictures `stands-at-a-box-of-the-graph.png` and `stands-at-a-line.png`, in `debugger-pictures-...`: the dot, the colour and the words of a box were never seen.
3. When it is green, change row 55 of `docs/research/what-1.0-still-needs.md`: what is missing is then only Play in Window. The tests to name are `a_maker_steps_over_a_function_that_a_line_calls`, `a_stop_at_a_box_opens_its_graph_and_shows_where_the_game_stands`, `a_mark_ends_the_steps_of_an_agent_that_plays_alone_and_changes_no_hash` in `starter/tests/live_debugging.rs`, and `a_right_click_marks_a_box_and_takes_the_mark_away_again` in `tickora-editor/tests/graph.rs`.
4. Leave the commit that begins with `ci:` out when the branch is joined.
5. Felipe's answers in `notes/overnight-decisions.md`, "Live debugging". Play in Window waits for one of them.
