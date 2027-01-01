# Ropes, chains, carts and trolleys

A `rope` hangs, swings, carries a thing and is pulled. A `cart` rolls on `rail` points, and a `trolley` on its own wheels. The settings are in [objects.md](objects.md), "Ropes, rails and carts".

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2, [`PhysicsRope.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/HPL2/core/sources/physics/PhysicsRope.cpp), [`VerletParticle.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/HPL2/core/sources/physics/VerletParticle.cpp) | A rope is a row of points that keep their distance (Verlet), three rounds a tick, 0.1 percent damping, asleep after three checks without movement. A body on it is pulled by a force that grows with the distance. Its collision code is there and switched off. A motor winds it to a wanted length, at a speed by the way left, between two ends. Another mode lets it run with a growing speed (`UpdateMotorAndAutoMove`) | The points, the damping, the sleep, the two ways of winding |
| Amnesia, [`LuxArea_Rope.cpp`](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/HEAD/amnesia/src/game/LuxArea_Rope.cpp) | A place, a node for its end, a body at either end, a length that may wind by itself, with a sound. Which levels use it, and for what, is in the game's files, which were not looked at | The same settings |
| The same, chains of things | Bodies joined one to another; the hand skips what has two joints ([wiki](https://wiki.frictionalgames.com/page/HPL2/TDD/Entity_Types)) | Not taken: a light link between heavy things stretches, and each link is a body to solve |
| The same, things on rails | None found. `MoveObject` slides or turns a thing on one axis by script; `Push` drags a heavy thing. HPL3's wiki has no rail either | Our own cart |
| Box2D, and [Rapier's `RopeJoint`](https://docs.rs/rapier3d/0.18.0/rapier3d/dynamics/struct.RopeJoint.html) | A joint with a longest distance, and nothing between its ends | The same joint holds the load here |
| Our solver | `crates/tickora-solver/src/joint/`: distance, hinge, slide, ball, weld, motor, parallel. The distance joint has a longest length | Used for the load. It has no joint along a path |

So: HPL2's points for what is seen, and the solver's own distance joint for the weight. HPL2's force by distance lets a heavy load sag and bounce; a joint does not. Rapier and Bullet use floats and cannot serve hashed state (ADR 0001). No crate and no file format is new.

## The rope

1. It has a point every 10 cm, at most 60. Each tick the points fall and keep their speed less `slows`, then 12 rounds bring them back to their distance. In the tests a swinging rope of 200 cm is never longer than 212.
2. Points stop at the level, doors and lifts, and slide on them. They pass through loose things.
3. Who walks into it pushes it aside, creatures too.
4. A thing it `holds` hangs on a distance joint. The rope only follows it.
5. Asleep after a second in which no point moved 0.04 cm in a tick. It wakes when somebody is in it, when its end moves, or by the hand.
6. Held, the point nearest the view follows the hand. Farther than the rope allows, its place comes down by up to `gives`, and at 80 percent of that it tells `pulled`, once until it has gone back to 40. It slips out of the hand 60 cm beyond.
7. `cut` parts it at `cuts_at`; both parts stay. `drop` lets go of the far end.

## The winch

A rope with `winds_to` can be wound.

1. A wheel that `drives` it says how far: shut is the whole `length`, open is `winds_to`. The rope follows at `winds_at`, so a fast hand waits for a slow winch.
2. Without a wheel, `wind_up` and `let_out` start it and hold it at the end, `stop` ends either. A lever calls them by its events `pulled` and `pushed_back`, as a script or a graph does.
3. Let go, it holds. With `runs_back` its load pulls it out, faster and faster up to that speed, and turns the wheel back, until the load lies on something. A locked wheel holds.
4. A load that is caught under something stops the winding; nothing is torn.
5. The distance joint is made shorter a little each tick, and the points come nearer to each other. Their number stays.
6. After an update of the game the load starts again where it was placed, and the winch winds itself back to where it was. It tells `fully_wound` again then.

## The track and the cart

- Rails are joined by `next`. Between two points the track bends so that it passes each in one direction; heights go straight from point to point. Curves want a point every few metres.
- A cart knows its place on the track and its speed along it. It is moved by the solver as a body of its own will, as a lift is, so it carries things and him and never leaves the rails.
- Each tick: the slope, then the hand or the shoulder, then what it loses by rolling and braking.
- Before it moves, its box is tried 2 cm ahead. A wall, a door, a creature or the player stops it. A loose thing or another cart takes its share of the speed by weight, and the cart waits until the thing moves.
- Weight on a cart does not make it heavier.
- He pushes by walking against an end, up to 300 N, or takes hold with Use and pulls or pushes, up to 700 N and 200 cm a second.
- A switch does not move while a cart stands on it. A cart that comes from the side the switch is not set to moves it.
- Creatures hear it every third of a second as it rolls, louder the faster. The places on the floor that a cart covers are closed to them, so they walk round.

## The trolley

A loose thing on four wheels without friction. Under each wheel a push holds it back: ahead by `rolls` of its weight, and at the back wheels sideways by `grips`. So it steers as a shopping cart does. Pulled, it follows at up to 200 cm a second. A tipped one does not roll.

## State, saves, hashes

`rope`, `rail` and `cart` are components. The joint is saved as `physics_tied`, only when something hangs. A level without them has no component, hash or save that differs. After an update of the game (ADR 0029) a rope keeps whether it is cut or has let go, a switch its side, a cart its place and brake; a loose thing and a trolley start again.

## Cost

`cargo run --release -p tickora-objects --example ropes_cost`, a tick with nothing else in the level, on a Ryzen 5 5500. Awake, all of them are stirred every two seconds:

| Things | | Median ms | 99th percentile ms |
| --- | --- | --- | --- |
| Ten chains of 200 cm | asleep | 0.003 | 0.003 |
| | awake | 0.321 | 0.335 |
| Five carts | asleep | 0.003 | 0.003 |
| | awake | 0.048 | 0.056 |
| Both | asleep | 0.006 | 0.008 |
| | awake | 0.371 | 0.406 |

Most of a rope's share is its points looking for solid things. A rope that moves is drawn from a mesh made again in each picture; at rest it is kept. The time of a picture was not measured.

## Limits

- Ropes do not touch loose things, each other, or themselves, and nobody climbs them.
- A rope cannot tie two things together, nor a cart; a cart cannot be towed or coupled.
- A wound rope has no drum: it gets shorter at its place.
- A rope between two fixed ends should not be wound shorter than the way between them: it then only stays tight.
- A lamp cannot hang on a rope yet.
- A rail may have two ways out or two in, not both.
- The bends of a track do not lean.
- The *Add* menu of the editor now fills a window 960 high to the last line. The next kind needs a menu that scrolls or more groups.

## The sample room

`rail_room` in the starter, a blockout: a tub on a ramp with a lever for its brake, a switch with a lever, a flat cart to ride that a bell rope sends off, a trolley with a crate, a loose rope in the way, a slack one along the wall, a chain with a crate that a lever drops, a winch with a wheel that lifts a stack of crates off the door of a store, and a hunter that wakes at the noise.

## Next step

1. A lamp on a rope, whose light moves with it.
2. Real sounds: a rolling loop, a chain, a creak. They shift the recorded hashes once.
3. His answers in `notes/overnight-decisions.md`, "Ropes and carts".
