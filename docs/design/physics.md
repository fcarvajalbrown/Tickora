# 3D collision and physics

**Approved to build once the research below is in and this document follows it. Nothing here is built yet.** Felipe chose this as the next large piece for 1.0: free-form rooms, stairs and ledges first, then objects you can grab, drag and throw. An ADR follows only after Felipe approves the direction.

## Felipe's answers so far

- **Solver:** he chose our own fixed-point one if the web research supported it, and left the final call to that research. It points to porting `fixed3d`, a fixed-point Box3D, to Rust instead of starting from nothing; see `docs/research/physics-solver.md`. The sections below still describe the older plan until the shapes research is in.
- **Shapes:** every collision shape Unreal Engine supports, not only boxes, after a second wide search (128 searches). The shapes part of this document is out of date until it is rewritten from that.
- **Where first:** the small `rooms` game, then a review with Felipe, and only then the mine.
- **How much belongs to 1.0:** open. It is part of a larger discussion on making Tickora as usable as Unreal Engine 4, Blueprints included.

Words used below: a *body* is anything that moves or can be hit, a *collider* is its simplified shape, a *tick* is one simulation step (60 a second), a *solver* is the code that stops bodies from passing through each other.

## What the player gets

1. Rooms of any shape, with slopes, stairs, ledges and low passages. The player slides along walls, climbs steps, jumps, falls, crouches, and cannot stand up under a low roof.
2. Boxes, bricks, bottles and barrels that fall, tumble, stack and come to rest. The player picks them up, turns them, drags the heavy ones and throws them.
3. Doors, drawers, levers and wheels that follow the mouse while the button is held.
4. Things that hit the floor make noise, and the creature comes to look.
5. A creature that walks the same rooms, and that a closed door slows down.

## Recommendation in short

- Write our own small fixed-point solver in a new crate, `crates/tickora-physics`, with no dependency, following the published Box3D method and using the MIT sources as reference.
- Build walking in free-form rooms first; it needs no solver and is playable at step 5 of 15.
- Leave the tile grid and the mine as they are until the new code has proved itself in a small room of its own.

## What Frictional does

HPL3 is closed. Three sources stand in for it: Frictional's HPL3 wiki, the released HPL2 code of Amnesia: The Dark Descent (GPL, read for behaviour only, nothing copied), and Frictional's posts. HPL2 behaviour is labelled as such; it is good evidence for HPL3, not proof.

| Topic | Behaviour | Source |
| --- | --- | --- |
| Player size | 70 cm wide, 190 cm standing, 120 cm crouching, eye 10 cm below the top | HPL3 [1] |
| Doors | Doorway 150 x 250 cm; door 130 x 245 cm, never under 110 x 230 so the AI fits | HPL3 [1] |
| Stairs | Steps of about 25 cm. A stair is the wiki's own example of where characters should get a slope as collider | HPL3 [1] [2] |
| Level colliders | Made from the mesh itself; a simpler hidden mesh replaces it where needed, and one kind stops characters only | HPL3 [2] |
| Object colliders | As few simple shapes as possible; very thin boxes behave badly and can fall through floors | HPL3 [1] |
| Body | An upright cylinder that is moved, tested and pushed back out; at most 45 degrees without sliding; falls no faster than 30 m/s | HPL2 [3] |
| Steps | A ray ahead finds the step, the body must fit on top, then it rises at a set speed; default limit 20% of its height | HPL2 [3] |
| Crouch | A second, shorter body. To stand, the tall one must fit, trying four 1 cm nudges | HPL2 [3] [4] |
| Ledges | HPL2 grabs a ledge ahead; HPL3 has marked *climb* and *crawl* areas and ladders | HPL2 [4], HPL3 [5] |
| Grab | The body keeps its distance and turn relative to the camera, pulled there by a force with a limit. Its weight counts as a tenth, it ignores the player, heavy things slow the walk, it drops if it gets too far. Hold distance 1.0 to 2.2 m, scroll steps 15 cm | HPL2 [6] [7] |
| Throw | Speed is reset, then one push along the view; letting go caps the speed instead | HPL2 [6] [7] |
| Drag | For things too heavy to lift: force where you hold it, and the player can walk no faster than the object moves | HPL2 [8] |
| Doors, levers, drawers | While held, the mouse stops turning the camera and drives the hinge or slider speed. A door let go within 10 degrees of shut clicks shut | HPL2 [7] [9] [10] |
| Prop types | Grab, push, slide, swing door, lever, wheel, tear and others carry on | HPL3 [11] |
| Impact sound | Each surface has sounds by minimum hit speed, and at most 6 impacts play within 0.4 s | HPL2 [12] |
| Standing on things | The character moves with the body under its feet, and its weight presses on that body where it stands. The landing push was switched off in the code as "very unstable" | HPL2 [3] |
| Muffling | If something blocks the ray to a sound, its volume fades to a fixed share set for that sound | HPL2 [27] |
| Hearing | A heard sound arrives with a volume and a place; over the enemy's threshold it goes there to investigate | HPL2 [13] |
| Paths | Nodes laid on a 40 cm grid by casting rays down, pushed 40 cm off walls, linked where rays as wide as the enemy find the way clear; HPL3 keeps path nodes and an area that generates them | HPL2 [14], HPL3 [15] |

