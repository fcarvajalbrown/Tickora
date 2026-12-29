# tickora-level

Turns a level from `tickora-project` into a `Scene3` for `tickora-render`, and finds the object under a pixel. It knows no window, panel or undo. The plan is in `docs/design/editor.md`.

```rust
use std::collections::BTreeSet;

use tickora_assets::AssetSet;
use tickora_level::{NOTHING_ADDED, Lens, LevelView, Source};
use tickora_project::{Hundredths, Kinds, Level, Object, ObjectId};
use tickora_render::{PerspectiveCamera, Rotator};

let kinds = Kinds::engine();
let lamp = ObjectId::new("point_light-k3f9").unwrap();
let mut level = Level::new("Cellar");
let place = [300, 0, 150].map(Hundredths::whole);
level.insert(&kinds, Object::new(lamp.clone(), "point_light", place)).unwrap();

let camera = PerspectiveCamera::new([0.0, 0.0, 150.0], Rotator::default(), 80.0).unwrap();
let source = Source {
    level: &level,
    kinds: &kinds,
    assets: &AssetSet::default(),
    hidden: &BTreeSet::new(),
    added: &NOTHING_ADDED,
};
let view = LevelView::new(source, Lens::new(camera, 640, 360));

assert_eq!(view.scene().lights.len(), 1);
assert_eq!(view.object_at([320.0, 180.0]), Some(lamp));
assert_eq!(view.object_at([10.0, 10.0]), None);
```

## What is drawn

- `mesh` objects, found by their file through `AssetSet::mesh_in`, the simple shapes of `tickora-shapes` with the holes cut in them, `point_light`, `spot_light` and the settings of the world.
- The renderer draws at most 16 point lights and 16 spot lights, 4 of them with shadows. Lights that cannot reach the picture are left out, then the nearest are taken.
- Everything else, and a mesh that cannot be found, draws nothing. `LevelView::warnings` says what is missing and why. One bad object never stops the picture. `area` and `start` have no shape by design, so they give no warning; `prefab` and kinds that are not known do. A `tiles` object, the map of letters of an old level, is kept as it is and says what to do instead.
- `Lens::from_outside` stands far enough away that every mesh, area and place is in the picture, whatever its shape and field of view.

## Bounced light

`Baking::of` takes the static part of a level and its light boxes, `bake` works the light out and `is_of` says whether a file is still that of the level. `BakedLight::bounced` gives the `Indirect` for one frame from where the eye is and how bright each lamp is now, and `LevelView::with_light` puts it in the picture. The program `bake_light` does this for a project. See `docs/design/bake-light.md`.

## In a game

A game that draws its own scene takes a level apart with the same `Source`. `Source::parts` gives the meshes, point lights and spot lights with the id of each, in the order of the ids, and warnings in words. `Source::empty_scene` gives a scene with the settings of the world, the materials and the textures. The game in `templates/starter` does this in `src/level.rs` and `src/look.rs`.

## What a game adds

`Source::added` holds what only the game knows: `Added::meshes` are drawn as part of the object they are listed under, found by a click as that object, and count for `corners`, `extent` and `fall`. An object with such meshes gives no warning that it is not drawn. `Added::warnings` join those of the level. `NOTHING_ADDED` is for a level without a game.

`add_placed_models` puts into an `Added` the models of the objects that act, as they are when the level begins: the leaves and frame of a door, a lamp, a key, a note. The editor and the agent's `tickora_level_picture` both call it.

## What is found

- `under` gives everything below a pixel, the nearest first, with the point where it was met. `object_at` gives the first.
- `surface_under` gives the nearest mesh surface below a pixel, with its point and the direction it faces, for putting something on it. One object can be left out.
- A mesh is met on its triangles, from both sides, as the renderer draws them. A click through a gap finds what is behind it.
- An object without a mesh has a `Mark`: a square around its place, 3% of the picture wide and at least 12 pixels, whatever its distance. A mesh in front of it hides it. The editor draws its icons in these squares.
- Pixels are counted from the upper left corner, so the middle of the first one is `[0.5, 0.5]`.
- `turning::turned` gives the place and turn of an object after it was turned about a point, for the rings of the editor and `turn_by` of the agent.
- `corners` gives the eight corners of a mesh or an area, turned and sized. `Source::extent` gives the box around an object, and `Source::fall` how far it can fall until it rests on a mesh, negative when it is sunk into one.

A triangle is met where the ray crosses its plane, when that point is on the inner side of all three sides.
