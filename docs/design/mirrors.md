# Mirrors

A material with `"drawn": "mirror"` on a flat side shows the room from its other side.

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2, `MaterialType_Water.cpp`, `RendererDeferred.cpp` | Its water draws the world again from the mirrored eye, at half size, cut to the edges of the surface, never one inside another, or reads a cube picture instead. [Its wiki](https://oldwiki.frictionalgames.com/hpl2/tutorials/level_editor/creating_mirrors) builds a wall mirror from that water and a black plane | The second drawing, half size, the cut to the edges, one at a time |
| HPL3, The Bunker | Its guide says never more than one in view. Whether the game has a mirror, and what a player sees of himself, was not found in our notes or in four searches | One |
| Unreal | [Planar Reflection](https://dev.epicgames.com/documentation/en-us/unreal-engine/planar-reflections-in-unreal-engine): the level drawn again, its triangles at full price whatever the size. Reflection captures: still cube pictures for everything else | A cube picture is an open question |

Nothing was ported as code: HPL2 cuts with a clip plane, which our device limits leave out.

## In a material file

```json
{
  "format": "tickora-material",
  "version": 0,
  "drawn": "mirror",
  "color": [0.86, 0.88, 0.82],
  "color_picture": "textures/mirror_dirt.png",
  "clear": 0
}
```

| Member | On a mirror |
| --- | --- |
| `color` | Tint of what is mirrored. White gives all light back; 0.9 is nearer to a real one |
| `color_picture` | Dirt and rotten silver. Where its alpha is 0 the mirror is clean |
| `clear` | How much is mirrored where the picture is solid; 0.95 when left out |
| `rough` | 0.1 when left out, and sharp up to there. Rougher, the room fades into its soft light; it is not blurred. The green of `surface_picture` multiplies it, for smears |
| `bumps_picture` | Bends what is seen, as old glass does |
| `glow`, `paint` | As on a solid. `metal` and `shine` do not count |

It goes on a `box_shape` as thin as you like, or any mesh with a flat side. Several panes on one plane, such as both doors of a cabinet, count as one mirror.

## How it is drawn

1. Of all flat sides with this material that face the eye, are on the picture and are not wholly behind one box, the plane that fills most of the picture is taken.
2. The scene is drawn from the mirrored eye at half the width and height, with creatures, stains, glass, particles, fog and shadows. The mirror reads that picture at the same place, flipped.
3. Only the part the mirror covers is drawn, and only things in that part. What lies behind the mirror is cut away at each pixel.
4. Its shadow maps are used again for the main picture.
5. The mirror is drawn with the walls: its dirt lit by every lamp, the room in the rest. Fog counts the whole way, to the mirror and on.

Any other mirror, and every mirror inside a mirror, is dull metal that shows the soft light of the room.

No hash, save or creature knows of it.

## In the editor and for the player

The editor's lit view shows the mirror as the game does, and so does the light view; Unlit, Triangles and Culling draw it solid. The cost view has a row *Mirror*. Players switch *Mirrors* on or off in the settings; off is dark, tarnished metal, so that a lantern does not glare in it, and costs nothing.

## Limits

- One plane in a picture. When a second one grows larger, it takes over and the first goes dull at once.
- Flat sides only.
- A mirror behind a wall made of a mesh, not of a box, is still drawn again.
- No contact shadows in it, so its corners are a little brighter than the room's.
- It throws no light back into the room.
- The player is not in it. The starter has no body for him, and his lamp lights the room without being seen.

## Cost

Budget: 2 ms on a GTX 1080 at 1920x1080; none was measured. **On an RTX 3060 a mirror over the whole view takes 0.26 ms of the card and 0.29 ms of the processor, one of 1.2 m 0.11 and 0.26 ms.** Nothing on the screen:

```
cargo run --release -p tickora-render --example mirror_cost -- 1920 1080
cd templates/starter
cargo run --release -- --headless --mute --start mirror_room --measure 20 --windowed-size 1920x1080
```

The first draws a mirror over the whole view with 25,000 triangles in it, four lamps with shadows, haze and fog, then one of 1.2 m. Read `mirror on the card ms`; in the second it is `gpu_mirror`.

A scene without a mirror pays one comparison for each pixel. It needs no feature a GTX 1080 lacks.

## Still reflections, not built

Brass, bottles and windows mirror the soft light of the room: baked light holds nine numbers for each colour, too few to show a lamp. A still cube picture for each room would, six sides of 64 pixels, about 260 KB. It must be stored, so it waits for Felipe, in `notes/overnight-decisions.md`.

## Tests

`tickora-render/tests/mirrors.rs`, the tests in `mirror.rs` and `renderer/mirrors.rs`, `starter/tests/mirror_room.rs` and `scenarios/mirror_room.json`.
