# The mine's kit: large forms with broken edges

Step 4 of `game-production-steps`, the target picture, for the whole mine; level passes 6 (architecture) and 7 (breaking repetition). The page is about the pieces made by `tools/mine_kit/`. What the kit is and how it is laid stands in [target-corner.md](target-corner.md), the older choices in [kit-open-choices.md](kit-open-choices.md).

**Question of the step:** can we finish art this good, and does it run? A blind judge gave the mine 4.5 of 10 beside The Bunker (`work/night-look/judge10/judgement.md`). The heaviest fault: roof slabs, ledges and beam ends are blocks with a picture stretched over them.

**The Bunker:** its walls are simple and flat, and every edge is chipped and crumbling. So: few breaks, large and slanting; the picture laid again on steep faces; every edge broken.

## The cause of each fault

Lines are those of commit 11f63ae5. The judged pictures were drawn with kit 31.

| Fault, and where it is seen | Cause |
| --- | --- |
| Flat slabs under the roof, `floor_c_lime` at 930,95 and 460,165 | `rock.py:622`: heights beyond the limit of the roof are cut off flat, so three of the seven step heights end on one level plane |
| Straight edges of those slabs | `rock.py:556` `plates`: 20 or 56 small level plates on a square grid of points, with 2 cm between one height and the next; the break always runs along a line of the grid |
| Rock drawn out in lines like a map, `floor_c_lime` at 1360,60 | `rock.py:625`: the picture is laid from above only. A side 30 cm high in one 12 cm cell gets 12 cm of picture |
| The roof drops to each cap in 5 cm | `rock.py:27` `EDGE_CM` |
| The slab with a saw-cut edge, `play/walk-1` at 1000,270 | `rock.py:643` `step`, the face where a high roof meets a low one: 14 columns of 21 cm, and a lower edge that is one row of points with nothing behind it |
| Level rows of rock with black slots, `floor_o_drain` at 950,350 | `rock.py:186` `bedded`: six lips at the same six heights in every wall, each 1.6 cm high and up to 5.5 cm deep, from one end of the wall to the other |
| Rock pulled like taffy, `open_s_shale` at 1500,680 | `rock.py:141` `laid_over`: each row of points stretches its picture by its own amount, so the rows slide against each other |
| Stretched sides of fallen slabs, stones and lumps | `rock.py:695`: laid from above whatever way the slab lies; `litter.py:42`: the side is chosen for each corner, so one triangle can use two |
| Beam ends as a clean disc | `scan_import/timber.py:118` `shut` closes a scanned pole with a flat lid; `wood.py:169` `log` ends in one flat ring |
| Boards with saw-cut ends in the middle of a wall, `open_c_old_lime` at 1150,570 | `wood.py:221`: an end moves by at most 2.2 cm and only at the four corners of the board, so its edge is one straight line |
| The line on the floor at 960,555 | Mended in 11f63ae5, which is kit 32; the judge saw kit 31 |

## What was written

| Form | Now | Where |
| --- | --- | --- |
| Roof slabs | Shale has 9 slabs in a tile (was 20), coal 20 (was 56). Each lies askew by up to 5 degrees. The break between two is ragged and slants. The points inside a tile are moved off their straight lines. Near its limit a height bends over and is no longer cut. The slope down to a cap is 27 cm wide | `plates`, `jittered`, `roof` in `rock.py`; `settled` in `forms.py` |
| The line where two roofs meet | Rises and falls by up to 6 cm, the same for every piece, where it was ruled | `swell` in `rock.py` |
| Face between a high and a low roof | 30 columns; a lower edge that hangs 3 to 12 cm, in waves; behind it a side that runs up into the low roof, so it has thickness | `step` |
| Ledges | Three breaks in a wall, each leaning 4 to 7 degrees, never at one height in two walls; bands 0 to 1.5 or 4.5 to 7.5 cm back; in most bands the depth changes along the wall at a slanting line. The same lines at all three distances | `break_lines`, `broken` |
| The picture | See "Covered edges" for the limits of today; at kit 33 a picture could still be drawn out twice. Walls, upper walls, roofs, faces between roofs, heaps, falls, loose stones, and the rock behind boards | `relaid` in `forms.py` |
| Ends of caps | The last 9 cm thinner and cut askew. No triangle more. Posts are as they were | `hewn` in `wood.py` |
| Short logs: packing, cribs, poles | Ends chopped askew. No triangle more | `chopped` |
| Boards that end in sight | Torn into four teeth of 2.5 to 9 cm: the lagging, broken and rotten wall boards, short rails, planks on the ground, sawn beams. 18 triangles more an end, near level only | `torn_end` in `wood.py` |

**Edges between pieces:** roofs end on one shared line, and a wall ends flat on its plane at every distance.

### What GitHub ran

The job `kit` of `.github/workflows/art.yml`, on the branch `overnight/art-wood`. It now also fetches what people left (the axe, the saw, the tools) and the newer walls' pictures, takes the stains from `overnight/roads-floor`, and draws each judged place in Blender beside kit 32's meshes (`specs/mine/look/kit_views.json`).

| Run | Result |
| --- | --- |
| 52409849531, 52410963262, 52412093926 | Tests failed: roof flat near its limit, a board wall 4 triangles over, a board narrower than its own gap (an old fault) |
| 52413438098, 52413916239 | Tests pass, the kit is built, 59.55 MB; the drawing failed on surfaces of one colour and on the old rail |
| 52414533948 | All passed. Seen: a lip like saw teeth, a ruled line between roofs |
| 52423750779 | Lip ran straight for 49 cm, over the test's 45 |
| 52424228012 | All passed. Seen: breaks lit sharp look like painted ribbons; 60.61 MB |
| 52432897706 | All passed. Seen: a slit under a cap, from a shortened post |
| 52438907308, 52439171220 | A try to close the gap beside brick arches brought a straight edge of 52, then 64 cm. Taken out |
| **52439674637** | **All passed: 47 tests; 338 pieces, none over its triangles; no left-behind thing floats or stands too far out; kit 58.86 MB (kit 32: 58.99)** |

Pictures of the last run, before and now: `work/night-look/edges/4/`. Blender's light is not the game's: they show shape and picture, not tone.

**Better than kit 32:** no boxes under the roof (`e01`, `e02`), no level shelves (`e03`, `e06`), no ruled line between roofs (`e02`), no bare corners at the crushed road's roof (`04`).

**Still wrong, worst first:**

- `e09`, right wall: folds like hanging cloth where a break is seen from the side. Less stretched than before, still soft. Breaks there want chipped edges, which the triangles of a wall (all used) do not allow; stones laid along them would.
- `s02`: black gaps beside a low brick arch where a high roof meets it. Kit 32 has them too. The face needs to know which roof lies below it; today one face serves all.
- `e04`: the same face is pale shale in roads of coal, and reads as a plank from afar. Same remedy.
- `t01`: a point of rock comes through a lagging board near the floor. Kit 32 has another at that wall.
- `e06`: a dark square beside the first insulator, where the picture changes side at the end of a break.
- Roofs are a little soft, more like worn rock than broken slate.

**One limit was raised:** the near lagging from 1,000 to 1,500 triangles, for the torn ends. It is open in `notes/overnight-decisions.md`. How many it really uses was not read.

### Not in the kit: what others must change

