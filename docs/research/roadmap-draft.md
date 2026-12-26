# Draft: the order of work to 1.0.0

**The order on this page is replaced by `ROADMAP.md`,** which ends with a table from these version numbers to the new ones. The steps and their checks still hold, except 26.5, 27.2 to 27.4, 28.2, 28.3, parts of 28.1 and 28.4, 30.1, 30.3, 31.4 and 31.6: Felipe moved those after 1.0.

Written as a draft for Felipe to correct. What 1.0.0 contains is fixed in `engine-1.0-answers.md`; this page only orders it.

Words used: a *step* is one sitting with one automatic check. A *version* is a group of steps that ends in one thing you can see working. A *sample room* is a small level that shows one feature and is also its test. *Headless* means with no window. *Hash* is a number that shows two runs were exactly the same.

## How others order it

- **Godot** moved to small, regular releases after 4.0, whose freeze lasted six months. Work that is not ready [waits for the next release](https://godotengine.org/article/release-management-4-1/).
- **Bevy** works in short cycles, takes unready work out, and [sets no dates](https://bevy.org/learn/contribute/project-information/release-process/). It [no longer holds a release back for one feature](https://bevy.org/news/bevys-second-birthday/).
- **Fyrox** put out a [test release before 1.0](https://fyrox.rs/blog/post/fyrox-game-engine-1-0-0-rc-1/), with a tool to convert old projects, and left global illumination for a later major version.
- **Frictional** had core engine features, basic play and [a simple level editor first](https://frictionalgames.com/?p=1025) for Amnesia. On SOMA, new engine work [took about a year before real development began](https://www.pcgamer.com/au/frictional-games-says-soma-has-been-crazy-hard-to-make/), and much was redone.
- **Epic** tests Unreal in its own game: what troubles the Fortnite team [will trouble customers too](https://gamedeveloper.com/programming/inside-epic-games-dogfooding-of-unreal-engine-using-fortnite).
- **Saving** is [painful to add late](https://www.slashskill.com/how-to-build-a-save-system-for-your-game-complete-guide/), says one guide. It is one source, but our own code agrees: every new part of a game would have to be reopened.
- **Version numbers:** a new feature raises the middle number, a fix the last one ([SemVer](https://semver.org/)).

## Three ways to order it

| Way | What it gives | What it costs |
| --- | --- | --- |
| **A. Layer by layer.** All foundations, then all features, then the game | Least work done twice | Long stretches with nothing to see; the game tests the engine only at the end |
| **B. Dependency first, in thin slices.** Each version finishes one visible thing, with only the foundations it needs; the game grows beside it | Something to try in every version; mistakes show early; still dependency first | Some screens and formats are touched twice; needs discipline about what waits |
| **C. The game decides.** Build El Chiflón or the lighthouse and add what it asks for | The 5 USD game arrives soonest | Features the game does not need (car, terrain, Arabic, Workshop) pile up at the end; the engine bends to one game |

**Recommended: B.** It is the only one that keeps your three rules together: micro steps, dependency first, and a game that proves the engine. Two tie-breakers: anything every later step must obey goes early (saving, words in files, the agent's tools), then the smaller step goes first.

## Rules for every step

- Done means its check passed on Windows and Linux in that sitting. All earlier tests still pass.
- From 16.1 on, each new feature brings its sample room. No room, not done.
- Every drawing step reports its frame time. The goal is 30 frames a second at 1920x1080 on a GTX 1080.
- New finds become new lines. They never join a version that has started.
- **P** and **E** are the numbered steps of `docs/design/physics.md` and of `docs/design/editor.md` (branch `overnight/editor`). Their checks are written there and are not repeated.
- Versions keep phases 8, 9 and 10 of today's ROADMAP. "With" says what may run at the same time.

## What exists today

Read in the code and branches, not from the ROADMAP, which is behind.

- **On `overnight/playable-mine`:** the mine with menus and settings, the starter and `tickora-new`, fog and exposure areas, light probes with their baker, normal maps, bloom, film grain, asset packs with a checksum, muffled sound. ROADMAP still lists bloom and grain as not started.
- **Built on branches, not merged:** dressing, roof falls, lift bell, packaging and error log (`overnight/merge`); SSAO (`overnight/ssao`); P1 to P3 (`overnight/solver`).
- **Being built now:** P4 to P6, E1 to E5, and the two pitch demos.
- **Searched for and not found:** gamepad, skinned models (refused on load), FBX, particles, decals, glow and cut-out materials, metal and roughness, echo, translations, key remapping, saves other than recorded sessions, water, ropes, Blueprints, behaviour trees.

## The order

A bold row starts a version and says what you will see.

| Step | What | Needs | With | Done when |
| --- | --- | --- | --- | --- |
| **0.8.0** | **The mine in its best light** | | |  |
| 8.1 | Merge `overnight/merge`, then SSAO | none | alone | Full tests; with SSAO off the pictures are byte for byte as before; new goldens on both systems |
| 8.2 | Time per effect on the graphics card, with a limit that can fail a test | 8.1 | 8.3 | A scene made too heavy fails; the mine passes |
| 8.3 | Fog and exposure areas in the mine | 8.1 | 8.2 | Goldens; a scenario reads the exposure change between two areas |
| 8.4 | Baked light with bounces in the mine | 8.3 | 9.1 | The bake gives the same bytes on both systems; cost under its limit |
| **0.9.0** | **The mine played from start to end** | | |  |
| 9.1 | The monster hears the generator, with new balance | 8.1 | 8.2 to 8.4 | Bots win and lose within the written range; the proof scenarios pass |
| 9.2 | Goldens and scenarios from CI; compare ROADMAP item 9.10 with what was built | 8.4, 9.1 | 10.2 | CI green on both; a scenario starts outside and the way in shuts |
| 9.3 | A recorded session played by hand in the window | 9.2 | any | Its replay ends with the same hash. That it feels right is for Felipe |
| **0.10.0** | **A zip that anybody can run** | | |  |
| 10.1 | Packages built in CI (the workflow exists and has never run) | 8.1 | 9.x | The unpacked zip starts and plays headless on both systems |
| 10.2 | Crash folder: log, PC details, session | 8.1 | 9.x | A game made to crash leaves all three; the session replays |
| 10.3 | A game as `.exe` plus pack files | 10.1 | 10.2 | It runs with no loose assets; one changed byte is refused by name |
| 10.4 | Optional encryption, a new key for each game | 10.3 | 10.5 | Off by default; when on, no file header can be found in the pack and pictures are equal |
| 10.5 | `tickora-new` can copy the engine into the game's folder | 8.1 | 10.x | The new game builds offline with the engine's folder renamed |
| **0.11.0** | **An agent furnishes a room** | | | **E1 to E5**, being built. Seen: an agent places a lamp, takes a picture, undoes it and saves. E3 is alone in `tickora-render`. |
| **0.12.0** | **Walk through rooms of any shape** | | | **P4 to P18 and P22 to P27.** Seen: stairs, ledges, ladders and crawl spaces in the small game `rooms`. P7 to P17 run side by side. P18 is the first stop check of the port. Runs beside 0.10.0, 0.11.0 and 0.13.0. |
| **0.13.0** | **The editor opens** | | | **E6 to E11.** Seen: open a project, fly, pick, move, copy, and drag a glTF model in. Needs 0.11.0 and a newer Rust on this PC. Runs beside 0.12.0 and 0.14.0. |
| **0.14.0** | **Grab, throw and hide** | | | **P19 to P21 and P28 to P37.** Seen: throw a bottle and the creature goes to look; doors, drawers and valves follow the mouse. P29 is the stop or go on speed. P37 is Felipe playing it. |
| **0.15.0** | **Play inside the editor, beside the agent** | | | **E12 to E18**, then two steps that no design has worked out yet. |
| 15.1 | A Rust change rebuilds and returns to the same moment | E14, E18 | 15.2 | Same tick and hash after a rebuild that changes no rule; undo list kept |
| 15.2 | The agent can do all that a person can | E16 | 15.1 | A test lists every editor command and fails if one has no agent tool. Later panels must pass it too |
| **0.16.0** | **Every new game has a title, saves and settings** | | |  |
| 16.1 | Sample rooms: one level for each feature, run as tests | E13 | 16.3 | CI runs them all; a listed feature with no room fails |
| 16.2 | Save the whole world in one call | P35, 16.1 | 16.3 | Saved at random ticks and loaded in three games, then 600 ticks with equal hashes; a part that cannot be read back fails a test |
| 16.3 | Menus and settings moved from the mine into the engine | 9.2 | 16.1, 16.2 | The mine's screens are unchanged; the starter gets them |
| 16.4 | Named actions, and remapping of any key | 16.3 | 16.6 | A win scenario passes with every key changed |
| 16.5 | Any controller | 16.4 | 16.6 | A made-up controller plays the win scenario |
| 16.6 | Translations: words in one file for each language | 16.3 | 16.4 | A missing word fails; the starter runs in English and Spanish |
| **0.17.0** | **Real surfaces and air** | | | One step after another, because all change `tickora-render`. Can begin after E3 and 8.2, beside everything else. |
| 17.1 | PBR: metal and roughness | E3, 8.2 |  | Test balls match the formula's numbers; goldens recorded again once |
| 17.2 | Cut-out materials | 17.1 |  | A grate shows what is behind it, and so does its shadow |
| 17.3 | Glowing materials | 17.1 |  | Brightness as set, also in the dark |
| 17.4 | Glass | 17.2 |  | Two panes, one behind the other, draw in the right order from both sides |
| 17.5 | Material panel with textures and sliders | 17.1 to 17.4, E8 |  | Moving a slider is one step in the undo list and changes the picture |
| 17.6 | Decals | 17.1 |  | A stain follows the wall and does not reach the next one |
| 17.7 | Particles, with a panel | 17.2, E8 |  | The same seed gives the same picture on every run |
| 17.8 | Very basic mirrors and reflections | 17.1 |  | A lamp shows at the mirrored place; can be switched off |
| **0.18.0** | **Ready-made objects that only need settings** | | |  |
| 18.1 | Prefabs: several things saved as one | E9 | 18.2 | A change in the prefab reaches every copy; own settings of a copy stay |
| 18.2 | Areas: stick, zoom, hiding spot, no-go for monsters | P27, P34, E8 | 18.1 | One scenario each; the creature never enters a no-go area in 100,000 ticks |
| 18.3 | Doors and drawers | 18.1, P31 | 18.4 to 18.8 | Placed by settings alone: locked, unlocked, saved half open |
| 18.4 | Levers and wheels | 18.1, P31 | same | A lever opens a linked door with no code |
| 18.5 | Lamps | 18.1 | same | Bulb, light, hum and switch agree after a save |
| 18.6 | Notes and pickups | 18.1, 16.6 | same | Read in two languages; picked up once, also after a load |
| 18.7 | Breakable objects, as swaps for pieces cut in advance | 18.1, P32 | same | Breaks above its set speed and not below; makes noise; stays broken after a load |
| 18.8 | Path nodes placed by hand, next to automatic ones | P33, E9 | same | A route uses a hand-placed node; an unreachable one is reported |
| **0.19.0** | **A game that remembers** | | |  |
| 19.1 | Inventory | 18.6, 16.4 | 19.4, 19.5 | Take, use, drop, save |
| 19.2 | Item combining | 19.1 | 19.3 | Every listed pair works; others are refused |
| 19.3 | Journal pages | 18.6 | 19.2 | Pages keep their order after a load |
| 19.4 | A generic meter that drives screen effects, sounds and events | 16.2 | 19.1 | Fear, oxygen and battery are three settings files, no code |
| 19.5 | Separate levels, loaded one at a time, that remember everything | 16.2, E13 | 19.1 | Leave a room in disorder, return, same hash of its things |
| 19.6 | Checkpoints | 19.5 | 19.2 | Death returns to the last one; no loop of dying at once |
| **0.20.0** | **The first Blueprint** | | |  |
| 20.1 | Graph file: the graph itself, box positions apart | E1 | 0.19.0 | 10,000 random graphs come back the same; moving a box changes only the positions section |
| 20.2 | The runner: events, choices, waits, variables | 20.1, 16.2 | 20.4 | Same hash on both systems; saved in the middle of a wait; an endless loop is stopped and named |
| 20.3 | Boxes for every object kind and engine function | 20.2, 18.x, 19.4 | 20.4 | A kind with no boxes fails a test |
| 20.4 | Graph panel | 20.1, E9 | 20.2 | Wires drawn by mouse and by agent give the same file |
| 20.5 | A door scare in the starter, changed while it runs | 20.3, 20.4 | none | Scenario passes with the new graph and no build |
| **0.21.0** | **A whole game without Rust** | | |  |
| 21.1 | Whole objects made as Blueprints | 20.5 | none | Two copies keep their own variables, also after a save |
| 21.2 | Reusable functions and macros | 21.1 | 21.3 | Used in two graphs; one change reaches both |
| 21.3 | Construction scripts | 21.1 | 21.2 | A fence grows with its length setting; undo is one step |
| 21.4 | Live debugging | 21.1 | 21.5 | Stops at a chosen box and shows its values; the hash is unchanged |
| 21.5 | Menu and HUD graphs | 21.1, 16.3 | 21.4 | Title, pause and a meter on screen from graphs alone |
| 21.6 | The starter with no Rust | 21.2 to 21.5 | none | Its win and lose scenarios pass on a machine without Rust |
| **0.22.0** | **A creature with a moving body** | | |  |
| 22.1 | glTF import of bodies with a skeleton | 17.1 | 0.19.0, 0.20.0 | A test body bends to known points |
| 22.2 | Playing and blending clips | 22.1 | 22.4 | Halfway between two clips gives the known pose |
| 22.3 | State machines, drawn as a graph | 22.2, 20.4 | 22.4 | Walk, run and attack follow the creature's mode; same hash |
| 22.4 | FBX import | 22.1 | 22.2 | The same body from FBX and glTF gives the same points within a limit |
| **0.23.0** | **A creature that thinks** | | |  |
| 23.1 | Behaviour trees as text | 20.1, P34 | 0.22.0 | Today's stalker written as a tree makes the same choices |
| 23.2 | The same tree as a graph | 23.1, 20.4 | 23.3 | Graph and text give one file |
| 23.3 | Ready-made hunter with settings | 23.1, 22.3 | 23.2 | Three creatures from three settings files; bots escape within the written range |
| 23.4 | View of what a creature sees, hears and plans | 23.1, P27 | 23.5 | A picture and a text agree on why it did not come |
| 23.5 | View of collision and triggers in the editor | 18.2, P27 | 23.4 | Every area and shape of a sample room is drawn and named |
| **0.24.0** | **Rooms you can hear** | | | Can begin at once; panels wait for E8. It touches `tickora-audio`, which nothing else does. |
| 24.1 | Echo zones | none | 24.3 | Fade time measured in two rooms; same sound hash on both systems |
| 24.2 | Mixer with sliders | E8 | 24.1 | A slider changes measured loudness by what it says |
| 24.3 | Music that reacts | none | 24.1 | A hunt changes the music on a beat, with no click |
| 24.4 | 3D sound for headphones | 24.1 | 24.2 | Above, behind and left measure differently, as the reference data says |
| 24.5 | Sounds put together in a settings panel | 24.2 | 24.4 | A footstep with five takes made with no code |
| **0.25.0** | **Everybody can play it** | | |  |
| 25.1 | Any font (TTF, OTF), European letters | 16.3 | most | Every letter of a sample text is drawn, none as an empty box |
| 25.2 | Chinese, Japanese and Korean | 25.1 | 25.4 | Same check; lines break where they may |
| 25.3 | Arabic | 25.1 | 25.4 | Joined letters, right to left, with numbers inside |
| 25.4 | Subtitles and captions | 25.1, 16.6 | 25.2, 25.3 | Every voice and creature sound has one, or the test fails |
| 25.5 | Text size and colour-blind modes | 25.1 | 25.6 | No text cut at the largest size; key colours stay apart |
| 25.6 | Less camera shake and head movement | 16.3 | 25.5 | At zero the camera path is smooth and the hash is unchanged |
| **0.26.0** | **Water, ropes and wheels** | | |  |
| 26.1 | Water that floats things, and how it looks | P36, 17.4 | 26.3 | Wood floats, iron sinks, both come to rest |
| 26.2 | Swimming | 26.1, 19.4 | 26.3 | In, under and out again by bot, with a meter for air |
| 26.3 | Ropes and chains | P21 | 26.1 | A hanging weight rests at the right length; saved in mid swing |
| 26.4 | Carts and trolleys | P21 | 26.1 | A cart rolls down a bend, stops at the end and can be pushed |
| 26.5 | Four-wheeled car with suspension and steering | 26.4 | 26.1 | A set course is driven, same hash; needs the wheel joint the port leaves out |
| **0.27.0** | **Build a place by hand** | | |  |
| 27.1 | Simple shapes, with holes cut in them | E9, P23 | 27.3 | A wall with a door hole: closed surface, and the player walks through |
| 27.2 | Modelling mode: automatic UVs, moving a model's origin | E9, 17.5 | 27.3 | A SketchUp model through glTF gets UVs with no overlap; moving the origin moves nothing in the picture |
| 27.3 | Ground shaped with a brush (starts with P38) | P38, E9 | 27.1 | One stroke is one undo; the player walks the new hill |
| 27.4 | Paint the ground, scatter plants | 27.3, 17.2 | 27.1 | The same seed gives the same plants, none inside a wall; cost under its limit |
| **0.28.0** | **Drop any file in** | | | All six can run side by side. |
| 28.1 | PNG, JPG, TGA, TIFF, WebP, BMP | E11 | 28.x | One picture in each kind gives the same pixels, JPG within a limit |
| 28.2 | HDR, EXR | E11 | 28.x | Values above white survive |
| 28.3 | PSD, KRA | E11 | 28.x | The flat picture equals the PNG its program exports |
| 28.4 | WAV, OGG, MP3, FLAC, AIFF | E11 | 28.x | Same length and loudness in each kind |
| 28.5 | OBJ, `.blend` | E11 | 28.x | The same model as its glTF |
| 28.6 | CSV tables | E11 | 28.x | A wrong cell is named by row and column; a changed table reaches the running game |
| **0.29.0** | **A cutscene** | | |  |
| 29.1 | Timeline: tracks for camera, objects, sound and events | 20.2, 22.2 |  | Saved and loaded in the middle, same end |
| 29.2 | Timeline window | 29.1, E9 |  | Moving a key is one undo step; the picture follows |
| **0.30.0** | **Projects that last** | | | Can run side by side. |
| 30.1 | Git panel that works on the PC alone | 0.15.0 | 30.x | Save a version, compare, go back, with no network |
| 30.2 | Convert old projects, with a backup and a list of changes | 0.15.0 | 30.x | A saved project from each version since 0.13.0 opens, and the backup is equal to the original |
| 30.3 | Plugins folder in each project | 0.15.0 | 30.x | A sample plugin adds an object kind and a panel; removing it leaves the project open |
| 30.4 | Developer console, left out of finished games | 15.2 | 30.x | Same commands as the agent; a finished game has none unless switched on |
| 30.5 | New Project with the horror starter and an empty room | 21.6 | 30.x | Both open, play and package with no Rust |
| **0.31.0** | **Anyone downloads the editor** | | |  |
| 31.1 | Editor zip for Windows and Linux | 21.6, 30.5 | 31.2 | On a clean machine: unpack, new project, play, package |
| 31.2 | Steam Deck and Steam Input | 16.5, 10.3 | 31.1 | Readable at 1280x800 and played by controller alone; a real Deck is a hand check |
| 31.3 | Mods: a mods folder, custom stories, the editor for players | 31.1, 19.5 | 31.2 | A sample story runs over the finished game and its saves stay apart |
| 31.4 | Steam Workshop | 31.3 | 31.5 | A local stand-in uploads and installs; the real one is a hand check |
| 31.5 | Website with a written guide | 31.1 | 31.4 | Every example in it is run by CI; no dead links |
| 31.6 | Signed programs through SignPath | 10.1, 31.1 | 31.5 | Windows reports a valid signature. The answer is theirs |
| **0.32.0** | **The finished game, and then 1.0.0** | | | The game grows beside the engine, one part when its features exist: G2 with 0.19.0, G3 with 0.24.0, G4 with 0.26.0, G5 with 0.29.0. The same steps serve either game. |
| G1 | Ten-minute test of the main idea (the pitch demos) | running |  | A bot finishes it; Felipe picks one |
| G2 | First part, in levels and physics (includes P40 if it is the mine) | G1, 0.19.0 |  | Bots finish it; a check finds no way to get stuck |
| G3 | The part with the hunter | G2, 0.23.0, 0.24.0 |  | Escape rate within the written range |
| G4 | The part with water, or the lighthouse's own set piece | G3, 0.26.0 |  | As G2 |
| G5 | Beginning, end, notes, voices, captions, two languages | G4, 0.25.0, 0.29.0 |  | Whole game by bot, saved and loaded at every checkpoint |
| G6 | Trial with people, store page | G5, 31.2 |  | The six checks in `five-dollar-game.md` |

**1.0.0 is reached when** every sample room passes on both systems, G6 passes, the level, graph and save formats become version 1, and what games may rely on (`docs/compatibility.md`) is accepted.

## What can run at the same time

| Lane | Order inside the lane | Free to start |
| --- | --- | --- |
| World | P4 to P37, then 0.18.0, 0.19.0, 0.26.0 | now |
| Editor | E1 to E18, 0.20.0, 0.21.0, 0.27.0, 0.29.0, 0.30.0 | now |
| Picture | 0.8.0, E3, 0.17.0, 0.22.0 | now |
| Sound | 24.1, 24.3, then the rest | now |
| Game frame | 0.10.0, 16.3 to 16.6, 0.25.0, 0.28.0 | after 8.1 |

The lanes meet at 0.16.0 (saving needs physics) and at 0.20.0 (boxes need objects). Only one step at a time may change `tickora-render`, and builds share one PC.

## Does every 1.0.0 feature have one place?

Checked by hand, heading by heading, against `engine-1.0-answers.md`.

| Heading | Where |
| --- | --- |
| Editor | UE4 layout and own look E6, E10; editing by hand E7 to E9; Play in both places E14, E15; live agent changes E16; one undo list E2; SketchUp 27.2 |
| Blueprints | Text file 20.1; whole objects 21.1; functions and macros 21.2; construction scripts 21.3; live debugging 21.4; menus and HUD 21.5; full game without Rust 21.6 |
| Frictional: areas | Climb P26; stick, zoom, hiding, no-go 18.2; checkpoint 19.6 |
| Frictional: objects | Doors, drawers 18.3; levers, wheels 18.4; lamps 18.5; notes, pickups 18.6; breakables 18.7 |
| Frictional: rest | Path nodes 18.8 (automatic P33); meter 19.4; inventory 19.1; combining 19.2; journal 19.3; levels that remember 19.5; water 26.1; swimming 26.2; ropes and chains 26.3 |
| Physics | `physics.md` P4 to P38; breakable objects 18.7; carts and trolleys 26.4; car 26.5 |
| Characters | glTF 22.1; blending 22.2; state machines 22.3; FBX 22.4; behaviour trees 23.1, as a graph 23.2; hunter 23.3 |
| Visuals | Baked light 8.4; PBR 17.1; cut-out 17.2; glow 17.3; glass 17.4; sliders 17.5; decals 17.6; particles 17.7; mirrors 17.8 |
| Sound | Echo 24.1; mixer 24.2; music 24.3; headphones 24.4; panel 24.5 |
| Text and access | Translations 16.6; remapping 16.4; fonts and European 25.1; Chinese, Japanese, Korean 25.2; Arabic 25.3; captions 25.4; text size, colour-blind 25.5; camera 25.6 |
| Saves, change, controllers, crashes | Save 16.2; files while running E18, 20.5, 28.6; Rust 15.1; controller 16.5; Steam Input 31.2; crash folder 10.2 |
| Shipping | Packs 10.3; encryption 10.4; Steam Deck 31.2; editor zip, Windows and Linux, no Rust 31.1; signing 31.6 |
| Mods, files, templates, learning | Mods and stories 31.3; Workshop 31.4; pictures 28.1 to 28.3; sound 28.4; OBJ, `.blend` 28.5; CSV 28.6; New Project 30.5; website 31.5; sample rooms 16.1 |
| Agent and debugging | Agent does everything 15.2; asks before deleting E16; terminal E17; creature view 23.4; collision and triggers 23.5; time per effect 8.2; console 30.4 |
| Levels and modelling | Separate levels 19.5; shapes and holes 27.1; UVs and origin 27.2; ground 27.3; paint and plants 27.4 |
| The rest | Timeline 29.1, its window 29.2; plugins 30.3; conversion 30.2; backups E18; Git panel 30.1 |
| Proof | Game worth 5 USD G1 to G6 |

**Could not be placed fully:**

- **The endless mine.** The answers say "perhaps". It is question 9.
- **Crawling on the knees.** El Chiflón's idea needs it and the answers do not name it. P25 has a low passage walked while crouching.
- **"As comfortable by hand as UE4".** No test can prove it. It needs Felipe using the editor at 0.13.0 and 0.15.0.
- **Partly outside our hands:** SignPath's answer, Steam Workshop, a real Steam Deck, a real GTX 1080. Each has a stand-in test and one hand check.

P39 (many static pieces) is left out on purpose: the design says only to do it if a level needs it.

## After 1.0.0

- **1.5.0:** ragdoll mixed with animation.
- **2.0.0:** cloth, full destruction, script language, material graph, polished mirrors and reflections. Perhaps co-op.
- **2.0.0 or later:** sound graphs. **After 2.0.0:** video.
- **3.0.0:** feet and hands that reach, animations shared between characters.
- **No version named:** VR, a chat panel, leaning, an easier creature mode, the game that was not picked first.

## Biggest risks

| Risk | What we do |
| --- | --- |
| The list is close to a full engine, and most of it is not built | Every version is useful alone; slices mean we can stop anywhere with something that works |
| The physics port fails its checks at P18, P21 or P29 | Those are stop points, early on purpose; the picture, sound and editor lanes do not wait |
| Blueprints are large and sit on the longest chain | The file and runner (20.1, 20.2) start before the objects are finished |
| Nobody has measured a GTX 1080 | 8.2 comes first; question 11 |
| PBR changes every picture | One change, before the real game's art is made |
| Lanes fight over `tickora-render`, this PC and the goldens | One owner at a time; merge after each step |
| The game is left to the end | G1 to G5 are tied to versions; a version with a game part is not done without it |
| Steps with no design yet turn out too big | Each version from 0.16.0 on gets a short design first; a step whose check does not fit one sitting is split |

**Records only Felipe can start:** the PRD still calls an editor a non-goal; the editor, the project files, Blueprints, and rooms that leave the tile grid (ADR 0003) each need his decision.

## Questions for Felipe

The first option is the recommended one.

1. **Which way of ordering?** *B, thin slices:* visible in every version and still dependency first. Or A, by layers. Or C, the game decides.
2. **What gets a version number?** *Each visible result raises the middle number, and fixes raise the last:* it follows SemVer and keeps releases few. Or every micro step gets its own middle number: more tags, and most show nothing new.
3. **A version is ready before its turn?** *It takes the next free number:* nothing finished waits, as Bevy does. Or numbers stay fixed and it waits.
4. **When is the first public download?** *At 0.10.0, with the mine:* the packaging is nearly built, stars need something to try, and signing asks for earlier releases. Or at 0.21.0, when no Rust is needed. Or only at 1.0.0. It also needs the project name.
5. **Which game proves 1.0.0, and when do you pick?** *After playing both pitch demos, before G2:* no engine step before G2 depends on it. Or El Chiflón now, as written. Or both, which doubles the content work.
6. **Ready-made objects or Blueprints first?** *Objects first:* Blueprints then have doors and lamps to control. Or Blueprints first: sooner to show, with little to connect.
7. **Saving at 0.16.0, or late?** *At 0.16.0:* every later feature is then tested with saving from its first day. Or after the objects: fewer changes to the save, but all of them reopened.
8. **PSD, KRA and `.blend`: how much?** *The flat picture, and `.blend` through an installed Blender:* it covers daily use. Or layers and our own `.blend` reader: far more work, and Blender changes its format.
9. **The endless mine?** *Outside the 1.0.0 gate, after the story:* the story earns the price. Or inside the gate. Or never.
10. **Is the six-point check in `five-dollar-game.md` the proof of "worth 5 USD"?** *Yes, with testers you choose:* it is the only part a test cannot decide. Or your own judgement alone. Or real sales, which come too late to gate a release.
11. **Who measures on a GTX 1080?** *Find one person with the card before 0.17.0 ends:* the costly effects arrive there. Or estimate from the RTX cards we have until G6, and risk cutting effects late.
12. **How should this enter `ROADMAP.md`?** *One line for each version, with steps only for the current one and the next two:* it stays under 150 lines and is easy to change. Or every step at once: complete, and too long to read each session.
