# 0029: A saved game keeps the player's progress after an update

- Status: Accepted
- Date: 2026-12-31
- Deciders: Felipe Carvajal Brown

## Context

A saved game is an exact picture of the running game. Any change of a level in an update, even a crate moved by 10 cm, makes every save of that level unreadable, and the player starts again. Amnesia: The Dark Descent opens the new level and lays the saved progress over it. [Old saves](../research/old-saves.md) has what was read and measured.

## Decision

A save loads exactly when nothing has changed. When the level has changed, the new level opens and the player keeps the progress: the place, the items, the notes, and what was opened or used. Loose things go back to where the level puts them.

## Consequences

- Players keep their progress through updates.
- An unchanged game still loads exactly, which the tests and agents rely on.
- A save also holds a record of the progress. Saves made before that record exists cannot be carried over, so it is built before the first release.
- After a changed level, loose things and creatures are not where the player left them, and running timers are gone.
- A key moved to a place the player has passed can leave a game stuck, so an update must be tried with old saves.

## Alternatives considered

- Always like Amnesia: one rule, but no load is exact, and nearly all of the saving code is written anew.
- Protect only updates of the engine: the smallest job, but a changed level still ends the player's game.
