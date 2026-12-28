# Live editing: a person and an agent in one level

Status: design, with the state of the build at the end of this page. It carries out step 16 of `docs/design/editor.md` and changes it in the places named under "What changes in the editor design".

Words used: the *editor* is the Tickora editor's window, the *server* is the `-mcp` program an agent starts (`tickora-mcp` or a game's own), the *link* is the connection between the two, a *step* is one entry of the undo list, the *truth* is the one copy of a project that every change is made in.

## What Felipe asked

From `docs/research/engine-1.0-answers.md`: "The agent's changes appear live, and one undo list covers person and agent", "An agent undoes only its own last step", and the agent "can do everything a person can in the open editor, except that deleting files and changing project settings asks the person first".

## The short answer

- **The open editor holds the truth.** While an editor has a project open, every change of the agent is made inside the editor, in the same list of steps as the person's. With no editor open the server works alone on the files, as it does today.
- **The server passes on commands, not files.** It keeps reading arguments and drawing pictures itself, from a copy of the levels that it fetches from the editor before each call.
- **They meet through one small file,** `work/editor/link.json` in the project, which holds a port on `127.0.0.1` and a secret word.
- **Nothing new is invented for order or conflicts.** The editor makes changes one after another in the order they arrive. The last change to a setting wins, and every step remembers the value it replaced.
- **One list, and the agent takes back only its own last step.** The person takes back anything.
- **When one side goes away the other keeps working.** The server keeps its copy when the editor dies, and gives it back to the next editor.

## How others do it

Looked up before designing. Sources are linked; what a source did not say is marked.

