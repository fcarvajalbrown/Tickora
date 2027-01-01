# Water and swimming

A `water` is a box a maker places. Who walks in it is slowed, who is out of his depth swims, a meter for air falls while his eyes are under, light things float, and a script, a lift or a valve raises and lowers it.

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2 and Amnesia, [`LuxArea_Liquid.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/amnesia/src/game/LuxArea_Liquid.cpp) | A box whose top is the surface. It slows the player by one number (`PlayerSpeedMul`, 0.8), gives his steps the sound of its material, splashes by speed, and floats bodies by density with drag on movement and turning. Creatures in it get its step sound too | The box with its top as the surface, one set of numbers for player, creature and thing, steps and splashes by speed, drag on both |
| The same, `LuxPlayer.cpp`, `LuxMoveState_Normal.cpp` | No swimming and no breath: the player's code knows only "in water" and the slower walk | Slowed by depth here, and swimming on top |
| The same, [`MaterialType_Water.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/HPL2/core/sources/graphics/MaterialType_Water.cpp) | The room behind it bent by ripples, the room mirrored at half size, more of the mirror at a flat angle, waves by time. No view from under the surface | All four; the mirror is the one we have |
| Jolt, [`Body::ApplyBuoyancyImpulse`](https://github.com/jrouwe/JoltPhysics/blob/master/Jolt/Physics/Body/Body.cpp) | Lift by the submerged part of the shape, drag by speed, both at the middle of the submerged part, so a raft rights itself | Lift by the submerged share, at the middle of the body: simpler, and a thing does not right itself |
| Unreal, [character movement](https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/CharacterMovementComponent) | A volume with friction, a mode of movement for swimming and one number for how much a character floats | Swimming as its own way to move |
| Rust: [bevy_ahoy](https://docs.rs/crate/bevy_ahoy/0.2.0) | A character for Bevy that dives, moves slower in water and jumps out of it. It stands on Bevy and on physics in floating point | Nothing to take in: our state is whole numbers, hashed and without Bevy. One search found no Rust crate for floating alone |

So it is our own, after HPL2, on the physics, mirrors and glass the engine has. No crate and no file format is new.

## How he moves

| Where | What happens |
| --- | --- |
| Shallow | Walking, running, crouching and jumping lose up to `slows` percent, in proportion to the depth |
| Too deep to stand with his head out, 13 cm before he would float | He swims: 150 cm a second, 230 when running. He drifts up until his eyes are 12 cm above the water |
| He looks down more than 25 degrees and swims, or holds Crouch | He dives. Under water he swims where he looks |
| Jump | One stroke up |
| At an edge up to 70 cm above the water, pushing against it or with Jump | He climbs out, as over a `ledge`. A ladder works as on land |
| Crouched in shallow water | His head is under, and he needs air |

He swims upright, so a flooded passage needs 190 cm of height. Nothing of this is kept apart from his place and speed: whether he swims is worked out each tick.

Creatures walk in no deeper than `creatures_wade_to`. They lose speed as he does. What is too deep is worked out at eight heights of the water, so a creature may turn back an eighth of its height early. One that is caught by rising water walks out.

## How it looks

1. What lies in the water is the picture drawn so far, bent by the ripples and darkened by how far the light goes in it, red first.
2. The murk is lit by every lamp, with shadows, at 32 by 32 points of the surface.
3. The surface mirrors the room with the one mirror of the engine ([mirrors.md](mirrors.md)), when it is the largest in view. Else it takes the soft light of the room. The player's setting *Mirrors* switches it.
4. Lamps glint on seven ripples that move with the clock of the game. Ripples too fine for a pixel are left out.
5. From below, the room is seen through a round window overhead, and beside it only murk.
6. Under water he sees as far as `clear_to`, and from above half as far, because the light goes down and up again. The murk is faint before near things and darker with distance and depth, so walls and openings stand out from it.

Within 11 cm of the eye the surface is drawn a little lower, or the picture would cut a hole in it.

### Cost

`cargo run --release -p tickora-render --example water_cost -- 1920 1080`, six lamps with shadows, on an RTX 3060:

| View | Water | Mirror in it | Whole picture |
| --- | --- | --- | --- |
| No water | 0 | 0 | 0.84 ms |
| Water up to the far wall | 0.51 ms | 0.02 ms | 1.37 ms |
| The same, mirrors off | 0.54 ms | 0 | 1.33 ms |
| Water over the whole view | 0.56 ms | 0.00 ms | 1.95 ms |
| From under the surface | 0.19 ms | 0 | 0.70 ms |

The mirror is cheap here because the scene is small; in a full room it costs what mirrors.md measured.

None was measured on a GTX 1080. It needs nothing that card lacks. A scene without water pays nothing.

## Limits

- He swims upright.
- Particles and glass in the water are drawn over it, as if they were not in it.
- Water is not seen in a mirror, nor in other water.
- Two waters beside each other at one height share the mirror; at different heights the larger one has it.
- A thing floats by its middle: it bobs and does not right itself. The pieces of what broke are not moved by water.
- A creature sees and hears a diver as if he were above the water, but his strokes are a quarter as loud while his eyes are under.
- No stream, no splash to be seen, no ring where something falls in.

## What a level without water pays

Nothing: no component, no hash, no save differs. `water` keeps `share`, `goal` and whether he is in it.

Air is a meter of the project, `meters/breath.meter.json` in the starter. A meter that water moves is taken into a game only when one of its joined levels has water, or it would change the hashes of the others.

## The sample room

`flooded_room` in the starter: a shore, a shallow part, a deep pool, a wall that reaches into the water, a lever that lets the water rise, a lamp it puts out, one beyond the wall that burns under water to swim towards, a light and a heavy crate, and a hunter that the lever wakes. It is a blockout.

## Next step

1. Real sounds: a stroke, a step in shallow water, a splash, a drip, the room as heard from under water. They shift the recorded hashes once.
2. Rings and a splash where something falls in, from particles.
3. Particles and glass under the surface.
4. His answers in `notes/overnight-decisions.md`, "Water and swimming".
