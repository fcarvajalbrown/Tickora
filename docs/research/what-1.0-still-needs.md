# What 1.0 still needs

Every feature of [engine-1.0-answers.md](engine-1.0-answers.md), without those moved after 1.0, and its true state. Read from code and tests, not from notes. The plan is [ROADMAP.md](../../ROADMAP.md).

- **Done:** on `main`, with tests that passed on Windows and Linux in CI run 51954297829, and a person or an agent can reach it. A missing check is named.
- **Partly:** some of it works or is written; the rest is named. **None:** no code for it.
- **joined-2, joined-3:** on the branches `overnight/joined-2` and `overnight/joined-3`, not on `main` yet.

**Count: 72 features. 10 Done (14%), 25 Partly (35%), 37 None (51%).** Features differ much in size, so this is no measure of work left.

## Editor and agent

| # | Feature | State | What there is, what is missing |
| --- | --- | --- | --- |
| 1 | Unreal's layout with our own design | Done | `crates/tickora-editor` |
| 2 | Play inside the editor and in its own window | Done | From a game's own editor; `tickora-editor` alone holds no game |
| 3 | The agent's changes live, one undo list, the agent undoes only its own last step | Done | `tests/linked.rs` in the editor and in `tickora-mcp` |
| 4 | SketchUp through glTF | Partly | glTF loads; the export step is not written |
| 5 | New Project with the horror starter or an empty room | Done | Needs Rust to build |
| 6 | Terminal beside the 3D view | Done | `crates/tickora-editor/tests/terminal.rs` |
| 7 | Automatic backups | None | |
| 8 | Old projects converted, with a backup and a list | None | |
| 9 | The agent can do all that a person can | Partly | 11 editing tools; none writes a script |
| 10 | The agent asks before it deletes files or changes project settings | None | No tool of the agent does either yet |
| 11 | Views of what a creature sees, hears and plans; collision and triggers | Partly | All but the plan |
| 12 | Time per effect, with a limit that fails a test | Partly | Timer yes, limit no |
| 13 | Developer console | None | |
| 14 | All but Rust changes while the game runs | None | Changed files are read again only while no game plays |
| 15 | A Rust change comes back to the same moment | None | |

## Objects, levels, physics, graphs and characters

| # | Feature | State | What there is, what is missing |
| --- | --- | --- | --- |
| 16 | Scripts on objects | Partly | Run in the starter; not edited in the editor or by an agent's tool |
| 17 | Areas: climb, stick, zoom, hiding spot, no-go, checkpoint | Partly | Checkpoint only |
| 18 | Ready-made objects | Partly | Doors, keys, lamps, notes, oil; no drawers, levers, wheels, breakables |
| 19 | Path nodes placed by hand | None | Automatic paths work |
| 20 | Generic meter | Partly | Files and rules with tests; no game or panel uses them |
| 21 | Inventory, combining, notes, journal | Done | `templates/starter/tests/screens.rs` goes through pack, journal, title and settings |
| 22 | Levels that remember, checkpoints | Partly | Checkpoints work; putting a level away is tested; no exit leads to another |
| 23 | Water and swimming | None | |
| 24 | Ropes and chains | None | The solver has joints; games cannot reach them |
| 25 | The whole world saved in one call | Done | `crates/tickora-core/tests/save.rs`; the starter uses it |
| 26 | Physics of `docs/design/physics.md`, breakables | Partly | Bodies, walking player, grab, throw, drag, hinges, slides and impact noise; no pushing by walking, lifts, climbing, levers, wheels or breakables |
| 27 | Carts and trolleys | None | |
| 28 | Simple shapes for rooms, with holes | None | |
| 29 | A graph as a text file | None | Design only |
| 30 | Whole objects and games without Rust | None | |
| 31 | Live debugging | None | |
| 32 | Construction scripts | None | |
| 33 | Functions and macros | None | |
| 34 | Menu and HUD graphs | None | |
| 35 | Characters from glTF | Partly | Skeletons move from Rust; a placed one stands still |
| 36 | Characters from FBX | None | The file is refused by name |
| 37 | State machines and blending, as a graph | Partly | Clips blend in Rust; no state machine |
| 38 | Behaviour trees as graph or text | Partly | A short tree in Rust code |
| 39 | Ready-made hunter with settings | Partly | A placed creature has settings but the older mind; the hunter is Rust only |
| 40 | People from a small text file | None | Added later by Felipe; faces are judged first ([people-maker.md](people-maker.md)) |

