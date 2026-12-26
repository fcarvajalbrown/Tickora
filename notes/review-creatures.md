# Review of placed creatures (objects steps 14 and 15, at 713ea85)

One read-only reviewer. Faults 1 to 6 were reproduced with temporary tests, since deleted. Paths are in `crates/tickora-objects/src` unless given. Linux debug tests of the same code: 332 passed, 0 failed, 1 ignored.

| Fault | Where | What happens | State |
| --- | --- | --- | --- |
| 1 | `creature.rs:319`, `NODES_AHEAD` line 33 | A wide leaf sweeps further than the 10 steps looked ahead. From the hinge side the creature enters the sweep, steps out, forgets the door and repeats for ever. Leaf 300 wide at 120 degrees and 400 wide at 96 fail over 3,000 ticks; 250 and under pass | open |
| 2 | `tickora-play/src/stalker.rs:173`, `nav.rs` `steps`; by reading also `creature.rs:454`, `step_aside`, gate changes | Each creature searches the whole grid every tick. Table below; the target of step 24 is 2 ms | open |
| 3 | placed creatures | A creature within 30 cm of a shut door, or switched off in a doorway and on again after it shuts, can stay there for good, with no warning | open |
| 4 | giving up exists only for doors | A loose crate in an opening without a door kept one patrol target for 10 minutes | open |
| 5 | `stalker.rs:289`, older code | A locked door 90 to 160 cm high: it catches over the top. At 120 cm a lit player in view and out of reach freezes its patrol | Felipe's choice |
| 6 | door swinging inwards | A closet 120 or 150 cm deep traps it; 180 cm is fine | open |

Eight creatures, open hall, release:

| Hall | Doors | Median | p99 |
| --- | --- | --- | --- |
| 20 m | 0 | 0.20 ms | 0.95 ms |
| 50 m | 0 | 2.2 ms | 4.9 ms |
| 96 m | 0 | 8.4 ms | 12.9 ms |
| 96 m | 50 | 13.3 ms | 24.2 ms |

Opening the 96 m level took 1.6 s, and 2.7 s with 50 doors.

Not checked: the edge of the world, two creatures wanting one door from opposite sides, long thin levels.
