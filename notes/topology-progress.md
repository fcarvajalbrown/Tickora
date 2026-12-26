# Mesh topology progress

Branch `overnight/topology`, worktree `work/trees/topology`.

## What the picture showed

A gallery wall (`gallery_wall_a` to `e`) seen from inside the gallery, between two timber frames, with its hidden back drawn through it: 30 triangles run from the wall's border to one point 50 cm behind it, 1.25 m high. `tickora-mine` leaves the hidden backs out, so `mine_shot --wire` never shows them.

## State

- `tools/meshkit/fill.py` is new. `meshkit`, `gallery`, `objects`, `creature`, `events`, `parts`, `dressing` and `surface` use it.
- `check_mesh` counts poles and needles, and `mesh_gate` fails on them with the limits of `tools/mesh_gate/limits.json`. The meshes of the mine, the surface, the lighting set, the render fixtures and the starter game pass.
- `tickora-mine` finds hidden backs by their plane (`Back` in `crates/tickora-mine/src/look/gallery.rs`), not by one point.

## Checked

- 47 tests of `tickora-mine` pass. The most triangles in a printed `mine_shot` view is 20,618, and the crate's limit test of 25,000 passes.
- 48 pictures of the mine before and after: no difference the eye finds. The largest are shading on the monster's neck, the edges of a puddle and the stove's embers.
- Goldens on Windows: `walk-0` to `walk-4` and `monster` pass as they are, so none has to be recorded. `walk-2`, `walk-3` and `monster` differ in 15, 12 and 1 pixels.

## Same meshes on every system

The first version cut round ends differently on Linux: the last bits of a sine decided between equal choices. `fill.py` now rounds its input to a billionth of a metre and compares areas in whole numbers. It improves the shape of the triangles first and thins out crowded points second. The three asset tests rebuild the committed meshes on Windows and on Linux.

`tickora-mine` strips the right triangles: the front of all 22 walls, roofs and floors is what it was. The alcoves keep the same points and only their two side walls are cut differently. The test in `crates/tickora-assets/tests/games.rs` expected all lost triangles to share one point. It now expects them to be exactly those that touch the outermost plane.

## Next step

Run the starter game's scenarios with its new meshes, then merge.
