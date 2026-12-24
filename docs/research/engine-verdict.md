# Verdict on the Tickora engine

Judged on `overnight/merge` (21527ef) and the newer editor on `overnight/editor` (9d9a138), with the programs built in `target/editor/release`. "Repeated" means I ran it again myself, in a new game made with `tickora-new`. "Read" means I checked the code and did not run it. My pictures are in `work/trial/judge/proof/`; the auditors' are in `work/trial/maker/proof/`, `work/trial/engine/keep/` and `work/trial/stranger_proof/`.

The four points Felipe found, the dead menus and editor steps 10 to 15 are left out, because others are on them.

## The sentence

Guilty. Today Tickora is a framework for programmers with one demo and the start of a level editor. It is not yet an engine a person can make and sell a horror game with.

You can write a small tile-map horror game in Rust on it, and an agent can play and test that game well. In the editor you can furnish a room, and nothing more: the player walks through everything placed in it, and nothing in it can happen.

It is far from the full basics of Unreal 4. The 1.0 page splits into 77 features:

| | Count |
| --- | --- |
| Built | 1 |
| Partly built | 24 |
| Missing | 52 |

"Built" means a person can use it as the 1.0 page describes it. The split into 77 is the stranger's; another person could cut it a little differently. He counted 3, 21 and 53. I moved three:

- **Baked light with bounces: built to partly.** The baker exists, but no level, game or template uses it, only `tickora-render` itself.
- **Both first levels in the editor: built to partly.** Both files exist, but the horror starter opens as a black grid.
- **An agent undoes only its own step: missing to partly.** `tickora_undo` already refuses to undo a step the agent did not make, but person and agent do not share a list yet.

The one that is built: one text file for each level. I did not test all 77 one by one; the count rests on word searches I repeated, the project's notes and the trials below.

## The charges that stand

### Fatal: nobody can sell a horror game while these stand

**1. The editor cannot make a game.** Repeated. Joins the maker's first and the stranger's sixth charge.
- The tools know seven kinds to place: area, mesh, point_light, prefab, spot_light, start, tiles. Door, sound, trigger, creature, note and particle are each refused with "is not known here". Prefab "is not drawn yet".
- The list is fixed in the program (`Kinds::engine()`, `crates/tickora-editor/src/open.rs:26`), so a game's own kinds cannot appear.
- The starter's README says a creature, a door, oil and a way out "come only from letters". So a level built from placed objects can be neither won nor lost.
- Elsewhere: HPL2's level editor has a door with a Locked setting, a note with a NoteText box and a lamp with a Lit setting ([entity types](https://wiki.frictionalgames.com/page/HPL2/TDD/Entity_Types)).
- Fix: add door with lock, key, note, sound, trigger, lamp state, creature and exit as kinds the starter plays. Let a project list its own kinds in a file.

**2. The player walks through everything you place, and no game has physics.** Repeated. Joins three charges.
- I put a 1 m cube at x 500, straight ahead. 150 ticks of walking took the player from x 150 to x 750, through it.
- `mover.rs` only asks whether a floor tile blocks. There is no height, step, crouch, jump or push. The `collision` field in the asset list is read by nothing.
- The physics solver is 66,082 of 147,035 lines of Rust, tests included (45%). No other crate or template uses it. The README is honest that there is no physics, but does not list this crate.
- Elsewhere: in Godot a mesh whose name ends in `-col` gets a collision body on import ([docs](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_3d_scenes/node_type_customization.html)).
- Fix: now, stop the player with each mesh's box, with a setting none or box. Then put the solver into one game: a capsule player, one stair, one dragged door, one thrown bottle. Widen the solver only after that.

