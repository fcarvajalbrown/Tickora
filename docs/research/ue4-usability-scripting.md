# Gameplay scripting, compared with Unreal Engine 4

Part 4 of 4 of the inventory "what would make Tickora as usable as Unreal Engine 4". It covers game logic, above all Blueprints. It builds on `docs/research/scripting-language.md`. Nothing here is decided, and what 1.0 includes is Felipe's choice.

**Short answer.** Keep hard logic in Rust. Add a small text file of event rules (when, if, do) for doors, scares and timed beats, in the style of Frictional's trigger areas and Source's entity connections. Draw it as a graph for people. A script language and a node editor can both be added on top later.

## Where Tickora stands

- **All game logic is Rust.** The starter's rules are one type, `Cellar`, with a `step` function (`templates/starter/src/cellar.rs`, 397 lines). The mine is the same (`crates/tickora-mine/src/sim.rs`). There is no script, rule file, trigger volume or event bus.
- **Some data is already outside the code.** The starter reads its map from `assets/layout.txt` (`templates/starter/src/layout.rs`), and its art and sounds from `assets/`. Tuning numbers are Rust constants (`templates/starter/src/tuning.rs`).
- **Useful parts exist.** `AreaBox::contains` in `crates/tickora-core/src/area.rs` is a fixed-point box test, used for exposure areas today. `tickora-play` has `Door`, `Spot`, `Prompt`, `Charge` and `Stalker`. Sounds and components have names.
- **The proof tools are strong.** Scenarios check fields, sounds and pictures at a tick (`docs/scenarios.md`), and any run can be replayed.
- **In progress: the branch in `work/trees/events`.** It adds `Timeline` (a clock over a list of ticks and cues), `Collapse` and `Hoist` to `tickora-play`, and the mine's roof falls, bell and lift. These are Rust building blocks, not a data-driven event system. The bell's cue list (`SUMMONS` in `sim/summons.rs`) is a constant table that could be data. Much of `sim/roof.rs` could not: it moves the monster aside and carries the player clear.

## Comparison

Size is the work for Tickora: S, M or L. "In progress" means the events branch. UE4 cells use Epic's current pages where the UE4 page was not opened.

