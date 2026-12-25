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
| Physics steps 1 to 18: audited and merged into `overnight/merge` (59d3ea5). Felipe: go on with our port | `work/trees/solver` | Steps 19 to 21, then 22 on; Linux check |
| Agent: mouse in the 3D view, right-click menus, About, every dead control (Felipe's list) | `work/trees/editor-view` | Audit, merge into `overnight/editor` once steps 10 to 15 end |
| Agent: terminal panel, step 17 | `work/trees/editor-terminal` | The same |
| Two agents in the role of a publisher play both demos by hand | `work/audits/greenlight.md`, `work/audits/craft.md` | Read both, fix the demos, then Felipe picks |
| Workflow `tickora-editor-steps-10-15`: look, content browser, games without a window, two first levels, Play; review, fix. Steps 1 to 9 and Rust 1.96 are audited and merged into `overnight/merge` (93b0ba6), not on `main` yet | `work/trees/editor`, `work/trees/editor-app` | Audit, look at the pictures, merge, then steps 16 to 18 |
| Our own spot shadow filter: audited and merged into `overnight/merge`, not on `main` yet | `work/trees/merge` | Record the goldens of `lighting`, `mine-look` and `mine-look-monster` on both systems together with the mine tools, then publish. `docs/research/tolerance-presets.md` still describes the old filter |
| Engine trial: done, guilty. 1 of 77 features built, 24 partly | `docs/research/engine-verdict.md` | Order approved; item 4 (kinds that do something) and 5 after the editor's steps 10 to 15 |
| Three creatures: done, pictures looked at, not merged, 5 poses each, 16 to 97 thin triangles a pose, frame time not measured | `work/trees/creatures`, `notes/open-questions.md` 1.0 | Felipe picks; then put it into the mine after the mine tools, with sounds and frame time |
| Open choices for Felipe: 36 questions and 75 details to accept together. `overnight/mine-tools` and `overnight/pitch-mine` are still to be added | `notes/open-questions.md` | Ask when he is back, four at a time, in that order; tick off here |
| Not started: lantern shutter and Spanish menus | the mine, after `overnight/mine-tools` is merged | |
| Workflow `tickora-engine-base`, second version: own files, physics P22 to P25 in place of boxes, saving at places, input, tests that see, then review and fix | `work/trees/base` | Audit, merge |
| Publisher audits of both demos: done. Sales says grow The Relief, craft says grow the mine | `docs/research/publisher-audit-sales.md`, `docs/research/publisher-audit-craft.md` | Two agents repair the demos in `work/trees/pitch-mine` and `work/trees/pitch-lighthouse`; then audit, repackage into `play/` with assets, ask Felipe which one |
| Editor steps 10 to 15: done, reviewed, fixed (5d09a93, 1,185 tests on Windows). Agent joins them with the terminal, menus and `overnight/merge`, tests on both systems and makes a program to try | `work/trees/editor-terminal`, `target/editor-ui` | Audit, merge into `overnight/merge`, publish, ask Felipe to try `work/editor-try/` |
| Objects that do something: design done and read, 17 steps | `docs/design/objects.md`, questions 7.0 to 7.7 in `notes/open-questions.md` | Build steps 1 to 3 when item 1 (own files) of `overnight/base` and the joined editor are merged |
| Mine demo: first repair done at 4eeb288 (runs outside the repository, first meeting is fair, darkness costs, careful bot 63%). A second agent does smeared walls, a red triangle test, levels that look alike, getting lost, and play by hand | `work/trees/pitch-mine` | Audit pictures and package, then `play/`. Its open choices still go into `notes/open-questions.md` |
| Mine demo: repaired at 2d39e2d (four levels that look different, no loop of deaths, 58% of careful shifts without a death, mesh gate passes, test changes audited). A third agent plays levels 2 to 4 and an ending by hand | `work/trees/pitch-mine`, `target/pitch-mine` | Audit the package, then `play/`. Its open choices still go into `notes/open-questions.md` |
| Lighthouse demo: second repair done at 5faca09 (beam fades, checked in 32 pictures; survival 66, 65, 55, 47%; stair differs each night). A third agent plays it by hand to an ending and repairs churn, stove, hurricane | `work/trees/pitch-lighthouse` | Audit the package, then `play/`. Its open choices still go into `notes/open-questions.md` |
| Mine tools: merged at 9321e48. Crank stays, pickaxe and coal removed, props in until Felipe decides. An agent repairs the long cranking arm, the monster picture that shows no monster, a wall seam, and records the pictures on both systems | `work/trees/mine-tools`, `target/mine-tools` | Merge, then publish. 861a083 was withdrawn from publishing: its Cargo.toml had lost the starter, console_relay and tolerance_table |
| Mesh fans and needles: merged, but CI is red at 32f4d13: the generator builds other bytes on Linux, and `games.rs:179` fails on `gallery_floor_a`. `main` is still e08131b. The agent is fixing both on `overnight/topology` | `notes/topology-progress.md` | Merge the fix, publish again; then the demos, after the publisher audits |
| Build folders: one for each worktree. A shared `CARGO_TARGET_DIR` compiles against another worktree's crates. `verify` is for `work/trees/base` now; merge uses `target/merge` | | Repeat checks that ran in a shared folder before trusting them |

## Then

1. When every branch has the Rust 1.96 change merged, delete old compiled output: the disk is 97% full.
2. Editor steps 10 to 18.
3. ROADMAP steps 8.2 to 8.4 and 10.x; measure frame times on a quiet computer.
4. Session end: ROADMAP, CHANGELOG, session notes, script index, `tasklist`.

## For Felipe in the morning

- Which demo becomes the game.
- The Small Studio Licence, and the price of the paid one.
- Review the README, upload the social preview picture on GitHub by hand, find someone with a GTX 1080, tags and releases.