| Fault | Cause | Change |
| --- | --- | --- |
| Wall numbers as flat cut-outs, broken into sticks in `cc_wall` at 1640,255 | `chalk_mark` in `crates/tickora-mine/src/look/dressing.rs:583` places flat meshes of `tools/meshkit/dressing.py:306` at the depth of the old mine's caps. The kit's caps are round and stand elsewhere, so part of each number is inside the wood and part in the air | Draw them as marks laid on the wood by the engine's stain system, which follows the round cap. The stain drawer can already draw digits and an arrow (`tools/stain_sheets/draw.py:170`); the sheet needs all ten digits and three arrows, at about half of today's 186,182,170, and `chalk_mark` must place a mark in place of a mesh. A curved mesh in the kit was not made: it would still need Rust, and still miss caps that differ in thickness and turn |
| Pale chips like leaves, `open_c_old_lime` at 1010,300 | Most likely the axe cuts, by their shape and place; not proved with `--pick`. Rule "axe cuts" in `specs/mine/look/marks/mine.marks.json:27` on `overnight/roads-floor`, opacity 0.8 to 1.0, colour 82,65,49 in `stains.json`. The wood under them was later darkened from about 110 to 45, the marks were not | Opacity 0.35 to 0.55 and colour 50,42,34, then look |
| Black holes at 935,840 and 1140,838 and the bar at 780,587 in `track_lit_road` | Not found | `mine_shot --pick` at the three places. The holes lie at the joint of two pieces of track |
| Leaning planks with square ends in `open_c_old_lime` | Not found which mesh; no kit piece has this shape | `--pick` at 480,250 |

## What still needs this computer

Only the pictures in the game and the time of a frame. The made kit is the artifact `kit-made` of run 52439674637 (kept 14 days); it also holds pictures of the old corner. Or make it here: no `work/quiet-computer.txt`, no `HITMAN3.exe` in `tasklist`, no `work/measuring.txt`, 10 GB free. One line at a time, in Git Bash.

```bash
W=C:/Projects/Tickora/work; P=C:/Projects/Tickora/.venv/Scripts/python.exe; K=$W/kit-made-33
cd $W/trees/look
cp -r $W/kit-made-32 $K
$P tools/mine_kit/mine_kit.py --root . --sources $W/models-in --surfaces $W/cc0 --stains $W/trees/through/assets/gen/stains --out $K --again --meshes-only
```

Then the game, with a `mine_shot` built from the joined look (`$W/drawn/mended/mine_shot.exe`, if it is still there); each line is a view of `work/rock/views.txt`:

```bash
N=$W/night-look/kit33; S=$W/drawn/mended/mine_shot.exe
for v in "floor_c_lime 13.0 2.0 0 -12 torch" "open_s_shale 6.0 20.1 300 -6 open" "floor_o_drain_open 13.0 8.4 90 -14 open" "floor_o_drain 13.0 8.4 90 -14 torch" "floor_f_drain 8.0 3.4 90 -14 lit" "open_c_old_lime 12.0 2.1 300 -6 open" "open_e_poles 10.0 6.9 250 -6 open" "open_k_fault 5.1 11.0 30 -6 open" "floor_k_stone 5.0 11.0 90 -12 torch" "track_lit_road 3.0 15.0 90 -14 lit"; do TICKORA_MINE_KIT=$K $S --out $N --size 1920x1080 $v; done
```

And `play/walk-1`, from the scenario `mine-look` as in `work/drawn/after2.sh`. Each beside its picture in `work/night-look/judge10`, then beside The Bunker. Last, the time, with nothing else running, kit 32 and kit 33 in turn, against 8.5 ms on this card: `mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`.

## Covered edges, kit 34

From the judgement of kit 33 (`work/night-look/judge11/judgement.md`, 5.5 of 10). Written without running anything: tests, sizes and pictures come from GitHub first.

### What the pictures showed, and the cause

| Fault, and where | Cause |
| --- | --- |
| Boxes with cut edges, 03 at 1480 to 1920, 04 at 0 to 350 | Not a wall of the kit. It is the alcove, `look_litter_alcove_a` and `_b`: the old mine's mesh of about 170 triangles for 3 m of wall, with its old picture. The game puts it in place of the wall. Blender's views never showed it, because they draw only `laid.json` |
| Drawn out rock at the same place, and the lower lip like rope | The same mesh. The test of stretching never looked at alcoves, nor at the stones and slabs of a weak roof |
| Drawn out rock on the kit's walls, 04 at 1700,400 and 15 at 1600,250 | The limit itself was loose: a face kept the wall's picture until it was drawn out 1.67 times, a patch of fewer than six faces until 2.0, and a loose stone could reach 1.73. The test allowed 2.01 |
| Flat slab, 15 at 560 to 1410, and stones like sliced cylinders, 15 at 1210,750 | `litter.py`: plates with a flat top and upright sides |
| Lower edge of the roof like cut paper, 09 at 550 to 1330 | `step` in `rock.py`: the edge is one row of points 10 cm apart |
| Black holes with hard edges, 16 | Shadow. The same wall in 03, from the same place, is whole. See below |

### The black holes in 16

`crates/tickora-mine/src/look/gallery.rs`, `tunnel`, on `overnight/mine-next`: every piece casts its shadow with `piece.mesh(kit.far())`, the coarsest mesh, whatever mesh is seen. The far wall has points 18 to 21 cm apart, the near one 8 to 10 cm. Where the near wall is hollow, the far wall stands some centimetres before it and shades it. This is read from the code and the two pictures; no picture was drawn without the shadow to prove it.

- **In the kit, done:** the far mesh of a wall lies behind the two nearer ones everywhere but in the last 21 cm at each end, where walls meet on one plane. Its paint is as before.
- **For the renderer, not done:** cast with the mesh that is seen for walls, tops of walls, alcoves and heaps nearer than 8 m, `piece.mesh(level)` in place of `piece.mesh(kit.far())`. Then ledges also cast their own shadow. The cost is about 2,000 triangles in place of 400 for each near wall and shadowed light; measure it on the GTX 1080. Floors and roofs cast no shadow, so the loose rock at the foot of a wall casts none.

### What was written

| Form | Now | Where |
| --- | --- | --- |
| Edge between two roofs | Broken lumps of 7 to 30 cm, at different depths, never more than 13 cm below the lower roof; gaps of up to 36 cm here and there. The edge behind them has weaker teeth | `lip` in `debris.py` |
| Foot of a wall, inner corners and corners of rock | One or two heaps to a wall: one large stone, then crumbs; bare between them. All within 33 cm of the wall. Part of the floor's mesh, in the floor's material, so no draw call more | `feet` in `debris.py` |
| Before what people left | A floor leaves a side bare when any tile that uses it has things left there, or is in `cleared` | `kept_bare` in `lay.py` |
| Alcoves | The kit's own wall with a hollow 1 m deep, 2.2 m wide and 1 m high pressed into it, with a ragged rim, and fallen rock before it | `alcove` in `rock.py`, `alcoves` in `kit.json` |
| Stones and slabs of a weak roof | Broken lumps in the place of plates | `stones`, `loose` in `litter.py` |
| Breaks in a wall | More ragged, the lip chipped by up to 2.5 cm. No triangle more | `broken` in `rock.py` |
| The picture | A face takes a picture of its own from 37 degrees, laid along the slope when it leans half way, from the side when it is steeper; small patches from 46. Never drawn out more than 1.48 times. Loose stones 1.23 | `relaid`, `wrapped` in `forms.py` |

**Limits raised:** floors 2,000 to 2,800 triangles near and 800 to 900 in the middle; roof steps 420 to 840 and 180 to 380. Far limits are as they were. The kit may pass 59 MB by 1 to 3 MB; this is an estimate.

## Corners, heap, rails and wood, kit 35

From the judgement of the mine with kit 34 (`work/night-look/judge12/judgement.md`, places 6 of 10), faults 2, 4 and 5. Written without running anything here. Kit 34 passed as run 52518332013: 53 tests, no piece over its triangles, 61.4 MB.

