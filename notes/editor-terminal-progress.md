# Terminal panel of the editor: progress

Step 17 of `docs/design/editor.md`. Branch `overnight/editor-terminal`.

## Built

Everything in `crates/tickora-editor/src/terminal/`; what it does for a user is in the crate's `README.md`, the choices in `notes/overnight-decisions.md` under "Terminal panel of the editor".

## Faults found on the way

- The library lost a wake-up on Windows, and long output stood still. Repaired in our copy, `third_party/alacritty_terminal`.
- A process started by a parent that ignores Ctrl+C ignores it too, and so does every shell the editor opens then. `tools/build/with_ctrl_c.py` runs a command without that, and `ctrl_c_stops_a_program` needs it when an agent runs the tests. An editor started by such a parent has the same limit; clearing it needs `unsafe`.
- The recordings in `crates/tickora-editor/tests/recordings` come from a bare bash, so that they name no person and no computer.

## Not built

Find in the terminal, links that open, a warning before pasting several lines, the kitty keyboard protocol. The Linux part has not been compiled or run.

## Next step

Merge `origin/overnight/editor-view` into this branch, then the tests of the whole workspace, clippy and fmt.
