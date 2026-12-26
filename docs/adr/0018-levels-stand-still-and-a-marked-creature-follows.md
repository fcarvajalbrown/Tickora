# 0018: Levels left behind stand still, and a marked creature follows

- Status: Accepted
- Date: 2026-12-26
- Deciders: Felipe Carvajal Brown

## Context

A game of two hours has many levels, and Tickora runs one. How levels live side by side shapes saving, creatures and the time a frame takes. Amnesia: The Bunker keeps its levels, and its hunter crosses between them.

## Decision

A level the player leaves stands still and remembers everything. A creature marked for it can come along through the door, inside one running game.

## Consequences

- A door to another level is not a safe escape from the hunter.
- Only one level runs at a time, which is light on the minimum hardware.
- The state of every visited level is part of a saved game.
- Every kind of placed object has to be able to stop and go on.

## Alternatives considered

- Everything left behind stands still: simpler, but every door to another level is a safe escape.
- All levels keep running: the most alive, but heavy on the processor and hard to test.
