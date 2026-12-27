# rooms

The first game on Tickora's physics: a crooked hall with a stair, a ramp and a ledge, a lower room to drop into, and a passage to crawl back through. Nothing hunts you. `docs/design/physics.md` says what comes next.

```text
cargo run --release -p rooms
cargo run --release -p rooms -- --start climbs
```

The second line opens `climbs`, the same hall without the stair and the ramp: a ladder and a marked ledge to climb, two heavy crates to jump on, a light one to push by walking, and a lift. Their numbers are in `src/climbs.rs`, because no kind of object in a level file places them yet.

| Key | Action |
| --- | --- |
| W A S D, mouse | Walk, look |
| Shift | Run |
| Space | Jump |
| Ctrl or C | Crouch, held |
| F | Lamp on or off |
| R | Start again |
| E | In `climbs`: take the ladder or the ledge in view, let go of it, or send the lift within 2 m up or down |
| Esc | Pause |

`levels/rooms.level.json` and `levels/climbs.level.json` are the levels. After changing one or a model, build what the player walks on again. A test fails while the file is old:

```text
cargo run --release -p tickora-collision -- crates/rooms
```

The models come from `art/meshes/pieces.json`. From the engine's folder:

```text
python -I tools/interior_kit/build_interior.py --spec crates/rooms/art/meshes --out crates/rooms/assets
```

An agent plays it through `rooms-mcp`, with the inputs `move`, `run`, `crouch`, `jump`, `look`, `lamp`, `restart` and `use`. `scenarios/round.json` climbs the stair, drops and crawls back. `scenarios/climbs.json` takes the ladder, the lift and pushes the light crate.
