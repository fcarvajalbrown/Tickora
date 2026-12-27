# Finished games: what a player gets

How a game made with Tickora becomes a folder that starts on a computer without Rust and without the engine's repository. How to use it is in [packaging.md](../packaging.md); this page says why it is so, what was measured and what is still open.

Asked for in [engine-1.0-answers.md](../research/engine-1.0-answers.md): "an `.exe` plus pack files, as in UE4", with encryption "off unless a developer switches it on".

## How Amnesia does it

Read in Frictional's public source of Amnesia: The Dark Descent, and in the folder of The Bunker.

| Question | Amnesia | Where |
| --- | --- | --- |
| Where are the game's files? | Loose, in folders beside the program. `resources.cfg` lists the folders to search | `LoadResourceDirsFile` in `HPL2/core/sources/resources/Resources.cpp` |
| Is there a pack file? | No: `FileSearcher.cpp` searches folders and has no pack reader. The Bunker, too, has its shaders, scripts, settings and maps as readable files in `core/`, `script/`, `config/` and `maps/` | `HPL2/core/sources/resources/FileSearcher.cpp` |
| Is anything encrypted or checked? | No content is encrypted. One test build hides the name of its settings file and checks the checksums of a few files | `LuxBase.cpp`, `gv_main_init_str` and `GetFileCRC` |
| Where do saves and settings go? | The user's own folder, never the game's | `GetSystemSpecialPath(eSystemPath_Personal)` in `LuxBase.cpp` |

Loose files are also what lets players make custom stories, which Tickora wants. So the package of today, loose files beside the program, is Amnesia's way. One pack file is Unreal's.

## What is in a package

A game whose files lie in folders, such as the starter:

- the game and its tool server. One program has the game's name: a second one for terminals, a `.com`, was in the archive before, and Windows can show both under the same name
- `tickora.json`, `levels/` with their scripts and solid shapes, `scripts/`, `kinds/`, `items/`, `meters/`
- from `assets/`, only what the engine reads: models, pictures, materials, sounds and their lists
- `CREDITS.md`, `README.txt`, `licences/` and `package.json`

The coal mine holds its files inside its program, so its package has no `assets/` and no `levels/`.

Two checks, written apart from each other so that one mistake does not hide in both:

- **Too little.** `missing_files` in `package.py` reads every level, item, kind and meter and stops the packaging when one names a model or sound that is not there, before anything is built.
- **Too much.** `stray_files` in `smoke.py` looks at the unpacked folder and refuses every file that is not on its own short list: source, notes, tools, scenarios and hidden files are not.

`tests/tools/test_package.py` runs both over the starter with each push to `ci`, and the workflow runs them over the real archives.

## How it is proven

`.github/workflows/package.yml` has two kinds of job.

1. **Build,** on Windows and on Ubuntu 22.04. It packages the starter, the mine, and a new game that `tickora-new` makes beside the engine, then lets the packaged tool servers play nine scenarios, both ways out and ways to lose among them, and keeps the recordings.
2. **Play,** on computers that never see the repository. On Windows, Rust is taken off first; on Linux the job runs in the plain images `ubuntu:22.04` and `debian:13` with only Python, a software graphics driver and the two libraries the readme names. `smoke.py --clean` stops if it finds `cargo`, `rustc` or a `Cargo.toml` around it. It unpacks each game into a folder with a space, an apostrophe and an accent in its name, starts it from another folder with no window, and replays the recordings of **both** systems. Each must end with the same hashes.

The archives stay with the run for three days and are published nowhere.

## How large it is

Measured on GitHub's builds of commit 70e4d502. The command prints this table for every game.

| | Starter, Windows | Starter, Linux | Mine, Windows | Mine, Linux |
| --- | --- | --- | --- | --- |
| Archive | 20.6 MB | 21.0 MB | 105.5 MB | 105.7 MB |
| Unpacked | 55.0 MB | 54.2 MB | 147.6 MB | 146.4 MB |
| The game | 22.9 MB | 23.9 MB | 70.1 MB | 70.9 MB |
| The tool server | 23.5 MB | 21.9 MB | 74.1 MB | 72.4 MB |
| Models, pictures and sounds beside it | 4.6 MB | 4.6 MB | in the programs | in the programs |
| Levels and their solid shapes | 0.6 MB | 0.6 MB | in the programs | in the programs |
| Notices | 3.0 MB | 3.1 MB | 3.0 MB | 3.1 MB |

- **The starter is nearly all program.** Its own content is 5 MB. A game of this kind grows with its models and sounds, not with the engine.
- **The mine is nearly all content, and it is there twice,** once in the game and once in the tool server. Leaving the server out of the player's archive would take away about half.
- **Its three creatures take the most:** their files are about 36 MB of the 70 in each program, most of it the bump and colour pictures. The rest of the mine's files are about 19 MB.

## Encryption and one pack file

| Part | State |
| --- | --- |
| A pack format | Exists: `crates/tickora-assets/src/pack.rs`, and the program `tickora-pack`. It holds models, pictures and sounds, has a checksum over everything, and gives the same `AssetSet` as the folder. No game uses it yet |
| Games that read a pack | Missing. The starter and `rooms` open the folder `assets` in `assets.rs`, and once more in `level.rs` for the solid shapes |
| Levels, scripts, items, kinds and meters in a pack | Missing. `tickora-project` reads them from folders only |
| Encryption | Missing. Nothing encrypts, and there is no key |

## Open choices

Each was taken so that work could go on, and is Felipe's to change.

| Choice | Options | Taken, and why | Amnesia | Undo |
| --- | --- | --- | --- | --- |
| Loose files or one pack | loose files; one pack for `assets`; everything in one pack | Loose, as it was: custom stories and mods need files a player can read, and it works today. The answer for 1.0 asks for pack files, so this is not finished | Loose | Build the missing rows above |
| Files in `assets` the engine does not read, such as `.blend` or notes | pack everything; leave them out and say so; stop | Left out and listed. A game that reads its own kinds of file names them with `also` in its `Cargo.toml`, as Unreal's list of additional folders to package does | Not known: its build tools are not public | `is_game_asset` in `package.py` |
| A level that names a file the game lacks | warn; stop | Stops, before building. A player would see the striped cube in place of the model | `LoadXmlDocument` writes an error to the log and returns nothing | `missing_files` in `package.py` |
| Clean computers for the test | GitHub's machines as they are; the same without Rust, and plain Linux images | The second. GitHub's machines have Rust and many libraries on them, which hides what a player lacks | Not known | `package.yml` |
| The tool server in the player's archive | keep it; leave it out | Kept, as before: an agent can play the finished game, and the check uses it. It doubles the mine's download, so this is worth an answer before the first one goes out | The Dark Descent has no such program | `built_programs` in `package.py` |
| How long archives are kept | 1 to 90 days | 3 days | | `retention-days` in `package.yml` |