Players report that in the Bunker breaking doors is loud, a thrown bottle distracts the Beast and a brick breaks a wooden door [16] [17]; its control list includes jump and lean [18]. Not found after repeated searches: HPL3's step limit, its object noise values and whether its enemies use anything besides path nodes. Those numbers below are ours.

Frictional's own warning: small differences at the start of a physics puzzle can end very differently, and avoiding puzzles that can no longer be solved was the hard part [19]. Exact replay removes the first problem for tests; the second stays a level design rule (last section).

## Own solver or an existing one

ADR 0001 is binding: hashed state is fixed point (`Fx`), and floats are never written back into it. Versions, licences and sizes were read from crates.io and the repositories while writing this.

| Option | Licence | Same result everywhere | Fits ADR 0001 | Cost of choosing it |
| --- | --- | --- | --- | --- |
| Own crate, fixed point | Ours | By construction: integers only | Yes | We write and maintain it; fewer features; slower than float |
| `box3d-rust` 0.5.0, port of Box3D | MIT | Claims bit-exact f32 results, tested against the C code [20] | No | Very new, nine versions so far. About 71,000 lines, no run-time dependency, 46 lines with `unsafe` |
| `rapier3d` 0.36.1 | Apache-2.0 | Yes with `enhanced-determinism` on IEEE 754 platforms, and only if callers avoid `f32::sin` and the like [21] | No | Mature, 2.6 million downloads. About 59,000 lines plus `parry3d` (42,000) and a dozen direct dependencies |
| `alice-physics` 3.1.0 [26] | AGPL-3.0 or commercial | Claims so, 128-bit fixed point | Nearly (other format) | The licence does not fit an engine meant as MIT OR Apache-2.0 |
| `fixed3d`, C fork of Box3D in Q48.16 | MIT | Yes | Nearly (other format) | C code behind `unsafe`, which the workspace forbids. Useful as reference |

What speaks against our own: Box3D's author argues floats are enough for identical results if one avoids fused multiply-add and the system's trigonometry, and warns that fixed point is slower and harder to write [22]. The `fixed3d` authors say most people should use Box3D, and measured theirs at 2.2 times its run time [23]. A crate would also give us hulls, joints and years of polish on day one.

What decides it for us:

- A float crate means a new ADR replacing part of 0001, float bits in the state hash and trust in every future compiler. ADR 0001 rejected that risk by name.
- Our need is small: one upright walker, up to a few dozen boxes, one-axis joints. Doors and drawers do not need a general joint solver (below).
- The method is published, and both reference sources are MIT, so porting a routine is allowed with its notice kept.

**A prototype tried it.** About 200 lines in the ignored `work/` folder, using the `Fx` format and 128-bit products: box against box, friction, four substeps, sleeping. A 5-box stack, 100 kg on 5 kg, and piles of 16, 32 and 64 boxes all came to rest and slept, though not without overlap (second table). Places, turns and speeds after 90 and after 600 ticks were bit-identical on Windows and on Linux, there at two optimisation levels.

| Scene, first 90 ticks | Our prototype, median per tick | `box3d-rust`, same boxes |
| --- | --- | --- |
| 16 boxes | 0.18 to 0.21 ms | 0.02 ms |
| 32 boxes | 0.52 to 0.64 ms | 0.04 to 0.06 ms |
| 64 boxes | 1.1 to 1.5 ms | 0.09 to 0.13 ms |

