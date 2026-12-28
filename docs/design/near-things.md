# The things nearest the eye

Level pass 7 of `game-production-steps`, hero objects. An outside judge named four of them: the fuel can and the fist over it, the lamp beside the cage, the cage, the broken wagon (`work/night-look/judge10/judgement.md`, point 2).

**Not finished.** The first models were looked at in Blender only. They have not been drawn by the game, compared with The Bunker or measured on the card: Felipe began to play before the first build was done. See "Next step".

## What each is and where it comes from

| Thing | Source | Triangles, close and far | Was |
| --- | --- | --- | --- |
| Fuel can, in the hand and on the ground | Poly Haven `metal_jerrycan`, Sean Buckley, CC0. The middle bar of its handle is made round and narrower; its red is faded and painted again with worn edges, rust, mud at the foot and grime at the handle | 6,000 and 899 | 768 |
| The hand on it | The player's own arm, a new pose `hand_carry` | 6,324, as before | 6,324 |
| Cage | Made by script: angle iron posts with foot plates and gussets, channel beams, round bars, some bent, rivets, a cable with clamps. The floor is the old one | 7,424 and 954 | under 1,300 |
| Gate of the shaft | Made by script | 2,508 and 146 | not counted |
| Bell beside the cage, its bracket and cord, and the guide rails behind | Made by script. What the judge took for a lamp of six flat faces is the signal bell | 2,994 and 430, the old timber included | not counted |
| Wagon | Made by script: planks with thickness and split ends, iron bands with bolts, wheels with flange and five spokes, coal in lumps | 12,444 and 2,684 | 528 |

No free model was found for the cage, the bell or the wagon: the survey in `scanned-models.md` says so, and Poly Haven's list of 522 models was searched again by name and tag. Poly Haven's `metal_jerrycan_green` was seen in that list and not compared.

The far mesh is drawn from 4.2 m on (`CLOSE_CM` in `look/near.rs`).

## Pictures

Three sets at 1024, each with colour, surface and relief. `near_can` follows the model's own layout. `near_iron` and `near_wagon` are sheets of strips, each strip one metre long and repeating: painted iron, bars, plates, bronze, cable; planks, edges, cut ends, bands, wheel faces, treads. They are painted from Poly Haven's `rust_coarse_01`, `green_metal_rust` and `rough_wood`.

## How the hand closes

A pose with `bar` in `tools/hand/holds.py` gives the radius of what is held. Each joint of each finger bends in steps of two degrees until its bone is as far from the bar's middle as the bar and the finger are thick (`close_on_a_bar` in `arm.py`). `bend` lifts the wrist over the outer bar of the handle.

Measured in Blender with the can at 0.8 of its size, as it is held: the heel of the hand presses up to 7.3 mm into the near outer bar and the base of the fingers up to 5.2 mm into the middle one, as soft skin would. The eight deepest points are all there, none on a finger's end. A test in `hands.rs` asks that nothing of the hand comes within 3.5 mm of the bar's middle and that the hand is on all four sides of it.

The spout points to the left, towards the lantern, so the can is tipped to the left when it is poured. Worked out from the poses, not drawn: a player at the generator stands 185 to 200 cm from its middle, so the filler lies 0.26 to 0.28 to the right for each step ahead. The spout was at 0.43, beside it, because the hand still moved as for a spout on the right. The hand moves 3 aside and 13.5 up now, and the spout ends at 0.27, just over the filler. A test in `hands.rs` holds it. It counts for a player who stands straight before the generator and looks level.

## What stays as it was

The rules, the hashed state, places and collision are not touched. The dream keeps the old cage, gate and bell, so its picture should not change; that is not verified by a drawing.

## How to build

`bash tools/near_things/build.sh`, with the downloads in `work/near/sources`; the arm with `bash tools/hand/build.sh arm hand_carry --no-bake --skin <picture>`, then copy the mesh to `assets/gen/hand/meshes`.

## Written, to be made again in Blender

The scripts were changed while no program could run. The meshes in `assets/gen/near` are still the first ones.

- **Coal** (`lump`, `coal` and `dust` in `forge.py` and `wagon.py`): balls cut by planes and chipped, the three greatest with 320 small faces, in place of hulls of 16 points; a low heap of coal dust under them, of the mine's `culm`. By count the wagon comes to about 12,960 triangles; the test allows 13,000.
- **Crank box** (`crank` in `cage.py`): back plate, box with a rim above and below, lid with bolts, bearing, pawl, round pipe. It has no mesh yet, so the game still draws the old one.

- **The hand** (`hand_carry` in `holds.py`): the forearm drops more steeply. As made, the sleeve still shows where the eye cuts it off, 10 cm ahead; `the_arms_stay_inside_the_body_and_are_never_cut_open_by_the_near_plane` is red until the arm is made again. Worked out, it then passes below the picture with about 1.7 to spare in the hand's units.
- **The wagon's loose board** is turned in: it reached 155 cm from the middle of the tile, of 150 allowed. `the_wrecked_cart_lies_inside_its_own_tile` is red until then.

One command makes all of them:

```
SKIN=C:/Projects/Tickora/work/hand/skins/middleage_lightskinned_male_diffuse.png MINER_WORK=C:/Projects/Tickora/work/trees/flame/work/miner SOURCES=C:/Projects/Tickora/work/models-in TEXTURES=C:/Projects/Tickora/work/cc0 RUST=C:/Projects/Tickora/work/things/cc0 NEAR_WORK=C:/Projects/Tickora/work/near bash tools/near_things/build.sh
```

Then the crank box is put in: name `meshes/near_crank.glb` and `meshes/near_crank_far.glb` in `look/near.rs`, give `Near` a `crank`, and draw it in `lift` of `look/events.rs` where `hand_winch` gives the old box. The handle stays. The dream keeps the old box.

## What GitHub found, and mended

Runs 52393673720 and 52401246465. Four tests stay red in the release job on Linux: the two that wait for Blender, the baked light, and the stored pictures. The near things brought the plain material numbers of their files for timber, coal and tread and put them over the mine's own; only the three of their own are taken now. A name in the credits was too wide for the smallest window. A walk opened a new page of mesh memory on the way: loading leaves 4 MB of room for it now (`leave_room` in the renderer), at most one page of 16 MB more.

## Next step

1. When no game runs and 11.5 GB are free: run the command above and look at the wagon and the crank box, then put the box in.
2. Build `mine_shot` in `target/near`. Run `work/near/shots.sh <program> after`, and the same with `work/things/bin/mine_shot.exe` into `before`. The kit is kit 32; `KIT=<folder>` names another.
3. Look at every picture at full size beside `steam-1`, `steam-2` and `steam-4`; mend; lay `work/night-look/near-things.jpg`.
4. Measure `mine_walk_cost` before and after, at the slowest place, the cage and the wagon.
5. Delete `target/near`.
6. After the branches are joined, bake the light once: the wagon is part of it, so `tests/bounce.rs` may be red until then.
