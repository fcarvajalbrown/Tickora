# Usability inventory, part 2: characters, AI, sound, UI and cutscenes

What would make Tickora as usable as Unreal Engine 4 in these areas, with Frictional's HPL2 and HPL3 as the first model and Unreal as the second. This is an inventory, not a plan: what belongs to 1.0 is Felipe's decision. 32 web searches went into it, and every "Tickora today" cell was read in the code.

## Findings in short

- **The biggest hole is animation.** The mesh reader refuses skinned meshes and morph targets. The mine's creature moves by a 969-line Rust file written for that one creature.
- **Sound is the strongest area.** Attenuation, occlusion, voices, submixes and automatic listening all exist. Music, reverb and live mixing do not.
- **The creature brain is good but closed.** One creature type, four modes, flat tile maps, and no picture of what it sees or where it is going.
- **Text is English, written in the code, and there are no subtitles.** The baked font already has the Spanish letters.
- **There is no way to write a scripted scene** except as Rust in the game's rules.

## The table

Sizes: S is days of small work in one crate, M is a new module with tests, L is several steps and probably a design document. Sizes are estimates. "Needed" means needed for an agent to make a horror game in Frictional's style.

### Animation

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Skinned meshes | Skeletal meshes [1] | HPL2 has skeletons and skins on the CPU [2] | Missing. `crates/tickora-render/src/mesh.rs:65` returns "skinned meshes are not supported" | Read skins from GLB, skin on the GPU, in the shadow pass too | L | The `gltf` crate, already a dependency; glTF defines the format | Yes: every creature and person depends on it |
| Clips and playback | Animation sequences [1] | Named clips per entity, play, loop, fade to another clip [3]; an animation window in the model editor [4] | Missing. The gait is code: `crates/tickora-mine/src/creature.rs` | Clip data, a player, a clip list an agent can read | M, after skinning | Ideas from ozz-animation [5] | Yes |
| State machine | State machines in Animation Blueprints, with enter, leave and fully blended events [1] | None found as a tool. HPL2 picks walk, run and idle clips by name in the enemy code [6] | Missing | A small table from game state to clip, with fade times | S, after clips | Own, as text data | Yes, in the simple form |
| Blending | Blend spaces with one or two inputs [7] | HPL2: cross-fade, weights, weight normalising [3]. HPL3: fade in, fade out, weight, speed [8] | One creature mixes its values by hand: `creature.rs`, `Gait::sample` | Cross-fade and one-input blend by speed; an upper-body layer later | M | ozz as reference | Cross-fade yes. Two-input blend spaces no: one creature with walk and run does not need them |
| Animation events | Notifies [1] | HPL2 has two event kinds: play sound and step [9] | Footfalls come from distance walked: `crates/tickora-play/src/mover.rs:159` | Named events on a clip, at a tick | S, after clips | Own | Yes: an attack must hit on the right frame |
| Retargeting | Between skeletons, set up per bone; feet and IK bones often need fixing [10] | Not found | Missing | None in the engine if it is done while making the asset | S as a tool | Blender in `tools/`; the CC0 Quaternius library has 120+ clips on one humanoid rig, part of it free [11] | Only as an asset tool |
| Inverse kinematics | Two-bone IK and FABRIK [12] | Not found in HPL3's pages. HPL3 has a head tracker for characters [13] | Two-bone reach for the creature's legs: `creature.rs:470`, private to the mine | Move it to the engine; add look-at | S | Our own `reach`; ozz has two-bone and aim IK [5] | Yes: feet on stairs, a head that turns to you |
| Root motion | The clip moves the character, so mesh and capsule stay together [14] | HPL3 can apply root motion to the bone or to the entity [8] | Missing. Rules move the creature and the picture follows | A table of whole-number offsets per tick, baked from the clip | M | ozz's extraction as reference [5] | Later: only for lunges, climbing and grabs |
| Ragdoll | Not searched here | HPL2 fades between animation and skeleton physics [3] | Missing; left out on purpose in `docs/design/physics.md` | Waits for joints | L | The planned physics port | No: the creature seldom dies |
| Faces and lip sync | Not searched here | HPL3 has emotions, gestures and lip sync [15] | Missing | Large, and needs voices | L | None checked | No: a Bunker-style game hides faces |