Four runs on a Ryzen 5 5500 while other builds were running, so these are noisy: single ticks reached 1.4 to 5.7 ms in the prototype and up to 2.4 ms in the crate. The prototype is about ten times slower than the finished float engine. It is untuned, tests every pair, allocates every tick and still works out its constants in floats; `fixed3d` shows that fixed point itself need not cost more than two to three times. It has no level mesh, no joints and no protection for fast objects, so it shows that the approach can work, not that the crate is done.

**Boxes sink into each other more than I would like.** The same scenes, same weights and spins, run for 600 ticks. Each cell is the deepest overlap at any time, then the deepest once at rest, in cm. 0.5 cm at rest is on purpose, because it keeps contacts steady.

| Scene | Prototype | With three changes | `box3d-rust` |
| --- | --- | --- | --- |
| 5-box stack | 0.7, 0.7 | 0.7, 0.7 | 0.2, 0.2 |
| 100 kg on 5 kg | 1.1, 1.1 | 1.1, 1.1 | 1.6, 0.6 |
| 16 boxes | 1.6, 0.5 | 0.3, 0.3 | 1.7, 0.0 |
| 24 boxes | 2.2, 0.8 | 2.3, 0.7 | 4.0, 1.2 |
| 32 boxes | 2.9, 0.8 | 2.5, 0.8 | 4.0, 1.2 |
| 64 boxes (start 1.0 overlapped) | 5.8, 1.1 | 3.8, 1.1 | 7.0, 0.6 |

- The three changes are Box3D's turning contact points and stiffer contacts against things that do not move, and looking for contacts as far ahead as the pair can travel in a tick. They mostly help while things fall and do nothing for the 1.1 cm at rest. With 24 boxes the median went from 0.27 to 0.40 ms a tick to 0.33 to 0.49 ms, over five runs on a busy machine. This version was run on Windows only.
- Eight substeps instead of four cost roughly twice the time and did not help reliably, and solving the lowest contacts first did not either. So the depth is not solved by tuning these.
- A finished engine sinks as deep while piles fall, so this does not speak against our own solver. The checks of steps 7 and 8 are set from this table: at rest 1 cm, or 1.5 cm under a load ten or more times heavier or in a pile of more than 32; while falling 3 cm with up to 24 boxes.
- **It matters for thin things.** A box 3 cm thick can be pushed through in a heavy pile. Step 8 therefore also checks that no centre ends up inside another box or behind a wall. The rule for levels is that small props are not buried under heavy ones.

**Way back.** Games see only `tickora-physics`: spawn a body, move a walker, cast a ray, read impacts. If step 8 misses its limits, a crate can replace what is behind that, after a new ADR.

## Numbers and limits

Units stay as they are: centimetres, X forward, Y right, Z up, `Fx` with 32 fraction bits (one step is 0.0023 nanometres). Speeds are cm per second, masses kg.

| Quantity | Limit | Why it is safe |
| --- | --- | --- |
| Level | +/-131,072 cm on each axis (2.6 km across) | 49 of 63 bits in `Fx` |
| Level vertices | On a grid of 1/256 cm, stored as `i32` | 25 bits; every edge and normal is an exact integer |
| Triangle edge | 4,096 cm on each axis; the builder splits longer ones | Edge 20 bits, normal 41 bits |
| Walker or ray on a triangle | Distances taken relative to the triangle, one move at most 256 cm. The walker's edges are small whole numbers, so directions stay exact | Largest numerator 89 bits, 121 after the shift by 32; `i128` holds 127 |
| Turned box on a triangle: contacts and the path of a fast one | Every test direction is first brought to length 1 in `Fx` (see below) | Largest numerator 79 bits, 111 after the shift. With unscaled directions it would be 98 and 130, which does not fit |
| Body reach, centre to farthest corner | 260 cm, joined boxes included | |
| Speed | 3,000 cm/s falling or thrown, as HPL2; hard cap 5,000 | A squared length in raw units needs 92 bits |
| Turning speed | 47 rad/s, an eighth of a turn per tick as in Box3D, and no corner faster than 1,500 cm/s from turning. That is 43 rad/s for a 40 cm crate and 5.8 for the longest body | 38 bits; times the reach 78. One substep turns at most 0.2 rad, where the simple turning formula is off by under 0.001 rad |
| Mass | 0.05 to 1,000 kg | The hardest push, 1,000 kg stopped from 8,000 cm/s at a 260 cm lever, needs all 63 bits; it is the tightest value stored in `Fx` |
| Box half size | 1.5 to 150 cm | |
| Inverse inertia | Own type, `i64` with 52 fraction bits, never hashed because it is constant | With 32 bits, a 1,000 kg box would keep only about 8 significant bits; with 52 it keeps 28 |

