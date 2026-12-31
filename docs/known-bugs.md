# Known bugs

A fault enters this page with a proof (a test that fails) or with the word "suspected".
It leaves in the commit that mends it, and that commit also has a test.
A number is never used twice. A missing feature goes to [what 1.0 still needs](research/what-1.0-still-needs.md), not here.

**How bad:** high: work or progress is lost, or the game cannot go on. Medium: it misleads or blocks, with a way round. Low: rare, small, or met only by doing something unusual.

**State:** open (nobody is on it), being mended, waits for Felipe (a choice comes first).

Tests named `audit_*.rs` and `audit.rs` are on the branch `overnight/audit-engine`, which is not for joining. "Starter" means `templates/starter`, whose rules every new game copies.

## Engine, editor, tools and starter

| No. | What a player or maker sees | Where | How sure | How bad | State |
| --- | --- | --- | --- | --- | --- |
| B1 | After an update of a level, a saved game is refused: a crate moved by 10 cm or one new lamp is enough. The player is told, and starts again | `crates/tickora-physics/src/saving.rs:58`, `crates/tickora-objects/src/plan.rs:537` | Proved: `audit_saves.rs`, the two `a_save_still_loads_after_an_update_*` tests | high | waits for Felipe |
| B4 | A drawer, lid, loose thing or lift with a side under 1 mm or over 2 km is accepted in a level and stops the game at the start. The editor catches it, a game alone does not | `templates/starter/src/things.rs:130`, limits in `crates/tickora-physics/src/shape.rs:27` | Proved: `audit_settings.rs`, `every_setting_at_either_end_of_what_it_may_be_plays_and_loads` | low | being mended |
| B5 | `cancel` in the script of one lamp also stops the waiting call of every other object with the same function. [Objects](design/objects.md) describes it so, and a maker with ten equal lamps meets it as a fault | `crates/tickora-objects/src/stages.rs:1312` | Proved: `audit.rs`, `a_lamp_that_cancels_its_own_wait_leaves_the_wait_of_another_lamp_alone` | medium | waits for Felipe |
| B6 | A newer engine cannot read old saves: a saved part has no version and no code converts one | `crates/tickora-core/src/save/mod.rs:137` | suspected, from reading; likely | high | waits for Felipe |
| B7 | When the sound stream fails, the game stays silent until it is started again. Mostly Linux, since Windows follows a changed loudspeaker by itself | `crates/tickora-app/src/device.rs:227` | suspected | medium | being mended |
| B8 | When the graphics driver restarts, the game ends. A game that may be saved from the menu is saved first; one with save places goes back to its last save. The picture is not made again | `crates/tickora-app/src/window.rs:245` | read in the code; `lost_device.rs` shows a lost card without a window, `graphics_stopped.rs` the save. Never tried with a real driver | medium | waits for Felipe |
| B9 | A saved game that comes back a little different is loaded without a word: the two hashes that would show it are not compared | `crates/tickora-core/src/sim.rs:96` | suspected to happen; that nothing compares them is read in the code and in [saving](design/saving.md) | low | open |
| B10 | A maker's own command with a number over its own limit gives a save that says "Saved." and can never be loaded | `crates/tickora-mcp/src/game.rs:92` writes without the check of line 98 | suspected, from reading; likely | high | being mended |
| B11 | The editor's Meter panel says the game does not show *On Screen* and does not show or play *Effects*. It does both, so a maker leaves them out | `crates/tickora-editor/src/meters.rs:205`, `:249` | suspected, read in the code: no test checks the words | medium | open |
| B12 | A first level that cannot be played ends the whole tool server of a game, not only the call that met it | `templates/starter/src/cellar.rs:863`, `crates/tickora-mcp/src/game.rs:209` | suspected, from reading | low | open |
| B13 | Fog boxes that overlap, or three that cover each other in a ring, can blend in the wrong order: one hides what it should not | `crates/tickora-render/src/atmosphere.rs:189` | suspected on screen; described in [exposure and fog](design/phase-8-exposure-fog-volumes.md) | low | open |
| B14 | A game whose own Rust code never returns from a tick freezes the editor when it plays in the 3D view. Play in its own window is the way round | `crates/tickora-app/src/stage.rs:202` | suspected, from reading | low | open |
| B15 | Developers only: with software drawing in a debug build, tests that open several renderers crash on a Windows 10 computer | [the research](research/renderer-heap-corruption.md); no line of ours is known | suspected: measured by hand with `many_renderers` and `shared_device`, cause not found | low | open |
| B16 | A loose thing that falls more than 30 m below where the level puts it jumps back there, in a deep shaft too | `crates/tickora-objects/src/loose.rs:139` | suspected, from reading | medium | being mended |
| B17 | An item dropped over an edge with more than 4 m below it stays in the air | `crates/tickora-objects/src/dropped.rs:67` | suspected, from reading | medium | being mended |

## The coal mine demo

Only serious faults are listed here.

| No. | What a player sees | Where | How sure | How bad | State |
| --- | --- | --- | --- | --- | --- |
| none | No serious fault of the demo is known to be open | | | | |
