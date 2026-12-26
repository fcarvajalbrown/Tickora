# Open questions for Felipe

| Group | Questions |
| --- | --- |
| A. Other work waits for the answer | 33 |
| B. Only you can judge it, by playing or by looking at a picture | 32 |
| C. Small ones | 80 |

- **Built** is what the code does today. A branch is named when the work is not merged. "Not compiled" means that nobody has seen it run.
- Option **a** is always the recommended one. It is also what is built or planned, unless the line says otherwise.
- **Amnesia** is there only when our research or Frictional's public source says something.
- **Undo** names the file or the number to change. "Log" is `notes/overnight-decisions.md`; it holds the full table behind each question and all your answers.
- In group A the first questions are needed first. What you have answered is no longer here.

## A. Other work waits for these

### A1. Which idea becomes the paid game?

- **a. El Chiflón del Diablo, the story version.** You said "i think that might be a winner", and it is being polished. A mine you already know, with rope, tokens and men to bring up.
- **b. The Relief, the lighthouse.** A smaller place that changes like a dream.
- **c. Decide when both plans lie side by side,** in `docs/games/` of `overnight/games`.
- **Built:** both as short demos in `C:/Projects/Tickora/play`. **Why a:** it has your interest and the free mine leads people to it. **Waits:** the game's first part in 0.13.0. **Undo:** free until that part is begun.

### A2. How strong is a shut door against a creature?

- **a. It slows the creature down.** It opens doors that are not locked, with a noise. If a crate holds the door, it gives up for 10 seconds. Shut in a closet with no room to open, it breaks the door.
- **b. Any shut door stops it.** Every door is a hiding place; less fear, and simple for the player.
- **c. It breaks what stands in its way.** No door is safe for long, and crates are no barricade.
- **Built:** a, on `overnight/objects`. Decided already: it stops at a locked door unless the maker says otherwise, and reaches over a low one. **Amnesia:** enemies do not open doors, they break them, locked or not. **Why a:** each door buys time and none ends the hunt. **Waits:** the merge of placed objects, and creatures that follow between levels. **Undo:** the default of `creature` in `door()`, `engine_kinds.rs`; `has_room` in `tickora-objects/src/creature.rs`.

### A3. An update changes a level. Does an old save still open?

- **a. No, and it says so in one plain sentence.** Nothing opens half wrong. Players of an updated game start that level again.
- **b. Yes, with what fits.** Players keep their saves, and a level can end up in a state nobody tested.
- **Built:** a. After a change of code alone, a save opens if its parts fit. **Amnesia:** opens with the objects in the save; a light it cannot find is a warning in the log. **Why a:** for now only; look again before a game is sold. **Waits:** saves of several levels. **Undo:** `Plan::check` in `tickora-objects/src/plan.rs`, `Grid::load`, `PhysicsWorld::load`.

### A4. When does a marked creature follow the player into the next level?

- **a. Only when it hunts or searches and noticed him leave.** Slipping past it quietly is rewarded. A maker can choose "always".
- **b. Always.** More fear, and being quiet gains nothing.
- **Built:** rules only, on `overnight/levels`, not compiled. **Amnesia:** in The Bunker always, but a calm one starts far off and waits 30 to 60 seconds. **Why a:** the player can do something about it. **Waits:** step 17b of `remembering.md`. **Undo:** the default of `comes_along_when`.

### A5. How does the player learn that it is coming, and how soon is it there?

- **a. He hears its steps behind the door, from where it really is.** It arrives after the time that way takes, 3 to 60 seconds. Going to and fro through a door gives him those 3 seconds only once in 30.
- **b. Only the door is heard,** and it comes at once when it was near. A bigger fright, less fair.
- **c. Nothing is heard.**
- **Built:** a, on `overnight/levels`, not compiled. **Amnesia:** in The Bunker it is seen running up or heard going into the walls, and comes at once when nearer than 35 m. **Why a:** a warning makes the death feel deserved. **Waits:** step 17b. **Undo:** `heard_at`, `LONGEST_TICKS` and `HEAD_START_COMES_BACK_TICKS` in `following.rs`.

### A6. Can a level be safe from it?

- **a. Yes.** It cannot come where the maker gave it no body or where a door does not let it pass. If it waits right behind the door when the player returns, it is set back 4 m.
- **b. No, it follows everywhere,** and may catch him in the first moment.
- **Built:** a is the plan. **Amnesia:** in The Bunker the tunnels are free of it. In The Dark Descent enemies are switched off on return. **Why a:** the maker needs places to let the player breathe. **Waits:** step 17b. **Undo:** the plan, `docs/design/levels.md` on `overnight/levels`.

### A7. Where are the words of a note kept?

- **a. In the level, with one more file for each other language.** Who opens a level reads its notes. Texts are found by their place, such as `attic/note-42aa/text`.
- **b. All words in language files, the first language too,** under names the maker types. Tidier for translators; a level alone shows no text.
- **Built:** the words are in the level; language files are planned. **Amnesia:** b. **Why a:** a small team writes in one language first. **Waits:** step 13 of `remembering.md`, languages in 0.15.0. **Undo:** a file format, dear to change after a release.

### A8. How much can the player carry when the maker says nothing?

- **a. Everything.** Nobody gets stuck, and one number makes it tight.
- **b. Six places.** What to leave behind is part of the fear, but each game has to be planned around it.
- **Built:** only rules, on `overnight/levels`. **Amnesia:** The Dark Descent has no limit on different things; The Bunker starts with six places. **Why a:** kinder to a first game. **Waits:** step 9 of `remembering.md`. **Undo:** one default.

### A9. Does the world stop while the pack, the journal or a note is open?

- **a. It stops, for all three, by one project setting.** Nobody dies while reading. One word in the project turns it round.
- **b. It goes on.** More tension, and long notes become dangerous.
- **c. A setting for notes and another for the pack.**
- **Built:** a for notes; the view stands still too. You decided that each game can choose; the first value and the pack are open. **Amnesia:** The Dark Descent stops for both. The Bunker does too, unless its setting is off. SOMA stops for neither. **Waits:** step 9 of `remembering.md`. **Undo:** the default of `WhileReading` in `folder.rs`.

### A10. Do items work by themselves, as keys do?

- **a. Yes.** With the fuse in the pack, Use on the fuse box puts it in. No search with a monster behind him.
- **b. The player takes the item out and uses it on the thing.** He can try wrong ones, so puzzles are harder.
- **Built:** a for keys, your decision. **Amnesia:** b. **Why a:** one rule for keys and all else. **Waits:** step 10 of `remembering.md`. **Undo:** the plan.

### A11. Does the journal also hold tasks, such as "Find a fuse"?

- **a. Yes, when a function adds one.** Who comes back after a week knows what to do.
- **b. No, only pages.** The player has to remember.
- **Built:** nothing. **Amnesia:** a, short hints that a script adds and removes. **Waits:** step 12 of `remembering.md`. **Undo:** the plan.