**3. No animated character can be loaded.** Repeated: a cube with one bone gives "skinned meshes are not supported". Moving shapes (morph targets) are refused too (read).
- The mine's creature is stiff parts. Close up at 1920x1080 it reads as a pile of rock with sticks.
- Elsewhere: animated characters are basic in Unreal 4 and Godot (general knowledge). The creature is what a horror game sells.
- The plan has it at 0.22.0, after Blueprints. That is too late.
- Fix: load glTF skeletons and play and blend clips, right after the shadow and vertex work in charge 6.

**4. A player cannot save, and the engine has no way to write its state.** Read. `Sim` has only `step` and `hash_state`. What is saved is a recording of inputs, which a rule change makes useless.
- The Bunker is built around its save room. A game of two hours, the size planned for El Chiflón, cannot be sold without this.
- Planned for 0.16.0. Every object added before then has to be revisited.
- Fix: give `Sim` and the entity store "write state" and "read state" now, before the new kinds of charge 1 multiply.

### Serious

**5. Bringing in your own model or sound fails, sometimes in silence.** Repeated. Joins five charges.
- A GLB with a red and green picture inside comes in plain white, and the warnings list is empty. Cut-out and glow are dropped the same way. Picture: `red-green-texture-comes-in-white.png`.
- A file copied into `assets/meshes` is not accepted until a person edits `manifest.json` by hand. No tool does it.
- One bad file takes everything down. With one rigged GLB listed, the game does not start, and in the editor every mesh vanishes behind a small "50 warnings". Picture: `one-rigged-file-empties-the-editor.png`. One stereo 44.1 kHz sound also stops the game.
- The advice given is wrong: "Unpack the whole archive again".
- Sounds must be mono 16-bit WAV, so stereo music cannot be used at all. None of the three auditors drew that conclusion.
- Elsewhere: Godot takes `.gltf`, `.glb` and `.blend`, and the textures in a `.glb` become part of the material ([docs](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_3d_scenes/available_formats.html)).
- Fix: read the embedded colour texture, name whatever is dropped, load each file on its own with a loud placeholder, list files automatically, convert sounds on import.

**6. The renderer does work on the processor that belongs on the graphics card, and draws what nobody sees.** The first part is read and timed, the second is new.
- When a shadow lamp moves, every corner of every submitted mesh is recalculated on one processor thread. In this genre the player carries the lamp.
- I copied that loop into a small program: 100,352 triangles take 2.6 ms for each moving lamp, and the engine then has to send 4.8 MB to the card. The machine was busy.
- Missed by all three: the renderer never skips meshes outside the view. `off_screen` in `scene3.rs` only counts them, and `groups()` submits all of them. The mine chooses its tiles itself; a level from the editor has no such help. Back faces are drawn too (`cull_mode: None`).
- There is no index buffer and no instancing.
- Fix: upload each mesh once, move corners on the card, skip what the camera and each lamp cannot see. Skeletons need this first.

**7. You cannot make a second level.** New; missed by all three. The File menu has Save and Exit. There is no New Level, Open Project, New Project or Save As in the editor, and no agent tool for a second level either; `notes/editor-progress.md` admits the last part. New Project is planned for 0.30.0, and I found no plan line for New Level.
- Elsewhere: these are the first entries of the File menu in Unreal and Godot (general knowledge).
- Fix: New Level, Duplicate, Rename, Open Project and New Project, with the same as agent tools. The project code already has `CreateFile` and `MoveFile`.

**8. A new game opens as a black grid.** Repeated: two lamp icons, "1 warning", no walls. Picture: `new-game-opens-black.png`. The rooms are letters that the editor does not draw. The notes admit it and no step fixes it.
- Fix: turn the cellar into placed objects once charge 1 allows it. Until then open the empty room first.

**9. Your unsaved work is lost when an agent or another program touches the same level.** Repeated through the tools: save is refused, and the only way on is `discard: true`. The other side's work is safe, yours is not. For an engine made for a person and an agent together this is the central case. Backups are planned for editor step 18.
- Fix: write the unsaved level beside the file, offer mine, theirs or both, and add a timed backup now.

