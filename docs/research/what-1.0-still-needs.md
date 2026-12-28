# What 1.0 still needs

Every feature of [engine-1.0-answers.md](engine-1.0-answers.md), without the eight moved after 1.0, and its true state on `overnight/maker-next`, which holds all of `main` and waits for Felipe. A row says so where `main` differs. First written by a checker who built none of it, from the code and the tests, not from design pages or older lists. Rows 10, 11, 18, 20, 39, 53 and 107 were read again after the last join to `main`.

## Summary

- **109 features** once every line of the answers page is split. **44 work for a maker without Rust, 5 work only in the mine or only from Rust, 15 work partly, 45 are not there.** The count is the same on `main` and on `overnight/maker-next`: what the branch adds makes rows 18 and 39 better, and both stay partly. It was 42, 5, 15 and 47 before; rows 11 and 20 now work. Features differ much in size, so this is no measure of the work left.
- **How it was counted:** the third column of the 109 numbered rows below, one row for one feature. Every test named here was found by its name in the code of the branch.
- **Finished on other branches:** if all of them were joined, 62 would work, 1 only from Rust, 10 partly, 36 not. See "Finished and waiting".
- The strong part is the one a maker touches first: the editor, placed objects with events and scripts, doors, drawers, notes, the pack and journal, several levels that remember, saving, grabbing and throwing, an agent working in the open editor.
- The weak parts are whole areas with nothing in them: graphs (5 of 6 missing, the first without its panel), 3D sound for headphones (row 76), text and accessibility (5 of 9 missing), water, ropes, carts, particles, glass and mirrors.
- **No test was run on this computer for this page.** The states are read from the code and from the name and body of a test. On GitHub every test passed on `main` (run 52352516085) and on `overnight/maker-next` (run 52393625738), all fifteen jobs each, on Windows and Linux.
- The rules that make a level playable are still in the template, not in the engine: `templates/starter/src/cellar.rs`, `level.rs` and `things.rs`, about 2,000 lines that every new game copies. So "without Rust" means today "without writing Rust": a maker still installs Rust and builds. The editor as a zip, mods and custom stories all wait for that to change.
- Beside the engine, 1.0.0 needs a game worth 5 USD and a frame time measured on a real GTX 1080. Neither exists.

## Finished and waiting

Each branch passed every job on GitHub, on an older `main`. Each now clashes with `overnight/maker-next` in 16 to 25 files, so it has to be joined and tested again. They wait for Felipe. No row below counts them.

| Branch | Rows that would work | Change |
| --- | --- | --- |
| `overnight/ci-once`, contained in the other four | 79, 80, 81, 84, 104, 109 | 4 from none, 2 from partly |
| `overnight/meters-comfort` | 16, 85, 86, 90, and 39 together with the panel of `maker-next` | 3 from none, 2 from partly |
| `overnight/machines` | 23, 31, 32, 51 | 2 from none, 2 from Rust only |
| `overnight/hunter-placed` | 63, 64 | 1 from Rust only, 1 from partly |
| `overnight/bake-light` | 70 | 1 from Rust only |

## How to read the states

| State | Meaning |
| --- | --- |
| **Works** | A maker reaches it in a new game from `templates/starter` or in the editor without writing Rust, and a named test would fail if it broke |
| **Rust only** | It works, but only inside the mine, inside `rooms`, or by calling it from Rust |
| **Partly** | Some of it is reachable; what is missing is named |
| **None** | No code, or a type that nothing calls |

Test names are shortened where they are long; the file is always given. Paths under `starter/` are in `templates/starter/`, the others in `crates/`.

