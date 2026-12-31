# Things that break

Serves row 36 of `docs/research/what-1.0-still-needs.md`. Every setting is listed in `objects.md`, "Loose thing".

## Short answer

- A `loose_thing` with `breaks` breaks by a hard blow, by a creature that it stands in the way of, or by the action `smash`.
- It leaves nothing, a broken model, or loose pieces, and may lay an item on the floor.
- With `fixed` it stays put until it breaks: a board across a doorway.
- What is left stops nobody.

## What Frictional does

HPL2 is read from `LuxProp_Object.cpp`, the numbers of single props from Amnesia's `.ent` files in a fan pack on GitHub (`TechOFreak/Amnesia-Rebirth-ATDD-Asset-Pack`).

| HPL2 | Here |
| --- | --- |
| `BreakMinEnergy` against the sum of weight times speed towards the blow, over both bodies that move. | The same sum, as `breaks_at`: the speed of the contact, shared out by how fast each body was before |
| A wine bottle of 2 kg stands 10, an ink pot of 0.5 kg stands 1, a wooden box of 10 kg stands 35 | The default is 10, and the help names the three |
| `BreakImpulse` 3: the pieces fly apart at 3 m/s, on top of the speed the prop had | `pieces_fly`, 300 cm a second, the same |
| The broken box is six pieces that fade after `LifeLength`, 3 seconds | Six pieces. They lie still after `moves_for` and stay |
| `BreakSound`, the callback `Break`, a contained item | `break_sound`, the event `broken`, `contains` |

In The Bunker a wooden door breaks when a concrete block is thrown at it [twice](https://primagames.com/tips/how-to-break-open-wooden-doors-and-padlocks-in-amnesia-the-bunker), loudly, and an [empty bottle](https://amnesia.fandom.com/wiki/Empty_bottle) draws the Beast. Its numbers were not found.

## Why this way

- **Not a kind of its own:** a maker ticks one box more on a loose thing.
- **Pieces made in advance, not cut by the engine.** Unreal and HPL2 swap the whole thing for them too.
- **Written here.** It is one rule and one filter in the solver we have; no library works on its whole numbers.

## Rules

1. A blow counts when it is harder than `breaks_at`. 0 is never by a blow. A bottle of 2 kg that is thrown makes 24, one that falls from a table 8.
2. The noise is `break_loudness`, a share of how far a creature hears.
3. A creature breaks a thing with `creature_breaks` that stands between it and the next point of its way. It strikes once a second, loudly, for `holds_for` in all.
4. `smash` on a thing that is broken, or does not break, does nothing and says so in the trace. A thing that is switched off does not break.
5. A piece meets walls, floors and loose things, never another piece, a door that hangs, a player, a creature, sight or sound.
6. After `moves_for` a piece lies still for good as soon as it is slow. One that still falls 5 seconds later is taken away.
7. A level keeps 64 loose pieces. The oldest go first. Broken models do not count, for there is at most one for each thing.
8. A piece that lies still costs no physics, and stays when what is under it goes away.
9. The item lies on the floor under the thing. When 256 items lie there already, the thing does not break, so nothing is lost.
10. Where the pieces go comes from the thing's id and speed, not from the level's dice.

## State

- What is broken, in order, with its pieces and their places; and how long a creature has struck a thing. Hashed and saved only when there is some, so older levels keep their hashes and their saves.
- A broken thing loses its component `loose_thing`, so an agent sees that it is gone.
- Through an update (ADR 0029) a broken thing stays broken, its pieces lie where they lay, and the item too.

## The check

- `crates/tickora-objects/tests/breaking.rs`: a thrown bottle breaks, is heard and stays broken after a load; a board holds a bottle and not a stone; a creature breaks through; the limit; a door through the pieces.
- `templates/starter/tests/breaking_room.rs` and `scenarios/breaking_room.json`: the same by hand in a level.

## Not measured, not built

- The frame time was not measured. `physics.md` has 50 loose things at 0.27 ms a tick.
- Not built: a drawer, lid or door that breaks by a blow; glass that is seen through; harm to a creature that is hit.

## Choices open to Felipe

| Choice | Taken | Other way |
| --- | --- | --- |
| Pieces after their time | lie still and stay | fade away, as in HPL2 |
| A blow that is too weak | leaves no mark, as in HPL2 | adds up, so that two throws break a door as in The Bunker |
| Loose pieces in a level | 64 | more, once measured |
| A thrown stone and a locked door | the door holds | breaks it, as in The Bunker |
| Creature and boards | breaks only where `creature_breaks` is ticked | always |
| Name of the action | `smash`, because `break` is a word of the script language | another word, before a release has it |
