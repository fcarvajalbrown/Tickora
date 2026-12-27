# 3D collision and physics

Status: steps 1 to 18, the solver, are built, and so are steps 22 to 26 and 28: `tickora-physics`, collision from levels, the walking player, and the game `rooms`. GitHub runs every test on Windows and Linux. Felipe has not walked through `rooms` yet. `rooms` and the levels of the starter with solid things use physics; the mine does not. Steps 30 to 32, the hand, hinges, slides and impact noise, are built for the starter and new games: "As built: the hand". Research: `docs/research/physics-solver.md` and `docs/research/physics-shapes.md`; what is said there is not repeated here.

Decided:

- The solver is a port: the Rust code of `box3d-rust` 0.4.1, corrected against `fixed3d` at commit `044edcb`. Its maths, contact solver and wide-number routines come from `fixed3d`, which wins wherever the two differ. Both are MIT.
- Metres inside the solver, centimetres in the game, `Fx` in hashed state (ADR 0001). No `unsafe`, no code comments, licence notices in a file.
- Every rigid-body shape Unreal supports, in the order of `physics-shapes.md`.
- The player jumps and climbs at marked spots. Leaning comes later.
- HPL3 is the model. The first game is a small one called `rooms`. Felipe reviews it before the mine changes, and the mine is the last step.

Words used below: a *body* is anything that moves or can be hit, a *shape* is its simplified outline, a *tick* is one simulation step (60 a second), the *solver* is the code that stops bodies from passing through each other, a *capsule* is a cylinder with round ends.

## What the player gets

1. Rooms of any form, with slopes, stairs, ledges and low passages. The player slides along walls, climbs steps, jumps, falls, crouches, and cannot stand up under a low roof. Ladders and high ledges are climbed at marked spots.
2. Boxes, bricks, bottles and barrels that fall, tumble, stack and come to rest. The player picks them up, turns them, drags the heavy ones and throws them.
3. Doors, drawers, levers and wheels that follow the mouse while the button is held.
4. Things that hit the floor make noise, and the creature comes to look.
5. A creature that walks the same rooms, and that a closed door slows down.

## What Frictional does

HPL3 is closed. Three sources stand in for it: Frictional's HPL3 wiki, the released HPL2 code of Amnesia: The Dark Descent (GPL, read for behaviour only, nothing copied), and Frictional's posts. HPL2 behaviour is good evidence for HPL3, not proof.

| Topic | Behaviour | Source |
| --- | --- | --- |
| Player size | 70 cm wide, 190 cm standing, 120 cm crouching, eye 10 cm below the top | HPL3 [1] |
| Doors | Doorway 150 x 250 cm; door 130 x 245 cm, never under 110 x 230 so the AI fits | HPL3 [1] |
| Stairs | Steps of about 25 cm. A stair is the wiki's own example of where characters should get a slope as collider | HPL3 [1] [2] |
| Level colliders | Made from the mesh itself; a simpler hidden mesh replaces it where needed, and one kind stops characters only | HPL3 [2] |
| Object colliders | As few simple shapes as possible; very thin boxes behave badly and can fall through floors | HPL3 [1] |
| Body | An upright cylinder that is moved, tested and pushed back out; at most 45 degrees without sliding; falls no faster than 30 m/s | HPL2 [3] |
| Crouch | A second, shorter body. To stand, the tall one must fit, trying four 1 cm nudges | HPL2 [3] [4] |
| Ledges | HPL2 grabs a ledge ahead; HPL3 has marked *climb* and *crawl* areas and ladders | HPL2 [4], HPL3 [5] |
| Grab | The body keeps its distance and turn relative to the camera. It ignores the player, heavy things slow the walk, it drops if it gets too far. Hold distance 1.0 to 2.2 m, scroll steps 15 cm | HPL2 [6] [7] |
| Throw | Speed is reset, then one push along the view; letting go caps the speed instead | HPL2 [6] [7] |
| Drag | For things too heavy to lift: force where you hold it, and the player walks no faster than the object moves | HPL2 [8] |
| Doors, levers, drawers | While held, the mouse stops turning the camera and drives the hinge or slider speed. A door let go within 10 degrees of shut clicks shut | HPL2 [7] [9] [10] |
| Prop types | Grab, push, slide, swing door, lever, wheel, tear and others carry on | HPL3 [11] |
| Impact sound | Each surface has sounds by minimum hit speed, and at most 6 impacts play within 0.4 s | HPL2 [12] |
| Standing on things | The character moves with the body under its feet, and its weight presses on that body. The landing push was switched off as "very unstable" | HPL2 [3] |
| Hearing | A heard sound arrives with a volume and a place; over the enemy's threshold it goes there to investigate | HPL2 [13] |
| Paths | Nodes laid on a 40 cm grid by casting rays down, pushed 40 cm off walls, linked where rays as wide as the enemy find the way clear; HPL3 keeps path nodes and an area that generates them | HPL2 [14], HPL3 [15] |
| Muffling | If something blocks the ray to a sound, its volume fades to a fixed share set for that sound | HPL2 [20] |

Players report that in the Bunker breaking doors is loud, a thrown bottle distracts the Beast and a brick breaks a wooden door [16] [17]; its controls include jump and lean [18]. Not found after repeated searches: HPL3's step limit, its object noise values, and whether its enemies use anything besides path nodes. Those numbers below are ours.

## Crates

| Crate | Holds | Units | Depends on |
| --- | --- | --- | --- |
| `crates/tickora-solver` | The port. Module, function and type names stay those of `box3d-rust`, so any function can be laid beside the C | Metres, `Real` | Nothing |
| `crates/tickora-physics` | What games use: bodies, level, character, grab, joints, impacts, save | Centimetres, `Fx` | `tickora-core`, `tickora-solver` |
| `crates/tickora-play` | Path nodes, route search and the stalker, as plain numbers with no physics | Centimetres, `Fx` | As today |
| `crates/rooms` | The first game, built like `templates/starter` | | All of the above |
| `crates/tickora-collision` | Turns a level's source files into its `.tkc` file, and makes it again when they changed | | `tickora-physics`, `tickora-render` for GLB |

Two crates and not one, because the port must stay comparable with its source while the game side follows Tickora's names. Tile games do not depend on either.

**Public names of `tickora-physics`,** Unreal's where it has one:

| Name | What it does |
| --- | --- |
| `PhysicsWorld` | `spawn_body`, `remove_body`, `step`, `line_trace`, `sweep`, `overlap`, `hash_into`, `save`, `load` |
| `BodySetup` | Shapes, mass in kg, `Mobility` (`Static`, `Kinematic`, `Dynamic`), `PhysicalMaterial`, `CollisionProfile` |
| `Shape` | `Sphere`, `Capsule`, `Box`, `Convex`, `Cylinder` (a hull), later `HeightField` and `TaperedCapsule`. One body takes a list of them; that is how a table or an open box is made |
| `PhysicalMaterial` | Name, friction, restitution, density, sound surface |
| `CollisionProfile` | What it stops: bodies, characters, sight, sound |
| `Hit` | Entity, place, normal, distance, material |
| `Body` | Component: place, turn, speeds, asleep, held. A copy written after each tick; the solver owns the truth |
| `CharacterMovement` | Component and `CharacterTuning`: size, `max_step_height`, `walkable_floor_angle`, `jump_z_velocity`, speeds, mass, push limits |
| `PhysicsHandle` | Holds, turns, drags and throws one body |
| `Hinge`, `Slider` | Doors, levers, wheels; drawers |
| `Impact` | Component for one tick: speed, both materials, place, instigator |

### Units and axes

- `Real` is the solver's number: 64 bits, 16 of them a fraction. One step is 0.0015 cm. `Inverse` has 40 fraction bits and is its own type, so the compiler finds every place where one becomes the other.
- **Going out is exact:** a metre value times 100 always fits `Fx`, up to 21,000 km. Going in rounds to the nearest step, so a value read from the solver and written back does not change.
- Tickora's X, Y and Z go in unchanged and gravity points along -Z, 981 cm per second squared. The formulas do not care which axis is up. Height fields and cylinders are built along Y in the source, so our wrapper turns them.
- The solver makes no hull, or one without inertia, for things of a few centimetres. `tickora-physics` builds them enlarged by a power of two, shrinks the result and sets the mass itself. Angles use its own sine and cosine, exact at right angles, because the solver's is off by about 0.001. No code of HPL2 was ported in steps 22 and 23.
- Limits checked when something is spawned: mass 0.05 to 1,000 kg, hollow props with walls of at least 3 cm. Speed is capped at 50 m/s and turning at an eighth of a turn a tick, as Box3D does.

