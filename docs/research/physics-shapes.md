# Collision shapes: what Unreal has and how Tickora gets it

Felipe asked for every shape Unreal supports. This is the working record of that research; the solver choice is in `physics-solver.md`.

## The shapes

Unreal's list comes from [`KAggregateGeom`](https://dev.epicgames.com/documentation/en-us/unreal-engine/python-api/class/KAggregateGeom) and its [collision guides](https://dev.epicgames.com/documentation/en-us/unreal-engine/simple-versus-complex-collision-in-unreal-engine).

| Shape | In Unreal | Box3D family | Use in a horror game |
| --- | --- | --- | --- |
| Sphere | Moving and static | Yes | Thrown stones, lamps |
| Box | Moving and static | Yes, as a hull | Crates, doors, drawers |
| Capsule | Moving and static | Yes | Player, creatures, ragdoll limbs |
| Convex hull | Moving and static | Yes | Most props |
| Compound of the above | Moving and static | Yes | Tables, open boxes, carts |
| Triangle mesh | Static only | Yes, static only | Level geometry |
| Height field | Static landscape, with holes | Yes, with holes | Outdoor ground |
| Tapered capsule | Mainly cloth | No | Coats, long limbs |
| Level set | Chaos destruction | No | Debris with hollow shapes |
| Skinned level set, machine-learned level set, skinned triangle mesh | Cloth and flesh | No | None found |

- Unreal has no cylinder; people [use a many-sided hull](https://forums.unrealengine.com/t/feature-request-cylinder-shaped-collisions/378604). Box3D makes the same hull from a height, radius and side count, so barrels and wheels work the same way.
- An open box or drawer is a compound of thin boxes. [Unity](https://docs.unity3d.com/Manual/physics-optimization-cpu-collider-types.html) also requires compounds for hollow moving things.
- Round shapes must not be scaled unevenly: [Unreal's drawn and real capsules disagree](https://issues.unrealengine.com/issue/UE-241329) and [Godot forbids scaling shapes](https://docs.godotengine.org/en/4.2/tutorials/physics/troubleshooting_physics_issues.html). The importer refuses uneven scale on spheres and capsules and bakes it into hulls.

## Build order

1. Sphere, capsule, box, convex hull, cylinder as a hull.
2. Triangle mesh for the level, then compounds.
3. Height field.
4. Tapered capsule, written by us; Jolt has one to port from.
5. Level set, only when destruction needs it. Broken pieces are hulls until then.

The three skinned kinds serve cloth and flesh, not rigid bodies, and are left out until Tickora has either.

## Where shapes go wrong

- Triangles have no thickness and one side. Fast or thin things pass through ([Bepu](https://github.com/bepu/bepuphysics2/issues/258)). Level meshes are closed, with real wall thickness, and fast props use continuous collision.
- Sliding across mesh seams hits hidden edges; Box3D's mesh contacts already deal with this.
- A character standing on a loose crate shakes in [Unreal](https://forums.unrealengine.com/t/character-standing-on-physics-object-glitches/447072) and [Godot](https://forum.godotengine.org/t/why-cant-my-character-stand-on-rigid-body/23674). This gets its own test scene.
- Ragdoll limits below about 5 to 15 degrees are unstable, and linked bodies need similar mass ([Unity](https://docs.unity3d.com/Manual/RagdollStability.html)).
- A saved game must keep sleep state, speeds and contact impulses, or piles move on load.

## Authoring

- Hulls from a concave model: `miniacd` (Rust, CoACD method), then CoACD and V-HACD (C++).
- Names in Blender: accept Unreal's `UBX_`, `USP_`, `UCP_`, `UCX_` prefixes.
- Ragdoll capsules can be fitted per bone from skin weights, as [3ds Max](https://download.autodesk.com/us/3DSmax/2012help/files/GUID-7754EA4E-282A-4631-92E3-D8750DE362C-1323.htm) does.

## Doors, grabbing and breaking

- Frictional used [physics for all interaction](https://gamedeveloper.com/pc/interview-how-frictional-games-does-frightening-without-fighting) because animating every drawer was more work, with [three verbs](https://frictionalgames.com/?p=336): grab, push, move.
- Half-Life 2 holds objects with a [position-error and damping controller](https://forum.godotengine.org/t/hl2-amnesia-style-physics-object-manipulation/133886) and a [35 kg limit](https://developer.valvesoftware.com/wiki/$mass).
- Breakables swap the model for pieces cut in advance, as [Unreal](https://dev.epicgames.com/documentation/unreal-engine/fracturing-geometry-collections-user-guide) does with Voronoi cuts.
- Impact sounds follow Source's [surface table](https://developer.valvesoftware.com/wiki/List_of_CS:GO_Surface_Types): hard and soft hits, rough and smooth scrapes, each with a speed threshold.
- Navigation candidates: [`rerecast`](https://docs.rs/crate/rerecast/latest) (Rust port of Recast) and a [deterministic Detour fork](https://lib.rs/crates/recastnavigation-rs).
