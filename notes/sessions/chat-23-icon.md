# Chat 23, icon

Logo, favicon and Windows executable icon, run alongside the playable-mine session.

## Done

- Five logo directions shown to Felipe in Firefox; Felipe picked Canary.
- `assets/brand/`: SVG, `tickora.ico`, favicon and PNG sizes, exported by `tools/icon/render_icon.py`, with tests; logo in the README (cbe8995, 3b88d98, on `overnight/playable-mine`).
- `tickora-mcp.exe` carries the icon through `crates/tickora-mcp/build.rs` and `winresource` (4fea68a, on `exe-icon`). Clippy, debug, release and Python tests passed on windows-gnu.

## Flags opened

- Merging `exe-icon` is handed to the playable-mine session on Felipe's instruction. Afterwards the worktree `C:\Projects\Tickora-exe-icon` and the branch can go.
- The MSVC and Linux builds of the icon are unchecked until CI runs.
- The script index in `claude-backup` was not rebuilt after adding `tools/icon/render_icon.py`: D: was not mounted, and a rebuild could drop the entries for its folders.

## Flags closed

- None.
