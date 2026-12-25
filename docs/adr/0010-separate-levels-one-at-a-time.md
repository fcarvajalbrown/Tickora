# 0010: Separate levels, loaded one at a time

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

A game needs more space than one level holds. UE4 can load pieces while the player walks. Frictional's games go through a door, load for a moment and remember everything.

## Decision

A game is made of separate levels, loaded one at a time, and every level remembers its state.

## Consequences

- Saving, physics and light only ever deal with one level.
- The player sees a short load between levels.
- There are no long journeys without a load.

## Alternatives considered

- Pieces loaded while walking, as UE4's level streaming: more work in saving, physics and light.
- Huge open worlds: another kind of engine, and not what horror corridors need.
