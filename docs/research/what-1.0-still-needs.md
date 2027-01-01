# What 1.0 still needs

Every feature of [engine-1.0-answers.md](engine-1.0-answers.md), without the eight moved after 1.0, and its true state on `main`. First written by a checker who built none of it, from the code and the tests, not from design pages or older lists. Rows were read again each time finished branches were joined, the last time with the rest of what an agent can do in the editor: rows 12, 13, 26, 27, 37, 48 and 53.

## Summary

- **109 features** once every line of the answers page is split. **83 work for a maker without Rust, none only in the mine or only from Rust, 9 work partly, 17 are not there.** Features differ much in size, so this is no measure of the work left.
- **How it was counted:** the third column of the 109 numbered rows below, one row for one feature.
- The strong part is the one a maker touches first: the editor, placed objects with events and scripts, doors, drawers, notes, the pack and journal, several levels that remember, saving, grabbing and throwing, an agent working in the open editor.
- The weak parts are whole areas with nothing in them: graphs (3 of 6 missing), text and accessibility (1 of 9 missing).
- **No test was run on this computer for this page.** The states are read from the code and from the name and body of a test. On GitHub every job passed on `main` with fonts, machines, meters, the placed hunter and baked light (run 52749115433 on 791c2689), on Windows and Linux.
- The rules that make a level playable are still in the template, not in the engine: `templates/starter/src/cellar.rs`, `level.rs` and `things.rs`, about 2,000 lines that every new game copies. So "without Rust" means today "without writing Rust": a maker still installs Rust and builds. The editor as a zip, mods and custom stories all wait for that to change.
- Beside the engine, 1.0.0 needs a game worth 5 USD and a frame time measured on a real GTX 1080. Neither exists.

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
| 10 | The agent can do all that a person can | Partly | 46 tools, 31 of them on projects: levels, objects, events, scripts, graphs, materials, items, meters, backups, one rename that all follows, a grid, every view, a new game, its package and Play (`tickora-mcp/tests/editing.rs`, `linked.rs`, `rest.rs`; `starter/tests/agent.rs`). `docs/mcp.md` lists every action of the editor beside its tool, and what stays with the person on purpose. *Bake Light* has no tool: an agent runs the program `bake_light`. It cannot bake light |
| 11 | The agent asks before it deletes files or changes project settings | Works | `tickora-editor/tests/asking.rs`: `nothing_is_deleted_before_the_person_says_yes_and_undo_brings_it_back`, `a_setting_waits_for_the_person_too`; through the real server in `tickora-mcp/tests/linked.rs`. No person has answered it in a real window |
| 12 | View of what a creature sees and hears | Works | While the game plays in the editor, also for an agent: what it sees by which light, what it heard last and how far each noise carries. `tickora-objects/tests/minds.rs`: `it_says_why_it_does_not_see_him`; `starter/tests/minds.rs`: `an_agent_reads_and_sees_the_same_and_changes_nothing`. "Creature Senses" draws the settings of a level that does not play. The mine does not tell its minds |
| 13 | View of what a creature plans | Works | Its target, its way, what it does and why. `starter/tests/minds.rs`: `the_editor_draws_where_the_hunter_goes_while_the_game_plays_and_changes_nothing` |
| 14 | Views of collision and triggers | Works | `tickora-editor/tests/views.rs`: `marks_are_drawn_over_the_level_and_go_again`; for an agent `tickora-mcp/tests/rest.rs`: `every_view_of_the_editor_is_a_picture_of_its_own` |
| 15 | Frame time per effect | Works | `tickora-render/tests/frame_cost.rs`: `the_graphics_card_times_each_effect_that_is_on`; the editor's Cost view |
| 16 | A limit on frame time that can fail a test | Works | `--measure` with `--limit` ends with an error when the slowest 1% is above it (`tickora-app/src/run.rs`: `a_measured_game_above_its_limit_ends_with_an_error`) |
| 17 | Developer console | Works | `starter/tests/console.rs`: `a_meter_a_script_and_an_object_follow_the_console_and_the_recording_replays`, `he_flies_through_walls_goes_to_an_object_and_lands`. Left out: `tickora-app/src/console.rs`: `a_console_that_was_left_out_hears_shows_and_changes_nothing`; `tests/tools/test_package.py`: `test_the_console_stays_out_unless_the_project_asks_for_it_and_is_then_told`. No person has typed in it in a real window |
| 18 | Everything except Rust updates while the game runs | Partly | In the editor's Play in the 3D view, steps, scripts and many settings act at once (`starter/tests/wiring.rs`: `steps_changed_while_it_plays_act_at_once_and_details_says_what_waits`), and so do materials, pictures, models and sounds (`starter/tests/live_files.rs`: `pictures_and_materials_change_in_the_running_game_which_goes_on`). What is solid, items, meters and levels changed by another program wait. A game in its own window and the mine take nothing. |
| 19 | A Rust change rebuilds and returns to the same moment | None | |
| 20 | Automatic backups | Works | `tickora-editor/tests/backups.rs`: `a_killed_editor_offers_what_was_not_saved`; `tickora-editor/tests/play.rs`: `a_backup_is_made_before_each_play_and_none_when_nothing_changed`. Not tried in a real window |
| 21 | Old projects converted, with a backup and a list of changes | Works | The editor asks and shows the list (`tickora-editor/tests/old_projects.rs`: `a_no_opens_nothing_and_changes_nothing`, `a_yes_converts_opens_and_shows_what_changed`), an agent gets the same (`tickora-mcp/tests/old_projects.rs`), and so does the command `convert_project`. An old starter is won after it by the way it always had (`starter/tests/old_project.rs`); a second conversion changes nothing and the backup brings back the same bytes (`tickora-project/tests/old_projects.rs`) |

