# Collision shapes: what Unreal has and how Tickora gets it

Felipe asked for every shape Unreal supports. This is the working record of that research, 128 searches; the solver choice is in `physics-solver.md`. Claims about Box3D, Jolt, Bullet and Amnesia were read in their source code.

## The shapes

Unreal's list comes from [`KAggregateGeom`](https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/KAggregateGeom) and its [collision guides](https://dev.epicgames.com/documentation/en-us/unreal-engine/simple-versus-complex-collision-in-unreal-engine).

| Shape | In Unreal | Box3D family | Use in a horror game |
| --- | --- | --- | --- |
| Sphere | Moving and static | Yes | Thrown stones, lamps |
| Box | Moving and static | Yes, as a hull | Crates, doors, drawers |
| Capsule | Moving and static | Yes | Player, creatures, ragdoll limbs |
| Convex hull | Moving and static | Yes | Most props |
| Several of the above on one body | Moving and static | Yes, as separate shapes on the body | Tables, open boxes, carts |
| Triangle mesh | Static only | Yes, static only | Level geometry |
| Height field | Static landscape, with holes | Yes, static, with holes | Outdoor ground |
| Tapered capsule | Mainly cloth | No | Coats, long limbs |
| Level set | Chaos destruction | No | Debris with hollow shapes |
| Skinned level set, machine-learned level set, skinned triangle mesh | Cloth and flesh | No | None found |

