# The developer console

A line of text over the running game that goes to places, gives things, calls what a level can do and shows what is hidden. It is in every game while it is made, and not in the finished one unless its project says so.

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2 and Amnesia, [`LuxDebugHandler.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/amnesia/src/game/LuxDebugHandler.cpp) | No line to type. A window with check boxes and buttons: frames a second, the player, entities, sounds and script output; load and reload a map, go to a start, fly, fast forward | The same things to do, as commands. Its list decided ours |
| Quake, [`console.c` and `cmd.c`](https://github.com/id-Software/Quake/tree/master/WinQuake) | The key left of 1 drops a console over the top half. History, completion with Tab, one line adds a command. Cheats are `god`, `fly`, `noclip`, `give`, `map` | The key, the place, the names a maker knows already, one line for a new command |
| Source, [developer console](https://developer.valvesoftware.com/wiki/Developer_Console) | The same, with a list of what fits under the line, `ent_fire` to call an input of a named object, and off until a setting or a start option allows it | `act` is `ent_fire`. Names are offered while typing |
| Unreal, [console commands](https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-console-variables-and-commands) | `slomo`, `stat fps`, `show collision`, left out of a shipping build | Left out when built, not only locked |

It is our own, after Quake, because it has to speak through the recorded inputs of our games. No crate and no file format is new.

## How it works

1. The console belongs to the window of a game (`tickora-app/src/console.rs`), so a game that knows nothing of it has the commands about time, drawing and the log.
2. While it is open, pressed keys and mouse buttons go to it and not to the player. Keys that are let go still reach the game, so nobody walks on for ever. The mouse still turns the view, and the game runs on.
3. A line about the world becomes an input, `Command::Console(Line)`, like a step or a jump. The recording keeps its text, and a replay does the same again.
4. The simulation answers in the same tick, and the console prints it.

| Changes the world, and is recorded | Changes only what is shown or how fast it runs, and is not |
| --- | --- |
| `level` to a joined level, `go`, `give`, `take`, `act`, `run`, `value`, `meter`, `fly`, `noclip`, `freeze`, a game's own commands | `time`, `pause`, `step`, `stats`, `show`, `log`, `mistakes`, `help`, `clear`, `close` |

`read`, `where` and `objects` are recorded too, though they change nothing.

**Where a recording does not replay from its first tick:** `level` to a level that no exit leads to ends the recording and begins a new one in that level. Time that stands or runs slower does not change a recording: it has the same ticks.

`fly`, `noclip` and `freeze` are part of the hashed state and of a save. They last over a door and end with a new game. A game where nobody used them has the hash it had before.

## Left out of a finished game

`tools/package/package.py` builds with `TICKORA_CONSOLE=off` unless `tickora.json` has `"console": true`. Then `IS_BUILT_IN` is false when the program is compiled, and the compiler leaves out what stands behind it: the key does nothing and is not on the page of controls, and a recorded line is refused. The packer looks for the greeting of the console in both programs and stops when it finds it. With `"console": true` the `README.txt` of the package tells the player about it.

A recording in which the console was used is therefore not read by a finished game without it.

## Limits

- It is in English.
- A command that a game adds in Rust has to begin with a look at `IS_BUILT_IN`, as `words` and `hear_the_console` of the starter do, or its words stay in the finished program, where nothing calls them.
- It opens while the game is played, not in a menu or after the end.
- In the editor's Play, Esc ends the game also while the console is open. The key that opened it closes it.
- While time does not run as usual there is no sound.
- The lines of `show` are drawn through walls.
- The history is forgotten when the program ends.
- The memory on Windows is asked of `tasklist`, every 2 seconds and only while `stats` is on.
- A command on a stopped game takes one tick.

## Next step

Felipe's answers in `notes/overnight-decisions.md`, "The console, stick and zoom".
