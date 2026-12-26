# The three creatures in detail

The designs stay: the Stooper, the Hide and the Blind Mare of `docs/design/creatures.md`. This page says how the same three shapes get the detail that a close look by lantern asks for. Felipe called the Stooper "much better" than the old monster, and everything "so lowpoly".

What Felipe has answered:

- He has seen all three and loves them.
- The Mare keeps its strange look. It is not made into a more normal horse; detail is only added to the same shape.
- One fault: on the sheet of the three, the Mare's head goes through a wooden post at the side of the gallery. See "The Mare and the walls".

Everything else here is an agent's choice and is open in `notes/overnight-decisions.md`.

## What gives them away today

Seen in the contact sheets, the lantern pictures and `assets/brand/press/screens/creature.jpg`.

| Piece | What is seen |
| --- | --- |
| Outline | The Stooper's arms and shins are straight tubes with a flat edge every few centimetres. The Mare's legs and tail have corners |
| Hands | Five-sided fingers and claws. The hand on the beam reads as a bundle of twigs |
| Face | The Stooper's face is a smooth egg with a mouth cut in it: no crease where skin grew over the eyes, no lips. Teeth are five-sided spikes |
| Joints | Elbows and knees are bends in a tube. Dark cracks show at knees and forearms, where the baking missed the surface |
| Skin | One beige over the whole body. At 1024 a texel is about 1.5 mm, so there are no pores or fine wrinkles, and leather grain stretched over half a metre reads as plaster |
| Wetness | One shine for a whole material. The Hide shows broad white patches, like plastic |
| Made by a script | Ribs evenly spaced and equal on both sides, lumps of one size everywhere, folds that ignore the joints they should gather at |

## What others do, and what the engine reads

| Finding | Source | Used for |
| --- | --- | --- |
| Primary shapes, then secondary, then fine detail; wrinkles run across the muscle under them; colour from a low, dark red up, with blue and red areas at low strength | [1] | The order of work and the direction of the folds |
| A normal map cannot change the outline, so large shapes belong in the mesh | [2] | 40,000 triangles near, not only a better map |
| Frictional made a base mesh, then went to ZBrush, and had to fit the rig of another character | [3], as a search summary | The same split of sculpture and game mesh, on the skeleton that is there |
| Baking straight from a multiresolution modifier can give wrong results; bake from a separate sculpture | [4], as a search summary | A separate dense mesh, as today |

No number was found for the triangles or textures of the Bunker's beast or of the creatures of SOMA and Rebirth, in twelve searches. The page of the studio that worked on the beast refuses automated reading. The nearest number is from another engine: Hunt: Showdown, with 35,000 to 70,000 triangles for its main characters from near and 25,000 to 35,000 for its common monsters [5].

1. The Stalker of Resident Evil 9 as fan work: <https://80.lv/articles/how-to-make-gruesome-stalker-from-resident-evil-9>
2. Baking normal maps: <https://www.katsbits.com/codex/bake-normal-maps>, read as a search summary
3. Birth of a monster, part 2: <https://gamedeveloper.com/art/amnesia-the-dark-descent-birth-of-a-monster-part-2->
4. Blender Studio, baking and exporting: <https://studio.blender.org/training/realistic-human-research/chapter/baking-and-exporting>
5. CryEngine, character budgets: <https://www.cryengine.com/docs/static/engines/cryengine-5/categories/23756816/pages/23307976>, read as a search summary

What `tickora-render` reads:

- Four bones a vertex, joint numbers of 16 bits, vertex numbers of 32 bits, any number of bones. Skinning is done on the processor, in one thread, and copies the mesh each frame, so vertices cost processor time.
- A colour picture and a normal map, each with its own mipmaps. A picture may be 2048 on a side; `Image::fitted` lowers larger ones. Pictures are kept as four bytes a pixel, not compressed: 2048 with mipmaps is 21.3 MiB.
- One shine and one sharpness of shine for a whole material. There is no map for them, so wet and dry skin can only differ by material, or by relief that breaks the shine up.

## Method

Already written and kept: the sculptures as distance fields through OpenVDB, even triangles through PyMeshLab, baking in Cycles, the rigs and the clips. The alternatives do not serve: metaballs and the skin modifier give rounder tubes than the fields do, and a sculpted base from elsewhere would change the shapes he likes.

What is new, in `tools/creatures/detail.py` and `build.py`:

1. The field is cut at 3 mm in place of 6 mm.
2. The surface is divided once more, to 1.5 mm, and moved along its normals: folds across each joint, wrinkles at the waist and throat, veins, creases drawn to the eyes and mouth.
3. Skin cells of 4 mm and pores of under 2 mm are added while baking, because they are smaller than the points.
4. The head and hands get more of the picture than the rest of the body.
5. Hollows are darker with dust and ridges lighter, taken from the shape itself.
6. A far mesh is made by collapsing the near one. It shares skeleton, clips and pictures.

Each stage is kept in `work/creatures/NAME` under a key made from its sources, so a build that was stopped goes on where it was, and a change to the colours alone does not sculpt twice.