## Editor and agent

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 1 | Unreal's layout with our own design | Works | `tickora-editor/tests/window.rs`: `every_panel_is_found_by_name_in_its_place` |
| 2 | Play inside the editor | Works | `starter/tests/editor.rs`: `both_levels_play_in_the_editor_as_they_do_alone_saved_or_not` |
| 3 | Play in a window of its own | Works | `starter/tests/editor.rs`: `both_levels_play_in_a_process_of_their_own_with_the_same_hash` |
| 4 | The agent's changes appear live | Works | `tickora-editor/tests/linked.rs`: `what_the_agent_places_shows_at_once_and_the_person_takes_it_back` |
| 5 | One undo list; the agent undoes only its own last step | Works | same file: `the_agent_reads_what_the_person_moved_and_undoes_only_its_own_last_step` |
| 6 | SketchUp through an export step to glTF | Partly | glTF loads. No step, tool, guide or sample file for SketchUp anywhere in `crates`, `tools` or `docs` |
| 7 | New Project offers the horror starter and an empty room | Works | `tickora-editor/tests/menus.rs`: `a_new_project_starts_with_the_horror_game_or_an_empty_room` |
| 8 | One file for each level | Works | `tickora-project/tests/round_trip.rs`: `ten_thousand_levels_come_back_with_the_same_bytes...` |
| 9 | Terminal panel beside the 3D view | Works | `tickora-editor/tests/terminal.rs`: `the_panel_opens_a_shell_in_the_folder_of_the_project` |
| 10 | The agent can do all that a person can | Partly | 42 tools, 28 of them on projects: levels, objects, events, scripts, graphs, materials, items, meters, a new game, its package and Play (`tickora-mcp/tests/editing.rs`, `linked.rs`; `starter/tests/agent.rs`). Missing: bringing back a backup, *Snap to Grid*, one rename that all follows, some views (`docs/mcp.md`). They are built on `overnight/agent-rest`, not green yet |
| 11 | The agent asks before it deletes files or changes project settings | Works | `tickora-editor/tests/asking.rs`: `nothing_is_deleted_before_the_person_says_yes_and_undo_brings_it_back`, `a_setting_waits_for_the_person_too`; through the real server in `tickora-mcp/tests/linked.rs`. No person has answered it in a real window |
| 12 | View of what a creature sees and hears | Partly | The editor draws how far each placed creature sees and hears (`tickora-editor/src/marks.rs`, the view "Creature Senses"). It is drawn from the settings, not from what the creature senses while the game plays |
| 13 | View of what a creature plans | None | |
| 14 | Views of collision and triggers | Works | `tickora-editor/tests/views.rs`: `marks_are_drawn_over_the_level_and_go_again` |
| 15 | Frame time per effect | Works | `tickora-render/tests/frame_cost.rs`: `the_graphics_card_times_each_effect_that_is_on`; the editor's Cost view |
| 16 | A limit on frame time that can fail a test | None | `tickora-app/src/measure.rs` counts frames over 16.7 ms and never fails |
| 17 | Developer console | None | |
| 18 | Everything except Rust updates while the game runs | Partly | In the editor's Play in the 3D view, steps, scripts and many settings act at once (`starter/tests/wiring.rs`: `steps_changed_while_it_plays_act_at_once_and_details_says_what_waits`), and so do materials, pictures, models and sounds (`starter/tests/live_files.rs`: `pictures_and_materials_change_in_the_running_game_which_goes_on`). What is solid, items, meters and levels changed by another program wait. A game in its own window and the mine take nothing. **On `main` the files of assets wait too** |
| 19 | A Rust change rebuilds and returns to the same moment | None | |
| 20 | Automatic backups | Works | `tickora-editor/tests/backups.rs`: `a_killed_editor_offers_what_was_not_saved`; `tickora-editor/tests/play.rs`: `a_backup_is_made_before_each_play_and_none_when_nothing_changed`. Not tried in a real window |
| 21 | Old projects converted, with a backup and a list of changes | None | |

