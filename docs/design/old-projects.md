# Projects of an older engine

A project made with an older Tickora is opened by a newer one: the editor shows what would change, asks, keeps a copy of everything, changes it and lists what it did. Felipe's answer (`docs/research/engine-1.0-answers.md`): "the editor converts old projects, keeps a backup and lists what changed."

## What the formats are today

| File | How it says its format | Newest | An older or newer number, before this work |
| --- | --- | --- | --- |
| `tickora.json` | `"format": "tickora-project 0"` | 0 | The project does not open |
| `levels/*.level.json` | `tickora-level 0` | 0 | The project does not open |
| `*.graph.json` | `tickora-graph 0` | 0 | A warning; the graph is not used |
| `items/`, `meters/`, `kinds/`, `languages/` | `tickora-item 0`, `tickora-meter 0`, `tickora-kind 0`, `tickora-words 0` | 0 | A warning; the file is not used |
| `*.material.json` | `"format": "tickora-material", "version": 0` | 0 | A warning; the material is not used |
| `assets/trees/*.tree` | First line `tickora-tree 0`, no JSON | 0 | Its own reader refuses it |
| `assets/music/*.music.json` | `tickora-music`, without a number | none | Cannot tell |
| `*.rhai` | Nothing | none | Cannot tell |
| `*.tkc`, `*.light.tkp` | A stamp of what they were made from | | Made again from the level |
| Saved games of players | Their own numbers | 1 | Kept by ADR 0029, not touched here |

**Every number is still 0, and no released version had a project file.** The seven releases end with 0.7.0, which has no levels. So an old project is one from the work after it. In the history of the files only this changed in a way that matters to them:

| What changed | Can an old file be told from a new one | What is done |
| --- | --- | --- |
| Rooms drawn with letters, the kind `tiles`, are gone; the game does not start in such a level | Yes, by the kind | **Converted**, see below |
| A lamp that shines straight down no longer hangs on a wire by itself; `hangs` says so | Only beside letters, which are older than `hangs`. Elsewhere a lamp without `hangs` may be meant so | Converted beside letters. Elsewhere the warning of the starter stays |
| `cancel` in a script stops only the waits of its own object; `cancel_all` stops all | No | Nothing; the changelog tells it |
| Names such as `door` belong to the engine now | Only when a value does not fit | The level says what to rename, as before |
| Materials with `specular` in place of `metal` and `rough` | Yes | Nothing; they are still read |
| New settings with a default | | Nothing is needed |

## What is written already

