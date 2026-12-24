# The Tickora editor: first steps

Progress: research running. 13 searches and one crates.io check done. Found so far:

- `egui` 0.38.1, `egui-wgpu` 0.38.1 and `egui-winit` 0.38.1 use wgpu 30 and winit 0.30, the versions Tickora uses. They need Rust 1.95; Tickora's minimum is 1.88.
- `iced` 0.14.0 is on wgpu 27. `slint` 1.19.1 can use wgpu 30, behind a feature marked unstable. The published `gpui` snapshots are on wgpu 29.
- wgpu 31 is out. `egui-wgpu` still asks for 30, so Tickora should stay on 30 until it moves.
- `egui_term` is tied to egui 0.31 and says it is not tested on Windows. The terminal needs its own drawing on `alacritty_terminal`.

Progress: 27 searches done. New since the last note:

- Frictional's own editors, with their undo list, selection, grid and move tools, are in its public repository under `HPL2/tools/NewEditors`.
- egui 0.38 can take an existing wgpu device, and its textures use the same colour encoding as Tickora's pictures.
- `alacritty_terminal` 0.26 has both the terminal and the Windows and Linux pseudo-terminal inside.
- `gix` still lacks checkout, reset, stash and merge, so the Git panel needs `git2`.
- A project's Rust code must be linked with the editor, as Fyrox does, or run in another process, as Godot does.