## Objects, areas and what the player carries

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 22 | Scripts on objects (ADR 0015) | Works | By clicks: `tickora-editor/tests/when.rs`: `a_person_makes_a_trigger_shut_a_door_put_out_a_lamp_and_play_a_sound`. As text: `starter/tests/things.rs`: `starting_again_runs_what_started_runs_and_can_be_saved` |
| 23 | Area: climb | Rust only | `tickora-physics/tests/climbing.rs`; a ladder and a ledge in `rooms` (`rooms/tests/climbs.rs`). No kind to place in the editor |
| 24 | Area: stick | None | |
| 25 | Area: zoom | None | |
| 26 | Area: hiding spot | None | |
| 27 | Area: no-go for monsters | None | The kind `area` can be placed, and nothing reads it |
| 28 | Area: checkpoint | Works | `starter/tests/saving.rs`: `a_checkpoint_saves_once_and_a_save_place_each_time_it_is_used` |
| 29 | Doors | Works | `starter/tests/things.rs`: `the_door_does_not_open_without_the_key`; `tickora-objects/tests/doors.rs` |
| 30 | Drawers, and lids | Works | `starter/tests/workshop.rs`: `a_crate_before_the_door_a_drawer_and_a_thrown_stone_that_calls_the_creature` |
| 31 | Levers | None | |
| 32 | Wheels | None | The mine's hand crank is Rust of its own (`tickora-play/src/crank.rs`) and is no wheel that follows the mouse |
| 33 | Lamps | Works | `starter/tests/shown.rs`: `a_bulb_that_is_put_out_stops_glowing_and_lighting` |
| 34 | Notes | Works | `starter/tests/things.rs`: `the_player_stands_still_while_he_reads`; `tickora-objects/tests/notes.rs` |
| 35 | Pickups: keys, items, lamp oil, loose things | Works | `starter/tests/things.rs`: `a_flask_fills_the_lamp_and_a_checkpoint_and_a_save_place_save` |
| 36 | Breakables | None | |
| 37 | Path nodes placed by hand | None | No such kind |
| 38 | Automatic path finding | Works | `starter/tests/solid.rs`: `the_creature_goes_round_a_placed_wall_and_catches_the_player`; `tickora-objects/tests/points.rs` |
| 39 | A generic meter that drives screen effects, sounds and events | Partly | A meter file moves by rules, runs a function or ends the game at a mark, and comes along into every level (`starter/tests/carried.rs`: `his_pack_his_pages_and_his_meters_come_along_into_every_level`). The editor has a panel, Meter (`tickora-editor/tests/carried.rs`), **not on `main`**. Its `shows` list (dark edges, grain, less colour, sound) and its `on_screen` word are read by nothing here; that is finished on `overnight/meters-comfort`. No meter ships in the starter |
| 40 | Inventory | Works | `starter/tests/screens.rs`: `a_bot_goes_through_every_screen_and_finds_its_setting_after_a_restart` |
| 41 | Item combining | Works | `starter/tests/screens.rs`: `a_controller_and_the_mouse_combine_and_use_and_turn_the_sheets_of_a_letter` |
| 42 | Journal pages | Works | same two tests |
| 43 | Separate levels, loaded one at a time, that remember everything | Works | `starter/tests/store_room.rs`: `he_comes_back_and_finds_the_room_as_he_left_it`; `tickora-objects/tests/away.rs` |
| 44 | Water | None | `overnight/kit` paints water into the mine's floor; that is a look, not water a maker can place |
| 45 | Swimming | None | |
| 46 | Ropes and chains | None | The solver has a distance joint (`tickora-solver/src/joint/distance.rs`); `tickora-physics` does not reach it |

## Physics

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 47 | Solid levels and a walking player who takes steps | Works | `starter/tests/solid.rs`: `the_player_steps_onto_a_low_thing_and_down_again_and_not_onto_a_high_one`. |
| 48 | Jumping and crouching | Rust only | `rooms/tests/walk.rs`: `the_round_goes_up_the_stair_down_the_drop_and_back_through_the_passage`. The starter sets the jump to zero in `src/tuning.rs` |
| 49 | Grab, drag and throw | Works | `starter/tests/workshop.rs`: `the_left_button_holds_a_crate_the_wheel_moves_it_and_the_right_one_throws_it` |
| 50 | Noise from impacts, heard by creatures | Works | `starter/tests/workshop.rs`, first test; `tickora-objects/tests/holding.rs`: `a_crate_is_picked_up_carried_and_thrown_and_its_blow_is_heard` |
| 51 | Pushing by walking, standing and riding on things, lifts | Rust only | `tickora-physics/tests/riding.rs`; crates and a lift in `rooms` (`rooms/tests/climbs.rs`). The starter does not switch it on, and no lift can be placed |
| 52 | Carts and trolleys | None | |

Climbing is row 23, levers and wheels rows 31 and 32, breakables row 36.

## Graphs

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 53 | A graph saved as a text file that is the graph | Partly | The file and its runner work in the starter: `tickora-objects/tests/graphs.rs`, `starter/tests/graphs.rs`. An agent reads and writes one (`tickora-mcp/tests/editing.rs`: `an_agent_writes_a_shared_script_and_a_graph`). No panel draws one |
| 54 | Whole objects and a full game without Rust | None | Events by clicks and scripts cover what happens in a level. The rules of the game are still Rust in each game's `src` |
| 55 | Live debugging | None | |
| 56 | Construction scripts | None | |
| 57 | Reusable functions and macros | None | |
| 58 | Menu and HUD graphs | None | |