- **Box3D's own "compound" type is [static only](https://github.com/erincatto/box3d/blob/main/docs/compound.md).** It is for baked level pieces. A moving table is one body with several shapes, so the port needs that first and the compound type later, if at all.
- Unreal has no cylinder; [people have asked for one](https://forums.unrealengine.com/t/feature-request-cylinder-shaped-collisions/378604). Box3D [makes a hull](https://github.com/erincatto/box3d/blob/main/docs/collision.md) from a height, radius and side count, which serves for barrels and wheels.
- An open box or drawer is several thin boxes. [Unity](https://docs.unity3d.com/Manual/physics-optimization-cpu-collider-types.html) also needs several colliders for hollow moving things.
- Round shapes must not be scaled unevenly: Unreal's drawn and real capsules [disagree](https://issues.unrealengine.com/issue/UE-241329) and [Godot does not support scaling shapes](https://docs.godotengine.org/en/4.2/tutorials/physics/troubleshooting_physics_issues.html). The importer refuses uneven scale on spheres and capsules and bakes it into hulls.

## Build order

1. Sphere, capsule, box, convex hull, cylinder as a hull, and several shapes on one body.
2. Triangle mesh for the level.
3. Height field.
4. Tapered capsule, ported from Jolt.
5. Level set, only when destruction needs it. Broken pieces are hulls until then.

The three skinned kinds serve cloth and flesh, not rigid bodies, and are left out until Tickora has either.

**Tapered capsule.** It is two spheres of different size and the skin stretched between them. The furthest point in a direction is the further of the two spheres' furthest points; that one rule is all the general contact code needs. [Jolt](https://github.com/jrouwe/JoltPhysics/blob/master/Jolt/Physics/Collision/Shape/TaperedCapsuleShape.cpp) has it, with two extras to copy: shrink both radii by the smaller one and add it back as a margin, and turn the shape into a sphere when one end swallows the other. [Bullet](https://github.com/bulletphysics/bullet3/blob/master/src/BulletCollision/CollisionShapes/btMultiSphereShape.cpp) does the same for any number of spheres. [parry](https://docs.rs/parry3d/latest/parry3d/shape/index.html) has none: its "round cone" is a cone with rounded edges.

**Level set.** The usual method looks up points of one body in a grid of distances around the other. It makes many contacts, which [Newton, the robotics engine](https://newton-physics.github.io/newton/1.2.0/concepts/collisions.html), then thins out. We found no fixed-point version, so ours would be new work: one more reason to leave it last.

## Where shapes go wrong

- Triangles have no thickness and one side; fast or thin things pass through ([Bepu](https://github.com/bepu/bepuphysics2/issues/258)). Level meshes are closed, with real wall thickness.
- Sliding across mesh seams hits hidden edges. Box3D handles this only if the mesh is built with [`identifyEdges`](https://github.com/erincatto/box3d/blob/main/docs/collision.md) on, so our level builder always marks edges.
- Ragdoll limits below about 5 to 15 degrees are unstable; lock the axis instead. Joined bodies may differ 2 times in mass, but 10 times can shake ([Unity](https://docs.unity3d.com/Manual/RagdollStability.html)).
- Things stacked on a large turning platform drift in Box3D unless [contact recycling is off](https://github.com/erincatto/box3d/blob/main/docs/known_limitations.md) for it.
- A saved game must keep sleep state, speeds and contact impulses, or piles move on load.

**Fast and thrown things.** Box3D [sweeps moving bodies against static ones by default](https://github.com/erincatto/box3d/blob/main/docs/simulation.md), so a thrown bottle does not leave the room. Against other moving bodies it sweeps only those marked `isBullet`, and never two of those against each other. A thrown prop gets the mark when it leaves the hand and loses it when it slows down.

**Sensors.** Box3D's [sensors](https://github.com/erincatto/box3d/blob/main/src/sensor.c) see static, kinematic and moving shapes, and so does `fixed3d`. Three limits: both shapes need `enableSensorEvents`, the visitor must be convex (never a level mesh), and there is no sweep, so a fast thing can cross a thin trigger unseen. Triggers are made thick.

## The player on stairs, slopes, lifts and crates

Box3D has two sample characters. Neither is part of the library, so we port the sample too.

| | [Geometric mover](https://github.com/erincatto/box3d/blob/main/samples/geometric_mover.cpp) | [Dynamic mover](https://github.com/erincatto/box3d/blob/main/samples/dynamic_mover.cpp) |
| --- | --- | --- |
| What it is | A capsule outside the simulation | A body that cannot turn, driven by two special joints |
| Stairs | A spring on a downward ray lifts it over steps | Same, and reaches further down while on the ground |
| Steep slopes | No check | Too steep above about 45 degrees; eight more rays look for better footing |
| Lifts | Not handled | Moves with a kinematic platform marked as one |
| Pushing | Pushes as if its weight were endless | Pushes and is pushed like any body |

**Recommended: the geometric mover, plus the missing rules below.** It is the same kind as HPL2's and keeps the player out of the solver, where a crate cannot throw them. The dynamic one is the way out if crates still shake.

- **Weight on what you stand on:** a steady push of mass times gravity at the contact point, not a landing blow. [Jolt](https://github.com/jrouwe/JoltPhysics/blob/master/Jolt/Physics/Character/CharacterVirtual.cpp) and [HPL2](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/physics/CharacterBody.cpp) both do this, and HPL2 switched the landing blow off as "very unstable".
- **Limited sideways push:** Jolt caps it at 100 N by default and removes its downward part. HPL2 sets a force and a heaviest pushable mass, and does not push what is underfoot. [Unity's sample](https://docs.unity3d.com/ScriptReference/MonoBehaviour.OnControllerColliderHit.html) also skips things below.
- **Lifts** are moved by speed, never by setting their position, as [Unity](https://docs.unity3d.com/Packages/com.unity.charactercontroller@1.2/manual/moving-platforms.html) advises, and the player adds the speed of what is underfoot.
- Standing on a loose crate goes wrong in [Unreal](https://forums.unrealengine.com/t/character-standing-on-physics-object-glitches/447072) and [Godot](https://forum.godotengine.org/t/why-cant-my-character-stand-on-rigid-body/23674). It gets its own test scene.
- **Ladders in Amnesia** are an [area, not a shape](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxPlayerState_Ladder.cpp). Using one turns gravity off, slides the player onto it in 0.5 s (1.2 s from above), then moves only up and down, checking that the body fits. At the top the player is walked forward until there is ground.

## Doors, grabbing and breaking

- Frictional used [physics for all interaction](https://gamedeveloper.com/pc/interview-how-frictional-games-does-frightening-without-fighting) because animating drawers was too expensive, with [three verbs](https://frictionalgames.com/?p=336): grab, push, move.
- **Frames.** A Box3D joint [stops its two bodies from colliding](https://github.com/erincatto/box3d/blob/main/docs/simulation.md) by default. The frame is therefore its own static body and the door hangs on it, so the two cannot jam. Hung on the level body, the door would also pass through walls. Hinge limits do the stopping.
- **Closing.** Amnesia's [swing door](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxProp_SwingDoor.cpp) shuts itself when let go within 10 degrees of closed: its upper limit drops to 2 degrees until used again. At its limits it stops dead instead of bouncing.
- **Moving a door** is a [wanted turning speed](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxPlayerState_InteractRotateBase.cpp) from the mouse, reached with a capped torque, gravity off. A blocked door then presses, but not without limit.
- **Holding** is a [position-error and damping force](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxPlayerState_InteractGrab.cpp), 400 and 40 per kg in Amnesia, with a cap. Gravity and contact with the player are off while held. On release speed is capped, and contact returns only once the prop is clear of the player. Half-Life 2 [works alike](https://forum.godotengine.org/t/hl2-amnesia-style-physics-object-manipulation/133886), with a [35 kg limit](https://github.com/ValveSoftware/source-sdk-2013/blob/master/src/game/server/props.cpp).
- **Newton settings in Amnesia:** [steps of at most 1/60 s and "medium" accuracy](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/resources/WorldLoaderHplMap.cpp), which is [solver model 2, friction model 1](https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/impl/PhysicsWorldNewton.cpp), with continuous collision on for every material.
- Breakables swap the model for pieces cut in advance, as [Unreal](https://dev.epicgames.com/documentation/unreal-engine/fracturing-geometry-collections-user-guide) does with Voronoi cuts.
- Impact sounds follow Source's [surface table](https://developer.valvesoftware.com/wiki/List_of_CS:GO_Surface_Types): hard and soft hits, rough and smooth scrapes, each with a speed threshold.

## Starting numbers for materials

Densities: [solids](https://www.engineeringtoolbox.com/density-solids-d_1265.html), [woods](https://www.engineeringtoolbox.com/wood-density-d_40.html), [coal](https://www.engineeringtoolbox.com/classification-coal-d_164.html). Friction: [dry pairs](https://www.engineeringtoolbox.com/friction-coefficients-d_778.html). Hollow props use their real weight, not the density of a solid block. Box3D gives each shape one friction value and [uses the square root of the two multiplied](https://github.com/erincatto/box3d/blob/main/docs/simulation.md), so we pick one per material that lands near these pairs.

| Material | kg per cubic metre | Friction, dry |
| --- | --- | --- |
| Wood | Pine about 500, oak 600 to 900 | On wood 0.25 to 0.5, on stone 0.2 to 0.4, on metal 0.2 to 0.6 |
| Stone | 2,300 to 2,800 | On stone: not found |
| Steel | 7,820 | On steel 0.5 to 0.8 at rest, 0.42 sliding |
| Coal | Lump 1,200 to 1,800, loose heap 670 to 930 | Not found |
| Flesh | About [1,070](https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/8527250), from a patent text | Skin on metal 0.8 to 1.0 |

## Authoring

- Hulls from a concave model: [`miniacd`](https://github.com/kylc/miniacd) (Rust, CoACD method), then CoACD and V-HACD (C++). On a set of household objects with moving parts, [CoACD's authors](https://ar5iv.labs.arxiv.org/html/2205.02961) needed 20 hulls where V-HACD needed 45, in 253 seconds against 206, and in their example V-HACD filled the hole in a drawer handle. Tables and chairs are still better as hand-placed boxes.
- Names in Blender: accept Unreal's `UBX_`, `USP_`, `UCP_`, `UCX_` prefixes.
- Ragdoll capsules can be fitted per bone from skin weights, as [3ds Max](https://download.autodesk.com/us/3DSmax/2012help/files/GUID-7754EA4E-282A-4631-92E3-D8750DE362C-1323.htm) does.
- Navigation candidates: [`rerecast`](https://docs.rs/crate/rerecast/latest), a Rust port of Recast, and [`recastnavigation-rs`](https://lib.rs/crates/recastnavigation-rs), a wrapper around a deterministic C++ fork, so not free of `unsafe`.

**Licences, as each project states them:** Box3D, `fixed3d`, Jolt and CoACD MIT; Bullet zlib; V-HACD BSD-3-Clause; parry and `miniacd` Apache-2.0; `rerecast` MIT or Apache-2.0; `recastnavigation-rs` MPL-2.0; Amnesia's code GPL-3.0, read here for how it behaves, not to copy.

## Not found

- Friction of coal and of stone on stone; tune by eye. Havok's own advice on characters and crates.
- The values in Amnesia's `game.cfg`: heaviest pushable mass, push force, step height, ladder speed. The public code reads them from the game's files.
- How SOMA and The Bunker do ladders and doors. All Frictional code above is Amnesia: The Dark Descent.
- Hull quality for tables and chairs alone. Two links refused our check: the Unreal capsule issue and Source's surface table.
