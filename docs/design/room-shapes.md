# Simple shapes for building rooms, with holes cut in them

This is how a level's first rough version is made: pass 2, the blockout, in the steps of a game. A maker who owns no models places boxes, wedges, stairs and cylinders, makes some of them holes, and walks through the result.

## What a maker does

1. Right click on the ground, Add, then Box Shape, Wedge Shape, Stair Shape or Cylinder Shape. It lies on what was clicked, on the grid.
2. Size it with the Size tool. Each handle moves one side in grid steps and leaves the opposite side where it is. Or type Length, Width and Height under Size.
3. Tick Hole. The shape stops being solid and is cut out of every other shape it reaches into.
4. Choose a material and put it on. `picture_size` says how many centimetres one picture covers, and that stays true however large the shape is.
5. Press Play.

Every one of these is one step for undo.

## In the level file

```json
{
  "id": "box_shape-door",
  "kind": "box_shape",
  "at": [0, 50, 0],
  "set": { "size": [60, 100, 210], "hole": true }
}
```

| Setting | On | Default | What it says |
| --- | --- | --- | --- |
| `size` | all | depends on the kind | Length, width and height, 1 to 10,000 cm |
| `hole` | all | false | Not solid, and cut out of the others |
| `material` | all | none | A material file. A hole without one shows the material of what it cuts |
| `picture_size` | all | 200 cm | Width of one picture on the surface |
| `collision_profile`, `physical_material` | all | as for `mesh` | What it stops, and what it is made of |
| `steps` | `stair_shape` | 10 | 1 to 100 |
| `sides` | `cylinder_shape` | 24 | 3 to 64 |

The place of a shape is the middle of its underside, so a new height keeps it standing on the floor. A wedge and stairs rise the way the object faces.

They are ordinary kinds, so `tickora_place_object`, `tickora_set_object` and `tickora_describe_kind` work on them with no tool of their own.

## What exists, and why the cutting is our own

| What | Language | How it cuts | Why it does or does not serve |
| --- | --- | --- | --- |
| Quake's and Source's brushes | C, C++ | A brush is a list of planes. One brush is cut by the planes of another into convex pieces | **The method taken.** The code itself works in floats with an epsilon, and is tied to its map compiler |
| Unreal's geometry brushes | C++ | Additive and subtractive brushes worked through in the order they were placed, into a BSP tree | The order matters, which confuses, and Epic's page asks for vertices on the grid to avoid faults. The box, the hole and "stairs reach the ground" are taken as ideas |
| Manifold | C++ | Triangle meshes, with a promise that the result is closed | The strongest library there is, and C++. It works in floating point, and its own page promises a closed result, not the same bytes on two systems. It would bring a C++ build into the simulation |
| csgrs | Rust | Now a whole family of crates with exact real numbers | Far more than boxes need: boundary representations, STEP files, its own number type |
| boolmesh | Rust | Triangle meshes, after Manifold | Floating point |
| HPL2's level editor, Amnesia: The Dark Descent | C++ | It does not cut | Its only primitive is a flat plane with `TileAmount`, `TileOffset`, `TextureAngle` and `AlignToWorldCoords`. Rooms are built from ready models, and a doorway is a wall model with a hole in it |

Decision taken: port the idea of brushes, in whole numbers, as the crate `tickora-shapes`. The reason the others do not serve: the solid level belongs to the simulation, so the same level must give the same bytes on Windows and Linux, and none of them says it does. Four convex shapes need only planes, which is little code.

## How it cuts

- Everything is worked out in the space of the shape being cut, in steps of 1/200 cm. There a side of the shape is a plane made of whole numbers, with no rounding at all.
- A hole turned the same way, or by quarter turns, keeps whole numbers too. At any other angle its planes are rounded once, and everything after that is exact with regard to the rounded planes.
- A corner is where three planes meet, kept as a fraction in 128 bits. "On which side of this plane is this corner" is always answered exactly. The largest answer needs 113 bits.
- Faces of the shape lose what lies in a hole; faces of a hole keep what lies in the shape, turned round. A face that lies exactly in another is decided by which side of it is solid.
- Where the corner of one face lies on the edge of another, the edge gets that corner too. So no crack shows between them, and no body meets an open edge.
- The picture and the `.tkc` file use the same faces: what is seen is what stops the player.

Cases where such code usually breaks, each with a test in `crates/tickora-shapes/tests/cutting.rs`:

| Case | What happens |
| --- | --- |
| A hole ends in the face of the wall, or up to 0.1 cm short of it or past it | It goes through; no skin is left |
| A hole only touches a shape, or reaches in by at most 0.1 cm | It cuts nothing |
| Holes overlap, lie side by side, lie inside each other or are the same | One hole |
| A hole is larger than the shape | The shape is gone, and a warning names it |
| 600 rooms made by chance, at any angle | Every one is closed, and points asked about lie inside or outside as they should |

## Choices left for Felipe

Each is built as the first option and can be changed.

| Choice | Built | Other options | What Amnesia does | How to undo it |
| --- | --- | --- | --- | --- |
| What a hole cuts | Every shape it reaches into | Only shapes it names; only shapes placed before it, as Unreal does | Nothing is cut; a doorway is a model | Add a list setting like `onto` of a decal, and filter in `Shapes::solid` |
| Four kinds, or one kind with a form | Four, so each has its own line in Add and only its own settings | One kind `shape` with a choice | One kind for each primitive | Rename in `engine_kinds.rs`; levels would need the same |
| Where the place of a shape is | The middle of its underside | The middle of the shape, as `area` has it | The corner of the plane | `Form::cells` and `Shape::middle` |
| Where the picture starts | At the level's zero, along the shape's own sides, so it runs on from wall to wall | At the shape, so it moves with it | Both, by `AlignToWorldCoords`, off at first | `add` in `tickora-level/src/shapes.rs` |
| Width of one picture | 200 cm | 100 cm | One picture for each metre (`TileAmount` 1) | The default in `engine_kinds.rs` |
| Which side a size handle moves | Only the pulled one | Both, as for `area` | The corners of the plane | `one_by_one` in `handles.rs` |
| Thinnest skin that is left | 0.1 cm | 0 | No cutting | `LEAST_LEFT_CM` |

## What it does not do

- No shape is joined with another: two boxes that overlap are both drawn whole. Give them faces in different places, or the pictures flicker.
- A pillar has flat sides in the light, not a smooth round.
- A shape changed while the game plays waits for the next start, like a wall made of a model.
- No moving of single corners, faces or edges, and no turning a shape into a model file. Those are after 1.0.
