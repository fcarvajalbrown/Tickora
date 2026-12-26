# Run state (read after any compaction)

This page is no longer kept up here; the live one is kept elsewhere.

Job: bring Tickora to 1.0.0, the full basics of Unreal Engine 4, and a game worth 5 USD. Felipe's answers are in `docs/research/engine-1.0-answers.md` and `story/notes/open-questions.md`, the choices made for him in `notes/overnight-decisions.md`. Reread `~/.claude/CLAUDE.md` in full after a compaction.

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
- Play both demos in `C:/Projects/Tickora/play` with headphones and choose the game; try the editor in `work/trees/editor-terminal/work/editor-try/` (do not publish that exe); install Amnesia: The Bunker, whose earlier research is not on this computer.
- The open questions in `story/notes/open-questions.md`, four at a time, saying what Amnesia does.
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

## Running now, Hitman closed

| What | Where | Then |
| --- | --- | --- |
| Windows debug at c407834: 2,371 passed, 2 failed (`tickora-render --test dark`, stale Linux pictures), 4 ignored. The slow `real_results_match_the_output_schemas` passed. Python at b2e780c: 259 run, 1 failed (the rope); `test_audio_listen` not run | `work/checks/full-*.log` | Repeat on the joined code |
| Merged: review faults mine 0 to 8, determinism 0 (8f9e008), read by me, 370 debug tests passed on Windows | `notes/creatures.md` | `rooms`, `starter-game` and the editor use the changed `tickora-app`: tested in the joined run. Linux after the walls are mended |

| All mends of the review are merged, with the dream's cliffs and the lighter rope. The final checks run on this code: Linux pictures, Windows debug and release, Linux debug, new game, starter editor, Python | `work/checks/final-*` | All green: publish with `tools/build/main-when-green.sh` |
| Agent: faults of `notes/review-objects.md`, then objects steps 14 and 15 | `work/trees/base`, `overnight/objects` | Audit, merge after the publish |

The review is in `notes/review-before-main.md`: 26 claims, 25 confirmed. Nothing goes to `main` before the three mending agents are merged and the full checks pass on both systems.


## Left over from the documents and pictures, merged

- `starter-game.jpg` was not compared with the starter of today.
- The help of the tool `tickora_reset` does not name the start `dream`.

## Blocked on Felipe: the final Windows checks

Auto mode refused two background commands on the final code, 09df766: the Windows debug build with `cargo fmt --check`, and the Python tests. First it could not judge them, because the hook that shows a message when a shell finishes rewrites the command. Sent again in the rewritten form as asked, they were denied. They are not to be run by another way. Nothing is published until these checks have run. The Linux pictures and the agent on `overnight/objects` go on.

Linux debug on eb44377, the final code with its new Linux pictures: 2,393 passed, 0 failed, 4 ignored (244 mine and demo, 32 mine agent tools, 2,117 the rest). Both `dark` tests of `tickora-render` pass there. Still to run: everything on Windows, and the release build on both systems.

The Linux release tests on eb44377 were refused by auto mode in the same way and also wait for Felipe. What was seen: when several background commands go out in one message, the first is accepted and the later ones get no verdict; sent again in the hook's form they are denied.

Objects steps 14 and 15 and the mends of `notes/review-objects.md` are built, `overnight/objects` at 713ea85, by the agent's own report. Running on them: two read-only reviewers (mends; creatures) and the Linux debug tests (`work/trees/base/work/checks/linux-steps-14-15.log`). Not merged until both have reported.

Linux debug on 713ea85: 332 passed, 0 failed, 1 ignored. The creature review found six faults, in `notes/review-creatures.md` on `overnight/creature-mends` (`work/trees/mends`); an agent mends five there, the sixth is Felipe's choice. The reviewer of the door and note mends still runs. Next step: when both have reported, audit, join the door mends with the creature mends, repeat the Linux tests, then merge after the publish.

The door and note mends are reviewed: they hold, with one new fault (a sound replayed exactly its own length later never tells that it finished) and one older (a door that takes 20 seconds or more can jam on a leaning player). An agent mends both on `overnight/objects` (`work/trees/base`). By reading, objects saves made before 364501b are refused; the starter does not save objects yet, so nothing was done.