### A12. Does going to another level save the game?

- **a. Yes, as a checkpoint,** unless the project saves only from the menu. A death never costs a whole level.
- **b. Only at checkpoints the maker placed.** Full control, and one is easily forgotten.
- **Built:** nothing. **Amnesia:** sets a place to stand up again at every entry; that is not a save. **Waits:** step 14 of `remembering.md`. **Undo:** one setting.

### A13. Can the player carry a crate through an exit?

- **a. No, it is let go in front of the exit.** Each thing belongs to one level.
- **b. Yes, the one he holds.** Freer, but a level can lose a thing it needs.
- **Built:** nothing. **Amnesia:** in The Bunker a held or pushed thing comes along. **Why a:** no level can be broken by it. **Waits:** step 6 of `remembering.md`. **Undo:** the plan.

### A14. How is the creature between levels built, and before what?

- **a. Before the pack, with one director for the whole game.** It can be played early, and its pressure goes on through every door.
- **b. After the pack, with a director in each level.** The pack comes sooner, and each level starts calm.
- **Built:** nothing. **Amnesia:** in The Bunker the numbers of the hunter travel with it. **Waits:** the order of steps 9, 17a and 17b. **Undo:** the order in the plan.

### A15. Where does a maker write a script?

- **a. In a small text panel of the editor,** with the mistake shown at its line. Nothing else to install.
- **b. In any text program.** Less to build, but the editor must first notice changes from outside.
- **Built:** nothing. **Amnesia:** b. **Waits:** step 22 of `objects.md`. **Undo:** the plan.

### A16. Once no level uses letter maps, does the engine still read them?

- **a. It goes.** An old level that has one opens, keeps it and warns. The mine has its own map in code and is not touched.
- **b. It stays, but is not offered for new levels.** Old projects from the starter keep working.
- **Built:** letters still work. You decided that the cellar is rebuilt from placed pieces. **Why a:** less code that nobody uses. **Waits:** step 27 of `objects.md`. **Undo:** keep the code.

### A17. What does "at least 30 frames a second" mean, and what if no GTX 1080 is found?

- **a. 99 of 100 frames in time, and 0.16.0 waits for a real card.** No stutter in a chase. A room with a mirror has to be built lighter.
- **b. The same, but finished on an estimate from our RTX 3060,** and the page says that the card is untried.
- **c. Half of the frames in time.** Everything fits together on paper, and the worst moments drop below 30.
- **Built:** nothing measured on that card. **Amnesia:** SOMA was aimed at 30 on the PlayStation 4 for steadiness. **Why a:** you asked for a real measurement. **Waits:** every limit of the renderer. **Undo:** one line in `surfaces.md`.

### A18. What takes the place of the limit of 25,000 triangles in a view?

- **a. A time limit when measuring, and 1,000,000 triangles in the ordinary tests.** Tests stay the same on every PC.
- **b. A time limit in the ordinary tests too.** Stricter, and a busy PC makes them fail.
- **c. No limit.**
- **Built:** still 25,000, and 50,000 more for a creature on `overnight/monsters`. You decided to raise it as far as speed allows. **Waits:** the measurement of `overnight/detail`, then detailed creatures and scans. **Undo:** the limits in the tests.

### A19. Where do the large pictures of the mine live?

- **a. A script fetches and bakes them; Git holds only their list.** The project stays small. Who builds from source needs the network once.
- **b. In Git.** Everything is there at once, and every copy of the project grows with each new bake.
- **Built:** scripts on `overnight/models`, not run. ADR 0004 already says no to Git LFS. **Waits:** the bake at 2048. **Undo:** commit the files.

### A20. How do the first graphs work?

- **a. Wires only give the order; numbers go through scripts until 0.18.0.** Few boxes, quick to learn.
- **b. Wires carry numbers from the first day.** Closer to Unreal, and the first version takes longer.
- **Built:** nothing. **Amnesia:** text only. **Waits:** step G1 of `graphs.md`. **Undo:** a list `values` can be added to the file later.

### A21. The player walks in again while a graph is still waiting. What happens?

- **a. It counts twice, as in our scripts.** "Only once" or a cancel box prevents it. After a change while playing, the wait goes on along the wire as it is then.
- **b. The second time is ignored.** Safer for beginners, and different from scripts.
- **c. The count starts again.**
- **Built:** nothing. **Amnesia:** a second timer beside the first. **Waits:** step G6 of `graphs.md`. **Undo:** the plan.

### A22. When does a changed graph reach the running game?

- **a. At once.** Nothing to press; a half-finished change can also run.
- **b. When you press Apply.** You finish first, and can forget to press.
- **Built:** nothing. **Amnesia:** HPL3 can pick up script changes by itself. **Waits:** step G13 of `graphs.md`. **Undo:** the plan.

### A23. How are a graph's boxes and wires written in its file?

- **a. By name, one line for each wire, places of the boxes apart.** Small differences in Git, and an agent reads it well.
- **b. As numbered lists.** One exit could later have several wires in order; more lines for each.
- **c. Each wire inside its box.** One place to look; in the one study found, models wrote it worse.
- **Built:** nothing. **Waits:** step G1. A file format, so your answer becomes an ADR. **Undo:** dear after a release.

### A24. What do metal, glass and mirrors show?

- **a. A picture taken once at a place you choose; one mirror at a time, without the player in it.** Brass looks like brass. Good for a dirty mirror until the player has a body in 0.19.0.
- **b. Only a soft colour for metal, and no mirrors until the player has a body.** Less work; metal stays dull.
- **c. As many mirrors as the maker places, with a warning.** Two could cost 10 of the 33 ms, by our estimate.
- **Built:** nothing. **Amnesia:** a picture named in the material; its guide says never more than one mirror in view. **Waits:** steps 16 and 17 of `surfaces.md`. **Undo:** the plan.

### A25. How are stains, sparks and drops made?

- **a. Stains are cut from the wall when the level loads; sparks do not bounce.** Cheap, and the same after every load. Not on doors or creatures.
- **b. Stains on everything, drawn anew in each frame; sparks that bounce.** Livelier, slower, and lost or saved with the game.
- **Built:** nothing. **Amnesia:** stains are cut once; sparks can bounce a set number of times. **Waits:** steps 11 and 13 of `surfaces.md`. **Undo:** the plan.

### A26. In what form does the engine keep a project, and where is its editor?

- **a. JSON files, and an editor built into each game written in Rust.** Every tool reads the files, and Play runs inside the editor. The first build is slow.
- **b. Another text format that allows notes, such as TOML.** Nicer when short, clumsy for long lists.
- **c. One editor for all games that starts each one apart.** Showing the running game in the panels becomes much harder.
- **Built:** a. **Amnesia:** levels are XML text; HPL2's editor is one program apart from the game. **Why a:** Play in the view depends on it. **Waits:** every tool built on top; after 1.0.0 a change means converting every project. **Undo:** `Level::read` and writer; the feature `editor` of each game.

