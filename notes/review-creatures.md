# Review of placed creatures (objects steps 14 and 15, at 713ea85)

One read-only reviewer. Faults 1 to 6 were reproduced with temporary tests, since deleted. Paths are in `crates/tickora-objects/src` unless given. Linux debug tests of the same code: 332 passed, 0 failed, 1 ignored.

| Fault | Where | What happens | State |
| --- | --- | --- | --- |
| 1 | `creature.rs:319`, `NODES_AHEAD` line 33 | A wide leaf sweeps further than the 10 steps looked ahead. From the hinge side the creature enters the sweep, steps out, forgets the door and repeats for ever. Leaf 300 wide at 120 degrees and 400 wide at 96 fail over 3,000 ticks; 250 and under pass | mended |
| 2 | `tickora-play/src/stalker.rs:173`, `nav.rs` `steps`; by reading also `creature.rs:454`, `step_aside`, gate changes | Each creature searches the whole grid every tick. Table below; the target of step 24 is 2 ms | mended |
| 3 | placed creatures | A creature within 30 cm of a shut door, or switched off in a doorway and on again after it shuts, can stay there for good, with no warning | mended |
| 4 | giving up exists only for doors | A loose crate in an opening without a door kept one patrol target for 10 minutes | mended |
| 5 | `stalker.rs:289`, older code | A locked door 90 to 160 cm high: it catches over the top. At 120 cm a lit player in view and out of reach freezes its patrol | open, Felipe's choice; nothing changed |
| 6 | door swinging inwards | A closet 120 or 150 cm deep traps it; 180 cm is fine | mended |

Eight creatures, open hall, release:

| Hall | Doors | Median | p99 |
| --- | --- | --- | --- |
| 20 m | 0 | 0.20 ms | 0.95 ms |
| 50 m | 0 | 2.2 ms | 4.9 ms |
| 96 m | 0 | 8.4 ms | 12.9 ms |
| 96 m | 50 | 13.3 ms | 24.2 ms |

Opening the 96 m level took 1.6 s, and 2.7 s with 50 doors.

Not checked: the edge of the world, two creatures wanting one door from opposite sides, long thin levels.

## How they are mended

Tests: `crates/tickora-objects/tests/stuck.rs`; each failed before its mend. The last one makes 24 rooms at random with doors 110 to 400 cm wide, turned both ways, and two of three openings blocked by crates.

| Fault | Cause | Mend |
| --- | --- | --- |
| 1 | The door was looked for only 10 points ahead, and the leaf reached further | As soon as the way touches the sweep of a door, the whole way is searched for it. The creature walks up to the leaf without cutting across its sweep |
| 2 | The whole grid was searched up to three times a creature and tick | Distances are kept for each goal, found only as far as asked, and shared by all creatures. Which points are joined is worked out once for each set of shut doors. The ways found are the same, so nothing of it is hashed or saved |
| 3 | A body that touches a leaf cannot move in any direction | It walks to the nearest free point on its own side of the leaf, through the leaf it touches only. The same for a crate that lies on it. A level where no such point exists warns, naming the creature |
| 4 | Only doors counted as being held up | Anything in its way counts. After `gives_up_after` it leaves those points alone, takes another way or goes elsewhere, and forgets them after 10 seconds, once it has arrived somewhere. Before, it remembered one door, so two blocked ways kept it for good though a third was free |
| 6 | No point in the closet is outside the sweep, so the leaf waits for the creature for ever | It breaks the door, as in Amnesia, in `holds_for`. The level warns, naming the door |

Found on the way: beside the edge of a wide opening a creature could walk to and fro for good, because it chose another far point at each step. After 180 cm of walking without leaving a circle of 60 cm it now goes from point to point for 4 m. The hunter of the starter uses the same `step_towards` in `way.rs` and was left as it is, so its hashes stay.

## Cost, before and after

`cargo run --release -p tickora-objects --example placed_creature_cost`, about 45 s before and 15 s after, on the Ryzen 5 5500. Eight creatures, 1,000 ticks: 700 of prowling, 300 of all eight following a noise that moves a point every 10 ticks. The level ends in the same state hash before and after, in all six halls measured both times.

| Hall | Doors | Median before | p99 before | Median after | p99 after | Worst after |
| --- | --- | --- | --- | --- | --- | --- |
| 20 m | 0 | 0.83 ms | 1.70 ms | 0.21 ms | 0.30 ms | 0.34 ms |
| 20 m | 50 | 0.82 ms | 1.87 ms | 0.28 ms | 0.53 ms | 0.59 ms |
| 50 m | 0 | 3.08 ms | 6.71 ms | 0.29 ms | 0.34 ms | 0.65 ms |
| 50 m | 50 | 3.04 ms | 5.37 ms | 0.34 ms | 0.42 ms | 0.54 ms |
| 96 m | 0 | 15.01 ms | 26.51 ms | 0.29 ms | 0.54 ms | 1.64 ms |
| 96 m | 50 | 11.34 ms | 19.01 ms | 0.39 ms | 0.60 ms | 2.09 ms |
| 96 m | 50, one locked or unlocked every second | not measured | not measured | 0.39 ms | 2.17 ms | 3.78 ms |

Locking a door on the 96 m hall costs up to 4 ms in that one tick, because the joined points and the distances are worked out again. Opening the level is not faster: 1.5 s, and 2.4 s with 50 doors.

How others do it: HPL2 runs A* once, when an enemy gets a new goal, over nodes joined to at most six others within 5 m, keeps the list and saves it (`AStar.cpp`, `LuxEnemyPathfinder.cpp`); a stuck counter of 2 seconds ends the path. Detour (C++, `findPath`) and the `pathfinding` crate (Rust, `astar`, `bfs`) also find one way for one walker. We search from the goal and keep the distances, because eight creatures often share a goal, every step asks again, and ties fall as before, so no way that a creature takes has changed.
