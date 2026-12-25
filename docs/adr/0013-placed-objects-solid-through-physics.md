# 0013: Placed objects become solid through the physics solver

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

The engine audit (`docs/research/engine-verdict.md`, charge 2) found that the player walks through everything placed in a level, and that no game uses the solver of ADR 0007. The audit asked for simple boxes first and physics later.

## Decision

Placed objects become solid through the physics solver directly. No temporary box collision is built.

## Consequences

- Objects get their real collision shapes, and nothing is built twice.
- The player walks through placed objects for longer, until the physics steps for the level and the player are done (steps 22 to 25 in `docs/design/physics.md`).
- Those steps move ahead of most of the plan.
- The coal mine still moves to physics only when Felipe says so.

## Alternatives considered

- Boxes now, physics later: rooms made in the editor are playable sooner, but round and hollow things feel square and part of the work is thrown away.
