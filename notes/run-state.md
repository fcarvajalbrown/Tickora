# Run state (read after any compaction)

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4, and a game worth 5 USD. Felipe's answers are in `docs/research/engine-1.0-answers.md` and `notes/open-questions.md`, the choices made for him in `notes/overnight-decisions.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

Felipe is away and wants the work to go on; he talks more when he is at the PC. Merging and pushing to `main` are allowed when the checks are green. No windows on his PC. Hitman is off.

Next step: read `work/checks/hide.log` in `work/trees/merge`, then the first report that comes in.

Disk: about 16 GB free. Agents stop below 6 GB. Delete only compiled output of finished work.

## Running

| Work | Where | When it ends |
| --- | --- | --- |
| Vim after a resize: msys does not always tell it, not our fault; test repaired. The memory corruption came back once through egui; the lock covers it now (21 of 96 bad before, 0 of 72 after) | merged | |
| Memory corruption when several renderers start at once: cause found (Windows debug layer), avoided with a lock, merged. Left: software drawing crashes in debug on this PC with 0xc0000005 | `docs/research/renderer-heap-corruption.md` | An agent looks for that cause when nothing larger waits |
| `main` is 0a3ce06: engine base (own files, solid objects, saving, controllers) joined with the dream and the Mare; all four jobs passed, the controllers on Linux too | | |
| Merged together: both endings, two languages, shutter, objects steps 2 to 5, `coal-mine --start dream`. Debug on Windows: 2,330 passed, 3 failed; one was a test of the new option, mended; two compare with stale Linux goldens of the mine (`tickora-render --test dark`) | `work/checks/joined.log` | When Felipe stops playing: draw the Linux goldens again, Linux debug, release, new game, starter editor, `effect_cost --lantern 100 1920 1080`, the screen pictures, then publish |
| Objects steps 6 to 9 merged after reading the code, no fault found. Clippy clean on Windows and each step's own check passes; the tests of all of it together are not run | `notes/objects-progress.md` | When `HITMAN3.exe` is gone: one full test run on Windows, the pinned hashes of `tickora-objects` on Linux, then step 10 |
| Papers for the mine's first download: `docs/release/mine-0.10.0.md`, read and merged. Ours before it: `--start dream` in `coal-mine`, new press pictures instead of the old creature (`creature.jpg`, `creature-tunnel.jpg`, fact sheet), the first run of `package.yml` | merged | After the creatures agent: do these three |
| The Windows debug job on GitHub took 84 of its 90 minutes. Core, play and mine are now built with `opt-level = 2` and all checks: dream tests 231 to 28 s, playtest 212 to 41 s; limit raised to 120 | committed, not yet run on GitHub | Look at the job's time at the next publishing. The build took longer here (191 to 721 s), but the disk was full then: measure again |
| Disk: it reached 65 MB free while two builds ran. Felipe agreed to delete old compiler output of finished work; pictures, logs, `package` and `play` stay | `target`, `work/trees/*/target` | One profile per folder; the Linux folders grow the disk file of WSL |
| Felipe plays Hitman: only the creatures agent builds, two cores; nothing in WSL | | Full checks, Linux, bot rates and frame cost wait until he stops |
| The Mare and her dream (b893042) are read, looked at and merged. Left: step 9, last pictures and words for both endings, together with the language setting | `overnight/merge` | An agent, after `overnight/base` is joined, because both change the settings |

## Merged

- The Rhai proof (`docs/research/rhai-proof.md`, ADR 0015).
- The Stooper as the mine's hunter, with a director and a behaviour tree (`docs/design/creatures.md`). Code, tests and pictures were read; nobody has played it or heard it. The Hide too (9720bc6).

## Waiting for Felipe

- May old build folders in `C:/Projects/Tickora/target` and finished worktrees be deleted (about 5 GB, each checked first).
- May Rhai be offered the repair of the lost error line, once its contribution rules are read.
- May wgpu be offered a lock around naming pipeline layouts, on the same terms (`tools/d3d12_name_race` proves the fault).
- Play both demos in `C:/Projects/Tickora/play` with headphones and choose the game; try the editor in `work/trees/editor-terminal/work/editor-try/` (do not publish that exe); install Amnesia: The Bunker, whose research has to be redone because `research-private/` was lost.
- The open questions in `notes/open-questions.md`, four at a time, saying what Amnesia does.
- README review, social preview picture, a GTX 1080 owner, price of the paid licence, tags and releases.

## Then

1. Controllers in the mine and in `rooms`; the starter has them on `overnight/base`. A real controller was never tried.
2. Mine: lantern shutter, menus in English and Spanish, rerun of the mine tools' playtest.
3. Editor steps 16 and 18; physics steps 19 to 21; ROADMAP 8.2 to 8.4, 9.4 and 10.x; frame times on a quiet computer; `.mcp.json` does not connect.
4. Session end: ROADMAP, CHANGELOG, session notes, script index, agents and `tasklist`.

## Kept in mind

- One build folder for each worktree: merge uses `target/merge`, base uses `target/verify`. A shared one compiles against another worktree's crates.
- Goldens on Windows are recorded on the graphics card.
- Tests that press Ctrl+C run through `tools/build/with_ctrl_c.py`.
- Format with `cargo fmt --check`, as GitHub does, not `--all`: that one also takes the terminal library in `third_party` and stops.

## No builds while Hitman runs

Felipe said Hitman is too slow, and to work on something else. Until `HITMAN3.exe` is gone: no cargo, tests or renders, only reading and writing. The agent on `overnight/objects` was told the same, so its newest code is not compiled.

Measured, cause not proven: one reading just after his message had the disk swamped (831% busy, 9 waiting) with no build in the list, Windows Defender at 7% of the processor and the graphics card at 93%. A 16-second reading soon after had the disk 88 to 99% idle and 11.5 GB of memory free. The Linux machine (`vmmem`) holds 5 GB; the `hunt_loop.sh` in it is not ours, so it was left alone.

## Objects steps 10 and 11, written and never compiled

On `overnight/objects` at 64bf547, not merged: reach of the hand, doors and keys. No build, format check or test has run. The commands, in order, are at the end of `notes/objects-progress.md` there. Three pinned hashes are expected to change, because the World hashes two more components; renew them only after everything else passes. Read the code before merging. `overnight/merge` is tested and published first, without these steps.