- **Why scaled directions are safe for turned boxes.** The direction from a box edge and a triangle edge has 54 bits. Its squared length has 106, so its length is right to the last bit, and the division needs 86. The result is rounded, but both shapes are measured along the same rounded direction, so a gap found along it is a real gap. Only the last digits of the depth change. Edges closer to parallel than one part in 1,000 are skipped, as the prototype does; the face directions cover them. Triangle normals get the same treatment when the level is built.
- Products are `i128`, lengths use the integer square root, rotations are quaternions normalised after every substep, and sines come from the table that already exists in `tickora-audio`, which moves to `tickora-core`.
- `Fx` saturates and never wraps. Loading refuses a level or body outside the limits and names it. At run time a body that leaves the level is stopped, put to sleep and reported as `lost`; reaching a limit is a debug assertion and a counted warning, never silent. Turning speed is the exception: small light things reach its limit in ordinary play, so it is cut back about the same axis and only counted.
- Every choice between equals has a written order: triangles by index, bodies by entity index, contacts by corner number. Nothing depends on hash map order, threads or time. One thread only.
- All state is hashed, including contact impulses kept for the next tick, sleep counters and what is held.

## The level

- **Source.** A level's `collision.json` names visual meshes, simpler hidden meshes, and boxes and ramps typed as numbers. Each part has a surface (stone, wood, metal, cloth) and says what it stops: bodies, characters, sight, sound. This is HPL3's split, with sight and sound made explicit.
- **Builder.** A tool turns that into one `.tkc` file: integer vertices on the 1/256 cm grid, triangles, surfaces and a search tree. Rounding happens once, there. The game never reads floats for collision, so both systems load the same bytes. The file is committed and a test rebuilds it.
- **Checks that fail the build:** triangles with no area, holes in a floor marked walkable, gaps narrower than the player that look passable, anything beyond the limits. Seams between flat neighbours are marked, so a sliding box does not trip on them.
- **Shapes.** Triangles for the level, one-sided, normals facing the room. Moving things are boxes, or up to 8 boxes joined (a crate without lid, a drawer). A barrel is two boxes turned 45 degrees to each other, which rolls roughly; true cylinders are left out.
- **Search.** Level triangles sit in a tree split at the median, built once. Moving bodies are sorted along one axis each tick; with a few dozen this is enough.
- **Large levels** are one file each. Streaming is out of scope.

## The walker: player and creatures

An upright eight-sided column: 70 cm across the flats, corners at 37.9 cm. It is within 3 cm of HPL's cylinder, but all its faces and edges are whole-number directions, so every hit is exact, and straight walls stop it at 35 cm plus the small gap of rule 3, as they stop the mine's player at 35 cm today. It does not turn with the view.

Each tick:

1. Speed moves towards the wanted speed. The game sets walk, run, crouch and the acceleration.
2. On the ground, movement follows the slope.
3. The column is swept to the first thing it would hit, stops 1/16 cm short, and the rest of the move goes along the surface. At most 4 times, then it stops. Sweeping cannot tunnel, unlike HPL2's move and push back.
4. **Step up:** if blocked, try up by the step height, forward, then down. It counts only if it gets further, lands on walkable ground and fits. Limit 30 cm, above Frictional's 25 cm stairs. The body moves at once; the eye rises over a few ticks and is part of the state, because the creature looks at it.
5. **Step down:** on the ground, it follows drops up to the step height, so stairs do not become little falls.
6. **Slopes** up to 45 degrees hold; steeper ones slide.
7. **Ledges:** walking off starts a fall. Landing reports its speed; the game decides about noise and harm. Climbing up uses marked climb spots, as in HPL3.
8. **Jump** is an upward speed, allowed on the ground when not crouching. The game can turn it off.
9. **Crouch** switches to 120 cm at once. Standing needs 190 cm of room, with the same 1 cm nudges as HPL2; without it the player stays down.

If something ends up inside the column (a door closing), it is pushed out by the shortest way, at most 5 cm a tick. Creatures use the same code with their own size and step height.

## Things that move

