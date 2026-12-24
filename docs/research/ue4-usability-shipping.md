# As usable as Unreal Engine 4: from a new project to a shipped game

Part 3 of 4. It covers starting a game, trying it, settings, saves, shipping, crashes, profiling, debugging, tests, mods, upgrades, docs and community. It compares UE4, Frictional's HPL2 and HPL3, and Tickora. HPL3 is the model; Unreal is second.

32 web searches went into this page. What Tickora has was read in the code. "In progress" means the branch `overnight/package`, which is not merged. Sizes (S, M, L) are estimates. "Needed" says whether an agent-made horror game needs it; it does not decide what 1.0 contains.

## What stands out

- **Strongest point:** a run is a file. An agent can replay it, look, listen and turn it into a test. Neither the UE4 nor the HPL pages read here describe that.
- **Largest gap:** no save game. HPL3 saves the members of a script class by itself [1]. Tickora can write and hash its state but cannot read it back.
- **Missing for players:** gamepad, changing keys, settings in every new game.
- **Missing for makers:** seeing a change without a restart, GPU times, and a way to see what the creature senses.
- **Missing for GitHub:** no release, licence, contributing file or discussions.

## Table

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed? |
| --- | --- | --- | --- | --- | --- | --- | --- |
| New project | Project Browser with templates, First Person among them [2] | A mod is a folder with `entry.hpc` and `resources.cfg` [3]; a third-party mod manager can create one [4] | One command writes a playable horror game with tests, tool server and agent guide: `crates/tickora-new/src/lib.rs`, `templates/starter/` | One template, with no menu, settings or save. The engine must be cloned first | M | Own | Yes: it is the agent's first step |
| Play in editor | Play, Simulate, Eject and Possess inside the editor [5] | HPL2: a separate developer profile, with a debug menu on F1 [6]. HPL3: start the game with `-mod` for developer features [3] | No editor, by choice. `tickora_step` and `tickora_screenshot` do the job for an agent: `crates/tickora-mcp/src/tools.rs`. A person runs the game | The window cannot open at a saved tick: `--replay` only runs without a window (`crates/tickora-app/src/run.rs`). No free camera, slow motion or single step in the window | M | Own; the replay code exists | Yes: a person must get to the agent's moment fast |
| Seeing a change | Live Coding patches running C++ [7] | HPL2: quick reload of map and script on F2 [6]. HPL3: script reload at any point was its main goal [1] | Missing. The starter reads `assets/` once at start: `templates/starter/src/assets.rs`. Rules are Rust, so they need a build and a restart | No reload of maps, numbers, textures or sounds. The tool server also needs a restart | M | A file watcher crate; Subsecond for code, with limits (see notes) | Yes: every change goes through this loop |
| Input mapping | Named actions and axes in project settings, and nodes to change and save them [8] | The Bunker has key bindings in its options [9] | Fixed key lists in each game: `crates/coal-mine/src/input.rs`, `templates/starter/src/game.rs`. Helpers in `crates/tickora-app/src/input.rs` | No named actions, no changing keys, no saved keys. Text on screen would name the wrong key | M | Adapt the idea; `leafwing-input-manager` is made for Bevy [10] | Yes: players expect it, and gamepads build on it |
| Gamepad | Same mapping system covers it | Not verified for HPL3 | Missing: no gamepad code or crate | Sticks, buttons, rumble, menus by pad | M | Use `gilrs` [11] | Yes for players, no for the agent |
| Settings menu | `GameUserSettings` keeps the player's choices [12]; the game draws its own menu | The Bunker: resolution, field of view, resolution scale, subtitles, hold or toggle, less camera motion [9] | Good, but in the demo: `crates/coal-mine/src/settings.rs`, `screens.rs`. The engine has only the file format and menu state: `crates/tickora-app/src/store.rs`, `menu.rs` | A new game has no settings. No resolution, field of view or subtitle setting | M | Move our own code into `tickora-app` | Yes: every game needs one, and a dark game needs brightness |
| Scalability | Groups from Low to Epic, resolution scale, and a hardware benchmark that picks levels [12] [13] | Resolution scale in The Bunker [9] | Low, Medium, High, Epic: `crates/coal-mine/src/graphics.rs` | In the demo, not the engine. No resolution scale. No first guess for a slow card | M | Own; `FrameCost` in `crates/tickora-render/src/renderer/cost.rs` can feed the guess | Yes: the GTX 1080 rule depends on it |
| Save game | You fill a `SaveGame` object by hand and write it to a slot [14] | HPL3: script class members are saved without extra code [1] | Only recorded inputs: `crates/tickora-app/src/session.rs`. `Component` in `crates/tickora-core/src/ecs/mod.rs` writes a hash and fields, and reads nothing back | No slots, no Continue, no save lamp. A replay breaks when the rules change | L | Own format on `Component`; `serde` as an option | Yes: a game longer than one sitting cannot do without it |
| Packaging | Build, cook, stage and package from the editor or `BuildCookRun` [15] | Mods go to the Steam Workshop [16]; how Frictional packages its games was not found | In progress: `work/trees/package/tools/package/package.py`, `smoke.py`, `.github/workflows/package.yml`. Zip and tar.gz with game, server, credits and notices | Never run on GitHub: the workflow is not on the main branch, so GitHub does not list it. No release, installer or store upload | S | `butler` for itch.io [17]; `dist` for tools [18] | Yes: a game nobody can download has no players |
| Player data folder | `Saved` folder | Editors use `Documents/HPL3` [19] | In progress: `work/trees/package/crates/tickora-app/src/data.rs` | Merge it | S | Own, built | Yes: a game in a read-only folder cannot save |
| Crash reports | A separate program catches the crash and can send it to your server [20] | Not found | In progress: a panic is logged and explained in a message box: `work/trees/package/crates/tickora-app/src/report.rs`, `run.rs` | A driver or system crash leaves no report. Nothing gathers log, session and machine into one file | S for a report folder, M for minidumps | `crash-handler`, `minidumper` [21] | Yes for the folder: the agent can replay the crash |
| Profiling | `stat` commands, GPU Visualizer, Unreal Insights [22] | Not found | CPU time per stage, median, 99th percentile and worst frame: `crates/tickora-app/src/measure.rs`, `--measure` | GPU time per pass is missing; `gpu_wait_ms` is only the wait. No timeline, no memory. No MCP tool. `--measure` cannot fail on a limit | M | Use `wgpu-profiler` [23]; Tracy as an option [24] | Yes: every renderer change must report its cost |
| Logging | Log categories and an Output Log window | Not checked in the sources read | `eprintln!` today; one `log.txt` per run in progress: `report.rs` above | No levels, no categories, no tick on a line. The agent cannot read the log over MCP | S | `log` or `tracing`, or extend `report.rs` | Yes: it tells the agent why, not only what |
| Console | Console commands and variables, set at run time [25] | HPL2 has a debug menu [6] | Missing. Start options only: `crates/tickora-app/src/options.rs` | No commands or live numbers, for a person or for the agent | M | Own table of commands; `cvars` does this and lists AGPL-3.0 or later [26] | Partly: an agent changes files, a person tunes faster live |
| Gameplay debugging | Gameplay Debugger on screen; Visual Logger records and plays back [27] | HPL2 debug menu [6] | Numbers only: `tickora_query`, `tickora_get_entity`; readout in `crates/tickora-app/src/readout.rs`; top view for the arena | Nothing draws sight, hearing, paths or triggers. No history of why the creature changed its mind | M | Own; the renderer draws wireframe already | Yes: the creature is the game, and a picture shows a wrong sense at once |
| Automated tests | Automation tests, functional tests in a level, screenshot comparison, Gauntlet [28] | HPL2's open code has no test suite: `docs/research/hpl2-fork.md` | Strong: scenarios with state, picture and sound checks (`crates/tickora-mcp/src/scenario.rs`), a bot that plays many seeds (`crates/tickora-mine-mcp/examples/mine_bot.rs`), CI on two systems | The bot is written for the mine only. No timed soak run. No frame time check in a scenario | M | Own | Yes: this is what the engine is for |
| Plugins | Plugins with code and content, and a marketplace | HPL3 user modules: script that is always active [29] | A Rust crate is the plugin; assets come from a folder or a pack: `crates/tickora-assets/src/source.rs` | No list of add-ons, no example crate | S | Cargo | No: an agent adds the code directly |
| Modding | Possible with content plugins and pak files; Epic showed a Simple UGC plugin [30] | A main strength: editors ship with SOMA [31], add-ons and stand-alone mods, mods that depend on others [3] | Missing. The starter's `assets/` is open to change; the mine keeps its assets inside the program | No mod folder, no order between mods, no rule for saves with mods | M for files, L for rules | Copy HPL3's two mod kinds | No for a first game. Useful for reach |
| Version upgrades | Opens a copy and converts it; no way back [32] | Not found | Proposal only: `docs/compatibility.md`. A game can stay on one commit with `--git --rev` | No upgrade guide, no old files kept as tests, no API check | M | `cargo-semver-checks` [33] | Yes once others build games on it |
| Documentation | Large reference and guides | Wiki, partly unfinished by its own words [31] | `docs/making-a-game.md`, `scenarios.md`, `mcp.md`, crate READMEs tested as examples, `templates/starter/AGENTS.md` | No hosted site, no "how do I" pages, no list of errors and fixes | M | `cargo doc`; a static site tool, not compared here | Yes: an agent works from what it can read |
| Samples | Content Examples, ShooterGame [34] | The shipped games are the samples | One small room, the starter and the mine: `crates/tickora-app/examples/one_room/`, `templates/starter/`, `crates/coal-mine/` | Nothing between the starter and the mine. No small sample per feature | M | Own | Yes: agents copy working code |
| Learning path | A new user guide, then tracks [35] | A wiki page that links tutorials | One page, seven steps: `docs/making-a-game.md` | No second lesson, such as "add a second creature" | S | Own | Yes, in small steps with a test for each |
| Community | Forums, learning site, marketplace | Discord and wiki [36] | Issues are on, discussions off, GitHub community score 28% | No contributing file, issue forms, licence, release or place to show games | S | GitHub's own features | No for the game. Yes for the stars goal |

