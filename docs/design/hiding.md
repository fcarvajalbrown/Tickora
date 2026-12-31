# Hiding spots, no-go areas and path nodes

Serves rows 26, 27 and 37 of `docs/research/what-1.0-still-needs.md`. The settings are listed in `objects.md`.

## Short answer

- Three new kinds, placed and edited like the others: `hiding_spot`, `no_go_area`, `path_node`.
- A creature that did not see the player hide does not know where he is. One that saw him comes and pulls him out.
- A creature's middle never enters a no-go area, not even while it hunts.
- Path nodes are goals on the ways the engine finds by itself, not a second net of ways.

## What Frictional does

| Part | The Bunker (HPL3) | Taken |
| --- | --- | --- |
| Hiding | An area: inside it, crouched, the creature does not see him. It may name a piece of furniture | The area. Tickora's starter has no crouch, so *Use* hides him |
| Hid while seen | Detected now, or in sight within the last 3 seconds: his place stays known for as long as he hides | Yes, with the 3 seconds as a setting, `seen_within` |
| Pulled out | Within about 1.5 m of the area it kills him, or breaks the furniture first | It pulls him out; its own `catches_at` then decides |
| Search | Hiding places are places of interest of a search, among doors and random points; up to 6 are visited | A chance for each spot, `looked_into` |
| Light | A light that hits it from a hidden player within 5 m reveals him | His lamp is seen as anywhere else |
| Keeping creatures out | `AgentRepel`: sends a creature that enters to an exit point | A creature plans round the box and never enters. One inside walks to the nearest place outside |
| Path nodes | Points without settings; a script gives a creature its round, with a wait at each | `next` and `waits` on the node; the creature names its first node |

HPL2 has path nodes and rounds, and neither of the other two. Unreal was not needed.

## No-go area

- `size`, `lets_in` (one creature that may enter), and `switch_on` and `switch_off` as every working kind.
- It works like a shut door on the points a creature walks on: the points inside, and those within 40 cm, are closed. A straight step that would still end inside is not taken.
- A player inside is not reached. A creature at the edge still catches him from there if he stands within its reach, so make the box larger than that.
- A creature inside when it is switched on walks out and does nothing else meanwhile.
- **Warnings:** a creature that cannot leave the box; a creature left with nowhere to walk; a box, away from the player's start, that cuts off every way from a creature to that start. They stand in the editor's list, because the game tells the editor what is wrong with a level.

## Hiding spot

| Setting | Default | What it does |
| --- | --- | --- |
| `size` | 80, 80, 200 | The place itself. Its arrow points to where he looks out |
| `eyes` | 0, 0, 60 | The camera, from the middle of the box: ahead, aside, up |
| `looks_around`, `looks_up` | 60, 30 | How far he may turn to each side, and up and down |
| `lets_out` | 30 | How much of his noise gets out, in percent |
| `breath` | 4 | How loud his breath is outside, every 3 seconds |
| `looked_into` | 25 | The chance that a creature which lost him looks into this spot |
| `looked_into_within` | 800 | Only spots this near to where it lost him |
| `seen_within` | 3 | A creature that hunted and saw him this short a time before knows he is there |

- **In and out.** His feet stay where he stood; only the camera goes in, in 0.4 seconds. During that time he is still seen. So nothing solid can hold him, and a save or an update always has a safe place for him. *Use* takes him out, and so does walking, once he has let go of the keys he came with.
- **What a creature knows.** It knows he is in there if it hunted and saw him within `seen_within`, if it hears him there, or if his lamp shines and it could see the front of the spot. Then it walks to the front and pulls him out.
- **What it does not know.** Otherwise it neither sees nor catches him. It goes to where it last sensed him and searches, as always. When a hunt ends it throws its own dice once for each spot nearby, nearest first; the first that wins is walked to and looked into, whether he is inside or not.
- **Never safe for ever:** the breath, the lamp, and `looked_into`. A maker who wants the strict rule of the check sets `looked_into` and `breath` to 0.
- **Events:** `entered`, `left`, `looked_into`, `pulled_out`. **Action:** `let_out`. **Reading:** `is_occupied`.
- **Saving** goes on as the rules of the game say. An exact save finds him hidden. A save kept through an update puts him in front of the spot (ADR 0029).

## Path nodes

- A node has `next` (the node after it; empty goes back to the first) and `waits`.
- A creature has `path` (its first node) and `keeps_to_path`, the chance in percent that its next walk is to the path and not to a place of its own choice: 100 is a round, 50 a preference.
- The ways between nodes are the ones the engine finds, so doors and no-go areas count. A node that is off or out of reach is passed over.
- Only walking around uses the path. A noise, a hunt and a search come first; afterwards it goes on to the node it was going to.
- A node no creature can reach is a warning.

## State

| What | Where | When there |
| --- | --- | --- |
| Which spot he is in, ticks inside, whether he leaves | the objects of the level | while he hides |
| What a creature knows of him and where it goes to look | a component of the creature | levels with a hiding spot |
| The node it goes to | a component of the creature | levels with a path node |
| On or off | as every working kind; kept through an update | always |

Levels without these kinds keep their hashes: nothing is registered, hashed or drawn from the dice.

## The check

- `crates/tickora-objects/tests/hiding.rs`: a creature hunts past a no-go area and never enters; it does not find a player it did not see hide; it does find one it saw.
- `templates/starter/levels/hiding_room.level.json` with `scenarios/hiding_room.json`: a round of path nodes, a niche to hide in and a passage no creature enters.
