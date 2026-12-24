# Terminal panel of the editor: progress

Step 17 of `docs/design/editor.md`. Branch `overnight/editor-terminal`.

## Built

Everything in `crates/tickora-editor/src/terminal/`; what it does for a user is in the crate's `README.md`, the choices in `notes/overnight-decisions.md` under "Terminal panel of the editor".

## Faults found on the way

- The library lost a wake-up on Windows, and long output stood still. Repaired in our copy, `third_party/alacritty_terminal`.
- A process started by a parent that ignores Ctrl+C ignores it too, and so does every shell the editor opens then. `tools/build/with_ctrl_c.py` runs a command without that, and `ctrl_c_stops_a_program` needs it when an agent runs the tests. An editor started by such a parent has the same limit; clearing it needs `unsafe`.
- The recordings in `crates/tickora-editor/tests/recordings` come from a bare bash, so that they name no person and no computer.

- After a resize, Git Bash's vim sometimes keeps the old size until the next key: 12 of 40 single resizes, and 9 of 22 on Windows' own console, so neither our code nor the built-in console causes it. The console has the right size. The live test in `tests/terminal.rs` therefore sends Escape after its resizes.

## Joined with the 3D view's branch

`origin/overnight/editor-view` is merged in. Tests cover: keys of the terminal and the editor do not mix, right click has the terminal's own menu, a closed panel comes back from the Window menu, and an empty one offers a start. The tests of the 3D view, content browser, look and selection use `tests/shared/roomy.rs`, a layout with a wide 3D view, because the usual one leaves too little room in their small windows.

## Not built

Find in the terminal, links that open, a warning before pasting several lines, the kitty keyboard protocol. The Linux part has not been compiled or run.

## Checks on the joined branch

The tests of the whole workspace, clippy with `-D warnings` and fmt pass on Windows.

## Next step

Merge this branch into `overnight/editor`. Then compile and run the Linux part.
