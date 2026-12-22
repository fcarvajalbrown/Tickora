# Phase 9: a playable coal mine

Written overnight on `overnight/playable-mine` with Felipe's leave to decide; every decision is in `notes/overnight-decisions.md`.

## Crates

- `crates/tickora-mine` (library): the whole game as a `Sim` in fixed point, plus what is derived from its state: `look::scene3` and the sound bank. Depends on core, audio and render. No window, no clock, no JSON.
- `crates/tickora-mcp`: `MineHost` in `src/mine.rs` and `"host": "mine"` in scenario files. Input JSON is parsed here.
- `crates/coal-mine` (binary): window, input, wall clock, audio device, session files. Decides only how many ticks to run and which commands enter them.

## Loop (HPL3)

`coal-mine` turns wall time into 60 Hz ticks. Each tick: commands gathered since the last tick go into the `InputLog`, `Runner::step` runs, the mixer renders that tick's 800-sample block to the audio device. Then one frame is drawn from `look::scene3(mine, tick, eye)`, with the eye's location interpolated between the last two ticks. At most 5 ticks per frame; time beyond that is dropped. Nothing flows from the window, renderer or audio device into the sim except commands.

A session is its seed, its tick count and its input log. Replaying those headless must give the same state and replay hashes. Restart is a command, so one log covers every attempt.

## World

`specs/mine/layout.txt`, 25 by 22 tiles of 3 m, 2.5 m high: two mains joined by crosscuts, with dead-end panels off them, as in room-and-pillar plans. `#` rock, `.` tunnel, `o` tunnel with a ceiling lamp, `S` start, `L` lift, `G` generator (solid), `F` fuel can, `M` monster start. Rows run from +X (top) to 0, columns along +Y; yaw 0 looks up the map. Shortest way to the lift: 39 tiles.

Entities, spawned in this order: 0 player (`player`, `lamp`, `location`, `listener`), 1 monster (`monster`, `location`, `hearing`), 2 generator (`generator`, `location`), 3 lift (`location`), then the fuel cans (`fuel_can`, `location`).

## Input

| Command | JSON | Key |
| --- | --- | --- |
| `Move { forward, right }`, held until changed, each -1 to 1 | `{"type":"move","forward":1,"right":0}` | W A S D |
| `Run(bool)`, held | `{"type":"run","on":true}` | Shift |
| `Look { yaw, pitch }`, hundredths of a degree, relative; positive yaw right, positive pitch up | `{"type":"look","yaw":9000,"pitch":0}` | Mouse |
| `Lamp`, toggles | `{"type":"lamp"}` | F |
| `Use` | `{"type":"use"}` | E |
| `Restart` | `{"type":"restart"}` | R |

Esc frees the mouse, Esc again quits.

## Rules

- Walk 4 cm a tick, run 7.5. The player is a 70 cm square that slides along rock.
- Noise uses `tickora_core::noise`: walking steps 0.15 loud, running steps 1.0, the lit lamp 0.35 twice a second. Monster hearing range 24 m, so 3.6 m, 24 m and 8.4 m. Noise passes through rock, as Unreal's rule has it.
- The player is lit when the lamp is on, or when the generator runs and a ceiling lamp is within 4.5 m with a clear line, just inside the 5.2 m its light reaches.
- The monster sees the player with a clear line, inside a 120 degree cone, within 24 m when lit and 2.4 m when not.
- Monster modes: `patrol` between lamp tiles picked by the sim's rng (3 cm a tick), `investigate` the last heard noise (5), `hunt` while it sees the player and then to the last seen or heard place (6, slower than running at 7.5), `search` there for 3 seconds, then `patrol`. It walks shortest paths over tiles. Within 110 cm with a clear line it catches the player.
- The generator starts running with 60 s of fuel and stops when dry. `Use` within 2 m of its tile's edge pours one carried can (45 s, up to 180 s in the tank) and starts it, or with no can switches it on or off. `Use` within 1.5 m of a can picks it up.
- Standing on the lift tile wins. After winning or losing, only `Restart` does anything.

## Arms

`crates/tickora-mine/src/hands.rs` draws the arms from the rules state and the tick. The meshes come from `tools/meshkit/hands.py`, modelled around the eye at viewing distance and drawn at 0.34 of that size, which looks the same on screen and keeps every vertex within 35 cm of the eye. The player and lamp carry `gait`, `hurry`, `reach`, `ended` and `easing` for their motion. The beam starts at the lamp, pulls back when rock is close, and has a 30 cm shadow near plane so the arms cast nothing into it.

## Who owns which files

| Builder | Files |
| --- | --- |
| Rules | `crates/tickora-mine/src/{grid,monster,power,movement,sim,component}.rs`, `crates/tickora-mcp`, `scenarios/mine-*.json` |
| Window | `crates/coal-mine`, `crates/tickora-render` |
| Assets | `crates/tickora-mine/src/{look,sounds}.rs`, `specs/mine` except `layout.txt`, `assets/gen/mine`, `tools/`, `tests/tools/` |
