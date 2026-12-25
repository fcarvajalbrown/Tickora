# Run state (read after any compaction)

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4, and a game worth 5 USD. Felipe's answers are in `docs/research/engine-1.0-answers.md`, the choices made for him in `notes/overnight-decisions.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

Felipe is asleep and wants the work to go on ("Wrong stop, I meant"). He allows pushing and merging without asking.

Next step: task `bj22comsr` moves `main` to e08131b (editor steps 1 to 5) when CI is green. Then wait for a workflow below, audit it, merge it. The worktrees `dressing`, `events`, `package`, `ssao` and `brand` are merged; look through their ignored `work/` and `target/` before removing them.

Disk: C: had 6 GB free, now 20 GB after deleting compiled output of finished work. Check `df -h /c` before starting builds; delete only compiled output.

Licence: GPL-3.0, free Small Studio Licence under 200,000 USD a year, paid above (`LICENSING.md`). Chosen by Felipe.

## Running

| Workflow | Where | When it ends |
| --- | --- | --- |
| Physics steps 1 to 18: audited and merged into `overnight/merge` (59d3ea5). Felipe: go on with our port | `work/trees/solver` | Steps 19 to 21, then 22 on; Linux check |
| Agent: mouse in the 3D view, right-click menus, About, every dead control (Felipe's list) | `work/trees/editor-view` | Audit, merge into `overnight/editor` once steps 10 to 15 end |
| Agent: terminal panel, step 17 | `work/trees/editor-terminal` | The same |
| Two agents in the role of a publisher play both demos by hand | `work/audits/greenlight.md`, `work/audits/craft.md` | Read both, fix the demos, then Felipe picks |
| Workflow `tickora-editor-steps-10-15`: look, content browser, games without a window, two first levels, Play; review, fix. Steps 1 to 9 and Rust 1.96 are audited and merged into `overnight/merge` (93b0ba6), not on `main` yet | `work/trees/editor`, `work/trees/editor-app` | Audit, look at the pictures, merge, then steps 16 to 18 |
| Our own spot shadow filter: audited and merged into `overnight/merge`, not on `main` yet | `work/trees/merge` | Record the goldens of `lighting`, `mine-look` and `mine-look-monster` on both systems together with the mine tools, then publish. `docs/research/tolerance-presets.md` still describes the old filter |
| Engine trial: done, guilty. 1 of 77 features built, 24 partly | `docs/research/engine-verdict.md` | Order approved; item 4 (kinds that do something) and 5 after the editor's steps 10 to 15 |
| Playtest that missed 21 of 2,000 games: explained. The mine demo's agent had started a second run in `work/trees/mine-tools` by mistake. The published figures come from the later, complete run | | Closed |
| Bunker research: `research-private/` is lost. Felipe chose to redo it and installs the game himself | none yet | When he says it is installed: copy only its executables and DLLs, analyse with pyghidra-mcp as CLAUDE.md tells, write `research-private/bunker/NOTES.md`. Ask him then where it is backed up, as it never goes to GitHub |
| Publishing: 70b8583 was red, an icon drawn below size zero at the smallest sizes. Repaired in `icons.rs`, not committed yet; CI now runs with `--no-fail-fast` | `overnight/merge` | Background `bdi2e5fhn` runs all debug tests here. If green: commit, publish |
| Placed objects: step 1 is done and says go (`docs/research/rhai-proof.md` on `overnight/object-scripts`, b6464cb): same hash on Windows and Linux, debug and release. Audited: the hash test can fail | `work/trees/object-scripts` | Merge it once the debug tests in `work/trees/merge` have ended. Merge `overnight/base` before step 2 |
| Disk: fell to 7.8 GB free. The `release` folders of both finished demos in `target` are deleted | | Agents stop below 6 GB |
| Three creatures: done, pictures looked at, not merged, 5 poses each, 16 to 97 thin triangles a pose, frame time not measured | `work/trees/creatures`, `notes/open-questions.md` 1.0 | Felipe picks; then put it into the mine after the mine tools, with sounds and frame time |
| Open choices for Felipe: 49 questions and 75 details to accept together. The two demos and the joined editor are still to be added | `notes/open-questions.md` | Ask when he is back, four at a time, in that order; tick off here |
| Not started: lantern shutter and Spanish menus | the mine, after `overnight/mine-tools` is merged | |
| Workflow `tickora-engine-base`, second version: own files, physics P22 to P25 in place of boxes, saving at places, input, tests that see, then review and fix | `work/trees/base` | Audit, merge |
| Publisher audits of both demos: done. Sales says grow The Relief, craft says grow the mine | `docs/research/publisher-audit-sales.md`, `docs/research/publisher-audit-craft.md` | Two agents repair the demos in `work/trees/pitch-mine` and `work/trees/pitch-lighthouse`; then audit, repackage into `play/` with assets, ask Felipe which one |
| Whole editor and mine tools merged at e6f5f33: Linux 1,994 passed; Windows 1,995 passed and one failed only because a background Git Bash job ignores Ctrl+C (run tests through `tools/build/with_ctrl_c.py`). At GitHub, background `bpiq0kgx9` moves `main` if green | `overnight/merge` | If green: pull the main checkout. Next editor steps: 16 and 18. Felipe tries `work/trees/editor-terminal/work/editor-try/` at the PC; do not publish that exe |
| Objects that do something: design done and read, 17 steps | `docs/design/objects.md`, questions 7.0 to 7.7 in `notes/open-questions.md` | Build steps 1 to 3 when item 1 (own files) of `overnight/base` and the joined editor are merged |
| Three creatures, chosen by Felipe: Hide startles, Stooper hunts, Mare is the boss of a dream ending. An agent designs all three (`docs/design/creatures.md`) and builds the Stooper | `work/trees/creatures`, `target/creatures` | Audit; then one agent for the Hide, one for the Mare and the ending |
| Mine demo: repaired (0dabda0) and in `C:/Projects/Tickora/play/1 - El Chiflon del Diablo` (old package in `work/old-mine-package`). He is met before the cage on 95 to 98% of levels 2 to 4. Left: level 4 did not frighten in play by hand, no level played by hand to its cage on the final code, door posts still catch, 13 ms median on level 3 on an RTX 3060 with compilers running, asset tests not run | `work/trees/pitch-mine` | Felipe plays both demos and picks one. Do not build further before |
| Lighthouse demo: repaired, audited, in `C:/Projects/Tickora/play/2 - The Relief` (a0899b9; the old package is in `work/old-relief-package`). Left: warning text gone 2 to 3 s before he takes you, `clock` fails the mesh gate, no Linux, GTX 1080, workspace tests or listener | `work/trees/pitch-lighthouse` | Wait for the mine, then ask Felipe which one becomes the game. Do not build further before he chooses |
| Mine tools: merged. GitHub refused c3c1a03 for one picture: Windows 10's software drawing leaves the bloom out, so goldens are now recorded on the graphics card and match GitHub's own to 2 pixels | `overnight/merge` | Goes out with the editor |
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
