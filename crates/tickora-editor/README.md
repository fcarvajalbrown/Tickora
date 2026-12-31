# tickora-editor

The Tickora editor's window: menus, a toolbar and five panels that can be moved, joined, split, pulled out and closed. The 3D view shows one level of a project, at first the one named in `tickora.json`, the Outliner lists its objects and Details changes the selected one, the Content Browser shows its files and the Terminal runs shells. `docs/design/editor.md` says what goes into them and in which order.

- `cargo run --release -p tickora-editor -- FOLDER` opens it with the project in that folder, or with none when left out. Then it shows the last projects, and buttons to make or open one.
- `cargo run --release -p tickora-editor --example cellar -- work/cellar` writes a small project to try.
- `cargo run --release -p tickora-editor -- --picture editor.png --size 1920x1080` writes a picture of it and opens no window. With a project, `--select ID` chooses an object in it and `--tool move`, `turn` or `size` its handles, `--unlit` and `--lit` draw the level without its lights or with them, `--view light_only` in one of the other views, `--mark triggers` outlines something in it and `--folder assets/meshes` opens that folder in the Content Browser, `--terminal "Command Prompt" --line "cargo test"` shows that shell after that line, and `--menu` opens the menu of the selected object.

The mouse in the 3D view works as in Unreal:

| Mouse | Does |
| --- | --- |
| Right drag | Looks around. While it is held W, A, S and D fly, E and Q go up and down, the wheel changes the speed |
| Left drag on empty ground | Goes forward and back, turns left and right |
| Middle drag, or left and right together | Pans |
| Alt + left drag | Orbits round the selection, or the point looked at |
| Alt + right drag | Goes nearer or farther |
| Alt + middle drag | Slides sideways, up and down |
| Wheel | Goes forward and back, faster when everything is far |
| F | Shows the selection, or the whole level when nothing is selected |

*Edit > Mouse > Blender* gives the middle button to orbiting, with Shift to panning and with Ctrl to zooming. *Help > Keys and Mouse*, or F1, lists every key and every move of the mouse, from the tables the editor itself uses (`src/acts.rs`, `src/moves.rs`, `src/flight.rs`).

A right click that does not drag opens a menu: on an object to go to it, copy, rename, hide or drop it, elsewhere to add an object there. *Add* lists every kind a game plays, so not `prefab`; one that needs a model or a sound, such as a door, asks for the file first. The Outliner has the same menu, an eye to hide and show, and a double click goes to the object. What is hidden is hidden only in the editor and only until it closes, in each level apart; Undo does not bring it back, the eye or *View > Show All* does. Copied objects are text on the clipboard, so they can go to another project, or into a message.

The view is drawn again only when the level, the camera or its size changed.

The Outliner shows the objects in their folders; Search looks in names, kinds and ids. Its first line is the level itself, with fog, ambient light and exposure. Details is made from the kinds, so a setting that a kind adds appears by itself. **When Something Happens** says what the object does to others: choose an event, then what is done, from lists of what the level holds. The editor writes the script beside the level, and a function that is more than a list of steps is only named, never rewritten. **Changed By** lists who tells this object to do something. What a step names and the level no longer has is yellow, with the reason under it. Click a number to write a new one, or drag it sideways, slower with Shift. Enter, Tab or a click elsewhere makes the change, Escape drops it. The arrow at the end of a line puts the default back.

Click an object in the 3D view or the Outliner to select it; Ctrl adds or takes one away, Shift adds. W, E and R show the handles that move, turn and size it. With several objects selected, Details shows the settings they all have, and a change goes to all of them in one step. *Multiple Values* stands where they differ. Drag a handle, with Alt to move a copy; Escape drops the drag. The toolbar has the steps of each handle, and whether they follow the axes of the world or of the object. Ctrl+D copies, Delete deletes, End drops to the floor. An object that names another, as a door names its key, names the copy when both are copied together, and the same one as before when it is copied alone. A selected object has a dashed line to each thing it changes and from each that changes it. Doors, keys, notes and lamps show their models as the game draws them at its start. Objects without a model have an icon; G hides the icons, and what has no icon is not selected by a click.

The Content Browser shows the folders `assets` and `levels`. A double click opens a folder, a click on a name above the files goes back to it, and Search looks for names and types in the folder shown and all below it. Meshes and textures have a small picture, sounds and levels a sign with their type. Files of other types are only counted.

The folders `items` and `meters` are shown too when the project has any. A click on one opens the panel **Item** or **Meter**, which *Window* opens as well. There they are made, changed, renamed and deleted; a new name is followed in the other items, the levels and the scripts, and deleting asks first. `docs/design/remembering.md`, "The panels", has the rest.

Drop files from your computer on the window to bring them in; models dropped on the 3D view are placed (`docs/design/more-files.md`).

Drag a mesh into the 3D view to add it. It rests on the surface under the mouse, on a floor, a wall or a ceiling, and goes in the steps of the move handle along it. Where there is no surface it stands on the ground at height 0, or 3 m in front of the camera. A mesh whose top is at its origin, such as a floor, lies level with that ground instead of on it. The whole drag is one step; Escape gives it up. Any GLB or glTF file under `assets/meshes` can be dragged; it needs no line in `assets/manifest.json`.

