# Tickora 1.0: Felipe's answers

**Eight features moved after 1.0** by a later answer: the car, outdoor ground and plants, the Git panel, Steam Workshop, plugins, modelling tools, rare file types and signed programs. Each is marked at its line; his words are unchanged. 1.0.0 is approved without them.

1.0 means the full basics of Unreal Engine 4, for the engine, not the demo. These answers replace older text that disagrees, such as the PRD's line against an editor.

## General

- UE4 is the list of what to have. Where Frictional's engine code already does something, take it from there.

## Editor

- Built for a person working with an agent, and as comfortable by hand as UE4.
- UE4's layout, with our own modern design. Closer to UE5's style; never UE4's cartoon look.
- Play works both inside the editor and in a separate window.
- The agent's changes appear live, and one undo list covers person and agent.
- SketchUp models come in through an export step to glTF.

## Blueprints

- As powerful as UE4's: whole objects and logic, a full game without Rust.
- In 1.0: live debugging, construction scripts, reusable functions and macros, menu and HUD graphs.
- A script language comes after 1.0. **Changed by ADR 0015:** scripts on objects come before 1.0, in 0.18.0. In the new order that is 0.11.0.
- A graph is saved as a text file that is the graph itself, with box positions in their own section. No translation to code.

## From Frictional's engine, all in 1.0

- Port its public code directly.
- Areas: climb, stick, zoom, hiding spot, no-go for monsters, checkpoint.
- Ready-made objects that only need settings: doors, drawers, levers, wheels, lamps, notes, pickups, breakables.
- Path nodes placed by hand, next to automatic path finding.
- A generic meter (fear, oxygen, battery) that drives screen effects, sounds and events.
- Inventory, item combining, notes and journal pages.
- Level changes that remember everything, and checkpoints.
- Water and swimming. Ropes and chains.

## Versions

- The ROADMAP is split into micro steps, each small, using three SemVer numbers.
- 1.0.0 is the target of this page. Later items name their version.

## Physics

- 1.0.0: breakable objects, vehicles, and everything in `docs/design/physics.md`. **Moved after 1.0 by Felipe:** the car. Carts and trolleys stay.
- 2.0.0: cloth, full destruction, the script language.

## Characters

- 1.0.0: glTF and FBX import; state machines and blending, drawn as a graph.
- 1.5.0: ragdoll mixed with animation.
- 3.0.0: feet and hands that reach (IK), sharing animations between characters.
- Creature behaviour: behaviour trees edited as a graph or as text, plus a ready-made hunter with settings.

## How decisions are made

- In auto mode the agent takes the recommended option. Every such decision then goes to Felipe afterwards.
- Vehicles in 1.0.0 are simple: carts, trolleys and a basic four-wheeled car with suspension and steering. **Moved after 1.0 by Felipe:** the car. Carts and trolleys stay.

## Visuals

- 1.0.0: particles, decals, glass, cut-out and glowing materials, baked light with bounces, very basic mirrors and reflections. Polished mirrors and reflections in 2.0.0.
- Materials are PBR (metal and roughness). In 1.0.0 they are made with textures and sliders; in 2.0.0 with a basic material graph, like Unreal's but easier to handle.

## Sound

- 1.0.0: echo zones, music that reacts, mixer with sliders, 3D sound for headphones.
- Sounds are put together in a settings panel in 1.0.0, and in sound graphs in 2.0.0 or later.

## Text and accessibility

- 1.0.0: translations, subtitles and captions, any font, European letters, Chinese, Japanese, Korean and Arabic.
- 1.0.0: remap any key, text size, colour-blind modes, less camera shake and head movement. An easier creature mode is not an engine feature for now.

The ROADMAP order gets its own set of questions, when Felipe says he is ready.

## Saves, change while running, controllers, crashes (1.0.0)

- The engine saves the whole world in one call; a game only chooses when.
- Everything except Rust updates while the game runs. A Rust change rebuilds and returns to the same moment.
- Any controller, plus Steam Input.
- A crash leaves a report folder with log, PC details and session. Nothing is sent.

## Shipping (1.0.0)

