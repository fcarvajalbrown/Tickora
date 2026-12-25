# tickora-collision

Turns the models placed in a level into its collision file, so that things stop on them. It writes `levels/cellar.tkc` beside `levels/cellar.level.json`.

```text
cargo run --release -p tickora-collision -- path/to/project
cargo run --release -p tickora-collision -- path/to/project --check
cargo run --release -p tickora-collision -- path/to/project --strict
```

`--check` writes nothing and fails when a file is missing or old. `--strict` also fails on warnings, such as a wall thinner than 5 cm. A level with a fault is not written; the message names the object.

What an object is made of comes from three settings of the `mesh` kind in the level: `collision`, `collision_profile` and `physical_material`. `docs/design/physics.md` explains them.