- **Tick order:** inputs, held object and door targets, solver, player, creatures, impacts become noises, hearing.
- **Solver:** Box3D's *soft step*: contacts found once per tick, four substeps of 1/240 s, impulses reused from the tick before, a second pass that removes the added push [24]. Constants are Box3D's, read from its Rust port: 30 Hz, damping 10, correction at most 3 m/s, resting overlap 0.5 cm.
- **Fast objects:** a body that moves more than half its thinnest side in a tick, or whose farthest corner does because it turns, is checked against the level. First its path, without turning: it stops at the surface. Then the turn: if it leaves a corner more than 1 cm deeper in a wall than before, half the turn is tried, then a quarter, then none, and the turning speed is cut to match. The path check never lets the centre cross a wall, so the push back goes to the right side.
- **What that misses:** a corner moves up to 25 cm a tick from turning, so a long box can swing through a post thinner than that. Two fast objects may pass through each other.
- **Sleep:** a pile that hardly moves for half a second stops costing anything. It wakes when something touches it, is grabbed, or a door under it moves.
- **Player against objects:** objects see the player as a solid, infinitely heavy upright box. Walking into a light object pushes it, with a mass limit as in HPL2; a heavy one stops the player.
- **Standing on objects,** player and creatures alike, close to HPL2:
  - A body of 5 kg or more counts as ground under the same rules as the level: up to 45 degrees, and steps of up to 30 cm onto it. So crates can be stacked and climbed.
  - Lighter ones never do. They are pushed aside, and one caught under a foot ignores the walker until it is clear of it.
  - The walker is carried by the body it stands on: it moves as the point under its feet does, tested like any other move, and it does not turn with it. If the body tips past 45 degrees or drops faster than step down can follow, the walker slides or falls.
  - Its weight, 80 kg to start with, presses on the body where the feet are, so a crate can tip when stepped on at the edge. The solid upright box above does not act on the body stood on. Landing adds no extra push, because HPL2 found that unstable.
  - What the player stands on cannot be lifted or dragged.

**Left out on purpose:** ropes and chains, ragdolls, cloth, water, breaking into pieces, wheels and vehicles, hulls and cylinders, more than one thread. A game can still swap a crate for a broken one on a hard hit, because impacts are reported.

### Grab, drag, throw

- A ray from the eye picks the nearest usable thing within reach. Up to a mass set by the game it is lifted, above that dragged.
- **Held:** the solver pulls it to its place in front of the eye with a limited force. It therefore stops at walls and never pushes through them, and it cannot lift the player. It ignores the player until it is clear of the body after release. It is dropped when more than about 1.1 times the largest hold distance plus 20 cm away. Heavy things slow the walk.
- **Turn:** with a key held, the mouse turns the object, not the view. Scrolling changes the distance.
- **Throw:** speed is set to zero, then one push along the view.
- **Drag:** force at the point held; the player walks no faster than the object moves.

### Doors, drawers, levers, wheels

They have one number each: an angle or a distance, with its speed and limits. The solver changes only that number, so a door cannot drift off its hinge or shake, and an agent reads "door 62 degrees" directly. This is simpler than HPL2, which hangs a free body on a joint; it behaves the same because everything Frictional's doors do acts along that one axis.

- While held, look input drives the speed and the view stands still. Pushing forward opens a door you face.
- Within 10 degrees of shut and let go, a door latches, reports `closed` and makes its sound. It can be locked.
- A lever can return to a rest place, stick at an end and report `min`, `middle`, `max`.
- Doors push loose objects and are blocked by heavy ones: a crate against a door holds it. Things in a drawer move with it.

## Noise from impacts

- A touch reports the hit speed, both surfaces, the lighter mass and the place. Loudness is the sum of a table for the two surfaces and a slope for speed and mass, starting at 1 m/s and ending at a cap. The start values to tune: a brick at 6 m/s about 1.0 like a running step, a bottle about 0.8, setting something down gently none.
- It becomes an ordinary `Noise` in `tickora-core`, so scenarios and MCP need nothing new. Hearing needs one change (below). One noise per object every 12 ticks, the loudest counts. Sounds follow HPL2's limit of 6 in 0.4 s; noises for the creature are not dropped by that limit.
- Scraping above 0.6 m/s makes a quiet repeated noise.
- **Who made it.** Today's stalker answers only noises whose instigator is the player. A thrown, dropped or dragged object, or a door the player moves, has the player as instigator until it sleeps or stands still. The place is where it landed, so throwing is a distraction. What the creature knocks over itself has the creature as instigator and is ignored.
- **It passes on.** A body that is woken, or hit at 1 m/s or more, takes the instigator of what did it and keeps it until it sleeps; the latest hit counts. A brick into a stack of cans therefore makes every can the player's noise. If two hits come in the same tick, the player's wins, then the lower entity index. It passes one contact further each tick, in the written contact order. The instigator is part of the hashed state.
- **Change to hearing.** `hear` in `tickora-core` keeps only the loudest noise per listener, and the stalker looks at who made it afterwards. A door the creature pushes would hide a quieter bottle thrown in the same tick. Games with physics therefore call a second version that is told whose noises count and drops the others before it picks the loudest. `hear` stays as it is for tile games, so their hashes do not move.

