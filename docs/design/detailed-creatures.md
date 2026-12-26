# The three creatures in detail

The designs stay: the Stooper, the Hide and the Blind Mare of `docs/design/creatures.md`. This page says how the same three shapes get the detail that a close look by lantern asks for. Felipe called the Stooper "much better" than the old monster, and everything "so lowpoly".

What Felipe has answered:

- He has seen all three and loves them.
- The Mare keeps its strange look. It is not made into a more normal horse; detail is only added to the same shape.
- One fault: on the sheet of the three, the Mare's head goes through a wooden post at the side of the gallery. See "The Mare and the walls".
- The detailed ones may go in once they pass in the mine's own light.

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
| Stooper | 5,960 | 49,176, of them 45,000 the body | 6,000 |
| Mare | 5,918 | 49,660, of them 33,500 the body | 6,000 |
| Hide | 2,416 | 26,208 | 2,400 |
| Pictures | 1024, two each | 2048, two each | the same two |
| Memory of pictures, each creature | 10.7 MiB | 42.7 MiB | none more |

The far mesh takes over at 8 m, for the Mare at 10 m and for the Hide at 4 m. Skeletons, bone names, clips, times and sizes in centimetres do not change, so no rule and no hash of the game does either.

## Steps and their checks

| Step | Check |
| --- | --- |
| 1. Sculpture | The clay views of front, side, back, head and hand are looked at |
| 2. Game mesh and baking | `judge.py`: closed, no crowded or flipped edge. No hole or crack in the still poses |
| 3. Skeleton and clips | `judge.py --like`: the same bones and clips, and every reach within 2 cm of today's |
| 4. In the game | `mine_shot --creature` before and after at 2, 5 and 10 m under the lantern, side by side. The tests of `tickora-mine` for planted feet and height pass |
| 5. Cost | `creature_cost 300`, before and after, on a quiet PC |
| 6. The Mare, then the Hide | The same checks |

## The Mare and the walls

The picture he saw stands her across a gallery of the mine by hand, and the game never puts her there. The dream has a gallery of the same width, the stable, and there **it can happen in the game**. This was read in the code and measured on the still poses; the test has not been run.

- The gallery is two tiles of 1.5 m, so 3 m wide. She walks along the middle of a tile, 75 cm from the near wall and 225 cm from the far one.
- Standing, she reaches 131 cm ahead of her place and 179 cm behind it: 310 cm, longer than the gallery is wide.
- When she stops, `turned` in `tickora-play` gives her a quarter turn every 60 ticks, and `Body::of` turns the whole body to it. Across the gallery she is then about 56 cm in the near wall with her head, or 104 cm with her rump. An earlier version of this page also gave 29 cm for her listening pose; that was wrong, because `under_a_roof` turns the pose off there.
- Nothing checks her body against walls. The rules move a point, with no width, from tile to tile.
- The stalls are open for 1.5 m behind their line, with a post at the middle of each, so in a stall's row it is the post she would go through.

Three mends, for Felipe:

| Mend | For | Against |
| --- | --- | --- |
| **Recommended.** Only the drawing: in a gallery her body keeps along it while she stands, and only neck and head turn, as far as the wall allows. To turn round she is drawn at the middle of the gallery and turns about the middle of her body | No rule, hash or bot result changes. A horse in a narrow way does stand so. Half her length is 155 cm against 150, so about 5 cm remain at the worst moment | The drawn body leaves her true place by up to about 1 m while she turns |
| The rules never face her across a narrow gallery | The rules and the picture agree | Changes the hash and the bots' results, and the engine's hunter for every game |
| Make her smaller, 1.0 in place of 1.25 | One number | She loses the size he likes, and at 248 cm she still does not fit across from the middle of a tile |

The first is written, in `creature/room.rs` and `creature/mare.rs`, and **has never been compiled**:

- In the stable, the cage and the gate's passage her body keeps along the way; in a stall it keeps into the stall. While she stands or steps across, only the neck turns, by at most 50 degrees over its five joints.
- Her outline, nine discs, is pushed out of the rock on both sides, so in a turn she comes to the middle by herself. This also keeps her rump out of the cliff on the ledge.
- When she catches him all of it is let go, so the picture of the catch is as before.
- A copy of the sums in Python, for a plain gallery, turned her all the way round with at most 1.3 cm in the wall.
- **Left over:** at a gallop her tail streams and she is about 4.2 m long, so a turn in the hunt can still put tail or nose in the wall. The post in the middle of a stall is not looked at. The stored picture of the dream may change where she is near a wall; the rules and their hashes do not.