### Creature brain

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Behaviour | Behaviour trees [16] | HPL2: a state machine with enter, leave, update and message, and about 20 states such as patrol, investigate, hunt, break door, flee and stalk [6] | `Stalker` with patrol, investigate, hunt and search: `crates/tickora-play/src/stalker.rs` | New behaviour means editing that file. No break door, flee, stalk or lurk | M | Own, in HPL2's shape. BehaviorTree.CPP [17] and `bonsai-bt` (both MIT) if trees win | Yes: the creature is the game |
| Blackboard | A shared store the tree reads [16] | Not found | Fields of `Stalker`, readable over MCP and in scenarios | A creature cannot hold values its author names | S | Own ECS components | Partly: components already do most of it |
| Finding a way | Navigation mesh, with links and areas in the debugger [18] | Path nodes: HPL2 makes them with a grid size, wall distance and height [19]; HPL3 has path node areas and tracks [20] | Tiles only: `crates/tickora-play/src/grid.rs:435`. Nodes every 40 cm are designed in `docs/design/physics.md`, not built | Free-form rooms, stairs, doors as links | L, already part of the physics plan | Recast and Detour [21], `rerecast` [22], `landmass`, `polyanya` | Yes, as soon as rooms leave the tile grid |
| Many creatures avoiding each other | Not searched here | Not found | Missing | Steering around others | M | Detour's crowd module [21] | No: one hunter, few others |
| Sight | Radius, a longer radius to lose the target, side angle, memory time [23] | HPL2: line of sight with a field of view check [6] | Two ranges (player lit or dark), a cone, a clear line: `stalker.rs`, `sees` | It is all or nothing: no slow noticing, no lose radius. No crouch either; the physics design brings it | M | Own | Yes: slow noticing is what makes hiding tense and fair |
| Hearing | Reported noise, range, memory time [23] | HPL2 enemies have a hearing volume [6] | Loudness, range, who made it: `crates/tickora-core/src/noise.rs` | Walls do not dampen noise for the creature, only for the player's ears. Only the loudest noise is kept | S | `GridOccluder` in `crates/tickora-play/src/occlusion.rs` | Yes: what you hear and what it hears should agree |
| Other senses | Touch, damage, team, prediction [23] | Not checked | Missing | A bump sense | S | Own | Touch only, once physics exists |
| Debugging | Gameplay Debugger with navmesh, tree and perception views; Visual Logger with a recorded timeline [18] | Not found | Fields over MCP and in scenarios; replay of any run. No drawing | Draw the view cone, hearing, path and target in a screenshot; list each change of mode with its reason | M | The existing `view_mode` and MCP tools | Yes, and more so for an agent, which cannot watch the game live |

