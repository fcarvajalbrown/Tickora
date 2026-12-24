# rooms

The first game on Tickora's physics: a crooked hall with a stair, a ramp and a ledge, a lower room to drop into, and a passage to crawl back through. Nothing in it moves yet and nothing hunts you. `docs/design/physics.md` says what comes next.

```text
cargo run --release -p rooms
```

| Key | Action |
| --- | --- |
| W A S D, mouse | Walk, look |
| Shift | Run |
| Space | Jump |
| Ctrl or C | Crouch, held |
| F | Lamp on or off |
| R | Start again |
| Esc | Pause |

`levels/rooms.level.json` is the level. After changing it or a model, build what the player walks on again. A test fails while the file is old:

```text
cargo run --release -p tickora-collision -- crates/rooms
```

The models come from `art/meshes/pieces.json`. From the engine's folder:

```text
python -I tools/interior_kit/build_interior.py --spec crates/rooms/art/meshes --out crates/rooms/assets
```

An agent plays it through `rooms-mcp`, with the inputs `move`, `run`, `crouch`, `jump`, `look`, `lamp` and `restart`. `scenarios/round.json` climbs the stair, drops and crawls back.