## Targets

| | Today | Near | Far |
| --- | --- | --- | --- |
| Stooper | 5,960 | 40,000 and teeth and claws | 6,000 |
| Mare | 5,918 | about 48,000, of them 13,000 in mane and tail | 6,000 |
| Hide | 2,416 | 15,000, and claws and teeth | 2,400 |
| Pictures | 1024, two each | 2048, two each | the same two |
| Memory of pictures, each creature | 10.7 MiB | 42.7 MiB | none more |

The far mesh takes over at 8 m. Skeletons, bone names, clips, times and sizes in centimetres do not change, so no rule and no hash of the game does either.

## Steps and their checks

| Step | Check |
| --- | --- |
| 1. Sculpture | The clay views of front, side, back, head and hand are looked at |
| 2. Game mesh and baking | `check.py --budget`: closed, no crowded or flipped edge. No hole or crack in the still poses |
| 3. Skeleton and clips | `animate.sh`: the same bones and clips by name, and heights within 1 cm of today's |
| 4. In the game | `mine_shot --creature` before and after at 2, 5 and 10 m under the lantern, side by side. The tests of `tickora-mine` for planted feet and height pass |
| 5. Cost | `creature_cost 300`, before and after, on a quiet PC |
| 6. The Mare, then the Hide | The same checks |

## The Mare and the walls

The picture he saw stands her across a gallery of the mine by hand, and the game never puts her there. The dream has a gallery of the same width, the stable, and there **it can happen in the game**. This was read in the code and measured on the still poses; the test has not been run.

- The gallery is two tiles of 1.5 m, so 3 m wide. She walks along the middle of a tile, 75 cm from the near wall and 225 cm from the far one.
- Standing, she reaches 131 cm ahead of her place and 179 cm behind it: 310 cm, longer than the gallery is wide. Searching, her head also goes 104 cm to one side.
- When she stops, `turned` in `tickora-play` gives her a quarter turn every 60 ticks, and `Body::of` turns the whole body to it. Across the gallery she is then about 56 cm in the near wall with her head, or 104 cm with her rump. Searching along the gallery, her head can be 29 cm in the wall.
- Nothing checks her body against walls. The rules move a point, with no width, from tile to tile.
- The stalls are open for 1.5 m behind their line, with a post at the middle of each, so in a stall's row it is the post she would go through.

`she_keeps_out_of_the_walls_of_the_stable` in `creature/mare.rs` walks her about the stable with twelve seeds and three starts, and measures how far any point of her is behind the line of the walls. It is marked `ignore` because it is expected to fail until the mend.

Three mends, for Felipe:

| Mend | For | Against |
| --- | --- | --- |
| **Recommended.** Only the drawing: in a gallery her body keeps along it while she stands, and only neck and head turn, as far as the wall allows. To turn round she is drawn at the middle of the gallery and turns about the middle of her body | No rule, hash or bot result changes. A horse in a narrow way does stand so. Half her length is 155 cm against 150, so about 5 cm remain at the worst moment | The drawn body leaves her true place by up to 75 cm while she turns |
| The rules never face her across a narrow gallery | The rules and the picture agree | Changes the hash and the bots' results, and the engine's hunter for every game |
| Make her smaller, 1.0 in place of 1.25 | One number | She loses the size he likes, and at 248 cm she still does not fit across from the middle of a tile |

## State

Written: `detail.py`, the new path through `build.py`, `animate.py` and `remesh.py`, and all three creature files. Only the clay views of the Stooper were run, twice; the first showed a broken surface, from vertex numbers that overflowed 32 bits, and the second is right. It took 4 min 45 s with other builds running, and has 1,739,254 points. Since that run its hands got more relief and its veins became fainter, not looked at yet. **The Mare, the Hide, every bake, every game mesh and every GLB of this page are not run.** The models in `assets/gen/creatures` are still the old ones.

In the clay the eyes, brow, lips and throat of the Stooper read as skin. Its hands were still smooth.

## To run, in this order

Nothing was started after the coordinator asked for the computer's memory back. One at a time, with `HITMAN3.exe` not running:

1. `cargo test --release -p tickora-mine creature::mare -- --ignored --nocapture` for the depth in the walls. The test has never been compiled.
2. `CREATURE_GPU=1 bash tools/creatures/build.sh stooper --stage clay --poses head,hand`, and look at both pictures. `CREATURE_GPU=1` draws and bakes on the graphics card, untested for baking.
3. The same for the Stooper without `--stage`, then `bash tools/creatures/animate.sh stooper`, which writes `stooper.glb` and `stooper_far.glb`, then `check.py` on both.
4. **Next in code:** in `creature.rs`, read `stooper_far.glb` and draw it from 8 m; raise the limits of 6,000 and 25,000 triangles in the tests together with the new limit for views.
5. `mine_shot --creature at_02m_lantern at_05m_lantern at_10m_lantern near_side_power near_quarter caught` against the pictures of the old model in `work/before`, then `creature_cost 300`.
6. Clay, bake, clips and pictures for the Mare, then for the Hide.