### Rules for the port

- **Frozen sources.** Step 1 copies both into the ignored `work/reference/`, because today they are only in a temporary folder. That is the one in the main checkout, so every worktree reads the same copy. `tools/port_box3d/sources.json` holds the hashes, and `port_box3d.py verify` checks them.
- **Import first, then correct.** A script removes comments and changes types, so the whole crate compiles early. After that each module is compared with the C and corrected on its own, by different agents on different files. The danger is that retyped code compiles and is wrong. So every module starts as `unchecked` in `crates/tickora-solver/ported/<module>.csv`, one row for each function: the C function it was compared with, its test, and `same` (nothing changed), `retyped` (only what the script changes) or `rewritten`. Helpers with no C function leave that column empty, and a function no test calls by name leaves the test empty. Running the script again keeps the rows. `port_box3d.py check` compares the tables with the code and the tests, and `tests/tools/test_port_box3d.py` runs it, so a missing row or a wrong test cell fails. Where the frozen sources are on the machine it also works out each status from the two texts, spaces, comments and closing commas aside, and fails when a checked row says something else; `--correct` writes the right ones. CI has no frozen sources and skips that part. The numbers (`real`, `wide`, `trig`) are listed too, all as `rewritten`, because they come from the C and not from the script.
- **Read first:** "Where `fixed3d` changed the method" in `physics-solver.md`, and "Hard-won fixed-point rules" in `fixed3d`'s `CLAUDE.md`. Every such place gets a test, since the code carries no comments. It also gets a wrong version in `crates/tickora-solver/tests/mutations.json`: `tools/mutation_check/mutation_check.py` applies them one at a time to a copy of the crate and names those the tests miss. Every step adds its own.
- **Floats.** A constant is written `fix!(0.42)` and rounded by the compiler as the C macro does. That one compile-time function is the only code in the crate that touches a float.
- **Two calls for `b3InvertAcrossScales`.** The C uses one function in both directions. Here `inverse_of_matrix` gives an `InverseMatrix3` and `matrix_of_inverse` takes one, because the types differ. Sums and products that stay at the inverse scale are the `scaled_` functions.
- **C functions left out of the maths** because nothing in `fixed3d` calls them: `b3ClampLength`, `b3QuatFromExponentialMap`, `b3NormalizePlane`, `b3TransformInertia`, `b3CeilingInt`, `b3CeilingPow2`, `b3MinElement`, `b3Det2` and five `b3Vec2` helpers. `Vec3`'s operators exist only in `box3d-rust`.
- **Use the narrow build.** `fixed3d` stores two sets of results. Ours are the ones outside `BOX3D_LUDICROUS_MODE`.
- Left out: recording, threads, SIMD, debug drawing, vehicle wheels, the mover and pogo joints.
- Tests run optimised with the overflow check on. Places that wrap on purpose say so with `wrapping_`.
- `crates/tickora-solver/LICENCES.md` holds the notices of Box3D, `box3d-rust`, `fixed3d` and its `fixed` library, copied word for word.

## How each step is proved

The port is held against two things. `tools/compare_box3d` runs the frozen C and the solver on the same seeded inputs and names the first value that differs. It covers distance, casts, time of impact, hulls, contacts, level meshes, height fields and whole worlds, needs the C sources and a compiler, and is not part of CI. A world that differs is run again on a C whose speed limit cannot wrap, a deliberate change; if it is then equal, it is counted apart. `tests/box3d.rs` keeps some of its cases with the results of the C, so CI holds those. Besides, `fixed3d` keeps expected results in its own tests:

| Stored result | Where | Needs steps | What it proves |
| --- | --- | --- | --- |
| Support point, 1,000 cases | `test_math.c`, `ProxySupportOracleTest` | 7 | Furthest point search |
| Sphere to box, capsule to capsule | `test_distance.c`, `test_mesh.c`, the two `Gjk...OracleTest` | 7 | Closest distance, to the last bit |
| Shape cast and time of impact | `test_shape.c`, `test_body.c` | 7 | Sweeps, so nothing tunnels |
| 50 box contacts, sphere on box, box on box | `test_manifold.c`, `test_hull.c` | 18 | Contact points |
| Two joint chains and a star, at two sizes | `test_determinism.c`, `SphericalGeometryTest` | 9 to 12, 16 | World, substeps and ball joints with no contacts at all |
| Query spawn: 50 bodies, rays, casts | `test_determinism.c` | 7 to 13, 18 | Tree, pairs, convex contacts, contact solver, sleep. No level mesh, no joints |
| One ragdoll on a box | same | the above, 15, 16 | Hinges and ball joints with contacts |
| Mesh drop: 400 thin fast boxes | same | the above, 14, 19 | Level mesh and fast things |
| Falling ragdolls | same | all but 17 | Everything together |
| Wave pile: 100 mixed bodies | same | 17 too | Height field and rounded hulls |

All but the joint chains are built 120 million km from zero, which `Fx` cannot hold in centimetres. They run inside `tickora-solver` only. Beside the hashes, each step ports the matching C tests with their values and tolerances.

**Where this is not enough:**

- A scene stores only its last state and the tick it fell asleep. A wrong hash says something is wrong, not where. The scenes are therefore tried in the order of the table, so each one adds few new parts.
- No stored result of `fixed3d` covers rays, hull edge against hull edge, capsule or triangle contacts one by one, drawers (prismatic) or the holding joint. `tools/compare_box3d` covers all of these but rays, which have only tests with tolerances.
- The files in `fixed3d`'s `tools/reference/scenes` hold tolerances but no results, so they do not help without running an engine.
- Our own parts have no reference at all: the player's rules, doors, noise, paths. They get tests of behaviour.
- **If a scene hash stays wrong for one whole step while all function tests pass,** build that scene in `tools/compare_box3d`, which gives the first tick and the first value that differ.

Always checked besides: the same hashes on Windows and Linux, in debug and release; the mine's `replay_fingerprint` unchanged until the last step.

## The level

- **Source.** The level file itself; there is no `collision.json`. Each `mesh` object has three settings. `collision` is `auto`, `triangles`, `convex`, `box` or `none`; `auto` takes the shapes in the model named with Unreal's prefixes `UBX_`, `USP_`, `UCP_` and `UCX_`, or else its triangles. `collision_profile` is `block_all`, `characters_only` or `see_through`. `physical_material` is `default`, `wood`, `stone`, `metal` or `flesh`. Shapes named with a prefix are not drawn.
- **Not in it yet:** tile maps and prefabs, which give a warning, and ramps, stairs and hidden boxes typed as numbers, for which the level has no kind of object.
- **Builder.** It writes one `.tkc` file: whole-number vertices, triangles, materials, marked edges and the search tree. Rounding happens once, when the file is made, so both systems load the same bytes. In front of the shapes stands a stamp of the solid objects and the bytes of their models. A game that finds no file, or one with another stamp, makes it again and saves it. The files of the starter and of `rooms` are committed, and tests fail when they are old.
- **Edges are always marked** (`identify_edges`), or sliding boxes trip on seams.
- **Faults, which stop the file from being written:** a missing or broken model, a part with no triangle that has an area, a flat or slanted shape, a sphere or capsule scaled unevenly, a corner more than 100 km away. Every fault is listed with its part.
- **Warnings, which fail only with `--strict`:** some triangles with no area, places thinner than 5 cm, too many triangles, tile maps and prefabs. The walls of the starter give the thin warning, so a hard failure would refuse it.
- **Not checked:** gaps narrower than the player.
- **Precision.** Corners lie within 0.005 cm of where the renderer draws them. A trace against a triangle can be up to 0.16 cm off, measured on 1,440 triangle hits per distance; it is largest on small triangles, and the solver's 16 fraction bits are the likely cause.
- **Both sides.** The renderer draws every triangle from both sides, and the solver stops things on the front only. So a model with an open edge, or with a material marked `doubleSided`, gets every triangle twice, once for each side, with corners of its own so that the edge marks still work. This is Unreal's default for complex collision; HPL2 adds each triangle once. A closed model keeps one side.
- **Inside a closed model.** `CollisionLevel::inside` names the closed model a place lies in. The starter refuses a level whose player starts in one, as it does with a box, and says to mark the material double sided if it is meant as a room.
- **Flat models** asked for as `box` or `convex` become 5 cm thick. A flat shape named `UBX_` or `UCX_` is still a fault.
- **Copies.** A model of 1,000 triangles or more that is placed at least twice is stored once, and each copy is a place, a turn and a size. Smaller ones are joined into the level's mesh, because only there are the seams between floor parts marked.
- **Slow models.** Over 20,000 triangles the game and the program say so and name `UCX_` shapes, `box` and `convex`. Touching costs the same with copies as without.
- In one part, triangles stop things from one side only. The builder owns the winding, because Tickora's axes are left-handed; a test drops a ball on a floor from above and from below.