## Objects, areas and what the player carries

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 22 | Scripts on objects (ADR 0015) | Works | By clicks: `tickora-editor/tests/when.rs`: `a_person_makes_a_trigger_shut_a_door_put_out_a_lamp_and_play_a_sound`. As text: `starter/tests/things.rs`: `starting_again_runs_what_started_runs_and_can_be_saved` |
| 23 | Area: climb | Works | The kinds `ladder` and `ledge`: `starter/tests/machine_room.rs`; `tickora-physics/tests/climbing.rs`; a ladder and a ledge in `rooms` (`rooms/tests/climbs.rs`). |
| 24 | Area: stick | Works | The kind `stick_area`: `starter/tests/socket_room.rs`: `a_crate_snaps_into_the_socket_opens_the_gate_and_the_player_gets_out` |
| 25 | Area: zoom | Works | The kind `zoom_area`: `starter/tests/socket_room.rs`: `the_view_comes_near_the_plate_looks_at_it_and_goes_back`, `a_pointer_presses_a_button_puts_a_fuse_in_and_pulls_a_lever_near_a_zoom_area` |
| 26 | Area: hiding spot | Works | `tickora-objects/tests/hiding.rs`: `a_creature_does_not_find_a_player_it_did_not_see_hide`; `starter/tests/hiding_room.rs` |
| 27 | Area: no-go for monsters | Works | `tickora-objects/tests/hiding.rs`: `no_creature_enters_a_no_go_area_though_it_hunts_through_it` |
| 28 | Area: checkpoint | Works | `starter/tests/saving.rs`: `a_checkpoint_saves_once_and_a_save_place_each_time_it_is_used` |
| 29 | Doors | Works | `starter/tests/things.rs`: `the_door_does_not_open_without_the_key`; `tickora-objects/tests/doors.rs` |
| 30 | Drawers, and lids | Works | `starter/tests/workshop.rs`: `a_crate_before_the_door_a_drawer_and_a_thrown_stone_that_calls_the_creature` |
| 31 | Levers | Works | `tickora-objects/tests/machines.rs`, `starter/tests/machine_room.rs` |
| 32 | Wheels | Works | `tickora-objects/tests/machines.rs`: `a_valve_of_two_turns_opens_against_the_clock_and_stops_at_both_ends`; `starter/tests/machine_room.rs` |
| 33 | Lamps | Works | `starter/tests/shown.rs`: `a_bulb_that_is_put_out_stops_glowing_and_lighting` |
| 34 | Notes | Works | `starter/tests/things.rs`: `the_player_stands_still_while_he_reads`; `tickora-objects/tests/notes.rs` |
| 35 | Pickups: keys, items, lamp oil, loose things | Works | `starter/tests/things.rs`: `a_flask_fills_the_lamp_and_a_checkpoint_and_a_save_place_save` |
| 36 | Breakables | Works | Bottles, crates and boards break by a blow, a creature or a function, and stay broken: `tickora-objects/tests/breaking.rs`, `starter/tests/breaking_room.rs` |
| 37 | Path nodes placed by hand | Works | `tickora-objects/tests/hiding.rs`: `a_creature_walks_its_nodes_in_their_order_and_passes_over_one_that_is_off` |
| 38 | Automatic path finding | Works | `starter/tests/solid.rs`: `the_creature_goes_round_a_placed_wall_and_catches_the_player`; `tickora-objects/tests/points.rs` |
| 39 | A generic meter that drives screen effects, sounds and events | Works | A meter file moves by rules, runs a function or ends the game at a mark, comes along into every level, changes the picture, is heard, and is drawn if its file says so (`starter/tests/meters.rs`). The editor has a panel, Meter (`tickora-editor/tests/carried.rs`). A sample and a part of the guide are there |
| 40 | Inventory | Works | `starter/tests/screens.rs`: `a_bot_goes_through_every_screen_and_finds_its_setting_after_a_restart` |
| 41 | Item combining | Works | `starter/tests/screens.rs`: `a_controller_and_the_mouse_combine_and_use_and_turn_the_sheets_of_a_letter` |
| 42 | Journal pages | Works | same two tests |
| 43 | Separate levels, loaded one at a time, that remember everything | Works | `starter/tests/store_room.rs`: `he_comes_back_and_finds_the_room_as_he_left_it`; `tickora-objects/tests/away.rs` |
| 44 | Water | Works | The kind `water`: it slows, floats things, puts out lamps, rises and sinks, mirrors the room: `tickora-objects/tests/water.rs`, `tickora-render/tests/water.rs`, `starter/tests/flooded_room.rs` |
| 45 | Swimming | Works | `starter/tests/flooded_room.rs`: `a_bot_wades_swims_dives_and_climbs_out_of_the_flooded_room`, `who_stays_under_runs_out_of_air` |
| 46 | Ropes and chains | Works, on `overnight/ropes` | `docs/design/ropes-and-carts.md`; tests `ropes.rs` in `tickora-physics`, `ropes_and_carts.rs` in `tickora-objects`, `rail_room.rs` in the starter. Wheels, levers and scripts wind them: `a_wheel_winds_a_rope_which_holds_or_turns_the_wheel_back`. Nobody climbs them |

