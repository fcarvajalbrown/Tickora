# Phase 9: a playable coal mine

Written overnight on `overnight/playable-mine` with Felipe's leave to decide; every decision is in `notes/overnight-decisions.md`.

## Crates

- `crates/tickora-mine` (library): the whole game as a `Sim` in fixed point, plus what is derived from its state: `look::scene3` and the sound bank. Depends on core, audio and render. No window, no clock, no JSON.
- `crates/tickora-mine-mcp`: `MineHost` in `src/lib.rs`, `"host": "mine"` in scenario files and the binary that serves it, over `crates/tickora-mcp`. Input JSON is parsed here.
- `crates/tickora-app` (engine library): window, wall clock, audio device, session files. Decides only how many ticks to run. See `app-crate.md`.
- `crates/coal-mine` (binary): the mine's keys, menus, HUD, settings and graphics presets on top of it. Decides which commands enter the ticks.

## Loop (HPL3)

`tickora-app` turns wall time into 60 Hz ticks. Each tick: commands gathered since the last tick go into the `InputLog`, `Runner::step` runs, the mixer renders that tick's 800-sample block to the audio device. Then one frame is drawn from `look::scene3(mine, tick, eye)`, with the eye's location interpolated between the last two ticks. At most 5 ticks per frame; time beyond that is dropped. Nothing flows from the window, renderer or audio device into the sim except commands.

A session is its seed, its tick count and its input log. Replaying those headless must give the same state and replay hashes. Restart is a command, so one log covers every attempt.

## World

`specs/mine/layout.txt`, 25 by 34 tiles of 3 m. Rows 0 to 20 are the mine, 2.5 m high: two mains joined by crosscuts, with dead-end panels off them, as in room-and-pillar plans. `#` rock, `.` tunnel, `o` tunnel with a ceiling lamp, `S` start, `L` lift, `G` generator (solid), `F` fuel can, `M` monster start. Rows run from +X (top) to -X, with x = 0 under row 21, columns along +Y; yaw 0 looks up the map.

Rows 21 to 32 are the way in, from `docs/research/chiflon-plan.md`: lamp room (`R`, `n` in front of the lamp racks), its door (`D` shut, `d` open), yard and shed (`a`, `h`, `x` solid), landing (`c`), stair (`v`, `r` solid beside it), vault (`A` over the last steps, `b`, `t` its foot). The surface floor is 5 m up and the stair takes three tiles to come down. `w` marks a weak roof, which does nothing yet, and `k` a wrecked cart that blocks its tile. A new game starts at `S` in the lamp room; `Start::Underground` starts at the tile above `t`, 39 tiles from the lift.

Entities, spawned in this order: 0 player (`player`, `lamp`, `location`, `listener`), 1 monster (`monster`, `location`, `hearing`), 2 generator (`generator`, `location`), 3 lift (`winch`, `location`), then the fuel cans (`fuel_can`, `location`), and after the sound entities the door (`door`, `location`).

## Input

| Command | JSON | Key |
| --- | --- | --- |
| `Move { forward, right }`, held until changed, each -1 to 1 | `{"type":"move","forward":1,"right":0}` | W A S D |
| `Run(bool)`, held | `{"type":"run","on":true}` | Shift |
| `Look { yaw, pitch }`, hundredths of a degree, relative; positive yaw right, positive pitch up | `{"type":"look","yaw":9000,"pitch":0}` | Mouse |
| `Lamp`, toggles | `{"type":"lamp"}` | F |
| `Use` | `{"type":"use"}` | E |
| `Restart` | `{"type":"restart"}` | R, paused or after an ending |
| `Wind(bool)`, held | `{"type":"wind","on":true}` | R during play |

`Wind` is payload tag 6 in the input log. Tags 0 to 5 are unchanged, so older logs still load, but the rules changed and their hashes no longer match.

Esc frees the mouse, Esc again quits.

## Rules

- The player starts without a lamp. `Use` within 60 cm of the `n` tile takes one, lit, and opens the door; near the shut door the prompt reads that a lamp is needed first.
- The generator burns no fuel until the player first reaches the foot of the stair. The monster cannot enter, see or hear the surface. A player can therefore wait there in safety, until a later wave closes the way back.
- Walk 4 cm a tick, run 7.5. The player is a 70 cm square that slides along rock.
- Noise uses `tickora_core::noise` with a monster hearing range of 24 m, and passes through rock, as Unreal's rule has it. Loudness: lamp click 0.1, walking step 0.15, picking up a can 0.2, the lit lamp 0.35 twice a second, pouring 0.5, winding 0.8 three times a second, running step 1.0, the winch 1.25 twice a second. The generator makes none. A noise of 0.75 or more is loud.
- The player is lit when the lamp is on and has charge, or when the generator runs and a ceiling lamp is within 4.5 m with a clear line, just inside the 5.2 m its light reaches.
- The monster sees the player with a clear line, inside a 120 degree cone, within 24 m when lit and 2.4 m when not.
- Monster modes: `patrol`, `investigate` the last heard noise (5 cm a tick), `hunt` while it sees the player and then to the last seen or heard place (6, slower than running at 7.5), `search` there, then `patrol`. It walks shortest paths over tiles. Within 110 cm with a clear line it catches the player.
- Generator running: it patrols unlit dead ends at 3 cm a tick without entering a tile a ceiling lamp lights, waits 2 seconds at each, and ignores noises that are not loud unless it is hunting. It crosses light only while hunting, investigating a loud noise, or walking back to an unlit dead end afterwards. It searches for 3 seconds.
- Generator off: it patrols at 4 cm a tick, waits half a second, picks each goal as the nearest to the player of 3 random tiles, investigates any noise and searches for 1.5 seconds.
- The generator starts running with 20 s of fuel and stops when dry. `Use` within 2 m of its tile's edge pours one carried can (60 s, up to 180 s in the tank) and starts it, or with no can switches it on or off. `Use` within 1.5 m of a can picks it up.
- `Use` within 2 m of the lift tile's edge starts the winch if the generator runs; otherwise it clicks dry and the prompt reads that the lift has no power. The winch runs while the generator does and the player stays within that reach, keeps its progress when it stops, and needs `Use` to start again. After 25 s of running the player wins. The starting fuel is less than that, so a run that never pours a can cannot win. After winning or losing, only `Restart` does anything.
- The lamp holds 40 s of light and its brightness falls over the last 10 s, down to a quarter, then goes dark with the switch still on. Holding `Wind` refills it in about 4 s and stops the player running.
- `fuel_fraction` gives the tank, and `flicker_stage` reads rare at 30 s of fuel or less and heavy at 5 s or less.

## Arms

`crates/tickora-mine/src/hands.rs` draws the arms from the rules state and the tick. The meshes come from `tools/meshkit/hands.py`, modelled around the eye at viewing distance and drawn at 0.34 of that size, which looks the same on screen and keeps every vertex within 35 cm of the eye. The player and lamp carry `gait`, `hurry`, `reach`, `ended` and `easing` for their motion. The beam starts at the lamp, pulls back when rock is close, and has a 30 cm shadow near plane so the arms cast nothing into it.

## Who owns which files

| Builder | Files |
| --- | --- |
| Rules | `crates/tickora-mine/src/{grid,monster,power,movement,sim,component}.rs`, `crates/tickora-mine-mcp`, `scenarios/mine-*.json` |
| Window | `crates/coal-mine`, `crates/tickora-app`, `crates/tickora-render` |
| Assets | `crates/tickora-mine/src/{look,sounds}.rs`, `specs/mine` except `layout.txt`, `assets/gen/mine`, `tools/`, `tests/tools/` |
