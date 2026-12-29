# The miner

A coal miner of the coast of Chile, about 1900 to 1950: his body, his clothes, his poses, what he costs and how to build him. He is fiction and portrays no real person.

He is at steps 3 and 4 of a character in `game-production-steps`: game mesh, textures, and the first judging in the engine's own light. The files are in `assets/gen/miner`, made by `tools/miner`, drawn by the example `miner_shot` of `tickora-mine`. He is in no level.

## His body

Lean, about 45 years old, with a bent back. Three free human bases were compared:

| | MPFB 2 with MakeHuman's assets | Blender Studio's Human Base Meshes | Quaternius's Universal Base Characters |
| --- | --- | --- | --- |
| Shape controls | Age, weight, muscle, height, proportions | None, a sculpting base | None |
| Skeleton and weights | 163 bones with every finger and toe | Not verified | Yes |
| Hands and feet | Fingers, nails, toes | Separate hand and foot meshes | Not stated |
| Clothes | Modern suits and shirts, fitted | None | Underwear |
| Runs without a window | Yes, tried in Blender 5.0.1 | Not tried | Not tried |

**MPFB 2.0.18 is used** (<https://extensions.blender.org/add-ons/mpfb/>): it is the only one with a body that can be made lean and older, a skeleton to pose it, and real hands.

## His clothes

From photographs of miners of Lota, Coronel and Schwager, about 1930 to 1950, at Memoria Chilena, the Biblioteca Nacional Digital and the Archivo Historico de Concepcion. The photographs are not in the repository.

| Seen | Built |
| --- | --- |
| A wide pale sash round the waist, over the shirt | The sash |
| Very wide trousers, high in the waist, baggy at seat and knee | Trousers 5 cm off the leg, hung by simulation |
| A loose shirt with the sleeves turned up | A shirt to just below the elbow, open at the collar |
| A knotted neck cloth | A dull dark red kerchief with a knot and two short ends |
| Low shoes, sometimes bare feet | Low shoes |
| Hard caps with electric lamps in nearly every picture | A flat cap with a short peak, a straw hat, or a bare head |

No photograph before 1930 was found. Written sources name a straw hat first, then a cap of leather, then the hard cap. MakeHuman's own suits are modern and narrow, so the clothes are cut from its clothing helper, made loose and hung by Blender's cloth simulation.

## His poses

| Pose | What he does |
| --- | --- |
| `wash` | Bent over a trough, both hands down and forward |
| `slump` | Sitting on the floor, knees up, leaning back |
| `table` | Sitting, leaning on his forearms |
| `listen` | Standing, weight on one leg, head turned over his left shoulder |
| `palm` | Sitting, one hand on his knee, the other palm up |

No pose is symmetric. The seated ones have no seat, table or trough; the `.json` of each gives the height of the seat and how far his back and front reach.

One body gives different men by the scale of the placed mesh (0.9 to 1.04), the pose, the tint of shirt and trousers, the strength of the coal, and the cap, the hat or neither.

## How to build him

`bash tools/miner/build.sh [POSE...] [--size 1024]` runs Blender without a window, about three minutes a pose. It keeps its own settings and the extension in `work/miner/blender_user`.

1. **Body.** MPFB makes the man: age 0.62, muscle 0.48, weight 0.3, height 0.4, and his skeleton.
2. **Pose.** `poses.py` gives directions for each limb and bends for the spine.
3. **Clothes.** Shirt and trousers are pushed out from the body and pinned under the sash and at the collar. The skeleton moves into the pose over 36 frames while the cloth falls, and it settles for 26 more.
4. **One closed surface.** Body, clothes, sash, neck cloth and shoes are joined and meshed again at 3 mm. The clothes are closed at cuffs, collar and hems first, so no skin shows through.
5. **Colour and coal.** One picture is the clean man, with skin, cloth and light grime. A second, grey one says how much coal lies on each point; a game lays it over the colour with a strength of its own.
6. **Game mesh.** 15,000 triangles, more of them at the head than at the hands, then two coarser meshes. Colour, coal and relief are baked into one picture each.
7. **Cap and hat.** Two separate closed pieces, turned round the skull like a pot, so a game draws one or neither.

`bash tools/miner/check.sh` orders the files and checks them. `python tools/miner/publish.py work/miner/made assets/gen/miner` copies the judged ones.

| File, for each pose | Holds |
| --- | --- |
| `miner_POSE.glb`, `_mid.glb`, `_far.glb` | The three meshes, with the materials `skin`, `shirt`, `trousers`, `extra`, `cap` and `hat` |
| `miner_POSE_skin.png`, `_coal.png`, `_normal.png` | Colour without coal, coal, and relief, 1024 |
| `miner_POSE.json` | Triangles, the height of the seat, where chest, hands and elbows are |

**Checks.** `tools/creatures/check.py` passes all 15 meshes. `tools/mesh_gate`, the gate for pieces of the kit, does not pass 10 of them: up to 30 triangles meet in one point and up to 170 are needles, against limits of 12 and 4. The creatures are not held to it either.

## What he costs

| | |
| --- | --- |
| Triangles, with both pieces of headwear | 17,040 near, 5,090 from 5 m, 1,550 from 10 m |
| Pictures | Three of 1024 for each pose; 17 MB in all with the meshes |
| Processor | Nothing each frame: he is a still mesh |
| Frame time | **Not measured.** `miner_shot cost` times the picture tool, which loads everything again for each picture |

## What is still weak

- The shirt is too clean: under a lamp at 2 m it reads as pale linen. The coal needs harder edges and black in the folds.
- The skin is grey more than black, and the straw hat has no weave.
- The seated poses float where no seat stands under them.
- The head holds more triangles than meant; `lowered()` in `dress.py` sets the shares.
- He was judged only by his maker.

**Open choices:** which headwear, because it sets the date (a soft cap with a peak is built); still meshes or one body with a skeleton (still meshes are built); 1024 or 2048 for his pictures (1024 is built).

## Credits

| Part | Source | Terms |
| --- | --- | --- |
| Body, skeleton, weights, clothing helper | MPFB 2.0.18, <https://extensions.blender.org/add-ons/mpfb/>, terms in <https://github.com/makehumancommunity/mpfb2/blob/master/LICENSE.md> | The code is GPLv3 and is only run. Mesh, targets and rigs are CC0 |
| Weave of the cloth | Poly Haven `rough_linen`, <https://polyhaven.com/a/rough_linen> | CC0 |
| Grain of the skin | Poly Haven `leather_white`, <https://polyhaven.com/a/leather_white> | CC0 |
| Clothes, sash, neck cloth, shoes, cap, colour, poses | Made by `tools/miner` | Ours |
