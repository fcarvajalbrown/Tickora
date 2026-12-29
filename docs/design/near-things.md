# The things nearest the eye

Level pass 7 of `game-production-steps`, hero objects. An outside judge named four of them: the fuel can and the fist over it, the lamp beside the cage, the cage, the broken wagon (`work/night-look/judge10/judgement.md`, point 2).

**Not finished.** The models are made and pass their tests. They have been looked at in Blender only: not yet drawn by the game, compared with The Bunker in its light or measured on the card, because Felipe plays on this computer. See "Next step".

## What each is and where it comes from

| Thing | Source | Triangles, close and far | Was |
| --- | --- | --- | --- |
| Fuel can, in the hand and on the ground | Poly Haven `metal_jerrycan`, Sean Buckley, CC0. The middle bar of its handle is made round and narrower; its red is faded and painted again with worn edges, rust, mud at the foot and grime at the handle | 6,000 and 899 | 768 |
| The hand on it | The player's own arm, a new pose `hand_carry` | 6,324, as before | 6,324 |
| Cage | Made by script: angle iron posts with foot plates and gussets, channel beams, round bars, some bent, rivets, a cable with clamps. The floor is the old one | 7,572 and 954 | under 1,300 |
| Gate of the shaft | Made by script | 2,740 and 146 | not counted |
| Bell beside the cage, its bracket and cord, and the guide rails behind | Made by script. What the judge took for a lamp of six flat faces is the signal bell | 2,994 and 430, the old timber included | not counted |
| Wagon | Made by script: planks with thickness and split ends, iron bands with bolts, wheels with flange and five spokes, coal in lumps | 12,898 and 2,471 | 528 |
| Crank box and its handle | Made by script | 2,068 and 324 | 446 |

No free model was found for the cage, the bell or the wagon: the survey in `scanned-models.md` says so, and Poly Haven's list of 522 models was searched again by name and tag. Poly Haven's `metal_jerrycan_green` was seen in that list and not compared.

The far mesh is drawn from 4.2 m on (`CLOSE_CM` in `look/near.rs`).

## Pictures

Three sets at 1024, each with colour, surface and relief. `near_can` follows the model's own layout. `near_iron` and `near_wagon` are sheets of strips, each strip one metre long and repeating: painted iron, bars, plates, bronze, cable; planks, edges, cut ends, bands, wheel faces, treads. They are painted from Poly Haven's `rust_coarse_01`, `green_metal_rust` and `rough_wood`.

## How the hand closes

A blind judge gave the hand and sleeve 5 of 10: a mitten that does not grip, a wrist bent too far, a weave like netting. The hold is solved again in `tools/hand/grip.py`, from the made can: its middle bar is 2.1 by 1.8 cm thick as it is held, and the next bar lies 5.3 cm behind it (`bar`, `next_bar` in `holds.py`).

1. The four fingers are turned side by side, square to the bar.
2. The bar is moved up into the palm until the skin gives 2 mm.
3. Each finger bends joint by joint, two degrees at a time, until its own skin touches the bar.
4. The hand is tilted by the least angle that lifts its heel over the bar behind.
5. The thumb is laid beside the first finger and bends until it touches either bar.
6. The wrist turns last, so that the forearm leaves back, a little down and to the right. Before, the forearm fell by 40 degrees and the wrist made up for it.

The program prints the bends, the tilt, the angle of the wrist and how far each bone's skin is from the bar; these lines begin with `grip:` in `build.txt`.

Two tests in `hands.rs` measure the made mesh against the made can. `four_fingers_side_by_side_touch_the_bar_and_come_back_under_it` asks for four separate fingers, 1.2 to 2.8 cm apart, each before and behind the bar and with its nearest skin from 3.5 mm inside it to 3 mm off it. `the_wrist_over_the_can_is_nearly_straight` asks for less than 30 degrees between hand and forearm.

The pour uses the same hold, tipped.

## Skin and sleeve

Written, not yet seen. Both are painted by `tools/hand/paint.py`, and both hands and both sleeves share them.

- **Skin:** baked again from the same MakeHuman picture. Its own light and dark count for more, knuckles are redder, there are sallow and pale places, coal lies in creases, round and under the nails, and the sides of the fingers are no longer black. The nails were nearly white and are darker.
- **Sleeve:** threads of 0.72 mm where they were 1.5, a quarter as high; pictures of 2048 where they were 1024, so that a thread has four pixels. Creases, faded places, worn ridges and dirt in the folds are stronger. The mesh of the sleeve is as it was.

## The pour

The spout points to the left, towards the lantern, so the can is tipped to the left when it is poured. Worked out from the poses, not drawn: a player at the generator stands 185 to 200 cm from its middle, so the filler lies 0.26 to 0.28 to the right for each step ahead. The spout was at 0.43, beside it, because the hand still moved as for a spout on the right. The hand moves 3 aside and 13.5 up now, and the spout ends at 0.27, just over the filler. A test in `hands.rs` holds it. It counts for a player who stands straight before the generator and looks level.

## What stays as it was

The rules, the hashed state, places and collision are not touched. The dream keeps the old cage, gate and bell, so its picture should not change; that is not verified by a drawing. All six stored pictures of the dream differ on this branch, before the crank and after it with the same end state; which change moved them was not looked for.

## How to build

On GitHub, without this computer: push to the branch `check-art/near-things`. `.github/workflows/near-things.yml` fetches the sources, makes everything with Blender 5.0.1, compares the meshes with those held (`compare.py`), draws 28 views (`draw.py`) and runs the game's tests of the hands, the near things and the wagon with the new files in place. It takes about 15 minutes. `gh run download <run>` brings `near-small` (views, sizes) and `near-made` (the files), which are copied over `assets/gen` by hand.

