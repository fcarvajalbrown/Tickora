# Glass

Panes, bottles, lamp glasses and dirty windows: a material with `"drawn": "glass"` shows what is behind it.

## What the others do

| Engine | What it does | For us |
| --- | --- | --- |
| HPL2, `MaterialType_BasicTranslucent.cpp` | Drawn after the fog, farthest first, each with its own fog, no depth written. Blend modes add, mul, mulx2, alpha. Bending takes a copy of the picture behind each object, checks that nothing before it bleeds in, and shifts by the normal map or the mesh. A cube picture gives a reflection and a rim at flat angles. Not lit, or dimmed by the lamps near it | Order, fog, `mul` and `add`, the copy for each bent thing, the edge check, the rim |
| The Bunker (`NOTES.md`) | Lamps have two lights of 4 cm that only make glints on the glass | Ours is lit by every lamp, so the glint comes by itself |
| Unreal | A volume of light around the eye, or full light for each pixel; one side unless told | Full light for each pixel. Two sides |

Nothing was ported as code: only the settings and the order of work, for our passes are others.

## In a material file

```json
{
  "format": "tickora-material",
  "version": 0,
  "drawn": "glass",
  "color": [0.42, 0.68, 0.34],
  "clear": 0.9,
  "bend": 0.12
}
```

| Member | On glass |
| --- | --- |
| `color` | The tint of what is seen through it |
| `clear` | How much is seen through **each side**, 0.95 when left out. A box or a bottle has two sides, so 0.9 leaves 0.81. What is hidden is a haze that every lamp lights: clean glass wants 0.97 or more |
| `color_picture` | Dirt or stained glass. Where its alpha is 0 the glass is clean; with `clear` 0 the alpha alone says how much is hidden |
| `rough`, `shine` | The glints and the rim. `rough` is 0.1 when left out, not 0.8 |
| `bumps_picture` | Bumps in the glints, and in what is behind when `bend` is above 0 |
| `bend` | How far bumps and curves shift what is behind: 1 is 20 cm at the pane |
| `glow`, `paint`, `surface_picture` | As on a solid. `metal` does not count |

A model's own material is glass when glTF calls it `BLEND` and something shows through. The material panel shows the new members, and glass stands before bars there and in the small pictures.

## How it is drawn

`renderer/glass.rs`, after fog and before bloom, with the particles.

1. Each mesh part with glass is one piece. A single sheet is drawn once from either side; a body first its far side, then its near side.
2. **Order.** A thin piece has a plane. What lies wholly on the eye's side of it is before it, wholly on the other side behind it. Where no plane tells, distance decides. Particles are put between the pieces the same way.
3. **Passing.** What is behind is multiplied by the tint, by what the dirt leaves, and by what the rim does not mirror.
4. **Giving.** Added on top: dirt lit by every lamp from both sides, half as strong from behind; glints; the light of the room mirrored, strongest at a flat angle; and its fog.
5. With `bend`, both are one draw that reads a copy of the part of the picture behind it.

**Light goes through.** Glass throws no shadow, does not hide what is behind it from the renderer, and does not stop baked light. It does not tint light that passes. A lamp before a flat pane shows as a glare, which `shine` lowers.

## What it stops

Glass is a look. Walking, grabbing and hearing follow the mesh or shape as always. Whether creatures see through is `collision_profile` on the object: `see_through` stops bodies and lets sight and sound pass, for players' eyes and creatures alike. Left at `block_all`, only the player looks through.

## Limits

- 64 pieces in a picture; the farthest are left out.
- Two pieces that cut through each other, or one mesh part that folds before itself, are drawn in a wrong order somewhere. Panes of one window belong in parts of their own.
- What is mirrored is the soft light of the room, not the room. Beside a real bottle that is what lacks most, then the darker edge and the thick foot.
- Haze of a beam before a pane is dimmed with what is behind it.
- Stains on glass lie behind its tint.

## Cost

Measured on an RTX 3060 at 1920x1080, share of the card, 4 lamps: one pane over the whole view 0.77 ms, two 1.52 ms, two that bend 1.62 ms, 32 small ones 0.19 ms, and 0.67 ms when they bend. With 16 lamps two that bend take 2.73 ms. The budget was 1.5 ms on a GTX 1080 for two that bend, 1.05 ms on this card: **it is not kept in that worst case.** Glass reads its shadows with the quick lookup of the haze, not the fine one of walls, which took off a third. No GTX 1080 was measured. Nothing on the screen:

```
cargo run --release -p tickora-render --example glass_cost -- 1920 1080
cd templates/starter
cargo run --release -- --headless --mute --start glass_room --measure 20 --windowed-size 1920x1080
```

In the second, `gpu_glass` is the row to read.

It needs no feature a GTX 1080 lacks.

## Tests

`tickora-render/tests/glass.rs`, the tests in `glass.rs` and `renderer/glass.rs`, `starter/tests/glass_room.rs` and `scenarios/glass_room.json`. `cargo run --release -p tickora-render --example glass_look -- FOLDER` draws bottles, a lamp and dirty windows.