| Who | Who holds the truth | How the two talk | Undo | Security | What we take |
| --- | --- | --- | --- | --- | --- |
| Unreal's Multi-User Editing ([overview](https://dev.epicgames.com/documentation/unreal-engine/multi-user-editing-overview-for-unreal-engine)) | A server holds a session; each editor keeps its own copy and receives transactions | Network messages between PCs | Not said in the pages found. A history lists every transaction and who made it | Same project name and engine version are checked | One ordered list of named changes with their author, shown to the person. Its locks on assets are for many people on many PCs; two authors on one PC do not need them |
| Unreal's own MCP plugin ([page](https://dev.epicgames.com/documentation/unreal-engine/unreal-mcp-in-unreal-editor)) | The editor: the server "runs inside the editor process" | HTTP on `127.0.0.1:8000` | Not said | "no authentication layer"; "any local process or any browser page served from an allowed origin can call the editor's tools" | The editor as the owner. Not its transport: it works only while the editor is open, and has no secret |
| Blender MCP bridges ([one of several](https://github.com/ahujasid/blender-mcp)) | Blender | An add-on listens on `localhost:9876`; a separate server passes JSON on. Commands run on Blender's main thread | Not said | The port is open to any local program, and the add-on runs code it is sent | Two programs with a relay between them, and changes made on the owner's main thread. Not a fixed port, not running code |
| Unity MCP bridges ([one](https://github.com/CyberSys/unity-mcp-bridge)) | Unity | A local TCP port between a server and an editor package | Not found | Not found | The same shape again |
| Godot MCP bridges ([one](https://github.com/tomyud1/godot-mcp)) | Godot | WebSocket on a port from a small range, which is scanned | One says all changes go through Godot's undo | Two sessions can drive one editor by default | Changes go through the editor's own undo |
| Figma ([how its multiplayer works](https://madebyevan.com/figma/how-figmas-multiplayer-technology-works/)) | "the server is the ultimate authority" | WebSocket | Each person undoes their own changes; "an undo operation modifies redo history at the time of the undo" | not relevant here | Last value wins for one property; changes to different properties never clash; ids made by the client so nobody waits. After a lost connection the client fetches a fresh copy and puts its own unsent changes on top, which is what our server does when an editor appears |
| Research on undo for several authors ([Prakash and Knister](https://web.eecs.umich.edu/~aprakash/papers/undo-tochi94.pdf), [undo for registers](https://arxiv.org/html/2404.11308v1)) | | | Two kinds: *global* undo takes back the last change by anyone, *local* undo only one's own. Most tools for many people chose local, because nobody can watch everything the others do | | Felipe chose global for the person and a narrow local one for the agent. With two authors at one screen the person does see what the agent does, so global is right for the person |
| HPL2, Frictional's public editor ([`EdActionHandler.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/NewEditors/Common/EdActionHandler.cpp), [`EdWorld.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/tools/NewEditors/Common/EdWorld.cpp)) | One program | Nothing | Two lists, done and undone, 50 steps; a new action empties the undone list. No author | Nothing | Our list already works this way. `SaveToFile` writes over the file without looking whether it changed on disk, and there is no backup, so there is nothing to port for files or for two authors |

**Decision: write our own, small.** Every bridge above is a relay to the owner over a local port, which is a few hundred lines; none of them can be used here, because each drives its own editor, and none has one undo list for two authors. Unreal's multi-user system solves a larger problem (many PCs, locks, a session server) and is not public code we could port. HPL2 has no second author and no check of files. What Tickora already has makes the rest short: every change is a command made of data, with an id for each object, so a command can be sent as text and checked where it arrives.

### Local connections in Rust

| Way | For | Against |
| --- | --- | --- |
| TCP on `127.0.0.1` with a secret word, from the standard library | No new crate; the same code on Windows and Linux; easy to test | Any program of this PC can reach the port, so the secret is what keeps others out |
| Named pipes on Windows and Unix sockets on Linux, through [`interprocess`](https://docs.rs/interprocess) | No port at all; a web page cannot open one; the system checks who may connect | A new crate. Windows gives [everyone read access to a pipe by default](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights), so a secret is still wanted. Two code paths, and the Linux one cannot be tried on this PC while WSL is off |
| The same by hand with `miow` (already built, through the terminal) and the standard library | No new crate | Two code paths written by us; our workspace forbids `unsafe`, which pipe settings would need |
| The MCP server inside the editor, over HTTP, as Unreal's | One program | Works only while the editor is open; an HTTP port is what web pages attack ([advice for MCP servers](https://labs.cloudsecurityalliance.org/research/csa-research-note-mcp-transport-trust-gap-20261109-csa-style/)); every agent would have to be set up for HTTP |

**Taken: TCP on `127.0.0.1` with a secret word.** It is an open decision for Felipe, see the end.

## Who holds the truth

```
agent  <-- stdio, MCP -->  server (-mcp)  <-- link, 127.0.0.1 -->  editor
                           copy of the levels                      the project and its list of steps
```

- **Editor open:** the editor's project is the truth. The server holds a copy for reading: it asks the editor for the levels before each tool call, and gets them only when something changed since the last time. It reads arguments, makes new ids and draws pictures from that copy, as it does today from its own project. Changes go to the editor as commands.
- **No editor:** the server's own project is the truth, as today.
- **Never both.** The server looks for `link.json` before every tool call, so the moment an editor opens the project the server hands over (see "When one side goes away").

The editor needs no part of `tickora-mcp`. Both use a new crate, `tickora-link`, which knows `tickora-project` and nothing of egui or MCP.

## How they find each other and talk

1. When the editor opens a project it listens on `127.0.0.1` at a port the system picks, makes a secret word of 32 random bytes, and writes both to `work/editor/link.json` with its process number. It also puts a `.gitignore` in `work/editor/`, so git ignores the file in every project.
2. Before each tool call the server looks for that file. If it is there, it connects and sends one line with the link's version and the secret. The editor answers yes or closes.
3. After that the server asks and the editor answers, one line of JSON each way, never the other way round:

| The server asks | The editor answers |
| --- | --- |
| `state`, with the number of the copy it has | "the same", or every level, script and graph as text; always the unsaved files, how many steps can be undone and redone, and the number of this copy |
| `run`: a name and a list of commands | the step that was made, or why nothing was changed |
| `undo`, `redo` | the step taken back or done again, or why not |
| `save` | the files written, or why none |
| `person`: a file to delete, settings to change or a level to play in its own window, and the number of an earlier question | yes, no, or that it waits and under which number |
| `play`: start, stop or look. A start is answered before the game begins, because that can take longer than a link waits; the server then looks until it runs | whether a game runs, in which level, for how many ticks, and where it is kept |

A level travels as the same text that is saved to disk, and a command as JSON with the same words as a level file (`crates/tickora-project/src/wire.rs`). So the link carries nothing that the level format does not already define.

The editor reads the link on its own thread and makes the change on its main thread at the start of the next frame, which that thread asks for. A change is therefore never made in the middle of a drag's own command or of a save.

## Order and conflicts

- **One order.** The editor makes changes one at a time, in the order they reach its main thread. That order is the list of steps.
- **Every command is checked where it is made,** against the project as it is at that moment, not as the server last saw it. One that no longer fits (the object was deleted, the id is taken) changes nothing, and the agent gets the reason and can look again.
- **The last change to a setting wins,** and a step stores the value it replaced at the moment it ran. So if the agent moves a lamp while the person drags it, the person's drag lands on top when the button is released, and undoing the drag brings back the agent's place.
- **Changes to different objects, or different settings of one object, never clash.**
- **Ids are made by the server** from its copy. If the same id was made on both sides in the same moment, which needs the same four random letters, the command is refused and the agent has to place the object again.
- **A whole tool call is one step,** as today: if one part is refused, nothing changes.
- **Saving** is done by the editor, for both. The file on disk then matches what the editor knows, so the editor no longer meets "another program changed" because of its own agent.
- **A file changed by yet another program** (a text editor, git) becomes a step "From outside", and the person is asked when the same setting also has an unsaved change ([editor.md](editor.md#files-from-outside-and-backups)). An agent that saves before the editor has seen such a change is still refused, and nothing is overwritten.

## Undo across two authors

- One list, as today: `Project` already stores the author of each step.
- **The person** undoes and redoes whatever is next, whoever made it.
- **The agent** undoes the last step only if the agent made it, and redoes the next undone step only if it is its own and takes no file away. Otherwise the tool answers with the name of the step in the way and changes nothing. The check moves from the server into `tickora-link`, so the editor decides.
- If the person has worked since, the agent cannot undo. It can still put things right with a new step (move the object back, delete it), which the person can undo like any other.
- A new step by either author drops the undone steps of both, as in HPL2 and as today.

## When one side goes away

| What happens | The other side | What is lost |
| --- | --- | --- |
| The server ends or crashes | The editor closes that connection. Every step the agent made stays in the list | Nothing |
| The agent's call arrives while the editor is busy for more than 8 seconds (a game stuck in a tick, a system dialog) | The editor drops the request unmade, and the agent is told that nothing was changed. A request the editor already took is never called unmade: after 10 seconds the server says it may or may not have been made | Nothing |
| The connection breaks in the middle of a call | The server tells the agent that the step may or may not have been made. When the same editor still answers, it links again at once | Nothing; the agent must look |
| The person closes the editor and saves | `link.json` is removed. The server finds no editor, opens the project from disk and goes on alone | Nothing |
| The person closes the editor and chooses not to save | The same. The agent is told that the editor closed and that it now works from the files on disk | What the person chose to drop, the agent's unsaved steps among them. They share one document, and the question at closing counts them |
| The editor crashes | `link.json` is still there but nobody answers. The server keeps its copy of the levels as its own project: everything either author had done up to the agent's last call is in it, unsaved. A file that was deleted or moved in the editor and had not left the disk is in it again, so an agreed deletion is asked anew. The agent can save it, unless a person saved the same file after the agent's last call: then saving is refused and the file stays | The undo list, and what the person did after the agent's last call |
| An editor opens the project while the server has unsaved changes of its own (from working alone, or kept after a crash) | The server compares its levels with the files on disk and sends the difference as one step, "Changes from before the editor opened". Parts that no longer fit are refused and reported | Nothing |
| The editor went away and another opened before the agent's next call | The server cannot tell a crash from a closing here. It takes it for a closing, opens the files and links to the new editor | After a crash, the copy of the unsaved levels |
| Another program, or the agent itself, writes a level, a script or an asset while the editor is open | The editor reads it again. A changed level or script is one step "From outside" in the shared list, so the agent cannot undo its own step before it | Nothing |
| A second editor opens the same project | It finds a live link, does not listen, and says so in the status bar | Nothing; the agent stays with the first |

A crash of the editor loses at most the last 10 seconds of either author: unsaved work is copied to `work/editor/backups/` and offered when the editor opens again. The list of steps is lost. A journal of steps on disk would keep that too; it is build step 7 below.

## What the person sees

- **The change itself, at once,** in the 3D view, the Outliner and Details, because the agent's step runs through the same `run` as the person's.
- **The status bar names the author:** "Agent: Place point_light-k3f9". The same line offers *Show*, which selects what the step touched and flies to it, and reminds that Ctrl+Z takes it back.
- **The undo button and the History menu say whose step is next:** "Undo Agent: Place point_light-k3f9".
- **A small mark in the status bar** says that an agent is linked.
- The editor never changes the person's level, selection or camera by itself because of the agent. A step in another level is named with its file; *Show* opens that level.
- An object the person has selected can be deleted by the agent. The selection then holds nothing, as after an undo.

## Questions to the person

Deleting a file and changing `tickora.json` ask the person first (Felipe's answer). The editor shows the question in a window, and the tool answers yes, no, or "still waiting" with a number to ask again; with no editor open both are refused.

- **The editor does it, not the server.** The link carries the question. On a yes the editor makes the change itself, from the project as it is at that moment, so no answer can be made up on the way.
- **The editor holds the rule.** A list of commands from an agent that deletes or moves a level, or takes away a script, graph, material, item or meter that is there, is refused as a whole, whatever program sent it. The server without an editor refuses the same. Making a level where one is already was refused before. An agent still takes back its own new file with undo. It may also empty a file by editing it, such as a script without text or a level without objects: the file stays, and undo brings the contents back.
- **A deleted file is a step.** It is the agent's, both can undo it, and saving takes the file from the disk. Saving still refuses to delete a file that nobody agreed to.
- **A setting is no step.** The list of steps holds levels and texts, not `tickora.json`. The window says that undo does not take it back.
- **Play in its own window is asked too.** A window on the person's screen is another matter than Play in the 3D view, which starts without a question. After the yes the editor starts the game with `--in-background`: the window is not active, and not full screen at first. An open choice, in `notes/overnight-decisions.md`.
- **One window at a time,** never during a drag, and never over another question of the editor. The game in the view waits behind it.
- **A no holds for two minutes,** in which the same is refused without a window. The time is an open choice, in `notes/overnight-decisions.md`.
- **A new file that is taken back goes with the next save,** as a script did before. It stays when a person saved work into what the agent made, so undo is no way round the question; then `tickora_delete_file` can ask for a file that is only on the disk.
- **A yes belongs to one question.** Asking for the same file again shows the window again. An agreed deletion that was undone needs a new question: `tickora_redo` refuses it and names `tickora_delete_file`, and saving no longer takes the file away. The person's own redo does the deletion again. Files that another program took away are steps "From outside" and a backup is brought back as a step of the person, so the agent does neither again.

## Security of the link

Wanted: only this computer, only this user, no way in for a web page.

- **Only this computer:** the editor binds `127.0.0.1` and nothing else.
- **No way in for a web page:** the link is not HTTP, and the first line must hold the secret, 32 random bytes from the system. A page can send bytes to a local port, but cannot read `link.json`, and learns nothing: before the secret is right the editor sends nothing back and closes. The first line may be at most 4,096 bytes and must arrive within 2 seconds. The secret is compared without stopping at the first wrong letter. At most 8 links are open at once.
- **Only this user:** on Linux `link.json` is made readable by its owner alone. On Windows it has the rights of the project's folder, so another account of the same PC that may read the project could read the secret; see the open decisions.
- **What a link can do at most:** make commands on levels and scripts of the open project, undo its own last step, ask the editor to save, ask the person a question, and press Play and Stop; Play in its own window only after a yes, and deleting more than 50 objects only as the person chose in *Preferences*. It cannot run another program, name a file that is not a level, script, graph, material, item or meter, or reach another project. Every command goes through the same checks as a click.
- The secret is new each time the editor opens a project, and the file is removed when the editor closes.

## Limits

- A level is sent whole whenever it changed. Measured earlier for 10,000 objects: 2.6 MB and about 0.1 s to write and 0.15 s to read. If that is felt, send only the objects a step changed.
- The agent's change waits for the editor's next frame. A minimised window might not draw frames on every system; this has not been tried in a real window.
- A game that plays in the 3D view takes the agent's changes as it does the person's ([editor-events.md](editor-events.md#while-the-game-plays)).
- Kinds of a project are read from its `kinds/` folder by both programs. A kind that only a game's Rust code adds is known to the game's own editor and its own `-mcp` program, not to the plain `tickora-mcp`.
- Two agents can link at once; each undoes only when the last step is an agent's, so one agent can take back the other's step. Telling agents apart is not built.

- When the editor opens a project whose `link.json` was left by a crash, its window waits up to half a second for an answer, and up to 2.5 seconds when another program now has that port.

## What changes in the editor design

- Step 16 said the server "passes its calls on". It passes on commands and keeps its own copy for reading, so the editor does not need `tickora-mcp`.
- The question to the person is a step of its own, build step 6.

## Challenged once, as a hostile reviewer

| Attack | Finding | Mended |
| --- | --- | --- |
| "The agent sees an old copy and overwrites the person's newer work" | A `run` built from an old copy could set a value the person just changed | Commands are small (one setting, one object), are checked on arrival, and the replaced value is stored, so the person's Ctrl+Z brings their value back. The server fetches the state before every call, so the copy is at most one call old |
| "The reply is lost and the agent repeats the step" | A repeated place would make two objects | The id is made by the server, so a repeated `run` with the same id is refused as "already in this level". The server never repeats by itself; it tells the agent to look |
| "A stale `link.json` after a crash points to a port that another program now owns" | The server would send the secret to a stranger | The secret is useless without the editor that made it; the stranger cannot answer the first line in the link's form, and the server then treats the editor as gone |
| "Keeping the copy after a crash brings back work the person threw away" | True if a clean close could not be told from a crash | A clean close removes `link.json`; only a file left behind with nobody answering counts as a crash |
| "The server's copy after a crash holds the person's unsaved work, and the agent may save it without the person" | True | Accepted and said to the agent in the tool's answer; it is the person's work, saved to the person's files, and the alternative is losing it. The next editor shows the difference as one step that Ctrl+Z takes back |
| "A web page floods the port" | Eight half-open links could keep the agent out | Links without a right first line are closed after 2 seconds and do not count once closed; the port is new at each start |
| "The agent undoes the person's work by making it and undoing it" | It can only undo a step that it made itself and that is the last one | Nothing to mend |
| "The editor's frame never comes, so the agent hangs" | True while a system dialog blocks the main thread | The 8 and 10 second limits above; the request is dropped unmade and the agent is told |
| "Two programs write `link.json`" | A second editor would cut the first one's link | The second editor tries the link it finds first and does not listen when it is alive |

## Tests

All without a window.

- `tickora-project`: every command written as text and read back is the same command, for 2,000 random commands from a seed; the difference between two random levels, run on the first, gives the bytes of the second.
- `tickora-link`: over a real port, in one test program with two threads: a wrong secret, a first line that is too long, HTTP and silence are all closed without an answer; `run` makes a step by the agent; the agent's undo is refused after a person's step and allowed after its own; a second `run` with a deleted object is refused and changes nothing; the state is "the same" until something changes.
- `tickora-mcp`, two processes (the built server and a listener in the test): place, set, list, undo and save go through the link; killing the listener and leaving `link.json` keeps the copy; removing it reopens from disk; a listener that appears while the server has unsaved changes receives them as one step.
- `tickora-editor`, with its own editor without a window (`Screenless`): a linked client places an object and the Outliner lists it and Details shows it; the test moves it as the person and the client reads the new place; Ctrl+Z removes the agent's object; the client's undo is refused after the person's step; the status bar names the agent; dropping the client leaves the editor's list as it was; closing the editor removes `link.json`.
- Pictures: `work/live/1-before.png`, `2-agent-placed.png`, `3-undone.png`, written by the first test of `crates/tickora-editor/tests/linked.rs` each time it runs.

## Build steps

| # | Step | Done when |
| --- | --- | --- |
| 1 | Commands as text, and the difference between two levels, in `tickora-project` | The two tests of `tickora-project` above |
| 2 | `tickora-link`: the file, the secret, listener and client, the answers, the undo rule | The tests of `tickora-link` above |
| 3 | The editor listens, makes the agent's steps, names the author, removes the file at closing | The tests of `tickora-editor` above |
| 4 | The server links: copy, passing on, falling back, handing over | The tests of `tickora-mcp` above |
| 5 | Pictures, and both programs really started: the built editor with `--picture` cannot hold a link, so a test starts a built server against the editor's harness | The three pictures, looked at |
| 6 | Questions to the person for deleting files and project settings | A tool that deletes a level waits for the answer |
| 7 | A journal of steps on disk, so a crash of the editor loses nothing of either author | A killed editor brings every step back when it opens again |
| 8 | Files changed by another program become a step (step 18 of the editor design), using the difference of step 1 | A level edited as text while the editor is open shows as one step |

## State of the build

Steps 1 to 4 are built, and their tests pass on Windows and Linux. Step 6 is built.

| Build step | Code | Tests written |
| --- | --- | --- |
| 1 | `crates/tickora-project/src/wire.rs`, `difference.rs`, `Json::compact`, `ProjectFolder::changes` | `tests/commands.rs` (last test), `tests/difference.rs` |
| 2 | `crates/tickora-link` | `tests/link.rs`, eight tests |
| 3 | `crates/tickora-editor/src/linked.rs`, `Shared` for `OpenProject` in `open.rs`, the status bar and `listen` in `app.rs`, names of steps in `orders.rs` | `tests/linked.rs`, four tests; the first writes the three pictures to `work/live/` |
| 4 | `crates/tickora-mcp/src/desk.rs`, `editing.rs` | `tests/linked.rs`, seven tests with the built server and a stand-in editor |
| 5, in part | The built server of the starter against the editor's own harness: item, meter, placing, Play, deleting. No pictures yet | `templates/starter/tests/agent.rs` |
| Levels, copies and Play in its own window | `new_level.rs` and `copies.rs` of `tickora-project`, used by the menus of the editor and by `editing.rs` of `tickora-mcp`; `apart.rs` and `linked.rs` of the editor | `crates/tickora-mcp/tests/editing.rs` and `linked.rs`, `crates/tickora-editor/tests/apart.rs`, `templates/starter/tests/agent.rs` |
| One change to several objects | `several.rs` of `tickora-mcp`; the turning in `turning.rs` of `tickora-level`, shared with the rings of the editor | `crates/tickora-mcp/tests/editing.rs`, `templates/starter/tests/agent.rs` |
| 6 | `crates/tickora-link/src/questions.rs`, `playing.rs`; `linked.rs` and `open.rs` of the editor; `deletion.rs` and `folder.rs` of `tickora-project`; `projects.rs` of `tickora-mcp` | `crates/tickora-editor/tests/asking.rs`, three of `crates/tickora-mcp/tests/linked.rs`, two of `crates/tickora-project/tests/folder.rs` |
| 7 | Not started. Unsaved work comes back as one step, not step by step | |
| 8 | `outside.rs` and `both.rs` in `tickora-project`, `outside.rs` in `tickora-editor` | `tests/outside.rs` in the first, `tests/backups.rs` in the second |

Also not confirmed: why `.mcp.json` did not connect. What is known without building: it ran `cargo run -q --release -p tickora-mine-mcp`, the default toolchain of this PC is `stable-x86_64-pc-windows-msvc`, and its linker lives on drive D:, which is not connected (`notes/overnight-decisions.md`, "Drive D: is not connected"); every build here goes through `tools/build/gnu-env.sh`. So that command most likely fails at the first link and the client sees the connection close. `.mcp.json` now starts a built copy through `tools/mcp/start.py`, and `tools/mcp/hold_talk.py` holds a whole talk with it (`docs/mcp.md`).

### Next step

In `work/trees/live`, with the cargo line of the task (`CARGO_TARGET_DIR=C:/Projects/Tickora/target/live`, through `tools/build/gnu-env.sh`):

1. Look at `work/live/1-before.png`, `2-agent-placed.png` and `3-undone.png`.
2. Confirm the cause of `.mcp.json`: run `cargo run -q --release -p tickora-mine-mcp < /dev/null` without the wrapper and read the error. Then `bash tools/build/gnu-env.sh python tools/mcp/install.py`, start `work/mcp/tickora-mine-mcp` from the repository's folder the way a client does, send `initialize`, and see that it answers. Update `docs/mcp.md`, whose step 4 still shows an absolute path.
3. Build step 5.
