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
| `<game>.exe`, or `<game>` on Linux | The game. On Windows it opens no console window |
| `<game>.com`, Windows only | The game for a terminal. `.\<game> --help` finds it before the `.exe`, waits for the game, prints what it says and passes on its exit code. It has no icon of its own, and opening it with the mouse shows a console window, so `README.txt` tells the player which of the two is the game |
| the tool server | The MCP server and scenario runner of the game |
| `README.txt` | How to start, the game's own `--help`, where its files are, how to register the server |
| `CREDITS.md` | The makers of the sounds and pictures |
| `licences/` | The licences of the engine and the notices of every Rust crate in the programs, of the Rust standard library and of the font |
| `assets/` | Only for a game that loads its files from a folder |
| `tickora.json`, `levels/`, `kinds/`, `scripts/` | Only for a game with levels in files; `kinds/` and `scripts/` only when it has any |
| `package.json` | Name, version and revision, which the server's `doctor` compares with its own |

A game's credits are packed as written. The archive names the engine and where its code is, and holds its licences in `licences/tickora`; [LICENSING.md](../LICENSING.md) says which one a game needs. The command stops when a crate ships no licence text it can use, and when a program holds a folder name of the computer it was built on.

Building the same commit again on the same computer, with the same toolchain, gives the same archive byte for byte. Another toolchain, folder or version of Python's zlib can change it.

## What a game can set

In its `Cargo.toml`. Every line is optional:

```toml
[package.metadata.tickora]
title = "The Drowned Chapel"
credits = "assets/CREDITS.md"
server = "drowned-chapel-mcp"
host = "drowned-chapel"
```

`credits` is relative to the game's folder. `server` is the program with the tool server, by default the game's name with `-mcp`. `host` is the simulation the server opens first, needed only when it has several. The icon is `icon.ico` in a new game, put in by its `build.rs`.

## Check an archive

```
python -I tools/package/smoke.py target/package/coal-mine-0.7.0-windows-x86_64.zip
```

This unpacks it into a temporary folder with a space and an accent in its name and runs the programs from another folder, with an empty home folder and only the system's own folders on the path. It opens no window and plays nothing. It checks the files, `--help`, the server's `doctor`, a headless `--measure`, and a session that the packaged server plays and the packaged game replays.

It cannot check what needs a desktop: the window, the sound device and the message box.

## On GitHub

The workflow `package` (`.github/workflows/package.yml`) is started by hand from the Actions page. It packages the coal mine and the starter game on Windows and Ubuntu 22.04, uploads the archives as workflow artifacts and smoke tests them on fresh machines. It makes no tag and no release.

A Linux program needs a glibc at least as new as the one it was built with, so build on an old system. 22.04 has 2.35.

## Where a game keeps its files

A release build keeps settings, sessions and `log.txt` in the player's data folder:

| System | Folder |
| --- | --- |
| Windows | `%LOCALAPPDATA%\Tickora\<game>` |
| Linux | `$XDG_DATA_HOME/tickora/<game>`, normally `~/.local/share/tickora/<game>` |

`--data <folder>` puts them elsewhere. A debug build uses `work/` in the working directory, and so does a release build when the system names no such folder.

Files an older build left in `work/` are still found: settings are read from `work/settings.txt` until the new folder has its own, and `--replay <name>.tkil` looks in the data folder and then in `work/sessions/`.

The tool server only reads files inside the folder it is started in. To hand it a session, play with `--data work` from that folder, or copy the `.tkil` and the `.txt` there.

## When something goes wrong

The game writes each problem to `log.txt`, which starts again with each run. When it cannot start or has to stop, it says why in plain words: in the terminal if there is one, otherwise in a message box. Windows shows it through PowerShell, Linux through zenity, kdialog or xmessage, whichever is installed. A missing sound device is only noted, and the game plays on.
