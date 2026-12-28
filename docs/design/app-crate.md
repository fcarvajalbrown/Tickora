# tickora-app: the window, the loop and everything around a game

`crates/tickora-app` turns a simulation into a program a person can start. It was cut out of `crates/coal-mine`, which is its first user. It depends on `tickora-core`, `tickora-audio` and `tickora-render`, and on winit and cpal, which moved here with the code. It names no game.

## Pieces

| Module | What it gives |
| --- | --- |
| `game` | The `Game` trait, `Picture`, `KeyInput`, `ButtonInput`, `Action`, `Preferences` and `advance`, which runs the ticks a frame owes |
| `stage` | `Stage<S>`: the running simulation, its input log, the pacer, focus, pause and mouse state, frame times and the saved session. Every game holds one |
| `running` | `Running<G>`: a game that runs without owning a window. The window of `run` and the Play of the editor both hold one and supply time, keys, focus and mouse |
| private `starts` | Building a game at a named start, and the errors in words |
| `pacing` | `Pacer` (fixed 60 Hz ticks, at most 5 a frame) and `Limiter` (frame limit) |
| `input` | `bound` (key tables), `Held` (which keys are down) and `MouseLook` (mouse counts to whole hundredths of a degree, the rest carried over) and `WheelSteps` (wheel turns to whole steps, the rest carried over) |
| `session` | `.tkil` files with their `.txt` hashes: save, load, replay |
| `store` | `key=value` settings files: the `Stored` trait, load, save and value readers |
| `options` | The common command line and its help |
| `measure` | Frame time statistics and the headless measure |
| `sound` | `Resampler` and `Ring` between the 60 Hz mixer and the sound device |
| `canvas`, `font`, `paint` | Overlay rectangles, the baked typeface, and text with shadows and sizes that follow the window |
| `loading` | What is on screen until a game has loaded: the title and a line, and the picture sent to the card in parts |
| `readout` | The frame time, triangle, light, tick and hash panel |
| `menu` | Selection, pages, back and confirm over a game's own `Book` of items |
| private `window`, `device` | The winit window and mouse grab, the cpal stream |

## The trait

`tickora_app::run::<MyGame>()` is the whole `main`. A game says:

- `Sim`, `NAME`, `TITLE`: its simulation and its names.
- `sim(seed)`: a fresh simulation. Replay uses it too, so it must depend on the seed alone.
- `new(seed, options)`: the game around that simulation.
- `stage`, `stage_mut`: where its `Stage` is.
- `key(input)`: a key went down or up.
- `tick()`: gather commands, step the stage, say whether the run started again.
- `draw(width, height)`: the scene and the overlay.

Everything else has a default: mouse, sound (silent), menus (none), preferences, preloading, extra replay lines and help text. The default pause is Esc or losing focus.

`examples/one_room` is a whole game on it: one room, walk and look, a footstep, a saved session. Its tests run it with no window.

`examples/look_around.rs` is the smallest one and the first code in the README. `tests/readme.rs` checks that the two are the same text and that turning the mouse changes the picture.

## Loading

The window is made unseen and shown with its first picture, `Game::waiting`: the title over black, drawn with no shader that has to be built. Then `Game::read_ahead` runs on a thread of its own, for files. After that everything the game draws goes to the card in up to twelve parts, one between two pictures, so the line fills and the window answers. Keys, buttons and controllers are not heard until the game is on screen. Shaders are still built one after the other on the thread of the window (`docs/research/renderer-heap-corruption.md`), so the line can stand still for as long as one part takes.

`Game::meets` comes before all that, with the name and kind of the graphics card and the size of the screen. The mine chooses its first quality there.

## The mouse

- `button` hears every mouse button go down and up. Its default calls `click` when the left one goes down, so a game that only has `click` works as before.
- `wheel` hears every turn of the wheel while the game has the focus, in lines or pixels as the system gives it. `WheelSteps` makes whole steps of them.
- `mouse` and `pointer` hear movement, as before.
- When the game loses the focus, `Running` first sends a release for every button still down, so nothing stays held. A release whose press the game never heard is dropped.
- A game turns what it hears into its own commands in `tick`. Only commands are recorded, so the format of recordings is the same and old ones still replay. `tests/mouse.rs` holds, drags and lets go of a door, saves the session and replays it to the same hashes.

## Controllers and named actions

