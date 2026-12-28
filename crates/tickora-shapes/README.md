# tickora-shapes

The simple shapes of a level's first rough version: a box, a wedge, stairs and a cylinder, and the holes cut in them.

A shape is an object in the level file, of the kind `box_shape`, `wedge_shape`, `stair_shape` or `cylinder_shape`. One with `"hole": true` is not solid itself: it is taken away from every other shape it reaches into.

```rust
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId, Value};

let kinds = Kinds::engine();
let mut level = Level::new("Room");
let at = [0, 0, 0].map(Hundredths::whole);
let wall = ObjectId::new("box_shape-wall").unwrap();
level.insert(&kinds, Object::new(wall.clone(), "box_shape", at)).unwrap();
let mut hole = Object::new(ObjectId::new("box_shape-door").unwrap(), "box_shape", at);
let size = [300, 90, 180].map(Hundredths::whole);
hole.set(&kinds, "size", Value::Vector(size)).unwrap();
hole.set(&kinds, "hole", Value::Flag(true)).unwrap();
level.insert(&kinds, hole).unwrap();

let shapes = tickora_shapes::Shapes::read(&level, &kinds);
let solid = shapes.solid(level.object(&wall).unwrap(), &kinds).unwrap();
assert!(solid.faces.iter().any(|face| face.by.is_some()));
```

`Shapes::solid` answers with flat faces, each with its corners in the shape's own space, in fixed point. The picture and the solid level are both made from these faces, so what is seen is what stops the player.

All cutting is done with whole numbers: every side of a shape is a plane with whole numbers in it, and every question (on which side is this corner) is answered exactly in 128 bits. So a cut cannot leak, and Windows and Linux give the same faces. `docs/design/room-shapes.md` has the reasons and what was compared.