## Physics

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 47 | Solid levels and a walking player who takes steps | Works | `starter/tests/solid.rs`: `the_player_steps_onto_a_low_thing_and_down_again_and_not_onto_a_high_one`. |
| 48 | Jumping and crouching | Works | `starter/tests/jump_and_crouch.rs`: `the_scenario_of_the_drop_room_passes`, `no_creature_sees_him_over_what_he_crouches_behind` |
| 49 | Grab, drag and throw | Works | `starter/tests/workshop.rs`: `the_left_button_holds_a_crate_the_wheel_moves_it_and_the_right_one_throws_it` |
| 50 | Noise from impacts, heard by creatures | Works | `starter/tests/workshop.rs`, first test; `tickora-objects/tests/holding.rs`: `a_crate_is_picked_up_carried_and_thrown_and_its_blow_is_heard` |
| 51 | Pushing by walking, standing and riding on things, lifts | Works | The kind `lift` and `pushes_things` of a level: `starter/tests/machine_room.rs`; `tickora-physics/tests/riding.rs`; crates and a lift in `rooms` (`rooms/tests/climbs.rs`). |
| 52 | Carts and trolleys | Works, on `overnight/ropes` | The same. A cart cannot be towed or coupled |

Climbing is row 23, levers and wheels rows 31 and 32, breakables row 36.