A double click on a level opens it. When the level that is open has unsaved changes, the editor asks first. All levels share one list of steps, so undo goes to the level that the step changed. Each level keeps its own camera, view, grid and step sizes, also after the editor is closed.

The Terminal opens a shell in the project's folder the first time it is shown. The plus sign, *Terminal > New Terminal* and Ctrl+Shift+` open more, the arrow beside the plus sign has every shell the computer has: PowerShell 7, Windows PowerShell, the command prompt, Git Bash and the WSL systems, or `$SHELL` and `/etc/shells` on Linux, without `screen` and `tmux`, which hold other shells. On a keyboard without that key, Ctrl+Shift and the key right of L do the same. A double click on a name changes it, the cross or a click with the middle button closes it, and the editor asks first while a program still runs. Ctrl+` shows the panel, and hides it again; its shells go on. Opening another project ends them, and leaving the editor does too; both ask first while a program runs.

While the terminal has the keyboard, every key goes to it, Ctrl+S and Tab too; a click elsewhere gives the keys back to the editor. Ctrl+Shift+C and Ctrl+Shift+V copy and paste. On Windows Ctrl+C also copies when something is selected, and Ctrl+V pastes. Double and triple clicks take a word and a line, Alt takes a rectangle, and Shift selects in a program that uses the mouse itself. The wheel, Shift+Page Up and Shift+Home go back over the last 10,000 lines. Ctrl with plus, minus and 0 changes the size of the text. Shift+Enter begins a new line in programs that know it, such as Claude Code.

The small pictures are made by a thread of their own, only for files in sight, and kept in `work/editor/pictures` in the project, which git ignores. One is made again when its mesh, texture or material changes. The folder can be deleted at any time.

## An agent in the same level

While a project is open, the editor listens for the `-mcp` program of an agent, such as the one a coding agent in the Terminal panel starts. It writes a port on `127.0.0.1` and a secret word to `work/editor/link.json` in the project, and removes the file when it closes; git ignores the folder.

When another program changes a level, a script, `tickora.json`, a language, an item, a meter or a file in `assets`, the editor reads it again within about a second of use, before each Play and before saving. A changed level, script, material, item or meter is one step, "From outside", that Undo takes back; a new file is no step. If the same setting has an unsaved change, the editor asks which one stays. Not while a game plays in the view or something is dragged. Files in `kinds/` are read when the project opens. Backups go to `work/editor/backups/`; *File > Backups...* lists them, and `docs/design/editor.md` says when they are made and how many stay. The game in the view keeps the assets it began with until the editor starts again; Play in Window reads them anew.

What the agent places, changes or deletes shows at once in the 3D view, the Outliner and Details. The status bar says "Agent:" and the name of the step, and *Show* beside it selects what the step touched and goes to it. The agent's steps are in the same list as yours: Ctrl+Z takes back whichever step is last, and Undo in the menu says whose it is. The agent can take back the last step only when it made it. Saving by either of you writes the same files. "Agent linked" in the status bar says that an agent's program is connected.

The editor never moves your camera, your selection or your level because of the agent. A second editor on the same project does not listen, and says so in the status bar. `--picture` does not listen either. `docs/design/live-editing.md` has the plan.

## Play

A game is linked into its own editor, so the editor runs the game's Rust rules. `tickora-editor` alone holds no game and cannot play. A game made with `tickora-new` has a third program for it; `cargo editor` in its folder starts it. Its `main` is one line:

```rust,ignore
tickora_editor::run::<MyGame>(&folder_of_the_project)
```

A level can hold things that only the game understands, such as a prefab of its own. `run_adding` takes one more function, which gets the open level and answers with an `Added` of `tickora-level`: meshes for the objects that stand for more than they show, and warnings. The editor draws the meshes, a click on one selects its object, other objects can stand on them, and the warnings are counted in the status bar. The function runs again after each change, also during a drag, so it should be quick. If it panics, the editor says so in a warning. The starter only adds warnings, in `src/added.rs`:

```rust,ignore
tickora_editor::run_adding::<MyGame>(&folder_of_the_project, my_game::added::to_the_level)
```

The game must set `HAS_PROJECT` and read its levels from `Place::project`, see the README of `tickora-app`.

Play in the toolbar, or Alt+P, plays the open level in the 3D view as it is now, saved or not. The game runs at once and gets the mouse and the keyboard with a click in the view. Shift+F1 gives both back while the game goes on, Esc or the button stops it, also while the game has the keyboard. The game never gets Esc here, so its own pause menu is tested with Play in Window. While the game has the mouse it hears every mouse button and the wheel, as in its own window; a controller plays as soon as the game runs. What is changed in the level meanwhile shows at the next Play. The editor's camera stays where it was. Play opens the 3D view when it was closed.

While a game plays, the rest of the editor works: the level can be changed, saved and undone, another level opened or made, and the terminal used. A question, such as the name of a new level, holds the game in the view, and a click in the view lets it go on; a game in its own window is not held. Opening another project ends the game. The game fills the view, so the views, Grid and Icons wait until it stops.