- `gilrs` 0.11.2 reads the controllers, unchanged. `controllers.rs` turns its events into `PadEvent`, and `Running::pad` takes those, so a test plugs in and pulls out a made-up controller. On Windows this is always built; on Linux it needs `--features controllers`.
- `Pads` holds what each controller presses. A button that is down when its controller is unplugged, or when the game loses the focus, is let go, and the sticks go back to the middle.
- `Game::unplugged` is called when the controller in use is pulled out while the game runs. Its default pauses. Pulling out another one does nothing.
- `Game::pad` hears the buttons. Its default makes every menu that listens to arrows, Enter and Escape work with a controller: Menu is Escape, and while the game does not run, so are the directions, A and B. The left stick moves through menus too.
- `Stage::sticks` gives both sticks as they are. `Stick::past` takes the dead zone off, in a circle, and `Stick::lean` gives the walk in hundredths, in steps of five. `MouseLook::turned` turns the view by time, so the frame rate does not matter.
- `Stage::device` is what the player touched last: the keys, or a controller with Xbox or PlayStation names. A stick that trembles does not count.
- A game names its actions with `Act`: the list, the keys, and the fixed layouts of a controller. `Controls` finds the action of a press and gives a press to another action; the action that had it loses it. It is a text file, `controls.txt`. Escape and Menu always open the menu and cannot be given away.
- `ControlsPage` is one page for every game, with keys, mouse and controller on it, as in the first Amnesia. It takes keys, a mouse or a controller.
- Only commands are recorded, as before. The starter has a new one, `lean`, at the end of its list, so old recordings still play. `Mover::lean` counts in the hash only when it is not zero, so old hashes stay.
- The starter uses all of this. In the coal mine and in `rooms` a controller only works the menus.

## What stays in coal-mine

`play.rs` (its screens and what each key does), `game.rs` (eye interpolation, the monster's gait, the end of a run), `screens.rs`, `hud.rs`, `graphics.rs` (presets), `settings.rs` (its fields) and the tables that name its keys and menu items.

## Decisions, and how to reverse them

- **The window holds a `Running` too,** so there is one loop, not one for the window and one for the editor. The headless measure keeps its own small loop, which times each part. Reverse: nothing to gain.
- **`Running` answers with an `Action`; it never touches a pointer.** The host takes or releases the pointer and says so with `hold_mouse`. Reverse: a trait the host implements.
- **A start is a name.** `--start` works only for names in `Game::starts`, and help shows it only when there are some. The mine lists none, so its command line is as it was, though its sessions still name their start. Reverse: give the mine `starts`.
- **A session keeps a mark of its level,** the hash of `Game::level`. A changed level is said, and the hashes still decide between match and mismatch. Reverse: remove `level` from `Summary`.

- **The game owns its `Stage`; the engine does not own the game's state.** The mine's tests and pictures drive a game with no window, and this keeps that possible. The cost is two one-line accessors in every game. Reverse: hold the stage in the window code and pass it to each method.
- **One trait with defaults, not one per subject.** A newcomer reads one page. Reverse: split sound and preferences into traits of their own.
- **A game with menus keeps its own pause.** `Stage` pauses on Esc and lost focus. The mine overrides `focus`, `running` and `wants_mouse`, because its pause is a screen. Reverse: let `Stage` hold a `Menu`.
- **Menu state is in the engine, menu drawing is not.** Only the mine has drawn menus so far, and its screens are its look. Reverse: move `column`, `marker` and `heading` from the mine's `screens.rs` once a second game wants them.
- **Settings fields belong to the game.** The engine reads and writes the lines and asks for `Preferences` (fullscreen, vsync, frame limit, gain). Reverse: add a common settings struct next to `Stored`.
- **`--skip-menu` exists only for a game that says `HAS_MENU`,** so help never lists something that does nothing.
- **The typeface moved with the font code,** so a new game has readable text at once. Reverse: move `assets/type.bin` back and make `font` take the bytes.
- **`KeyCode` is re-exported,** so a game needs no winit dependency of its own.
- **The engine applies `--mute`, over whatever volume the game asks for,** until that volume changes, so a player can turn the sound on from the settings and a new game has nothing to handle. The mine still shows its volume as 0 while muted. Reverse: `Mute` in `sound.rs`, and let each game read `options.mute`.
- **Paths are relative to the working directory,** as before: `work/sessions` and the game's own settings file. Moving them to the user's data folder is the packaging work in `docs/research/road-to-1.0.md`.

## Checking that the mine did not change

- State and replay hashes: `replay_fingerprint` in `tickora-mine`, the mine scenarios, and a session saved by the old binary and replayed by the new one.
- Screens: every picture of `cargo run --release -p coal-mine --example screens`, compared byte for byte.
- Command line: the text of `--help`.
- Frame time: alternating `coal-mine --headless --mute --measure 10 --windowed-size 1920x1080 --seed 1` runs of both builds.
