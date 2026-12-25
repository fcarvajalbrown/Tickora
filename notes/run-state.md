# Run state (read after any compaction)

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4, and a game worth 5 USD. Felipe's answers are in `docs/research/engine-1.0-answers.md` and `notes/open-questions.md`, the choices made for him in `notes/overnight-decisions.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

Felipe is away and wants the work to go on; he talks more when he is at the PC. Merging and pushing to `main` are allowed when the checks are green. No windows on his PC. Hitman is off.

Next step: read `work/checks/*.log` in `work/trees/merge` (Windows and Linux checks). If green, publish that commit. Then audit whichever agent reports.

Disk: 24 GB free after emptying `target/merge`. Agents stop below 6 GB. Delete only compiled output of finished work.

## Running

| Work | Where | When it ends |
| --- | --- | --- |
| Publishing f30cc96: red on Linux, repaired in 5258587. `screen` was offered as a shell, and a test did not expect a wrapped line | `overnight/merge` | Publish the repaired commit |
| Memory corruption when several renderers start at once: cause found (Windows debug layer), avoided with a lock, merged. Left: software drawing crashes in debug on this PC with 0xc0000005 | `docs/research/renderer-heap-corruption.md` | An agent looks for that cause when nothing larger waits |
| Workflow `tickora-engine-base`: own files, physics, saving at places, input, tests that see; then review and fix | `work/trees/base` | Audit, merge, then step 2 of `docs/design/objects.md` |

## Merged, not on `main` yet

- The Rhai proof (`docs/research/rhai-proof.md`, ADR 0015).
- The Stooper as the mine's hunter, with a director and a behaviour tree (`docs/design/creatures.md`). Code, tests and pictures were read; nobody has played it or heard it. The Hide and the Mare are still poses: next step in `notes/creatures.md`, one agent each, once the disk has room.

## Waiting for Felipe

- May old build folders in `C:/Projects/Tickora/target` and finished worktrees be deleted (about 5 GB, each checked first).
- May Rhai be offered the repair of the lost error line, once its contribution rules are read.
- Play both demos in `C:/Projects/Tickora/play` with headphones and choose the game; try the editor in `work/trees/editor-terminal/work/editor-try/` (do not publish that exe); install Amnesia: The Bunker, whose research has to be redone because `research-private/` was lost.
- The open questions in `notes/open-questions.md`, four at a time, saying what Amnesia does.
- README review, social preview picture, a GTX 1080 owner, price of the paid licence, tags and releases.

## Then

1. Controllers: `gilrs`, controls page like Amnesia's, layouts and every button changeable, any walking speed on the stick, names that follow the last device.
2. Mine: lantern shutter, menus in English and Spanish, rerun of the mine tools' playtest.
3. Editor steps 16 and 18; physics steps 19 to 21; ROADMAP 8.2 to 8.4, 9.4 and 10.x; frame times on a quiet computer; `.mcp.json` does not connect.
4. Session end: ROADMAP, CHANGELOG, session notes, script index, agents and `tasklist`.

## Kept in mind

- One build folder for each worktree: merge uses `target/merge`, base uses `target/verify`. A shared one compiles against another worktree's crates.
- Goldens on Windows are recorded on the graphics card.
- Tests that press Ctrl+C run through `tools/build/with_ctrl_c.py`.