### A27. How do the editor and the agent's program talk?

- **a. Over the PC's own network address, with a secret word in the project's `work` folder.** Nothing to install. Another account of the same PC that can read the folder could read the word.
- **b. Through a private pipe of the system.** Closes that gap; one more library and different code for Windows and Linux.
- **Built:** a, on `overnight/live`, not compiled. If the editor crashes, the agent's program keeps the unsaved work and hands it back as one step, but not when another editor opened before its next call; the editor could be taught to tell it. **Waits:** the first build and merge of live editing. **Undo:** `crates/tickora-link/src/wire.rs` only; the crash rule is `lost` in `desk.rs`.

### A28. Which number does the first download carry?

- **a. 0.10.0, straight after 0.7.0.** As the roadmap says; what is left of 0.8.0 and 0.9.0 moves on.
- **b. 0.8.0, the next free number.** No gap, but the roadmap has to be numbered again.
- **Built:** the files still say 0.7.0. **Waits:** the release. **Undo:** possible until the tag.

### A29. Two games are called El Chiflón del Diablo. Which one keeps the name?

- **a. The free mine keeps it for now, and the story version gets a name of its own if it becomes the paid game.** Cover, menu and banner of the mine carry the name already.
- **b. The story version takes it, and the free mine gets another name before its download.** Better if the story version is the one you will sell.
- **Built:** both carry it. The recommendation is older than your "might be a winner"; if A1 is a, b deserves a second look. **Waits:** the page on itch.io. **Undo:** `TITLE` in `coal-mine/src/play.rs`, cover and banner.

### A30. Who tries the download before everybody, and what does the page admit?

- **a. Five strangers first, and the page says that no GTX 1080 has tried it.** A first page is judged by its first players.
- **b. Publish at once and learn from the comments.** Faster, and first faults are public.
- **c. Wait for the GTX 1080 too.** Safest and slowest.
- **Built:** papers only. **Waits:** the release. **Undo:** steps 6 and 3 of `docs/release/mine-0.10.0.md`.

### A31. What does the page on itch.io look like?

- **a. One page, English first and Spanish below, no payments, "yes" at the question about AI output, no picture of the Mare or an ending.** You record the clip while you play.
- **b. The same with donations, or as two pages.** Some income; two places for comments.
- **Built:** the text is in `docs/release/mine-0.10.0.md`. Only you can answer the AI question in the form. **Amnesia:** put a free demo of The Bunker out two weeks before the game. **Waits:** the page. **Undo:** the page can be changed at any time.

### A32. Which writing pass goes over the texts people read?

- **a. `humanizer`, for the itch.io page, the README and the menus.** They speak for the game and not for you.
- **b. `humanizer`, then `voz-de-felipe`,** with a register you pick.
- **c. None.** Plain, as written.
- **Built:** no pass was run on any of them. **Waits:** the page and the next README. **Undo:** revert the commit.

### A33. Which of our repairs are offered to other projects?

- **a. Three: Rhai (a stopped function loses its line), wgpu (naming two things at the same moment can corrupt memory), Cygwin (a lost resize).** You read each text first. For wgpu it is a report in your own words that says AI helped, because its rules ask for that.
- **b. Also Alacritty,** whose reader lost a wake-up on Windows; we carry our own copy with three changed lines.
- **c. None.**
- **Built:** nothing was sent. Rhai has a second fault, with a filter that is ignored; it can go with the first. For Alacritty the contribution rules have not been read. **Waits:** nothing in the engine; your rule asks for it. **Undo:** none once sent.

## B. Only you can judge these

Nobody has played or heard any of this. The free mine: `coal-mine.exe`, and `coal-mine --start dream` for its last part. New games: the starter. Bodies and stairs: `cargo run --release -p rooms`. The two story demos: `C:/Projects/Tickora/play`.

### B1. The mine: is the hunter hard enough?

- **a. As now.** The bot that plays most like a person wins 43 to 46 in 100 games. The hunter notices for half a second before it hunts, and is called off after about 33 seconds.
- **b. Harder,** as before: it sees a lit player at 24 m instead of 15 and runs faster. That bot won 21 in 100.
- **c. Easier:** longer rests between its visits.
- **Built:** a. The numbers are older than the lamp's shutter; the bots have to play again. **Why a:** you asked that a first player survives 4 to 7 of 10. **Undo:** `HUNT_CM_PER_TICK`, `SIGHT_LIT_CM`, `PROWL_PICKS`, `NOTICE_TICKS`, `DIRECTOR` in `monster.rs`.

### B2. The mine: how loud are walking and running?

- **a. Walking is heard from under 4 m, running from 24 m.** Being close is dangerous, and running is the last resort: a bot in a hurry wins about 3 in 100.
- **b. Quieter running,** so that a hurried player has a chance.
- **c. Silent walking.** You can follow right behind it for free.
- **Built:** a. **Undo:** `WALK_LOUDNESS` and the running loudness in `tickora-mine`.

### B3. The mine: how does it hear the generator?

- **a. Starting it calls the hunter from 48 m; while it runs, the hunter waits in the dark near the hum.** Power has a price, and light still keeps it away.
- **b. The hum calls it too.** It then stands beside the generator as long as there is fuel.
- **Built:** a. You decided that it hears the generator; how is open. **Amnesia:** a sound has a place and a volume, and an enemy that hears it goes there. **Undo:** `GENERATOR_START_LOUDNESS`, `HUM_PICKS`.

### B4. The mine: how much work is the lantern?

- **a. 40 seconds of light, then 4 seconds of loud winding,** the same for the round glow and the beam.
- **b. Two or three minutes of light.** Calmer; light stops being a worry.
- **c. The round glow burns faster than the beam.** The choice of light costs something.
- **Built:** a. **Amnesia:** The Bunker's flashlight is wound by hand and loud. **Undo:** `LAMP_CHARGE_TICKS`, `LAMP_WIND_PER_TICK`.

### B5. The mine: are the two lights right?

- **a. A new game starts with the beam, 15 m ahead with hard edges. The glow reaches 8 m all round, and the Stooper feels it from any side.** The beam gives you away only when it falls on him.
- **b. It starts with the glow,** softer and easier to walk by.
- **c. Both give you away alike.** Simpler, and the shutter is then only a matter of looks.
- **Built:** a, on Q and the right mouse button, or the left shoulder button. He has no eyes and feels light on his skin; the Hide shrinks from whichever light falls on it. **Amnesia:** one dim, narrow beam, no second light. **Undo:** `shut: true` in `sim.rs`; `OPEN_*`, `ROUND_*`, `TORCH_*` in `look/mod.rs`; `Mine::hunt`.

### B6. The mine: does the lift need power to leave?

- **a. No.** Power, or the hand crank, brings the cage. After that you can leave in the dark.
- **b. Yes.** You may have to go back for fuel with the cage waiting.
- **Built:** a. **Why a:** otherwise the last fuel can bring the lift and still leave you stuck, with no hint why. **Undo:** `ride_the_lift` in `power.rs`.

