# tickora-link

The link between an open Tickora editor and the `-mcp` program of an agent, so both change one project and share one list of steps. The plan is in `docs/design/live-editing.md`.

- The editor calls `Listener::open` with the project's folder. That listens on `127.0.0.1` at a port the system picks and writes the port and a secret word to `work/editor/link.json`. Each frame the editor takes what was asked with `Listener::take` and answers it with `answer`, which makes the change in anything that is `Shared`.
- The agent's program calls `Client::find` with the same folder before each tool call. It asks for the `state`, and sends changes with `run`, `undo`, `redo` and `save`.
- A step made over the link is the agent's. The agent takes back the last step only when it made it.

- `Client::ask_the_person` puts a question in the editor: may this file be deleted, may these settings change. `Questions` keeps them until the person has answered, and the editor does what was agreed.
- `Client::play` presses Play and Stop in the editor.

A link carries these and commands on levels and texts, and nothing else. Before the secret is right the editor sends nothing and closes.
