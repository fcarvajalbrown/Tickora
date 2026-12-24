# Editor: mouse, menus and first use

Branch `overnight/editor-view`, with steps 10 to 14 of `overnight/editor` merged in. The design is in `docs/design/editor.md` under "Mouse, menus and keys", the choices in `notes/overnight-decisions.md`.

## Where things are

- `src/acts.rs` is the table of every act: name, words, key, what it needs. Add a new act there and in `act` in `src/orders.rs`; the menus, tooltips and *Keys and Mouse* take it from the table.
- `src/moves.rs` is the table of the mouse moves of both styles. `src/view.rs` holds one `Hold` from press to release; `src/flight.rs` moves the camera.
- `src/menus.rs` has the menus and the right click, `src/orders.rs` does what was chosen, `src/clip.rs` reads and writes the clipboard.
- `src/windows.rs` has About, *Keys and Mouse* and Preferences; `src/facts.rs` what About says; `build.rs` takes the commit and the Rust version.
- `src/libraries.txt` is the list of libraries. After a change of `Cargo.lock`: `TICKORA_WRITE_LIBRARIES=1 cargo test --release -p tickora-editor --test libraries`.
- `src/greeting.rs`, `src/making.rs` and `src/naming.rs` are the start without a project, New Project and New Level.
- `tests/steering.rs` and `tests/menus.rs` use real pointer and key events. With `TICKORA_EDITOR_PICTURES=FOLDER` they write pictures of the menus and windows there.

## What was found and done

| Found | Now |
| --- | --- |
| Only the right button moved the camera | All of Unreal's moves, or Blender's |
| A right click did nothing | A menu for the object or the place |
| No way to make, open or change projects and levels from the menus | New, Open and Open Recent, New Level, Open Level, Save Level As |
| No cut, copy or paste between levels | Through the clipboard, as text |
| Help was empty, the version was only a label | About, *Keys and Mouse*, and the version opens About |
| Without a folder the panels were empty | The last projects, New Project and Open Project |
| A double click in the Outliner did nothing, nothing could be hidden | It goes to the object; an eye on each line |
| Hovering gave no key for many buttons | Every button says what it does and its key |
| In Ash the warning was near the selection box, the accent near the Z axis | New colours, and a test that keeps them apart |