Tests: `she_keeps_out_of_the_walls_wherever_she_stops_and_turns` allows 12 cm, `standing_across_the_stable_would_put_her_in_the_wall_without_the_mend` shows the fault, and `a_bent_neck_moves_the_head_and_leaves_the_legs`.

## Near and far in the game

`overnight/detail` has simpler meshes with distance since its commit 4e62d48, made after this branch had read it. They do not serve the creatures: `Detailed` in `tickora-render` simplifies a mesh that stands still, and knows no bones or weights, while a creature is posed again each frame. So the creatures keep the mine's own way, the one its stalls and rails have, where a farther mesh is picked by distance. `Detailed` in `creature.rs` holds both meshes; the Stooper changes at 8 m, the Mare at 10 m, the Hide at 4 m because it is small. If the renderer learns to simplify a mesh with bones, only `seen_from` has to go.

Limits in the tests: 50,000 triangles near, 7,000 far, and 25,000 for a view plus the near limit where a creature stands in it. The million of `overnight/detail` can replace the last.

## Posing each frame: what it costs and the remedy

Found by reading `creature.rs`, `skin.rs` and `renderer/geometry.rs`, before the models were baked. The measured cost is under "What it costs"; none of the remedies was needed.

What one creature does in each picture, seen or not, because `appear` runs before the renderer decides what is in view:

| Step | Where | Work for 50,000 triangles, 25,000 to 35,000 points |
| --- | --- | --- |
| Copy the whole rest mesh, indices too | `SkinnedMesh::skinned`, `self.mesh.clone()` | 1.8 to 2.3 MB, in several allocations |
| Pose each point: blend up to four bone matrices, move the place, turn the normal and the tangent | the same function | about 100 multiplications and additions a point |
| The Mare only: bend the neck | `Parts::posed` in `creature/mare.rs` | a second walk over every point |
| Box around the mesh, then pack it for the card | `Solid::of`, `packed::mesh_bytes` | a second copy, 48 bytes a point and 4 an index |
| Copy into the moving stream and send | `Blocks::push`, `write_buffer` | a third and a fourth copy; about 2 MB to the card |
| Forget it | `make_room` | the mesh is new each time, so it never reaches lasting memory |

`docs/design/frame-time.md` puts this at 2.6 to 3.9 ms for 48,000 triangles, from 0.2 ms measured for posing 5,960. The count above agrees with that size and cannot make it narrower. The far mesh of 7,000 costs about a seventh, 0.4 to 0.6 ms. Every lamp whose light reaches the creature also draws its shadow map again; that belongs to anything that moves.

What Amnesia does: HPL2 poses on the processor, in `cSubMeshEntity::UpdateGraphicsForFrame` (`SubMeshEntity.cpp`), only for what is drawn, into a vertex buffer it keeps, and sends positions, normals and tangents; indices, weights and texture places are sent once. It skips the work while the skeleton sleeps. What HPL3 does was not looked up.

| Remedy | Saves | Size | Verdict |
| --- | --- | --- | --- |
| Pose only when the pose changed, and hand out the same mesh | everything, but only while nothing moves; the standing clip breathes, so that is the pause menu | small | not built: it saves nothing in play |
| The far mesh sooner (`STOOPER_FAR_FROM_CM` and the two `FAR_MESH_FROM_CM`) | six sevenths beyond the new distance | one number each | not built: it changes the picture, so it is Felipe's |
| HPL2's way: a mesh the renderer knows as posed, with a kept buffer, indices sent once, posed only when in view of the camera or a lamp | the copies, the indices and all of it while unseen; not the arithmetic | a new kind of entry in `geometry.rs` and a way to pose in place in `skin.rs` | design, first choice |
| Pose on the card: two more vertex attributes (bones and weights, 15 of the 16 allowed), bone matrices in a uniform (16 KiB holds 256) | nearly all of it | variants of the mesh, shadow and surface shaders; a box that holds every pose; the Mare's neck as bones | design, second choice, if the first still measures over 1 ms |

Nothing is built now: no remedy is both small and safe on code that was never compiled. At the estimate, one near creature takes about a tenth of the 33 ms of a picture at 30 a second, so it does not block the first build.

