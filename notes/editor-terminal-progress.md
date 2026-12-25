# Terminal panel of the editor: progress

Step 17 of `docs/design/editor.md`. Branch `overnight/editor-terminal`.

## Built

Everything in `crates/tickora-editor/src/terminal/`; what it does for a user is in the crate's `README.md`, the choices in `notes/overnight-decisions.md` under "Terminal panel of the editor".

## Faults found on the way

- The library lost a wake-up on Windows, and long output stood still. Repaired in our copy, `third_party/alacritty_terminal`.
- A process started by a parent that ignores Ctrl+C ignores it too, and so does every shell the editor opens then. `tools/build/with_ctrl_c.py` runs a command without that, and `ctrl_c_stops_a_program` needs it when an agent runs the tests. An editor started by such a parent has the same limit; clearing it needs `unsafe`.
- The recordings in `crates/tickora-editor/tests/recordings` come from a bare bash, so that they name no person and no computer.

- After a resize, Git Bash's vim sometimes keeps the old size until the next key: 12 of 40 single resizes, and 9 of 22 on Windows' own console, so neither our code nor the built-in console causes it. The console has the right size. The live test in `tests/terminal.rs` therefore sends Escape after its resizes.

## The joined editor

`overnight/editor-view`, `overnight/editor` and `overnight/merge` are merged in here. The parts work together as follows; the choices are open in `notes/overnight-decisions.md` under "The editor joined with its terminal".

- `tests/together.rs` and `a_game_apart_goes_on_while_the_terminal_and_the_editor_are_used` in `tests/apart.rs` hold the behaviour across the parts. Fifteen faults put in on purpose, each failed at least one of them.
- A question holds the game in the view: `Play::step` gets no time and the game loses the focus, so a click lets it go on.
- `Terminals::end_with_the_project` ends the shells when another project opens. A program that runs is asked about first.
- `OpenProject` keeps what is hidden for each level.
- `--terminal`, `--line` and `--menu` go with `--picture`; `docs/design/editor-joined-*.png` were made with them.
- Two tests have other names than before: `every_panel_is_found_by_name_in_its_ue4_place` is `every_panel_is_found_by_name_in_its_place`, and `a_level_is_named_by_its_file` is `a_level_is_named_by_its_file_with_its_subfolder` in `crates/tickora-project/tests/folder.rs`.
- The live vim test sends Escape again every second: on a busy PC one was not always enough.

## Not built

Find in the terminal, links that open, a warning before pasting several lines, the kitty keyboard protocol.

## Checks on the joined branch

The tests of the whole workspace, clippy with `-D warnings` and fmt pass on Windows.

## Next step

Merge this branch into `overnight/editor`. Then compile and run the Linux part.
