# How far is Tickora from being as usable as Unreal Engine 4?

For the talk with Felipe about what 1.0 must contain. Everything here is a proposal; the scope is his decision. It joins four reports: `ue4-usability-content.md`, `-characters.md`, `-shipping.md` and `-scripting.md`. Sources and details are there.

## The short answer

**For a small indoor game on a flat map of square tiles, Tickora is already usable by an agent.** One command makes a playable game with a lamp, a creature and a door. The agent can play it, look at it, listen to it and prove that it works. We found no equal to that in the Unreal or Frictional pages we read.

**For a game like Amnesia: The Bunker, it is not there yet. Four large pieces are missing:**

1. **Physics:** rooms of any shape, stairs, and objects you can grab and throw. Approved, not built.
2. **A level file:** one text file that says where every wall, lamp, sound and creature is. Today this is split between a text map and program code.
3. **Animated creatures:** a body that bends with a skeleton inside. Today the engine refuses such models, and the mine's creature is 969 lines of code written only for it.
4. **Saving a game:** today only the player's key presses are kept, and the whole run is played again to get back.

About twenty medium and small pieces come after those. For most of them HPL (Frictional's engine; HPL3 is the version behind The Bunker) shows what to build.

**For a person who wants to drag things in a window, Tickora is far from Unreal, on purpose.** The PRD leaves a visual editor out of version 1, because the agent does that work through text and commands.

## Words used

- **Agent tools (MCP):** the commands the coding agent uses to run the game, take a picture or listen.
- **Tick:** one step of the game, 60 in a second. **Replay:** running the same key presses again to get exactly the same game.
- **Rust:** the language the engine is written in. A change in Rust must be built again before you see it.
- **Library:** code by others that we can use. Each new one needs Felipe's approval.
- **Size:** S is small work in one place, M is a new part with its tests, L is several steps and a design first. These are estimates, not measurements.

## The gaps, in the order they depend on each other

"Reuse" says what we take, copy as an idea, or already have. A row can start when the rows it needs are done.

| # | Gap | What it lets a person or an agent do | Size | Reuse | Proposal and reason |
| --- | --- | --- | --- | --- | --- |
| 1 | Work on branches now: packaged download, crash log, contact shadows (SSAO), roof falls and lift, mine dressing | Give someone a zip that runs; read why a game stopped; darker corners | In progress | Our own | **In 1.0.** Nearly done, and a game nobody can download wins no stars |
| 2 | Physics | Build rooms of any shape; climb, crouch, throw a bottle to distract the creature | L | `box3d-rust` and `fixed3d`, already chosen | **In 1.0.** Felipe chose it; row 4 needs its rays, row 8 its walking routes, and row 3 is designed with it |
| 3 | Level file | Change a whole room without touching code | L | The level data planned with physics; HPL3's map as the model | **In 1.0.** Rows 4, 5 and 6 write to it |
| 4 | Agent tools to list, place, move and check things, put them on the floor or a wall, and draw a plan with names | Furnish a room in a few commands and find floating or overlapping pieces | M, twice: placing, then checks | Our MCP tools; the rays that physics brings | **In 1.0.** This is the agent's level editor, the main point of the project |
| 5 | Ready objects, called prefabs: a lamp with its bulb, light, hum and switch in one | Place a working lamp by name | M | HPL's entity files, as an idea | **In 1.0.** Without them each game builds its lamps again in code |
| 6 | Event rules: when the player enters here, if the lamp is on, then play a sound and shut the door. Includes areas, locks, keys | Make a scare or a locked door without building again | M | Source's wiring and HPL3's trigger areas, as ideas; `Timeline` from the events branch | **In 1.0.** Scares and doors are most of what a level adds |
| 7 | Animated creatures: skeleton, clips such as walk and attack, fades between them, feet and head that follow the world | Use a free or bought creature model | L, then M | The `gltf` library we have; ozz-animation as reference; our two-bone reach | **In 1.0.** The creature is the game, and its picture is what people share |
| 8 | Creature brain: more ready behaviour (break a door, flee, lurk) and noticing you slowly. Its walking routes come with physics | Give each creature its own character with numbers, not code | M | Our `Stalker`; HPL2's list of states, as an idea | **In 1.0.** Slow noticing is what makes hiding fair |
| 9 | Picture of what the creature sees, hears and plans | See at a glance why it did not find you | M | Our wireframe view and MCP tools | **In 1.0.** Saves the most time when a creature acts wrong |
| 10 | Save game | Stop and continue later; use a save lamp | L | HPL3's idea that the engine saves by itself; our component list | **In 1.0.** A game longer than one sitting needs it. Late, since rows 2, 6 and 8 add things to save |
| 11 | Reload: see a changed file without a restart; after a code change return to the same moment | Try ten versions of a room quickly | M | Our replay; `notify` library for the window | **In 1.0.** It shortens every other job |
| 12 | Surfaces with holes (grates), glow (lit bulbs) and dirty marks on walls (decals) | Dress a room with blood, damp and signs, and hide repeated pieces | M, then M | HPL3's material types and decals, as ideas | **In 1.0.** Basic to the look of the genre |
| 13 | Particles: dust, sparks, steam, drips | Dust in the torch beam | M | HPL3's list of settings, as an idea | **In 1.0.** Cheap, and it shows well in pictures |
| 14 | Light and colour: choose the nearest lights by itself, stop light leaking through walls, colour grading, brightness and fog areas in the level file, finish baked bounced light | A dark hall that differs from a lit office | S to M each | Our probe baker and area code; HPL3's light masks | **In 1.0,** measured against 30 frames a second on a GTX 1080 |
| 15 | Glass and water | Windows, bottles, flooded rooms | L | HPL3's public wiki | **After 1.0.** Row 12 gives most of the look for less |
| 16 | Sound: echo by room, background sound areas, louder and quieter groups, hunt music | A hall that sounds large; a creature you hear over the wind | M each | Freeverb, rewritten in whole numbers; the mine's sound areas; HPL2's music rules | **In 1.0.** Hearing is half of this genre, and sound is already our best part |
| 17 | Menus, settings, quality presets and changeable keys in every new game | Start a game that already has a title, pause and options screen | M, three times | The mine's screens, moved into the engine | **In 1.0.** Mostly moving our own work; a dark game needs a brightness setting |
| 18 | Notes to read and things to carry | Codes, keys and story, as in The Bunker | M | HPL3's idea of simple screens | **In 1.0.** The locks of this genre depend on them |
| 19 | Words in files per language, and captions with direction | Ship in Spanish and English; let a deaf player notice the creature | M, twice | Our sound events already carry the place | **In 1.0.** Moving words out of the code gets harder with each game |
| 20 | Gamepad | Play from the sofa | M | `gilrs` library | **After 1.0,** soon. It needs row 17 first and does not help an agent |
| 21 | Drawing time measured on the graphics card, with a limit that fails a test; a time limit on a stuck card | Know which effect is slow | M | `wgpu-profiler` library | **In 1.0.** The GTX 1080 goal cannot be kept without it |
| 22 | Second lesson, small examples, guide site, licence, contributing file, place to show games | A stranger can learn, ask and share | S to M each | GitHub's own features | **In 1.0.** Agents copy working examples, and it serves the stars goal directly |
| 23 | Faster drawing of many copies, smaller textures, shadows drawn once | Rubble everywhere; more shadow lamps | M each | HPL3's shadow setting; `intel_tex_2` library | **After 1.0,** unless row 21 shows the GTX 1080 needs it |
| 24 | Command window with live numbers | Tune the lamp while playing | M | Our own | **After 1.0.** An agent changes files; reload covers most of it |
| 25 | Mods: players change the game | Fan-made stories, as SOMA and The Bunker have | M for files, L for rules | HPL3's two kinds of mod | **After 1.0.** It needs a finished game and stable files first |
| 26 | Editor window, and Blueprints-style node editor (boxes joined by wires) | A person builds without an agent and without code | L each | `egui`, `egui-snarl`, or Blender as the window | **After 1.0.** The largest cost, for the user we serve second. Rows 3 and 6 are what it would edit |
| 27 | Falling limp bodies (ragdolls), sound in height over headphones, clips that move the body | Better falls, lunges and hearing | L, L, M | The physics port; Steam Audio; ozz | **After 1.0.** Nice to have; none blocks a game |
| 28 | Outdoor ground and grass | Large landscapes | L and M | None fits as it is | **After 1.0, only if a game needs it.** The mine yard works with models |
| 29 | Node graphs for materials, baked light pictures (lightmaps), film timeline, talking faces | Film scenes and free surface effects | L each | None needed | **Never,** unless the kind of game changes. HPL3 does well without the first two, and the genre hides faces |

**If that is too much for 1.0,** I would move rows out in this order: 13, music from 16, second language from 19, baked light from 14. I would not cut 2, 3, 4, 6, 7, 10 or 22.

**What we do not know:** nobody has run Tickora on a GTX 1080, and no source proves what brings GitHub stars.

## Decisions, in the order to take them

The first option is always the recommended one. An early answer settles or shrinks later ones. Left out because Felipe or the notes already settled them: physics and its solver, path nodes for walking routes, jump and climb, no dependence on GitHub, 30 frames a second, what the monster hears.

### First: what 1.0 is, and how a game is written

| # | Question | Recommended, and why | Other options |
| --- | --- | --- | --- |
| 1 | What must 1.0 prove? | **An agent can make a short Bunker-style game, from new project to download, with the rows marked "In 1.0".** It tests both goals with one real result | (b) Only what the coal mine needs: sooner, but other games hit walls. (c) Close to all of Unreal, editor included: far more work, mostly for people without an agent |
| 2 | Who places things in a level, and with what? | **The agent, with a text level file and tools; a person looks around and says what to change.** Fits the PRD, and an editor can be added on top | (b) Blender as the editor: free and complete, but its files are hard for agents and git. (c) TrenchBroom: quick for block rooms, poor for modelled pieces. (d) Our own window: closest to Unreal, most work |
| 3 | How are doors, scares and events written? | **A text file of rules (when, if, do), and Rust for anything harder.** Closest to where HPL3 went; no build to change a scare. Test it against plain Rust on five changes first, and stop if it does not win | (b) A small script language, Rhai: more freedom, a second language. (c) Nodes and wires as in Blueprints: best for people who do not code, by far the most work. (d) Rust only: no work now, a build for every scare |
| 4 | Which text format, for levels and rules alike? | **JSON, the format our test files use.** Agents know it and nothing new is needed. The reports proposed two formats; one is simpler | (b) Our own short format: nicer to read, more to maintain. (c) TOML or RON: a new library for a small gain |
| 5 | How much may a rule do? | **Conditions, flags, counters, waits, and calling Rust.** Enough for "after the third knock", still readable | (b) No flags or counters: simpler, more Rust. (c) Sums and loops: then it is a language, and Rhai is better |
| 6 | How are longer scripted scenes written? | **As a list of steps with waits in the same rules file, like HPL3's sequences.** One system to learn and test | (b) Rust functions. (c) A film timeline as in Unreal: suits film scenes, which first-person horror seldom has |
| 7 | What does a person see of the rules? | **A drawn picture of them, and a log of what ran and why not.** Cheap, and shows whether an editor is wanted | (b) Rules that light up in the game window: better for demos, more work. (c) A node editor at once: changes the PRD |
| 8 | When is a script language added? | **When a real game needs something rules cannot say.** Rhai would be tested first | (b) Together with the rules: two new things to prove at once. (c) Never: limits people who make mods |
| 9 | Which game uses the rules first? | **The starter.** It is small, and every new game begins there | (b) The mine: better showcase, but its finished tests must be redone. (c) Both: more risk |
| 10 | When does work on the rules start? | **After the events branch is merged.** Both touch the same code | (b) Now, with conflicts. (c) After physics: final areas and doors, but a long wait |

### Then: saving and changing a game

| # | Question | Recommended, and why | Other options |
| --- | --- | --- | --- |
| 11 | How does a game save? | **Save the state of the game, and keep the key presses since then.** Loads at once and can still be replayed | (b) Key presses only: nothing to build, slower with every hour, broken by any rule change. (c) Each game writes its own, as in Unreal: every agent repeats the work |
| 12 | How does a changed file reach a running game? | **The agent asks for a reload; only the window watches files. Looks change at once; new rules, maps or code replay the run to the same moment.** Tests stay exact | (b) Swap everything in place: instant, but the run can no longer be proved. Can be added later, marked as such. (c) Patch running code with Subsecond: fast, limited, can crash. (d) Restart, as now |
| 13 | What happens to an old recorded run when the rules changed? | **Warn, using a fingerprint of the rules.** Small, and explains a different ending | (b) Refuse to load it. (c) Keep the old rules inside each recording: always works, larger files |

### Then: creatures, picture and sound

| # | Question | Recommended, and why | Other options |
| --- | --- | --- | --- |
| 14 | Is a creature's exact pose part of the rules, or only of the picture? | **Only the picture; the rules know which clip plays and when a blow lands.** Keeps replays exact | (b) Part of the rules: you could hit an exact limb, but it costs more each tick |
| 15 | What plays the animation clips? | **A small player of our own, with ozz as the guide.** The ready ones need an unfinished Rust version or a C++ build | (b) `ozz-animation-rs`: less code, needs that Rust version and C++ tools. (c) The C++ ozz: proven, adds a C++ build to every game |
| 16 | How is a creature's brain built? | **Named states with ready ones to choose from, as HPL2, and numbers in a text file.** Ours is nearly that | (b) Behaviour trees, as Unreal: easy to recombine, a new idea on code that works. (c) Each game copies our code and edits it |
| 17 | How do surfaces work? | **Fixed kinds with settings, as HPL3.** Simple, and each kind's cost is known | (b) A node graph, as Unreal: free, large, and each graph must be timed. (c) Fixed kinds, plus drawing code a game can add: possible later |
| 18 | Blood, damp and signs on walls? | **Thin pieces made when the level loads, as HPL3.** Cheap to draw | (b) Projected every frame, as Unreal: also works on moving things. (c) The first now, the second if blood on creatures is wanted |
| 19 | Dust, sparks and steam? | **Our own, with HPL3's settings.** Pictures repeat exactly, so tests work | (b) Effekseer: ready editor, but C++ and its own drawing. (c) Port ideas from `bevy_hanabi`: far more particles than needed |
| 20 | Light that bounces off walls? | **Finish the measuring points (probes) we have.** HPL3 uses the same | (b) Add lightmaps: finer, slow to make, and bad with flickering lamps |
| 21 | How do rooms get their echo? | **Computed in our mixer, set by areas as in HPL3.** Every sound fits every room and the agent can measure it | (b) Record sounds in rooms of three sizes, as SOMA: better sound, many files. (c) Steam Audio: richest, but our tests cannot hear it |

### Then: the player's side

| # | Question | Recommended, and why | Other options |
| --- | --- | --- | --- |
| 22 | What draws menus and the in-game display? | **Our own simple buttons and sliders, as HPL3, starting from the mine's menus** | (b) Screens described in a text file with a layout library: better for complex screens, more work first |
| 23 | How are translations kept? | **One plain file per language, checked for missing words** | (b) Fluent: handles plurals and gender, new format and library |
| 24 | What is the least help every game gives players who need it? | **The Bunker's set: captions with direction, text size, less camera motion, no holding of keys, changeable keys** | (b) Subtitles only, the rest left to each game |
| 25 | Gamepad? | **The `gilrs` library.** Windows, Linux and vibration | (b) Our own code: no library, but breaks our rule against unsafe code. (c) Keyboard and mouse only |

### Last: making, sharing and extending

| # | Question | Recommended, and why | Other options |
| --- | --- | --- | --- |
| 26 | How do we measure drawing time? | **Our numbers plus `wgpu-profiler`.** The agent reads text, and a test can fail | (b) Also Tracy: a good timeline for a person, one more library with C++. (c) Processor time only, as now |
| 27 | A command window? | **One list of commands, for the agent first and a window later** | (b) The in-game window first, as Unreal. (c) None: change files and reload |
| 28 | What happens after a crash? | **A folder on the player's PC with the log, the run and the PC's details, which they can send.** No server, and the agent can replay it | (b) Also catch driver crashes: needs an exception to the rule on unsafe code. (c) Send reports online: against the PRD |
| 29 | How far do mods go? | **A folder that replaces art, maps and numbers** | (b) Mods with their own rules: needs decision 3 working. (c) None; people copy the project |
| 30 | Outdoor ground and grass? | **Leave out until a game needs them; build only fast drawing of copies** | (b) Ground from a height picture, after physics |
| 31 | What opens on GitHub? | **Discussions, a contributing file, forms for problems, and one download.** The download waits for the licence | (b) The same plus Discord: more contact, but someone must answer. (c) Problem reports only, as now |

The licence and the project name are also open; see `road-to-1.0.md`. The licence blocks 31 and any public 1.0.