## Characters and creatures

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 59 | Characters with a skeleton from glTF | Works | A placed `animated_mesh` plays the animations of its file, and events start, stop and hear them: `starter/tests/hanging_room.rs`: `the_bundle_shrinks_from_who_comes_near_and_calms_down_with_the_same_hash_everywhere`; dropped into the 3D view: `tickora-editor/tests/content.rs`: `a_model_with_animations_is_dropped_in_as_one_that_moves`. It is not solid, and a placed creature still wears the look of the starter |
| 60 | FBX | None | Refused by name: `tickora-assets/tests/bad_input.rs` |
| 61 | Blending of animations | Works | The setting *Fade*: `tickora-objects/tests/animations.rs`: `one_animation_goes_over_into_the_next_and_never_jumps`. Two animations at once, for walking and turning, only from Rust (`tickora-render/tests/skin.rs`) |
| 62 | State machines, drawn as a graph | None | |
| 63 | Behaviour trees as a graph or as text | Rust only | A tree type and the hunter's tree as Rust constants (`tickora-play/src/tree.rs`, `hunter.rs`), used by the mine. No file, no graph |
| 64 | A ready-made hunter with settings | Partly | A placed creature has twenty settings and the older mind (`tickora-objects/src/creature.rs` runs `Stalker`). The hunter is used only by the mine (`tickora-play/tests/hunter.rs`) |

## Picture

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 65 | Particles | None | |
| 66 | Decals | Works | Placed from the editor's Add menu (`tickora-editor/tests/menus.rs`: `the_ground_menu_adds_every_kind_that_games_play_where_the_click_was`) and drawn (`tickora-level/tests/decals.rs`). No test plays a game with one |
| 67 | Glass | None | The material file accepts the word and draws it solid, with the note "glass is not built yet" (`tickora-render/src/surface.rs`) |
| 68 | Cut-out materials | Works | `tickora-render/tests/materials.rs`: `a_cut_out_shows_what_is_behind_its_holes_and_nothing_else`; reached through a material file (`tickora-editor/tests/outside.rs`) |
| 69 | Glowing materials | Works | `tickora-render/tests/materials.rs`: `glow_shows_in_a_black_room_with_its_set_brightness` |
| 70 | Baked light with bounces | Rust only | The baker is in `tickora-render/src/bake.rs`; only the mine bakes and reads a file (`tickora-mine/examples/bake_light.rs`, `src/look/bounce.rs`). No level made in the editor can be baked |
| 71 | Very basic mirrors and reflections | None | `mirror` and `reflection` are reserved words of the material file |
| 72 | Materials of metal and roughness, made with textures and sliders | Works | `tickora-editor/tests/material.rs`: a material is opened, changed with a slider, undone and saved by clicks; an agent does the same (`tickora-mcp/tests/editing.rs`). Play keeps the materials it began with |

## Sound

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 73 | Echo zones | Works | The kind `echo_zone`: `starter/tests/things.rs`: `steps_ring_inside_an_echo_zone_and_the_state_of_the_game_does_not_know`; the ring is measured in `tickora-audio/tests/echo.rs`: `an_echo_falls_by_sixty_decibels_in_the_time_the_zone_asks_for`. No level of the starter has one, and nobody has listened yet |
| 74 | Music that reacts | Works | A text file of layers that the level names: `tickora-assets/tests/music.rs`: `a_text_file_sets_the_layers_the_tempo_and_the_times`; `tickora-audio/tests/music.rs`: `a_hunt_brings_its_layer_in_on_the_very_sample_of_the_next_beat`; `tickora-objects/tests/echoing.rs`: `the_mood_follows_the_creature_and_the_level_names_its_music`. The starter plays it and brings none, no test plays a whole game with one, and long pieces are held in memory |
| 75 | Mixer with sliders | Partly | Groups with a gain each in Rust (`tickora-audio/src/graph.rs`). A player has one slider, Volume (`starter/src/screens.rs`) |
| 76 | 3D sound for headphones | None | Left, right, distance and muffling only (`tickora-audio/src/mixer.rs`, `pan_gains`) |
| 77 | Sounds put together in a settings panel | Partly | A placed sound has loop, loudness, reach and volume in Details. Variations and the choice among takes exist only in Rust (`tickora-audio/src/bank.rs`) |