### Sound

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Attenuation | Curves, plus low-pass and high-pass over distance [24] | HPL2: smallest and largest distance per sound [25] | Linear only: `crates/tickora-audio/src/bank.rs`, `Attenuation` | A natural curve; dulling with distance | S | Own whole-number tables | Yes |
| Occlusion | A trace, then volume and low-pass [24] | HPL2: a sound can be blocked and has its own blocked volume [25] | Done: `crates/tickora-audio/src/occlusion.rs` and the grid version | Needs a version for free-form rooms; no per-sound setting | S | The planned physics ray | Yes |
| Reverb zones | Audio volumes: preset, level, priority, fade time [26] | HPL3 SoundScape areas: reverb type, amount, priority, fade [27] | Missing at run time. Some recordings carry a room tail | Areas, and a reverb in the mixer | M | Freeverb (public domain) and its Rust port, rewritten in whole numbers [28]; `crates/tickora-core/src/area.rs` for the volumes. Steam Audio [29] does not fit, see below | Yes: rooms must sound their size |
| Ambience areas | Audio volumes [26] | SoundScape background sound, fades, and a footstep prefix per area [27] | Written for one game: `crates/tickora-mine/src/sim/soundscape.rs` | A reusable area with a bed, random one-shots and a surface prefix | M | Move the mine's code into `tickora-play` | Yes |
| Mixing | Not covered well by the search; submixes are what Tickora copied | HPL2 sounds have a priority [25] | Submix tree with fixed gains: `crates/tickora-audio/src/graph.rs`. A new sound past 64 voices is dropped | Gains that change during play, ducking, priorities, one volume slider per group | M | Own | Yes: the slider per group is expected, and ducking keeps the creature audible |
| Music | Not searched here | HPL2: priorities, fades, resume, and its own enemy music [30] | Missing. A search of the crates finds "music" only as a name in one test | A player with priority, cross-fade and resume | M | Own, in HPL2's shape | Yes, sparingly: hunt music tells the player it began |
| 3D over headphones | Not searched here | Not found | Left and right panning only | Front, back and height | L | Steam Audio [29], played but not hashed | No: useful, but panning works |

### UI, text and access

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Game UI | UMG: a designer, anchors, widgets [31] | HPL3: an immediate GUI for HUD, menus and screens inside the world, with buttons, sliders, frames and gauges. Frictional says it suits simple interfaces [32] | Rectangles and text: `crates/tickora-app/src/canvas.rs`, `paint.rs` | Widgets, images, layout | M | Own immediate widgets as HPL3 does; `taffy` (MIT) for layout if needed | Yes: every game needs them |
| Menus | Built in UMG | HPL2 has options and key binding screens [33] | The state is shared (`crates/tickora-app/src/menu.rs`), the drawing is the mine's: `crates/coal-mine/src/screens.rs`, 791 lines | A ready title, pause and settings menu in the engine | M | Move the mine's | Yes: an agent should not redraw a menu per game |
| Notes, inventory, screens in the world | Widgets | HPL3 draws GUI on props [32] | Missing | A readable note and a list of carried things first | M | Own | Yes: notes and codes carry the story and the locks |
| Fonts and long text | Composite fonts [31] | HPL2 loads fonts | One baked typewriter font: `crates/tickora-app/src/font.rs`. A missing letter becomes "?" | Line breaking, a second plain font, other alphabets | S, or M beyond Latin | `tools/font_bake`; `cosmic-text` or `parley` for other alphabets | Line breaking and a plain font yes |
| Translation | Gather, export, import, compile; string tables [34] | HPL2 looks up text by category and entry [33]. SOMA uses language files, some made per map [35] | Missing. Labels are Rust strings: `crates/coal-mine/src/menu.rs`, `settings.rs` | Keys in the code, words in files, a check for missing ones | M | Own simple file, or `fluent-bundle` (Apache-2.0 or MIT) for plurals [36] | Yes: every label written before this exists has to be moved later |
| Subtitles and captions | Taught in Epic's accessibility course; no page read | HPL2 has switches for subtitles and for effect subtitles [30]. SOMA writes them in a voice tool [35]. The Bunker has captions with direction marks, size and background [37] | Missing | Text tied to a sound, with speaker, time, direction and size | M | Every sound start is already an event with its place: `VoiceEvent` in `crates/tickora-audio/src/mixer.rs` | Yes: in a game about hearing, a deaf player otherwise misses the warnings |
| Remapping and gamepad | Not searched here | HPL2 has a key binding screen and gamepad look speed [33] | Keys are a fixed list: `crates/coal-mine/src/input.rs`. No gamepad | A binding file, a screen, gamepad input | M | `gilrs` for gamepads, not checked here | Remapping yes; gamepad should follow |
| Other access options | Screen reader and text to speech plugins [38]; colour vision preview in the editor | The Bunker: less camera motion, no holding of buttons, weaker enemy senses [37] | Brightness and run as a switch exist. `head_bob` is saved in `crates/coal-mine/src/settings.rs`, but no drawing code reads it | Text size, plain font, weaker senses, captions | S each | Own | Yes, the Bunker's set |

