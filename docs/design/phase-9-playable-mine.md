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

`specs/mine/layout.txt`, 25 by 34 tiles of 3 m. Rows 0 to 20 are the mine, 2.5 m high: two mains joined by crosscuts, with dead-end panels off them, as in room-and-pillar plans. `#` rock, `.` tunnel, `o` tunnel with a ceiling lamp, `S` start, `L` lift (closed until its cage lands, then `C`), `G` generator (solid), `F` fuel can, `M` monster start. Rows run from +X (top) to -X, with x = 0 under row 21, columns along +Y; yaw 0 looks up the map.

Rows 21 to 32 are the way in, from `docs/research/chiflon-plan.md`: lamp room (`R`, `n` in front of the lamp racks), its door (`D` shut, `d` open), yard and shed (`a`, `h`, `x` solid), landing (`c`), stair (`v`, `r` solid beside it), vault (`A` over the last steps, `b`, `t` its foot). The surface floor is 5 m up and the stair takes three tiles to come down. `w` marks a weak roof, which becomes `*` when it falls; the arch `A` becomes `%`. `k` is a wrecked cart that blocks its tile. A new game starts at `S` in the lamp room; `Start::Underground` starts at the tile above `t`, 39 tiles from the lift.

Entities, spawned in this order: 0 player (`player`, `lamp`, `location`, `listener`), 1 monster (`monster`, `location`, `hearing`), 2 generator (`generator`, `location`), 3 lift (`hoist`, `crank`, `location`), then the fuel cans (`fuel_can`, `location`), and after the sound entities the door (`door`, `location`), one entity for each roof that can fall (`collapse`, `location`), the weak ones first and the arch last, and the surface's countdown (`timeline`, `location`).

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
| `Hold(bool)`, held | `{"type":"hold","on":true}` | E, sent with `Use` |

`Wind` is payload tag 6 in the input log and `Hold` is 7. Tags 0 to 5 are unchanged, so older logs still load, but the rules changed and their hashes no longer match.

Esc frees the mouse, Esc again quits.

## Rules

- The player starts without a lamp. `Use` within 60 cm of the `n` tile takes one, lit, and opens the door; near the shut door the prompt reads that a lamp is needed first.
- The generator burns no fuel until the player first reaches the foot of the stair. The monster cannot enter, see or hear the surface.
- Walk 4 cm a tick, run 7.5. The player is a 70 cm square that slides along rock.
- Noise uses `tickora_core::noise` with a monster hearing range of 24 m, and passes through rock, as Unreal's rule has it. Loudness: lamp click 0.1, walking step 0.15, picking up a can 0.2, the lit lamp 0.35 twice a second, pouring 0.5, winding 0.8 three times a second, running step 1.0, each half turn of the lift's crank 1.25, each stroke of the lift's bell 1.5, a blow of the pickaxe 1.375, a weak wall breaking 1.75, the generator starting 2, a falling roof 3. The running generator hums at 1, which the monster hears within 24 m. A noise of 0.75 or more is loud.
- The player is lit when the lamp is on and has charge, or when the generator runs and a ceiling lamp is within 4.5 m with a clear line, just inside the 5.2 m its light reaches.
- The monster sees the player with a clear line, inside a 120 degree cone, within 15 m when lit and 2.4 m when not.
- Monster modes: `patrol`, `investigate` the last heard noise (5 cm a tick), `hunt` while it sees the player and then to the last seen or heard place (5, faster than walking at 4 and slower than running at 7.5), `search` there, then `patrol`. It walks shortest paths over tiles. Within 110 cm with a clear line it catches the player.
- Generator running: it patrols unlit dead ends at 3 cm a tick without entering a tile a ceiling lamp lights, waits 2 seconds at each, and ignores noises that are not loud unless it is hunting. It crosses light only while hunting, investigating a loud noise, or walking back to an unlit dead end afterwards. It searches for 3 seconds. Where it hears the hum it draws 3 dead ends and takes the one nearest the generator, so after coming to the noise of the start it lurks in the dark near it.
- Generator off: it patrols at 4 cm a tick, waits half a second, picks each goal as the nearest to the player of 2 random tiles, investigates any noise and searches for 1.5 seconds.
- The generator starts running with 20 s of fuel and stops when dry. `Use` within 2 m of its tile's edge pours one carried can (60 s, up to 180 s in the tank) and starts it, or with no can switches it on or off. `Use` within 1.5 m of a can picks it up.
- `Use` within 2 m of the lift tile's edge rings for the cage if the generator runs; otherwise the prompt offers the hand crank. The bell strokes once and then three times in 2 s, then the cage travels for 12 s, only while there is power, with the player anywhere. It stays once it has landed, and stepping into it wins, with or without power: a counterweight does the rest, and a player whose last fuel brought it down is not stuck. A test holds the route against the starting fuel, so a run that never pours a can cannot win. After winning or losing, only `Restart` does anything.
- The crank is a hand winch on the post beside the gate. It turns while `Hold` is on, the player stands still in reach of the lift, the lamp is not being wound and the generator is off. The whole way takes 36 s, against 14 s with power, and it is heard 30 m away twice in 1.6 s. A ratchet keeps what was done when the player lets go, and the motor goes on from there if power comes back. No bell rings. Nobody without fuel is stuck: every combination of falls leaves the lift in reach.
- Timber props: two lie loose, at row 13, column 5 and row 8, column 7, and two weak roofs, at row 5, column 20 and row 6, column 16, start propped. A propped roof never cracks. A carried prop fills the right hand, so a can is out of view but kept; running, digging or cranking puts the prop down with a noise of 1.19. `Use` beside a cracked roof props it, even while it comes down. `Use` beside a propped roof knocks the prop out, and it falls 1 s later. Every combination of falls leaves the whole mine in reach.
- Coal to throw: piles at row 17, column 6 and row 7, column 15 never run out, and `Use` fills the pockets to 3 lumps. `Throw` (G) needs no prop in hand and no swing or winding under way; the lump leaves the hand 0.2 s later where the player then looks. Level, it lands about 4 tiles away, unless a wall stops it, with a noise of 1.44, heard 34 m away, and the monster goes to that place. A monster that sees the player does not care.
- The pickaxe leans on the wall at row 20, column 5. Once taken it hangs on the belt, so the lamp and the can stay in the hands. `Hold` beside a weak wall swings it, five blows of 0.8 s; a player who stops keeps the blows already struck. The wall at row 12, column 12 hides a store with two cans, and the one at row 14, column 10 is a shortcut. Until it breaks, a weak wall is rock to the player, the monster and the light. `Tools` leaves the pickaxe, the walls and the store out of the layout altogether.
- The way in: when the player first reaches the foot of the stair the arch cracks, and half a second later it falls. It cannot catch the player, even turning back at a run. From then on the vault is ordinary gallery: the monster hears and walks there. It makes no noise the monster hears; a growl answers from its direction 2.5 s later, and starts nothing.
- A weak roof only groans over a walk, and the prompt within 1.2 m says not to run. A running step under it cracks it, the prompt changes, and it falls 1.5 s later, long enough to walk clear. The rubble closes the tile for everyone. The noise is made on the side the monster can reach. A player whose centre is on the tile dies, `crushed`; one who only overlaps its edge is moved clear, and a monster under it steps out. After any ending a fall that has begun still lands and settles, so a crushed player sees the rubble come down and the view comes to rest. `Restart` puts the roofs back.
- Every combination of falls leaves the lift, generator, cans and monster connected, tested on the real map.
- Waiting on the surface: six slow bells at the start for the shift; after 90 s the bell of one and three, with a prompt to take a lamp or go down; after 150 s the arch cracks, the bell calls again and the stove goes out; after 210 s the arch cracks for 10 s and falls. That is long enough to run through from outside the lamp room door if the player starts within 3 s. The prompt says to go down until the end, or to take a lamp if they have none, and the arch never kills: if its time is up while the player is under it, it holds and carries them down into the vault at 12 cm a tick, then falls. A player still above it is `shut_out`: the mine closed without them, and nobody dies. Going down stops the count.
- The lamp holds 40 s of light and its brightness falls over the last 10 s, down to a quarter, then goes dark with the switch still on. Holding `Wind` refills it in about 4 s and stops the player running.
- `fuel_fraction` gives the tank, and `flicker_stage` reads rare at 30 s of fuel or less and heavy at 5 s or less.

