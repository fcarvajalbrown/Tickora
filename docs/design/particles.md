# Particles

Dust, smoke, steam, sparks, drips and embers: placed emitters whose particles are only seen. The first plan is in `surfaces.md` ("Particles") and `bunker-air.md` ("Dust and drips"); this page is what was built.

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2, `ParticleEmitter_UserData.cpp` | A `.ps` file lists emitters: most particles at once, particles a second, respawn delay, start volume, speed, acceleration, life, size and colour over life, fade near the ends. Every particle is moved every frame with random numbers all systems share | Its settings. Not its moving: the picture would depend on every frame before it |
| HPL3 | Soft particles; dust in a box wrapped round the eye; "overdraw is the main bottleneck" | Soft edges, fading before the eye and in the distance |
| The Bunker, one wing (`bunker-study.md`) | 48 systems, 47 of them dust in the light of a lamp: 80 specks and 5 clouds each | The preset `dust`, laid around a beam |
| Unreal | Presets from which a maker begins; bursts; a player's quality setting that lowers counts | All three |

Fyrox, `bevy_hanabi` and Effekseer were turned down in `surfaces.md`: tied to their engines, stepped, or not in Rust. So this is our own.

## In a level

Six kinds of the engine, `dust`, `smoke`, `steam`, `sparks`, `drips`, `embers`, are built on the kind `particles`, as a game builds its own kinds. Each has the same 31 settings with its own defaults. A maker picks one under *Add > Particles* and changes what he likes; the arrow back at a setting returns it to the preset. A game makes its own preset with a kind file `"from": "smoke"`. No new file format.

```json
{ "id": "dust-ds11", "kind": "dust", "at": [420, 250, 160], "set": { "size": [190, 190, 310] } }
```

A function says `object("Torn cable").burst()`, `.switch_on()`, `.switch_off()`; graphs have the same boxes. `burst` works while the emitter is off, and an emitter with `amount` 0 only bursts. `objects.md` lists every setting.

## How it is worked out

- **A place on the clock, not a step.** Each emitter has `amount` slots. A slot lives, pauses and lives again; the number of the round and the slot give every random number. The place after `t` seconds has a formula, with drag and gravity. So any tick can be drawn alone, and the same tick and seed give the same picture.
- **The clock** counts the ticks in which the level moved. It stands still while a note stops the world.
- **On, off, burst.** The level remembers the last four times an emitter was switched and its last eight bursts. A particle is there if it was born while the emitter was on. This is saved, never hashed. After an update of the game (ADR 0029) only on or off is kept.
- Nothing in the simulation can ask where a particle is.

## How it is drawn

`renderer/particles.rs`, after fog and before bloom, in one draw call for the whole picture:

1. The processor lists the particles in sight, nearest first, keeps 4,096 and turns the list round, so the farthest is drawn first. All emitters share the list, so smoke of one lies right over smoke of another.
2. The vertex stage lights each corner between the middle and the edge: every lamp with cone, pattern and one shadow tap, the point lights, and the bounced light from above and below. Then fog and fog areas.
3. The pixel stage has a round speck or a puff made of noise. It fades before surfaces, from depth. What is behind a wall is skipped by the depth test.

`hides` goes from adding light (0) to covering (100) in one blend, so nothing changes between particles. One narrower than 1.5 pixels is drawn that wide and as much weaker, so dust does not flicker. None is nearer than 10 cm to the eye.

It needs no compute shader and nothing a GTX 1080 lacks.

## Limits

| Limit | Value |
| --- | --- |
| One emitter | 512 in the air, 512 in a burst; the editor refuses more |
| One picture | 4,096; the farthest are left out |
| The player's setting *Particles* | All, or Half: every emitter gives half as many |

## Cost

Budget: 1.5 ms on a GTX 1080 at 1920x1080; none was measured. **On an RTX 3060, share of the card:** 500 specks of dust 0.01 ms, 4,000 of dust with 8 lamps 0.02 ms, 480 puffs of smoke 1.18 ms. The processor lists and records 4,000 specks in 1.7 ms and 500 in 0.3 ms. The dust room: 0.04 ms, at the slowest 1% 0.20 ms.

On a card, nothing on the screen:

```
cargo run --release -p tickora-render --example particle_cost -- 1920 1080
cd templates/starter
cargo run --release -- --headless --mute --start dust_room --measure 20 --windowed-size 1920x1080
```

The first gives the share of the card for five cases. In the second, `gpu_particles` is the row to read.

## What it does not do

- Bounce, or land: a drop ends with its life or under the floor. A splash is another emitter.
- Show a maker's own picture. It would need sorting by picture, or one sheet for all; see `notes/overnight-decisions.md`.
- Light the room: `glow` lights only itself.
- Haze of a beam that lies before smoke is covered by it.
- In the editor the air stands still until Play.

## Tests

`tickora-render/tests/particles.rs`, `tickora-objects/tests/particles.rs`, `starter/tests/dust_room.rs`, the tests in `particles.rs` of the renderer, and `scenarios/dust_room.json`.
