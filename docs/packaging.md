# Packaging a game

One command turns a game into an archive a player can unpack and open:

```
python -I tools/package/package.py crates/coal-mine
```

The argument is the folder of the game, the one with its `Cargo.toml`. It works for the coal mine and for any game made with `tickora-new`. It packages for the system it runs on: a `.zip` on Windows, a `.tar.gz` on Linux. The archive goes into `package/` inside the game's target folder, or into `--out <folder>`. `-j N` limits cargo to N processes. The command needs Python 3.11 or newer and nothing from `tools/requirements.txt`.

On Windows without the Visual Studio tools, run it through `bash tools/build/gnu-env.sh`. On Linux it needs the headers of ALSA (`libasound2-dev`) and udev (`libudev-dev`) and `pkg-config`, because the package always has sound and hears controllers. The `alsa` and `controllers` features stay off for other builds.

## What is inside

| File | What it is |
| --- | --- |
| `<game>.exe`, or `<game>` on Linux | The game. On Windows it opens no console window, and the answer to an option typed in a terminal shows in a small window; `.\<game> --help \| more` prints it in the terminal |
| the tool server | The MCP server and scenario runner of the game |
| `README.txt` | How to start, the game's own `--help`, where its files are, how to register the server |
| `CREDITS.md` | The makers of the sounds and pictures |
| `licences/` | The licences of the engine and the notices of every Rust crate in the programs, of the Rust standard library and of the font |
| `assets/` | Only for a game that loads its files from a folder, and in it only what the engine reads. The command lists what it left out |
| `tickora.json`, `levels/`, `scripts/`, `kinds/`, `items/`, `meters/` | Only for a game with levels in files; all but `levels/` only when it has any |
| `package.json` | Name, version and revision, which the server's `doctor` compares with its own |

A game's credits are packed as written. The archive names the engine and where its code is, and holds its licences in `licences/tickora`; [LICENSING.md](../LICENSING.md) says which one a game needs. The command stops before it builds when a level, item, kind or meter names a model or sound that the game does not have. It also stops when a crate ships no licence text it can use, and when a program holds a folder name of the computer it was built on.

Building the same commit again on the same computer, with the same toolchain, gives the same archive byte for byte. Another toolchain, folder or version of Python's zlib can change it.

## What a game can set

In its `Cargo.toml`. Every line is optional:

```toml
[package.metadata.tickora]
title = "The Drowned Chapel"
folder = "Drowned Chapel"
credits = "assets/CREDITS.md"
server = "drowned-chapel-mcp"
host = "drowned-chapel"
also = ["voices/*.csv"]
kit = "../../assets/gen/mine_kit"
```

`folder` is the name of the player's folder, by default the title; see "Where a game keeps its files" below. `credits` is relative to the game's folder. `server` is the program with the tool server, by default the game's name with `-mcp`. `host` is the simulation the server opens first, needed only when it has several. `also` names files inside `assets` that the engine does not read but your own code does; without it they are left out. `kit` names a folder of pieces outside the game's own `assets` folder; only the coal mine uses it, see below. The icon is `icon.ico` in a new game, put in by its `build.rs`.

### The kit of the coal mine

The new walls of the mine belong in `assets/gen/mine_kit`, as plain files. The game finds them there without a setting, in the repository and beside its program in an archive. `TICKORA_MINE_KIT` names another folder, for makers. Where there is no folder the mine is drawn with its old walls, and the archive promises nothing.

When the folder is there, the archive takes it along and `package.json` says how many files it holds. `smoke.py` counts them again, and asks the packed game how many pieces it found of those its map needs. One lost file fails the check.

## Check an archive

```
python -I tools/package/smoke.py target/package/coal-mine-0.7.0-windows-x86_64.zip
```

This unpacks it into a temporary folder with a space and an accent in its name and runs the programs from another folder, with an empty home folder and only the system's own folders on the path. It opens no window and plays nothing. It checks the files, that nothing else is in the folder, that the Windows programs need no library a new Windows lacks, `--help`, the server's `doctor`, a headless `--measure`, and a session that the packaged server plays and the packaged game replays.

To play recordings of your own as well, make them with `--record <scenario files> --recordings <folder>`, and check another copy of the game, on another computer if you like, with `--recordings <folder>`. `--clean` refuses a computer that has Rust.

It cannot check what needs a desktop: the window, the sound device and the message box.

## On GitHub

The workflow `package` (`.github/workflows/package.yml`) is started by hand from the Actions page, or with `gh workflow run package.yml --ref <branch>`. It packages the coal mine, the starter game and a new game made with `tickora-new` on Windows and Ubuntu 22.04 and keeps the archives with the run for three days. Then it plays them on computers that have neither the repository nor Rust: Windows with Rust taken off, and the plain images of Ubuntu 22.04 and Debian 13. Recordings made on each system must end with the same hashes on both. The sizes are on the summary page of the run. It makes no tag and no release. [design/packages.md](design/packages.md) says why it is built this way and what is missing.

A Linux program needs a glibc at least as new as the one it was built with, so build on an old system. 22.04 has 2.35.

## Where a game keeps its files

A release build keeps settings, sessions and `log.txt` in the player's data folder:

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\<folder>` |
| Linux | `$XDG_DATA_HOME/<folder>`, normally `~/.local/share/<folder>` |

The folder has the name the player knows: `Game::FOLDER`, which is the title unless the game says otherwise, without the characters a folder cannot have. It must agree with `folder` in `Cargo.toml`, or with `title` when there is no `folder`, because `README.txt` tells the player; `smoke.py` checks it.

**Do not change it once somebody has played.** A new title without a fixed `FOLDER` is a new, empty folder, and the saves stay unseen in the old one. `tickora-new` writes both names into a new game once, so only the title changes later. A game made before that needs the two lines with the title it had. The name must not be a folder that Windows or another program owns in the same place: a new game called `temp`, `microsoft`, `packages`, `programs` or `tickora` gets "Game" behind it.

`--data <folder>` puts them elsewhere. A debug build uses `work/` in the working directory, and so does a release build when the system names no such folder.

Older builds used `Tickora/<game>` in the same place. When the new folder is not there yet, everything in the old one is copied to it, with the times of the files, and the old folder is never changed. If the copy fails, the game goes on in the old folder and tries again at the next start. `log.txt` says which of the two happened.

Files an older build left in `work/` are still found: settings are read from `work/settings.txt` until the new folder has its own, and `--replay <name>.tkil` looks in the data folder and then in `work/sessions/`.

The tool server only reads files inside the folder it is started in. To hand it a session, play with `--data work` from that folder, or copy the `.tkil` and the `.txt` there.

## When something goes wrong

The game writes each problem to `log.txt`, which starts again with each run. When it cannot start or has to stop, it says why in plain words: in the terminal if there is one, otherwise in a message box. Windows shows it through PowerShell, Linux through zenity, kdialog or xmessage, whichever is installed. A missing sound device is only noted, and the game plays on.
