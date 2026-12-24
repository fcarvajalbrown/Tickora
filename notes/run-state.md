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
| FINISHED, audited, figures of the lighthouse repaired: both pitch demos, ready in `C:/Projects/Tickora/play/` with a `PITCH.html` each | branches `overnight/pitch-mine`, `overnight/pitch-lighthouse` | Felipe plays both, then ask through the UI which one becomes the game. Neither has been played by hand, heard, or measured on a quiet computer |
| Workflow `wzrksf3q5` (wf_65fc2b29-469): physics step 18, a kept tool that compares with the C, review, fix. Steps 7 to 17 are audited: 638 tests rerun and pass at f996b50, branches a to d merged | `work/trees/solver` | Audit, merge the solver into `overnight/merge` (conflicts in `Cargo.toml` and `tools/build/linux-check.sh`; add its licence line and its name in `LICENSING.md`), Linux check, then the question below |
| Workflow `tickora-editor-steps-10-15`: look, content browser, games without a window, two first levels, Play; review, fix. Steps 1 to 9 and Rust 1.96 are audited and merged into `overnight/merge` (93b0ba6), not on `main` yet | `work/trees/editor`, `work/trees/editor-app` | Audit, look at the pictures, merge, then steps 16 to 18 |
| Our own spot shadow filter: audited and merged into `overnight/merge`, not on `main` yet | `work/trees/merge` | Record the goldens of `lighting`, `mine-look` and `mine-look-monster` on both systems together with the mine tools, then publish. `docs/research/tolerance-presets.md` still describes the old filter |

## Then

1. When every branch has the Rust 1.96 change merged, delete old compiled output: the disk is 97% full.
2. Editor steps 10 to 18.
3. ROADMAP steps 8.2 to 8.4 and 10.x; measure frame times on a quiet computer.
4. Session end: ROADMAP, CHANGELOG, session notes, script index, `tasklist`.

## For Felipe in the morning

- Which demo becomes the game.
- The look of the editor, from the pictures of step 10, and permission to open its window once.
- Physics: 42 % of the functions of steps 7 and 8 were rewritten, over the third at which the plan says to ask him. Recommended: go on, because the results match the C.
- The Small Studio Licence, and the price of the paid one.
- The four questions in `docs/research/bot-playtests.md`.
- Review the README, upload the social preview picture on GitHub by hand, find someone with a GTX 1080, tags and releases.