## The player and creatures

**The walker follows the port's capsule mover** (`mover.rs`, and the sample `samples/mover.cpp` in `fixed3d`). I found no real reason against it. It stands outside the solver as HPL2's does, so a crate cannot throw the player, and it uses the same sweeps the port proves anyway. The older plan for an eight-sided column of our own is dropped: it would be a second set of sweeps with no reference. The way out, if crates still shake under the player, is Box3D's dynamic mover.

The sample cannot be copied as it is. Its spring is in floats, it knows no step limit, slope limit or lifts, and it pushes with endless weight. What we build:

1. **Shape.** 70 cm wide, as HPL3. The capsule hangs 30 cm above the floor, from 30 to 190 cm standing and 30 to 120 crouching. A ray down finds the floor and a spring holds the height. That gap is what takes stairs without catching.
2. **Each tick:** speed moves towards the wanted speed; gravity; ray and spring; then up to 5 rounds of collecting the planes it touches, solving them and sweeping; last, speed is cut along the planes. The sweep means it cannot tunnel.
3. **Step limit 30 cm,** above Frictional's 25 cm stairs. On the ground, a contact higher than that, or on a face steeper than walkable, counts as a vertical wall. Without this rule the round bottom rides up on things about 40 cm high.
4. **Slopes** up to 45 degrees hold; steeper ones slide.
5. **Jump** is an upward speed, on the ground only, not when crouching. A game can turn it off. Falling stops gaining at 30 m/s. Landing reports its speed; the game decides about noise and harm.
6. **Crouch** changes the size at once; the eye follows over a few ticks and is part of the state, because the creature looks at it. Standing needs room, with HPL2's four 1 cm nudges.
7. **Climbing** uses areas placed in the level, as HPL3. A *ladder* area works like Amnesia's: gravity off, slide on in 0.5 s, 1.2 s from above, then only up and down. A *climb* area carries the player to its top point over a set time. Both check that the body fits all the way and let go if it does not.
8. **Lifts and moving floors** are kinematic bodies moved by speed. The walker adds the speed of the point under its feet and does not turn with it.
9. **Weight on what it stands on:** a steady force of mass times gravity at the point under the feet, 80 kg for the player. No landing blow.
10. **Pushing:** sideways only, at most 100 N to start with, none above a mass the game sets, and never what is underfoot.
11. A held body and its holder ignore each other until they are apart again after release.

Creatures use the same code with their own size, mass and limits.

**As built in step 24** (`crates/tickora-physics/src/character/`): points 1 to 6 above. Points 7 to 10 came with steps 26 and 28, below.

- Ported from `fixed3d`: `b3SolvePlanes` and `b3ClipVector`, as `mover.rs` in the solver. The rounds of `SolveMove` in `samples/mover.cpp` are followed in `motion.rs`. No code of HPL2 was ported.
- The spring is a share: each tick the player covers two fifths of the way to the right height. The sample's spring at 4 Hz lags so far on stairs that the next step blocks.
- A step is noticed 10 cm ahead of the middle. Without this, stairs of 25 by 30 cm stop the player, because the second step touches the body before the middle is over the first.
- A contact higher than the step limit counts as a wall, unless a tread beside it is itself within reach and near enough.
- Where the ray finds no floor to walk on, a ball 5 cm narrower than the body looks again. So the player stands at the edge of a ledge and over a gap instead of sinking into it.
- Before each move a ray looks at the place ahead. Ground that is too steep or a ceiling that is too low there is a wall. Without the second, a ramp under a ceiling squeezes the legs.
- Three ticks without moving in the air count as standing for a jump, so a ditch with two steep sides is no trap.
- The eye follows the part of a rise that a slope of 45 degrees explains and lets the rest in slowly. Climbing stairs, it moves at most 6 cm in a tick walking and 10 running.
- In the air the player keeps his speed, and the keys change it slowly.
- Standing up tries the place and then 1 cm to each of the four sides.
- The body rests up to 0.5 cm inside a wall, the solver's own tolerance.
- One million random ticks in a full room took about 25 s in all, on a busy Ryzen 5 5500, or 25 microseconds a tick. That room has few triangles; step 29 measures properly.

**As built in step 25** (`crates/rooms`): a crooked hall, a stair of 25 cm steps and a ramp of 30 degrees to a ledge 150 cm high, a doorway, a drop into a second room, and a passage 130 cm high back. The game reads `levels/rooms.tkc`, which is committed, and a test fails when it no longer belongs to the level. `scenarios/round.json` goes round once and holds the state and replay hashes from Windows.

**As built in steps 26 and 28** (`climb.rs`, `riding.rs` and `pushing.rs` in `crates/tickora-physics/src/character/`, and `lift.rs`): points 7 to 10 above. All of it is off in `CharacterTuning::default()`, so creatures and older levels walk as before and keep their hashes; `among_loose_things()` turns riding, weight and pushing on, and in the starter the level's `pushes_things` does.

| Part | From HPL2 | What was taken, and what is different |
| --- | --- | --- |
| Ladder | `LuxArea_Ladder.cpp`, `LuxPlayerState_Ladder.cpp` | He hangs 0.6 of his width from it, 5 cm above where he stood, at most 0.8 of his height below the top, higher by 10 cm at a time when that place is full. 0.5 s to take hold, 1.2 s from above. Then only up and down; it ends 5 cm above a floor, below its foot, or over the top, where he walks on for up to 2 s until there is floor. Jumping lets go with a jump. The view turns to it, then 120 degrees aside, 79 up and 60 down. Different: he goes out over the edge first and then down, and the body is tested all the way while he is carried, where HPL2 switches collisions off |
| Marked ledge | HPL3's climb areas; `LuxMoveState_ClimbLedge.cpp` for no walking meanwhile | Up in front of the edge, then onto the marked place, in 1 s. He arrives crouched where he cannot stand. HPL2 finds ledges itself and moves the head after the body; we carry the body |
| Weight | `cCharacterBodyCollideGravity` in `CharacterBody.cpp` | Mass times gravity at the point under the feet, and no landing blow. Different: a sleeping body is woken only when he moves on it or lands |
| Riding | `UpdateGravityAttachment` in the same file | He moves with what is under his feet and keeps its speed when he jumps or walks off. Different: its speed at his feet is used, not the change of its place, and he does not turn with it |
| Pushing | `cCharacterBodyCollidePush` in the same file | Sideways, at the middle of the points touched, never what is under him, none above a mass. Different: less force near walking speed, so a light thing does not fly off, no higher than the middle of the thing, so it slides and does not tip, and felt from 3 cm away, or he and the crate part and meet every other tick. Doors, drawers and lids are left out |
| Lift | `UpdateLinearMoving` in `LuxProp.cpp` | Gains speed, slows with the distance left, and the last tick lands on the goal. Different: never under 5 cm/s before that. It wakes what sleeps on it, and stops for a player it would squeeze, below it or against a roof |

- `Climbing` and `Lift` are components of their own, hashed and saved, registered only by games that use them. Nothing was added to `CharacterMovement` or to its hash.
- Order of a tick: `Lift::drive`, `PhysicsWorld::step`, the player's step or the climb, then `press_down` and `push_what_is_ahead`, whose forces count in the next tick.
- Bullet's character controller and the Rust crate `rapier3d` were not used: HPL2 had each rule, and both use floats.
- `rooms` has a second level, `climbs` (`--start climbs`), so `rooms.level.json` and its hashes stay as they are.