## Picture, sound, text, controls and shipping

| # | Feature | State | What there is, what is missing |
| --- | --- | --- | --- |
| 41 | Metal and roughness, made with textures and sliders | Done | Text files and a panel with sliders, `crates/tickora-editor/tests/material.rs` |
| 42 | Cut-out and glowing materials | Done | `crates/tickora-render/tests/materials.rs`. A hole still throws a whole shadow |
| 43 | Particles | None | |
| 44 | Decals | Partly | joined-2: placed in the editor. Not on `main` |
| 45 | Glass | None | Drawn solid, with a note |
| 46 | Baked light with bounces | Partly | Engine on `main`, the mine on joined-3; no level can be baked |
| 47 | Basic mirrors and reflections | None | |
| 48 | Echo zones | None | |
| 49 | Music that reacts | None | |
| 50 | Mixer with sliders | Partly | Mixer yes, sliders no |
| 51 | 3D sound for headphones | None | Left, right and distance only |
| 52 | Sounds put together in a panel | None | |
| 53 | Translations | Partly | English and Spanish in the mine's code; no word files, not in the starter |
| 54 | Subtitles and captions | None | |
| 55 | Any font, European letters | Partly | One font baked at build, with English and Spanish letters |
| 56 | Chinese, Japanese, Korean, Arabic | None | |
| 57 | Any key can be changed | Done | In the starter; the mine has no such page |
| 58 | Text size and colour-blind modes | None | |
| 59 | Less camera shake and head movement | None | The mine saves a number that nothing reads |
| 60 | Any controller | Done | No real controller was tried |
| 61 | Steam Input | None | |
| 62 | Crash folder: log, PC details, session | Partly | Log and session; no folder, no PC details |
| 63 | Game as `.exe` with pack files | Partly | GitHub packages the starter and the mine and plays them on Windows and Linux computers without Rust; the files lie loose. A pack format exists and no game reads it, see `docs/design/packages.md` |
| 64 | Optional encryption | None | |
| 65 | Games and editor on Windows and Linux | Done | CI on both |
| 66 | Games on Steam Deck | None | Requirements read; never tried |
| 67 | Editor as a zip, without Rust | None | |
| 68 | Mods folder and custom stories | None | |
| 69 | File kinds | Partly | GLB, glTF, PNG, JPG, WAV, OGG, MP3, FLAC; no FBX, `.blend`, OBJ, TTF, OTF, CSV |
| 70 | Website with a guide | None | The guide is `docs/making-a-game.md` |
| 71 | A sample room for each feature | Partly | `rooms` and `small_room` only |
| 72 | Timeline for cutscenes | None | |

Beside the engine, 1.0.0 needs a game worth 5 USD and a measurement on a real GTX 1080. Neither exists.

## Ten that hold up most others

**A proposal. The order is Felipe's to choose.** Sorted by what waits, after the needs written in `ROADMAP.md` and `roadmap-draft.md`; what must come first is in the last column. Recommended because each early piece is used by those below it, so less is built twice.

| | Piece | Features that wait for it | Needs first |
| --- | --- | --- | --- |
| 1 | Graph file and runner (29) | 30 to 34, 37, 38, 67, 72 | 2, 3 and 4 below |
| 2 | Lines and scripts edited in the editor and by an agent (16) | 9, 14, the boxes of 29 | Nothing |
| 3 | Several levels in a game (22) | 20, 21, 68, 29 by the roadmap | Nothing |
| 4 | Grab, hinges, impacts (26) | 18, 23, 24, 27 | Nothing |
| 5 | Title and settings in every game | 34, 50, 53, 55, 58, 59 | Nothing |
| 6 | Any font and words in files (53, 55) | 54, 56, 58, 21 in two languages | 5 |
| 7 | Skeletons on placed models (35) | 36, 37, 39, 40 when they move, 72 | Nothing |
| 8 | Packages with pack files (63) | 64, 66, 67, and the mine's download | A first run of the workflow |
| 9 | A panel for materials (41) | The panels of 43, 45 and 52 | Nothing |
| 10 | Glass (45) | The look of 23, 47 by the roadmap's version | Nothing |

By needs alone the start is 2, 3, 4, 5, 7, 8 and 9, in any order; 1 and 6 follow.