The replayed sound and the slow door are mended (`overnight/objects`, 62b7beb); I read the change and found no fault. Linux tests of it run now (`work/trees/base/work/checks/linux-sound-door.log`). Still at work: the agent on `overnight/creature-mends`.

Build folders: worktrees that share one can test each other's older crates, because cargo goes by file times. From now on one folder serves one worktree: `merge` for merge, `verify` for base, `creatures` for mends. When a folder changes worktree, delete its build output first. The Linux copies are not affected in this way: `tickora-check` serves merge and `tickora-base` serves base.

Linux debug on 62b7beb (sound and slow door): 339 passed, 0 failed, 1 ignored. Next step: join the creature mends when their agent reports, then objects step 16.

The creature mends are read and joined with the door and sound mends: `overnight/objects` at 0495fa0. Running: Linux debug tests of the join (`work/trees/base/work/checks/linux-join.log`), and an agent on objects step 16, then 17, in `work/trees/base`. `work/trees/mends` is finished and merged.

Linux debug on the join, 0495fa0: 569 passed, 2 failed, 1 ignored. The two are save tests of `starter-game` (`using_the_save_place_writes_a_file_that_loads_back`, `a_save_that_ends_while_the_game_is_paused_appears_in_the_menu`); both waited about 10 seconds for "Saved." and gave up. Run again alone at once: 11 of 11 pass. The same file took 5 seconds alone and 14 in the failed run, while Windows builds ran. A save waits in `File::sync_all` until the disk has it, so a busy disk is the likely cause; not proven. The game goes on meanwhile. To do after step 16: let `until_it_says` in `templates/starter/tests/saving.rs` wait 60 seconds by the clock, and repeat the join's Linux tests with no build beside them.

Objects steps 16 and 17 are built (c514594) and reviewed by reading. The save tests wait a minute by the clock now. Full Linux debug run on that code: `work/trees/base/work/checks/linux-steps-16-17.log`, nothing else building. To mend next, before step 18, paths under `templates/starter/`:

1. `src/level.rs:109-114`, `143`: a level without letters, all floors `collision: none`, with a checkpoint but no door, key or exit: the checkpoint never saves, without a warning. Scripts of a level with only lights or save places there do not run. `exit-a` in `tests/levels.rs:426` hides it; take it out again.
2. `level.rs:481`: a key or sound in a level of letters brings "This level cannot be won. Place an exit", though the letter X wins.
3. `cellar.rs:387`, `587`: in a level of letters `times`, `enabled`, `once` and `on` of save places and checkpoints do nothing, and nothing says so.
4. Older saves of `empty_room` are refused; the README blames only changes of the map.
5. A script that fails during play is told only to `trace()`, which the starter never prints.
6. CHANGELOG 14-15 still says no game uses these objects. README and AGENTS.md do not say what is not drawn or heard yet; Use on the note stops the player with nothing on the screen until step 18.
7. Lamp and Use in one tick on a note with `stops`: the noise of the click is lost.
8. Mine: with `times` set, a use is spent even when the disk refuses the file.
9. Tests that lack: `save_now` with a note opened by the same function; `started` after Restart; a save after Restart.

Felipe was back for a moment and plays Hitman again: no builds, tests, renders or WSL until he stops. The Linux run on 05be814 was stopped by hand, so it has no result; repeat it. A read-only audit of the engine against its goals runs (Fable 5.2, his choice for this one agent); its report goes to `notes/audit-goals.md`. He tried the three denied checks in PowerShell; they failed because the lines given to him were for bash. A PowerShell line that runs all three is in the chat; results land in `work/checks/final-build.log`, `final-python.log`, `final-linux-release.log`.

## Before Hitman: Felipe at the PC, answering

