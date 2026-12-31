# Jumping and crouching in a new game

The mover of `tickora-physics` could do both; the starter did not use it. This page says what the starter does with it, where each number comes from, and what is still to be chosen. The body itself is in `physics.md`.

## What Amnesia does

HPL2 is the public source of Amnesia: The Dark Descent. The Bunker's numbers are read from its scripts.

| Where | What it does | What was taken |
| --- | --- | --- |
| `cLuxMoveState_Normal::OnCrouch`, HPL2 | One press goes down, the next stands up. No setting to hold it | One press, as the default |
| `SetCrouch`, HPL2 | Tries five places 1 cm apart before he stands up | In the mover already |
| `SetCrouch`, HPL2 | The head goes down at 1.3 m a second and up at 1.6 | 1.3 m a second both ways |
| `OnRun`, HPL2 | Who starts to run while he walks stands up | The same, when one press crouches |
| `Jump`, HPL2 | Stands up first, then jumps | The same. Where he cannot stand he stays down and does not jump |
| `UpdateJumpAndGroundCheck`, HPL2 | A jump goes higher while the key is held | Not taken: every jump is the same |
| `LuxInputHandler.cpp`, HPL2 | Space and left control; A and B on a controller | The keys, and B. A is *Use* in our first layout, so there the right shoulder jumps |
| `FootSound`, HPL2 | Its own sound of a sneaking step; a landing sounds like a running step | Our walking step at half the volume; the landing as there |
| Sounds for creatures, The Bunker | Sneaking step 2 m, walking 3 m, running 10 m. A landing 1.2 times the step | Crouched steps carry two thirds as far as walking ones. A soft landing is 1.2 times a walking step, a hard one 1.2 times a running step |
| Class of a sneaking step, The Bunker | -1: creatures ignore it | Not taken: a creature within 1.6 m hears it |
| `iLuxEnemy`, HPL2 | It sees a crouched player without a lantern half as far | Not taken, open below |

Whether The Bunker offers to hold the key was not found in four searches. Its page of controls lists crouch on left control and jump on Space.

## The rules as built

- The wish to crouch is part of the player's `mover`, and in the hash only while it is there. So a game in which nobody crouches has the hashes it had before.
- The size changes at once, the eyes follow. The lamp, the hand and what it holds go with the eyes.
- `crouch` off under a low roof is a wish too: he stands up as soon as there is room.
- Taking hold of a ladder ends crouching. A jump on a ladder lets go of it.
- A landing is heard from 17% of a running step after a jump on the flat to 120% after a fall of 3 m. Before, every fall of more than 11 cm was as loud as a running step.
- A creature looks at the eyes and the chest where they really are. Before, it looked at 165 and 100 cm above his feet, and so would have seen a crouched player over a crate.
- Its own eyes are 165 cm up, so from near it looks down over a low wall. Crouched eyes are at 95 cm: with a player 60 cm behind a wall and the creature as near on the other side as it can stand, he is covered from about 135 cm of wall on.
- A creature still walks only where it can stand upright, so it does not follow into a low passage.

## For Felipe to choose

The first option of each is built.

| Choice | Options | How to undo it |
| --- | --- | --- |
| How crouching begins | One press / held | `hold_to_crouch` in `Settings::default` |
| Whether a creature hears crouched steps | Within 1.6 m / never, as in The Bunker | `CROUCHED_LOUDNESS` in `tuning.rs` |
| Whether a creature sees a crouched player less far | No, only what he is behind hides him / half as far without a lamp, as in HPL2 | |
| How loud a landing is | By the depth of the fall, between the two numbers of The Bunker / 1.2 times the step he was in | `landing_loudness` in `tuning.rs` |
| How high he jumps | 46 cm, as in `rooms` / higher while the key is held, as in HPL2 | `JUMP_CM_PER_SECOND` |
| Jump on the first controller layout | Right shoulder / A, and *Use* elsewhere | `LAYOUTS` in `game.rs` |
| The sound of a crouched step | The walking step at half the volume / a recording of its own | `CROUCHED_STEP_VOLUME` |
| Where the passage is | A small level of its own / a part of the cellar, with new hashes for its recorded games | Delete `drop_room` |

## Tests

`starter/tests/jump_and_crouch.rs` plays the rules above, but for the ladder and for creatures at a passage, and `scenarios/drop_room.json` is the way over the gap, down the drop and through the passage.
