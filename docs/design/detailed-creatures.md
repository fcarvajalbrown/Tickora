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
| Hide | 2,416 | about 18,000 | 2,400 |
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
- Her outline, a row of discs along her body and along her neck as the pose holds it, is pushed out of the rock on both sides, so in a turn she comes to the middle by herself. This also keeps her rump out of the cliff on the ledge.
- When she catches him all of it is let go, so the picture of the catch is as before.
- A copy of the sums in Python, for a plain gallery, turned her all the way round with at most 1.3 cm in the wall.
- While she listens on the ledge her head swings by some 60 cm to each side. Near the cliff her whole body then gives way with it, slowly; look whether her feet seem to slide.
- **Left over:** at a gallop her tail streams and she is about 4.2 m long, so a turn in the hunt can still put tail or nose in the wall. The post in the middle of a stall is not looked at. The stored picture of the dream may change where she is near a wall; the rules and their hashes do not.

Tests: `she_keeps_out_of_the_walls_wherever_she_stops_and_turns` allows 12 cm, `standing_across_the_stable_would_put_her_in_the_wall_without_the_mend` shows the fault, and `a_bent_neck_moves_the_head_and_leaves_the_legs`.

## Near and far in the game

`overnight/detail` has simpler meshes with distance since its commit 4e62d48, made after this branch had read it. They do not serve the creatures: `Detailed` in `tickora-render` simplifies a mesh that stands still, and knows no bones or weights, while a creature is posed again each frame. So the creatures keep the mine's own way, the one its stalls and rails have, where a farther mesh is picked by distance. `Detailed` in `creature.rs` holds both meshes; the Stooper changes at 8 m, the Mare at 10 m, the Hide at 4 m because it is small. If the renderer learns to simplify a mesh with bones, only `seen_from` has to go.

The far files are copies of today's models until the new ones are built, so nothing changes in the picture now. Limits in the tests: 50,000 triangles near, 7,000 far, and 25,000 for a view plus the near limit where a creature stands in it. The million of `overnight/detail` can replace the last.

## Posing each frame: what it costs and the remedy

Not measured: found by reading `creature.rs`, `skin.rs` and `renderer/geometry.rs`. `creature_cost 300` gives the real number once a new model is baked. Today the near and the far file are the same model of under 6,000 triangles, so nothing below is paid yet.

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

`tools/creatures/judge.py FILE... --like OLDER.glb` reads a finished GLB as the engine does, poses every clip and fails on open or flipped edges, too many triangles, weights that do not add up, bones that move nothing, no room in the picture, black or empty pictures, skin stretched too far, and bones, clips or reach that differ from the older model. It was run on today's three models: skeletons and weights are sound. What it found in them, not mended because the clips stay as they are:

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

## State

**Never run: the Mare, the Hide, every bake, every new GLB, and all Rust of this page.** The Rust was only formatted with `rustfmt`. Only the clay views of the Stooper were run, before the review; the first showed a broken surface, from vertex numbers that overflowed 32 bits, and the second is right. It took 4 min 45 s with other builds running, and has 1,739,254 points.

In the clay the eyes, brow, lips and throat of the Stooper read as skin. Its hands were still smooth.

## To run, in this order

One at a time, with `HITMAN3.exe` not running and the coordinator's word. Nothing here writes over what the game loads: builds go to `work/creatures/NAME/made`, and step 6 copies them.

1. **The small trial.** The whole chain on the Stooper, coarse: sculpture, game mesh, skeleton weights, baking, far mesh, clips, judge. An estimated 3 to 5 minutes.

   ```bash
   export CREATURE_WORK="$(pwd -W)/work/trial"
   bash tools/creatures/build.sh stooper --step 0.006 --triangles 20000 --map 512 --poses stand --views 90
   bash tools/creatures/animate.sh stooper
   C:/Projects/Tickora/.venv/Scripts/python.exe tools/creatures/judge.py work/trial/stooper/made/stooper.glb --like assets/gen/creatures/stooper.glb
   C:/Projects/Tickora/.venv/Scripts/python.exe tools/creatures/judge.py work/trial/stooper/made/stooper_far.glb --like assets/gen/creatures/stooper.glb --slack 6
   ```

   Good when the build prints few missed pixels and three `made bake_` lines, and the judge says `ok` twice. Look at `work/trial/stooper/stooper_stand_90.png` and `made/stooper_skin.png`. Run the build line again: it must print `kept bake_colour`, or a stopped build bakes anew. Then `unset CREATURE_WORK`.
2. `cargo test -p tickora-mine creature` and `cargo test -p tickora-mine --test dream`, then clippy, then the same with `--features creature-ideas`.
3. The scenarios with stored pictures. Only `mine-dream` may differ, and only in the Mare's place; look before recording it again.
4. `mine_shot --mare stable_across_5m stable_5m at_02m_lantern_front`, and look at her neck in the first: in the other two she faces along her way, so nothing bends.
5. `bash tools/creatures/build.sh stooper --stage clay --poses head,hand`, and look at both. Then the same without `--stage` and `--poses`, then `animate.sh stooper`, then `judge.py` on both files of `work/creatures/stooper/made` as in step 1, the far one with 6 cm of slack because its claws are blunter.
6. Take the old pictures of the game with `mine_shot --creature at_02m_lantern at_05m_lantern at_10m_lantern near_side_power near_quarter caught` into `work/before`. Copy `work/creatures/stooper/made/*` to `assets/gen/creatures`, all four files together, because the pictures only fit their own mesh. Step 2 again, the same `mine_shot`, side by side, then `creature_cost 300`. To go back: `git restore assets/gen/creatures`.
7. Steps 5 and 6 for the Mare, whose five still poses are copied too, then for the Hide.
8. `python -m unittest tests.tools.test_creature_judge`.

### Time and size, estimated

| | Build | Why |
| --- | --- | --- |
| Stooper | 8 to 12 minutes | The clay took 4 min 45 s. The old build went from game mesh to finished pictures in 19 s at 1024; four times the pixels and a sculpture 16 times as dense make that a few minutes |
| Mare | 6 to 12 minutes | A quarter of the Stooper's field, but hundreds of scraps of hair to lay out |
| Hide | 4 to 8 minutes | No field; about 930,000 points |

- **Device:** the processor, six threads, as the old builds. `CREATURE_GPU=1` asks for OptiX, stops when no card answers, and saves little: most of the time is not baking.
- **Memory:** the Stooper's field alone is 1.2 GB and is copied while it is cut, so about 4 to 5 GB of RAM. On the card, 3.5 million triangles and small pictures stay under 2 GB.
- **Download:** about 10 to 15 MB a creature, from 3.3 MB for the Stooper today: pictures of four times the pixels, and about 3 MB of mesh and clips.

### What the judge does not see

- A picture shifted by a few pixels, or a finger that took the colour of the next. The rays start 12 mm outside the Stooper and its knuckles stand about 11 mm apart, and Blender takes the first surface a ray meets, from either side. Look between the fingers; if it shows, lower `CAGE`.
- Seams. Today's picture of the Stooper is cut into hundreds of scraps, and the new one is laid out the same way.