## Text, accessibility and controls

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 78 | Translations | Works | One text file for each language: `starter/tests/screens.rs`: `the_language_is_changed_in_the_settings_and_kept_and_never_changes_the_hash`. The mine still keeps its words in Rust |
| 79 | Subtitles and captions | None | |
| 80 | Any font | Partly | One font, baked before the build by `tools/font_bake/bake_font.py` into `tickora-app/assets/type.bin`. A maker cannot name another |
| 81 | European letters | Partly | The baked list is ASCII, the Spanish letters and Ø |
| 82 | Chinese, Japanese, Korean and Arabic | None | |
| 83 | Remap any key | Works | `starter/tests/window.rs`: `the_controls_are_changed_with_a_controller_alone_and_kept_for_the_next_start` |
| 84 | Text size | None | |
| 85 | Colour-blind modes | None | |
| 86 | Less camera shake and head movement | None | |
| 87 | The whole world saved in one call | Works | `tickora-core/tests/save.rs`: `a_save_from_any_tick_goes_on_the_same_in_a_fresh_process`; `starter/tests/saving.rs` |
| 88 | Any controller | Works | `starter/tests/window.rs`: `a_controller_walks_at_the_speed_of_its_stick_and_the_run_replays`. The tests feed made-up devices; no real controller was tried. Off unless built with `--features controllers` |
| 89 | Steam Input | None | |
| 90 | A crash leaves a folder with log, PC details and session | Partly | A log file and a hook for crashes (`tickora-app/src/report.rs`, `run.rs`), and saved sessions. Not one folder, no PC details |

## Shipping, mods, files and learning

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 91 | A game as an `.exe` plus pack files | Partly | `tools/package/package.py` makes an archive with loose folders. The pack format has tests (`tickora-assets/tests/pack.rs`) and no game opens one. On GitHub a package plays on Windows and Linux without Rust (`.github/workflows/package.yml`) |
| 92 | Optional encryption with a key per game | None | |
| 93 | Games on Windows and Linux | Works | CI builds and tests both |
| 94 | The editor on Windows and Linux | Works | The `editor` part of CI runs on both |
| 95 | Games on Steam Deck | None | Never tried |
| 96 | The editor as a zip; games without Rust | None | Every game is a Rust crate that is built with cargo |
| 97 | The real editor for players | None | Follows from 96 |
| 98 | A mods folder and custom stories | None | |
| 99 | glTF and GLB models | Works | `tickora-render/tests/import.rs`: `a_gltf_finds_its_data_and_pictures_beside_it_and_in_data_addresses` |
| 100 | `.blend` through the installed Blender | None | Refused by name |
| 101 | OBJ | None | Refused by name |
| 102 | PNG and JPG | Works | `tickora-render/tests/import.rs`: `a_picture_inside_the_file_comes_with_the_mesh` |
| 103 | WAV, OGG, MP3 and FLAC | Works | `tickora-audio/tests/import.rs`: `ogg_mp3_and_flac_become_48_khz_stereo_with_each_tone_on_its_side` |
| 104 | TTF and OTF | None | See 80 |
| 105 | CSV tables | None | The one CSV reader is for a layout of pieces (`tickora-assets/src/layout.rs`) |
| 106 | A website with a written guide | Partly | The guide is `docs/making-a-game.md`. The repository has no site |
| 107 | A sample room per feature that is also a test | Partly | Seven levels in the starter with tests (`cellar`, `small_room`, `store_room`, `workshop`, `hanging_room`, `graph_room`, `empty_room`) and the game `rooms`. Not one for each feature |
| 108 | A timeline window for cutscenes | None | `tickora-play/src/timeline.rs` is a list of cues for Rust, not a window |
| 109 | Simple shapes for building rooms, with holes cut in them | None | Rooms are made of placed wall models |

Files are found when another program puts them into the project's folder (`tickora-editor/tests/content.rs`: `a_texture_cannot_be_placed_but_a_model_copied_into_the_folder_can`). Dropping a file onto the editor's window does nothing: no code reads dropped files.

Not counted, because the answers page does not list it: people from a small text file, which Felipe added later ([people-maker.md](people-maker.md)). No code on `main`.

## Decisions that are Felipe's

The answers page leaves these to him. Nothing is chosen here.

- The order of the ROADMAP, which "gets its own set of questions, when Felipe says he is ready". The order below is a proposal for agents, not that answer.
- Whether the three new tools of the mine stay, once bots have shown whether they are usable.
- Approving 1.0.0.