## Checking without eyes

`tools/creatures/judge.py FILE... --like OLDER.glb` reads a finished GLB as the engine does, poses every clip and fails on open or flipped edges, too many triangles, weights that do not add up, bones that move nothing, no room in the picture, black or empty pictures, skin stretched too far, and bones, clips or reach that differ from the older model. It was run on today's three models: skeletons and weights are sound.

`surface.py` looks at the skin itself, and no older model excuses a fault it finds:

| Measure | Found by | Fails over |
| --- | --- | --- |
| Folded, buried or inside out | A place 0.3 mm outside each triangle must lie outside its own piece, and 0.3 mm inside it must lie inside | 0.2% of the skin |
| Ways through the body | Points, edges and triangles counted | 2, and 8 for the Mare, whose jaw stands free |
| Black patch | Dark triangles that touch each other; hair and the wet mouth are left out | 1 cm2 |
| Step of colour at a seam | Both sides of an edge, against the edges that are no seam | 5% more of the length |
| Blur | Pixels of the picture for each cm in the direction with fewest, under 0.4 of the middle value | 3%, far mesh 12% |
| Turned by a pose | Each triangle in 24 moments of every clip | 0.6%, or 1.15 times the older one |

It finds in the Stooper of today what the eye finds: 0.77% folded, nearly all in the forearms, 16 ways through and a black patch of 1.4 cm2. The build itself stops when more than 1.2% of the pixels took their colour from more than 6 mm away, which is how the colour of a neighbouring finger would show.

What it found in the clips of today's models, not mended because the clips stay as they are:

- The Stooper's fingers go up to 23.7 cm through the floor in `hunt` and `low`, where the hand is planted with the palm straight down.
- Skin stretches 4.4 times in the Mare's `fall`, 3.5 in `strike`, and 3.7 in the Hide's `drop`.

## What the review of the scripts found

| Fault | Mend |
| --- | --- |
| Teeth, claws and hair were baked together with the body from 2 to 3 cm outside, so a tooth could take the colour of the lip and a finger that of the next | Baked apart, with rays from 0.6 mm; the body from 12 to 18 mm |
| A pixel that missed the sculpture stayed black in silence | Counted in the colour, right after its bake; more than 0.2% stops the build. It was first counted in the normal map, where a miss is flat blue, so it always found none |
| The build wrote its pictures over the ones the game loads, before the new mesh existed | It writes to `work/creatures/NAME/made` |
| `judge.py` never opened the pictures | It fails on black, empty and turned ones |
| Teeth and claws baked with flat faces | Smooth |
| The Mare had about 53,000 triangles with her hair, the Hide about 24,000 | 27,500 and hair, about 48,000; about 18,000 |
| The still poses were written from the near mesh, five files of many megabytes each | From the far mesh, and only the Mare's go to `assets` |
| The rim of the Hide's sculpture fell together into flat faces at 680 columns | The rim keeps its rings |

## What tore the skin, and the mend

| Seen | Cause | Mend |
| --- | --- | --- |
| Torn holes in the forearms | To give hands and head more triangles, the shape was swollen there before it was cut into triangles. The swelling pushed skin over the skin beside it, and the triangles joined the two layers | A swelling that keeps the order of all points. `build.py` stops, and a test fails, when the skin beside it would be pressed to under half |
| Ragged throat, toes, finger ends, elbow | The skin beside a swelling was pressed together, so triangles were 2 cm wide on parts 1 cm thick | Gentler and wider swellings, own ones for each finger end and toe, 45,000 triangles for the body; teeth and claws have fewer sides |
| Scraps at the waist | The last ribs ended in the air | They end on the belly |
| Slits at throat and collar bone | Gaps between the tendons of the sculpture | Filled behind the tendons, so the outline stays |
| Blurred chest and chin | A piece of the picture that covered the whole trunk was squeezed into its corner; the jaw was cut along the wrong side | Shorter pieces, unwrapped for least stretch; the jaw is cut as a box |
| Black bands and glitter at the claws | The root of the claw lay inside the finger and was baked in its shadow; leather was baked on the claw | A pad at each finger end, a narrow root, no leather on claws and teeth |
| Colour from the next finger | Rays began 12 mm outside | They begin 4 mm outside, and at 12 mm only where the first found nothing |
| Saw teeth on the Hide's back | Its ridges were narrower than the triangles | Wider ridges in the game mesh, the sharp ones in the picture; 72 columns in place of 56 |

