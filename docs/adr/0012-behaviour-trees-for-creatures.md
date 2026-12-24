# 0012: Creature behaviour in behaviour trees

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

Creatures are written in Rust for each game. 1.0.0 needs behaviour that a person and an agent can both build.

## Decision

Creature behaviour is a behaviour tree, edited as a graph or as text. A ready-made hunter with settings comes with it.

## Consequences

- A first monster needs only settings, and an unusual one gets its own tree.
- The tree editor is a second graph editor beside Blueprints.

## Alternatives considered

- Blueprints only: one tool less, but creature logic gets messy in them.
- Only a ready-made hunter with settings, as Frictional's creatures mostly work: quick, but every game's monster acts alike.