| Item | UE4 | HPL | Tickora today | Gap | Size | Reuse | Needed for an agent-made horror game? |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Event logic | [Event graphs](https://dev.epicgames.com/documentation/en-us/unreal-engine/overview-of-blueprints-visual-scripting-in-unreal-engine) that answer input, overlaps, damage | [Level script in AngelScript](https://wiki.frictionalgames.com/page/HPL2/ScriptReference/Execution_Flow) with `OnStart`, `OnEnter`, `OnLeave` | Rust `step`, `templates/starter/src/cellar.rs` | No way to add a beat without compiling | M | Source and HPL designs, below | Yes. Scares and doors are most of what a level adds |
| Trigger areas | Collision components with overlap events | [Trigger areas](https://wiki.frictionalgames.com/page/HPL3/Areas/Trigger_Area) that name who triggers them and the function to call | Box test only, `crates/tickora-core/src/area.rs`; the games test tiles by hand | Named areas, enter, leave, inside | S | `AreaBox`, grid marks | Yes. The basic horror tool |
| Look-at triggers | Built by hand from traces (from memory) | [Look-at callback](https://wiki.frictionalgames.com/page/HPL3/Areas/Trigger_Area) with distance, line of sight, delay and auto remove | Missing for the player; the creature has `sees` in `crates/tickora-play/src/stalker.rs` | Player version | S | `Grid` line of sight | Yes. Scares often depend on what is seen |
| Interaction | Interfaces and input events | Interact callback, icon and range on the area | `Spot`, `choose`, `Prompt` in `crates/tickora-play/src/interact.rs` | Prompt text is a fixed Rust string, so a data file cannot supply it | S | Already there | Yes |
| Doors, locks, keys | Built per game | [`SetSwingDoorLocked`, `AddUseItemCallback`, `HasItem`](https://wiki.frictionalgames.com/page/HPL2/Engine_Scripts) | `crates/tickora-play/src/door.rs` opens only; the starter has its own that shuts; a locked gate exists only in a test, `crates/tickora-play/tests/night_garden.rs` | Shut, lock, key, more than one door. Doors that swing and lock in free-form rooms are part of the physics design | S on the tile map | Merge the two doors | Yes |
| Timers, sequences | [Timers and delegates](https://dev.epicgames.com/documentation/en-us/unreal-engine/coding-in-unreal-engine-blueprint-vs-cplusplus) | `AddTimer`; HPL3 has [step sequence helpers](https://frictionalgames.com/?p=1355) | In progress: `Timeline` | Cues come from Rust constants | S | `Timeline` | Yes |
| Trigger once | Do Once node (from memory) | A remove flag on callbacks | By hand, with a field per case | A standard "once" | S | Part of the rules | Yes |
| Wiring between objects | Event dispatchers, interfaces | Connections set in the editor or at run time | Missing | Object A tells object B, by name | S | [Source inputs and outputs](https://developer.valvesoftware.com/wiki/Inputs_and_Outputs) | Yes, inside the rules |
| Functions, macros | [Both](https://dev.epicgames.com/documentation/en-us/unreal-engine/overview-of-blueprints-visual-scripting-in-unreal-engine) | Script functions and classes | Rust functions | None for an agent; rules need a way to call Rust | S | Rust | Yes, as "call" |
| Reusable objects (Blueprint Class) | Components, variables and logic in one asset | Entities with script classes | ECS components; things are spawned in Rust, `crates/tickora-core/src/ecs/world.rs` | No object definition as data | M | Belongs with the level format | Useful. An agent can copy Rust until levels grow |
| Construction script | [Sets up an instance when it is created](https://dev.epicgames.com/documentation/en-us/unreal-engine/construction-script-in-unreal-engine), such as a fence that fits its gap | Not found | Missing; generators in `tools/` do similar work offline | Little | - | `tools/` | No. The agent runs a generator |
| Level-wide logic | One [Level Blueprint](https://dev.epicgames.com/documentation/en-us/unreal-engine/overview-of-blueprints-visual-scripting-in-unreal-engine) per level | One script with the map's name | One Rust type per game | One rule file per level | S | Part of the rules | Yes |
| Logic across levels | Not studied | [Modules](https://wiki.frictionalgames.com/page/HPL3/Scripting/User_Modules_Overview), always active and able to keep data | Rust | None | - | Rust | No. Rust serves |
| Saved script state | Not studied | HPL2 saves only [wrapped variables](https://wiki.frictionalgames.com/page/HPL2/Engine_Scripts); the later system [saves class members by itself](https://frictionalgames.com/?p=1017) | Saves are input logs replayed from the start, `crates/tickora-app/src/session.rs`; no save in the middle of a game | A state snapshot: every component, plus the map and the random number streams, must be read back | L, as in part 3 | Component fields | Yes, for games longer than the demo |
| Hot reload | Compile in the editor, [quicker than C++](https://dev.epicgames.com/documentation/en-us/unreal-engine/coding-in-unreal-engine-blueprint-vs-cplusplus) | [Script reloads in a few seconds with its state kept](https://frictionalgames.com/?p=1017) | Missing; rebuild, then restart the server | Reload rules without compiling | S with rules | Load and replay | Yes. It is the "make games fast" goal |
| Debugger | [Breakpoints, watches, execution trace](https://dev.epicgames.com/documentation/en-us/unreal-engine/blueprint-debugger-in-unreal-engine); [4.26 cannot step back](https://docs.unrealengine.com/4.26/ProgrammingAndScripting/Blueprints/BP_HowTo/Debugging) | Not found | Step, query and load a session up to any tick, `docs/scenarios.md` | A list of which rule ran, or why not | S | MCP tools | Yes. An agent needs the reason |
| Diff and merge | [Binary, with a diff tool](https://dev.epicgames.com/documentation/en-us/unreal-engine/coding-in-unreal-engine-blueprint-vs-cplusplus) | Script is text | Text | None, if new files stay text | - | git | Yes |
| Runaway protection | Not studied | Not found | Nothing to protect against yet | A limit on work per tick | S | Part of the design | Yes, if there is a script |
| Editor automation | [Python, editor only, not gameplay](https://dev.epicgames.com/documentation/en-us/unreal-engine/scripting-the-unreal-editor-using-python) | Not studied | MCP server, `crates/tickora-mcp/src/tools.rs`, and Python in `tools/` | None | - | Already there | Yes, done |
| Tests of logic | Functional tests in a level | Not found | Scenario files | Rule names in assertions | S | `docs/scenarios.md` | Yes. Tickora's best point |
| Node editor | The Blueprint editor | Level editor with fields, script beside it | Missing; `PRD.md` puts it outside v1 | All of it | L | `egui-snarl` | No for the agent, yes for people who do not code |

## What the others teach

### Blueprints

- **Why people like them.** Epic says they are [easier for people who do not program, and quicker to create, change and test](https://dev.epicgames.com/documentation/en-us/unreal-engine/coding-in-unreal-engine-blueprint-vs-cplusplus) than C++. They come with ready objects: components, movement, collision.
- **Why people dislike them.**
  - Files are binary. Epic's page says C++ is easier to diff and merge and that large C++ files are easier to change than large graphs. Users report that the [merge tool](https://forums.unrealengine.com/t/how-to-use-blueprint-merge-tool/346769) cannot settle each difference by itself, so they redo the edits by hand; one also sees the editor crash after a merge, without harm to the result.
  - They run on a virtual machine. One forum test in UE4 measured [about 4,950 ms against 180 ms for C++](https://forums.unrealengine.com/t/c-and-blueprints-speed-comparison/93065), and 300 ms when converted to C++. It is one small test. Epic says the difference is usually insignificant and advises against per-frame Tick.
- **Epic's own division of work** is C++ underneath and [Blueprints for game flow](https://docs.unrealengine.com/4.27/en-US/Resources/SampleGames/ARPG/BalancingBlueprintAndCPP). That fits Rust plus rules.

### Text beside Unreal

- **AngelScript.** Hazelight's plugin adds it to Unreal. [Split Fiction has over 1.7 million lines of it](https://angelscript.hazelight.se/project/development-status). A studio that already had Blueprints chose text at that scale.
- **Verse.** Its useful idea is [failure that undoes itself](https://verselang.github.io/book/08_failure/): if one step fails, the changes made in that context are taken back.

### HPL, the model

- Frictional wanted to [move as much gameplay code as possible into script](https://frictionalgames.com/?p=1017), because rebuilding C++ took about half a minute, and to reload it at any point.
- They then moved the wiring out of the script. In Amnesia a collision callback was code; in HPL3 [the trigger area holds who and what](https://frictionalgames.com/?p=1355), which their programmer calls tidier and easier to maintain.
- Timers with step counters became sequence helpers whose steps can be reordered.
- A limit to avoid: their script could [not be saved while it was sleeping](https://frictionalgames.com/?p=1017).

### Rules without a language

- **Quake** connects objects by name: a trigger's `target` [matches another entity's `targetname`](https://quakewiki.org/wiki/trigger_once), with an optional delay, and `trigger_once` removes itself.
- **Source** adds named events and actions, a delay and "fire once only". A warning from its wiki: a relay set to fire at the start [fires again on every loaded save](https://developer.valvesoftware.com/wiki/Logic_relay) unless marked once. "Already done" must be saved state.
- **Fortnite** moved from numbered channels to [binding one device's event to another's function](https://dev.epicgames.com/documentation/en-us/fortnite-creative/getting-started-with-direct-event-binding-in-fortnite-creative). **Dreams** used [gadgets joined by wires](https://en.wikipedia.org/wiki/Dreams_(video_game)).

### Visual scripting that did not hold

- **Godot removed VisualScript.** [0.5% of over 5,000 people polled](https://godotengine.org/article/godot-4-will-discontinue-visual-scripting) used it as their main language. Godot blames missing high-level parts, weak documentation and a text language that was easy enough. Nodes without ready horror pieces would repeat that.
- **Unity Visual Scripting** still exists. Users call it [slow](https://discussions.unity.com/t/performance-troubles-unity-visual-scripting-compared-with-unreal-blueprints-and-direct-c/883750), but that thread has no careful measurement.

## Agents: graphs against text

- **Closest evidence.** [CraftBench-UE](https://arxiv.org/abs/2609.23142) gave seven models the same ten gameplay tasks in C++ and in Blueprint. Through two sets of editor tools they finished 65.7% and 71.4% in C++, against 35.7% and 28.6% in Blueprint. With only files and a shell, C++ reached 64.3%.
- **Small graph edits went well.** On five simple graph and repair tasks agents finished 97.1%. They failed when several behaviours had to work together, and clean edits did not mean working gameplay.
- **Limits.** One attempt per task, and Blueprints are binary and reached through tools. It does not test graphs stored as text.
- **JSON nodes against code.** In [an audio study](https://arxiv.org/html/2409.00856v1) with one older model, code that builds the graph was right 38% of the time against 8% for JSON in one language, and 31% against 30% in the other. A study on [ladder diagrams](https://arxiv.org/abs/2502.16529) found small differences once models were trained for the task: 67.2% for code, 65.2% for JSON and XML.
- **How a graph is written matters.** [Google's study](https://arxiv.org/abs/2310.04560) moved accuracy by 4.8% to 61.8% by changing the text form. Listing each node with what it connects to did best on most tasks, [per its blog](https://research.google/blog/talk-like-a-graph-encoding-graphs-for-large-language-models/).
- **Bridges add risk.** A user reported that two read tools of Unreal's MCP server [changed the Blueprints they read](https://forums.unrealengine.com/t/unreal-mcp-read-graph-dsl-and-get-node-type-pins-silently-modify-blueprints-create-orphaned-events-and-remove-existing-nodes/2876706). Epic had not answered on that page.

My reading: give the agent short text where each rule holds its own links, no node ids or wires, and prove it with scenarios. No source compares rule files with Rust for agents, so Tickora should measure it.

## What can be reused

| Candidate | Verdict | Why |
| --- | --- | --- |
| Source and Quake wiring, HPL areas and sequences | Adapt the design | Proven in this genre. HPL2 is GPL (`PRD.md`), so copy the idea, not the code |
| A Rust crate that runs game logic graphs | None fits | [bevy_animation_graph](https://github.com/mbrea-c/bevy_animation_graph) is for animation, [node_engine](https://docs.rs/crate/node_engine/0.6.0) for shaders and geometry, [gantz](https://lib.rs/crates/gantz) is marked unstable. None of their pages offers fixed-point, hashed state |
| [Rhai](https://docs.rs/crate/rhai/latest) | Best script candidate | Pure Rust, MIT or Apache, [64-bit integers by default](https://rhai.rs/book/language/numbers.html), floats can be compiled out, [work limit per script](https://rhai.rs/book/safety/max-operations.html) (off by default), [reload by swapping the compiled script](https://rhai.rs/book/patterns/hot-reload.html) |
| [Luau through mlua](https://docs.rs/crate/mlua/latest/source/README.md) | Second | [Good sandbox](https://luau.org/sandbox) and a known language, but its README says it has "a huge amount of unsafe code", and numbers are doubles (`docs/research/scripting-language.md`) |
| AngelScript | No, though HPL uses it | The [Rust wrapper](https://docs.rs/crate/angelscript/0.1.1) is version 0.1.1 with 0% documented, over a C++ library |
| [WebAssembly, wasmtime](https://docs.wasmtime.dev/examples-deterministic-wasm-execution.html) | Later, for mods | The best documented determinism: fixed NaNs and a fuel limit. But the code is still compiled |
| [Rune](https://docs.rs/crate/rune/latest/source/README.md), [Koto](https://docs.rs/crate/koto/latest), [Steel](https://github.com/mattwparas/steel) | No | Rune has hot reload, but no work limit was found. Koto is at 0.16.1 and mixes integers and floats. No sandbox was found for Steel |
| [egui-snarl](https://docs.rs/crate/egui-snarl/latest) | Use, if there is an editor | Nodes and wires that serialise. 0.14.0 needs egui 0.38, and [egui-wgpu 0.38.1](https://docs.rs/crate/egui-wgpu/latest) needs wgpu 30, which Tickora uses. It asks for [Rust 1.95](https://crates.io/crates/egui-snarl/0.14.0); Tickora's minimum is 1.88 |
| [imgui-node-editor](https://docs.rs/crate/dear-node-editor/latest) | No | It has a Blueprint-style demo, but brings Dear ImGui and C++ |
| [mermaid-rs-renderer](https://docs.rs/crate/mermaid-rs-renderer/latest) | Use for pictures, as a tool only | MIT, draws flowcharts and state diagrams. Early: its page warns the output may differ. [flowmaid](https://docs.rs/crate/flowmaid/0.20.0) is GPL, so no |

## Three designs

The formats below are proposals; none of this exists. Names such as `brass_key`, `cellar_end` and `something_runs` are made up for the example. All three share these rules:

- Everything runs inside the tick, one thread, in file order. Numbers are integers: ticks, centimetres, percent. No clock and no floats. Chance comes only from a seeded stream.
- What has fired, what is waiting and every variable are hashed state.
- Names are checked when the file loads. An unknown door or sound stops loading, with the file and the rule named.

### Design A: event rules in a text file

Each rule has *when* (one event), *if* (conditions) and *do* (a list of actions, with waits). Rust supplies the events, conditions and actions. `call` runs a named Rust function for anything harder.

**A door that locks behind the player, and its key:**

```json
{
  "areas": { "cellar_end": { "from": [400, 200, 0], "to": [800, 600, 250] } },
  "rules": [
    {
      "name": "door locks behind the player",
      "when": { "inside": "cellar_end" },
      "if": [{ "door": "cellar_door", "is": "open" }, { "clear": "cellar_door" }],
      "once": true,
      "do": [
        { "shut": "cellar_door" },
        { "lock": "cellar_door" },
        { "sound": "door_close", "at": "cellar_door" },
        { "noise": 80, "at": "cellar_door" }
      ]
    },
    {
      "name": "brass key opens it",
      "when": { "use": "cellar_door" },
      "if": [{ "door": "cellar_door", "is": "locked" }, { "has": "brass_key" }],
      "do": [{ "unlock": "cellar_door" }, { "sound": "lamp", "at": "cellar_door" }]
    }
  ]
}
```

**A scare that triggers once:**

```json
{
  "name": "something runs past",
  "when": { "enter": "long_corridor" },
  "if": [{ "lamp": "on" }],
  "once": true,
  "do": [
    { "sound": "something_runs", "at": "far_end" },
    { "wait": 30 },
    { "lights": "corridor", "set": "off" },
    { "wait": 120 },
    { "lights": "corridor", "set": "on" }
  ]
}
```

- **Meaning.** `once` is used up when the actions run, not when a condition fails. The first rule says "inside" and not "enter", so it waits until nobody stands in the doorway. An event raised by an action is seen on the next tick, so two rules can never loop inside one tick.
- **The agent** edits the file, loads it, steps and runs a scenario. Each rule is an entity with a `rule` component (name, times fired, step, ticks left), so today's query and field assertions already work. The scare's proof uses an assertion that exists today:

```json
{ "at": 1200, "audio": [0, 1200], "sound": "something_runs", "starts": { "eq": 1 } }
```

- **A person** sees a drawn graph made from the file: event, conditions, actions. A trace says "tick 812: door locks behind the player, not run, doorway not clear". An editor can later read and write the same file.
- **Deterministic:** the file has no arithmetic or loops, and Rust does all the work.
- **Saves:** rule state is a few integers in components. Input-log sessions work as today if the rules are the same, so the session's text file should also record a hash of the rules. Unlike HPL's sleep, a wait is a number and can be saved in a future snapshot.
- **Hot reload:** load the new file, then replay the same inputs from the start to the same tick. The result is a true run of the new rules.
- **Cost:** M for the runtime, reader, checks, trace and tests; S for the drawing. No new dependency at run time, because `serde_json` is already used.
- **Risk:** the file grows into a bad programming language. The guard: no arithmetic, no loops, no nested logic; use `call`. Second risk: too few ready actions, which is Godot's lesson.

### Design B: level scripts, as HPL does

One Rhai file per level. The script registers callbacks; Rust owns the world. The door:

```rust
fn on_start() {
    on_inside("cellar_end", "lock_door");
    on_enter("long_corridor", "run_past");
}
fn lock_door() {
    if door_open("cellar_door") && doorway_clear("cellar_door") {
        shut("cellar_door");
        lock("cellar_door");
        sound_at("door_close", "cellar_door");
        remove_callback("lock_door");
    }
}
```

The scare:

```rust
fn run_past() {
    if !lamp_on() { return; }
    remove_callback("run_past");
    sound_at("something_runs", "far_end");
    after(30, "dark");
}
fn dark() { lights("corridor", false); after(120, "light"); }
fn light() { lights("corridor", true); }
```

- **The agent** writes code, which the studies above favour over JSON nodes. Rhai is a small language, and I found no measurement of agents writing it.
- **A person** reads code. No graph can be drawn reliably from free code.
- **Deterministic** if floats are compiled out, the script gets no clock, and the work limit is set. That the limit stops at the same point on every machine is my reading, to be tested.
- **Saves:** variables must live in an engine table, as in HPL2, and never in the script. Rhai [writes custom types as only their type name](https://rhai.rs/book/rust/serde.html), so handles must be plain names or numbers.
- **Hot reload:** swap the script, then replay as in design A.
- **Cost:** M to L, and one dependency for Felipe to approve. Every engine function needs a binding, a check and a document.
- **Risk:** game logic is split between two languages, and mistakes appear when a line runs, not when the file loads.

### Design C: a full node graph, as in Blueprints

Nodes and wires stored as text, run by a small interpreter, edited in a window. The door and the scare:

```
node a1 area_inside area=cellar_end
node a2 branch if=door_open:cellar_door,clear:cellar_door
node a3 once
node a4 door_shut door=cellar_door
node a5 door_lock door=cellar_door
wire a1.then a2.in
wire a2.true a3.in
wire a3.then a4.in
wire a4.then a5.in

node b1 area_enter area=long_corridor
node b2 branch if=lamp_on
node b3 once
node b4 sound name=something_runs at=far_end
node b5 wait ticks=30
node b6 lights set=corridor to=off
wire b1.then b2.in
wire b2.true b3.in
wire b3.then b4.in
wire b4.then b5.in
wire b5.then b6.in
```

- **The agent** must keep ids and wires consistent. This is the form the evidence supports least.
- **A person** gets what Blueprint users know: drag, connect, watch it run.
- **Deterministic** with a fixed visiting order and a step limit. **Saves** need the position in every waiting graph. **Hot reload** is as in design A.
- **Cost:** L. Interpreter, node library, editor window, undo, layout, search and debugger, plus egui.
- **Risk:** the largest cost for the user Tickora serves second. Node positions make noisy diffs unless kept in a separate file.

### Side by side

| | A: rules | B: Rhai | C: nodes |
| --- | --- | --- | --- |
| Closest to | Source, HPL3 areas | HPL level scripts | Blueprints |
| Agent edits it | Short text, names checked at load | Code, checked late | Ids and wires |
| Person without code | Drawing, then an editor | No | Yes |
| Can express | Level events; the rest calls Rust | Almost anything | Almost anything |
| New dependency | None at run time | Rhai | egui, egui-snarl |
| Size | M | M to L | L |

## Recommendation

**Design A, with Rust for everything harder.**

- It follows where HPL3 went: wiring in data, logic in code.
- It covers the usual horror beats: areas, doors, keys, sounds, lights, waits, once.
- It brings the main gain of scripting, changing a level without compiling, and keeps replay and hashes simple.
- It closes no door. The same events and actions can later serve Rhai or a node editor.

It does not give the full freedom of Blueprints. If Felipe wants people who do not code to invent new mechanics, only C gives that.

**Check before going further:** build the starter's door and one scare both ways, in rules and in Rust. Have an agent make the same five changes in each, and count time, failed runs and lines changed. If rules do not win, stop there.

## Decisions for Felipe, in order

1. **Which design?**
   - **Rules file, design A (recommended):** least work, best fit for agents and replay.
   - Level scripts in Rhai, design B: more freedom, a second language.
   - Node graph, design C: closest to Blueprints, by far the most work.
   - Rust only: no work, and every scare needs a compile.
2. **How much may a rule do?**
   - **Conditions, flags, counters, waits and `call` (recommended):** enough for level events, and it stays readable.
   - No flags or counters: simpler, but "after the third knock" needs Rust.
   - Arithmetic and loops: it becomes a language, and then Rhai is better.
3. **Which file format?**
   - **JSON (recommended):** scenarios already use it, agents know it and no parser is needed.
   - Our own short syntax: nicer to read, but a parser and error messages to maintain.
   - TOML or RON: a new dependency for a small gain.
4. **What does a reload do to the run in progress?**
   - **Replay the same inputs from the start with the new rules (recommended):** always a true run. The wait grows with the length of the session, and was not measured.
   - Swap in place and keep state, as HPL does: instant, but the run can no longer be replayed or proved.
   - Offer both, with swapped runs marked as not provable: a good second step.
5. **What happens to a saved session when the rules have changed?**
   - **Record a hash of the rules and warn (recommended):** small, and it explains a different ending.
   - Refuse to load: safe, but old sessions are lost.
   - Store the rules inside the session: always replays, but the file grows and hides old rules.
6. **What does a person see first?**
   - **A drawn graph and the trace (recommended):** cheap, and it shows whether people need an editor.
   - A live view in the game window, with running rules lit up: better for demos, more work.
   - A node editor at once: needs egui and reverses the PRD's non-goal.
7. **Which game uses it first?**
   - **The starter template (recommended):** small, and every new game begins there.
   - The coal mine: better showcase, but it moves the replay hashes of finished work.
   - Both at once: more risk for no extra knowledge.
8. **When does it start?**
   - **After the events branch is merged (recommended):** `Timeline` is one of its parts, and the two would touch the same code.
   - Now, beside it: sooner, with conflicts.
   - After physics: areas and doors would then use the final collision, but the wait is long.
9. **When would a script language be added?**
   - **When a real game needs logic that must reload and rules cannot say it (recommended):** then Rhai is the first to test.
   - Together with the rules: two new systems to prove at once.
   - Never: simplest, but it limits people who mod games.

## Not verified

- Pages that refused to open: Valve's wiki and Epic's blog post on diffing assets. What is said about Source comes from search results that quote the wiki.
- How Dreams names its logic parts, Unity's current plan for Visual Scripting, and whether Verse will replace Blueprints. No official source was found.
- Cells marked "from memory", "not found" or "not studied".
- Rhai's build without floats, its speed, and the same result on Windows and Linux. Nothing was built or run for this document.
- Frictional's private design of The Bunker's scripts. Only public pages were read, and `research-private/` was not in this checkout.