### Cutscenes

| Item | UE4 | HPL tools | Tickora today | Gap | Size | Reuse | Needed |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Timed steps | Event tracks in Sequencer [39] | HPL3 sequences: do a step and wait, repeat, continue or pause; skip; resume [40] | Missing | A list of steps with waits, run by the simulation | M | Own, in HPL3's shape | Yes: this is how scares and events are made |
| Camera moves | Camera cuts and shots [39] | HPL3 camera animation areas: the camera walks between points while the player can still look, within a limit [41] | Missing in the engine | A path of camera points with a look limit | S, after steps | Own | Yes, in the HPL3 form that keeps the player in first person |
| Timeline editor | A multi-track editor for characters, sound, fades, cameras [39] | Not found | Missing | A visual tool | L | None checked | No: an agent writes a list better than it drags a timeline |

## Notes

**What may touch the hashed state.** ADR 0001 allows floats only for the picture.

- Safe to hash: which clip plays and since which tick, the creature's mode and memory, node numbers, the step of a sequence and its wait, which music cue is on.
- Never hash: bone positions, IK results, words in a language, UI layout. A translated word in the state would make a Spanish run differ from an English one.
- An option that changes the rules, such as weaker enemy senses, must be recorded with the session, or its replay will differ.
- Root motion and hit moments must be baked to whole numbers when the asset is made. The player then only looks them up.
- The mixer does not write state, but scenarios compare an exact audio hash across systems (`docs/scenarios.md`). Any reverb inside the mixer has to use whole numbers. This rules Steam Audio out there; it could only run after the hash, where `tickora_listen` would not hear it.

**ozz-animation.** The C++ library is MIT and reads glTF through its tools [5]. The Rust version claims the same result on every system, uses ordinary floats, has blending, two-bone and aim IK, root motion and skinning [42]. Three things count against taking it as it is: it needs nightly Rust, its licence is MPL-2.0, and its files are made with the C++ tools. It is the best reference.

**Path nodes or a navigation mesh.** HPL uses nodes, and the physics design already follows it. `rerecast` makes a mesh from any room and claims the same result on every system with one switch, but it does not search for routes [22]. A community tutorial on Frictional's wiki says a monster cannot look for you where no nodes are near [43]. Photon Quantum, a fixed-point engine, bakes its mesh ahead and shares it [44], which is the same idea as saving our nodes in the level file.

**Rooms by recording.** SOMA did not add reverb to footsteps. Frictional recorded them in rooms of different sizes, over 2,000 in all, and picks by the size of the room around the player [45]. A reverb at run time needs far fewer files. The room size idea still helps: the area can say how large it is.

**Captions.** The common advice is at most two lines of 38 letters, an optional dark box behind, and a sign of who speaks [46].

**Frame time.** Nothing here was measured. Skinning is the only item with a real cost on the card, and it must be timed. No GTX 1080 figure exists yet.

## Decisions for Felipe

**1. Does the animated pose belong to the rules or to the picture?**
- (Recommended) The picture. The rules keep the clip and its start tick; hit moments and root motion are baked to whole numbers. It keeps replays exact and allows float code for the pose.
- The rules, all in fixed point. Exact limbs can be hit, but skeleton maths must be written again and costs more per tick.

**2. Which clip player?**
- (Recommended) Write a small one: read clips from GLB, sample, cross-fade, two-bone IK, look-at, with ozz as the reference. The others do not serve as they are: nightly Rust, MPL-2.0 and C++ tools.
- Use `ozz-animation-rs`. Less code and more features, with those three costs.
- Bind the C++ ozz. The most proven, but it adds a C++ build to every game.