**What proves it:** `tests/climbing.rs` and `tests/riding.rs` in `tickora-physics`, each with a hash that is the same on both systems, and `scenarios/climbs.json` and `tests/climbs.rs` in `rooms`. Nobody has looked at pictures of `climbs` or felt the climbing by hand.

**Cost.** On a GitHub Linux machine, three runs each, `loose_things_cost` before and after: the same hashes and the same 0.27 ms median for 50 things all thrown up every second, 0.45 to 0.48 ms at the 99th percentile. With the player among 50 things and a lift, `cargo run --release -p tickora-physics --example riding_cost`: 0.007 ms median and 0.044 ms at the 99th percentile when he only walks around them, 0.018 and 0.088 ms when he pushes and stands on them, because more of them are awake.


**Not built:** the player does not turn with a turning floor; a lift does not stop for a crate or a creature under it; things below 30 cm are stepped on and not pushed; creatures do not climb.

**As built for makers:** the kinds `ladder`, `ledge`, `lift`, `lever` and `wheel` in `crates/tickora-project/src/machine_kinds.rs`, with `climb.rs`, `lift.rs` and `crank.rs` in `crates/tickora-objects/src`. Settings, events, actions and readings are in `objects.md`. The starter shows all five in `levels/machine_room.level.json` (`--start machine_room`).

| Part | From HPL2 | What was taken, and what is different |
| --- | --- | --- |
| Lever | `LuxProp_Lever.cpp` | It moves by itself to an end when let go, counts as there within 5 degrees, can stick at the pulled end, and says so when it is tried while stuck. Different: two ends and no middle, and without a spring it goes to the nearer end, where HPL2 goes to the goal that was set |
| Wheel | `LuxProp_Wheel.cpp` | Turns are added up beyond one, both ends stop it, within 5 degrees counts as the end, and it can be told to turn itself. Different: its limits are not worked out for a joint each tick, since it has none |
| Turning a wheel by hand | `LuxPlayerState_InteractWheel.cpp` | The last ten movements of the mouse say which way round the hand goes; a hand that goes straight turns nothing. Different: ticks in which the mouse stands still are not among the ten |
| Lift | `LuxProp_MoveObject.cpp` | Two places and a share between them. A wheel sets the share, as HPL2's connections do |

- The player's step in a game: `Objects::drive_lifts` before `PhysicsWorld::step`, then `Objects::move_the_player`, which climbs or walks and pushes. `climb_or_let_go` answers the key of use and lets go of what is held, `his_body` reads the level's setting. All of it is in the engine (ADR 0024); `cellar.rs` of the starter only calls it.
- `pushes_things` of the level turns on pushing, weight and riding for the player. Riding is also on in every level with a lift, because a lift is of no use without it.
- State: `crank`, `lift` and `lift_ride` are components of the objects and are registered only in levels that have them. The climb is part of the objects, as what is held is, hashed and saved only while it lasts. A lift's share of the way is hashed only when a wheel gives it. All older recordings keep their hashes.
- While the game plays, sizes of ladders and ledges, their place, the speed and call of a lift, `springs_back`, `sticks`, the locked text and every `loudness` act at once. What says where a part ends or begins waits for the next Play, and Details names it.

**What proves it:** `crates/tickora-objects/tests/machines.rs`, each kind alone, with saves halfway; `templates/starter/tests/machine_room.rs`, a bot that wins with all five, saves at every moment that matters, and pushes a crate only where the level says so; `scenarios/machine_room.json`, one hash on both systems. The pictures of `scenarios/look_machine_room.json` were looked at once by the agent that made the room, not by Felipe; nobody has felt the machines by hand.

**Not built:** a lift does not stop for a crate or a creature in its way; creatures use none of the five; a wheel drives one thing; nothing that falls meets a lever or a wheel; a wheel that drives a door turns freely when something blocks the door, which follows once it is free; the starter has no jump and no crouch, so a ladder is left with the key of use.

**Forms that are Felipe's to decide.** Built and tested, not to be joined before he has answered. Every name below is written in level files, so a later change breaks levels already made.

| Form | As built | Other options |
| --- | --- | --- |
| Kinds | five: `ladder`, `ledge`, `lift`, `lever`, `wheel` | `ladder` and `ledge` as one kind with a choice; `lever` and `wheel` as one; `lift` as a general moving thing |
| Setting of the level | `pushes_things`, one switch for pushing, weight and riding | a switch for each; no switch, always on |
| Settings of ladder and ledge | `model`, `width`, `height`, `sound`, `loudness`; ladder `rung_sound`; ledge `depth` | the size read from the model; one sound for all ladders of a game |
| Settings of the lift | `model`, `size`, `moves`, `called_by`, `speed`, `gain`, `starts_up`, `start_sound`, `moving_sound`, `stop_sound`, `loudness` | the far end as a placed point instead of `moves`; several stops |
| Settings of lever and wheel | `model`, `frame`, `size`, `locked`, `locked_text`, `locked_sound`, `loudness`; lever `turns_by`, `starts_pulled`, `springs_back`, `sticks`, `pull_sound`, `back_sound`; wheel `turns`, `starts_at`, `drives`, `turn_sound`, `end_sound` | `drives` on the door or lift instead of on the wheel, or only through a script |
| Events | ladder, ledge: `taken`, `let_go`, `reached_top`; lift: `sent`, `arrived`, `blocked`; lever, wheel: `grabbed`, `let_go`, `tried_locked`; lever: `pulled`, `pushed_back`; wheel: `turned` (each quarter turn), `fully_open`, `fully_shut` | `arrived` split into up and down; `turned` at every tenth instead of quarter turns |
| Actions | lift: `go_up`, `go_down`, `toggle`; lever, wheel: `lock`, `unlock`; lever: `pull`, `push_back`; wheel: `open`, `shut` | `call` is a reserved word in Rhai, so the lift has `toggle`; a wheel turned to a given share |
| Readings | `is_climbed`; `is_up`, `is_moving`, `is_blocked`; `is_held`, `is_locked`; `is_pulled`; `is_open`, `is_shut`, `percent_open` | fewer: only what an event does not already tell |

**Open choices about machines, for Felipe.** The first option of each is built.

| Choice | Options | Why this one, and what Amnesia does | Undo |
| --- | --- | --- | --- |
| Levers and wheels as bodies | a turn that is counted, with no body; a body on a hinge, as doors | Only the hand moves them, they cost no physics, several turns need no trick and they save as a number. Amnesia: a body on a hinge | `crank.rs`; `HungPlan` is there for a hinge |
| How a wheel is turned | the mouse in circles; from side to side | Amnesia: circles | `CrankPlan::turn` |
| Which way opens | against the clock; with it | As taps and valves do. Amnesia: each model decides | `along` in `CrankPlan::wheel` |
| A lever let go halfway | to the nearer end; stays where it is; to its rest | It is never between the two for a graph. Amnesia: back to its middle, or an end that is set | `rests_at` in `crank.rs` |
| Starting a lift | a press on its platform, or events only; events only | It works as soon as it is placed. Amnesia: only through a script or a lever | default of `called_by` |
| A door with a wheel | only the wheel moves it, and creatures stop at it; the hand and creatures may too | Two things that pull at one door need a rule for who wins. Amnesia: the connection moves it, other ways stay open | `DoorPlan::follow` |
| Pushing and weight | a setting of the level, off where nothing is written and on in new levels; always on | Older levels keep their recordings. Amnesia: always on | default of `pushes_things`, `new_level` in the editor's `orders.rs` |
| Riding where that setting is off | on when the level has a lift; off | A lift would leave him behind | `his_body` in `climb.rs` |
| Words before them | "climb", "pull", "turn", "start the lift", "it does not move"; a hand in the picture | As for the things above. Amnesia: a hand | `offer` in the three files |

**Open choices, for Felipe.** The first option of each is built.

