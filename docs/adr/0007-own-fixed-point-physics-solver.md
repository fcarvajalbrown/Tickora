# 0007: Our own physics solver, in whole numbers

- Status: Accepted
- Date: 2026-12-24
- Deciders: Felipe Carvajal Brown

## Context

ADR 0001 keeps floats out of hashed simulation state, so that a replay gives the same result on every PC. The ready-made Rust physics engines compared use decimal maths. The research is in `docs/research/physics-solver.md`.

## Decision

Tickora has its own physics solver in fixed-point numbers. It is a port of `box3d-rust` corrected against `fixed3d`, whose results win wherever the two differ. The check after step 18 found more rewritten functions than planned, and the port goes on, because it gives the results of the C code wherever they were compared.

## Consequences

- Replays stay exact, and ADR 0001 holds.
- It is more work than using a ready-made engine, and slower than one in the first prototype.
- `tools/compare_box3d` compares the solver with the C code on the same inputs.
- The coal mine moves to physics only when Felipe says so.

## Alternatives considered

- Ready-made `box3d-rust`: faster, but its decimal maths puts exact replays at risk.
- Ready-made `rapier3d`: popular, with the same problem.
- Porting `fixed3d` from the C, line by line: it costs the work done and should give the same results.