- Windows debug build of the final code runs (`work/checks/final-build.log`), then all Windows tests in five groups (`work/checks/final-win-{mine,mcp,render,editor,rest}.log`). He asked for it to be fast, with enough left for the chat.
- After it: clippy, release tests on both systems, starter editor, `tickora-new`, Python tests, then publish.
- Audit against the goals: `notes/audit-goals.md`. His answers to it are in `notes/overnight-decisions.md`; ADR 0016 and ADR 0017 are written.
- Two more agents on Fable 5.2, at his request, prompted after the official guide "Prompting Claude Fable 5.2": surfaces (`work/trees/surfaces`, `overnight/surfaces`, from `overnight/detail`) and live editing with an agent (`work/trees/live`, `overnight/live`, from `overnight/objects`).
- Agents on Opus 5.6: detail (`work/trees/detail`), scanned models (`models`), detailed creatures (`monsters`), saving faults and step 18 (`base`).
- README: a corrected one now, truthful to `main` at 0a3ce06, in `work/trees/readme` (`docs/readme`). Not started. The new monsters come with their code.
- `main` already holds the editor, physics and `rooms`, the Stooper, Hide and Mare, the dream, controllers and 25 tools. Its README denies most of it.
- ROADMAP: rewrite as one list and show it to him before it replaces the old one. Steam and Steam Deck approval belong in it.
- Questions still to ask: items and meters one file each, how levels change, graphs, low locked doors, checkpoints while hunted, where the mine is published. He says when to stop.

Next step: the README in `work/trees/readme`.

## The computer nearly ran out of memory

- Seen while Felipe was at the PC: 6.0 of 31.8 GB RAM free, 5.2 of 36.5 GB commit free, 18.9 GB disk free. WSL held 14.3 GB, and three cargo builds and one Blender render ran at once, with six agents at work.
- All six agents were told to start no build, test, render or WSL command until the main Windows build and tests are done. Then lift it one agent at a time: at most two builds at once while he is at the PC.
- He asked for build times by number of cores, for us and for people who build from source. To do: a script in `tools/build/` that times a clean build at several `-j` values with nothing else running, and a table in `docs/`. The build that started at 01:24:58 shared the computer, so its time is only an upper bound.

## Stopped half way because of the memory, to go on with

- Detail (`overnight/detail`, b4f80f3): instancing, culling and kept shadow maps are written and never compiled. Next: format, `cargo test -p tickora-render`, clippy, goldens, `detail_cost`. Before the change, 1,000,000 triangles took 65 ms on the RTX 3060 with other builds running. Agent af9bcb96657fa52a7 can be woken.
- Creatures (`overnight/monsters`, 588d50b): scripts for all three, only the Stooper's clay views run. The order to run is in `docs/design/detailed-creatures.md`. Agent ab4677895ff23e621 can be woken.
- The Mare's head can go into the wall in the game too, by reading the code: she is 310 cm long in a gallery 300 cm wide and makes quarter turns. The agent's advice: draw her body along the gallery and turn only the neck. A test is written, not compiled.
- `tools/build/build_times.py`: its 7 tests pass. The program itself has not timed a build yet: the first try was stopped by hand because the computer was full. Several runs here and on Felipe's laptop.
- When Hitman starts: stop b08sis0da and b9sd16xoc. The same cargo command goes on from the finished parts afterwards.

## Before he plays: nothing builds

- He said the computer was painfully slow, so the Windows debug build was stopped by hand at about 80 of 173 test programs. No test of it has run. Run the same command again after his game: `cargo test --workspace --no-run` in `target/merge`, then the five groups.
- The disk was the slow part (111% busy while builds ran, 7% after). One build at a time while he is at the PC. C: has 14 GB free, so free space before the next big build.
- Eight agents work by reading and writing only: surfaces, live, objects, detail, monsters, models, levels (`work/trees/levels`), README with roadmap and 1.0 pages (`readme`, `roadmap`).
- Questions: 20 promised, 4 asked. Next: editor, then the mine.

## Nothing is lost at a compaction

- `~/.claude/hooks/task_board.py` runs at every start and after every compaction, in projects with `notes/task-board.md`. It names the skill, the newest rules and the board. `git config supervisor.tree` says which worktree holds the real board (`work/trees/merge`).
- Tested with a real compaction in a separate session: the text arrived after it, and the session named the skill and the first job. Hook text must stay under 10,000 characters, or it is cut to a short preview.
- Rules, board and notes go to `main` as soon as they change, without waiting for code.

## Where the first study of The Bunker is

- Not shown to be lost: nobody had checked. This checkout was cloned from GitHub on 2026-12-22 (reflog), and `research-private/` is ignored by git, so it never came along. A search of `C:/Projects`, `C:/work`, `C:/tools`, his Desktop, Documents and Downloads and the empty recycle bin did not find it.
- The October work was measured on an RTX 2050 (7ea8a88), and this computer has an RTX 3060. So the first study was very likely made on another computer, probably his laptop. Look there for `research-private/bunker/NOTES.md` and `decompile/code/` before repeating it.