## Creatures and paths

- **Path nodes,** as HPL3: a tool places them every 40 cm on walkable floor where the creature's body fits, and links neighbours when its walker gets from one to the other. The result is integers in the level's file. A designer can add or remove nodes.
- **Search** is A* with whole-number costs; equal costs go to the lower node number. A route is worked out only when the target moves to another node or something blocks the way, and at most one per creature per tick.
- **Walking:** if a sweep to the target is clear, it goes straight. Otherwise it heads for the furthest node it can reach straight, which also rounds off corners.
- **Doors:** a link through a door knows the door. An unlocked one is pushed open, with its noise; a locked one is struck until it gives, if the game allows it, otherwise the link is closed. Objects in the way are pushed up to a mass.
- **Stuck:** if it moves less than a third of what it should for a second, it plans again, then gives up and searches, as today when cut off.
- `Stalker` keeps its four modes and numbers. Its *place* becomes a small trait with two versions, tile and node, so the tile version runs the same code and keeps its hashes.

## Looking, hearing, reaching

One ray and one sweep serve everything:

| Question | How |
| --- | --- |
| Can it see the player? | Rays from its eye to the player's eye and chest; either is enough. Level parts and bodies marked *blocks sight* stop it. Crouching behind a crate works without a special rule |
| Is this lamp lighting the player? | The same ray from the lamp |
| How muffled is a sound? | A clear ray means none; otherwise a fixed muffling set by the game, as HPL2 does; it starts at 40%, the least the mine gives a blocked sound. From step 13, where a level has path nodes, the detour along them by today's formula in `GridOccluder` |
| What am I pointing at? | The eye ray, stopped by walls, so nothing is usable through a door |
| Does it fit here? | The column against the level and bodies |

## Existing games and sessions

- Nothing changes for tile games. `Grid`, `Mover` and today's `Stalker` stay, and `tickora-play` does not make them depend on physics. The mine's state and replay hashes must be the same before and after every step up to 14.
- `.tkil` files keep their format. New inputs (crouch, jump, use pressed and released, throw, turn, scroll) are new tags in games that want them; no old tag is reused. When the mine takes this up at step 15 its rules change, so old mine sessions load but end differently, as `docs/compatibility.md` already says.
- A game picks tiles or a level file. Until step 14 a level file has no creature: the stalker needs tiles. A tile map can also be turned into a level file, which gives the mine its present map as a starting point.

## What an agent sees

- **Components** through the tools that exist: `walker` (standing, crouching, on ground, ground slope, blocked by), `body` (place, turn, speed, mass, surface, asleep, held), `hinge` (value, limits, speed, state, locked), `impact` for one tick, `route` (next node, nodes left, blocked by).
- **One new tool, `tickora_probe`,** read only: a ray, a fit test, a sweep or a route between two points. It answers with what was hit, where and its name, so an agent can ask "does the player fit through here" without playing it.
- **`tickora_screenshot` gets a `collision` view:** colliders as lines over the picture, coloured by what they stop, with path nodes and contacts.
- **Scenarios** can compare the new fields as they are. An agent proves "throw the brick, the creature goes there, the player gets out" with today's assertions.
- Messages name things: "door `store` blocked by body `crate_2`".

## Cost

The target is a processor from the GTX 1080's time; we take the Core i7-6700K. PassMark lists it at 2,495 single thread and our Ryzen 5 5500 at 3,062 [25], so our times are multiplied by 1.25. That is an estimate until someone runs it on such a machine.