| What | What it does | Serves |
| --- | --- | --- |
| [Godot, from 3 to 4](https://docs.godotengine.org/en/4.5/tutorials/migrating/upgrading_to_godot_4.html) | Renames in all files at once. `--validate-conversion-3to4` lists, `--convert-3to4` does it. "The project upgrade tool will not perform any backups" | Its two commands are taken: list, then convert. The code is renames for Godot's own names |
| [Unreal, versions of assets](https://dev.epicgames.com/documentation/en-us/unreal-engine/versioning-of-assets-and-packages-in-unreal-engine) | Each asset has a number, old ones are brought up in memory when loaded and written when saved; newer ones do not load | The number in each file, and refusing newer ones. Bringing files up silently is the opposite of a list and a question |
| HPL2, [`EditorWorld.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/HPL2/tools/editors/common/EditorWorld.cpp) | The file that loads and saves a map in its editors names no version. Only the converted meshes have one (`MshConverter.cpp`), and are made again | Nothing to follow |
| [`version-migrate`](https://docs.rs/crate/version-migrate/0.20.0), a Rust crate | A chain of versions, one Rust type for each version of each file, and writing through a second file | No. Every old shape would stay in the code as a type, what a type does not know is easily lost, and it has no list of changes and no backup |
| `serde-evolve`, a Rust crate | The same idea with `From`; its page calls it unstable | No, for the same reasons |

Written by us, about 900 lines without tests, half of them for the rooms from letters, on the `Json`, the backups and the file writing that are there. No new crate.

## How it works

`crates/tickora-project/src/converting.rs`.

1. `Conversion::look(folder)` reads every file of the table that is JSON and changes nothing. A `Chain` holds the newest number of each format and a list of `ConversionStep`: the format, from which number, to which, and a function that changes the JSON and tells each change. A step from a number to the same number looks for a sign that only old files have.
2. Each file climbs step by step to the newest number. A level is then read as the engine reads it and written as the editor writes it.
3. `Conversion` has the files, the changes and what was left alone with the reason. Nothing to change: `is_needed` is false and nobody is asked.
4. `convert()` makes sure that no file changed since, keeps all files of the project as a backup, writes every new file beside the old one, and only then puts them in place.

| What goes wrong | What happens |
| --- | --- |
| A file has a newer number | The whole project is refused, with the files and numbers. Not touched |
| A step fails, or the result cannot be read | The whole conversion is refused. Nothing was written, no backup either |
| The backup cannot be written | Nothing is changed |
| A new file cannot be written beside the old one | Nothing is changed |
| Putting one in place fails | Those before it are put back. If that fails too, the message names them and the backup |
| The program is killed between two of them | Each file is wholly old or wholly new. The next opening lists the rest, and the backup has everything |

**The backup** is in `work/editor/backups`, as all others, named `..._before-converting`, and listed under *File > Backups...* as "Before the project was converted". It holds every level, script, graph, material, item, meter, kind and language and `tickora.json`; models, pictures and sounds are not changed and not in it. It is never removed by itself.

### Rooms from letters

`crates/tickora-project/src/letters.rs`. What a letter meant was up to the game, and a new game had the starter's letters. With exactly those, the map becomes placed objects with the models and places the starter drew for them: floor, ceiling and walls for each tile, crates and barrels, the start, the creature, the lamp oil, the door with its frame, the ladder, the hatch and its daylight. The tables come from `templates/starter/src/look.rs` and `layout.rs` before commit 731dbcf1, which did the same by hand for the cellar.

The map stays as it is, with the reason in the list, when it has another letter, is moved or turned, has tiles of another width, has not exactly one start, creature, way out and door, when the level has a second map or a start of its own, when the game has its own kind of that name, or when the project lacks one of the models.

## For makers

- **In the editor:** open the project as always. *Convert and Open* makes the changes and shows the list again with the name of the backup. *Do Not Open* and Esc leave everything as it is, and the project you had stays open.
- **Without the editor,** from the engine's folder:

```
cargo run --release -p tickora-project --bin convert_project -- ../drowned-chapel
cargo run --release -p tickora-project --bin convert_project -- --convert ../drowned-chapel
cargo run --release -p tickora-project --bin convert_project -- --take-back ../drowned-chapel
```

The first lists and changes nothing, the second converts, the third brings back every file, byte for byte, as it was before the last conversion.

- **An agent** calls `tickora_open_project`. An old project is refused with the list; with `"convert": true` it is converted and opened, and `converted` has the files, the changes, what was left and the name of the backup.
- **Your own Rust code** is not converted. The changelog says what to change in it.
- **What is solid** is worked out again when a converted level is first played. `cargo run --release -p tickora-collision -- <folder>` writes it to a file, so it starts faster.

## For the next change of a format

1. Raise the number beside the format, which is Felipe's decision, and the number in `Chain::engine`.
2. Add a `ConversionStep` from the old number to the new one. Steps are never changed or removed later.
3. Put a project of the old format under `crates/tickora-project/tests/old` and add it to the tests.
4. A backup older than the change can no longer be brought back inside the editor, whose reader knows only the newest format. `--take-back` still works, as it copies files. This has to be solved with the first new number.

## Tests

The old projects are real: `tests/old/first` is the starter of commit f0c2c746, the first with a project file; `tests/old/last` is the one of 34744af9, the last with letters. Their levels, scripts and graphs are in the repository, without their models.

| What | Where |
| --- | --- |
| The same rooms, twice is once, the same bytes back, unknown letters, newer engines, the command | `tickora-project/tests/old_projects.rs` |
| Two steps in a row, a step that fails, a disk that fails at each file, no backup, a file changed since | `converting.rs` itself |
| Opens, and is won with the keys that won the old cellar | `templates/starter/tests/old_project.rs` |
| Yes, no, Esc, and a newer engine in the editor | `tickora-editor/tests/old_projects.rs` |
| An agent | `tickora-mcp/tests/old_projects.rs` |

## Not tried

- No person has answered the question in a real window, and no picture was compared with the old cellar.
- The play test uses the models of today's starter, not those of the old commit.
- A save place without a model, as the older cellars have beside the crates: whether the player can still use it was not played.

## Choices left for Felipe

They are in `notes/overnight-decisions.md`, "Old projects".


## Where this stands

Written without compiling on the computer it was written on. **Run to read: 53174998441** on `bug/old-projects` (Windows and Linux). An earlier run, 53174670105, was cancelled by a newer push; its step *Lint* had failed on Linux, and no log of it was kept, so a mistake of the compiler or of clippy is likely.

Next step: read that run with `gh run view 53174998441 --log-failed`, mend what does not compile, take the line breaks that the step *Layout* prints, and push to `bug/old-projects` again. When `old_projects.rs`, `old_project.rs` and the tests in `converting.rs` pass on both systems, set row 21 of `docs/research/what-1.0-still-needs.md` to *Works*, with their names, and correct the counts at its top. Until then the row stays *None*.