Each Play writes the whole project as text to `work/editor/play/NUMBER`: `tickora.json`, all levels and the recording `session.tkil`. Saved games and changed keys of that Play stay there too, so a test never touches those of a player. The newest 20 are kept, and git ignores them. To run one again and compare its hashes, from the game's folder:

```text
cargo run --release -- --project work/editor/play/NUMBER --replay work/editor/play/NUMBER/session.tkil
```

A game that panics is stopped, and the status bar shows its words and the line of code. Its recording runs into the same panic when it is replayed. A game that never returns from a tick freezes the editor; play such a game in its own window.

Play in Window beside it, or Alt+Shift+P, plays the same copy of the level in a window of its own, with the settings and the sound of the game. It is a second process, so whatever happens to it does not touch the editor, and the level can be changed meanwhile. It ends when its window is closed, or with the Stop button in the editor, or with the editor. A game that has not ended 3 seconds after Stop is ended by force and loses what it played since the last save, at most 10 seconds. Only one game runs at a time. What the game printed is in `output.txt` beside the recording.

The second process is the editor's own program with `--game` as its first word, followed by the options of the game. So `cargo editor --game --headless --ticks 600` plays 10 seconds with no window and prints the hashes.

`--picture FILE --play TICKS` plays that many ticks, 60 a second, before it draws the picture. There is no sound without a window.

## The view

A level opens as the game draws it, dark when the game is dark; Alt+3 shows it without its lights and Alt+4 with them. The button that names the view, and the View menu, have the others:

| View | Shows |
| --- | --- |
| Lit, Alt+4 | The level as the game draws it |
| Unlit, Alt+3 | Colours and textures without lights |
| Wireframe, Alt+2 | Only the edges of the triangles |
| Lit Wireframe | Lit, with the edges that are in sight |
| Triangles | Each object in the colour of its number of triangles, with a key |
| Light Only, Alt+6 | Grey surfaces with the real light |
| Culling | Red for what the engine left out of the picture where this view was chosen, green for the rest; fly around to see it. What is red can still throw a shadow |
| Graphics Cost, Alt+8 | Brighter where the graphics card draws a pixel more often, and the milliseconds of each part of the lit picture |

*Collision* outlines what is solid and *Triggers* outlines areas, triggers, checkpoints, echo zones and exits, over any view. An outline is faint where a surface hides it. *Creature Senses* shows how far each creature sees and hears from its start, as if there were no walls.

*Creature Minds* works while the game plays in the 3D view, paused or not. Over each creature stands what it does; lines show where it goes and its way (magenta), where it last saw or heard the player (red), how far it sees him in the light he stands in, a line to him while it has him in sight, what it heard last, and each noise of the last second with how far it is heard. *Only the Chosen Creature* leaves the others out. The panel *Window > Creature Minds* tells the same of one creature in words, with the reason; choose it there or select it. While a game plays, both are switched in the *View* menu. They are off at first, and the game itself has no way to switch them on.

How each level was left is kept in `work/editor/levels/views.json` in the project, which git ignores: the view, what is outlined, grid, icons, step sizes and the camera. The file can be deleted at any time.

Grid shows the ground at height 0: a line for each metre, a stronger one each ten, X in red and Y in green.

Ctrl+S saves, Ctrl+Z takes back the last step, Ctrl+Y or Ctrl+Shift+Z does it again. While a text is being written, Ctrl+Z belongs to that text. Closing the window with unsaved changes asks first.

The places of the panels and the size of the window are kept in `editor-layout.json`, in `%LOCALAPPDATA%\Tickora\editor` on Windows and `~/.local/share/tickora/editor` on Linux. A debug build uses the folder `work` instead. `editor-settings.json` beside it keeps the mouse, the look and the last projects. `--layout FILE` uses another file for the panels. A file that cannot be read is not used, and the status bar says why. *Window > Reset Layout* puts every panel back.

*Edit > Preferences* changes the look; `--theme canary`, `ash` or `iron` does it for one run; Ash is used when nothing is said. A theme of your own is a JSON file, given as `--theme FILE` or kept as `editor-theme.json` beside the layout file. It starts from the theme named in `based_on`, or from Ash, and names only what it changes:

```json
{
  "format": "tickora-theme 0",
  "based_on": "ash",
  "colors": { "accent": "#C98500" },
  "sizes": { "row": 26 }
}
```

A colour is `#RRGGBB`, or `#RRGGBBAA` to let what is behind it through. The names are those in `themes/*.json`; the colours of the terminal are under `terminal`. The file is read when the editor starts. One that cannot be read, or has an unknown name in it, is not used, and the status bar says why. The three themes are tested to give every text outside the 3D view a contrast of at least 4.5 to 1; a theme of your own is not checked for it.

`--scale 2` with `--picture` draws as on a display with twice the pixels.

Only this crate knows egui. `src/look.rs` reads the theme, `src/icons.rs` names the icons, which come from the Phosphor font. The text is set in Inter, the terminal in JetBrains Mono. Letters that neither has, such as Chinese, come from the fonts of the system.