**3. What shape does the creature's brain take?**
- (Recommended) HPL2's: named states with enter, update, leave and messages, shipped with ready ones (lurk, break door, flee) and numbers in a text file. It follows HPL3 first, and `Stalker` is already most of it.
- Behaviour trees as in Unreal. Easier to recombine and to draw later in a node editor, but a new idea on top of code that works.
- Keep `Stalker` and let each game copy it. No work now, and every new creature is Rust.

**4. How are walking routes made in free-form rooms?** Since recorded as path nodes in `notes/overnight-decisions.md`, "Physics design"; the options stay here for the record.
- (Recommended) Nodes, as designed in `docs/design/physics.md`, since HPL does it and whole numbers are easy to save and check.
- A navigation mesh from `rerecast`, rounded to whole numbers once and saved in the level. Smoother routes in large halls, one more dependency, and our own route search.

**5. How do rooms get their echo?**
- (Recommended) A whole-number reverb in the mixer, with HPL3-style areas (type, amount, priority, fade). Every sound fits every room, and the agent can measure it.
- Recordings for small, medium and large rooms, as SOMA. Better sound, many more files.
- Steam Audio at the device only. The richest, but scenarios and `tickora_listen` cannot hear it.

**6. What draws menus and the HUD?**
- (Recommended) Our own small set of immediate widgets as in HPL3, with the mine's menus moved into the engine as a ready default.
- Screens described in a text file with a layout library such as `taffy`. Better for complex screens and a later editor, more work first.

**7. How is text stored for translation?**
- (Recommended) One plain file per language with a key and a text, checked for missing keys. Simple for an agent and for a translator.
- Fluent. Handles plurals and gender, with a new format and a dependency.

**8. How are scripted scenes written?**
- (Recommended) A list of steps run by the simulation, as HPL3 sequences, stored as text. Scenarios can test it and a later node editor can show it.
- Rust functions only. Nothing new to learn, and a rebuild for each change.
- A timeline as in Sequencer. Best for film-like scenes, which Frictional's first-person style seldom needs.

**9. What is the least every game made with Tickora offers for access?**
- (Recommended) The Bunker's set in the starter game: captions with direction, text size and background, less camera motion, no holding of buttons, key remapping.
- Subtitles only, and the rest left to each game.

## Not verified

- Epic's version 4.26 and 4.27 pages refuse automatic reading. What is said about them comes from search summaries and, where marked by the link, from the current engine's pages, which can differ from version 4.
- HPL3's wiki lists function names for Amnesia: Rebirth without explaining them. The meaning is read from the names, and The Bunker may differ.
- No page was found on how The Bunker's creature decides, on foot IK in HPL3, or on retargeting in Frictional's tools. "Not found" means only that.
- HPL2 facts come from reading its open source headers, for structure only. It is GPL, and nothing was copied.
- The claims of `ozz-animation-rs` and `rerecast` about equal results on every system are their authors'. Neither was run.
- Items marked "not searched here" were outside the 32 searches.

## Sources

