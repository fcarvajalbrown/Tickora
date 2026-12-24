# 0014: Saving at places in the level, with autosave

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

A player cannot save yet (`docs/research/engine-verdict.md`, charge 4). The way of saving in the game every new project starts from shapes its tension, its levels and what the engine has to store. In Amnesia: The Bunker the player saves by hand at a lantern.

## Decision

The starting game saves at a place in the level, and also by itself at checkpoints. A game maker can switch to saving from the menu at any time, or to automatic saving only.

## Consequences

- Reaching the place to save is part of the tension.
- The engine needs a save place and a checkpoint as objects for levels, and a project setting for the way of saving.
- The whole simulation state has to be written and read back at any tick, because all three ways use it.

## Alternatives considered

- From the menu at any time: simplest for players, but they can save before every risk.
- Automatic only: nothing to manage, but the player never chooses when.