### B7. The mine: does the hand crank feel right?

- **a. 36 seconds of turning, heard 30 m away. E walks you to the winch, and you can look 35 degrees to each side.** What you cranked stays when you let go.
- **b. 48 seconds, or a cage that slips back.** Harder without fuel: at 48 seconds the bot won 15 in 100 instead of 23.
- **c. The view is held still while you crank.** More fear, less control.
- **Built:** a. A prop in your hands is dropped when you walk to the winch. **Amnesia:** c on its wheels. **Undo:** `CRANK_TUNING`, `CRANK_LOUDNESS`, `STATION_TUNING`, `CRANK_STAND_CM`.

### B8. The mine: is the yard above ground safe?

- **a. Safe, for three and a half minutes.** Then the entrance falls and the run ends without a death.
- **b. Safe for ever.** You can wait there as long as you like.
- **c. Not safe.** If you wait too long, the creature comes up; this needs new work.
- **Built:** a. **Why a:** the controls are learned in peace, and nobody hides there for good. **Undo:** `GIVE_WAY_TICKS` in `sim/summons.rs`.

### B9. The mine: do chalk marks show the way?

- **a. Numbers and arrows, 49 marks, by the shortest way that avoids weak roofs.** A stranger who gets lost closes a demo.
- **b. Numbers only.** The player learns the map alone.
- **Built:** a, with six signs in Spanish. **Undo:** `chalk` in `dressing.rs`.

### B10. The mine: when is it set?

- **a. Loosely in the time of Lillo's story, with no year shown.** Nothing claims to be a record of a real day.
- **b. A year on the sign.** Clearer, but 1884 and 1976 clash with the older look and with the closing in 1997.
- **Built:** a. **Undo:** the sign's text.

### B11. The Hide: how often does it come, and what does it cost?

- **a. At most three times, 90 seconds apart. It costs a scream heard 33 m away and puts the lantern out.** A fright wears out, so it stays rare.
- **b. Once.** One big surprise.
- **c. Only the fright, with no cost.**
- **Built:** a. **Undo:** `COMES_AT_MOST`, `REST_TICKS`, `SCREAM_LOUDNESS`, `startle` in the Hide's files.

### B12. The Hide: does it look and move like a bat?

- **a. 75 cm wide. It hangs near you out of sight, bursts out and flies off; light held on it while you stand still makes it crawl away.** Small, and it still fills the view.
- **b. 40 cm, a common bat.** Truer to your words, and easy to miss.
- **c. Any touch of the beam drives it off.** Then it startled in only 1 run of 5.
- **Built:** a. A falling roof makes it leave in silence. **Undo:** `SCALE`, `wait_out_of_sight`, `burst`, `hang`.

### B13. The Mare: is she met before the dream?

- **a. Only heard.** The dream is hers.
- **b. Seen once, far off.** You know what you hear.
- **c. She hunts in the mine too.**
- **Built:** a. **Undo:** nothing to undo.

### B14. The Mare: is she fair, and does she look right?

- **a. She hears you from 30 m, a lit lantern too, and screams for almost a second before a gallop. Her body is pale and her head high, with a cold light on her when she is far.** You can always see or hear it coming.
- **b. No scream before the gallop, or no light on her.** More frightening, less fair.
- **c. A low head, as first drawn.** From the front only a face shows.
- **Built:** a. While she sleeps her stall is empty. In the stable she now turns her neck to keep her head out of the wall, on `overnight/monsters`, not compiled. **Undo:** the constants in `dream/mare.rs`, `creature/mare.rs`, `creature/room.rs`.

### B15. The dream: are its rules fair?

- **a. You fall only with a gangway, running cracks it, and you are never cut off. A death starts again in the stable, on the same map.** The mine taught you all of it.
- **b. You can walk off an edge.** A slip in the dark ends it.
- **c. A death sends you back to the mine.** Much harder.
- **Built:** a. A bell rung too early wakes her, the gate has to be cranked even after she fell, and the lantern keeps its charge from the mine. **Undo:** `free`, `WEAK_WARNING_TICKS`, `start_again` in `dream.rs`; `spanning_tree` in `dream/place.rs`.

### B16. The dream: does the place look right?

- **a. The mine's own gallery twelve times as large, one coal seam, a moving sea, and a soft pool of light from the gate.**
- **b. A natural sea cave.** Less of a dream of this mine.
- **c. Coal in steps and a hard square of light,** as the first pictures were; they looked like patchwork.
- **Built:** a, reached by a fade of 3 seconds. The water in the stable is the room drawn upside down. **Undo:** `Set::cavern`, `daylight` in `look/dream.rs`; `cliff` in `tools/meshkit/dream.py`.

### B17. The endings: are the last pictures and words right?

- **a. The lantern on its hook at dawn, a slow step towards it, and two or three sentences.** Fallen: "The morning is yours. She went down with the gangway, into the black water. Your lantern hangs on its hook. You did not hang it there." Followed: "She came up with you. You left her below, listening. The halter is empty, and the tracks are still wet."
- **b. The same picture with only a title, or no words.**
- **c. Another picture:** the cage opens back into the mine, or he wakes in the lamp room.
- **Built:** a, with horseshoe prints and steps going away when she followed. The choices come after 9 seconds, and R waits for them too. **Amnesia:** The Bunker ends on one last picture; the credits of The Dark Descent cannot be skipped in the first 3 seconds. **Undo:** `SHE_FELL` and `SHE_FOLLOWED` in `words.rs`, `look/ending.rs`, `SUMMARY_AT`.

### B18. Do the voices and sounds fit?

- **a. Keep them.** They are made by computer or from free recordings, and were levelled with Keel.
- **b. Change some.** You name them after listening.
- **c. Record new ones.**
- **Built:** a, for the Stooper, the Hide, the Mare, the dream, the lift and the crank. The Stooper's knuckles knock only while he looks for you. **Undo:** `specs/mine/synth.json` and the creatures' sound lists.

### B19. Real metal and rock: may the mine's stored pictures change?

- **a. First a switch "Real surfaces", on from Medium up. The stored pictures change after you have seen the sheet.** The player can compare.
- **b. At once everywhere.** One look, no switch.
- **c. Not until you have seen the sheet.**
- **Built:** a, on `overnight/surfaces`, not compiled. Brass and steel shine as metal, rusty iron less; edges are smoothed with one light pass, off in Low. **Amnesia:** one kind of shine, no switch; the same way to smooth edges. **Undo:** `real_surfaces` in `graphics.rs`, the table in `look/real.rs`, `Post::smooth_edges`.

### B20. How are the walls and things of the mine made from scans?

