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

**None of it has been run:** no test, no piece made, no picture. A game was being played on this computer. Every number below is what the code asks for, not a measurement.

| Form | Now | Where |
| --- | --- | --- |
| Roof slabs | Shale has 9 slabs in a tile (was 20), coal 20 (was 56). Each lies askew by up to 5 degrees. The break between two is ragged and slants at about 45 degrees. The points inside a tile are moved off their straight lines. Near its limit a height bends over and is no longer cut. The slope down to a cap is 27 cm wide | `plates`, `jittered`, `roof` in `rock.py`; `settled` in `forms.py` |
| Face between a high and a low roof | 30 columns; a lower edge that hangs 3 to 13 cm, notched; behind it a side that runs up into the low roof, so it has thickness | `step` |
| Ledges | Three breaks in a wall, each leaning 4 to 7 degrees, never at one height in two walls; bands 0 to 1.5 or 4.5 to 7.5 cm back; in most bands the depth changes along the wall at a slanting line, so a ledge seldom runs from end to end. The same lines at all three distances | `break_lines`, `broken` |
| The picture | A face turned more than 53 degrees from its surface gets the picture from its own side. By this rule no picture is drawn out more than 1.77 times. Walls, upper walls, roofs, faces between roofs, heaps, falls, loose stones, and the rock behind boards | `relaid` in `forms.py` |
| Ends of caps, heads of posts and props | The last 9 cm thinner and cut askew. No triangle more. Feet stay | `hewn` in `wood.py` |
| Short logs: packing, cribs, poles | Ends chopped askew. No triangle more | `chopped` |
| Boards that end in sight | Torn into four teeth of 2.5 to 9 cm: the lagging, broken and rotten wall boards, short rails, planks on the ground, sawn beams. 18 triangles more an end, near level only | `torn_end` in `wood.py` |

**Cost, by counting:** roofs and walls keep their triangles. The face between roofs has 360, 72 and 24 (was 84, 36, 12). The near lagging's limit went from 1,000 to 1,500. A picture laid from two sides splits the points along the break, so files grow; by how much is not known. The limit is about 59 MB.

**Edges between pieces:** roofs still end on the shared line, and a wall still ends flat on its plane at every distance.

### Not in the kit: what others must change

| Fault | Cause | Change |
| --- | --- | --- |
| Wall numbers as flat cut-outs, broken into sticks in `cc_wall` at 1640,255 | `chalk_mark` in `crates/tickora-mine/src/look/dressing.rs:583` places flat meshes of `tools/meshkit/dressing.py:306` at the depth of the old mine's caps. The kit's caps are round and stand elsewhere, so part of each number is inside the wood and part in the air | Draw them as marks laid on the wood by the engine's stain system, which follows the round cap. The stain drawer can already draw digits and an arrow (`tools/stain_sheets/draw.py:170`); the sheet needs all ten digits and three arrows, at about half of today's 186,182,170, and `chalk_mark` must place a mark in place of a mesh. A curved mesh in the kit was not made: it would still need Rust, and still miss caps that differ in thickness and turn |
| Pale chips like leaves, `open_c_old_lime` at 1010,300 | Most likely the axe cuts, by their shape and place; not proved with `--pick`. Rule "axe cuts" in `specs/mine/look/marks/mine.marks.json:27` on `overnight/roads-floor`, opacity 0.8 to 1.0, colour 82,65,49 in `stains.json`. The wood under them was later darkened from about 110 to 45, the marks were not | Opacity 0.35 to 0.55 and colour 50,42,34, then look |
| Black holes at 935,840 and 1140,838 and the bar at 780,587 in `track_lit_road` | Not found | `mine_shot --pick` at the three places. The holes lie at the joint of two pieces of track |
| Leaning planks with square ends in `open_c_old_lime` | Not found which mesh; no kit piece has this shape | `--pick` at 480,250 |

## When the computer is free

First: no `work/quiet-computer.txt`, no `HITMAN3.exe` in `tasklist`, no `work/measuring.txt`, 10 GB free. One line at a time, in Git Bash. Stop at the first that fails.

```bash
W=C:/Projects/Tickora/work; P=C:/Projects/Tickora/.venv/Scripts/python.exe; K=$W/kit-made-33
cd $W/trees/look
$P -m unittest tests.tools.test_mine_kit.BrokenEdgesTest tests.tools.test_mine_kit.WoodAndLitterTest
$P -m unittest tests.tools.test_mine_kit
$P tools/mine_kit/mine_kit.py --root . --sources $W/models-in --surfaces $W/cc0 --measure --only look_roof look_wall look_lagging look_set look_packing look_heap look_fall look_litter look_things look_road
cp -r $W/kit-made-32 $K
$P tools/mine_kit/mine_kit.py --root . --sources $W/models-in --surfaces $W/cc0 --stains $W/trees/through/assets/gen/stains --out $K --again --meshes-only
du -sb $K
```

`look_things` is in the list because the groups people left hang on and rest against walls that have moved.

Then the game, with a `mine_shot` built from the joined look (`$W/drawn/mended/mine_shot.exe`, if it is still there); each line is a view of `work/rock/views.txt`:

```bash
N=$W/night-look/kit33; S=$W/drawn/mended/mine_shot.exe
for v in "floor_c_lime 13.0 2.0 0 -12 torch" "open_s_shale 6.0 20.1 300 -6 open" "floor_o_drain_open 13.0 8.4 90 -14 open" "floor_o_drain 13.0 8.4 90 -14 torch" "floor_f_drain 8.0 3.4 90 -14 lit" "open_c_old_lime 12.0 2.1 300 -6 open" "open_e_poles 10.0 6.9 250 -6 open" "open_k_fault 5.1 11.0 30 -6 open" "floor_k_stone 5.0 11.0 90 -12 torch" "track_lit_road 3.0 15.0 90 -14 lit"; do TICKORA_MINE_KIT=$K $S --out $N --size 1920x1080 $v; done
```

And `play/walk-1`, from the scenario `mine-look` as in `work/drawn/after2.sh`. Each beside its picture in `work/night-look/judge10`, then beside The Bunker. Last, the time, with nothing else running, kit 32 and kit 33 in turn, against 8.5 ms on this card: `mine_walk_cost look 7.6 7.0 305 --frames 400 --hunter`.

**Look for:** the picture jumping where two sides meet; facets on rock seen flat on, which the judge liked (`WALL_CREASE_DEG` up, or 180 to smooth all); a dark gap above the face between two roofs; caps too short for their posts; things left behind that float.

## Next step

Run the first test line above and mend what fails. Then the rest in order.