## Graphs

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 53 | A graph saved as a text file that is the graph | Works | The file and its runner work in the starter: `tickora-objects/tests/graphs.rs`, `starter/tests/graphs.rs`. An agent reads and writes one (`tickora-mcp/tests/editing.rs`: `an_agent_writes_a_shared_script_and_a_graph`), and the Graph panel draws it: `tickora-editor/tests/graph.rs`, `the_door_scare_is_built_with_the_mouse_alone` |
| 54 | Whole objects and a full game without Rust | None | Events by clicks and scripts cover what happens in a level. The rules of the game are still Rust in each game's `src` |
| 55 | Live debugging | Partly | In the editor's Play: what ran, values, marks on lines and boxes, go on, next line, line before, next tick (`starter/tests/live_debugging.rs`: `a_maker_clicks_a_line_and_the_game_stands_there_and_goes_on_as_he_says`, `values_are_seen_and_changed_while_the_game_plays_by_the_recorded_road`), and for an agent (`an_agent_marks_a_line_steps_reads_and_changes_values_through_its_tools`). Step over a function (`a_maker_steps_over_a_function_that_a_line_calls`), marks in the Graph panel (`tickora-editor/tests/graph.rs`: `a_right_click_marks_a_box_and_takes_the_mark_away_again`; `a_stop_at_a_box_opens_its_graph_and_shows_where_the_game_stands`), marks for a game that an agent plays alone (`a_mark_ends_the_steps_of_an_agent_that_plays_alone_and_changes_no_hash`). Missing: Play in Window (`docs/design/live-debugging.md`) |
| 56 | Construction scripts | None | |
| 57 | Reusable functions and macros | Works | Functions take up to six values and give one, in a level or for every level (`tickora-objects/tests/graph_functions.rs`: `a_function_of_every_level_gets_its_lamp_and_door_and_keeps_them_while_it_waits`, `what_a_function_gives_is_asked_by_a_graph_and_by_a_script`, `a_function_that_runs_itself_is_stopped_however_it_does_it`); chosen boxes become one (`tickora-editor/tests/graph.rs`: `chosen_boxes_become_a_function_that_is_opened_and_renamed_with_its_caller`), also for an agent (`tickora-mcp/tests/editing.rs`). No separate macros: a box that waits until a function is done does their work (`docs/design/graphs.md`) |
| 58 | Menu and HUD graphs | None | |

## Characters and creatures

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 59 | Characters with a skeleton from glTF | Works | A placed `animated_mesh` plays the animations of its file, and events start, stop and hear them: `starter/tests/hanging_room.rs`: `the_bundle_shrinks_from_who_comes_near_and_calms_down_with_the_same_hash_everywhere`; dropped into the 3D view: `tickora-editor/tests/content.rs`: `a_model_with_animations_is_dropped_in_as_one_that_moves`. It is not solid. A placed creature wears one too, named by its `model` |
| 60 | FBX | None | Refused by name: `tickora-assets/tests/bad_input.rs` |
| 61 | Blending of animations | Works | The setting *Fade*: `tickora-objects/tests/animations.rs`: `one_animation_goes_over_into_the_next_and_never_jumps`. Two animations at once, for walking and turning, only from Rust (`tickora-render/tests/skin.rs`) |
| 62 | State machines, drawn as a graph | None | |
| 63 | Behaviour trees as a graph or as text | Works | A text file named by the creature's `tree`, a mistake told with its line: `tickora-play/src/tree.rs`, `tickora-play/tests/hunter.rs`, `starter/tests/follower.rs`: `a_creature_with_the_hunters_mind_and_the_shipped_tree_hunts_in_a_level`. No graph |
| 64 | A ready-made hunter with settings | Works | `mind` of a placed creature is `simple` or `hunter`, with the hunter's numbers as settings: `tickora-objects/tests/creatures.rs` and the same test of the starter. One walks its round in `hunting_room`: `starter/tests/hunting_room.rs`: `the_hunter_finds_him_loses_him_searches_and_goes_back_to_its_round` |