- **a. Scanned rock pressed into our wall pieces, one picture for all walls; round poles, and the scanned can with its letters. Larger pictures come first, new shapes after.**
- **b. A picture of its own for each wall.** More variety, more memory.
- **c. Our own squared timber and can, in more detail.** Chalk and signs stay where they are.
- **Built:** a as scripts on `overnight/models`, not run. Carts and rails stay ours unless two free packs turn out good; only a person can open them. Pictures may take 1 GB on the card. **Amnesia:** walls of one type share a material. **Undo:** `specs/mine/scans.json`, `large_surfaces.json`.

### B21. Are the detailed creatures right?

- **a. 40,000 to 48,000 triangles near, 18,000 for the Hide, pictures of 2048, and a simple mesh from afar.** Teeth, skin and hands hold up close to the lantern.
- **b. 20,000 and pictures of 1024.** Lighter, softer up close.
- **c. 80,000.** The bones are moved by the processor, so each one costs time.
- **Built:** a as scripts on `overnight/monsters`, not run. The Stooper's fingers still go up to 24 cm through the floor when he runs on his hands, and wet and dry skin shine alike. **Amnesia:** the monster of The Dark Descent was sculpted; no numbers were found. **Undo:** `TRIANGLES` and `MAP` in `tools/creatures/`.

### B22. The mine: light, fog and flat rock

- **a. Leave brightness and fog as they are, flat-faced walls too, until you have walked through.**
- **b. Round the rock as in the dream.** Softer, and every picture of the mine changes.
- **c. Lighter or darker rooms.** You name them.
- **Built:** a. The mine has no bounced light and no areas of brightness yet. **Undo:** `rounded` in `look/dream.rs`, `FOG` in `look/mod.rs`.

### B23. Which pictures show the project?

- **a. The hunter whole, 4 m off, and hunting on the rails 6 m off. The README of `main` shows its old test picture until the new creatures are published, and says that the dream and the small creature exist.**
- **b. The moment of the catch.** More frightening; its hand is cut off and its skin looks torn so near.
- **c. No creature and no word of the dream.** Both stay a surprise.
- **Built:** a. The two pale bars in the pictures are chalk marks half hidden by a beam; they stay. **Undo:** `specs/brand.json`, the picture table of `README.md`.

### B24. Walking in new games: is the body right?

- **a. As in `rooms`: 240 cm a second, 480 running, a tenth of a second to full speed, a jump of 46 cm, crouch while Ctrl is held.** He keeps his speed in the air and stands safely near an edge.
- **b. Slower and heavier.** More weight, less control.
- **c. As in the starter: full speed at once, no jump, no crouch.** Simple, and nothing over 30 cm can be climbed.
- **Built:** a in `rooms`, c in the starter. The recommendation is a for both, once you have walked through `rooms`. **Undo:** `CharacterTuning::default`; `body` in the starter's `tuning.rs`.

### B25. New games: is their creature fair?

- **a. It is as wide as the player, so no gap is safe. It sees by any lamp, hears through walls, and catches up to 150 cm above or below.** A stack of crates hides nobody who stands.
- **b. It is wider.** Narrow gaps become hiding places.
- **c. It hears less through walls.** Rooms feel safer; the free mine shares that rule.
- **Built:** a, and it is not afraid of light. It passes through the player's body and other creatures. **Amnesia:** a noise goes to every enemy in reach. **Undo:** `solid.rs` of the starter, `noise::hear` in `tickora-core`.

### B26. New games: where and how is the game saved?

- **a. At the crates in the first room, as often as you like, and once at the oil flask. One save by hand and one by itself.** After a death R starts again and Esc opens the menu with Load.
- **b. At a lantern or other thing of its own.** Seen at once as a save place; stored test runs change.
- **c. Several saves, and the last one loads by itself after a death.** Kinder, less fear.
- **Built:** a. A use of a place is given back when the disk refuses the file. Quit does not ask, so unsaved play is lost. Also open is saving by hand in the middle of a hunt, which is allowed. **Undo:** `cellar.level.json`, `SAVES` and `Pick::Quit` in `pause.rs`, `use_nearby`.

### B27. New games: the first small room and its note

- **a. Taking the key puts the lamp out, and a creature wakes 4 seconds later. A note is a sheet of paper in the middle of the view.** The first room can be lost.
- **b. No creature in the first room.** A calmer start for makers who learn.
- **c. A note is text over the dimmed picture.** Easier to read, less of a thing.
- **Built:** a, on `overnight/objects`. **Undo:** `small_room.rhai`, `page.rs`.

### B28. Does a real controller feel right?

- **a. As now: a dead zone of 20%, 180 degrees a second, A to use, X for the lamp, the left stick pressed to run until you let go.** Both numbers are settings.
- **b. Other buttons or numbers.** You name them after playing.
- **Built:** a, in the starter and the mine; the mine walks in eight directions at one speed, since it has no slower step. No vibration, and `rooms` has only its menus. Pulling the plug pauses. **Amnesia:** on its controller X is the lantern and the right shoulder uses. **Undo:** `LAYOUTS` in `game.rs`, `PAD` in the mine's `input.rs`, `DEAD_ZONE` and `LOOK_SPEED` in `bindings.rs`.

### B29. The editor in your hands

- **a. Mouse as in Unreal, icons without words, and programs of the terminal end with their tab.** Blender's mouse is one setting away, and each icon tells its name.
- **b. Icons with words.** Easier for a beginner, needs room.
- **c. Programs go on after the editor closes.** Nothing is cut off, and forgotten ones pile up.
- **Built:** a. It asks first when something still runs. **Undo:** `Default for MouseStyle`, `button` in `icons.rs`, `family.rs`.

### B30. The new views of the editor

- **a. Collision, triggers and senses are switches over any view; Graphics Cost shows how often each pixel is drawn, with measured times.** A creature's reach is drawn as if there were no walls, and the view says so.
- **b. Each is a view of its own, as in Unreal.** One thing at a time.
- **c. The reach stops at walls.** Truer to the eye, more to build.
- **Built:** a, on `overnight/views`, not compiled, with Unreal's keys. **Amnesia:** check boxes in a second program. **Undo:** `shades.rs`, `marks.rs`, `canvas.rs`.

### B31. The story version of El Chiflón: is it fair?

- **a. As polished: his first touch is a warning, he stops when he first sees your light, goes away after a while, and is absent after three deaths on one level.** A careful bot comes up without a death in 154 of 240 shifts.
- **b. Harder:** he does not go away and does not wait.
- **c. Calmer:** he only wanders, as before.
- **Built:** a, on `overnight/pitch-mine`. After a death he starts elsewhere, and he waits near where you are going from level 2 on. You asked for 4 to 7 of 10. **Undo:** `tuning.rs` of `pitch-mine`.

### B32. The story version: do its rules and signs help?

- **a. The bell rings only for tokens; darkness makes the ember choke; boards say JAULA; knocking and a blue light help after 8 seconds.** Captions tell his steps and breath.
- **b. Less help:** no boards, help after 30 seconds. More lost players.
- **c. Tokens only change the ending.** Freer, and no reason to look for men.
- **Built:** a. The first meeting takes the controls for 8 seconds, the men you saved stay on the board, and a shift can be gone on with only while the game is open. The descriptions in brackets go, as you decided; whether his steps still get a caption is open. **Undo:** the list "after the publisher audits" in that branch's log.

