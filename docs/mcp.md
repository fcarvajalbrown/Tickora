# The MCP server

Tickora's MCP server is a program that talks JSON-RPC over stdin and stdout. A client starts it, calls its tools and stops it by closing stdin. There are two binaries with the same commands: `tickora-mine-mcp` serves the coal mine and the two built-in hosts, `tickora-mcp` only the built-in ones. Both have the same 31 tools: 14 play, look at, listen to and save a running game, and 17 work on the files of a project. The scenario commands are in `docs/scenarios.md` and the screenshot arguments in `docs/screenshots.md`.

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

The tools that build levels (`tickora_open_project` to `tickora_level_picture`, and the four under "What happens in a level") work in two ways, and the agent calls them the same way in both.

- **No editor has the project open:** the server holds the project itself. Nothing reaches the disk before `tickora_save_project`.
- **The Tickora editor has it open:** the server finds `work/editor/link.json` in the project and passes every change on to the editor. The person sees it at once, both share one list of steps, and `tickora_save_project` saves through the editor. `tickora_undo` takes back the last step only when the agent made it; after a step of the person it answers with that step's name and changes nothing.

A result holds `editor` when there is something to say: `linked` is true while an editor holds the project, and `news` says in words when an editor joined, was closed, or stopped without closing.

- Changes the agent made before an editor opened go to that editor as one step, "Changes from before the editor opened". A part that no longer fits is named in `news`.
- After the editor was closed, the server opens the files on disk again.
- After the editor stopped without closing, the server keeps the levels as it last saw them, as unsaved changes. `tickora_save_project` writes them, and refuses when a person saved the same file after the server last looked.

The link is on `127.0.0.1` only and needs the secret word from `link.json`, which is new each time the editor opens a project. `docs/design/live-editing.md` says how it works and what its limits are.

## What happens in a level

| Tool | What it does |
| --- | --- |
| `tickora_set_event` | Says what is done when something happens to an object or the level: `{"id": "trigger-m4kd", "when": "entered", "once": true, "do": [{"object": "door-n7qe", "action": "shut"}, {"wait": 1.5}, {"object": "Lamp", "action": "put_out"}]}`. `{"only_if": {"object": "Lamp", "reads": "is_lit"}, "otherwise": [{"say": "Too dark."}]}` ends the steps there when it is not so, and `{"remember": "the bang"}` is asked for with `{"only_if": {"remembered": "the bang"}}`. `{"only_if": {"has": "fuse", "least": 2}}` asks what the player carries. It writes the function and the line under `on` as one step. The Details panel of the editor makes the same change through the same code, so both refuse the same things |
| `tickora_read_script`, `tickora_write_script` | The script of a level as text, or one function of it, for what is more than a list of steps |
| `tickora_check` | Every mistake in a level with file, line and object, and who runs each function |
| `tickora_read_material`, `tickora_set_material` | The materials of the project and every value one can hold; new ones, copies and changed values, each one step |

A function that is more than a list of steps is told without `do`, and `tickora_set_event` refuses to replace it. A new name for an object, by either tool or person, is followed in the script of its level in the same step.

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
- Real results from every tool, checked against the schemas the server lists.
- Malformed messages and arguments from a seeded generator, among them broken JSON, wrong types, extreme numbers, hostile paths and damaged session files. After each one the server must still answer a ping, and nothing may be written outside its folder.

`TICKORA_FUZZ_SEED=<number>` moves the generator to other seeds. A failure prints the seed, the case and the message that caused it.