## Notes

### Save games

Replaying the inputs is already a save, and it is fast now. `scenarios/mine-surface-win.json` is 15,578 ticks, about 4.3 minutes of play. It ran in 2.9 seconds on this PC, sound included. At that speed one hour takes about 40 seconds to load. That is an estimate from one run, and physics will make it slower. A changed rule also breaks the save, as `docs/compatibility.md` says.

A real save needs one more function per component: read the state back. The state hash then proves the load is exact. A field left out would show up in a test.

HPL3 is the model. Frictional put gameplay data in script classes so the engine could save it alone, with no save code per feature [1]. Its limit was a paused script thread, which could not be saved [1].

### Seeing a change without a restart

Frictional's numbers are the best argument. In its 2011 post, a C++ change could easily take half a minute, and Amnesia's quick reload took a few seconds [1]. HPL3 was built around the second.

Tickora does not need code patching to get most of this. Maps, numbers, textures and sounds are data. Two pieces would do it:

1. Read changed files again while the game runs.
2. After a code change, build, restart and replay the last run to the same tick.

The second fits Tickora well, because runs are exact. The build time of a changed game was not measured.

Subsecond patches running Rust and lists Windows and Linux. Its limits matter here: only the crate with `main.rs` is patched, and a changed struct can crash the program [37]. Tickora's rules live in library crates.

