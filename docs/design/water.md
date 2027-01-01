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

## What a level without water pays

Nothing: no component, no hash, no save differs. `water` keeps `share`, `goal` and whether he is in it.
