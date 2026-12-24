# Mesh topology progress

Branch `overnight/topology`, worktree `work/trees/topology`.

## What the picture showed

The hidden back of the gallery walls (`gallery_wall_a` to `e`): 30 triangles from the wall's border to one point half a metre behind it, seen through the front in the wireframe view.

## State

- Generators changed: `tools/meshkit/fill.py` is new; `meshkit`, `gallery`, `objects`, `creature`, `events`, `parts`, `dressing` and `surface` use it.
- `check_mesh` counts poles and needles, `mesh_gate` fails on them with the limits of `tools/mesh_gate/limits.json`.
- Tests: `test_fill`, `test_check_mesh`, `test_mesh_gate`.

## Next step

Build `mine_shot` with the old meshes for the before pictures, install the new meshes, run every Python test, take the after pictures.