### Input and gamepads

`gilrs` supports Windows and Linux, rumble and SDL2 pad mappings, under Apache-2.0 or MIT [11]. On Linux it needs the `libudev` files to build. On Windows its default needs a focused window.

Replays are safe: games turn keys into commands before the simulation sees them (`crates/coal-mine/src/input.rs`). A pad or a changed key gives the same commands.

### Crash reports

A panic is the common failure in safe Rust, and the package branch handles it. The session is saved when the stage is dropped (`crates/tickora-app/src/stage.rs`), so the log and the session can sit in one folder. An agent can then load that session with `tickora_load_session`.

Minidumps cover driver and system crashes. The `crash-handler` docs mark a central call as unsafe [21], and Tickora forbids unsafe code in `Cargo.toml`. A minidump helper would need an exception to that rule.

The GPU waits in `crates/tickora-render/src/renderer.rs` and `renderer/window.rs` still have no time limit. A stuck driver would look like a frozen game with no report.

### Profiling

`wgpu-profiler` 0.28 uses wgpu 30, the version Tickora uses, and is Apache-2.0 or MIT [23]. It needs the GPU's timestamp feature, so it must stay optional.

Tracy shows CPU, GPU, memory and locks on one timeline [24] and is under the 3-clause BSD licence [38]. Its Rust client warns that it may announce itself on the local network and expose the data there [39]. It belongs in a developer build only, never in a packaged game.

