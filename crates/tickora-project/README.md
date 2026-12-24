# tickora-project

A Tickora project as data: the kinds of object a level can hold, the level itself, and the file it lives in. It knows no window, graphics or tool server. The plan is in `docs/design/editor.md`.

## A level file

The same level always gives the same bytes. Objects are sorted by id, settings by name, and a value equal to its default is left out. Places are centimetres and turns are degrees, both kept as whole hundredths, so they reach the simulation without a float.

```rust
use tickora_core::rng::Rng;
use tickora_project::{Hundredths, Kinds, Level, Object, Value};

let kinds = Kinds::engine();
let mut level = Level::new("Cellar");
let id = level.fresh_id("point_light", &mut Rng::from_seed(7));
let mut lamp = Object::new(id, "point_light", [420, 150, 198].map(Hundredths::whole));
lamp.name = "Lamp by the stairs".to_string();
lamp.set(&kinds, "intensity", Value::Real(4.6)).unwrap();
level.insert(&kinds, lamp).unwrap();

let text = level.write();
assert_eq!(Level::read(&kinds, text.as_bytes()), Ok(level));
```

A file that cannot be read fails with the id of the object at fault. A setting or kind this version does not know is kept, listed by `Level::warnings` and written back as it was.

## Kinds

`Kinds::engine()` holds `mesh`, `point_light`, `spot_light`, `area`, `start`, `tiles`, `prefab` and the settings of the world. A game adds its own:

```rust
use tickora_project::{Kind, Kinds, Type, Unit, Value};

let mut kinds = Kinds::engine();
let creature = Kind::new("creature", "It hunts by sound")
    .has("hearing", Type::Real { min: 0.0, max: 10.0 }, Unit::None, Value::Real(1.0), "How well it hears")
    .unwrap();
kinds.add(creature).unwrap();
```
