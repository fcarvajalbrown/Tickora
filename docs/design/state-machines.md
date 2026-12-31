# State machines: which animation plays, drawn as a graph

Item 35 of [what-1.0-still-needs.md](../research/what-1.0-still-needs.md). A creature or an animated mesh names a graph in its setting `state_machine`, and the graph chooses its animations: it stands, walks and runs, each going over into the next in a time of its own. Same file, panel, undo and tools as [graphs.md](graphs.md).

## What a maker does

1. In the Graph panel, make a function and take **Play an Animation** from the list of boxes. That box is a state.
2. Drag from the state to a question: *This object: Speed?*, *Is Hunting?*, *Animation Ended?*, or *Check Something Remembered* for a value of the level.
3. Drag from *yes* or *no* to the next state, with a **Blend Into the Next State** box between when the change should take time.
4. Write the name of the function in the object's *State Machine*.

`--start state_room` in the starter shows it: stand still, and the creature walks its round, turns, sees you under the lamp and runs.

## How it runs

- Any function with a *play* box is a state machine. The wire from *Start* leads to the first state.
- Once in each tick, after the creatures moved, the questions behind the state that plays are followed. A path that ends at a state goes there. A path that ends nowhere changes nothing. One change in a tick at most.
- The questions are asked in the order of the wires, so the first *yes* wins.
- Up to four animations are mixed at once.
- A *play* box has: the animation, *repeats*, speed in percent, and *in step*, which moves the animation by the steps of the creature and not by time. Walk and run then keep the same foot in front, and feet do not slide. HPL2 does the same between walk and run (`abSyncWithPrevFrame`).
- Speed is the mean of the last 8 ticks, so that a creature that stops for one tick does not twitch.
- The animated mesh's own three animations go on below a machine: their events come, and *Is Playing 2?* can be a question. Only what is seen comes from the machine.

## What it is not part of

**The state is neither hashed nor saved.** It only chooses the look: no rule reads it. The questions *speed* and *animation ended* are known only inside a machine, because a script that read them would bring an unhashed value into the rules. So a level gives the same hash with a machine and without, and recorded games keep theirs. The setting is left out of the print of a level, so old saves load exactly.

What it costs: after loading, the machine starts at *Start* and goes at once, without a blend, as far as the questions lead. A state that was reached through *animation ended* is not found again. The first picture after loading, before a tick has run, takes the speed as 0.

## The file

Two new kinds of box in the format `tickora-graph 0`. Nothing else changed.

```json
"play-walk": {"by_steps": true, "loop": true, "play": "walk", "speed": 100},
"blend-run": {"blend": 0.3}
```

`loop`, `speed` and `by_steps` may be left out: true, 100 and false. An older version keeps these boxes, warns, and does not run them.

## Where the ideas come from

| | HPL2 (`LuxEnemyMover.cpp`, `LuxEnemy.cpp`) | Unreal | Here |
| --- | --- | --- | --- |
| States | Stopped, walking, running, backward, written in C++ | Drawn, any number | Drawn, any number |
| Change | By speed, with two limits, one up and one down | A rule on each arrow | Questions on the way |
| Blend | 0.7 s to stopped, 0.5 s to walk and run, 0.4 s backward, 0.3 s for most others | On each arrow | A box on the way |
| End of an animation | The message `AnimationOver` | A switch on the arrow | A question |
| First state | Stopped | The entry | The wire from *Start* |

HPL2 has no file for this: a new creature needs new code. Why not a crate: `bevy_animation_graph` needs Bevy, and `animgraph` 0.1.0 calls itself early development without documentation.

## Where it is

| Piece | File |
| --- | --- |
| Boxes in the file | `crates/tickora-project/src/graph.rs` |
| Following the questions | `crates/tickora-script/src/machine.rs` |
| Mistakes before play | `graph_uses.rs`, `check.rs` of the same crate |
| Time, blends, speed | `crates/tickora-objects/src/acting.rs` |
| Boxes in the panel | `graph_menu.rs`, `graph_edits.rs`, `graph_fields.rs`, `graph_view.rs` of `tickora-editor` |
| The walker | `tools/creatures/walker.py` |

## Not built

- A state inside a state, a condition that holds from every state, two machines on one body, and events from a state.
- A list of machines, and of the model's animations, in place of typed names. A wrong name is told: a machine before play, an animation when the game begins.
- An agent cannot ask which state plays; it reads and writes the graph with the script tools.
- In the panel, a wire back to an earlier state runs behind the boxes between, and a state that was just left glows for half a second beside the new one.
- The cost of a tick with machines was not measured, nor anything on a GTX 1080.

Choices for Felipe are in `notes/overnight-decisions.md`, "State machines drawn as a graph".