### What the pictures showed, and the cause

Pictures are those of `work/night-look/mine-next/all1/now/`.

| Fault, and where | Cause |
| --- | --- |
| Ruled upright line, 16 at 690,340 to 545 | Two walls of the kit in one plane: brick of tile 12,10 beside coal of tile 13,10. Every wall ends flat, and nothing covered the line. The map has 15 such places |
| Ruled corners, 03 at 1240,140 | Two flat ends meet at a right angle. Only corners that stand out had a post |
| Level lines across the same wall, 16 at y 345 and 440 | Most likely the scan itself: `wall_coal` holds six nearly straight level lines and pale raised veins. Read from the picture file, not proved |
| Seam, 17 at 370 to 500,405 | Most likely the place where the picture changes to one laid from the side, at the third break of the wall. A stain with a straight edge is the other candidate; `--pick` would tell |
| Lumps like torn paper, 03 at 700 to 1110,60 to 105 | `lip` in `debris.py`: up to 30 thin hulls of 7 to 10 points in pale shale, below a pale face, in a road of coal |
| Slabs hovering on a cone, 19 | The kit's own heap, `look_heap_b` at tile 3,8, not the old mesh. `heap` in `rock.py` set plates with flat tops and upright sides on the surface, turned without regard to its slope |
| Flat black rails, 13 and 14 | The kit's own `look_rail_wreck` at tile 3,8, neither the old mesh nor the wagon. Black most likely because the material `iron` is metal, and metal shows only what it mirrors. The ruled line: only the far end of the piece was faded into the ground |
| Printed grain, 02, 09, 17 | The picture was drawn out: 1 m of height against 0.4 to 0.5 m around a post. Soot streaks took up to 78 per cent of its light, and the brown layer was far more orange than the grey |

### What was written

| Form | Now | Where |
| --- | --- | --- |
| Corners and lines between walls | A new piece, `look_joint_in_*` and `look_joint_line_*`: a broken, rounded edge from floor to roof, in blocks, wider at its foot. It ends behind both walls, is painted like the end of the wall it belongs to, and is dark along its edges. In a corner of two walls of rock; in a line where the rock or its layers change. Brick beside brick and boards beside boards stay as they are | `joint` in `rock.py`, `joints_of` in `lay.py`, `joints` in `kit.json` |
| Where a picture changes side | Darkened like a crack, on walls, roofs, faces and heaps | `cracked` in `forms.py` |
| The scans of coal and shale | Their straight lines are bent, their pale veins darkened, and the relief of the coal is lower | `bend_pictures` in `mine_kit.py`, `bent` in `kit.json` |
| Edge between two roofs | At most nine lumps, as thick as they hang. They and the face are darker and half coal, half shale, because one face serves every roof | `lip`, `step` |
| Heap | Three low mounds, at most 75 cm high; five lumps of rock lying along the slope and sunk in it; about 30 separate stones. The great fall has the same slabs and stones | `mounds`, `sunk_slabs`, `strewn` |
| Rails, everywhere | Dirt banked to about half their height. Material `rail_iron`, which is no metal, with rust on the sides and a worn top broken by rust | `banked`, `rail_colours` in `track.py` |
| The torn track | Both ends go under the ground, rails and first sleeper too | `ground`, `sagging` |
| Wood | The same scale along and around a post, within a third. Streaks take at most 34 per cent of the light, the brown is greyer, cracks run along the grain in colour and relief, and dirt lies across it | `ALONG_M`, `island_tone` in `wood.py`, `splits` in `mine_kit.py` |

No limit on triangles was raised; the joints are new pieces with their own limit of 400, 130 and 40. They should add 1 to 1.5 MB, and the thinned lumps give part of it back. This is an estimate, and the kit was already 2 MB over the 59 wished for. Each joint is one draw call more, two or three in most views: **the time of a frame was not measured.**

### Not in the kit: what others must change

- **The table and the meshes go together.** `laid.json` names the new pieces. If the game takes it without the new `kit-made`, every tile with a joint is drawn in the old look. If it takes only the meshes, no joint is seen.
- **The baked light** of `overnight/mine-next` was baked with kit 34. The heap, the corners and the rails have moved a little: bake again after joining.
- **Painted strokes and the X**, 01 at 1565,240 and 05 at 1580,720, are stains, in `specs/mine/look/marks/mine.marks.json`: darker, and broken by the grain.
- **Many-sided log ends**, 12 at 550,80, are not mended.

## Rock as scanned, dark rails, chipped roof edge, kit 36

Kit 35 passed and was drawn in the game (`work/night-look/mine-next/all2/now/`). Corners and heap were better. Three things were not, and are changed here; where this section and the one before differ, this one holds.

| Fault in kit 35 | Cause | Now | Where |
| --- | --- | --- | --- |
| Rock swirls like melted wax, 09 and 19 | The scans of coal and shale were bent by up to 5 cm over waves of 30 cm | Nothing is bent. Shale is the scan as it was; in the coal only the pale veins are darker. The scan's level lines are therefore back, less pale | `without_veins` in `mine_kit.py`, `veins` in `kit.json` |
| Rails like birch twigs, 09 and 19 | The whole head was nearly white, broken by rust spots of 4 cm, and only 4 cm broad | Dark brown rust, a head 6 cm broad, one line 1.6 cm wide along it, dull, broken only where dirt lies | `HEAD`, `rail_colours` in `track.py` |
| Edge of the roof like cut paper, 09 at 560 to 1330,270 to 360 | Points 10 cm apart in smooth waves; and the bright part is the under side of the lower roof, seen past the edge | Points 7 cm apart, chipped every 7 to 14 cm. A dark under face reaches back 30 cm below the lower roof. What hangs from a roof near an open edge is in the shade | `chips`, `step`, `HANGING_DARK` in `rock.py` |
| Black triangle, 19 at 985,150 | Most likely one face of the wall lit by its own flat direction while its neighbours are lit smoothly, so the lamp misses it. Read from the code, not proved: a true hole would need `--pick` | Such a face turns only half way | `broken_flat` in `rock.py` |

No limit was raised. `laid.json` is the same as in kit 35.

## Quiet rock, a log over the roof edge, coal as a seam, kit 37