## C. Small ones

Each row is one answer. Some rows hold several choices of one kind that nobody would notice alone; say "a" to accept them, or name the one you want to talk about. The section of the log in the last column lists each of them with its own undo.

### The mine

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C1 | Which words do the menus use in Spanish, and in which language does it start? | **a.** "Tú", jaula, puntal, lámpara; starts in English. **b.** "Usted" and more formal words. **c.** Starts in the language of Windows | a: as two miners speak. Amnesia: one text file for each language, picked in the menu | `settings.rs`, `menu.rs`, `words.rs`; `Settings::default` |
| C2 | What does START do after the dream was reached? | **a.** A new game from the yard; the menu warns before. **b.** The dream again. **c.** A CONTINUE beside START | a: the demo has no saves. Amnesia: Continue and Start Game are two lines | `Item::Start` in `play.rs` |
| C3 | Does the dream show a card with the goal? | **a.** No. **b.** Yes, with words of yours | a: a new text is yours to write | `Hud::draw_in` in `hud.rs` |
| C4 | Which effects does each graphics level turn on? | **a.** Contact shadows only in Epic; Low without shadows and bumps. **b.** Contact shadows from High on: nicer, 1.1 ms more on our card | a: Low has to help weak PCs. You chose contact shadows at strength 3 with a switch; from which level on is open | `Preset::graphics` in `graphics.rs` |
| C5 | May agents tune numbers inside the bots, and what a bot can know? | **a.** Yes; it knows only what it has seen or heard. **b.** Ask you each time | a: no player sees them, and you read the results | `bots/senses.rs`, `bots/plan.rs` |
| C6 | How do timber props behave in the hand? | **a.** One at a time; running drops it with a noise; a knocked-out prop is lost. **b.** Running is refused while you carry one | a: refusing would trap a hunted player | `drop_the_prop_to_run` in `sim/props.rs` |
| C7 | Are fuel, cans and hints right? | **a.** 20 seconds at the start, 60 a can, 180 at most; no burning before the first descent; hints of the lantern for 13 seconds. **b.** Other numbers after you play | a: set with the bots | `power.rs`, `Hud::lamp` |
| C8 | May what nobody sees be left out of the picture, and small things from 9 m? | **a.** Yes. **b.** Draw everything: slower | a: pictures were compared and are equal | log, "Dressing and lettering", "Wave 0" |
| C9 | How does the mine's drawing work inside: old sessions, file limits, sounds at a lower rate? | **a.** As built. **b.** Store all at full rate: bigger download | a: 16 MB in the repository is enough | log, "Speed pass", "Wave 2", "Joining the dressing" |
| C10 | Does the mine stay in the public repository? | **a.** Yes, for all to read and build. **b.** Private, once it is the game you sell | a: best proof of the engine, and ADR 0017 keeps it free | move `crates/coal-mine` |

### The download

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C11 | Does the player's zip hold the agent's program too? | **a.** Yes, as now. **b.** No: one file less that a player does not need | a: our check of the zip uses it | `tools/package/package.py` |
| C12 | May a player open the last part from the command line? | **a.** Yes, `--start dream`. **b.** Only by winning | a: both endings can be tested | `starts` in `play.rs` |
| C13 | Do sound and controllers work on Linux when somebody builds from the code? | **a.** Always; two system packages come first, or the build stops with a message. **b.** Only when asked for: the first build is easy, and the game is silent | b is built. a is recommended: a silent horror game looks broken. Downloads have both | `Cargo.toml` of `tickora-app` |
| C14 | How does a game tell about an error, and where do test builds save? | **a.** A box of the system; finished games save in the player's folder, test builds in `work`. **b.** Only in `log.txt` | a: a player sees why it stopped. Nobody has seen the box yet | `report.rs`, `data.rs` |
| C15 | Do old GitHub topics go? | **a.** `amnesia`, `hpl3` and `model-context-protocol` go. **b.** They stay | Proposed only, in `docs/brand/README.md` | GitHub settings |

### New games and saving

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C16 | When a checkpoint waited for a hunt to end, where does it save? | **a.** Where the player is then; what hangs on "reached" happens at once. **b.** Only if he is still at the checkpoint | a, on `overnight/objects`: who fled through it still gets a save. `save_now` waits as well | `save_what_waits` in `saving.rs` |
| C17 | How often does a checkpoint save, and also in projects that save from the menu? | **a.** The first time in each run, in all projects. **b.** At every visit. **c.** Not with the menu setting | a: no save by walking back and forth | `pass_checkpoints` |
| C18 | When does "Saved." appear, and what if the PC loses power? | **a.** When the file is on the disk; a power cut can lose the recording, never the save. **b.** At once, which can be untrue | a. Closing the game waits for the save | `say_saved`, `Recorder::new` |
| C19 | How does a save look inside? | **a.** Named parts, a check for damage, and all inputs since the start, so a replay works. **b.** The state alone: smaller, no replay. **c.** Protected against cheating | a. Every game has to be able to save. A damaged save is shown and left alone | log, "Saving and loading" |
| C20 | Two actions on one key? | **a.** The older one loses it, and the page says so. **b.** Refused. **c.** Allowed | a. Escape and Menu can never be given away; one key and one button for each action | `change`, `is_free` in `bindings.rs` |
| C21 | What happens when the player falls off the floor or starts inside something? | **a.** Back at the start after three seconds; a start up to 50 cm in the air is dropped, else the level says why it refuses. **b.** The game ends | a: a maker's gap in the floor does not end a test | `walk_among_solids`, `START_DROP_CM` |
| C22 | Can the player take things through a wall that was placed? | **a.** No, checked with physics step 27. **b.** Yes, as today | b is built, since nothing checks it yet | `Cellar::action` |
| C23 | Do the mine and new games choose what Use takes by the middle of the view? | **a.** The mine keeps its rule; placed objects use the view. **b.** All by the view: the mine plays differently | a. Reach is 1.3 m. Amnesia: the middle of the view, 2 m | `choose`, `View::reaches` in `interact.rs` |
| C24 | What do lamps of new games start with? | **a.** 40 of 60 seconds; a flask fills it, also when it was full. **b.** A flask cannot be taken with a full lamp | a. Amnesia: b | `tuning.rs`; `offer` in `oil.rs` |
| C25 | How are a new project's folder, files and tests set up? | **a.** Beside the engine, on this copy of it, with loose files; its tests check who wins, not exact numbers. **b.** From GitHub | a: works offline | log, "Starter game and tickora-new" |

### Placed objects