1. https://dev.epicgames.com/documentation/en-us/unreal-engine/state-machines-in-unreal-engine
2. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/sources/scene/SubMeshEntity.cpp
3. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/include/scene/MeshEntity.h
4. https://oldwiki.frictionalgames.com/hpl3/tools/maineditors/model_editor/window_entitypreview
5. https://github.com/guillaumeblanc/ozz-animation and https://guillaumeblanc.github.io/ozz-animation/documentation/features
6. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxEnemy.h
7. https://dev.epicgames.com/documentation/unreal-engine/blend-spaces-in-unreal-engine
8. https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Scripting/cAnimationState
9. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/include/graphics/GraphicsTypes.h
10. https://forums.unrealengine.com/t/ik-foot-bones-not-retargetting/1417472
11. https://quaternius.com/packs/universalanimationlibrary.html
12. https://docs.unrealengine.com/4.26/AnimatingObjects/SkeletalMeshAnimation/IKSetups and https://docs.unrealengine.com/4.26/AnimatingObjects/SkeletalMeshAnimation/NodeReference/Fabrik
13. https://oldwiki.frictionalgames.com/hpl3/game/scripting/function_reference/helper_ai
14. https://dev.epicgames.com/documentation/en-us/unreal-engine/root-motion-in-unreal-engine
15. https://wiki.frictionalgames.com/page/HPL3/Amnesia:_Rebirth/Scripting/cActorAnimController
16. https://docs.unrealengine.com/4.27/InteractiveExperiences/ArtificialIntelligence and https://www.kodeco.com/238-unreal-engine-4-tutorial-artificial-intelligence
17. https://github.com/BehaviorTree/BehaviorTree.CPP and https://crates.io/crates/bonsai-bt
18. https://docs.unrealengine.com/4.27/ProgrammingAndScripting/GameplayDebugger and https://dev.epicgames.com/documentation/en-us/unreal-engine/visual-logger-in-unreal-engine
19. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/include/ai/AINodeGenerator.h
20. https://wiki.frictionalgames.com/page/HPL3/Areas/PathNode_Area
21. https://github.com/recastnavigation/recastnavigation
22. https://github.com/janhohenheim/rerecast
23. https://dev.epicgames.com/documentation/en-us/unreal-engine/ai-perception-in-unreal-engine
24. https://dev.epicgames.com/documentation/en-us/unreal-engine/sound-attenuation-in-unreal-engine
25. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/HPL2/core/include/sound/SoundEntityData.h
26. https://dev.epicgames.com/documentation/en-us/unreal-engine/audio-volumes-in-unreal-engine
27. https://wiki.frictionalgames.com/page/HPL3/Areas/SoundScape_Area
28. https://ccrma.stanford.edu/~jos/pasp/Freeverb.html and https://lib.rs/crates/freeverb
29. https://valvesoftware.github.io/steam-audio/doc/capi/index.html
30. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMusicHandler.h and https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMessageHandler.h
31. https://dev.epicgames.com/documentation/en-us/unreal-engine/umg-anchors-in-unreal-engine-ui and https://dev.epicgames.com/documentation/unreal-engine/using-fonts-with-umg-in-unreal-engine
32. https://wiki.frictionalgames.com/page/HPL3/Gui
33. https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMainMenu_Options.cpp and https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxMainMenu_KeyConfig.cpp
34. https://dev.epicgames.com/documentation/en-us/unreal-engine/localization-tools-in-unreal-engine
35. https://forum.frictionalgames.com/printthread.php?tid=31279 and https://forum.frictionalgames.com/printthread.php?tid=36374 and https://forum.frictionalgames.com/printthread.php?tid=30664
36. https://github.com/projectfluent/fluent-rs
37. https://frictionalgames.com/?p=2470 and https://www.thesixthaxis.com/2024/01/08/amnesia-the-bunker-accessibility-patch-adds-closed-captions-and-more/
38. https://docs.unrealengine.com/4.27/InteractiveExperiences/UMG/UserGuide/ScreenReader
39. https://docs.unrealengine.com/4.27/AnimatingObjects/Sequencer/Overview and https://dev.epicgames.com/documentation/en-us/unreal-engine/creating-camera-cuts-using-sequencer-in-unreal-engine
40. https://oldwiki.frictionalgames.com/hpl3/game/scripting/sequences and https://oldwiki.frictionalgames.com/hpl3/game/scripting/function_reference/helper_sequences
41. https://wiki.frictionalgames.com/page/HPL3/Areas/Camera_Animation_Area
42. https://docs.rs/crate/ozz-animation-rs/latest and https://crates.io/crates/ozz-animation-rs
43. https://oldwiki.frictionalgames.com/hpl2/tutorials/script/monsterpathnodes
44. https://doc.photonengine.com/quantum/current/manual/navigation/customized-navmesh
45. https://frictionalgames.com/?p=1409
46. https://80.lv/articles/10-golden-rules-on-subtitles-for-games and https://gameaccessibilityguidelines.com/if-any-subtitles-captions-are-used-present-them-in-a-clear-easy-to-read-way/