## Picture

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 65 | Particles | Works | Dust, smoke, steam, sparks, drips and embers, placed in the editor: `starter/tests/dust_room.rs`: `dust_is_seen_in_the_beam_of_the_lamp`; `tickora-render/tests/particles.rs` |
| 66 | Decals | Works | Placed from the editor's Add menu (`tickora-editor/tests/menus.rs`: `the_ground_menu_adds_every_kind_that_games_play_where_the_click_was`) and drawn (`tickora-level/tests/decals.rs`). The starter's `stone_hall` has soot and hands: `starter/tests/stone_hall.rs`: `soot_and_hands_are_seen_on_the_walls_of_the_game` |
| 67 | Glass | Works | `tickora-render/tests/glass.rs`: `glass_shows_the_wall_behind_it_in_its_own_colour`, `two_panes_give_the_predicted_colour_from_both_sides`; `starter/tests/glass_room.rs`: `the_room_behind_the_glass_wall_is_seen_through_it`. The room it mirrors is only its soft light, and no graphics card has timed it ([glass.md](../design/glass.md)) |
| 68 | Cut-out materials | Works | `tickora-render/tests/materials.rs`: `a_cut_out_shows_what_is_behind_its_holes_and_nothing_else`; reached through a material file (`tickora-editor/tests/outside.rs`) |
| 69 | Glowing materials | Works | `tickora-render/tests/materials.rs`: `glow_shows_in_a_black_room_with_its_set_brightness` |
| 70 | Baked light with bounces | Works | The starter's `stone_hall` has it: `starter/tests/stone_hall.rs`: `the_hall_is_lighter_with_its_baked_light_than_without`. *Bake Light* in the editor (`tickora-editor/tests/light.rs`), the command `bake_light` (`tickora-level/tests/baking.rs`), and the starter draws the file (`starter/tests/light.rs`) |
| 71 | Very basic mirrors and reflections | Works | A material: `starter/tests/mirror_room.rs`: `the_mirror_on_the_wall_shows_the_lamp_opposite`; `tickora-render/tests/mirrors.rs`. One plane in a picture; the player has no body in it; metal and glass still mirror only soft light |
| 72 | Materials of metal and roughness, made with textures and sliders | Works | `tickora-editor/tests/material.rs`: a material is opened, changed with a slider, undone and saved by clicks; an agent does the same (`tickora-mcp/tests/editing.rs`). Play keeps the materials it began with |

## Sound

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 73 | Echo zones | Works | The kind `echo_zone`: `starter/tests/things.rs`: `steps_ring_inside_an_echo_zone_and_the_state_of_the_game_does_not_know`; the ring is measured in `tickora-audio/tests/echo.rs`: `an_echo_falls_by_sixty_decibels_in_the_time_the_zone_asks_for`. The starter's `stone_hall` has one: `starter/tests/stone_hall.rs`: `his_steps_ring_in_the_hall_and_not_in_the_small_room`. Nobody has listened yet |
| 74 | Music that reacts | Works | A hunt in the starter's `hunting_room` is played and its music measured: `starter/tests/hunting_room.rs`: `the_music_has_another_layer_in_a_hunt_and_is_louder_the_nearer_the_danger`. A text file of layers that the level names: `tickora-assets/tests/music.rs`: `a_text_file_sets_the_layers_the_tempo_and_the_times`; `tickora-audio/tests/music.rs`: `a_hunt_brings_its_layer_in_on_the_very_sample_of_the_next_beat`; `tickora-objects/tests/echoing.rs`: `the_mood_follows_the_creature_and_the_level_names_its_music`. Its two layers are blows that were there already, no music was chosen, and nobody has listened yet. Long pieces are held in memory |
| 75 | Mixer with sliders | Works | A player of a new game has Volume, Music, Effects and Voices (`starter/src/screens.rs`): `starter/tests/mix.rs`: `the_sliders_change_their_own_sounds_and_no_others`; music and its own slider in `tickora-audio/tests/levels.rs`; an agent hears a mix with `tickora_listen` (`tickora-mcp/tests/mixer.rs`). The starter brings no music and no voice |
| 76 | 3D sound for headphones | Works | A setting of the player, off at first. `tickora-audio/tests/headphones.rs`: `a_sound_behind_differs_from_the_same_sound_in_front_only_with_headphones_on`, and above against below; the starter: `starter/tests/mix.rs`: `with_headphones_on_a_sound_overhead_changes_as_the_player_looks_up`. One model of a head for everybody, and nobody has listened yet (`docs/design/headphones.md`) |
| 77 | Sounds put together in a settings panel | Partly | A placed sound has loop, loudness, reach and volume in Details. Variations and the choice among takes exist only in Rust (`tickora-audio/src/bank.rs`) |

