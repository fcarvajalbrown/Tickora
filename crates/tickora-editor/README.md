# tickora-editor

The Tickora editor's window: menus, a toolbar and five panels that can be moved, joined, split, pulled out and closed. The panels are still empty. `docs/design/editor.md` says what goes into them and in which order.

- `cargo run --release -p tickora-editor` opens it.
- `cargo run --release -p tickora-editor -- --picture editor.png --size 1920x1080` writes a picture of it and opens no window.

The places of the panels and the size of the window are kept in `editor-layout.json`, in `%LOCALAPPDATA%\Tickora\editor` on Windows and `~/.local/share/tickora/editor` on Linux. A debug build uses the folder `work` instead. `--layout FILE` uses another file. A file that cannot be read is not used, and the status bar says why. *Window > Reset Layout* puts every panel back.

Only this crate knows egui. Colours, sizes and spaces are all in `src/look.rs`.