- Finished games: an `.exe` plus pack files, as in UE4. Encryption against asset stealing exists and is off unless a developer switches it on; it covers everything, with a new key per game.
- Games and editor run on Windows and Linux, and games on Steam Deck.
- People download a zip, unpack it and open the editor. Blueprint-only games need no Rust.
- Goal: free code signing from [SignPath Foundation](https://signpath.org/apply). Its [published conditions](https://signpath.org/terms), as listed there: OSI-approved licence without commercial dual licensing for all components; no proprietary component; no malware; actively maintained; already released in the form to be signed; functionality described on the download page; only our own source built and signed; no tools that find or use security holes; no data sent without a privacy policy and a way to turn it off; uninstall instructions; multi-factor login for every member; author, reviewer and approver roles; a "Code signing policy" on the home page with their credit line; name and version set in every program; builds automated and traceable to the source; a person approves each release. They also want some known reputation. **Moved after 1.0 by Felipe:** signed programs.

## Mods, files, templates, learning (1.0.0)

- Mods as Frictional does them: the real editor for players, a mods folder, custom stories and Steam Workshop. **Moved after 1.0 by Felipe:** Steam Workshop. The mods folder and custom stories stay.
- Dropped straight into the editor: glTF, FBX, `.blend`, OBJ; PNG, JPG, TGA, TIFF, WebP, BMP, HDR, EXR, PSD, KRA; WAV, OGG, MP3, FLAC, AIFF; TTF, OTF; CSV tables. **Moved after 1.0 by Felipe:** TGA, TIFF, WebP, BMP, HDR, EXR, PSD, KRA and AIFF. The others stay.
- Video after 2.0.0.
- New Project offers the horror starter and an empty room.
- A website with a written guide, and a sample room per feature that is also an automatic test.

## Agent and debugging

- 1.0.0: the agent can do everything a person can in the open editor, except that deleting files and changing project settings asks the person first.
- 1.0.0: a terminal panel inside the editor, beside the 3D view, where any agent runs. A chat panel comes later.
- 1.0.0: views of what a creature sees, hears and plans; collision and triggers; frame time per effect with a limit that can fail a test. Rewind was not chosen.
- 1.0.0: a developer console, left out of finished games unless switched on.

## Levels and modelling (1.0.0)

- Separate levels loaded one at a time, with everything remembered.
- Small outdoor areas: shape ground with a brush, paint it, scatter plants. **Moved after 1.0 by Felipe:** all of it.
- Simple shapes for building rooms, with holes cut in them.
- A modelling mode with only automatic UVs, needed for SketchUp models, and moving a model's origin. **Moved after 1.0 by Felipe:** all of it. Walls with holes stay.

## The rest

- 1.0.0: a simple timeline window for cutscenes, with tracks for camera, objects, sound and events.
- Single player. Co-op perhaps in 2.0.0.
- 1.0.0: a plugins folder in each project. **Moved after 1.0 by Felipe:** plugins.
- 1.0.0: the editor converts old projects, keeps a backup and lists what changed.
- 1.0.0: automatic backups and a built-in Git panel that works on the PC alone. **Moved after 1.0 by Felipe:** the Git panel. Automatic backups stay.
- VR in a later version.

## What makes it 1.0.0

- Every feature on this page passes its tests, and a game made with Tickora is worth at least 5 USD on Steam. A small one counts. El Chiflón del Diablo, grown from the demo, meets this.
- El Chiflón: about 2 hours, 5 to 8 USD. Perhaps with a procedural endless mine. Felipe reviews the idea first; 32 web searches on it.
- The lighthouse stays an option, before or after 1.0.0, to be decided later. Idea: only the inside of a small lighthouse that grows like a dream, with new doors, rooms and corridors where they should not be. 32 web searches on it.
- Until the ROADMAP order is decided: build physics, start the editor, and draft an order for Felipe to correct.
- Tickora stays first person only, never third person.

## Order, versions and release

- The order to 1.0.0 is `docs/research/roadmap-draft.md`: thin slices, each version ending in something visible, with what others depend on first. **Replaced by Felipe:** the order is now `ROADMAP.md`.
- A visible result raises the middle version number, fixes raise the last. Work that is ready early takes the next free number.
- `ROADMAP.md` has one line for each version, with steps only for the current one and the next two. Finished versions move to `docs/ROADMAP-HISTORY.md`.
- First public download: 0.10.0, with the mine. The name Tickora is final.
- Ready-made objects come before Blueprints. Saving comes early, at 0.16.0. In the new order: objects 0.11.0, Blueprints 0.17.0, saving is built.
- Rust 1.96 for the whole project.
- A person with a real GTX 1080 measures the speed before 0.17.0 ends. In the new order that is before 0.16.0 ends.
- PSD and KRA come in as one flat picture; `.blend` goes through the installed Blender. **Moved after 1.0 by Felipe:** PSD and KRA. `.blend` stays.

## Editor

- Play runs inside the editor or in its own window, as in Unreal.
- An agent undoes only its own last step.
- One file for each level.
- The first levels in the editor are both the horror starter and an empty room, as in Unreal.

## The first game

- Worth 5 USD is proved by about a million bot playtests, Felipe's own playtest "and so on". The method is being researched in `docs/research/bot-playtests.md`.
- The endless mine comes after the story and does not hold back 1.0.0.
- One weak weapon, as in Amnesia: The Bunker.
- Chilean Spanish voices with English and Spanish subtitles.

## The coal mine demo

- Four new tools: a hand crank that calls the lift without fuel, a pickaxe, timber props and things to throw. The last three are removed if the bots show they are not usable.
- Contact shadows on at strength 3, with a switch in the menu.

## Brand

- The look, with Barlow Condensed, is approved. The line is "A Rust engine for first-person horror, for people and coding agents".
- The README and press text stress that people and AI can work side by side, written with care after web research on the backlash against AI in games.
- The video thumbnail shows the tunnel with "The canary goes in first."
- The README and images may go to `main` once the text matches this.
- Both pitch demos are shown as ready-built games in one folder inside the project, with a one-page pitch each. Nothing opens by itself.