| Choice | Options | Why this one, and what Amnesia does | Undo |
| --- | --- | --- | --- |
| How a ladder is taken | a key while looking at it; by walking into it | Amnesia: the key | the caller of `climb_in_sight` |
| Ledges | only where marked; any ledge in front of him | This page and HPL3: marked. Amnesia: any, found by itself | `ClimbWay::Ledge` |
| Speeds on a ladder | 110 cm/s up, 140 down; others | Not found: Amnesia's are in a file that is not public | `ClimbTuning` |
| Strength of a walking push | 100 N; more | The number of this page. On wood it moves about 17 kg, and heavier things are dragged by hand. Amnesia's is in the same file | `push_force` in `among_loose_things` |
| Heaviest thing pushed by walking | 35 kg, as for lifting; a number of its own | One rule for the player to learn. Amnesia has a number of its own, not public | `heaviest_push` |
| Doors when he walks into them | stay as they are; pushed open | They were built to stop him. Amnesia pushes any body light enough | the test of `hung` in `can_be_pushed` |
| A lift that meets the player | stops until he is away; goes back; crushes him | Nobody is stuck or hurt by surprise. Amnesia: a moving thing can be set to check for collisions | `Passenger` in `Lift::drive` |
| Levels of `rooms` | a second level; the ladder and lift in the first | The first keeps its recordings | `climbs` in `crates/rooms` |

**As built in the starter** (`templates/starter/src/solid.rs`): a level with at least one solid mesh runs on physics; a level of letters alone runs on tiles as before, with the same hashes.

- The player is the walker of step 24, 60 cm wide and at full speed at once, so both kinds of level feel alike. No jumping and no crouching. Ladders, ledges and lifts are there for levels that place them.
- The letters become boxes: rock and the shut door stop everything, crates and barrels stop only bodies.
- Whoever falls until the speed limit is put back at the start.
- The creature walks on points that `CharacterTuning::walkable` finds when the level opens. From where it starts, the body tries each neighbouring square of 40 cm, up to 10 cm beside its middle, and keeps it when it can walk there and back from every neighbour already kept. This is the idea of the path nodes below, made at the start and not in a file. A gap of 85 cm is found for a body of 70.
- `Stalker` is unchanged in its rules and numbers. It asks a `Place` (`tickora-play/src/place.rs`) for distance, sight and the next step; tiles are one, `Around` in the starter is the other. It heads for the furthest of the next ten points it can walk to in a straight line.
- Sight is a trace from its eyes to the player's eyes and chest. The same trace says whether a lamp lights him.
- Sound is muffled when the trace from the ear to 100 cm above the source is blocked, by the way round along the points.
- Cost on a busy Ryzen 5 5500, the starter's cellar with one stack of crates, 2,173 points: a tick 0.11 ms in the middle and 0.41 ms at the 99th percentile, a tick of sound 0.07 and 0.27 ms, opening the level 0.2 s.

## Things that move

- **Tick order:** inputs; held body, doors and lifts get their targets; solver step (4 substeps); player; creatures; impacts become noises; hearing.
- **Fast things.** The solver sweeps moving bodies against the level always. A thrown body is also marked `is_bullet` when it leaves the hand, so it does not pass through other bodies, and loses the mark when it slows to 3 m/s.
- **Sleep:** a pile that hardly moves for half a second costs almost nothing until touched.
- **Heavy on light:** keep stacked weights within about 16 to 1. Small props are not buried under heavy ones.
- Moving compounds are several shapes on one body, from the first solver step. Box3D's own compound type is for static level pieces only and comes late.
- Left out: ropes, cloth, water, vehicles, more than one thread. Ragdolls need only what steps 15 and 16 bring, but wait for skinned creatures. Breaking is a swap for pieces cut in advance, once a game asks for it.

### Grab, drag, throw

- A trace from the eye picks the nearest usable thing within reach. Up to a mass set by the game, 35 kg to start with, it is lifted; above that it is dragged.
- **Held:** a motor joint pulls the body to its place in front of the eye. Amnesia's 400 and 40 per kg are the same as a spring of 3.2 Hz with a damping ratio of 1, which that joint takes directly. The force has a limit, so walls stop the body and it cannot lift the player. Gravity is off while held.
- It drops when more than about 1.1 times the largest hold distance plus 20 cm away. Heavy things slow the walk. What the player stands on cannot be lifted or dragged.
- **Turn:** with a key held, the mouse turns the object, not the view. Scrolling changes the distance.
- **Throw:** speed is set to zero, then one push along the view. Letting go only caps the speed.
- **Drag:** the same joint at the point held, without turning; the player walks no faster than the object.

### Doors, drawers, levers, wheels

| Thing | Joint | Rules on top |
| --- | --- | --- |
| Door | Hinge (revolute) with limits and motor | Shuts itself when let go within 10 degrees of closed: its limit drops to 2 degrees until used again. Can be locked |
| Drawer | Slider (prismatic) with limits and motor | The drawer is one body of thin boxes, so things in it move along |
| Lever | Hinge with a spring to its rest place | Can stick at an end; reports `min`, `middle`, `max`. Built without a body, an open choice below step 28 |
| Wheel (valve) | Hinge with motor, no limits in the joint | The joint reports only half a turn each way, so we add up the turns and stop the motor at the ends. Built without a body, as the lever |

- **The frame is its own static body and the door hangs on it.** Joined bodies ignore each other, so door and frame never jam. Hung on the level itself, a door would pass through walls.
- While held, look input sets the motor's speed and the view stands still. The torque has a limit, so a crate can hold a door shut. Gravity is off for the door. At a limit it stops and does not bounce.
- An agent reads `door 62 degrees` from the joint.

### Noise from impacts

- The solver reports each hit: approach speed, both materials and the place. Loudness is a table for the two materials and a slope for speed and the lighter mass, from 1 m/s up to a cap. To start with: a brick at 6 m/s about 1.0, like a running step; a bottle about 0.8; setting something down gently none.
- It becomes an ordinary `Noise` in `tickora-core`. One noise per object every 12 ticks, the loudest counts. Sounds follow HPL2's limit of 6 in 0.4 s; noises for the creature are not dropped by that limit.
- Scraping above 0.6 m/s makes a quiet repeated noise. The solver has no event for it; we take it from the speed at touching contacts.
- **Who made it.** The stalker answers only noises whose instigator is the player. What the player throws, drops, drags or opens has the player as instigator until it sleeps. A body that is woken or hit at 1 m/s or more takes the instigator of what hit it, so a brick into a stack of cans makes every can the player's noise. If two hits come in one tick the player's wins, then the lower entity index. The instigator is hashed.
- **Change to hearing.** `hear` keeps only the loudest noise and the stalker checks who made it afterwards, so a door the creature pushes would hide a quieter bottle. Games with physics call a second version that drops noises that do not count first. `hear` stays for tile games.

### As built: the hand

Steps 30 to 32, and saving of what is held. `crates/tickora-physics` has `grab.rs`, `hung.rs` and `impact.rs`; `crates/tickora-objects` has the kinds `loose_thing`, `drawer` and `lid`, the setting `drag` of a door, and `holding.rs`, which joins them to the player. The starter shows it in `levels/workshop.level.json` (`--start workshop`).

**Taken from HPL2.** The file names are those of `amnesia/src/game` unless a folder is named.

| Part | From | What was taken, and what is different |
| --- | --- | --- |
| Holding | `LuxPlayerState_InteractGrab.cpp` | The force of 400 for each error and 40 for its change, times the mass; the turn by 100 for each angle, at most 6 radians a second, then 40 and 0.4; the thing keeps its place and turn relative to the camera; 8 cm nearer than the point gripped; it is dropped beyond 1.1 times the longest reach plus 20 cm; no gravity while held; letting go caps both speeds. Different: the mass is not cut to a tenth while held, a limit of 600 N does the same work |
| Throwing | same | Both speeds to zero, then one push along the view divided by the weight, so a stone flies and a chest does not. At most 12 m/s |
| Heavy things | `LuxPlayerState_InteractPush.cpp` | Pushed at the point gripped, in the direction the player walks, less near the wanted speed; the player walks no faster than the thing. Different: the view stays free, and pulling stops before it slides into the player |
| Doors and lids | `LuxPlayerState_InteractRotateBase.cpp`, `LuxPlayerState_InteractSwingDoor.cpp` | The mouse stops turning the view and adds to a speed around the hinge, by the same product of arm and push, with the same slowing by 3 and the same stop when the mouse stands still. Walking counts as a hundredth. It slips out of the hand at 1.2 times the first distance plus 50 cm. The motor of the joint follows that speed, in place of a torque worked out by hand |
| Drawers | `LuxPlayerState_InteractSlide.cpp` | The same along a line, by 850, at most 2.5 m/s and not 5. Different: moving the mouse up and down also pushes along the view, as for a door, because a player who looks straight at a drawer could not move it otherwise |
| The latch | `LuxProp_SwingDoor.cpp` | A door let go within 10 degrees shuts itself; it swings there at 60 degrees a second in place of a jump. A drawer does so within 2 cm |
| Blows | `HPL2/core/sources/physics/SurfaceData.cpp`, `Physics.cpp` | A sound from a least speed on, a second one for a hard blow, at most 6 within 0.4 s |

