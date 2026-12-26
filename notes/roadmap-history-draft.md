# Draft addition for docs/ROADMAP-HISTORY.md

To be put under the first heading of `docs/ROADMAP-HISTORY.md`, above "Finished parts of 0.9.0", when Felipe has approved `notes/roadmap-draft.md`. The numbers are those of the old `ROADMAP.md`. All of it is on `overnight/merge`. No version has been released since 0.7.0.

**Checks that hold for all of it:** Linux debug tests passed on eb44377 (2,393 passed, 0 failed). The full Windows tests and the release tests of the final code have not run. What came after eb44377 on `overnight/merge` is documents and `tools/build/build_times.py`.

## Finished parts of 0.18.0: objects that do something

Status: **Steps 1 to 9 built.** Steps 10 to 18 are on `overnight/objects`. Design in `docs/design/objects.md`.

1. The script language, Rhai without floats, clock or lists, gives one hash on Windows and Linux (`docs/research/rhai-proof.md`, ADR 0015).
2. Kinds with events, actions and readings; lines in a level that name a function; script files that belong to a project; a project's own kinds in files.
3. Scripts and lines are checked before play, with file and line in each message.
4. Triggers, exits and scripts that run in a fixed order and are saved (`crates/tickora-objects`). No game on `overnight/merge` uses it yet.

## Finished parts of 0.16.0: what every game needs

1. Saving at any tick and loading again (`docs/design/saving.md`, ADR 0014). The starter saves at a place and at a checkpoint. The mine has none.
2. Named actions, a page to change every key and button, and controllers. No real controller has been tried.
3. A person's own models, pictures and sounds, found without a list (`docs/design/own-files.md`).
4. Picture tests that see in the dark, prompts in screenshots, frame time on a recorded run.

## Finished parts of 0.11.0, 0.13.0 and 0.15.0: the editor

Status: **Steps 1 to 15 and 17 built.** The live link (16) and watching files with backups (18) are left. Design in `docs/design/editor.md`.

1. Levels as text with undo, and eleven tools for an agent to edit them with no window.
2. The editor's window: 3D view, object list, details, handles, file browser, dragging a model in, New and Open Project.
3. Play in the view and in its own window, from a game's own editor. `tickora-editor` alone holds no game.
4. A terminal with every shell of the computer.

## Finished parts of 0.12.0: rooms of any shape

Status: **Steps 1 to 18 and 22 to 25 built.** Felipe has not walked through `rooms`. Design in `docs/design/physics.md`.

1. Our own solver with fixed-point numbers, ported from Box3D (ADR 0007).
2. A walking player: stairs, slopes, jump, crouch, fall; the small game `rooms`.
3. Placed models are solid in the starter, for the player, the creature, sight and sound (ADR 0013).

## More finished parts of 0.9.0 and 0.10.0: the mine

1. The monster hears the generator (9.1), the hand crank (9.6) and Rust 1.96 (9.4).
2. Pickaxe, props and thrown coal were built and tested by bots (9.7). The props stayed (`docs/research/mine-tools-test.md`).
3. Bots that play many seeds, stop and go on, and write one report (9.5, `docs/playtests.md`).
4. The Stooper, the Hide and the Blind Mare, with skeletons and animations, the dream and both endings (`docs/design/creatures.md`). No person has played or heard them.
5. English and Spanish, the lamp's shutter, a controller in the mine.
6. The way in closes behind the player (part of 9.2).
7. A command that packs a game for Windows or Linux (`docs/packaging.md`). The workflow that does it on GitHub has never run, so 10.1 stays open.