Here: `bash tools/near_things/build.sh`, with `metal_jerrycan`, `green_metal_rust`, `rough_wood` and `rust_coarse_01` in `work/near/sources`. `SOURCES`, `TEXTURES`, `RUST`, `NEAR_WORK` and `MINER_WORK` name other folders. The hand is made too when `SKIN` is set; when it names the picture of the skin, skin and sleeve are painted again too.

The sources are Poly Haven's at 1k, MPFB 2.0.18 from extensions.blender.org and the skin from MakeHuman's system assets, the last two checked by SHA-256.

A mesh whose script did not change came out of GitHub's Blender byte for byte as the one made here. The three pictures of the can differ by a few bytes, so the held ones stay.

## Made again on GitHub

Run 52410133420 made what was owed; its pictures showed new faults, which run 52412022158 made again. The files in `assets/gen` are from the second.

- **Wagon**, 12,898 and 2,471 triangles: broken coal over dust, crumbs along the dust's rim, splinters with two teeth and no longer like combs, and the loose board inside its tile. `the_wrecked_cart_lies_inside_its_own_tile` is green.
- **Crank box**, 1,248 and 212, and its **handle**, 820 and 112: a ratchet with slanted teeth, a forged arm, a nut and a turned wooden grip, as thick and in the same place as the old one. It is in the game, in `lift` of `look/events.rs`; the axle, the turn and the place of the grip are the old ones. The dream keeps the old box and handle.
- **Cage** 7,572 and **gate** 2,740: their bars are round, with closed ends.
- **The hand** on the can: the forearm drops below the picture.

Behind the sleeve the same test had a second fault. The new can hangs 3.5 lower than the old one, so when it comes up from the ground or is held low at the crank, with the eye looking up, it reached out of the body. `CAN_SET_DOWN` in `hands.rs` was changed for it, and the test of the can that comes from below now measures from that number. Run 52413946338: all 25 tests of the hands, the near things and the wagon are green, and the meshes came out as those held. The whole check, run 52425350177, is red only in the baked light and the stored pictures, on Windows and Linux.

## Looked at

Every view of both runs, beside `steam-1`. These are drawings by Blender in a plain light, not by the game.

- The old hand is not described here any more: it is made again, see "Next step".
- Edges of plates, beams and planks are chamfered. The crank is the best of them.
- **Still weak:** the dust beside the wagon is flat with a hard rim; the large lumps of coal have smooth faces in Blender; the cut ends of planks show stripes; the yellow paint is soft from near.

## What GitHub found, and mended

Runs 52393673720 and 52401246465, before the things were made again. The near things brought the plain material numbers of their files for timber, coal and tread and put them over the mine's own; only the three of their own are taken now. A name in the credits was too wide for the smallest window. A walk opened a new page of mesh memory on the way: loading leaves 4 MB of room for it now (`leave_room` in the renderer), at most one page of 16 MB more.

## Next step

**First, the hand and the sleeve.** The code of commit d513efd1 was written without running any of it: no Python, Blender or cargo ran here. Run 52517978153 of `near-things` makes and tries it.

1. `gh run view 52517978153`. If a step is red, `gh run view 52517978153 --log-failed`, mend, push again to `check-art/near-things`. The last step is green when the two new tests fail on the old hand; read in its log that they fail by their numbers and not for another reason. `cargo fmt --check` and clippy were not run either.
2. `gh run download 52517978153 -n near-small -D <new folder>` and `-n near-made -D <another>`. In `build.txt` read the lines `grip:`. No finger should show the bends 60, 90 or 50 of `MISSED`, which mean it never touched; the wrist should be under 30 degrees.
3. Look at `hand_eye`, `hand_thumb`, `hand_fingers`, `hand_beside`, `pour_eye`, `pour_near`: four fingers round the bar, the thumb beside them and not through the can, knuckles in a row, no skin folded over at the wrist, the sleeve clear of the can and out of the picture at the lower right. Then `lamp_eye`, `lamp_near`, `lamp_sleeve`: the left hand keeps its shape, no white nails, no black sides of fingers, the weave nearly lost, folds and dirt seen. The old pictures are in run 52425350326.
4. When they are right, copy `hand/meshes/hand_carry.glb`, and `hand_flesh*` and `hand_sleeve*` of `hand/textures` and `hand/normals`, from `near-made` over `assets/gen/hand`. Leave the rest. Commit and push. Until then the branch holds the old hand, and the two new tests are expected to be red in the whole check.
5. The torn lower edge the judge saw on the left sleeve (`11_can_near`, 175-215, 940-980) is the deep fold inside the elbow in the mesh of `hand_lamp`. It is not mended, because that hand was to be left alone.

**Then, on this computer:**

1. When no game runs on this computer and 11.5 GB are free: build `mine_shot` in `target/near`. Run `work/near/shots.sh <program> after`, and the same with `work/things/bin/mine_shot.exe` into `before`. The kit is kit 32; `KIT=<folder>` names another.
2. Look at every picture at full size beside `steam-1`, `steam-2` and `steam-4`, the crank with a hand on it too; mend; lay `work/night-look/near-things.jpg`.
3. Measure `mine_walk_cost` before and after, at the slowest place, the cage and the wagon. The frame time is not measured yet.
4. Delete `target/near`.
5. After the branches are joined, bake the light once: the wagon is part of it, so `tests/bounce.rs` is red until then. The stored pictures wait for Felipe's yes.