One more came up while reading and Felipe has answered it: the rules of a level live in the engine, and one program plays any project folder (ADR 0024). It is not built.

## What to build, in order

A proposal. What others stand on comes first, then what a stranger making a small horror game would miss soonest; size breaks ties. Sizes are rough guesses in agent sessions of about 80 turns, made without building anything.

**Built since this list was made:** item 25. **Finished on a branch, waiting for Felipe:** items 4 to 11, 21, 23, 24 and the pushing and lifts of 30, see "Finished and waiting". **Nearly built:** item 26, on `overnight/agent-rest`. **Being built now, not in the list:** the look of the mine. The lanes and the paragraph under the table are from before these branches.

Lanes say who may work at the same time. Two items in the same lane touch the same files and go one after the other; items in different lanes can be built together.

| Lane | Files | Free when |
| --- | --- | --- |
| G | a new crate for graphs, `tickora-script` | now |
| T | `tickora-app`: `font.rs`, `settings.rs`, `screens.rs`, `front.rs` | now |
| A | `tickora-audio` | now |
| P | `tickora-physics` | now |
| I | `tickora-assets/src/set.rs`, `tickora-render/src/import.rs` | now |
| O | `tickora-objects`, `tickora-project/src/engine_kinds.rs`, `templates/starter/src` | now |
| E | `tickora-editor`, `tickora-level`, `tickora-mcp` | now |
| R | `tickora-render/src/renderer` | `overnight/mine-lamps` is merged; one item at a time, as the ROADMAP says |
| S | `tools/package`, `tickora-assets/src/pack.rs`, `.github/workflows` | now |