HPL2 keeps several of its numbers in a settings file of the game that is not in the public source: the largest forces, the weights that slow the player, the speeds after letting go. Those in `GrabTuning` are ours.

**Hinge and slider** are the revolute and prismatic joints of the solver (Box3D), with a still body as the frame, as planned. A hung body meets loose things only, never the level or another hung body, so a leaf cannot jam in its frame, and a drawer cannot in its cabinet. A door with `drag` stops at the player and at a creature, and creatures open it by driving the same joint. Nothing was needed from Bullet or a Rust crate.

**Noise of a blow** is speed above 1 m/s, times the root of the lighter weight against 3 kg, times how the two materials ring (metal 1.5, stone 1.1, wood 0.8, flesh 0.3), times the `loudness` of the thing. A stone of 3 kg at 6 m/s gives about 1, a running step. One noise for each thing every 12 ticks. It has no maker, as the noise of a door has none, so every creature comes to look, whoever threw it. The rule above on who made it was written for the stalker of the letters, which this does not reach.

**State.** What is held is part of the state of the objects, hashed and saved only while something is held. The states of loose and hung things, and the joints in the hash of the physics, exist only in levels that have such things. All other levels keep their hashes; the recordings of the starter and of the mine prove it.

**What the tests found.** A thing held still for half a second fell asleep in the solver and stayed in the air when it was let go. It is woken now, and a test holds one for seven seconds first.

**Cost**, `cargo run --release -p tickora-objects --example loose_things_cost`, on the Ryzen 5 5500 while others worked on it. One tick, with everything on this page:

| Loose things | Median | 99th percentile | Worst |
| --- | --- | --- | --- |
| 50 at rest | 0.01 ms | 0.01 ms | 0.09 ms |
| 50, one thrown up every tick | 0.25 ms | 0.51 ms | 0.64 ms |
| 50, all thrown up every second | 0.27 ms | 0.68 ms | 0.81 ms |
| 100, all thrown up every second | 0.73 ms | 1.72 ms | 1.91 ms |

At 30 pictures a second two ticks run for each, so 50 moving things take about 1.7 ms of the 33.3 on the older processor, by the factor of "Time limits". The room of this measurement is made of boxes; a level of many triangles costs more and was not measured.

**Not there yet:** nothing scrapes; the distance of a held thing has no button on a controller, only the wheel of the mouse; a thing pulled out of the hand by a creature; a lock on a drawer or a lid. Nobody has played it by hand: every proof is a bot, a test or a picture.

**Changed while the game plays:** `can_be_held` and `loudness` of a loose thing, `loudness` of a drawer and a lid, and of a door to drag all that a door takes. What makes the body or its hinge waits for the next Play, and Details names it: `acts_at_once` and `needs_another_body` in `changing.rs`.

**Next step:** the scrape, from the speed at touching contacts. Pushing is built, in steps 26 and 28 above.

**Open choices, for Felipe.** The first option of each is built.

| Choice | Options | Why this one, and what Amnesia does | Undo |
| --- | --- | --- | --- |
| Hold the button or press twice | hold it, letting go drops the thing; one press takes and the next drops | Amnesia: hold. A switch for those who cannot hold a button could come later | the `LetGo` in `tick` of the starter's `game.rs` |
| Keys | left button or E holds, right button throws, Q with the mouse turns, wheel moves it; others | Amnesia: left, right, R, wheel. R starts the starter again, so Q | `KEYS` and `LAYOUTS` in `game.rs` |
| How a new door opens when nothing is set | by a press; by dragging | Your order for this work: doors stay as they are. Amnesia: dragging. `objects.md` recommends dragging | default of `opens_by` in `engine_kinds.rs` |
| Double doors with `drag` | open by a press; two bodies on two hinges | One object has one body now. Amnesia moves each leaf alone | `HungPlan::door` for each side |
| Where dragging begins | above 35 kg, for every game; a setting of each thing | Amnesia: each thing is a grab or a push thing, whatever it weighs | `lifts_up_to` in `GrabTuning` |
| Strength of a throw | one for all, divided by weight; a setting of each thing | Fewer settings. Amnesia: a setting of each thing, `GrabThrowImpulse`, 10 when not set | `throw_push` in `GrabTuning` |
| What a held thing does to the player | passes through him until it is clear of him; blocks him | Amnesia: the same | `not_in_his_way` in `holding.rs` |
| Things held at an exit | let go before the player leaves; come along | The recommendation already noted for exits. The Bunker lets things thrown into the crossing pass | `go_to_another_level` in the starter's `cellar.rs` |
| A thing that falls out of the level | returns to its first place 30 m further down; is gone | Rule of this page for things needed to finish. Not found for Amnesia | `FALLEN_OUT_CM` in `loose.rs` |
| Words before a thing | "pick up", "drag", "pull", "lift"; only a hand in the middle of the picture | The starter has no such picture yet. Amnesia: a hand, no words | `offer` in `loose.rs` and `hung.rs` |
| Numbers of loudness and of the hand | those above | Not found: Amnesia's are in files that are not public | `ring`, `how_loud`, `GrabTuning`, `TURNS`, `SLIDES` |
| New hit sounds of the starter | made by our own synthesiser, levelled with Keel's meter; recordings | No download needed. Nobody has listened to them | `art/synth_hits.json` |
| Weight, size and hinge changed while the game plays | wait for the next Play, and Details says so; the body is made again where it is | A new body forgets what it touches, and one in the hand would be lost. Amnesia: not looked up | `acts_at_once` in `changing.rs` |

No choice of architecture was made: joints, the frame and the solver are as this page and ADR 0007 had them.

## Looking, hearing, reaching

| Question | How |
| --- | --- |
| Can it see the player? | Traces from its eye to the player's eye and chest; either is enough. Bodies and level parts that stop sight count, so crouching behind a crate needs no special rule |
| Is this lamp lighting the player? | The same trace from the lamp |
| How muffled is a sound? | A clear trace means none; otherwise a fixed share set by the game, starting at 40%. With path nodes, the detour along them by the formula in `GridOccluder` |
| What am I pointing at? | The eye trace, stopped by walls, so nothing is usable through a door |

Traces and overlaps give their results in a fixed order: distance, then entity index. The order in the solver's tree is not used, since it changes with the tree.

## Creature movement and paths

- **Path nodes,** as HPL3. A tool places them every 40 cm on walkable floor where the creature's body fits, and links neighbours when its walker gets from one to the other. The result is whole numbers in the level's file. A designer can add or remove nodes.
- **Search** is A* with whole-number costs; equal costs go to the lower node number. A route is worked out only when the target moves to another node or something blocks the way, at most one per creature per tick.
- **Walking:** if a sweep to the target is clear, it goes straight. Otherwise it heads for the furthest node it can reach straight, which also rounds off corners.
- **Doors:** a link through a door knows the door. An unlocked one is pushed open, with its noise; a locked one is struck until it gives, if the game allows it, otherwise the link is closed.
- **Stuck:** if it moves less than a third of what it should for a second, it plans again, then gives up and searches.
- `Stalker` keeps its four modes and numbers. Its *place* becomes a small trait with two versions, tile and node. The tile version runs the same code and keeps its hashes.

## What an agent sees

- **Components** through the tools that exist: `body`, `character` (standing, crouching, on ground, slope, blocked by), `hinge` and `slider` (value, limits, speed, state, locked), `impact`, `route` (next node, nodes left, blocked by).
- **One new tool, `tickora_probe`,** read only: a trace, a fit test, a sweep or a route between two points. It says what was hit, where, and its name. An agent can ask "does the player fit through here" without playing it.
- **`tickora_screenshot` gets a `collision` view:** shapes as lines over the picture, coloured by what they stop, with path nodes and contacts.
- **Scenarios** compare the new fields as they are. "Throw the brick, the creature goes there, the player gets out" needs no new assertion.
- Messages name things: "door `store` blocked by body `crate_2`".

## Save and replay