From `work/night-look/judge13/judgement.md` (5.5 of 10), faults 1, 3 and 5. This pass takes away. Written without running anything here. **The Bunker:** nearly flat walls with quiet surfaces; detail at broken corners and in a few cracks; a dark place has a cause.

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Rock like foil, 03, 09, 16, 19 | These walls and roofs are `look_seam`: the scans `dark_rock` and `dark_rock_02`, full of creases, normals 0.9 and 1.6. The good rock of 17 is `look_shale`: the scan `rock_face_03` (`kit_stone`). Which wall 07 shows was not found | `look_seam` takes `kit_stone` in three tones, normals 0.9 to 1.1. The good walls keep 1.6 | `materials` in `kit.json` |
| Folds in the shape | The relief of the same scans, and three breaks across every wall | The three coal walls have their relief smoothed over 14 cm and one break, where the coal ends and is cut back 2.5 to 4.5 cm. Other walls are as they were | `calm_cm`, `cut_back` in `rock.py` |
| Level seams, 16 at y 345 and 440 | Most likely straight lines in the scan `dark_rock`: the breaks of the mesh lean, these do not. Read from the pictures, not proved | That scan is no longer on these walls | as above |
| Roof hem like cloth, 09, 03 | One thin edge of rock in full view, with loose lumps under it | The edge ends at the lower roof, behind a round log 18 to 22 cm thick that goes into both walls. The lumps are gone | `bearer`, `step` in `rock.py` |
| Black clouds on rock, 03, 16 | Masks painted on the corners of the mesh, 8 to 10 cm apart, so always soft: soot 97 per cent dark at chest height where no lamp is, and coal mixed into the shale by noise, by wet streaks and by soot | Those are gone. Smoke under the roof, runs of water, damp and unevenness at half strength or less; damp stays near the floor. Coal ends within 2.5 cm | `Lived`, `seam_paint` |
| Black clouds on plaster, 12 | Soot by noise, up to 75 per cent, and dark damp | Soot 45 per cent with a sharp edge, damp half. The oiled brick of 10 is as it was | `soot`, `damp_shade` in `kit.json` |
| Dark patches on the floor, 03 at 900,900 | Mud of the wet road | Half as dark; no other floor changed | `wet_shade` of `drain` |
| One brown | Old wood was up to nine tenths brown; the pipe was orange | Old wood grey and darker at the foot; pipe dark brown with bare iron on its joints; coal and shale cooler | `STYLES` in `wood.py`, `rusty` in `litter.py` |
| Ruled ends, 13 and 19 | The ground of the torn track faded along straight lines; the heap was cut off at both sides | Ragged outline with 42 small stones over it; the heap runs out under the floor at its sides, half its stones lie at its foot | `scattered` in `track.py`, `mounds`, `strewn` in `rock.py` |

`laid.json` is not changed. No limit was raised. By count, a step between roofs has at most 560 triangles near (832 before), 132 and 34; the torn track has 336 more near and 112 more in the middle, none far. The other pieces keep their number, or nearly. A step now has two materials, so one draw call more each: not measured.

**Not in the kit:** the wagon's planks and the gate's orange iron are other files. Stains laid by the engine (`mine.marks.json`) are not on this branch and were not changed; a cloud that is still there may be one of them, and `mine_shot --pick` tells. The baked light must be baked again, because walls and roof steps changed.

## What people left, in every road, kit 38

Level pass 8, set dressing. From `work/night-look/judge13/judgement.md`, fault 5: many views have no trace of a person. **The Bunker:** small groups of litter, the rest of the floor empty.

**What was bare.** `python tools/mine_kit/lay.py --bare` names every tile from which nothing a person left is seen: three tiles ahead (9 m) and round the first corners. It counts what stands in `left` in `kit.json` and the things of the boarded road, and not the wreck, the generator, the game's three old shovels or its sacking. Before: 122 of 166 tiles, in 14 places: b, c, d, e, g, h, i, j, k, l, m, o, p, q, s and the machine room n were bare in whole or in part; a, f and r were not. Now: none.

**24 groups**, `look_things_used_*`, one or two to a place, at least two tiles from any other. Each is a line of three to six parts in `left.used` of `kit.json`; the first is the one clear thing.

| Place | Group |
| --- | --- |
| b, long haulage | sledge, rope, flask, plank; at the barricade a box, two planks, a cup |
| c, white gallery | bucket with a brush and spilled lime, a sack; further south a pole, a cup, a sack |
| d, props | two thin props, wedges, axe, chips |
| e, crushed gallery | broken log, sledge on the floor, wedges |
| g, cart loop | two spades and coal; a plank, a tipped can, rope; at the wreck a pick, a tipped bucket, coal |
| h, i | box, axe, can, wedges; box upside down, bottle, cup, sack; in the side road a log, saw, flask |
| j, k, l | burnt-out lantern, rope, sledge; pick, coal, flask, sack; a log to sit on, two bottles, flask, cloth; plank, can, sack |
| m, n | spade, bucket, coal, cup; two cans, a black rag, cup |
| o, the end wall of 03 and 16 | spade, bucket on a plank, rope |
| p, q, s | rope, lantern, wedges, axe; pick, log, flask; short spade, two sacks to kneel on, coal; sack, can, bottle; saw, log, wedges, sawdust |

Nothing here tells the story. All is within 35 cm of a wall and rests on the ground or touches what does; grid and collision are as they were. New forms: sack, rope coil, wedges, box, brush. The rest are the scans and tins the kit had.

**Cost.** All 24 near: about 13,000 triangles, at most 1,800 each, 600 in the middle. The shadow is thrown by sticks and drums, at most 52 triangles a group; sacks, chips, cups and bottles throw none or nearly none. Each group is two to four draw calls. **Frame time and the triangles of the heaviest view are not measured.**

**Checked here:** 76 tests pass, `mine_kit.py --measure --only look_things` finds none of 32 pieces over its limit, afloat, in a post or in the way, with the real scans. `tools/mine_kit/left_sheet.py` draws the groups in plain colours without Blender; seen: every thing reads but the sack, which may still look like a flat stone until its cloth is on it.

`laid.json` **is changed**: 24 pieces more, and other bare sides of floors. It goes into the game only with a kit made from this commit, or those tiles fall back to the old look. The baked light must be made again.

## Covered edges, wood with its grain, mixed groups, kit 39

Level pass 7, breaking repetition. From `work/night-look/judge14/judgement.md` (6 of 10), faults 1, 2 and 5. **The Bunker:** every corner is chipped, and where two things meet there is a post, a skirting or rubble; wood is grey, dark in its cracks and pale at its edges; things lie in mixed groups against walls.

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Knife-straight wall end, 03 at 435,300 | Where a road turns off, two walls end in one upright line. `lay.outer_corners` finds all of these on the map; nothing covered them but a post 19 cm away | Laid stones round every such edge with rock on a side, 2 to 7.5 cm proud, five loose ones at the foot. Brick corners keep their post | `outer_joints` in `lay.py`, `courses` in `rock.py` |
| Bent edge like cloth, 16 at 655,330 and 1200,330 | The cover of a corner was one smooth sheet with a wavy outline | The same laid stones, there and where one rock goes on as another. The sheet is gone | `Rock.joint` |
| Box corner, 03 at 1495,650; cut sheet, 13 at 1700,560 | Both are alcoves of the game, at 13,9 south and 4,7 east: read from the rule in `dressing.rs` | Two props and a log before the mouth of both alcove pieces | `mouth_timber` in `litter.py` |
| Straight pale patch, 17 at 380 to 790,405 | A break across the wall: its steep faces take their picture from another side | No wall has such breaks now. Shale, lime and fault stone are smoothed like the coal walls | `calm_cm` in `kit.json` |
| Stretched marks beside it, 17 at 1500,420 | Not stretched: at most 1.42 in the made mesh. Most likely the strong relief of the picture under grazing light | Relief 1.1 in place of 1.6 on all stone | `bumps` in `kit.json` |
| Teeth between coal and stone, 03 and 13 | The line wandered up to 8.5 cm, and the row of the mesh that carries it changed from column to column | Level within 2 cm, in pieces of 16 to 46 cm, on one row | `seam_line`, `cut_back` |
| Stone pale as sandstone | Tones | The planner's darker tones; fault stone, dense rock and the stone under lime follow by the same share | `kit.json` |
| Pale round patch, 17 at 255,30 | Most likely the stain `marks/broken`, lighter than the stone was | About half as light, thinner | `stains` in `kit.json` |
| Beams blurred beside posts | Not their size: 17 pixels a centimetre on both. Beams are sooted, and soot was the picture of bark with weak relief, which hid the grain | Soot and damp are the same wood, dark | `wood_black` in `kit.json` |
| Clean wood of one tone | Tones close together, no worn edges | Greyer; each board its own tone; black damp to 24 cm, gone at 48; pale broken line on the narrow edge faces of boards and squared wood | `toned`, `with_worn_edges` in `wood.py` |
| Many-sided log ends, 12 | 8 sides | 16 near the eye; faces that look up, unseen from the road, are left out | `packing` |
| Things in a row | One line of whole things | 03, 11 and 14: tool, broken board, fallen vessel and coal together at one place of the wall. The group of 11 stands at 3,2 now, before the can | `left.used` in `kit.json` |
| Empty tub, bare floor, 19 | | Up to 130 small coals on the ground north of the tub, under 3 cm. The tub itself is not in the kit | `spilled` in `track.py` |
| Striped, wavy rails | Rust in spots of 4 to 21 cm on a mesh with a point every 30 cm; the bend began at 40 per cent | Spots over 180 cm; straight to 62 per cent | `RUST_CM`, `TORN_FROM` in `track.py` |

