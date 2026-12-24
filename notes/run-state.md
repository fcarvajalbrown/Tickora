# Run state (read after any compaction)

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4, and a game worth 5 USD. Felipe's answers are in `docs/research/engine-1.0-answers.md`, the choices made for him in `notes/overnight-decisions.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

Felipe is asleep and wants the work to go on ("Wrong stop, I meant"). He allows pushing and merging without asking.

Next step: task `bj22comsr` moves `main` to e08131b (editor steps 1 to 5) when CI is green. Then wait for a workflow below, audit it, merge it. The worktrees `dressing`, `events`, `package`, `ssao` and `brand` are merged; look through their ignored `work/` and `target/` before removing them.

Disk: C: had 6 GB free, now 20 GB after deleting compiled output of finished work. Check `df -h /c` before starting builds; delete only compiled output.

Licence: GPL-3.0, free Small Studio Licence under 200,000 USD a year, paid above (`LICENSING.md`). Chosen by Felipe.

## Running

| Workflow | Where | When it ends |
| --- | --- | --- |
| `wj993nbb8` (wf_cb9386b9-f2e): mine bots, generator noise, crank, pickaxe, props, throwing, keep-or-remove test | `work/trees/mine-tools` | Audit, look at pictures, merge, goldens on both systems |
| FINISHED, audited: mine pitch. Page `docs/pitch/mine.md` on its branch, pictures looked at, good. Open: a clean frame time (command at the end of its `notes/pitch-mine.md`), nobody has played it by hand or listened | `work/trees/pitch-mine` | With the lighthouse: two ready games in one ignored folder in the project, one page each |
| Lighthouse pitch, The Relief: finished and audited; an agent is fixing its figures (loose arms, missing head, cut sleeves) and packing it again | `work/trees/pitch-lighthouse`, ready game in `target/pitch-lighthouse/play` | Look at the new pictures, then pack both games into `C:/Projects/Tickora/play/` (ignored by git), one page each, and ask Felipe to choose through the UI after he has played |
| Workflow `tickora-solver-steps-7-17`: physics steps 7 to 17 in four lanes, then merge, review, fix. Steps 1 to 6 are audited and good | `work/trees/solver`, `solver-a` to `solver-d` | Audit, then step 18 and the check of the port after it; merge the solver into `overnight/merge` |
| Workflow `wmigew4q4` (wf_2d2fb738-045): Rust 1.96 for the project, then editor steps 6 to 9, review, fix. Steps 1 to 5 are merged (e08131b) | `work/trees/editor` | Audit, look at the pictures, merge |
| Our own spot shadow filter: audited and merged into `overnight/merge`, not on `main` yet | `work/trees/merge` | Record the goldens of `lighting`, `mine-look` and `mine-look-monster` on both systems together with the mine tools, then publish. `docs/research/tolerance-presets.md` still describes the old filter |

## Then

1. When every branch has the Rust 1.96 change merged, delete old compiled output: the disk is 97% full.
2. Editor steps 10 to 18.
3. ROADMAP steps 8.2 to 8.4 and 10.x; measure frame times on a quiet computer.
4. Session end: ROADMAP, CHANGELOG, session notes, script index, `tasklist`.

## For Felipe in the morning

- Which demo becomes the game.
- The Small Studio Licence, and the price of the paid one.
- The four questions in `docs/research/bot-playtests.md`.
- Review the README, upload the social preview picture on GitHub by hand, find someone with a GTX 1080, tags and releases.