### The Mare's last rounds

| Seen | Cause | Mend |
| --- | --- | --- |
| Skin stretched 6.8 times in `fall`, 5.7 in `strike` | The bones of the mane carried the skin of neck and shoulders, and the legs of both sides carried the belly. More than four bones pulled at one place, and the engine reads four, so the fifth was dropped at a sharp line | Each strand gives its share to its bone of the neck, a leg lets go of the belly by distance and by side, 36 more rounds of smoothing on the trunk alone, and the fifth weight is taken from the other four, so nothing jumps. Now 3.4 and 2.9 times, less than the simple Mare |
| Holes and a torn edge above the hocks, nicks behind the shins | Cords about 1 cm thick, thinner than the triangles | Thicker cords, set deeper, so the outline stays |
| A dark slit on each hip | A gap under the hip bone in the sculpture, 6 cm below where this page had put it | Filled there. A fine wrinkle is left |
| Pits behind the last rib and beside the tail | Small gaps between the parts of the sculpture | Filled. Five ways through the body are left, all meant: the free jaw and the open haunches |
| The mane sank into the neck | The skin of the neck no longer bends in with the hair | The hair lies 1 cm further out |

`judge.py` names the bones where the skin stretches most.

## State

All three pass the judge, near and far, and are in the game in place of the simple ones on `overnight/new-monsters`.

| | Seen from near | Left |
| --- | --- | --- |
| Stooper | Whole in every pose that was drawn | The jaw has a little less of the picture than the rest; small steps in the outline of shoulder blade and collar bone |
| Hide | Whole; mouth and folds sharp | Small scale-like marks along the spine. Its mouth is wet by its material: gums and the roots of the teeth shine, the points of the teeth hold no light of their own |
| Mare | Whole in every pose that was drawn, her strange look kept | A fine wrinkle on each hip; her breast looks narrower as she walks, because the legs no longer drag it along; the ears are 5 mm shorter |

All three were built on GitHub's computers. `tools/creatures/build.sh NAME`, then `animate.sh NAME`, does the same here with Blender 5.0, and `judge.py` checks the result.

## In the game

- The game reads the same files as before, `NAME.glb`, `NAME_far.glb` and two pictures in `assets/gen/creatures`. No line of the game changed: bones, clips, times, sizes and reach are the same, so rules, sounds and hashes are too.
- The far mesh takes over at 8 m for the Stooper, 10 m for the Mare and 4 m for the Hide.
- The game loads all three before the first picture. `a_monster_seen_for_the_first_time_finds_everything_it_needs_on_the_card` draws each for the first time and finds no picture, pipeline or buffer left to make.
- Three stored pictures no longer match and make the test of the mine's scenarios fail until they are recorded: `hide-bursts`, `dream-mare` and `dream-mare-falls`. `monster`, `hide-hangs` and `walk-3` change too, within what the test allows. They were not recorded. Every other check of the scenarios passes, with the same hashes on Windows and Linux.

## What it costs

`creature_cost chase 300` on an RTX 3060 at 1920x1080: each monster comes at the player from 2 m in a new pose every frame, against the same view without it. Milliseconds, median. The GTX 1080 column is a sum, processor x 1.25 and card x 1.43, one after the other; no GTX 1080 has run it.

| | Processor, before | Now | Card, before | Now | GTX 1080, before | Now |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stooper | 0.6 | 2.4 | 0.27 | 0.50 | 1.1 | 3.7 |
| Hide | 0.2 | 1.1 | 0.02 | 0.14 | 0.3 | 1.6 |
| Mare | 0.7 | 2.5 | 0.36 | 0.61 | 1.4 | 4.1 |

The middle of three runs or more. The card's numbers hardly move between runs. The processor's do, because other builds ran during most of them: from 1.9 to 2.8 for the Stooper, 1.0 to 1.4 for the Hide and 2.2 to 3.0 for the Mare. A quiet computer should give the lower ends. The most one monster may take is about 3 ms of processor, so no triangles were cut and no work of the frame was saved.

## Next step

1. Felipe looks at the three in the mine's light.
2. Then the stored pictures are recorded for Windows and Linux.

To go back to the simple ones: `git checkout origin/main -- assets/gen/creatures`.
