# Hiding spots, no-go areas and path nodes

Serves rows 26, 27 and 37 of `docs/research/what-1.0-still-needs.md`. Every setting is listed in `objects.md`.

## Short answer

- Three new kinds: `hiding_spot`, `no_go_area`, `path_node`.
- A creature that did not see the player hide does not know where he is. One that saw him comes and pulls him out.
- A creature's middle never enters a no-go area, not even while it hunts.
- Path nodes are goals on the ways the engine finds by itself, not a second net of ways.

## What Frictional does

- **Hiding (The Bunker):** an area in which the crouched player is not seen; it may name a piece of furniture. *Taken, with Use instead of a crouch, which the starter lacks.*
- **Hid while seen (The Bunker):** detected now, or in sight within the last 3 seconds: his place stays known while he hides. *Taken; the 3 seconds are `seen_within`.*
- **Pulled out (The Bunker):** within about 1.5 m of the spot it kills him, or breaks the furniture first. *Taken: found is caught. Nothing breaks yet.*
- **Search (The Bunker):** hiding areas are places of interest beside doors and random points; up to 6 are visited. *Taken as a chance for each spot, `looked_into`.*
- **Light (The Bunker):** his light on the creature within 5 m reveals him. *His lamp is seen as anywhere else.*
- **Keeping creatures out (HPL3):** `AgentRepel` sends one that enters to an exit point. *Ours plan round the box; one inside walks out.*
- **Path nodes (HPL2 and HPL3):** bare points; in HPL2 a script gives a creature its round, with a wait at each. *Settings do it here.*

HPL2 has neither hiding spots nor no-go areas. Unreal was not needed.

## No-go area

- Works like a shut door on the points a creature walks on: those inside and within 40 cm are closed. A step that would still end inside is not taken.
- `lets_in` names one creature that may enter. Switching on and off is the one of every working kind.
- A player inside is not reached, and more than 2 m from where a creature may stand it takes no notice of him, as behind a locked door. A creature at the edge still catches him within its reach, so make the box larger than that.
- A creature inside when it is switched on walks out and does nothing else meanwhile.
- **Warnings:** a creature that cannot leave; one left with nowhere to walk; a box that cuts off every way from a creature to the player's start, unless the start is inside it. The game tells the editor, which lists them.

## Hiding spot

- **In and out.** His feet stay where he stood; only the camera goes in, in 0.4 seconds, and until then he is still seen. So nothing solid can hold him, and a save always has a safe place for him. *Use* brings him out, and so does walking, once he has let go of the keys he came with.
- **What a creature knows.** That he is there, if it hunted and saw him within `seen_within`, if it hears him inside, or if his lamp shines and it could see the front of the spot. Then it walks there and has him.
- **What it does not know.** Otherwise it neither sees nor catches him. It goes to where it last sensed him and searches. When a hunt ends it throws its own dice for each spot within `looked_into_within`, nearest first; the first that wins is looked into, whether he is inside or not.
- **Never safe for ever:** `breath`, heard from 72 cm; the lamp; and `looked_into`, 25%. For the strict rule of the check set `looked_into` and `breath` to 0.
- **Saving** goes on as the rules of the game say. An exact save finds him hidden; one kept through an update puts him in front of the spot (ADR 0029).

## Path nodes

- A node has `next` (empty goes back to the first) and `waits`. A creature has `path`, its first node, and `keeps_to_path`: 100 is a round, 50 a preference.
- Doors and no-go areas count on the way. A node that is off or out of reach is passed over.
- Only walking around uses the path. After a noise, a hunt or a search it goes on to the node it was going to.
- A node no creature can reach is a warning.

## State

- While he hides: the spot, the ticks, how far in he is, whether he comes out.
- On each creature, only in levels with a hiding spot: what it knows of him and where it goes to look.
- On each creature, only in levels with a path node: the node it goes to.
- On or off, as every working kind, kept through an update.

Levels without these kinds keep their hashes: nothing is registered, hashed or drawn from the dice.

## The check

- `crates/tickora-objects/tests/hiding.rs`: a creature hunts past a no-go area and never enters; it does not find a player it did not see hide, and does find one it saw.
- `templates/starter/tests/hiding_room.rs` and `scenarios/hiding_room.json` play the same in a level.