Built on `overnight/objects`, except triggers and scripts, which are merged.

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C26 | What happens when someone or something stands in a door? | **a.** Use turns it back; a slow door can push a crate, a quick one is held by it. **b.** Every door waits. **c.** Every door pushes | a: nobody gets shut in a closet for good. Amnesia: dragged by hand | `act_used`, `meets_a_loose_thing` in `door.rs` |
| C27 | How does a door hang and lock? | **a.** It swings away from its front, passes through its frame, and locks once it is shut; tilted doors are refused. **b.** Locking shuts it at once | a. Amnesia: b | `leaves`, `act` in `door.rs` |
| C28 | How does a creature get through a door that opens towards it, or away from one that hit it? | **a.** It waits outside the swing, and walks out through what fell on it. **b.** It stands close and the door passes through it | a: looks right and never sticks | `has_to_be_clear`, `way_out` |
| C29 | A crate blocks its way and it looks for another, as you decided. When does it try the crate's way again? | **a.** After 10 seconds, once it has been somewhere else. **b.** After 10 seconds, wherever it is | a: two blocked ways cannot keep it from a third. Amnesia: gives up after 2 seconds | `a_tick_later` in `creature.rs` |
| C30 | Do creatures hear each other, and what on two floors? | **a.** They ignore each other; one of two floors above each other is used and the game says where. **b.** A door opened by one calls the other | a. Amnesia: b | `noise_by` in `stages.rs` |
| C31 | When is the player lit? | **a.** When light falls on his eyes or middle; a lamp that fades counts as out at once. **b.** By amounts of light | a: a creature takes yes or no. Amnesia: b, from five points | `lights` in `lamp.rs` |
| C32 | How do sounds behave? | **a.** Heard 24 m away from doors, keys and notes; others 6, 12, 24 or 48 m; switched off they fall silent and go on later. **b.** Any distance: work in the mixer | a | `sound.rs`, `PLACED_REACHES` |
| C33 | How do notes and keys behave? | **a.** A second note replaces the first; one that does not stay is gone when it opens; a key that is switched off opens nothing. **b.** A second one is ignored | a. Amnesia: a note is gone when picked up and kept in the journal | `note.rs`, `key.rs` |
| C34 | How large is the spot that Use finds on lamps, notes, flasks and save places? | **a.** 20 cm for all. **b.** The shape of the model. **c.** A setting | a: this part reads no models. Amnesia: b | `SIDE_CM` |
| C35 | When do scripts run, and when too many pile up? | **a.** In the next moment, a sixtieth of a second later; beyond 4,096 the newest are dropped and told. **b.** At once | a: always the same order. Amnesia: b | `stages.rs`, `waiting.rs` |
| C36 | What happens with mistakes in scripts and kinds of objects? | **a.** The wrong part does not run, everything else does, and the message names file and line. **b.** The project does not open | a. It is told in the terminal and `log.txt`, never to a player. A level with over 1,000 working objects does not play | log, "steps 6 to 9", "Mends before the publish" |
| C37 | An old project uses a name the engine now has, such as `door` | **a.** It says what to rename and opens nothing until then. **b.** Old levels keep the old meaning. **c.** The engine's names get a mark of their own | a: no change to the format | `taken.rs` |
| C38 | Triggers: switched off and on with the player inside, and who sees the message? | **a.** He does not enter again; only the player sees it. **b.** He enters again | a. Amnesia: a | `Objects::act`, `trigger.rs` |
| C39 | Which words does the script language leave out, and how deep may functions call each other? | **a.** `try`, `throw`, `**` and a few more; 8 deep. **b.** 16 deep: can crash on Windows | a: a word can be added later, not taken away | `LEFT_OUT`, `DEPTH` in `language.rs` |
| C40 | What do objects placed among letters do until letters go? | **a.** Nothing, and the level says so. **b.** They work beside the letters | a: letters go away soon | `without_effect` in `level.rs` |

### Your own models, sounds and physics

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C41 | What do you see when a file of yours is bad or missing? | **a.** A magenta and dark cube, silence for a sound, and a warning with the name. **b.** The project does not start | a: one bad file does not stop the work. Finished games stay strict | `placeholder.rs`, `set.rs` |
| C42 | What is left out of a model that we cannot draw yet, and how large may files be? | **a.** Drawn without it, with a note; pictures shrink to 2048, sounds up to 30 minutes, packed models are refused. **b.** Refused | a. Metal and holes come with `overnight/surfaces` | log, "Your own models and sounds" |
| C43 | How are sounds read? | **a.** With one free library, at each start; a stereo sound placed in the world becomes one channel. **b.** Kept converted on the disk: faster start with long music | a | `import.rs`, `bank.rs` |
| C44 | Is a placed model solid by itself? | **a.** Yes. **b.** No, until someone turns it on | a: who places a wall expects a wall | `COLLISIONS` in `kind.rs` |
| C45 | From which side is a model solid, and what if the player starts inside? | **a.** Open or two-sided models from both sides; the level says no when he starts inside a closed one. **b.** All from both sides: slower | a | `both_sides` in `model.rs` |
| C46 | How heavy and slippery are wood, stone, metal and flesh? | **a.** Our estimates. **b.** Tuned when you play with crates | a until grabbing exists in 0.14.0 | the table in `material.rs` |
| C47 | How do small things such as a key fall? | **a.** Worked out large and shrunk; the physics stays equal to the C code we compare with. **b.** Finer sums inside the physics | a: the comparison finds our faults | `shape.rs` in `tickora-physics` |
| C48 | Who makes the file of solid shapes, and what does it warn of? | **a.** The game, when it is missing or old; thin walls are a warning. **b.** Only a tool, by hand; thin walls are a fault | a: what you place is solid at once | log, "Placed things" |
| C49 | The remaining numbers and parts of the physics | **a.** As built: 981 cm/s2, 50 m/s at most, our own speed check, the tool that compares with C. **b.** Go through them one by one | a | log, "Physics port", "Placed things become solid" |

