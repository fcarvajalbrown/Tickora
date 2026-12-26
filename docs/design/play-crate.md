# tickora-play: reusable horror gameplay

`crates/tickora-play` holds the gameplay pieces that were written for the mine and are not about the mine. It depends on `tickora-core` and `tickora-audio` only: no renderer, window, clock or JSON. `tickora-mine` is its first user. `tests/night_garden.rs` in the crate is a second, tiny game with another legend, tile size and tuning.

## Pieces

| Module | What it gives |
| --- | --- |
| `grid` | `Legend` of `Cell`s chosen by the game (blocks walking, blocks sight, marks, exactly one per map, floor height), `Grid` with paths, line of sight and cells that change |
| `door` | `Door`: a tile that opens by becoming another cell, with a swing counted in ticks for the view. Numbers in `DoorTuning` |
| `collapse` | `Collapse`: a roof tile that stands, cracks for some ticks, then becomes another cell. Numbers in `CollapseTuning`. A roof can be propped, which also stops a fall, and the prop knocked out again |
| `hoist` | `Hoist`: a lift called by a signal of strokes, that travels only with power and stays once it has arrived. `Hoist::haul` moves it without a call or power. Numbers in `HoistTuning` |
| `crank` | `Crank`: turned while held, with a clank every so many ticks and a pull on whatever it drives. It keeps its place when let go. Numbers in `CrankTuning` |
| `breach` | `Breach`: a grid tile broken open by blows while the swing is held. Each swing has a strike moment, blows are kept when it stops, and the last one changes the tile. Numbers in `BreachTuning` |
| `load` | `Load`: a count of one kind of thing carried, with a limit the game sets |
| `toss` | `Toss`: a thrown thing. It flies, bounces off walls and stays under the roof in fixed point, lands, rests and goes. The game makes the noise where it lands. Numbers in `TossTuning` |
| `timeline` | `Timeline`: a clock over a list of ticks and cues, for countdowns and warnings |
| `mover` | `Mover` with yaw, pitch and held movement; collision that slides along walls; footfalls. Numbers in `MoverTuning` |
| `stalker` | `Stalker`: patrol, investigate, hunt, search. Numbers in `StalkerTuning` |
| `hunter` | `Hunter` with its `Director` (`docs/design/creatures.md`). It walks any `Place`, as `Stalker` does |
| `place` | `Place`: the ground a creature walks, a `Grid` of tiles or the points that physics finds |
| `tree` | `Node`: a behaviour tree of facts and acts. `choose` gives the first act whose facts hold |
| `hunter` | `Hunter`: what a creature does by `HUNTER_TREE`, from its own senses and the director's orders. Numbers in `HunterTuning` |
| `director` | `Director`: counts menace, sends the hunter to an area or calls it off, and opens tricks. Numbers in `DirectorTuning`. It knows where the player is; the hunter never does |
| `light` | Which tiles a marked lamp cell lights |
| `charge` | `Charge`: something that drains and is refilled, with stages for warnings |
| `interact` | `Spot`s within reach, the choice between them by rank and distance, and `Prompt` text with whether Use does anything. `looked_at` chooses by the middle of the view instead, for rooms made of models |
| `occlusion` | `GridOccluder`: sound is muffled by blocked sight and by how much longer the way round is |

`Mover`, `Stalker` and `Charge` are ECS components, so a new game can insert them as they are. The mine keeps its own `Player`, `Lamp`, `Generator` and `Monster` components, whose names, fields and hash order are fixed by its scenarios, and converts at the call.

`Senses::drone` is a steady noise the stalker hears, from `stalker::hears_drone`. It never interrupts what the stalker does. When a patrol goal is due, the stalker draws `drone_picks` places it could go to and takes the one nearest the drone. With `drone_picks` at 0 it ignores drones.

A stalker is shy while `Senses::shunned_light` is given and bold while it is `None`. Shy, it patrols dark dead ends, keeps out of the light and ignores quiet noise; bold, it prowls toward the quarry and answers any noise. Its hearing range is the `Hearing` component of `tickora-core`, not a tuning number.

A mover may be wider than a tile and may step further than one in a tick: every tile it covers is checked, and a step longer than a tile is taken in parts.

## Floor heights

A cell has a `Floor`: `at_height(cm)` for a level floor, `sloping()` for a ramp, `level_with_neighbour()` for a cell that can stand anywhere, such as a start. `Grid::floor_height(x, y)` answers in fixed point. A slope runs along x between the level floors at the two ends of its run of tiles, so a stair of any length needs no numbers of its own. Movement, sight and paths stay flat: height is only read, by the game for where things stand and by the view for the eye.

`Grid::closed_off(symbol, |tile| ...)` is a copy with some tiles turned into another cell. The mine gives its monster a copy where the surface is rock, so the monster has no path to it and no sight of it, with no rule in the stalker.

## Cells that change state

A state is a cell of its own in the legend, so a door is two cells:

```rust
Cell::wall(b'|').marked(&["gate"]),
Cell::open(b'/').marked(&["gate"]),
```

`grid.set_cell(tile, b'/')` opens it. Walking, sight, paths, marks and occlusion follow at once.

- `Grid::hash_changes` writes every changed cell and writes nothing while the map is as it was parsed. The mine already calls it in `hash_state`, so its first changing cell is hashed with no further work and today's hashes stay the same.
- `Grid::undo_changes` gives the parsed map back. The mine calls it on restart.
- Lit tiles are worked out once and kept by the game. After a change that affects sight or lamps, call `light::lit_tiles` again. In the mine that is the `lamplight` field.
- A stalker whose target can no longer be reached gives up at once: from Hunt or Investigate it goes to Search, and on Patrol it picks another target. It hunts again when it senses the quarry and has a way to it.
- Nothing pushes a body out of a cell that closes on it. The game decides what happens to whoever stands there. `mover::clear_of` moves a body that only overlaps the edge out by the shortest way; the mine uses it for falling roofs, and moves its monster to the next tile.
- `exactly_one` is checked when the map is parsed, not after a change.
- `Grid::with_origin_row` names the row whose lower edge is x = 0. Rows added below it get negative x and every existing coordinate stays. This is what the surface rows of `docs/research/chiflon-plan.md` need.

The mine's lamp room door is the first user: `Door::open` sets the cell, and the grid's changes are hashed from then on.

## Decisions, and how to reverse them

- **The mine keeps a thin `Grid` around the engine's**, so `Grid::mine`, `Grid::parse(text)` and `is_rock` still work and `look`, `hands`, `creature` and `objects` needed no edit. Reverse: replace the wrapper with a function that returns `tickora_play::Grid`, and call `blocks_sight` instead of `is_rock`.
- **No default tunings.** Every game states its numbers, so a change in the engine cannot quietly alter a game. Reverse: add `Default` for the tuning structs.
- **Legends are written in Rust, not in a file.** Marks are static strings. Reverse: make `Cell::marks` owned strings and read them from a file.
- **It depends on `tickora-audio`** for the `Occluder` trait and for the sine table that turns yaw into a heading. Moving the table to `tickora-core` would leave only occlusion needing audio.

## Checking that the mine did not change

`cargo run --release -p tickora-mine --example replay_fingerprint [seeds]` plays the mine with random commands and prints the replay and state hash of each seed. Save the output before a refactor and compare it after. Together with `tickora-mine-mcp scenario --json scenarios/mine-*.json`, compared the same way, it covers all the rules that scenarios reach.