An agent cannot read a timeline window. It needs the same numbers as text, so `FrameCost` stays the base.

### Modding

Frictional still invests in mods: The Dark Descent got Steam Workshop support 13 years after release [16]. The Bunker had a fan-made story on the Workshop about a month after release [40].

HPL3 has two kinds of mod. An add-on makes small changes and can run beside others. A stand-alone mod brings its own maps and scripts [3]. The first kind is cheap for Tickora, since assets already load from a folder. The second needs rules that are not compiled into the game; see `docs/research/scripting-language.md`.

### Community and discoverability

Bevy's third birthday post reports its growth through contributors, game jams, an assets page and a showcase channel [41]. It does not say which of them caused it. The cheap first steps for Tickora are a download that runs, a place to show games, and a contributing file. The GitHub page has a description and 10 topics already.

### A useful order

1. Merge the package branch and run its workflow once.
2. Move settings, presets and named actions into `tickora-app`, and give the starter a menu.
3. Read component state back, then save slots.
4. Data reload, then restart at the same tick.
5. Creature debug view, with the same data over MCP.
6. GPU times and a frame time limit that can fail.
7. Gamepad.

Settings come before the gamepad because a pad needs named actions. Saves come before mods because a mod changes what a save means.

## Open decisions for Felipe

Each new crate also needs his approval (PRD section 6).

1. **How does a game save?**
   - **Save the state, and keep the inputs since that save (recommended).** Loads at once and still replays. Every component needs a read function.
   - Keep only the inputs. Nothing to build, but loads get slower with play time and break with each rule change.
   - Each game writes its own save, as in UE4. Little engine work, and every agent repeats it.
2. **How does a change reach the running game?**
   - **Reload data files, and restart at the same tick after a code change (recommended).** Works with the rules as they are.
   - Patch running code with Subsecond. Faster when it works, but limited to one crate and able to crash.
   - Wait for a scripting layer. Closest to HPL3, and the largest job.
3. **Gamepad library?**
   - **`gilrs` (recommended).** It covers both systems and rumble.
   - Our own code for each system. No new crate, but it needs unsafe calls to the system.
   - Keyboard and mouse only.
4. **What happens after a crash?**
   - **A local folder with log, session and machine details, which the player can send (recommended).** No server, as the PRD asks, and an agent can replay it.
   - The same, plus a minidump helper. Also covers driver crashes, but needs an exception to the rule on unsafe code.
   - Send reports to an online service. The PRD says no external services.