## Sounds of the place

Above ground the wind plays in full, and fades with the height of the floor on the way down while the mine's own bed fades in. The closed arch lets a sixth of it through. The stove crackles in the lamp room until the second warning. Four tiles have a draught that whistles, `DRAUGHTS`, where the sacking hangs, and six are wet and drip when the player is within 10 m, `WET_TILES`, where the puddles lie, both in `grid.rs`. Their choices come from their own random stream, so nothing here moves the monster.

New sounds, all made by `tools/sfx_synth` from noise, tones and the CC0 recordings already credited: `roof_crack`, `roof_fall`, `bell`, `cage_lands`, `wind_loop`, `stove_loop`, `draught_loop`. A sound in `bake.json` may name its own `sample_rate` of 12, 16 or 24 kHz. The new ones do, and so do `mine_loop`, `far_thud`, `fuel_tone` and `rock_scrape`, which had next to nothing above it. That freed the room the new ones take under the 12 MB cap.

## Arms

`crates/tickora-mine/src/hands.rs` draws the arms from the rules state and the tick. The meshes come from `tools/meshkit/hands.py`, modelled around the eye at viewing distance and drawn at 0.34 of that size, which looks the same on screen and keeps every vertex within 35 cm of the eye. The player and lamp carry `gait`, `hurry`, `reach`, `ended` and `easing` for their motion. At the crank the right hand goes round with the handle, and a carried can sinks out of view. The beam starts at the lamp, pulls back when rock is close, and has a 30 cm shadow near plane so the arms cast nothing into it.

## Who owns which files

| Builder | Files |
| --- | --- |
| Rules | `crates/tickora-mine/src/{grid,monster,power,movement,sim,component}.rs`, `crates/tickora-mine-mcp`, `scenarios/mine-*.json` |
| Window | `crates/coal-mine`, `crates/tickora-app`, `crates/tickora-render` |
| Assets | `crates/tickora-mine/src/{look,sounds}.rs`, `specs/mine` except `layout.txt`, `assets/gen/mine`, `tools/`, `tests/tools/` |