**10. The agent cannot see any text the player sees.** Repeated: standing at the door, where the game offers "E open the door", the screenshot shows only the door. Picture: `screenshot-at-the-door-has-no-prompt.png`. Prompts, notes, menus and endings are all invisible to it. The README says the tool "returns the frame the player would see". That is false.
- Fix: draw the overlay in the screenshot, and correct the sentence until then.

**11. The picture tests are blind in the dark.** Repeated: I painted 63.2% of the creature's reference picture black and the scenario still said PASS. A fully black picture does fail, so the test is weak, not dead. For a horror engine whose pictures are mostly dark this guards very little.
- Fix: compare in a brightened space, and add a test that erases the dark part and must fail. Do it before changing the renderer.

**12. The speed test skips the costly case, and nobody has run the engine on a GTX 1080.** Repeated: in the mine the shadow time reads 0.001 ms, because the player never moves. So no figure we have supports the 30 frames a second goal.
- Fix: let `--measure` replay a recorded run, then get one reading from a real card before adding effects.

**13. The picture is a generation behind, and the plan has no date for the cheapest fix.** Judged by eye on the auditors' pictures, limits read in code.
- Hard stair steps on rails and beams. Anti-aliasing is under "Unscheduled" in `ROADMAP.md` and is absent from the 1.0 page, which nobody had pointed out. Unreal 4 has [FXAA and temporal anti-aliasing](https://docs.unrealengine.com/4.27/RenderingAndGraphics/PostProcessEffects/AntiAliasing).
- The window is drawn at most 2048 pixels wide and stretched without a word. 21.82% of Steam players use 2560x1440 ([October survey](https://ixbt.games/en/news/2026/11/29/bolsinstvo-pk-geimerov-v-steam-igraiut-v-1080p-valve-predstavila-srednestatisticeskii-pk-v-oktiabre-2026-goda.html)).
- No glass, cut-out or metal. The lantern the player always sees looks carved from wood. 24 of the mine's 26 colour textures are 128x128.
- Fix: FXAA or SMAA, the card's own size limit, then materials, starting with the lantern. Take the creature close-up off the README.

**14. A lamp shines through walls.** Repeated: a point light 60 cm outside the closed room lights the floor and the far wall. Picture: `lamp-outside-the-wall-lights-the-room.png`. The project's research says HPL3 casts no point shadows either, so the model is a choice; giving the level maker no way to stop it is the fault.
- Fix: a box on each light that limits its reach.

**15. No controller, and the game only hears the left button go down.** Read: no release, no right or middle button, no wheel. Holding and dragging a door cannot be written today. Controllers are planned for 0.16.0.
- Fix: pass every press, release and wheel turn to the game now. The physics doors depend on it.

**16. Every rule of a game is Rust, and the starter allows one door and one creature.** The limits are read (`templates/starter/src/layout.rs`). The maker reports 222 added lines for a key, note, lock, menu and failing lamp; that game is deleted and I could not count them again.
- Fix: charge 1 removes most of this. Allow any number of doors and creatures now.

### Minor

- **An unsolved crash.** New: `notes/editor-progress.md` records memory corruption in the `many_renderers` test, 3 of 80 runs, cause not found. It is not in `ROADMAP.md`. Not repeated.
- **The starter has no Quit.** Esc only pauses.
- **`docs/assets.md` says there is no asset loader.** There is one.
- **`.mcp.json` uses `cargo run`, which `docs/mcp.md` tells you not to do.** In my session too the `tickora` server failed with "Connection closed"; I did not find the cause.
- **`docs/design/physics.md` line 3 says nothing is built.** Steps 1 to 18 are merged.
- **The changelog contradicts itself** on the lift's winch and on what the mine uses. The README still calls the editor's panels empty.
- **Letters beyond English and Spanish show as "?"** (read).
- **There is nothing to download.** The API reference has names only; that follows from the no-comments rule.
- **Sound does not come back after the headphones are unplugged** (the auditor's reading, not checked by me).

## Struck out or cut down

- **"Shadows would cost 17 ms at 100,000 triangles": wrong.** The timed figure is 2.6 ms for each moving lamp, about six times less. The charge falls from fatal to serious.
- **"547 KB uploaded each frame means 35,000 shadow corners": not shown.** With 100,000 more triangles in the room the usual frame still sent 547 KB. While lamps stand still the work is reused.
- **"The 17th light closes the game": not for levels.** I put 17 point lights, then 5 more shadow lamps, into the starter's level; it ran and ended normally. The starter and the editor pick the nearest lights. It can still happen to a game whose own Rust code submits too many (read).
- **"53 of 77 features are missing" as a charge of its own.** It is the sentence, not one more fault, and I count 52.
- **"A downloaded model cannot be used" as fatal.** It is serious: a person can put the picture in the textures folder by hand.
- **Comparisons the auditors marked as general knowledge** stay opinions unless a page is linked here.

## What holds up

- Runs repeat, as far as I saw: the starter's first frame had the same hash in every run, and the mine's creature scenario replayed to the same picture. The auditors replayed more and found no difference.
- An agent can start a game, play it step by step and read its state. I found no like for this built into the engines compared, but did not search widely.
- Errors in levels and tool calls name the file, the object and what is accepted. A refused save destroys nothing on disk.
- `tickora-new` wrote a new game in 2.3 s on a loaded machine.
- The empty room looks right in the editor, and the panels are clear and tidy.
- The README states most limits openly. Most gaps above have a version in the plan; the order is the problem.

## Work list, in order

The first five change the verdict most. After them a person can build a small, winnable room by hand with their own models.

1. **Own models and sounds work.** Embedded texture, named warnings, one bad file never stops the rest, files listed automatically, stereo and 44.1 kHz converted. (5)
2. **Placed things block the player and the creature,** by box, with a setting. (2)
3. **State can be written and read back,** in `Sim` and the entity store, with a test that saves at random ticks. (4)
4. **Kinds that do something:** exit, door with lock, key, note, sound, trigger, lamp state, creature, in any number, played by the starter and saved by item 3. The cellar becomes placed objects. (1, 8, 16)
5. **New Level, Open Project, New Project, and a backup that keeps both sides of a conflict.** (7, 9)
6. **All mouse buttons, release and wheel reach the game;** then controllers. (15)
7. **Tests that can see:** the dark picture test, text in the agent's screenshot, `--measure` on a recorded run. Before any renderer change. (10, 11, 12)
8. **Renderer base:** corners moved on the card, index buffers, skip what is out of view. One GTX 1080 reading before and after. (6, 12)
9. **Skeletons and clips from glTF,** moved ahead of Blueprints. Needs item 8. (3)
10. **The solver in one game:** capsule, stair, dragged door, thrown bottle. Needs items 2 and 6. No wider solver work before it. (2)
11. **Anti-aliasing, native window size, light boxes,** then glass, cut-out and metal. Give anti-aliasing a version. (13, 14)
12. **Tell the truth in the papers:** the count above in `ROADMAP.md`, the README sentence on screenshots, `docs/assets.md`, `physics.md`, the changelog, the unsolved crash. Small; it can go in between.

The order changes the approved `ROADMAP.md` (saves 0.16.0, objects 0.18.0, skeletons 0.22.0), so Felipe decides it.

## Not checked

- The editor and the games in a real window, by hand, with sound.
- True frame times: other builds loaded the machine. No GTX 1080.
- Linux, and equal results between Windows and Linux.
- A packaged game, and the first build on a clean machine.
- Whether the solver itself is correct.
- The maker's play-through and line count; his game is deleted.
- The two pitch demos.
- The newest programs were built a little before or during the last editor commits.
- Whether any stray process is left: `tasklist` did not answer within its limit. `ps` listed none of mine, and every program I started had returned.