- **Hash.** All state that affects a later tick is hashed: places, turns and speeds as `Fx`, sleep timers, contact and joint impulses, what is held, instigators. Values cross to `Fx` without loss, so two different states never look the same because of rounding.
- **Replay stays the first save.** `.tkil` files keep their format. New inputs (crouch, jump, use pressed and released, throw, turn, scroll) are new tags in games that want them; no old tag is reused.
- **Physics makes loading slower.** At the 1.0 ms median below, an hour of play would add about 3.6 minutes. So `PhysicsWorld::save` and `load` write the whole solver: bodies, shapes, contacts with impulses, joints, sleep state, id lists and trees. Without the impulses a pile moves on load. `box3d-rust` has this as `recording/snapshot`, about 2,000 lines without `unsafe`.
- **As built.** `crates/tickora-physics/src/saving.rs` and `crates/tickora-solver/src/world/saved.rs`. The solver's types are written with serde instead of a port of the snapshot, meshes come from the level again, and height fields are refused. The other components are read back too: `docs/design/saving.md`.
- Tile games and their sessions do not change. When the mine takes physics up, old mine sessions load but end differently, as `docs/compatibility.md` says.

## Time limits

The target is a processor from the GTX 1080's time; we take the Core i7-6700K. PassMark lists it at 2,495 single thread and our Ryzen 5 5500 at 3,062 [21], so our times are multiplied by 1.25. That is an estimate until someone runs it there. Physics uses no graphics card time.

| Part, per tick, on the Ryzen | Median | 99th percentile |
| --- | --- | --- |
| Player | 0.15 ms | 0.25 ms |
| 24 awake objects on level triangles | 0.55 ms | 1.35 ms |
| Creature, with sight and a route | 0.25 ms | 0.35 ms |
| Sleeping objects | 0.05 ms | 0.05 ms |
| **All** | **1.0 ms** | **2.0 ms** |

At 30 frames a second two ticks run in each frame. After a slow frame up to 5 run at once, which is why the 99th percentile has a limit.

**What to expect:** float `box3d-rust` 0.5.0 took 0.09 to 0.13 ms for 64 falling boxes on this machine, and `fixed3d` reports 2.9 to 3.2 times that for stacks, so about 0.3 to 0.4 ms. Level triangles and the player come on top. Our own port is not measured.

**Stop or go, step 29.** A headless example runs the player walking among 24 bodies of mixed shapes that never sleep, on a level of 2,000 triangles, for 3,600 ticks, five times, with nothing else running:

- **Go:** 0.70 ms median and 1.60 ms for the 99th percentile, together, and the scene hashes match.
- **One repair step:** missed by less than two times. Measure where the time goes, fix, measure again.
- **Stop and ask Felipe:** missed by more, or still missed after the repair.

Guidance for levels: 24 awake objects, 100 in all, 30,000 collision triangles. Going over warns and is not cut off.

## Build steps

Each step is one agent of about 80 turns, in its own worktree, and ends with its check, formatting, lints and the full test run. Steps with the same letter can run in parallel: they own different files. Only the owner of a file edits it; a fault found in someone else's file is reported, not fixed. Steps 5 and 22 add the empty modules and crates that later steps fill, so parallel agents never edit the same `lib.rs` or `Cargo.toml`. Paths in part one are inside `crates/tickora-solver/`, without `src/`.

**Part one: the solver**

| # | Run | Step and files | Done when |
| --- | --- | --- | --- |
| 1 | alone | Freeze sources in `work/reference/`; `tools/port_box3d/` strips comments and changes types; empty crate, `LICENCES.md`, workspace entry and test profile | `tests/tools/test_port_box3d.py` passes; no comment left in its output; hashes of both sources recorded |
| 2 | alone | Numbers: `real.rs`, `wide.rs` (256 bits), `trig.rs`, from the `fixed` library | `tests/numbers.rs`: limits, rounding, division by zero, roots and sines against `f64` within the C tolerances |
| 3 | alone | `math_functions/`, `inverse.rs`, and `constants.rs`, which the bounds checks need. `TriangleFeature` lives in `math_functions/types.rs`, not in `manifold/` | `tests/maths.rs`: all of `test_math.c` except the support search |
| 4 | alone | Import the lower half: ids, containers, `geometry/`, `distance/`, `hull/`, `manifold/`, `dynamic_tree/`, `mesh/`, `height_field/`. The hull builder's pointer lists become indices | Compiles with no `f32`, no `unsafe`, no comment; every module listed `unchecked` |
| 5 | alone | Import the upper half without joint kinds: `body/`, `shape/`, `types/`, `world/`, `broad_phase/`, `contact/`, `solver/`, `solver_set/`, `island.rs`, `constraint_graph.rs`, `contact_solver/`, `sensor.rs`, `joint/` frame | A box dropped on a box comes to rest and sleeps |
| 6 | alone | Import the joint kinds; put `Inverse` in every place that needs it: `body/mass.rs`, `solver/`, `contact_solver/`, `joint/` | A 1,000 kg body and a 0.1 kg body gain the right speed from a push; a hinge holds |
| 7 | A, after 6 | `distance/`, `geometry/`: rays in 128 bits, restart, stalled sweeps | `tests/distance.rs`, `tests/geometry.rs`; the stored results of step 7 in the table above |
| 8 | A | `hull/`: exact support, bulk mass, cylinder | `tests/hull.rs`: `test_hull.c` except box on box |
| 9 | A | `dynamic_tree/`, `broad_phase/`, `aabb.rs`, `table.rs`, `bitset.rs`: empty boxes, sorted pairs | `tests/tree.rs`: `test_dynamic_tree.c`, `test_broad_phase.c`, `test_container.c` |
| 10 | A | `body/`, `types/`, `events.rs`, `solver/`: least inertia, push and spin step, sweeps in the world | `tests/body.rs`: `test_body.c` except time of impact |
| 11 | A | `shape/`, `sensor.rs`, `world/`: queries, sensors, settings | `tests/shape.rs`, `tests/world.rs`, `tests/query.rs` |
| 12 | A | `contact/` except mesh files, `solver_set/`, `island.rs`, `constraint_graph.rs` | `tests/contact.rs`: recycling, events, sleep and wake |
| 13 | A | `contact_solver/`, written again from the plain C path | `tests/contact_solver.rs`: `test_restitution.c`, `TestFrictionCapWrap`, overflow pile |
| 14 | A | `mesh/`: build, marked edges, tree, casts | `tests/mesh.rs`: `test_mesh.c` except capsules |
| 15 | A | `joint/` frame, `revolute.rs`, `prismatic.rs` | `tests/joint_hinge.rs`: their tests in `test_joint.c`, limits and motors at very large and very small values |
| 16 | A | `joint/`: `spherical.rs`, `motor.rs`, `weld.rs`, `distance.rs`, `parallel.rs` | `tests/joint_other.rs`: their tests in `test_joint.c` |
| 17 | A | `height_field/` | `tests/height_field.rs`: `test_height_field.c` |
| 18 | B, after 7, 8 | `manifold/` except triangle files, from `convex_manifold.c` | `tests/manifold.rs`; the stored contact results. **First check of the port, below** |
| 19 | C, after 14, 18 | `manifold/triangle*.rs`, `contact/mesh_*.rs`, with the C sort order | `tests/triangle.rs`; a box slides over 20 seams without a jolt |
| 20 | C, after 7 to 13, 15, 16, 18 | `tests/scenes/`: joint chains, query spawn, ragdoll. May fix any solver file except those of 19 | Every stored hash and sleep tick of these three matches |
| 21 | after 17, 19, 20 | `tests/scenes/`: mesh drop, falling ragdolls, wave pile. May fix any solver file | All hashes match, on Windows and Linux, debug and release |

**The first check of the port, after step 18:** count the rows in `ported/` for steps 7, 8 and 18. If more than a third say `rewritten`, or a difference cannot be traced to a named function, stop and ask Felipe about porting `fixed3d` from the C instead.

**Part two: `rooms`.** Paths are inside `crates/tickora-physics/src/` unless they say otherwise. Steps 22 to 27 need no finished solver, so they run beside 19 to 21.