## Text, accessibility and controls

| # | Feature | State | Evidence, and what is missing |
| --- | --- | --- | --- |
| 78 | Translations | Works | One text file for each language: `starter/tests/screens.rs`: `the_language_is_changed_in_the_settings_and_kept_and_never_changes_the_hash`. The mine still keeps its words in Rust |
| 79 | Subtitles and captions | Works | `starter/tests/screens.rs`: `the_language_is_written_in_any_font_and_size_and_a_voice_is_read_while_it_plays`. Only a placed sound carries a text; the voice of a note is not heard yet |
| 80 | Any font | Works | The same test; `tickora-app/src/font.rs`: `a_font_file_draws_letters_the_built_in_font_does_not_have`. One font for all languages (`docs/design/fonts.md`) |
| 81 | European letters | Works | The same tests, with "Ångström, où, Łódź, Ελλάδα, Привет", when the font of the game has them. The built-in font has ASCII, the Spanish letters and Ø |
| 82 | Chinese, Japanese, Korean and Arabic | None | |
| 83 | Remap any key | Works | `starter/tests/window.rs`: `the_controls_are_changed_with_a_controller_alone_and_kept_for_the_next_start` |
| 84 | Text size | Works | `tickora-app/src/sizes.rs`: `no_menu_is_cut_off_at_any_text_size` and the three after it. Not in the mine |
| 85 | Colour-blind modes | Works | Three kinds in Settings, against published tables (`tickora-render/tests/colour_blind.rs`). Not in the menus of the mine |
| 86 | Less camera shake and head movement | Works | *Head movement* in Settings, 0 to 10; at 0 the view is still and the hash is the same (`starter/tests/head.rs`) |
| 87 | The whole world saved in one call | Works | `tickora-core/tests/save.rs`: `a_save_from_any_tick_goes_on_the_same_in_a_fresh_process`; `starter/tests/saving.rs` |
| 88 | Any controller | Partly | `starter/tests/window.rs`: `a_controller_walks_at_the_speed_of_its_stick_and_the_run_replays`. The tests feed made-up devices; no real controller was tried. Off unless built with `--features controllers` |
| 89 | Steam Input | None | |
| 90 | A crash leaves a folder with log, PC details and session | Works | One folder in `crashes/`, without the name of the user (`tickora-app/src/crash.rs`, `run.rs`: `a_game_that_breaks_leaves_a_folder_whose_session_breaks_again`) |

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
| 104 | TTF and OTF | Works | See 80 |
| 105 | CSV tables | None | The one CSV reader is for a layout of pieces (`tickora-assets/src/layout.rs`) |
| 106 | A website with a written guide | Partly | The guide is `docs/making-a-game.md`. The repository has no site |
| 107 | A sample room per feature that is also a test | Partly | Seventeen levels in the starter with tests (`cellar`, `two_floors`, `small_room`, `store_room`, `workshop`, `hanging_room`, `machine_room`, `graph_room`, `empty_room`, `hiding_room`, `drop_room`, `breaking_room`, `dust_room`, `glass_room`, `mirror_room`, `stone_hall`, `hunting_room`), the sample `samples/fear` and the game `rooms`. Not one for each feature |
| 108 | A timeline window for cutscenes | None | `tickora-play/src/timeline.rs` is a list of cues for Rust, not a window |
| 109 | Simple shapes for building rooms, with holes cut in them | Works | `tickora-editor/tests/shapes.rs`, `tickora-shapes/tests/cutting.rs`, and the starter's `a_room_of_simple_shapes_is_walked_through_its_doorway_and_up_its_stairs` |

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