### The editor

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C50 | May an agent start a new project without asking? | **a.** Yes, in a folder without one. **b.** It asks | a: nothing can be lost | `create` in `tickora_open_project` |
| C51 | Does your view jump to what the agent changed? | **a.** Never; a Show button does it. **b.** Always | a, on `overnight/live`: your view stays yours | `serve_link` in `linked.rs` |
| C52 | Do changes to a level show while the game runs in the editor? | **a.** At the next Play, until 0.12.0. **b.** At once now | a. Your 1.0 answers ask for b, and 0.12.0 has it | `run_game` in `app.rs` |
| C53 | What happens to unsaved work when you close or change levels? | **a.** It asks; Undo of a step in another level shows that level; Save As leaves the old file and copies its script, and never writes over another. **b.** It saves by itself | a | `leave`, `change_level`, `name_level` |
| C54 | What does the editor remember? | **a.** Camera, view, grid and steps of each level, in the project's `work` folder; the panels for each person; 1,000 steps of undo; 20 plays. **b.** In the level file, as Unreal | a: no level changes because you looked at it | `remembered.rs`, `layout_path`, `STEPS_KEPT` |
| C55 | How do numbers, steps and copies behave? | **a.** Steps of 10 cm and 10 degrees; a typed number outside its limits is refused; a copy lands one step beside. **b.** No steps at the start. **c.** Set to the nearest limit, as Unreal | a | `Default for Tools`, `fields.rs`, `deeds.rs` |
| C56 | Several objects selected: what does a typed X change, and the name? | **a.** Only X in each; the name is hidden. **b.** The whole place is copied | a, on `overnight/views`, as in Unreal | `several.rs` |
| C57 | How do dropped models stand? | **a.** On the surface, not turned to the wall; floors level with the ground. **b.** By their origin | a: nothing sinks in | `placing.rs` |
| C58 | Hiding, icons and grid | **a.** Hiding is only for the editor, not a step of undo; icons and grid are shown until hidden. **b.** Hiding is a step | a | `hide` in `open.rs`, `tools.rs` |
| C59 | What happens to a running game when you ask, close or press Esc in the editor? | **a.** One game at a time; a question holds it; closing the editor saves and ends it; Esc stops only the game in the view. **b.** Esc also stops the one in its own window | a | `play.rs`, `apart.rs`, `may_stop` |
| C60 | Where do test plays keep saves, and who gets mouse and controller? | **a.** In the folder of that play; the mouse after a click, the controller at once. **b.** In the player's own folder | a: a test never touches real saves | `Play::begin` |
| C61 | How does the terminal behave? | **a.** Right click opens a menu, Ctrl+C copies when text is selected, `screen` and `tmux` are not offered, a new project gets a new shell. **b.** Right click pastes | a: nothing is pasted by accident | log, "Terminal panel of the editor" |
| C62 | Vim sometimes keeps its old size after a resize | **a.** Leave it, the next resize mends it. **b.** Send one more resize each time: every program draws twice | a: all Windows terminals have it | nothing to undo |
| C63 | Fonts, icons and small pictures | **a.** Inter, JetBrains Mono, Phosphor; pictures kept in `work`. **b.** Others you name | a: all free | `look.rs`, `icons.rs` |
| C64 | What can the Add menu offer? | **a.** Only what works in a game today. **b.** All kinds at once | a: nothing that does nothing | `NOT_PLAYED_YET` in `fields.rs` |
| C65 | The remaining places, names and libraries of the editor | **a.** As built. **b.** Go through them one by one | a | log, "Editor, for Felipe to confirm", "The editor joined with its terminal" |

### Pictures, sound and tests

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C66 | How does the renderer keep and leave out models? | **a.** Each model once, a simpler one when it is at most a pixel off, and boxes given by hand hide what is behind walls. **b.** Two pixels: faster, may be seen. **c.** Ask the graphics card what is hidden | a, on `overnight/detail`, not compiled. Amnesia: each model once; HPL2 asks the card, HPL3 marks doors by hand | `ACCEPTED_PIXELS` in `detail.rs`; `hides` empty |
| C67 | What tells the engine that a model has real surfaces? | **a.** What the model or its file says; a file stands for the whole material. **b.** Every model takes the new light | a, on `overnight/surfaces`: old models look as before. The shadow of a cut-out is whole for now. Amnesia: b | `surface_of` in `import.rs` |
| C68 | How do fog areas and contact shadows behave? | **a.** Up to 8 areas, boxes, the most important wins; shadows up to strength 4, not smoothed over time. **b.** More areas: slower | a | log, "Exposure areas", "Ambient occlusion" |
| C69 | How is bounced light made? | **a.** Worked out before, from fixed lamps, the same file on both systems. **b.** Live: too slow for a GTX 1080 | a. No game uses it yet | log, "Ambient probes" |
| C70 | How much do walls muffle a sound? | **a.** More, the longer the way round; things under a metre do not count. **b.** A fixed share, as HPL2 | a | `occlusion.rs`, `LOWEST_SOUND_CM` |
| C71 | How strict are picture tests? | **a.** Every picture is checked a second time, brightened by 2.2. **b.** Only where a test asks | a: finds a creature that turned black | `DARK_STRENGTH`, `sees_dark` |
| C72 | How are effects timed? | **a.** By the card's own clock, without a window. **b.** By switching each off in turn: a figure for each, more time | a: a person's settings and saves are not touched | `measure.rs`, `timer.rs` |
| C73 | What does an agent see of menus and saving? | **a.** Text of the game, no pause menu, no "Saved.". **b.** It presses keys and uses the menus | a: menus belong to the window | log, "Tests that can see" |
| C74 | How did we stop the memory fault of several renderers? | **a.** One at a time builds its programs. **b.** Our own copy of wgpu | a: small, no cost in frame time. Look again when egui moves to wgpu 31 | `lock_building` in `device.rs` |

### Inside the engine

| # | Question | Options, and what they mean | Built, and why a | Undo |
| --- | --- | --- | --- | --- |
| C75 | What does the engine take over from a game? | **a.** The window, sound and keys; each game keeps its own pause and menus. **b.** Menus too: less to write, games look alike | a until 0.15.0, which brings ready menus | `Game` in `tickora-app` |
| C76 | How do creatures find their way and think? | **a.** Points 40 cm apart found when a level opens, one shared map of distances, and our own small behaviour tree. **b.** A search for each creature. **c.** A ready library | a. Amnesia: points 40 cm apart and a search for each creature | `nav.rs`, `solid.rs`, `hunter.rs` |
| C77 | Where does the graph runner live, and what is a graph called? | **a.** With the scripts, and "Graph". **b.** With the objects. **c.** "Blueprint", as Unreal | Nothing built. a: scripts and graphs call each other | the plan, `graphs.md` |
| C78 | A meter such as fear starts exactly on a mark. Does what hangs on that mark happen? | **a.** No, only when the value moves past it. **b.** Yes, at once at the start | a, on `overnight/levels`, not compiled | `passed` in `meter.rs` |
| C79 | How are the checks and builds set up? | **a.** Controllers built on Linux too, each worktree its own folder, the agent's program as a ready copy. **b.** Fewer checks: faster | a | `ci.yml`, `linux-check.sh`, `.mcp.json` |
| C80 | How are models checked and cut into triangles? | **a.** Our own cutter; at most 12 triangles at a point, with named exceptions. **b.** No limit | a: clean shapes light well | log, "Mesh topology"; `limits.json` |

## Only if The Relief is picked

Its choices are in the log of `overnight/pitch-lighthouse`, in the sections on The Relief. First what a player feels most: what being caught costs, when he turns merciful, who comes on the last night, how the rail is taught, hints before or after the first time caught.

## Not in this list

- The terms for small studios and for the starter's files: log, "Licence" and "Starter game and tickora-new".
- **Taken as answered, tell us if that is wrong:** the version numbers, what comes before the download and grabbing after 0.13.0, because you put the new roadmap in place; the unsigned download, because signing moved after 1.0; the toolkit egui, because ADR 0020 picks a library for it; exits to another level in 0.13.0, because that is where the roadmap has them; the rule of 3 more wins for a tool, because you decided on each tool yourself.
