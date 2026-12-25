# How one object acts on another

Research and an offer. Felipe took the first option: ADR 0015. Nothing is built. `docs/design/objects.md` is the design to build from; where the two differ, the design holds. What was wrong here has been corrected and is listed under "Corrected while designing". The question: how does a level maker say "when the player enters here, put out that lamp"? Felipe asked for a hybrid of a visual graph, as in Unreal, and scripts on objects, as in Amnesia.

## The offer in short

- Each object says which **function** runs when something happens to it: `entered` runs `lights_out`. That is Amnesia's way.
- A function is written as **script text** or drawn as a **graph**. The object does not care which. Both use the same events and actions, and each can run the other.
- Each function has one home, a script file or a graph file, and that file is the truth. Nothing is translated.
- The script language is **Rhai**, written in Rust.
- Scripts come first, with the ready-made objects in 0.18.0. Graphs come in 0.20.0, as planned, and join them.

One stored connection is needed underneath: the object holds the event's name and the function's name. It does not hold the target or the action. Those are in the function.

## What was found

### Amnesia and HPL3

| Found | Source |
| --- | --- |
| A placed object holds names of script functions: `CallbackFunc`, `PlayerInteractCallback`, `PlayerLookAtCallback`, `ConnectionStateChangeCallback`. The look and use ones can remove themselves after the first time | `LuxProp.cpp`, `LuxArea_Script.cpp` in [the public source](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/tree/master/amnesia/src/game) |
| When something happens the engine builds a line of text such as `Name("lamp_1")` and runs it in the script of the map | `RunCallbackFunc` in [`LuxEntity.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxEntity.cpp) |
| Each map has one script beside it with the same name, ending in `.hps`. `OnStart` runs the first time, `OnEnter` and `OnLeave` on every visit | [`LuxMap.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMap.cpp) |
| Running such a line always answers "it worked", so the caller cannot tell when it did not | `cSqScript::Run` in [`SqScript.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/impl/SqScript.cpp) |
| A save holds the script's variables and its timers, as data outside the script | [`LuxSavedMap.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxSavedMap.cpp) |
| "Player enters area" was written in the script with `AddEntityCollideCallback` | [forum examples](https://forum.frictionalgames.com/thread-12562.html) |
| HPL3 moved that into the area's settings: which objects, and which function. The editor's Copy button gives an empty function to paste. The older callbacks stay | [Frictional's blog](https://frictionalgames.com/?p=1355), [Trigger Area](https://wiki.frictionalgames.com/page/HPL3/Areas/Trigger_Area) |
| HPL3 reloads scripts with F5 while the game runs. Reloading at any point was the most important goal of its script system | [same post](https://frictionalgames.com/?p=1355), [the 2011 post](https://frictionalgames.com/?p=1017) |
| HPL3 puts gameplay, and not only level logic, in AngelScript classes. The engine reads their members, so saving them is automatic | [2011 post](https://frictionalgames.com/?p=1017), [map class `cScrMap`](https://wiki.frictionalgames.com/page/Hpl3:Community:scrapbooks:scripting:advanced_-_api_and_infrastructure) |
| A sleep in the middle of a function could not be saved in 2011. The later sequence helper runs the whole function once for each step and keeps the step in an object | [2011 post](https://frictionalgames.com/?p=1017), [sequence helper](https://oldwiki.frictionalgames.com/hpl3/game/scripting/function_reference/helper_sequences) |

HPL3 has both ways: [connected objects](https://oldwiki.frictionalgames.com/hpl3/community/other/door-button-interaction) for a button and a door, and a function name for the rest.

### Unreal

| Found | Source |
| --- | --- |
| A Level Blueprint belongs to one level and reaches its objects directly. A Blueprint class is written once and placed many times | [Epic, best practices](https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-best-practices-in-unreal-engine) |
| Users advise few boxes in the Level Blueprint, because it cannot be used again in another level | [forum](https://forums.unrealengine.com/t/pros-and-cons-level-blueprint-vs-actor-blueprint/1356780) |
| Objects talk by direct reference, by interface or by event dispatcher. Users ask which to pick | [Epic](https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-communication-usage-in-unreal-engine), [forum](https://forums.unrealengine.com/t/why-use-event-dispatchers-vs-interface-when-eds-need-a-hard-reference/1651829) |
| C++ and Blueprints share events because one declaration serves both. C++ can call an event that a Blueprint fills in | [Epic](https://dev.epicgames.com/documentation/en-us/unreal-engine/exposing-gameplay-elements-to-blueprints-visual-scripting-in-unreal-engine) |
| Complaints: tangled wires, and binary files where one person's work is thrown away when two edit at once | [forum](https://forums.unrealengine.com/t/spaghetti-what-can-we-do-about-it-messy-blueprints/13336), [a vendor's guide](https://www.diversion.dev/blog/how-to-handle-merge-conflicts-in-unreal-engine-5) |
| Hazelight wrote most of the gameplay of It Takes Two and Split Fiction in AngelScript, to "avoid Blueprint spaghetti". What a Blueprint can use, the script can use | [Hazelight](https://angelscript.hazelight.se/) |
| **Unreal 6 comes without Blueprints.** Epic: "UE6, including UE6 Early Access, won't include Blueprints or the Actor Gameplay Framework. Gameplay will be built in Verse and on the new Scene Graph framework." They stay in Unreal 5 | Quoted by [PC Gamer](https://www.pcgamer.com/gaming-industry/unreal-engine-6-to-jettison-key-scripting-feature-earlier-than-planned-in-favor-of-ai-coding/) |
| The answer to that news: Blueprints are the middle ground that made designers and artists powerful | Chet Faliszek, same article |

The last two matter here. Blueprints are what Tickora wants from Unreal. Epic is leaving them for text and AI, and some of the people who used them are unhappy. That is a reason to have graphs, and a reason not to let the engine depend on them.

### Other engines

| Engine | What it does | Lesson |
| --- | --- | --- |
| Godot | Dropped its visual scripts in version 4. Of more than 5,000 people asked, 0.5% used them as their main language. Reasons given: most preferred the text language, there were no ready-made parts to use in it, and few examples | [Ready-made parts first](https://godotengine.org/article/godot-4-will-discontinue-visual-scripting) |
| Godot | A connection made in the editor breaks without a message when the function is renamed, says a tool made to find them | [Check names on loading](https://www.godotengine.org/asset-library/asset/5122) |
| Unity | A renamed C# member breaks graphs until its old name is written beside it. New C# boxes need the box library to be built again | [Do not rename](https://docs.unity3d.com/Packages/com.unity.visualscripting@1.9/manual/vs-refactoring.html) |
| Source | An object's output starts an input on another, with a delay and a number of uses. An output can also run script text. Events at the same moment run in an order nobody can predict | [Fix the order](https://developer.valvesoftware.com/wiki/VScript_Fundamentals), [inputs and outputs](https://developer.valvesoftware.com/wiki/I/O) |
| O3DE | Turns Script Canvas graphs into Lua. Graphs and Lua send and receive the same Script Events | [One list of events for both](https://docs.o3de.org/docs/user-guide/scripting/script-events) |
| Factorio | Scripts keep what must be saved in one table. A test mode saves and loads on every tick to find what differs | [One table](https://lua-api.factorio.com/latest/auxiliary/data-lifecycle.html), [the test](https://wiki.factorio.com/Desynchronization) |

Graph and text that turn into each other exist only in small tools. [Talenode](https://talenode.readthedocs.io/en/latest/user-guide/script-editor/) asks the user to press Commit or Refresh when the two differ. The writer of [Strela](https://www.reddit.com/r/ProgrammingLanguages/comments/1am90ic/bidirectional_code_graph_editor_poc) says keeping box positions apart from the text would be a pain to keep in step.

### Agents

- [CraftBench-UE](https://arxiv.org/pdf/2609.23142) gave seven models the same ten Unreal gameplay tasks in both forms. C++: 65.7% and 71.4% done, with two sets of tools. Blueprint: 35.7% and 28.6%. For five small graph edits and repairs it was 97.1%.
- So agents mend a small graph well and build a whole feature better in text. Those are Unreal's graphs, reached through tools. No measurement was found of graphs kept as text files, or of Rhai.
- [Another paper](https://arxiv.org/pdf/2510.13163) compared ways to write a graph as JSON. Boxes first and wires in their own list beat wires inside the boxes by 23 to 29 points. Leaving out the types made it worse.

### Script languages that fit in Rust

Release dates and downloads are from crates.io.

| Language | For | Against |
| --- | --- | --- |
| [Rhai](https://rhai.rs/book/) 1.27.0, a release in the last quarter | All Rust. Can be built [without floats and without a clock](https://rhai.rs/book/start/features.html). [Maps are kept in order](https://rhai.rs/book/language/object-maps.html). [A limit on operations](https://rhai.rs/book/safety/max-operations.html). [Reload by swapping the compiled script](https://rhai.rs/book/patterns/hot-reload.html). About 6 million downloads in 90 days | [2 to 3 times slower than Python](https://rhai.rs/book/about/benchmarks.html) by its own numbers. Types are checked only when a line runs. Agents have seen less of it |
| Luau through [mlua](https://docs.rs/mlua/latest/mlua/) 0.12.3 | Active, has a [sandbox](https://luau.org/sandbox), well known to agents | Its numbers are floats, against ADR 0001. Brings a C++ build |
| AngelScript, HPL3's own | The same language as Frictional. Typed. [A paused script can be saved](https://angelcode.com/angelscript/sdk/docs/manual/doc_serialization.html) | C++. The [safe Rust crate](https://lib.rs/crates/angelscript) had its only release in 2020. The other crate is [raw bindings](https://docs.rs/angelscript-sys/latest/angelscript_sys/). Floats would have to be kept out by hand |
| [Rune](https://github.com/rune-rs/rune) 0.14.2 | All Rust, reloads | 38,000 downloads in 90 days. Leaving floats out was not found |
| WebAssembly through [wasmtime](https://docs.wasmtime.dev/examples-deterministic-wasm-execution.html) | Can be made to repeat exactly, active | Every change is a build. Nobody writes it by hand |

HPL3 comes first, so its **way** is taken: a function name on the object, one script beside each level, reload while running, saved timers. Its **language** is not, because of the C++ build, the floats and the missing Rust crate.

## The hybrid in detail

### What is in the level file

A new member `on`, on any object, on the level itself, and in a kind file:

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

`when` is an event of this kind of object. `run` is a function. `once` is Amnesia's "remove after the first time". Several lines may wait for the same event and run from top to bottom.

`on` took the place of stored links between objects in `docs/design/objects.md`.

In a kind file, `on` serves every placed copy, as a Blueprint class does. In the level it serves one place, as a Level Blueprint does. That is all a maker has to learn about the difference.

### Example 1: the lamp

What the maker does:

1. Selects the area "Half way". The Details panel has a section **When**.
2. Presses +, picks *entered*, then **New function**, and picks Script or Graph. Until 0.20.0 only Script is there.
3. Picks what it should do from lists: *Corridor lamp*, *put out*. Then *wait 1.5 seconds*. Then *Cellar door*, *shut*. The editor writes the function. Nobody has to type.
4. Presses Play. A change to the function works at once, without a build.

As script text, in `levels/cellar.rhai`:

```rust
fn lights_out(me, who) {
    object("Corridor lamp").put_out();
    after(1.5, "door_slams");
}

fn door_slams(me, who) {
    object("Cellar door").shut();
}
```

As a graph:

```
+-----------------+    +---------------+    +----------+    +-------------+
| lights_out      |--->| Put out       |--->| Wait     |--->| Shut        |
| me: Half way    |    | Corridor lamp |    | 1.5 s    |    | Cellar door |
| who: the player |    +---------------+    +----------+    +-------------+
+-----------------+
```

And its file, `graphs/cellar.graph.json`:

```json
{
  "format": "tickora-graph 0",
  "functions": {
    "lights_out": {
      "boxes": [
        {"id": "b1", "do": "put_out", "object": "spot_light-a2b3"},
        {"id": "b2", "do": "wait", "seconds": 1.5},
        {"id": "b3", "do": "shut", "object": "door-p9wq"}
      ],
      "wires": [
        ["start", "b1"],
        ["b1", "b2"],
        ["b2", "b3"]
      ]
    }
  },
  "places": {
    "lights_out": {"b1": [260, 0], "b2": [500, 0], "b3": [700, 0]}
  }
}
```

One box or wire on each line, wires in their own list and positions at the end, so git shows a change of logic apart from a moved box.

### Example 2: a locked door with a key

The usual case needs no function. The door has the settings *locked* and *key: Iron key*. The creature stops at it unless the maker sets the door to break.

A function is for what this game does besides. Here the door also needs the corridor lamp to burn, and opening it wakes the creature. The door is locked without a key setting, and the function decides:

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

```
+-----------------+   +------------+ yes +----------------+ yes +--------+   +------+   +-----------+
| try_cellar_door |-->| Is taken?  |---->| Is lit?        |---->| Unlock |-->| Open |-->| Wake      |
| me: Cellar door |   | Iron key   |     | Corridor lamp  |     | me     |   | me   |   | Creature  |
+-----------------+   +------------+     +----------------+     +--------+   +------+   +-----------+
                            | no                 | no
                            v                    v
                      +------------+     +----------------+
                      | Say        |     | Say            |
                      | needs key  |     | too dark       |
                      +------------+     +----------------+
```

`say` shows a line of text. The words of the language are in `docs/design/objects.md`.

### How graph and script see the same things

- One table lists the events, actions and readings of each kind of object. It makes the boxes, the script's words, the editor's lists, the messages and the agent's help. Nothing is listed twice.
- An action from a graph and one from a script go through the same door in the engine. Rust code uses it too.
- Functions share one list of names in a level. Two with the same name are a mistake, shown on loading.
- A graph has a box "Run function", and a script runs a graph's function by its name.

### Which one is the truth

The file that holds the function. A script function lives in the `.rhai` file, a drawn one in the graph file. Neither is made from the other and neither turns into the other. This keeps ADR 0009: the graph is its own file and is not translated to code.

A one-way "copy this graph as script" can come later. It would make a new function and leave the graph alone. Script to graph is not offered, because free text does not always fit in boxes.

### Numbers, state, saving and replay

- **Numbers.** Rhai is built without floats. `1.5` is read as a [decimal number](https://rhai.rs/book/language/numbers.html) and is rounded to two decimals, as numbers in level files are, and becomes `Fx` when it enters the engine. This has to be proved first, with one hash on both systems.
- **No memory of its own.** A script keeps nothing between two events. `get("levers")` and `set("levers", 2)` use a table that belongs to the level, as in Amnesia. It takes whole numbers, numbers with two decimals, yes or no, text and object ids. The boxes Get and Set use the same table.
- **Waiting.** No script stops in the middle. `after` writes down the ticks that are left, the function, `me` and `who`. The Wait box writes down the box that comes next. So a save at any tick holds everything. A value from before a Wait box cannot be used after it unless it was set in the table. The editor says so.
- **Saved and hashed:** the table, the waiting calls and the used-up `once` lines. Never the script itself.
- **Order.** An event runs its functions in the next tick, in the order in which the events happened, then from top to bottom. Actions take effect at once, in the order written.
- **Replay.** A recording holds the player's inputs, and the functions run again. It also names the scripts and graphs by a fingerprint. If they changed, the replay says so. A session edited while it ran is marked from that tick on.
- **Not in the language:** clock, files, network, unseeded chance, `eval`. `dice` comes from the engine's seed.
- **The test** is Factorio's: save and load on every tick, then compare the hash.

### When something is wrong

| Mistake | What happens |
| --- | --- |
| Text that cannot be read | The game keeps running the last good version. File, line and reason in the panel |
| `run` names no function | The level opens, that line does nothing, and the closest name is suggested. Told on loading, not when the player steps in |
| `object("...")` names nothing, or two things | The same. Renaming an object in the editor also changes its name in the scripts. Graphs hold ids |
| An action the object does not have | Lists the ones it has |
| A mistake while running | The function stops at that line. What it did stays done. A test scenario fails. A player's game goes on and writes it to the log |
| A function that never ends | Stopped after a fixed number of operations, the same on every machine. Rhai gives no line for it, so the message names the function only |
| A waiting function that was deleted | Dropped, with a message |

### For an agent

- Reads and writes the script and graph files, and gets back the messages above with file and line.
- `describe_kind` gives the events, actions and readings with a short example.
- New tools: check without playing, list who runs a function, and show which functions ran in which tick.
- Proves its work with a scenario: walk into the area, expect the lamp out 1 tick later and the door shut 90 ticks after that, at 60 ticks a second.
- It may write a script where a person would draw. Both work side by side in one level.

### What comes first

| Version | Step |
| --- | --- |
| 0.18.0, with the ready-made objects | 1. Proof: Rhai without floats, decimals to `Fx`, one hash on both systems, its cost for each tick |
| | 2. The table of events, actions and readings |
| | 3. `on` in the level and kind files, with the checks on loading |
| | 4. Order in a tick, waiting calls, the level's table |
| | 5. The script runner with its limit |
| | 6. Reload while playing, and the messages |
| | 7. Saving, replay and the test on every tick |
| | 8. The When section, which writes the function from lists |
| | 9. Agent tools and the two examples as scenarios |
| 0.20.0, the first Blueprint | 10. The graph file and its checks |
| | 11. The graph runner, on the same table |
| | 12. Boxes and panel in the editor |
| | 13. Reload, and showing the running box |
| | 14. Agent tools for graphs, and the door scare as a graph |
| 0.21.0 | As the ROADMAP says: whole objects, functions, construction scripts, debugging, menus |

Levels work after step 9, without a graph editor. If graphs come late, nothing waits for them.

The cost is 14 steps. Steps 1, 5 and 6 are the ones that exist only for scripts. The graphs need the rest too, and it moves from 0.20.0 to 0.18.0.

If Felipe agrees, a new decision record is needed. ADR 0009 says "a script language comes after 1.0", and so do `engine-1.0-answers.md` and the ROADMAP. The rest of ADR 0009 stays.

### What becomes hard to change

- The names of events, actions and readings. Levels, graphs and scripts all use them.
- Rhai, once people have written scripts. Its version is pinned, because a new one can count operations differently. Version 2.0 will change some of its inside types.
- Functions that run by name, and `me` and `who`.
- "No waiting in the middle of a function". It could be allowed later, but never taken back.
- The graph file, from 1.0.0.

Easy to change: the look of the boxes, the panel, the agent's tools, the limit.

## Two other ways

**A. Only graphs are saved, with a script box inside them.** Every function is a graph, and a box can hold a few lines of Rhai. One place to look, and closest to the Unreal of today. It loses early levels, because nothing works before the graph editor does. Agents work in the form where they finished about half as many tasks. A long script inside a JSON file is hard to read in git.

**B. One function, two views.** The script is the truth, and the editor draws it as a graph and writes changes back. Anyone can open any function in either form. It loses Rhai, because we would have to write a small language of our own that always fits in boxes. Box positions have to be kept in step with text that others edit. It goes against ADR 0009 and costs the most. No engine that was looked at does it.

## Corrected while designing

Tried with Rhai 1.27.0 in a throwaway program on Windows, without floats and without the clock.

| Said before | Found |
| --- | --- |
| `object("Iron key").is("taken")` | `is` is a reserved word of Rhai and does not compile. Readings are written `.is_taken` |
| Built without a clock, a script cannot use time | `timestamp` is gone, but `sleep` stays and would freeze the game. The engine has to be built from chosen packages, which leaves `sleep` out and keeps the word free for the creature |
| A limit on operations stops everything | A text doubled in a loop asked for 12 GB before the limit was reached and ended the program. The length of texts needs its own limit |
| One limit, the same everywhere | Rhai's own limits on depth differ between debug and release builds. All of them have to be set |
| A mistake names file and line | Not when a limit stops the function |
| A decimal becomes `Fx` in the table | `Fx` cannot hold 0.1 exactly, so a value read back would differ from the one stored. The table keeps two decimals |
| `after` writes down the tick | The delay would run out while a note stops the world |
| `say` takes a key of the language files | There are no language files yet |

Whether Linux gives the same result was not tried. That is step 1 of the design.

## Not found

- How The Bunker's own maps use callbacks, and what its level scripts look like. The Trigger Area page is shared by the HPL3 games.
- Whether HPL3 ever learned to save a sleeping script.
- Epic's own post on Unreal 6. Its words are quoted from PC Gamer. Whether a visual form of Verse is coming is not known.
- A measurement of agents writing Rhai, or graphs kept as text.
- Speed of Rhai inside Tickora, and proof that it gives the same result on both systems. Its book promises neither. Step 1 answers both.
- Numbers from [script-bench-rs](https://github.com/khvzak/script-bench-rs): it publishes them as pictures, which were not read.
- Merge trouble with Unity's graphs: nothing found.
- Read only as search extracts, not opened: the Unreal, Unity, Source, O3DE, Factorio, Hazelight, Strela, Talenode, Luau, Rune and AngelScript pages. The HPL2 source, the Rhai book and CraftBench-UE were opened.

Searches: 31, two of them extended.

## The question for Felipe

When something happens in a level, like the player entering an area, the object runs a function you named. How should functions be made? Scripts are text; graphs are boxes and wires. Unreal 6 is dropping Blueprints, but designers miss them. Choosing the first also brings the script language forward, before 1.0.

1. **Scripts and graphs side by side (Recommended).** Each function is text or boxes, and both do the same things. Scripts come in 0.18.0, so levels work early and agents write well. Graphs follow in 0.20.0. Neither turns into the other.
2. **Graphs only, with script boxes inside.** Everything is in one place and feels like Unreal 5. Levels wait for the graph editor in 0.20.0, and agents make more mistakes in graphs.
3. **One function, two views.** Open any function as text or as boxes, and change either. The most comfortable, but the most work: we must write our own small language, and change a decision you accepted.