| # | Run | Step and files | Done when |
| --- | --- | --- | --- |
| 22 | after 7, 8, 9, 11, 14 | The crate: `units.rs`, `world.rs`, `body.rs`, `material.rs`, `query.rs` | Out and in again changes nothing; results in fixed order; the hash moves when any stored value does |
| 23 | D | `level.rs`, `crates/tickora-collision/`, node names in `crates/tickora-render/src/mesh.rs` | Same bytes on Windows and Linux; each bad input fails with the part's name |
| 24 | D | `character/mod.rs`, `character/ground.rs`: walk, steps, slopes, jump, crouch, on levels typed in the test | The C mover tests; 25 cm steps at walk and run, 31 cm refused, 45 degrees holds, 46 slides, no standing in a 150 cm passage; 1,000,000 random ticks never leave the room |
| 25 | E, after 23, 24 | `crates/rooms`: a crooked room, stair, ledge, crawl passage; window and MCP | **First playable.** A scenario climbs the stair, drops and crawls; one hash on both systems; Felipe walks it |
| 26 | E | `climb.rs`: ladder and climb areas | Up, down, from above, blocked halfway; falls when let go |
| 27 | E | `senses.rs`; `tickora_probe` and the `collision` view in `crates/tickora-mcp`, `crates/tickora-render` | No sight through a wall or behind a half-height block when crouched; fixed muffling; prompts not through walls |
| 28 | after 21, 24 | `character/riding.rs`, `character/pushing.rs`: weight, push limit, lifts | The player stands on a crate for a minute and it moves less than 1 cm; tips it at the edge; climbs two crates to a ledge; rides a lift up and down; cannot push 200 kg |
| 29 | after 23, 28 | `crates/tickora-physics/examples/cost.rs` and the measurement above; pile tests | **Stop or go.** Also: at rest no overlap above 1 cm, or 1.5 cm under a load ten times heavier; a brick at 30 m/s and a spinning plank never leave the room; 5 stacked boxes sleep within 3 s |
| 30 | F, after 29 | `grab.rs`: hold, turn, scroll, throw, drag | A held box stops at a wall and never lifts the player; a 60 kg crate is dragged, not lifted |
| 31 | F | `hinge.rs`, `slider.rs` | Latch, lock, blocked by a crate, contents of a drawer move with it, a valve of three turns stops at both ends |
| 32 | F | `impact.rs`; second hearing function in `crates/tickora-core/src/noise.rs` | A bottle is heard where it lands; setting down is silent; the cans are the player's noise; a louder noise of its own does not hide the bottle |
| 33 | F | `crates/tickora-play/src/nav.rs`; `tools/nav_build/` | Every node is reachable by a walker; equal routes on both systems |
| 34 | after 33 | `crates/tickora-play/src/stalker.rs`, `place.rs` | Tile hashes of the mine and starter unchanged; the four modes on a small node map |
| 35 | F | `save.rs`; `snapshot.rs` in `tickora-solver` | Saved in mid fall with a hinge turning, loaded, then 600 ticks with the same hash each tick |
| 36 | after 25 to 35 | `crates/rooms`: climb areas, loose things, doors, drawer, valve, creature, detour muffling, scenarios, session | **Second playable.** A scenario distracts the creature with a throw and escapes; the creature opens a door; full time table within limits |
| 37 | Felipe | He plays `rooms` and judges walking, holding, doors and the creature | His answers are written here. **Nothing below starts before this** |

**Part three: after the review**

| # | Run | Step and files | Done when |
| --- | --- | --- | --- |
| 38 | alone | `Shape::HeightField` in the level file; then the tapered capsule from Jolt: `geometry/tapered.rs` in the solver, `Shape::TaperedCapsule` | The player walks over a hill with a hole in it; Furthest point against a slow version; one end inside the other acts as a sphere; Jolt's notice added |
| 39 | after 38 | Static compound from `compound/` | `test_compound.c`; worth doing only if a level has thousands of pieces |
| 40 | last | The mine: stair in real height, things to carry, one real door. Its own short plan is written first, since it is more than one step | Every mine scenario passes or is replaced with a reason; frame time before and after; Felipe judges pictures |

The level set shape comes only when a game needs hollow debris. No fixed-point version was found, so it needs its own design. The shapes for cloth and flesh wait until Tickora has either.

**Places to stop:** after step 27 there are free-form rooms to walk, climb, look and listen in, with nothing loose and no creature. After step 36 there is a horror game.

## Risks

| Risk | What we do |
| --- | --- |
| Retyped code compiles and is wrong | `ported/` lists every function; stored results; first check after step 18 |
| A scene hash is wrong and cannot be traced | Scenes in small steps; then ask to run the C once |
| Imports in steps 5 and 6 are too large for one agent | Hand over at a module border with the crate compiling; joint kinds one by one |
| 128-bit division is slow on Windows | Measured in step 2 on the Ryzen: 9 ns with the compiler's own division, 2 to 6 ns with `div_i128`, which takes a 64-bit path when both numbers fit. A plain `Real` quotient takes 3 ns, a 256-bit one 38 ns. `cargo run --release -p tickora-solver --example number_cost` repeats it |
| The float code follows a newer Box3D than `fixed3d` in places | List the differences before each module starts; the C decides |
| The hanging capsule feels like floating, or the eye bobs on stairs | Spring numbers are tuning; Felipe walks step 25 early |
| Boxes jolt at mesh seams | Marked edges, step 19; the newest `box3d-rust` has more work on it, to take later |
| The player blocks the way out with loose things | Rule for levels: nothing needed to finish may be blocked by them, and key objects that are lost return to their start |
| Doors and grabbing need long tuning, as they did for Frictional [19] | All numbers in one struct per game; Felipe tries steps 36 and 37 |

**What would overturn the plan:**

- Too many rewritten functions at the first check: port `fixed3d` from the C.
- Stop at step 29: `box3d-rust` or `rapier3d` in floats behind the same `tickora-physics` names. That needs an ADR from Felipe, because ADR 0001 forbids floats in hashed state.
- Crates that shake or trap the player at step 28: the dynamic mover, with the mover and pogo joints of `fixed3d`.

## Sources

- 1. HPL3 Artist's Guide: https://oldwiki.frictionalgames.com/hpl3/game/guides/artists_guide
- 2. HPL3 static objects: https://oldwiki.frictionalgames.com/hpl3/engine/static_objects
- 5. HPL3 areas: https://oldwiki.frictionalgames.com/hpl3/game/areas
- 7. HPL2 entity types: https://wiki.frictionalgames.com/page/HPL2/TDD/Entity_Types
- 11. HPL3 prop types: https://oldwiki.frictionalgames.com/hpl3/game/prop_types
- 15. HPL3 path nodes: https://wiki.frictionalgames.com/page/HPL3/Areas/PathNode_Area and https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Tutorials/Ghouls
- 16. Empty bottle, fan wiki: https://amnesia.fandom.com/wiki/Empty_bottle
- 17. Breaking doors in the Bunker: https://primagames.com/tips/how-to-break-open-wooden-doors-and-padlocks-in-amnesia-the-bunker
- 18. The Bunker's controls: https://www.gamepressure.com/amnesia-the-bunker/controls/zb10cb5
- 19. Frictional on physics in Penumbra: https://frictionalgames.com/?p=336
- 21. PassMark: https://www.cpubenchmark.net/compare/2565vs3001/Intel-i7-6700K-vs-AMD-Ryzen-5-1500X and https://www.cpubenchmark.net/compare/2794vs4807/Intel-i7-6900K-vs-AMD-Ryzen-5-5500
- HPL2 code, all under https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/ : 3 character body: `HPL2/core/sources/physics/CharacterBody.cpp`; 4 normal movement: `amnesia/src/game/LuxMoveState_Normal.cpp`; 6 grab: `amnesia/src/game/LuxPlayerState_InteractGrab.cpp`; 8 push: `amnesia/src/game/LuxPlayerState_InteractPush.cpp`; 9 rotating things: `amnesia/src/game/LuxPlayerState_InteractRotateBase.cpp`; 10 swing door: `amnesia/src/game/LuxProp_SwingDoor.cpp`; 12 surfaces and impact limit: `HPL2/core/sources/physics/SurfaceData.cpp and Physics.cpp`; 13 grunt: `amnesia/src/game/LuxEnemy_Grunt.cpp`; 14 node generator: `HPL2/core/sources/ai/AINodeGenerator.cpp`; 20 blocked sounds: `HPL2/core/sources/sound/SoundEntity.cpp`