| Part, per tick, on the Ryzen | Budget | Known so far |
| --- | --- | --- |
| Player | 0.15 ms median, 0.25 ms for the 99th percentile | One column against one triangle: 0.5 to 0.7 microseconds, untuned. About 10 sweeps over 20 triangles is 0.1 to 0.14 ms |
| 24 awake objects, on level triangles | 0.55 ms median, 1.35 ms for the 99th percentile | 24 boxes with the three changes: 0.33 to 0.49 ms, 99th percentile up to 0.7 ms, without level triangles. This is the tight one |
| Creature, with sight and a route | 0.25 ms median, 0.35 ms for the 99th percentile | Not measured |
| Sleeping objects | 0.05 ms, both | 64 asleep: 0.07 ms, testing every pair |
| **All** | **1.0 ms median, 2.0 ms for the 99th percentile** | |

**Step 8 is judged on the first two rows and nothing else:** the player walking among 24 awake objects on level triangles, 0.70 ms median and 1.60 ms for the 99th percentile together, on the Ryzen. The other two rows are checked at steps 9 and 14, when those parts exist.

After a slow frame the loop runs up to 5 ticks at once, so the worst case counts five times; that is why the 99th percentile has a limit. Physics runs on the processor only and needs nothing from the graphics card. Guidance for levels: 24 awake objects, 100 in all, 30,000 collision triangles. Going over warns and is not cut off.

## Tests

- **Exact:** each sweep and ray compared with a slow version in unlimited whole numbers, on 100,000 random cases and at every limit in the table above, turned boxes against the longest triangle edges included. The slow version follows the same rounding rules, so any difference means an overflow.
- **Never:** in 1,000,000 random ticks of walking and throwing, no walker overlaps the level by more than the skin and nothing ends up outside a closed room.
- **Behaviour,** one test per rule: 25 cm steps climbed at walk and run, 31 cm refused, 45 degrees holds and 46 slides, no standing in a 150 cm passage, a held box stops at a wall, a door blocked by a crate, a crate carries the player and tips when stood on at its edge, a stack of 5 asleep within 3 s and still there a minute later.
- **Same everywhere:** pinned replay hashes on Windows and Linux, debug and release.
- **Mirror:** a scene turned by 90 degrees gives the same outcome within 1 cm; a hidden order dependence shows up here.
- **Cost:** a headless example with fixed scenes prints median, 99th percentile and longest tick.
- **Nothing old moved:** the mine's `replay_fingerprint` before and after.

## Build steps

Each fits one sitting, is pushed on its own and ends with its check. The usual formatting, lints and full test run apply to all.

| # | Step | Check |
| --- | --- | --- |
| 1 | Vectors, quaternion and the sine table in `tickora-core` | Unit tests at the limits; mine and audio hashes unchanged |
| 2 | `tickora-physics`: level in memory, search tree, ray, column sweep and fit test | 100,000 cases equal the slow version; time per sweep printed |
| 3 | `.tkc` builder from meshes, boxes and ramps | Same bytes on Windows and Linux; each bad input fails with the part's name |
| 4 | Walker: slide, slopes, steps, fall, jump, crouch | One test per rule above; random walk never leaves the room |
| 5 | **First playable:** a small `rooms` game with a crooked room, a stair, a ledge and a crawl passage, in the window and over MCP, with the `collision` view | A scenario climbs, drops and crawls; pinned hash on both systems; Felipe walks it |
| 6 | Sight, sound and interaction rays, with the fixed muffling; `tickora_probe` | The probe finds no line of sight behind a wall and behind a half-height block when crouched; a sound behind a wall is muffled by the fixed amount and one in the open not at all; prompts do not work through walls |
| 7 | Box solver: boxes against boxes and floor, sleep | Stack and pile tests; overlap within the limits set under the prototype |
| 8 | Boxes against level triangles, fast objects, player against and on top of boxes | A brick at 30 m/s and a plank spinning at its limit never leave the room; no centre inside a box or wall; the player stands on a crate for a minute and it moves less than 1 cm, tips it at the edge, and climbs two stacked crates to a ledge; the two cost rows named above. **Go or no-go for our own solver** |
| 9 | Grab, turn, scroll, throw | **Second playable:** throw a crate down the stairs; scenario on both systems |
| 10 | Drag, slowing down, mass limits | A 60 kg crate is dragged onto a spot, not lifted |
| 11 | Doors and drawers | Latch, lock, blocked by a crate, contents of a drawer move with it |
| 12 | Levers and wheels; impacts to noise and sound | A thrown bottle is heard where it lands; setting down is silent; a brick into a stack of cans makes the cans the player's noise; a listener still hears a bottle while a louder noise of its own sounds in the same tick |
| 13 | Path nodes, A*, probe for routes; muffling by detour | Every node reachable by a walker; equal routes on both systems; the same sound is quieter by the long way round than by the short one |
| 14 | The stalker on nodes, with doors | Tile hashes unchanged; a scenario distracts the creature with a throw and escapes. **Third playable** |
| 15 | The mine takes up what suits it: surface stair in real height, cans and rocks to carry, one real door | Every mine scenario passes or is replaced with a reason; frame time before and after; Felipe judges pictures |