**Groups and hollows.** `look_things_used_h_a` and `look_things_used_l_a` stood where the game digs an alcove. They are at 1,17 north and 7,15 south now. `left.hollows` in `kit.json` lists the 30 walls with an alcove, worked out once from the rule in `dressing.rs`; a test and `lay.py --check` refuse a group there. If that rule or the map changes, the list must be made again.

**Cost, by count.** All pieces laid: near 1,875,435 to 1,907,037 triangles, far (the form that casts the shadow) 262,608 to 263,636. The first commit alone fails one test on the tone of limed wood; the second mends it. The most any straight look down a road gains is about 3,800 near and middle together, by a rough count that ignores what is hidden. The alcoves are not in that count: each has about 300 more near, 48 more far. Limits raised: packing near 620 to 900, joints middle 130 to 170 and far 40 to 50. **Frame time, the heaviest view and the shadow maps are not measured**; the shadow maps have 3,764 triangles left, so look at that test first.

**Checked here:** 84 tests pass, of 13 new or changed ones 12 fail on kit 38, three of these only because what they ask did not exist there; the one on damp up to the knee passes on kit 38 too, and `mine_kit.py --measure` with the real scans finds no piece over its limit. Shapes were looked at in plain grey without pictures: nobody has seen the stone or the wood with its surface.

`laid.json` **is changed**. It goes into the game only with the kit made from this commit. The baked light must be made again.

**Rust must change, not done here:** the square orange post of 17 at 1740,650 is most likely the game's own brace, in `wood_brown` times `PROP_IN_THE_KIT` (0.85, 0.71, 0.5) in `crates/tickora-mine/src/look/events.rs`. `wood_brown` is darker and greyer now, but that factor still makes it orange: about 0.66, 0.64, 0.6 would not.

## Wood without its gloss, broken corners, calm walls, kit 40

Level pass 7. From `work/night-look/judge15/judgement.md` (5.5 of 10), faults 2, 3 and 5. **The Bunker:** a post stands where two walls meet, with rubble at its foot; the wood is dark with sharp grain; plaster falls low down and at corners, and large areas stay calm. This time the pieces were drawn in Blender with their real surfaces and one warm light at the lantern's place.

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Timber smooth and blurred, 01 at 945,650 | **Not** texture coordinates or sharpness: 14 to 17 pixels a centimetre on the square and the round post. The wood was so dark (light given back: 0.004 to 0.01) that the even gloss of every surface, about 0.015, was brighter than its picture. Light from the front showed the gloss, light from the side the relief: so the far round post looked good | `shine` 0.1 in place of 0.5 on the four wood surfaces, and the wood itself lighter to make up for it; relief 1.9. One change for every board, post and beam | `wood_*` in `kit.json`, `ORDER` in `mine_kit.py` |
| Plain ends | The end of a round or square log took one row of pixels, drawn out over the whole end | The end has a flat picture of its own | `lids` in `wood.py` |
| Corner like a column of boxes, 03, 13, 16 | The laid stones of kit 39 | Gone. In a corner: a post with rubble, or only rubble. Where one rock goes on as another: a post. Round the edge of a block of rock: the rock itself in chips of 3 to 34 cm, no level joint, past the ruled end of the wall | `joint`, `broken_edge`, `bitten`, `standing_post` in `rock.py` |
| Jigsaw lime, 02 | Holes over 40 per cent of the picture, 10 to 50 cm, and soft square patches of the mesh over them | Holes over 20 per cent, 24 to 60 cm, a calmer edge; the soft patches are gone; one bare band at the foot | `kit_lime_flaked` in `kit.json`, `LIME_*` in `rock.py` |
| Brick patches at one size, 12 | Lost plaster at any height | Large at the foot, few above the chest | `PLASTER_*` in `rock.py` |
| Red smears, 02 | Most likely the rule "rust below the pins of the cable": its colour, size and place fit | The rule is gone, and "ochre beside that water", most likely the orange in 03 | `mine.marks.json` |
| Small stains everywhere | Rules by the square metre | Half or a third as many, larger, low or from the roof: plaster, fresh rock, damp, lime, soot, drips, water edges; on timber water, soot, salt, nails, scuffs | `mine.marks.json` |

**The ruled squares of rock in 09** were not found in a mesh. In the picture their edges look like shadows of the post and the boards, which stand before the rock and are lit from the hand. That is a reading of the picture, not a test. If they were stones of kit 39, they are gone.

**Cost, by count**, all pieces laid, kit 39 to kit 40: near 1,907,037 to about 1,905,000 triangles; middle 703,617 to about 694,000; far, which casts the shadows, 263,647 to 245,536. Within three tiles of the densest place the far form falls by 8.5 per cent, within five by 8.4, and by 3 per cent where it falls least. From 238,230 that makes about 218,000 in the shadow maps, and 231,000 at worst. **This is a share, not a run of the test.** Most of it comes from the far walls: 13 by 13 squares in place of 14 by 14.

**Seen in Blender:** 01, 02, 03, 12, 13 and two close looks at corners (`j01` to `j21` in `kit_views.json`). `draw_mine.py` now knows `shine`. **Not seen:** stains, which Blender does not lay, and anything in the game. 132 tests pass here.

**The game must be built again for the rules of the stains, and the baked light made again**: the wood gives back more light than before.

**Not done here:** every other dark surface that leaves `shine` out should have the same fault in part, coal and soot first; not checked. The stone was left alone, as asked.

## Broad lime, shut logs, wires that end in a box, kit 42

Level pass 7. From `work/night-look/judge16/judgement.md` (places 6.5 of 10), faults 2 and 5, and the rails of fault 4. **The Bunker** (`steam-0`): plaster calm over broad areas, lost in one large piece low down and at a corner, with cracks that lead to it.

**State: written, not run.** The pictures of kit 41 were drawn in Blender at the angles of 02, 12, 13, 15, 16 and 19, and every mesh of kit 41 was measured. Then the computer was needed for something else: nothing of kit 42 was built, tested or seen here.

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Lime like a cow hide, 02 and 15 | The holes were in `kit_lime_flaked`, a picture that repeats every metre | That picture is gone. Each wall has one or two losses of its own that rise from the floor where posts stand (-100, 0, 100 cm), cut into the mesh, 1.3 cm deep, sharp in places and worn away in others, a dirty rim, cracks that lead to them. Lime gives back 0.55 of the light it did, which is about a quarter darker on the screen | `losses`, `lime_paint`, `parted`, `lip`, `cracks` in `rock.py` |
| Log ends in 12 open | **Not** the winding: the game draws both sides of every triangle (`cull_mode: None`), and no log of kit 41 is inside out. `packing` left out every face that looks up by more than 0.3, and a chopped end leans up by that much, so the ends themselves were left out | Every face stays | `packing` in `wood.py` |
| Other parts inside out | Nine closed parts in the boarded roofs, the road's things and two used groups | Turned when the piece is made; a test over the pieces | `faced_out` in `forms.py` |
| Flat slab under the roof in 15 | Most likely a stone of the weak roof, `look_litter_weak`: a hull of 30 points, up to a metre wide. It is not in the kit's own drawing of that place | Long edges cut in two, the surface bitten | `chipped` in `litter.py` |
| Seam across the end wall in 16 | The level edge of the coal at 124 cm | A log on two posts before it, in the group that stands there; the leaning pole is gone | `used_waling` in `left.py` |
| Wires that end in the air, 03 | A line ran to the edge of its wall whether or not another followed, each at a height of its own | One height; half a junction box at each end of a wall, so two walls make a whole one; the loose wire goes into the wall | `wall_line` in `road.py` |
| Rails striped | The picture of mud, whose dark lumps lie about 10 cm apart, lightened 2.6 times | A calm picture of rusty metal | `kit_iron`, `rail_iron` in `kit.json` |

