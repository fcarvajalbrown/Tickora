# alacritty_terminal 0.26.0 with two changes

The source of https://crates.io/crates/alacritty_terminal/0.26.0 by the Alacritty contributors, Apache-2.0, without its tests.

The first change is in `src/tty/windows/blocking.rs`, `UnblockedReader::try_read`: after a read that got something, the reader is told to look again. The event loop stops reading after 64 KB to let others have the screen. When that read had emptied the queue, nobody was waiting for the next bytes, and the terminal stood still until something else woke it. With Microsoft's fast console host, 200000 lines stopped in 7 of 8 runs; with the change none of 16 did.

The second is in `src/event_loop.rs`. While the window holds the screen, the event loop collected up to 1 MB of text and then worked through all of it with the screen locked, so that the window's next frame waited: 304 and 260 ms on a slow machine in a debug build. It now collects 64 KB, the amount after which it lets go of the screen anyway.

`a_million_lines_do_not_freeze_the_window` in `crates/tickora-editor/tests/terminal.rs` guards both. When a release of alacritty_terminal has the repairs, delete this folder and take the `path` out of `crates/tickora-editor/Cargo.toml`. The path stands there, not in a `[patch]` of the workspace, because a new game reads no patches of the engine.

The repairs are not offered to Alacritty: an agent wrote them, and the project's `CONTRIBUTING.md` refuses contributions made with AI. Its main branch still had the first fault when this was written.
