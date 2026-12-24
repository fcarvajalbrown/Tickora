# Run state (read after any compaction)

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4, and a game worth 5 USD. Felipe's answers are in `docs/research/engine-1.0-answers.md`, the choices made for him in `notes/overnight-decisions.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

Felipe is asleep and wants the work to go on ("Wrong stop, I meant"). He allows pushing and merging without asking.

Next step: wait for a workflow below, audit it, merge it. The README, mine and licence are on `main` (6cc4ad9), and the GitHub description and topics are set. The worktrees `dressing`, `events`, `package`, `ssao` and `brand` are merged; look through their ignored `work/` and `target/` before removing them.

Disk: C: had 6 GB free, now 20 GB after deleting compiled output of finished work. Check `df -h /c` before starting builds; delete only compiled output.

Licence: GPL-3.0, free Small Studio Licence under 200,000 USD a year, paid above (`LICENSING.md`). Chosen by Felipe.

## Running

| Workflow | Where | When it ends |
| --- | --- | --- |
| `wj993nbb8` (wf_cb9386b9-f2e): mine bots, generator noise, crank, pickaxe, props, throwing, keep-or-remove test | `work/trees/mine-tools` | Audit, look at pictures, merge, goldens on both systems |
| FINISHED, audited: mine pitch. Page `docs/pitch/mine.md` on its branch, pictures looked at, good. Open: a clean frame time (command at the end of its `notes/pitch-mine.md`), nobody has played it by hand or listened | `work/trees/pitch-mine` | With the lighthouse: two ready games in one ignored folder in the project, one page each |
| `wchrjs45q` (wf_fc5ec08e-e38): lighthouse pitch | `work/trees/pitch-lighthouse` | Same |
| Workflow `tickora-solver-steps-7-17`: physics steps 7 to 17 in four lanes, then merge, review, fix. Steps 1 to 6 are audited and good | `work/trees/solver`, `solver-a` to `solver-d` | Audit, then step 18 and the check of the port after it; merge the solver into `overnight/merge` |
| Editor steps 1 to 5: audited, undo and triangle test written again as our own code, merged into `overnight/merge`; full tests in `work/scratch/editor-rust.log` and `editor-py.log` | `work/trees/merge` | Commit the merge, Linux check, then publish; then step 6 |

## Then

0. Write the spot shadow filter in `crates/tickora-render/src/light.rs` again from published methods, because it follows The Bunker's shader files; compare the pictures.
1. Rust 1.96 for the whole project, once no workflow runs: `RUSTUP_TOOLCHAIN` in `tools/build/gnu-env.sh`, `rust-version` in `Cargo.toml`.
2. Correct `docs/design/editor.md` (step 6 on Rust 1.88, step 13 needs both first levels, the HPL2 port); editor steps 6 onward.
3. ROADMAP steps 8.2 to 8.4 and 10.x; measure frame times on a quiet computer.
4. Session end: ROADMAP, CHANGELOG, session notes, script index, `tasklist`.

## For Felipe in the morning

- Which demo becomes the game.
- The Small Studio Licence, and the price of the paid one.
- The four questions in `docs/research/bot-playtests.md`.
- Review the README, upload the social preview picture on GitHub by hand, find someone with a GTX 1080, tags and releases.