**Built since this list was made, and taken out of the table:** items 2 to 21, 23 to 26, 30, 33 and 37. **Being built now, not in the list:** the look of the mine.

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
| 22 | Pack files inside packages, then encryption (91, 92) | S | packages | 2 | A packaged starter has no loose asset folder and still plays; with a key, the pack cannot be read without it |
| 27 | Everything reloads while the game runs, also in its own window (18) | T, E | 1 | 3 | A material changed while a game plays in its window is seen without a restart |
| 28 | OBJ, `.blend`, CSV tables, dropping files onto the window, the SketchUp step (6, 100, 101, 105) | I | none | 3 | Each kind dropped into the folder is listed and can be placed |
| 29 | FBX (60) | I | 28 | 3 | A rigged FBX loads with its clips |
| 31 | Ropes and chains, carts and trolleys (46, 52) | P | 30 | 3 | A cart rolls on rails and a hanging chain swings and comes to rest |
| 32 | Water and swimming (44, 45) | P, R | 20, 31 | 4 | The player swims across a flooded room and a meter for air falls under water |
| 34 | Graphs: functions, construction scripts, debugging, menus and HUD (55 to 58) | G | 2 | 6 | The checks of steps 21.1 to 21.6 in `roadmap-draft.md` |
| 35 | State machines as a graph (62) | G | 2 | 3 | A placed creature goes from walk to run by a graph |
| 36 | The timeline window (108) | E | 34, 35 | 3 | A camera and a sound follow two tracks in a starter level |
| 38 | Old projects converted (21) | E | file formats at rest | 2 | A level of an older format opens, with a backup and a list |
| 39 | A Rust change returns to the same moment (19) | T | 27 | 3 | A changed constant is seen at the same tick after the rebuild |
| 40 | The editor as a zip, mods folder and custom stories (96, 97, 98) | S | 1, 22, 34 | 4 | An unpacked zip on a computer without Rust opens the editor and plays a story from the mods folder |
| 41 | The website, and a sample room for each feature (106, 107) | none | all along | 3 | Each feature above names a level that a test plays |
| 42 | Steam Input and the Steam Deck (89, 95) | S | 22, a real Deck | 2 | Felipe's, with the device |

Six agents can start today without meeting: item 1 (lane O), item 2 (E and G), item 14 (A and T), item 22 (S), item 28 (I) and the half of item 30 in lane P. Lane R opens when the look of the mine is merged.

## Unproved

Each of these needs something run, which was not allowed while this was written.

| Question | Command |
| --- | --- |
| Do the tests named above pass? | Read the last run of `ci` on `main`: `gh run list --workflow ci --branch main` |
| Does a package made on `main` run on a computer without Rust? | `gh workflow run package.yml --ref main` |
| Is the list of tools really 45? | `cargo test -p tickora-mcp --test session tools_list_exposes_every_tool_with_object_schemas` |
| Does a real controller work? | `cargo run --release -p coal-mine --features controllers`, with one plugged in |
| Are the senses of a creature drawn while a game plays in the view? | `cargo editor` in a new game, the view "Creature Senses", then Play |
| Does the mine reach 30 frames a second at 1920x1080 on a GTX 1080? | `cargo run --release -p coal-mine -- --measure 60` on that card |
| Are the sizes above right? | Unknown until an item is built |