| # | Item (rows above) | Lane | After | Size | A check somebody can run |
| --- | --- | --- | --- | --- | --- |
| 1 | The rules of a level move from the template into the engine, and one program plays any project folder (54, 96) | O | none | 4 | A folder with only `tickora.json`, levels and assets is played by a ready-built program, and the hashes of the starter's scenarios do not change |
| 2 | The panel that draws and edits a graph (53) | E, G | none | 4 | The door scare of `docs/design/graphs.md` is built with clicks alone and runs |
| 4 | The hunter and its tree for placed creatures, the tree as a text file (63, 64) | O | none | 3 | A placed creature with the hunter's settings combs a room in a starter level; `tickora-play/tests/hunter.rs` still passes |
| 5 | Levers and wheels that follow the mouse (31, 32) | O, P | 4 | 2 | In the workshop a wheel of three turns stops at both ends and a lever opens a door |
| 6 | The meter shown: bar, screen effects, sound, a sample in the starter (39) | O, T | none | 2 | A health meter in the starter darkens the edges as it falls; a picture test sees it |
| 7 | Simple shapes for rooms, with holes cut in them (109) | E | materials panel | 4 | A room is made of boxes in the editor, a doorway is cut, and the player walks through it |
| 8 | Any font from a TTF or OTF, all European letters (80, 81, 104) | T | none | 2 | A font file named in `tickora.json` draws "Ångström, où, Łódź" in the title |
| 9 | Subtitles and captions (79) | T | 8 | 2 | A placed sound with a line shows it while it plays, in the chosen language |
| 10 | Text size, colour-blind modes, less shake (84, 85, 86) | T | 8 | 2 | Three new settings in the starter, each changing a stored picture |
| 11 | Climb areas and ladders (23) | P, O | 5 | 2 | The check of step 26 in `docs/design/physics.md`: up, down, from above, blocked halfway |
| 12 | Hiding spots, no-go areas and path nodes by hand (26, 27, 37) | O | 4 | 2 | A creature never enters a no-go box and does not find a player in a hiding spot it has not seen him enter |
| 13 | Breakables (36) | O, P | 5 | 2 | A thrown bottle breaks, is heard, and stays broken after a load |
| 14 | A slider for each group of the mixer (75) | A, T | 10 | 1 | Music and effects sliders in the starter change the loudness that `tickora_listen` reports |
| 17 | 3D sound for headphones (76) | A | 14 | 3 | A sound behind the listener differs from the same sound in front |
| 18 | Particles (65) | R | mine lamps | 3 | Dust in a lamp's beam in a starter level, with its frame time |
| 19 | Glass (67) | R | 18 | 2 | A material with `"drawn": "glass"` shows what is behind it |
| 20 | Very basic mirrors and reflections (71) | R | 19 | 3 | A mirror on a wall shows the lamp opposite |
| 21 | Baked light for any level (70) | E | 7 | 3 | A command bakes a starter level and the played picture is brighter in the corners |
| 22 | Pack files inside packages, then encryption (91, 92) | S | packages | 2 | A packaged starter has no loose asset folder and still plays; with a key, the pack cannot be read without it |
| 23 | A crash folder with PC details (90) | T | none | 1 | A game stopped by force leaves one folder with log, graphics card and session |
| 24 | A limit on frame time that fails a test (16) | T | none | 1 | `--measure` with a limit exits with an error when a frame is slower |
| 25 | Automatic backups, and the agent asks first (11, 20) | E | materials panel | 2 | A level saved ten times has earlier copies; a tool that deletes a file waits for a click |
| 26 | The agent's missing tools (10) | E | 25 | 2 | An agent makes an item and a meter and starts Play, in a linked test |
| 27 | Everything reloads while the game runs, also in its own window (18) | T, E | 1 | 3 | A material changed while a game plays in its window is seen without a restart |
| 28 | OBJ, `.blend`, CSV tables, dropping files onto the window, the SketchUp step (6, 100, 101, 105) | I | none | 3 | Each kind dropped into the folder is listed and can be placed |
| 29 | FBX (60) | I | 28 | 3 | A rigged FBX loads with its clips |
| 30 | Pushing, riding, lifts; jump and crouch in the starter (48, 51) | P | 11 | 2 | The check of step 28 in the design |
| 31 | Ropes and chains, carts and trolleys (46, 52) | P | 30 | 3 | A cart rolls on rails and a hanging chain swings and comes to rest |
| 32 | Water and swimming (44, 45) | P, R | 20, 31 | 4 | The player swims across a flooded room and a meter for air falls under water |
| 33 | Views of what a creature senses and plans while playing (12, 13) | E | 4 | 2 | The editor draws the hunter's target while a game plays |
| 34 | Graphs: functions, construction scripts, debugging, menus and HUD (55 to 58) | G | 2 | 6 | The checks of steps 21.1 to 21.6 in `roadmap-draft.md` |
| 35 | State machines as a graph (62) | G | 2 | 3 | A placed creature goes from walk to run by a graph |
| 36 | The timeline window (108) | E | 34, 35 | 3 | A camera and a sound follow two tracks in a starter level |
| 37 | Developer console (17) | T | 27 | 2 | A key opens it in a debug build and it is absent in a package |
| 38 | Old projects converted (21) | E | file formats at rest | 2 | A level of an older format opens, with a backup and a list |
| 39 | A Rust change returns to the same moment (19) | T | 27 | 3 | A changed constant is seen at the same tick after the rebuild |
| 40 | The editor as a zip, mods folder and custom stories (96, 97, 98) | S | 1, 22, 34 | 4 | An unpacked zip on a computer without Rust opens the editor and plays a story from the mods folder |
| 41 | The website, and a sample room for each feature (106, 107) | none | all along | 3 | Each feature above names a level that a test plays |
| 42 | Steam Input and the Steam Deck (89, 95) | S | 22, a real Deck | 2 | Felipe's, with the device |

Without any of the branches in flight being merged, six agents can start today without meeting: item 2 (lane G), item 8 (T), item 17 (A; 14 has a small part in T), item 11's physics half or item 30 (P), item 28 (I), and item 23 or 24 after item 3 in lane T. Lanes E, R and S open as their branches are merged.

## Unproved

Each of these needs something run, which was not allowed while this was written.

| Question | Command |
| --- | --- |
| Do the tests named above pass? | Answered: run 52393625738, every job green |
| Does a decal placed in a starter level show in the played game? | Place one in `small_room`, then `cargo run --release -- --start small_room` in a new game |
| Does a package made on `main` run on a computer without Rust? | `gh workflow run package.yml --ref main` |
| Is the list of tools really 42? | `cargo test -p tickora-mcp --test session tools_list_exposes_every_tool_with_object_schemas` |
| Does a real controller work? | `cargo run --release -p coal-mine --features controllers`, with one plugged in |
| Are the senses of a creature drawn while a game plays in the view? | `cargo editor` in a new game, the view "Creature Senses", then Play |
| Does the mine reach 30 frames a second at 1920x1080 on a GTX 1080? | `cargo run --release -p coal-mine -- --measure 60` on that card |
| Are the sizes above right? | Unknown until an item is built |
