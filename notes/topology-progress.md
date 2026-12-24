# Mesh topology progress

Branch `overnight/topology`, worktree `work/trees/topology`.

## What the picture showed

A gallery wall (`gallery_wall_a` to `e`) seen from inside the gallery, between two timber frames, with its hidden back drawn through it: 30 triangles run from the wall's border to one point 50 cm behind it, 1.25 m high. `tickora-mine` leaves the hidden backs out, so `mine_shot --wire` never shows them. The demo `pitch-mine` loads the meshes itself (`crates/pitch-mine/src/assets.rs`) and draws them.

## State

- `tools/meshkit/fill.py` is new. `meshkit`, `gallery`, `objects`, `creature`, `events`, `parts`, `dressing` and `surface` use it.
- `check_mesh` counts poles and needles, and `mesh_gate` fails on them with the limits of `tools/mesh_gate/limits.json`. The meshes of the mine, the surface, the lighting set, the render fixtures and the starter game pass.
- `tickora-mine` finds hidden backs by their plane (`Back` in `crates/tickora-mine/src/look/gallery.rs`), not by one point.

## To carry over to `overnight/pitch-mine`

A trial merge conflicts in `Cargo.lock`, `Cargo.toml`, `crates/tickora-mine/src/look/dressing.rs`, `notes/overnight-decisions.md` and `tools/meshkit/parts.py`.

1. In `parts.py` keep both imports, `fill` and `figure`. In `dressing.rs` keep `Back` and their `smooth_normals`.
2. `rib` in `tools/meshkit/gallery.py` still calls `sheet` with a point. Call it with `0, -0.5`. That leaves 14 triangles at one point. Four hidden points (`0, -0.5, 4`) bring `wall_rib_a` to 10 but fold over on `wall_rib_b`, so give the rib its own hidden points, as `ALCOVE_BEHIND` in `dressing.py`.
3. `drape` in `tools/meshkit/figure.py` closes both ends of a coat with a fan around the middle. Close them with `fill.cap(ring, inner=...)`: `coat_a`, `coat_b` and `coat_c` have 30 triangles at one point. Their winding is also reported as inconsistent, and was before this work.
4. The other figures come from `sweep` and `head` in `figure.py`: 16 at one point in `horse`, the miners' heads and `ringer_head`, 13 or 14 in the standing, seated, pointing and ringer figures.
5. Rebuild with `python -I tools/interior_kit/build_interior.py --spec specs/pitch-mine --out assets/gen/pitch-mine`. In a trial build `high_wall`, `bell_pull`, `prop_plate`, `safety_lamp`, `safety_lamp_gauze`, `stool`, `stove` and `token` pass with no other change.
6. Take the mine, surface and starter meshes from this branch, not from a mix of both.
7. Leave out the hidden backs of `gallery_*`, `high_wall`, `wall_rib_*` and the alcoves in `crates/pitch-mine/src/assets.rs`, as `faced` does in `tickora-mine`. They cost triangles and are never seen.
8. Thin by themselves, so candidates for named exceptions: `burnt_coals`, `burnt_cracks`, `ringer_embers`, `drop` and the flames. `flame*`, `drop`, `mote` and `ringer_eyes` also have open edges, and had them before.
9. `shape_*` are figures seen as dark shapes: 16 at one point, 264 to 345 needles, open edges and inconsistent winding, all from before.

## To carry over to `overnight/pitch-lighthouse`

A trial merge conflicts in `Cargo.lock`, `Cargo.toml`, `crates/tickora-render/src/renderer.rs` and `renderer/geometry.rs`, none of them from this work.

1. Its own meshes are in `crates/pitch-lighthouse/assets/meshes`. Only `keeper_arm` comes from meshkit, and it passes the pole limit with 11.
2. The rest are Poly Haven models made smaller by `tools/cc0_models/fetch_polyhaven_models.py`, which leaves poles: `stove` 64, `hurricane` 46, `churn` 42, `jug` 31, `rocker` 27, `clock` 24, `bust` 20, `radio` 17, `bed` 15, `lifebuoy` 14, and 13 in `brimmed_hat`, `compass` and `oil_can`. `bucket` has 69 needles. The fix belongs in the step that makes them smaller, not in meshkit.

## Checked

- 47 tests of `tickora-mine` pass. The most triangles in a printed `mine_shot` view is 20,618, and the crate's limit test of 25,000 passes.
- 48 pictures of the mine before and after: no difference the eye finds. The largest are shading on the monster's neck, the edges of a puddle and the stove's embers.
- Goldens on Windows: `walk-0` to `walk-4` and `monster` pass as they are, so none has to be recorded. `walk-2`, `walk-3` and `monster` differ in 15, 12 and 1 pixels.

## Same meshes on every system

The first version cut round ends differently on Linux: the last bits of a sine decided between equal choices. `fill.py` now rounds its input to a billionth of a metre and compares areas in whole numbers. It improves the shape of the triangles first and thins out crowded points second. The three asset tests rebuild the committed meshes on Windows and on Linux.

`tickora-mine` strips the right triangles: the front of all 22 walls, roofs and floors is what it was. The alcoves keep the same points and only their two side walls are cut differently. The test in `crates/tickora-assets/tests/games.rs` expected all lost triangles to share one point. It now expects them to be exactly those that touch the outermost plane.

## Next step

Run the starter game's scenarios with its new meshes, then merge.