If time runs short, there are three places to stop. After step 6 there are free-form rooms to walk, look and listen in. After step 10 there are also objects to grab, throw and drag. **In both cases those rooms have no creature;** only tile games do, so neither is a horror game yet. Step 14 is the first stop that is.

## Risks

- **Fine-tuning takes longer than building.** Doors and grabbing took Frictional careful tuning [19]. Numbers live in one tuning struct per game, and Felipe has to try steps 5, 9 and 11 in the window.
- **Boxes catch on level seams.** The usual trouble with triangle floors; seams are marked at step 3 and step 8 tests a slide over them.
- **A player can block the way out.** Rule for levels: nothing needed to finish may be blocked by loose objects, and key objects that are `lost` return to their start.
- **Boxes sink or slip through each other.** The prototype and a finished engine both do it in heavy piles. Steps 7 and 8 limit it, and missing those limits counts at the go or no-go like missing the cost.
- **It is too slow.** Step 8 measures it before anything depends on it; the way back is above.

## Sources

1. HPL3 Artist's Guide: https://oldwiki.frictionalgames.com/hpl3/game/guides/artists_guide
2. HPL3 static objects: https://oldwiki.frictionalgames.com/hpl3/engine/static_objects
3. HPL2 character body: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/physics/CharacterBody.cpp
4. HPL2 normal movement: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMoveState_Normal.cpp
5. HPL3 areas: https://oldwiki.frictionalgames.com/hpl3/game/areas
6. HPL2 grab: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxPlayerState_InteractGrab.cpp
7. HPL2 entity types: https://wiki.frictionalgames.com/page/HPL2/TDD/Entity_Types
8. HPL2 push: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxPlayerState_InteractPush.cpp
9. HPL2 rotating things: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxPlayerState_InteractRotateBase.cpp
10. HPL2 swing door: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxProp_SwingDoor.cpp
11. HPL3 prop types: https://oldwiki.frictionalgames.com/hpl3/game/prop_types
12. HPL2 surfaces and impact limit: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/physics/SurfaceData.cpp and `Physics.cpp` beside it
13. HPL2 grunt: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxEnemy_Grunt.cpp
14. HPL2 node generator: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/ai/AINodeGenerator.cpp
15. HPL3 path nodes: https://wiki.frictionalgames.com/page/HPL3/Areas/PathNode_Area and https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Tutorials/Ghouls
16. Empty bottle, fan wiki: https://amnesia.fandom.com/wiki/Empty_bottle
17. Breaking doors in the Bunker: https://primagames.com/tips/how-to-break-open-wooden-doors-and-padlocks-in-amnesia-the-bunker
18. The Bunker's controls: https://www.gamepressure.com/amnesia-the-bunker/controls/zb10cb5
19. Frictional on physics in Penumbra: https://frictionalgames.com/?p=336
20. box3d-rust: https://github.com/larsbrubaker/box3d-rust
21. Rapier, determinism: https://www.rapier.rs/docs/user_guides/rust/determinism
22. Erin Catto, Determinism: https://box2d.org/posts/2024/08/determinism/
23. fixed3d: https://github.com/mas-bandwidth/fixed3d
24. Erin Catto, Solver2D: https://box2d.org/posts/2024/02/solver2d/
25. PassMark: https://www.cpubenchmark.net/compare/2565vs3001/Intel-i7-6700K-vs-AMD-Ryzen-5-1500X and https://www.cpubenchmark.net/compare/2794vs4807/Intel-i7-6900K-vs-AMD-Ryzen-5-5500
26. alice-physics: https://crates.io/crates/alice-physics
27. HPL2 blocked sounds: https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/sound/SoundEntity.cpp