**Not of the kit, so not mended:**

- The light wood in 13 at 140,530 and 14 at 240,450: by reading, a diagonal brace of the old mine, `dress_brace_*`. `dressing.rs` leaves braces out on bare rock but keeps them on boarded walls, in `wood_brown` with coordinates made for another picture. It is absent from the kit's own drawing of the place. To mend: `left_to_the_kit` true for a brace on every tile of the kit.
- The coal lumps in the wagon, 19 at 930,575: part of `near_wagon_wreck`, made by `tools/near_things`.

**Triangles, reckoned:** far forms the same number, so the shadow maps stay at 236,360. Near, a limed wall may grow from about 2,000 to 4,500 (limit 6,000), a high packing to 1,088, a weak roof to at most 3,800. `laid.json` is the same.

## Joined timber, buried feet, a worn track, kit 43

Level passes 6 and 7. From `work/night-look/judge17/judgement.md` (places 6.5 of 10), faults 2 and 5, and the track. **State: the kit's tests pass here; no picture of it is seen yet.**

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Post tops cut square, 01 and 09 | A post ended level 6 cm inside its beam, wider than the beam and longer than its hewn end, so a flat shelf stood out | The head rises a little beside the beam and falls away from it at 1.1 to 1 where there is no beam over it; one or two wedges under each beam | `fitted`, `sunk_and_notched`, `wedges_under` in `wood.py` |
| Post feet, 02 and 13 | The foot went 3 cm down, less than the floor's lowest places, and met it in a clean line. The thin stake in 02 is `look_lagging_patch_*`, cut off at the height of the floor | 10 cm deeper, stakes to 12 cm under; a collar of dirt with three stones round every post of a set | `collar` in `debris.py`, `feet` in `kit.json` |
| Rails with a painted stripe, 13 and 19 | Only the middle 1.6 cm of the head was worn, with a hard edge, and pale | Worn over the whole head, less and unevenly towards its edges, darker | `rail_run`, `rail_colours` in `track.py` |
| Track like a ladder, 13 | Sleepers of the torn track lay with their tops above the dirt | 1.4 cm deeper and tilted, so one end goes under; the bare patch is less trodden towards its edge | `wreck` under `rail` in `kit.json` |
| Black triangles, 19 at 905,995 | **Checked by projection:** at a view of 80 degrees a lump of `spilled` falls at 907,996. Flat sides turned from the lantern | Normals leaned upwards, a lighter coal | `lump`, `SPILL_PAINT` in `track.py` |
| Lime, 02 | | Half the light it gave back, reckoned as about a quarter darker on the screen; its picture every 75 cm in place of 100, more relief, less gloss | `lime_flaked`, `look_lime` |
| Plaster coarser than brick, 12 | The kit's own `look_brick_damp`: plaster laid once in 3 m, brick once in 2 m | Plaster once a metre, in both brick materials | `repeats` in `kit.json` |
| Roof edge like a cut wave, 09 | By reading: the face between two roofs, `look_roof_step`, much darker than the roof it meets | Its upper part takes the roof's own tone | `step` in `rock.py` |
| Coal bank with a hard edge, 11 | Black dirt against a clean wall | The foot of coal walls is dark with dust to about 50 cm | `foot_dust` |
| Dark triangles, 04 | The hollow of the alcove rose above the log before it | The hollow ends behind the log | `ALCOVE_TOP_CM` |
| Cable ends in the air, 03 | The broken edge of a block of rock stands up to 14 cm out and swallowed the box | Where such an edge stands, the cable ends in its box 122 cm from the middle. New pieces `look_line_start_*`, `stop`, `startstop` | `before_the_joints` in `lay.py`, `wall_line` |
| Puddles black, 15 | The limed road's floor did not mirror; only the wet roads did | `mirror` 1.0 there. The pass was measured at 0.2 ms on an RTX 3060 in the test tunnel; not measured in this road | `look_floor_lime` |

**Not the kit's:** the pale patch in 14 is, by reading, lantern light through a gap between posts. The puddles in 04 already mirror: what is black there is renderer work or the light.

**Triangles, counted:** the third form of every set and corner post gains none, so the shadow maps stay as they were. Near and middle, all sets within 18 m in every direction gain at most 8,812 (from 13,6). One more surface is drawn for each near set, for its collar.

## Kit 44

Flat seats, wood that does not repeat, real small parts, one sharpness. Level passes 6 and 7. From `work/night-look/judge18/judgement.md` (6 of 10), faults 1, 4 and 5. **The Bunker:** beams meet cleanly with worn edges (`steam-4`); plaster is plain, but its grain stays even and broken plaster has depth (`steam-0`).

**State: the kit was made on this computer and drawn with the game's own `mine_shot`, built for kit 43; the tests of the kit pass.** The baked light in those pictures is that of kit 43. What each fault was made of was found with `mine_shot --pick`.

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Jagged post tops, 09 | A round beam was pushed into a post, and the two curves cut each other | The beam has a flat seat, 2.6 cm deep, from the post to its end; the post ends in it, with an uneven rim and one chip | `Seat`, `seated`, `sunk_and_notched` in `wood.py` |
| Same knots on every post | The picture of wood began at the same place on every pole and came back every 70 cm with four dark cuts | Each piece has the picture at a place, a turn, a scale and a slant of its own; the four cuts are healed out of the picture | `grain_of_its_own` in `wood.py`, `healed` in `mine_kit.py` |
| Neighbouring corner posts alike | Drawn by chance from three | Two that share a side of a tile always differ | `quoins_of` in `lay.py` |
| Blunt pole ends, 06 | The poles of the boarded roof, 7 sides and a flat cut | 12 sides and a worn rim; also the logs on a cap | `log` in `wood.py`, `lagging` in `road.py` |
| Post that ends in a point, 13 | Not a post: the loose plank before the corner post, cut off at the floor | The plank is gone; the corner post has a collar of dirt. Its collar used to lie 115 cm away from it | `quoin`, `collar` |
| Two pieces pushed together, 17 | The thin prop of a bent cap touched its post | Its foot stands 28 cm from the post in place of 19 | `PROP_FOOT_CM` in `wood.py` |
| Plain cable box, ribbon wires, 02, 03, 09 | A block of one colour, a wire of 4 sides, both under an even gloss | A body, a lid with a raised plate, screws, a gland for each wire, rust; wires of 7 sides, thinner | `cable_box` in `road.py` |
| Flat rails, pancakes, 13 | The head was 6 cm wide and hid the web, there was no foot, and the torn track lay on a patch of ground of its own | Head 3.7, web 1.2, foot 6.4 cm, with chairs and spikes; the patch is gone and the track lies on the floor | `HEAD`, `small_iron`, `WRECK_*` in `track.py` |
| Blurred plaster, limewash and mud, 02, 12, 16, 18 | The scans are soft, and mud was laid once in 150 cm | Sand, pits and hairline cracks in both pictures and their relief; mud once a metre, plaster once in 75 cm, gloss 0.1 to 0.2 | `grit` in `kit.json`, `gritted` in `mine_kit.py` |
| Brick holes printed on, 12 | Two pictures faded into each other | Plaster is cut through in fewer, larger pieces, 1.9 cm deep, with a side, a dirty rim and a shadow | `plaster_losses`, `limed`, `lip` in `rock.py` |
| Puddles like stickers, 15 | Water and dry ground met within 10 cm on one level | A dark damp edge round them; 2.2 cm deep | `halo`, `wet_edge`, `hollow_cm` in `kit.json` |
| Sharp heap, 19 | Heaps rose in a straight line to the wall | Blunt on top | `HEAP_BLUNT` in `rock.py` |

