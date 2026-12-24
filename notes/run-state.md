# Run state (read after any compaction)

Job: bring Tickora to a real 1.0. Now: finish the physics and usability research, then build physics.

Next step: rewrite `docs/design/physics.md` to follow `docs/research/physics-solver.md` and `physics-shapes.md`, then start the physics build workflow (`rooms` first; review with Felipe before the mine).

## Running

| What | Writes to | When it ends |
| --- | --- | --- |
| Workflow `wwqflg9li` (run wf_6fa6a207-840): mine dressing, events | `work/trees/dressing`, `work/trees/events` | Read reviews, merge, re-record mine goldens on Windows and Linux and look at them, full checks, push, `tools/build/main-when-green.sh` |
| Workflow `wpc71r89z` (run wf_2ccd8479-05a): contact shadows, packaged builds | `work/trees/ssao`, `work/trees/package` | Same |
| Usability agents (shipping done; content, characters, scripting running) | `docs/research/ue4-usability-<part>.md`, not committed by them | Audit, commit, write a short `ue4-usability.md` that joins them for the 1.0 talk |
| Agent: port starting point (`box3d-rust` or `fixed3d`), reads code, does not run it | `docs/research/physics-solver.md`, last section | Audit, commit, then rewrite the physics design |
| Agent: last 24 shape searches | `docs/research/physics-shapes.md` | Audit, commit |
| Task `bletcnanh`: `tools/game_mode/game_mode.ps1` | `work/gpu.lock` | Stop it before the session ends |

## Research count

- Solver 64 of 64. Shapes 104 of 128; 24 left. Usability 128, split as 32 per agent.

## Found, not yet decided

- `box3d-rust` (MIT) is a full Rust port of Box3D with the C tests ported, by its README. Converting it to whole numbers may beat porting `fixed3d` from C. Needs a code check before the design is rewritten.
- The agent for that check was blocked by auto mode once; Felipe said to retry and it now runs, reading only.

## Queued, decided by Felipe

- After `dressing` and `events` merge: the monster hears the generator, with a new balance run over the seeds and new mine goldens.
- After `package` merges: `tickora-new` option that copies the engine into the game's folder. No dependence on GitHub.

## Waiting for Felipe

- Eight choices in `docs/research/ue4-usability-shipping.md`, for the 1.0 talk.

- The 1.0 scope talk, playing the mine and the starter, licence, name, tags, review of `notes/overnight-decisions.md`.
