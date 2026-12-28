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