**Cost, by the game's own test of the heaviest view:** 216,543 triangles of 250,000 (kit 43: 215,253), shadow maps 237,174 of 240,000 (237,222), 630 draws of 900 (631), 242 pieces with stains of 330 (239). No picture is new. The time of a frame is not measured.

**Limits of single pieces raised**, for the forms above: feet of a set near 420 to 850 and middle 150 to 480, cable near 640 to 1,350 and middle 420 to 480, logs on a cap 1,100 to 1,250, boarded roof 2,600 to 3,600, rail 2,600 to 2,900, brick walls 2,000 to 6,200 and middle 800 to 1,700.

**Still wrong:** the edge of a puddle is still crisp, for the renderer sets it within a narrow band of the picture's height (`POOL_EDGE`); the roof slabs in 15 and the dark block in 02 at 180,70 are `look_litter_weak`, not touched; the box in 03 sits half in bulging rock.

**Not the kit's:** the dark panel in 18 is `dress_coal_face`, in the old picture `coal`, and the timbers before it are `near_logs`; the splinters in 19 are `near_wagon_wreck`; the lamp shade was not looked into, it is another agent's.

## Kit 45

Even wood, plaster that breaks, props that hold. Level passes 6 and 7. From `work/night-look/judge19/judgement.md` (6 of 10), faults 2, 3 and 4. **The Bunker:** beams have fine sharp grain, paler worn edges and dirt at their joints (`steam-4`); plaster cracks, lifts and crumbles round a break (`steam-0`).

**State: the kit's 113 tests pass here. The pieces were made here and drawn face on by `wood_sheet.py`, with their real pictures and one light. Nobody has seen them in the game or in Blender.**

**Why timber looked smeared. Not the scale:** beams, posts and boards all have 13 to 19 pixels of wood picture a centimetre, along and across (`wood_sheet.py` prints it for every piece). Drawn with one plain paint the same beam is sharp from end to end. The clouds were **painted on the corners of the mesh**: brown, grey, soot and wet in waves of 13 to 70 cm, on corners 11 to 20 cm apart on beams and up to 68 cm on sawn posts, so each patch faded across whole triangles. A smaller part came from soft streaks which the kit drew into the picture of wood. Beams showed it most because soot had made them about four times darker than posts.

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Cloudy, soft wood, 01, 09, 12 | See above | Slow, weak changes only (7 per cent, 61 cm and more); dirt at the foot, under the beam, at the head of a post and where a beam lies on it. Beams give back about 1.6 times the light they did, posts 1.06 | `island_tone` in `wood.py` |
| Soft picture | Streaks, and broad light and dark patches of the scan | Streaks a third as strong, 65 per cent of the broad patches taken out, grain sharpened | `kit_wood` in `kit.json`, `calmed` in `mine_kit.py` |
| No worn edges on squared timber | Only edges under 1.4 cm wide were pale, those of a post are wider | Width follows the thickness of the timber | `with_worn_edges` |
| Black ends on the logs over a cap, 12 | Wood picture, blackened | Year rings from the sheet of small things, near the eye only | `ringed` in `wood.py` |
| Holes like stickers, 12 | One noise cut at one height gave the same slanted form again and again | Each wall has two or three pieces of unlike kind: one that rises from the floor, a narrow strip, a small chip. Plaster 2.6 cm thick with a slanting broken side, lifted up to 1.1 cm at the rim, cracks from the rim, crumbs on the ground. No holes in the upper walls | `plaster_*` in `rock.py` |
| Props in the air and black slab, 02; crossed boards, 17; flat roof slabs, 15 | **All one piece of this kit, `look_litter_weak`**, laid where a roof can fall. It copied the old mesh: a prop beside the beam, half a post in the air, one hull of stone over two metres wide, a slab that ended 20 cm under the roof | A cracked beam in two halves, blocks from it to the roof, one sound post, one broken post whose halves meet, a raking prop under the beam, wedges. Six separate slabs that go into the roof | `failing_set`, `hanging_slab` in `litter.py` |
| Mirrored puddles, 01 and 05 | **Also this kit, `look_floor_damp`**: both ruts filled where one noise was low | Each side has its own, as in the other roads | `unlike` in `kit.json` |
| Pale stick, 01 | By reading: the handle of the hammer in `look_road_things_a` | A third darker, more coal | `sledge` in `kit.json` |

**Not the kit's:** the blurred post behind the bell in 12 is the part `timber` of `near_landing`, which `tools/near_things/build.py` takes over from the old `lift_landing`. It is a box with 12 triangles in the old wood. The timber in 18 is `near_logs`.

**Cost, counted on every laid piece:** near 2,193,174 to 2,179,176 triangles, middle 776,759 to 770,937, far 245,508 as before; the far form of the weak roof 240 to 230. Seen from the worst tile in all directions with nothing hidden the laid pieces gain 1,019, and a weak roof 1,516 near. So the heaviest view is at most about 219,600 of 250,000, and the shadow maps do not grow. At most 14 more draws, for the ends of logs. **This is a reckoning, not the game's test.** No picture is new.

**Look first at:** `k01` to `k13` in `kit_views.json`. `draw_mine.py` lays the weak roofs now, which it never did. Doubts: beams too light; wood too clean now without clouds; slabs that hang low under the roofs at 242 to 260 cm, seen from below; crumbs that float where the ground is lower than reckoned. The baked light must be made again.

## Kit 47

Where surfaces meet, plaster without clouds, year rings. Level pass 7. From `work/night-look/judge20/judgement.md` (6.3 of 10), fault 4 and the kit's part of fault 3. **The Bunker** (`steam-0`): plaster is plain with an even grain, breaks with a thick crumbling edge, and rubble and dirt hide the joint of wall and floor.

**State: the kit's tests pass here. Every changed piece was made here and drawn at the judge's places by `place_sheet.py`, a new tool: the laid mine from any view, with the kit's pictures, relief and paint and one lantern, on the processor. It draws no shadows, stains, haze or baked light. Nobody has seen kit 47 in the game.**