5. **Which profiler?**
   - **Our own numbers plus `wgpu-profiler` (recommended).** The agent reads them as text, and a limit can fail a test.
   - Add Tracy as a developer option as well. Best timeline for a person; one more crate with C++ inside.
   - Stay with CPU times.
6. **A console?**
   - **One table of commands and numbers, used by an MCP tool first and a window later (recommended).** One piece of work serves both the agent and a person. Changes must be recorded as inputs, or replays break.
   - An in-game console first, as in Unreal.
   - None: change files and reload.
7. **How far does modding go?**
   - **A folder that replaces assets, maps and numbers (recommended).** HPL3's add-on kind, at low cost.
   - Mods with their own rules. Needs the scripting decision first.
   - No mods; people copy the project instead.
8. **What opens on GitHub for the community?**
   - **Discussions, a contributing file, issue forms and one downloadable build (recommended).** Small work that lets a visitor try, ask and show. The build waits for the licence decision.
   - The same plus a Discord server. More contact, but someone must answer.
   - Issues only, as now.

The scope of 1.0, the licence and the name stay open in `docs/research/road-to-1.0.md`.

## Not verified

- Whether HPL3's games support gamepads, and how HPL3 profiles or reports crashes.
- Whether F1 and F2 of HPL2 work the same in HPL3. A forum user reported trouble with script reload there [42].
- Some UE4 facts come from pages for 4.26 or for current Unreal, because the 4.27 page was not found or refused to load.
- UE4 cells without a number (`Saved` folder, log categories, plugins, reference docs, forums) are general knowledge, not checked in this search.
- The Bunker's options come from the earlier comparison in `docs/research/bunker-comparison.md`; they were not checked again.
- No crate named here was built or tried.

## Sources

