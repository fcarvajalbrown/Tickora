# Where a light is worked out

Pass 11 of `game-production-steps`, speed. Putting each of the mine's lights in a box ([lamp-box.md](lamp-box.md), on `overnight/lamp-box`) made its slowest place faster with the same picture. This page has the reason, and the same gain without boxes.

## The cause

The shader left a spot out of its loop for a pixel beyond the spot's reach. It had no such test for a point light. There the falloff was 0, but the highlight was still worked out in full and then multiplied by that 0. The slowest place has 16 point lights and 9 spots, and layers and stains go through the same loop.

Row 7.6, column 7, 305 degrees, hunter in view, lantern as beam, RTX 3060, 1920x1080, card in ms, three runs each, which differ by less than 0.06:

| What is left out | Card | Gain |
| --- | --- | --- |
| Nothing, as it was | 9.75 | |
| The highlight of a point light beyond its reach | 7.99 | 1.8 |
| Everything of a point light beyond its reach | 7.26 | 2.5 |
| The same, and the shadow lookups of a surface that faces away from a spot | 7.14 | 2.6 |
| All point lights, which changes the picture | 6.04 | 3.7 |

What was asked and found already right: a spot out of reach, or whose cone misses the pixel, was left out before its shadow and its highlight. A point light that a surface faces away from works out no highlight. A lamp of strength 0 was worked out like a lit one; the hall below shows it.

**Tried and not kept:** leaving out the mirrored picture of a lamp where nothing mirrors. The branch costs more than it saves, 0.2 ms.

## What others do

- **Amnesia: The Dark Descent (HPL2), public source, `RendererDeferred.cpp`:** each light is drawn as a sphere or a pyramid of its own reach, cut to its rectangle on the screen, and a large one is marked in the stencil too. A pixel outside the rectangle is not shaded. The Bunker's renderer is deferred too.
- **Unreal's forward renderer:** lights are sorted into a grid in the view, and a pixel goes only through those of its cell.
- **Published work:** clustered and tiled shading are measured with far more lights, up to 2,048 in the one talk with times that was found. We allow 32.

## What was chosen

**A test of the distance in the loop.** It gives what a light's volume gives in HPL2, in one line, with nothing to build or keep up to date. A list of lights for each object, tiles and clusters were not built: they could save only the test itself. In a hall that 16 points do not reach, the 16 tests cost 0.34 ms together. In the slowest place all point lights now take 1.1 ms, the light that is seen included, so a larger structure could give only a part of that. The limit set for building one was 1 ms.

- A point light is worked out inside `if distance < reach`. Written as a `continue`, it is 0.05 ms faster in the one run made, but 44 of 189 pictures then differ by 1 in one to three pixels: the compiler rounds the sums differently. **Keep the `if`.**
- A spot's shadow is looked up only where the surface faces the lamp, or where the older highlight, which does not ask that, is in use.
- A lamp of strength 0 is given a reach of 0 on the processor, so it falls to the same test.

189 pictures of the mine and the dream with the kit, five of them the slowest places at 1920x1080, are the same files before and after.

## Measured

RTX 3060, 1920x1080, hunter in view, middle of 300 pictures. GTX 1080 is card x 1.43 plus processor x 1.25 ([mine-speed.md](mine-speed.md)). Three runs where the lantern is open and for all of the first place, otherwise one. Card times repeat within 0.1 ms; the processor's do not, because other builds ran beside many runs.

| Place | Card, beam | Card, open | Card, out | GTX 1080 by the sum, beam | open | out |
| --- | --- | --- | --- | --- | --- | --- |
| Row 7.6, column 7, 305 degrees | 9.76 to 7.15 | 10.23 to 7.51 | 8.67 to 6.36 | 20.6 to 16.8 | 21.1 to 17.9 | 18.8 to 15.4 |
| Row 8, column 7, north | 8.95 to 6.53 | 9.31 to 6.80 | 7.87 to 5.83 | 19.6 to 16.3 | 20.3 to 16.7 | 18.1 to 15.1 |
| Row 13, column 7, west | 7.51 to 5.88 | 7.79 to 6.08 | 6.44 to 4.63 | 16.7 to 14.1 | 16.9 to 13.9 | 14.2 to 11.8 |
| Row 8, column 6, west | 7.42 to 6.56 | 7.74 to 6.76 | 6.02 to 5.42 | 15.7 to 14.3 | 16.2 to 15.5 | 14.1 to 12.6 |
| Row 1, column 15, west | 7.09 to 6.17 | 7.56 to 6.55 | 6.20 to 5.70 | 16.4 to 14.5 | 16.9 to 15.2 | 14.3 to 13.7 |

The slowest 1% moves with the processor: 14.9 to 28.5 ms before and 14.0 to 31.8 ms after, over all runs. Nothing went over 33.3 ms.

| Hall of `light_reach`, surfaces | Before, ms | After, ms |
| --- | --- | --- |
| No light | 0.31 | 0.26 |
| 1 | 0.35 | 0.29 |
| 5 | 0.75 | 0.58 |
| 20 | 1.81 | 1.38 |
| 32, the most | 2.59 | 1.95 |
| 16 points, none reaching the hall | 1.55 | 0.60 |
| 16 points that are out | 1.66 | 0.60 |

| Starter, surfaces | Before, ms | After, ms |
| --- | --- | --- |
| `cellar` | 1.50 | 1.47 |
| `store_room` | 0.84 | 0.86 |
| `workshop` | 1.94 | 1.98 |

**Where every lamp reaches every pixel, the test costs 0.02 to 0.04 ms and saves nothing.**

With the lamp box merged in by way of trial, the slowest place takes 7.16 ms without boxes and 7.29 with one round every light. The gain of the boxes is gone, which confirms the cause.

## What the GTX 1080 numbers may hide

No GTX 1080 has run it. The factor 1.43 is a ratio of arithmetic, and what is saved is arithmetic, but the test is a branch. A card shades pixels in groups, and where the edge of a light's reach runs through a group, the whole group pays for the light and the test. How dear the branch itself is on that older card was not measured. The gain there could be smaller than the table says.

## The test that keeps it

`renderer/light_work.rs` takes the real shader, counts the calls of its dear functions at each of 256 pixels of a floor, and compares them with the lamps that reach the pixel. It fails when a light out of reach, a lamp that is out, or a shadow behind a surface is worked out again. It counts, so it does not depend on the card.