| Fault | Cause | Now | Where |
| --- | --- | --- | --- |
| Brick ends in a wavy cut edge, 18; plaster, 12 | The floor rises 2 to 15 cm at the wall and nothing lay on the joint: the wave is the floor | A bank of dirt from 15 cm up the wall to 33 cm out, with small stones, half of them in the joint, and fallen bricks; the lowest 13 to 46 cm of the wall are dirty. All of it below 18 cm | `foot_of_wall` in `debris.py`, `foot` in `kit.json`, `WALL_FOOT_*` in `rock.py` |
| Foot of the post a pancake, 13 | The collar had 9 sides, a pale tone and a step of 8 cm | 13 uneven sides, four flat rows, half as light, dark at the post, six stones of 3 to 8 cm | `collar` in `debris.py` |
| Cloudy plaster, 02 and 12 | **The picture**: the kit itself laid warm and cold patches on it, over the scan's own brown and green ones. From three metres the grain is averaged away and only the clouds are left | Both taken out, coarser grain, smaller pits. The light it gives back is the same | `kit_lime` in `kit.json` |
| Holes like stickers, 12 | Plaster 2.6 cm thick, its broken side as dark as the dirt | 4 cm thick, a pale broken side, lit where it looks up and dark where it looks down; the bricks below the upper edge lie in its shadow | `lip`, `under_the_rim` in `rock.py` |
| Log ends are smooth blobs, 12 | The rings of the scan are too fine to be seen from two metres; what was seen were clouds of dirt the kit drew over them | Six broad rings and seven cracks drawn over the scan, no clouds, 40 per cent darker | `year_rings` in `things_sheet.py`, `END_TONE` in `wood.py` |
| Damp with a comb-like border, 04 | **A stain, not the wall**: `marks/damp`, cut out of photographs at a threshold and then made 1.6 times stronger, so grains of the wall became holes and its sides straight | The mark wanders aside, its border is soft, parts of it have dried | `wandered` in `stain_sheets.py`, `wander` in `stains.json` |
| Rope cross that floats, 13 | **It is chalk**: the cross of `marks/chalk`. The wear lay in bands across the strokes, which looked like a twisted rope | Thinner, and left only on the ridges of upright grain | `rubbed_off_wood` in `draw.py` |
| Wires end at a plate, 02 | The box had the tone of the wall | 14 by 15 cm, dark body, paler raised plate, worn bright rim | `cable_box` in `road.py` |
| Loose sheet in the roof, 09 | `look_roof_shale_press_0101_c`, found with `--pick`: a slab hung 8 cm below the edge of its own roof, and roughness faded out there | Nothing hangs more than 7 cm within 35 cm of an open edge; broken small there | `drawn_up`, `broken_small` in `rock.py` |
| Stick like plastic, 01 | The handle of the **pick** in `look_road_things_b`; kit 45 took it for the hammer | The handles of pick and hammer on the road carry the kit's grey wood | `handle_of_wood` in `road.py` |

**Not done, 06:** the beam edges are not doubled in the kit. Drawn from the same place they are single (`work/kit-47/06-beams-no-double-edge.jpg`). In the game a grey band of even width follows both sides of every beam on the rock behind it. By reading, that is the contact shadow of the renderer, which is not the kit's.

**The stain sheets came from an old branch:** both workflows fetched `assets/gen/stains` from `overnight/roads-floor` over those of the project. They now use the project's own.

**Cost, counted with `place_sheet.py --count`** on every laid piece within 18 m, in all directions, nothing hidden: at most 8,854 triangles and 19 parts more than kit 46 at any tile; the third form, which casts the shadows, gains none. So the heaviest view is at most 225,512 of 250,000, the shadow maps stay at 238,014 of 240,000, and there are at most about 673 draws of 900, if each part is drawn twice. **This is a reckoning, not the game's test.** No picture or material is new. Limits raised: `look_wall_brick_oiled` to 2,700 and 900, `look_line` near to 1,420.

**Look first at:** `q01` to `q12` in `kit_views.json`, then the game at 01, 02, 04, 09, 12, 13 and 18. Doubts: plaster and limewash now too plain and cold; the cross too faint; rubble of brick red at the cage. The baked light must be made again.

## Next step

**Kit 47 first:** the newest run of `art` on `overnight/art-wood`, job `kit`. Then bake the light and draw the places above.

What follows is of kit 45 and before.

**Kit 45 first:** the newest run of `art` on `overnight/art-wood`, job `kit`; the views `k01` to `k13`. Then bake the light and draw 01, 02, 05, 09, 12, 15 and 17.

What follows is of kit 44 and before.

**Kit 44 first:** the newest run of `art` on `overnight/art-wood`, job `kit`; the views `n01` to `n14`. Then bake the light again and draw all nineteen places: the wood, plaster and mud give back other light than before. Look at walls of brick from the side, and at mud from afar for a pattern that comes back each metre.

What follows is of kit 42 and before.

**Kit 42 first:** the newest run of `art` on `overnight/art-wood`, job `kit`. Its tests were written and not run: read them before the pictures. Most likely to fail: the number of triangles of a near limed wall, the stretch of the picture on it, and the share of the largest loss. Then draw the game at 02, 03, 12, 13, 15, 16 and look for: thin cracks of light along the cut edge of the lime, crack lines that hang before the wall, boxes that look like a pair every three metres, a log that goes through the leaning plank in 16.

What follows is of kit 40 and before.

**Kit 40 first:** the newest run of `art` on `overnight/art-wood`, job `kit`, made without drawings. Draw the game with it and look at:

- 01, 09, 12, 13, 17: grain sharp from the front too; wood not too light (`tone` of `wood_*`), and the game's own braces, which use `wood_brown` with a factor of their own.
- 03, 13, 16: posts in the corners. Doubt: a post may stand where the roof is higher than 2.4 m and end in the air.
- 02, 12: lime and plaster calm. Doubt: the holes of the lime are still of like size, for the picture repeats every metre.
- 03: the pale run on the end wall without its orange.
- The tests of the heaviest view and of the shadow maps.

What follows is of kit 39 and before.

**Kit 39 first:** run **52593756309** of `art`, job `kit`, made without drawings. Draw the game with it and look at:

- 03, 13, 16: stones at the corners. Doubt: they may look like a built pier or a zip. Then `STACK_OUT_CM` lower, `STACK_TALL_CM` wider.
- 03 and 13 right: props before the alcoves, and none of them in a post of a set.
- 17: no patch, no black marks; the wall may be too plain now.
- 01, 09, 12: beams as sharp as the posts; wood not too dark with the darker lantern (`tone` of `wood_grey`, `wood_black`).
- 11, 14, 19: the groups and the spilled coal; a coal in the tub's wheel would be wrong.
- The tests of the heaviest view and of the shadow maps.

What follows is of kit 38 and before.

**Kit 38 first:** read run **52580797484** of `art`, job `kit`. Kit 37 passed as run 52568265830. Look at `u01` to `u05`: a sack that reads as a stone gets a lower `size`; a thing too clean, `USED_SHADE` and `USED_TIN` in `left.py`. Then in the game 03, 14, 16 and 19, and the test of the heaviest view: if it is over, take parts out of the group named, never raise the limit. What follows is of kit 37.

Run **52567851354** of the workflow `art`, job `kit`, on `overnight/art-wood`: `gh run view 52567851354`. It was still running when this was written, so nothing of kit 37 is tested or seen. Kit 36 passed as run 52545217293.

- **If a test fails:** likely first are the new limits in `CalmWallsTest`, `LivedInRockTest` and `OldMaterialsTest`, which were reckoned and not run. Mend the form, or the number if the form is right in the pictures.
- **If it passes, look at** `e04`, `e09`, `e10` and `e11` (rock calm, coal one dark band with a sharp broken edge, not black), `s01` to `s04` and `e02` (log over the roof edge, its ends in the rock and not in the air), `e12` and `e13` (stones over the ends), `e03` (must be as good as before).
- **Then the game:** 03, 09, 12, 13, 16, 17 and 19 beside those of `all4/now`. Doubts: coal too dark in dark rooms (`seam_coal` tone), walls now too plain, a log under a brick arch.
- Then the time of a frame on this card with nothing else running, kit 34 and kit 37 in turn. Still open: a face between roofs for each kind of roof.