1. Frictional Games, "Tech feature: Scripting upgrade": https://frictionalgames.com/?p=1017
2. UE 4.27, First Person template: https://docs.unrealengine.com/4.27/Resources/Templates/FirstPerson
3. HPL3, Creating a Mod: https://wiki.frictionalgames.com/page/HPL3/SOMA/Modding/Creating_a_Mod
4. HPL3 Mod Manager: https://wiki.frictionalgames.com/page/HPL3/Third_Party_Tools/HPL3_Mod_Manager
5. UE 4.27, Playing and Simulating: https://docs.unrealengine.com/4.27/Basics/PIE
6. HPL2, Development Environment: https://wiki.frictionalgames.com/page/HPL2/Development_Environment
7. Unreal, Live Coding: https://dev.epicgames.com/documentation/en-us/unreal-engine/using-live-coding-to-recompile-unreal-engine-applications-at-runtime
8. Epic, Input Action and Axis Mappings in UE4: https://www.unrealengine.com/en-US/blog/input-action-and-axis-mappings-in-ue4 and Save Key Mappings, 4.26: https://docs.unrealengine.com/4.26/ja/BlueprintAPI/Settings/SaveKeyMappings
9. The Bunker's options, as recorded in `docs/research/bunker-comparison.md`: https://gamepretty.com/amnesia-the-bunker-recommended-video-and-control-settings/ and https://caniplaythat.com/2024/01/11/amnesia-the-bunker-ramps-up-accessibility-in-recent-patch/
10. leafwing-input-manager: https://docs.rs/leafwing-input-manager/latest
11. gilrs: https://docs.rs/crate/gilrs/latest
12. Unreal, scalability and user settings in Lyra: https://dev.epicgames.com/documentation/en-us/unreal-engine/scalability-and-device-profiles-in-lyra-sample-game-for-unreal-engine
13. Unreal, scalability reference: https://dev.epicgames.com/documentation/en-us/unreal-engine/scalability-reference-for-unreal-engine
14. Unreal, saving and loading: https://dev.epicgames.com/documentation/en-us/unreal-engine/saving-and-loading-your-game-in-unreal-engine
15. UE 4.26, build operations: https://docs.unrealengine.com/4.26/SharingAndReleasing/Deployment/BuildOperations
16. PC Gamer, Workshop support for The Dark Descent: https://www.pcgamer.com/after-13-years-amnesia-the-dark-descent-has-gotten-steam-workshop-support-out-of-nowhere
17. itch.io, butler: https://itch.io/docs/butler/pushing
18. dist, formerly cargo-dist: https://docs.rs/crate/cargo-dist/latest
19. HPL3, Setup Modding Environment: https://wiki.frictionalgames.com/page/HPL3/SOMA/Modding/Setup_Modding_Environment
20. UE 4.26, crash reports: https://docs.unrealengine.com/4.26/TestingAndOptimization/crash-reports
21. crash-handler: https://docs.rs/crash-handler/latest/crash_handler/ and minidumper: https://docs.rs/crate/minidumper/latest
22. UE 4.27, GPU profiling: https://docs.unrealengine.com/4.27/TestingAndOptimization/PerformanceAndProfiling/GPU and Unreal Insights: https://docs.unrealengine.com/4.27/TestingAndOptimization/PerformanceAndProfiling/UnrealInsights/Overview
23. wgpu-profiler: https://docs.rs/crate/wgpu-profiler/latest
24. Tracy: https://github.com/wolfpld/tracy
25. UE 4.26, console manager: https://docs.unrealengine.com/4.26/ProductionPipelines/DevelopmentSetup/Tools/ConsoleManager
26. cvars: https://docs.rs/crate/cvars/latest
27. UE 4.27, Gameplay Debugger: https://docs.unrealengine.com/4.27/ProgrammingAndScripting/GameplayDebugger and Visual Logger, 4.26: https://docs.unrealengine.com/4.26/TestingAndOptimization/VisualLogger
28. UE 4.27, screenshot comparison: https://docs.unrealengine.com/4.27/en-US/TestingAndOptimization/Automation/ScreenShotComparison and Gauntlet: https://dev.epicgames.com/documentation/en-us/unreal-engine/gauntlet-automation-framework-in-unreal-engine
29. HPL3, User Modules: https://wiki.frictionalgames.com/page/HPL3/Scripting/User_Modules_Overview
30. Epic forum, Simple UGC plugin: https://forums.unrealengine.com/t/inside-unreal-adding-mod-support-with-the-simple-ugc-plugin/147657
31. HPL3, getting started: https://oldwiki.frictionalgames.com/hpl3/community/hpl3_getting_started
32. Unreal, updating projects: https://dev.epicgames.com/documentation/en-us/unreal-engine/updating-projects-to-newer-versions-of-unreal-engine
33. cargo-semver-checks: https://github.com/obi1kenobi/cargo-semver-checks
34. UE 4.26, Content Examples: https://docs.unrealengine.com/4.26/Resources/ContentExamples and ShooterGame, 4.27: https://docs.unrealengine.com/4.27/Resources/SampleGames/ShooterGame
35. Unreal for new users: https://dev.epicgames.com/documentation/en-us/unreal-engine/unreal-engine-for-new-users
36. HPL2, getting started: https://wiki.frictionalgames.com/page/HPL2/Getting_started
37. Subsecond: https://docs.rs/subsecond/
38. Tracy licence file: https://github.com/wolfpld/tracy/blob/master/LICENSE
39. tracy-client: https://docs.rs/crate/tracy-client/0.18.4/source/README.mkd
40. PC Gamer, the first Bunker story mod: https://www.pcgamer.com/the-first-fan-made-story-for-gloomy-psych-horror-amnesia-the-bunker-is-of-course-a-doom-mod
41. Bevy's third birthday: https://bevy.org/news/bevys-third-birthday/
42. Frictional forum, script reload: https://forum.frictionalgames.com/printthread.php?tid=38359
