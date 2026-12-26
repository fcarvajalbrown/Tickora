# Tickora audit: how far from 1.0

## Summary (under 200 words)

Tickora is far from 1.0. By my own split of the 1.0 page into 81 features: 6 are done, about 29 partly built, about 46 missing on the unpublished tree (`base`); on the tree about to be published (`merge`) it is 6, 26 and 49. Nothing of Blueprints, materials beyond Blinn-Phong, particles, decals, level changes, inventory, subtitles, fonts, mods, pack-file shipping or an editor download exists.

The worst finding is not a missing feature. The coal mine, which is the showcase and the 5 USD candidate, uses none of the systems built this month (physics, placed objects, scripts, saving, level files, the editor), an all-knowing bot wins it in a median of 124 seconds, and no person has ever played it. It got the most commits of any area.

Second: nothing has been released since 0.7.0, so the stars goal has received no input, while the release keeps gaining content.

Third: `ROADMAP.md` no longer describes the work. Several steps it calls "Not Started" are built, and the real order is a third list in another file.

A new person can make the cellar game, then stops at the first door they place themselves.

I ran nothing. "Done" means code and tests exist and stored logs show passes.

---

## How to read this

- **Proven** = I read the file and line named. **Opinion** = my judgement.
- **merge** = `C:/Projects/Tickora/work/trees/merge` (branch `overnight/merge`, head 8cde225). **base** = `C:/Projects/Tickora/work/trees/base` (branch `overnight/objects`, head 05be814; 35 commits ahead of merge, 22 behind it).
- I changed no file and ran no build, test, render or WSL command.

---

## Findings, worst first

### 1. The showcase shows almost none of the engine (both trees) - Proven

- `crates/tickora-mine/Cargo.toml:13-17` depends only on `tickora-assets`, `-audio`, `-core`, `-play`, `-render`. `crates/coal-mine/Cargo.toml:14-17` adds `-app`. Neither uses `tickora-physics`, `-solver`, `-objects`, `-script`, `-project`, `-level` or the editor.
- So the mine has no physics (README.md:158 "still walks on a flat grid"), no saves (README.md:161), no placed objects, no scripts, and the editor cannot open it (its map is `specs/mine/layout.txt`, not a level file).
- `tickora-mine` is 19,095 lines of game-specific Rust. `mine` is the largest commit scope since 22 December: 202 of 1,023 commits, plus 25 for `coal-mine`.
- CLAUDE.md says of the demo: "take the one that shows more of what Tickora really does". The month's engine work (66,407 lines of solver, 9,164 lines of objects on base, saving, the 25,371-line editor) is invisible in it.
- Note: moving the mine to physics is reserved for Felipe (CLAUDE.md, "Still only with Felipe"). This is a decision waiting on him, not a decision an agent may take.

### 2. Nobody has played the game that is meant to be worth 5 USD (merge) - Proven

- `docs/release/mine-0.10.0.md:11-19`: no person has played the mine in its window, heard any of the three creatures, played either ending, tried the shutter, tried a real controller or run it on a GTX 1080. "How long a person needs is unknown."
- `docs/playtests.md:78`: the careful bot's median win is 124 s with fuel, 313 s without. The bots' time limit is ten minutes (`docs/playtests.md:31`).
- `docs/research/five-dollar-game.md:49-56` asks for 1.5 to 3 hours, saves, subtitles, three strangers finishing without a crash, and 30 fps on a GTX 1080. The mine meets: settings, English and Spanish. It misses the rest.
- `docs/release/mine-0.10.0.md:7`: two different programs carry the title El Chiflón del Diablo (`crates/coal-mine` and `pitch-mine`), and `ROADMAP.md:11` still lists "which game proves 1.0.0" as open.

### 3. Nothing is released; the version on disk is still 0.7.0 (both trees) - Proven

- `Cargo.toml:7` `version = "0.7.0"`. The last tag is `v0.7.0`. `CHANGELOG.md` "Unreleased" holds roughly 70 entries.
- `origin/main` is 0a3ce06; merge is 87 commits ahead of it.
- The final Windows checks and both release test runs on the code to be published have not run: `notes/run-state.md:72-78` (refused by auto mode, waiting on Felipe). Linux debug passed there: 2,393 passed, 0 failed.
- `.github/workflows/package.yml` has never been run (`docs/release/mine-0.10.0.md`, table row 6).
- Opinion: the stars goal weighs the same as the engine goal and has had no input since October. Every night the release gains content (three creatures, a dream, two endings) instead of going out.

### 4. ROADMAP.md is stale and three orders compete (both trees; the file is identical in both) - Proven

- `ROADMAP.md:59` says 9.1 "monster hears the generator" is Not Started; it is built (`crates/tickora-play/src/stalker.rs:56,99`, CHANGELOG "Unreleased").
- `ROADMAP.md:60` says the hand crank is Not Started; `crates/tickora-play/src/crank.rs` and `scenarios/mine-crank.json` exist.
- `ROADMAP.md:61` says pickaxe, props and throwing are Not Started; they were built, tested and two removed (`docs/playtests.md`, "Results with the tools").
- `ROADMAP.md:57` says Rust 1.96 is only on `overnight/editor`; `Cargo.toml:8` has it.
- `ROADMAP.md:83-84` says editor steps E1-E3 and physics P1-P6 sit on side branches; the whole editor and physics steps 22-25 are merged.
- `ROADMAP.md:18` still quotes the old count of 1/24/52.
- `docs/ROADMAP-HISTORY.md` ends at 0.7.0.
- The file holds two orders (the eight-item audit list at lines 19-27 and the version table), and the work follows a third: the 25 object steps of `docs/design/objects.md`, which are 0.18.0 work done before 0.10.0 to 0.17.0.
- 209 commits landed after the last ROADMAP edit.

### 5. The README promises an editor flow that the code refuses (merge) - Proven

- `README.md:17`: "Open a project, place objects in the 3D view, change their settings and press Play. `cargo run --release -p tickora-editor -- FOLDER` starts it."
- `crates/tickora-editor/README.md:46`: "`tickora-editor` alone holds no game and cannot play." Play works only from a game's own `cargo editor`.
- This breaks CLAUDE.md's "Show only what works today".

### 6. The agent and the person do not share a live editor (both trees) - Proven

- `crates/tickora-editor/Cargo.toml:22-28` has no dependency on `tickora-mcp`; every editor change is `Author::Person` (`crates/tickora-editor/src/app.rs:1268`, `details.rs:106`, `orders.rs:397`).
- The agent edits in its own process (`crates/tickora-mcp/src/desk.rs:13-22`). The editor does not reload; it refuses to save when another program changed a file (`crates/tickora-project/src/folder.rs:738`).
- The 1.0 page asks: "The agent's changes appear live, and one undo list covers person and agent." This is the line that makes Tickora different from a Unity MCP bridge, and it is not built.

### 7. The MCP server registered for this repository did not connect (merge) - Observed, cause not judged

- In this very session the `tickora` server from `.mcp.json` failed with "Connection closed". `notes/run-state.md:44` already lists "`.mcp.json` does not connect".
- `.mcp.json` starts it with `cargo run -q --release -p tickora-mine-mcp`, which has to build before it answers. I could not test the cause without building.
- "One command registers the MCP server" is an MVP acceptance line (PRD section 10).

### 8. Placed objects: built in rules, absent on screen (base); not played at all (merge) - Proven

- merge: `crates/tickora-editor/src/fields.rs:11-13` lists creature, door, exit, key, lamp_oil, note, sound, trigger as `NOT_PLAYED_YET`. The starter README (merge, line 93): "A creature, a door, oil and a way out come only from letters."
- base: `crates/tickora-objects/src/door.rs` (629 lines), `creature.rs` (722), `key.rs`, `note.rs`, `sound.rs`, `saving.rs` with tests (`tests/doors.rs` 735 lines, `tests/saving.rs` 483, `tests/creatures.rs` 397). The starter plays them (`templates/starter/src/things.rs`). But `templates/starter/README.md` on base: "its door, key, note and sleeper are not drawn or heard yet."
- base still carries nine known faults listed for mending (`notes/run-state.md`, last section of the merge copy).
- Stored log `base/work/checks/linux-steps-16-17.log`: 616 passed, 0 failed.

### 9. Materials are not the PBR that ADR 0011 decided (both trees) - Proven

- `crates/tickora-render/src/scene3.rs:253-256`: a material is `specular` and `specular_power`.
- `crates/tickora-render/src/import.rs:542-556`: an imported model is "drawn without" its holes or glass, its glow, its metal and roughness picture, and its occlusion picture.
- No anti-aliasing (README.md:159; ROADMAP "Unscheduled").
- Opinion: "visuals like Amnesia: The Bunker" cannot be judged as met while materials are Blinn-Phong with no transparency, no emissive, no decals, no particles and no anti-aliasing.

### 10. The Bunker research that the HPL3-first rule depends on is gone (both trees) - Proven

- `C:/Projects/Tickora/research-private` does not exist. `notes/run-state.md:36`: the research "has to be redone because `research-private/` was lost". `notes/overnight-decisions.md:21`: choices "that should follow HPL3 were made from the README, `docs/research/` and public sources only".

---

## 1. Every feature of `engine-1.0-answers.md`

The split into 81 is mine. Where the trees differ, both are given. "Done" = code and tests exist; I ran none.

### Done (6)

| Feature | Evidence |
| --- | --- |
| Play inside the editor and in its own window | `crates/tickora-editor/src/play.rs`, `apart.rs`; `tests/play.rs` (647 lines), `tests/apart.rs` (565). Only in a game-linked editor |
| A terminal panel in the editor | `crates/tickora-editor/src/terminal/`; `tests/terminal.rs` (1,001 lines) |
| Remap any key and button | `crates/tickora-app/src/controls_page.rs`, `bindings.rs`; starter menu |
| The engine saves the whole world in one call | `crates/tickora-core/src/save/mod.rs`; `tests/save.rs:163-231`. Used by the starter, not by the mine |
| New Project offers the horror starter and an empty room | `crates/tickora-editor/src/making.rs:30-42`. Needs the Rust toolchain |
| One text file for each level | `crates/tickora-project`; `tests/round_trip.rs` |

### Partly done (26 on merge, 29 on base)

| Feature | What exists | What is missing |
| --- | --- | --- |
| Editor comfortable by hand | 3D view, outliner, details, content browser, handles, undo (20 test files) | Every tool for Blueprints, materials, animation, sound, terrain |
| UE4 layout, own design | Five dockable panels, three themes | Opinion: cannot judge the look without opening it |
| Agent changes live, one undo list | `Author` type; `tickora_undo` refuses a person's step (`desk.rs:10`) | Live sharing (finding 6) |
| Agent undoes only its own last step | Same as above | A shared list |
| SketchUp through glTF | GLB/glTF load and drag in | Alpha, glow, metal/roughness dropped (`import.rs:542-556`); no SketchUp step |
| Scripts on objects (ADR 0015) | `tickora-script` (Rhai), `tickora-objects` | merge: "no game uses it yet" (README.md:175-176). base: the starter's `small_room` runs them |
| Port Frictional's code | Undo list and picker credited to HPL2 in CHANGELOG | Most listed Frictional features |
| Areas | Generic `area` kind; checkpoint (base: `saving.rs`) | Climb, stick, zoom, hiding spot, no-go: no code |
| Doors | merge: kind declared, not played. base: rules and tests | Drawing and sound (base); everything (merge) |
| Lamps | `tickora-objects/src/lamp.rs` (base 217 lines) | Drawn state in a game |
| Notes | base only: `note.rs`, `tests/notes.rs` | Shown on screen; merge has nothing |
| Pickups | base: key, lamp oil | A general pickup; merge only the letter `o` |
| Path finding | Grid nav; base `points.rs`, `way.rs` | Hand-placed path nodes: no code |
| Checkpoints | Starter saves at places and checkpoints | Level changes that remember: no code |
| Everything in `physics.md` | Solver steps 1-18, physics steps 22-25, used by `rooms` and by placed meshes in the starter | Grab, throw, mouse-driven doors and drawers (P19-21, P28-37); the mine |
| glTF skeletons | `crates/tickora-render/src/skin.rs:83-92`, layered blending at `:154-175` | One skinned mesh per file; one placed in a level stands still; FBX: no code |
| Ready-made hunter | `crates/tickora-play/src/hunter.rs` (563 lines); base creature kind, up to 8 | Settings-only use in the editor |
| Baked light with bounces | `crates/tickora-render/src/bake.rs` (1,079 lines), probes | No game uses it (ROADMAP 8.4) |
| Materials by textures and sliders | Textures, normal maps, specular numbers | The PBR model itself |
| Mixer with sliders | `crates/tickora-audio/src/mixer.rs`, submixes | A slider per bus in a game menu |
| Translations | The mine in English and Spanish (`crates/tickora-mine/src/words.rs:2-9`) | An engine system; the starter has none; text is pairs in Rust |
| Less camera shake and head movement | `head_bob` in `crates/coal-mine/src/settings.rs:233` | Engine-level; mine only |
| Controllers | `gilrs` in `crates/tickora-app/src/controllers.rs` | Never tried on a real one (README.md:144); Steam Input: no code |
| Crash folder | `log.txt` and a panic hook (`crates/tickora-app/src/run.rs:104-121`), saved sessions | PC details; one folder (ROADMAP 10.2) |
| Exe plus pack files | Pack format (`crates/tickora-assets/src/pack.rs:13-18`); `tools/package/package.py` | Packages ship loose `assets/` (`docs/packaging.md`); ROADMAP 10.3 Not Started |
| Windows and Linux | CI on both (`.github/workflows/ci.yml:13`) | Steam Deck never tried |
| File formats | GLB, glTF, PNG, JPEG, WAV, OGG, MP3, FLAC | FBX, .blend, OBJ, TGA, TIFF, WebP, BMP, HDR, EXR, PSD, KRA, AIFF, TTF, OTF, CSV tables. FBX and AIFF are named only to be refused (`crates/tickora-assets/src/set.rs:34-36`) |
| Agent can do all a person can | 11 level-editing tools | No script tools; no "ask before delete" mechanism found |
| Frame time per effect, with a failing limit | Timers (`crates/tickora-render/src/renderer/window.rs:418`; `tests/frame_cost.rs:150`) | No test with a limit |
| A sample room per feature that is its test | base: `small_room` with two scenarios | Everything else; no website |

### Missing (49 on merge, 46 on base) - no code found by search in either tree

- **Blueprints:** the graph format, runner and editor; live debugging; construction scripts; functions and macros; menu and HUD graphs. Only `docs/design/graphs.md` exists.
- **Frictional:** drawers, levers, wheels, breakables; generic meter; inventory; combining; journal; level changes that remember; water and swimming; ropes and chains (the solver has joints, no game object).
- **Physics:** breakable objects; carts, trolleys and the car.
- **Characters:** FBX; state machines drawn as a graph; behaviour trees edited as graph or text. What exists is a 43-line fixed priority selector (`crates/tickora-play/src/tree.rs`).
- **Visuals:** particles, decals, glass, cut-out, glowing materials, mirrors, PBR.
- **Sound:** echo zones, reactive music, 3D sound for headphones, a sound settings panel.
- **Text and access:** subtitles and captions; any font, CJK, Arabic (the game font is one baked file, `crates/tickora-app/src/font.rs:6`); text size; colour-blind modes.
- **Running:** updating everything but Rust while the game runs; a Rust rebuild that returns to the same moment.
- **Shipping:** encryption; an editor zip that needs no Rust; signing.
- **Mods:** mods folder, custom stories, Workshop.
- **Debugging:** views of what a creature sees, hears and plans; collision and trigger views; developer console.
- **Levels and modelling:** separate levels loaded one at a time; outdoor ground and plants; shapes with holes; modelling mode with automatic UVs.
- **The rest:** timeline for cutscenes; plugins folder; project conversion; automatic backups; Git panel; website with a guide.

### Claims the code does not support

1. `README.md:17`, editor "press Play" from `tickora-editor` (finding 5). merge.
2. `ROADMAP.md:57-61, 83-84, 18`, stale statuses in both directions (finding 4). Both.
3. `notes/run-state.md:29` and ADR 0012 speak of "a behaviour tree"; the code is the 43-line selector above. It is a tree only in the narrowest sense. Both.
4. ADR 0011 (metal and roughness) is Accepted; the renderer has no such material. An ADR is a decision, not a claim of built, but the README's renderer row should not be read as PBR. Both.
5. `README.md:107` "twenty-five tools, eleven of them for editing": I could not confirm the count by reading.

---

## 2. The roadmap

**Order - Opinion, with the proven facts behind it:**

- The first public download is step 10.x, but content for it is still being added and steps 10.2-10.5 are Not Started while `ROADMAP.md:28` says it "goes out soon". Both cannot hold; `docs/release/mine-0.10.0.md` says so itself. The release should come before more mine content.
- The GTX 1080 measurement is set "before 0.17.0 ends". The README already tells the public the engine is meant for that card (`README.md:162`). It belongs before the first download.
- Drawing and hearing placed objects (objects step 18) is the single step that turns the editor from "furnish a room" into "make a game". It is rightly next on base.
- Level changes that remember (0.19.0) should come before more object kinds. Every kind built before it has to be revisited for it, the same cost the earlier audit named for saving.
- The 5 USD game is spread over 0.19, 0.24, 0.26, 0.29 and 0.32, but which game it is has not been chosen (`ROADMAP.md:11`).

**Required by the 1.0 page, absent from the roadmap - Proven by reading `ROADMAP.md`:**

- Everything except Rust updates while the game runs; a Rust change returns to the same moment. Only Blueprints get this, at 0.20.0 (`ROADMAP.md:92`).
- Steam Input.
- Collision and trigger debug views (0.23.0 names only creature senses).
- Automatic backups (only a conflict backup and a conversion backup are named).
- The agent asking before it deletes files or changes project settings.
- The sound settings panel.
- The SketchUp export step.
- Anti-aliasing sits under "Unscheduled" though the base order (line 27) names it.
- The live shared editor of finding 6 has no line of its own.

**What could be dropped - Opinion. The scope of 1.0 is Felipe's alone:**

Neither candidate game (a mine, the inside of a lighthouse) and neither main goal needs: the four-wheeled car, outdoor ground with plants, the Git panel, Steam Workshop, the plugins folder, the modelling mode, KRA/PSD/EXR/TIFF/HDR import, Arabic and CJK text, signing. The PRD's own risk list says the 1.0 page "is close to a full engine".

**Decision for Felipe, recommended option first:**

1. (Recommended) Move those items to 1.x and keep 1.0 as "a 2-hour game made mostly in the editor". Why: 46 features are missing after two bursts of work, and these are the ones no game on the table uses.
2. Keep the page as it is and accept a 1.0 many months further out.

---

## 3. Can a new person make a small horror game today?

Followed by reading `README.md`, `docs/making-a-game.md`, `crates/tickora-new`, `templates/starter`.

- Steps 1-4 hold up on paper: install Rust 1.96 and the C++ build tools, `cargo run -p tickora-new -- drowned-chapel`, run it, change letters in `levels/cellar.level.json`, change numbers in `src/tuning.rs`. CI builds and plays a new game (CHANGELOG).
- **First hurdle, before any game:** there is no download. A newcomer needs a compiler toolchain and "some minutes" of build (`README.md:29`).
- **First place they get stuck (merge):** the moment they want anything the cellar does not already have. `docs/making-a-game.md`, last line: no title menu, no slopes or stairs, no more than one door. A second door, a key, a note or a second level means writing Rust in `src/cellar.rs` (655 lines) against the ECS. If they open `cargo editor` and place a door, it does nothing (`fields.rs:11-13`).
- **On base:** they get one step further. A door, key, note and creature placed in a level without letters work by the rules, but are invisible and silent (starter README on base). They are then stuck at "I cannot see my door".
- **In both trees:** a game is one level. There is no level change, no inventory, no text shown from a note, no subtitles.

Verdict (opinion): today a programmer can make a one-room tile-map horror game in Rust. A non-programmer cannot make anything beyond re-drawing the cellar.

---

## 4. Is the coal mine on its way to 5 USD?

Not yet, and it is not on a path that gets there by itself.

- Proven: length is minutes, not hours (finding 2). No saves, no subtitles, no notes or voices carrying a story, flat grid, nothing to pick up and throw by physics.
- Proven: its systems are separate from the engine's new ones (finding 1), so growing it means growing 19,095 lines of one-off Rust, not using the editor.
- Proven: the game is not chosen.
- **Biggest thing missing (opinion):** about two hours of content built from levels, and nobody knows yet whether the first five minutes are frightening, because nobody has played them. The second cannot be fixed by an agent.

---

## 5. Requests and rules forgotten, bent or narrowed

| Rule | What happened | Status |
| --- | --- | --- |
| The demo "shows more of what Tickora really does" | Finding 1 | Proven, bent |
| "Show only what works today" | `README.md:17` | Proven, bent |
| "Record findings where the project tracks that work" (ROADMAP) | Finding 4 | Proven, forgotten |
| HPL3 first; read the Amnesia research before each choice | The research folder is lost; choices were made without it and logged as such | Proven, narrowed |
| "Every renderer change reports its frame time cost" | `notes/creatures.md:141`: lantern beam, glow and creatures "Never measured". No GTX 1080 figure exists | Proven, bent |
| "A version ends in one thing you can see"; three SemVer numbers | Still 0.7.0; no version has closed since | Proven. Tags are Felipe's, so partly blocked on him |
| Every choice made for him is asked afterwards | `story/notes/open-questions.md` holds about 60 questions; `notes/overnight-decisions.md` is 1,169 lines with 14 sections marked "(open, for Felipe)". New work is stacked on unanswered ones (the 7.x object questions underlie base steps 10-17) | Proven count; opinion that the queue now outruns him |
| From 0.16.0 each feature brings a sample room that is its test | Saving merged without one on merge; base adds `small_room` | Proven, late |
| Done means passed on Windows and Linux | The code to be published lacks its final Windows run and both release runs. Correctly held back, not published | Proven, respected but open |
| PRD in step with his rules | `PRD.md:115` says learn from Frictional's architecture only, CLAUDE.md says port its code directly; `PRD.md:117,139` contain wording his global rules forbid in documents | Proven, stale text |
| No comments in code | 0 comment lines in Rust and WGSL; the 4 in `tools/decompile-all/decompile_all.py:1-4` are the script's dependency block | Proven, kept |
| Felipe approves each dependency first (`PRD.md:80`) | Could not judge from the repository | Not judged |
| Subagents on Opus 5.6 only | Could not judge from the repository | Not judged |

---

## 6. Work that serves neither goal - Opinion, on proven counts

- **Mine-only content:** 227 commits. It makes the demo richer but teaches the engine nothing reusable, and it delays the release.
- **Notes and documents:** 366 of 1,023 commits since 22 December are `docs`, 104 of them `docs(notes)`. Run-state bookkeeping is a cost of the agent workflow; a third of all commits is high.
- **The editor terminal's edge cases:** 24 commits on terminal, vim and resize behaviour. The terminal is on the 1.0 page; chasing vim's size after a resize is not.
- **Solver breadth:** 66,407 lines, of which the games use a capsule, static meshes and door boxes. Height fields, the full joint set and convex manifolds have no user. Steps 19-21 are still planned before anything grabs or throws.
- **Tools made and then removed:** pickaxe and thrown coal were built, bot-tested and taken out.
- **Brand kit:** about 20 commits on a logo, press folder and thumbnails for a release that has not happened.

---

## 7. The next five things, in order

1. **Felipe plays the mine once in its window, with headphones, then the final checks run and 0.10.0 goes out.** Why: it is the only step that feeds the stars goal, it is blocked only on him, and his verdict on the first five minutes decides whether more mine content is worth anything. Fix `README.md:17` and the `.mcp.json` connection first, because they are the first two things a visitor tries.
2. **Bring `ROADMAP.md` back to the truth and make it one order.** Why: every later decision, this audit included, is read against it, and today it misstates at least seven steps. It is an hour of work.
3. **Finish objects step 18 on base: draw and hear doors, keys, notes and creatures, then merge.** Why: it is the single change that lets the editor make a game instead of furnishing a room, and it moves the newcomer's sticking point.
4. **Felipe chooses the game and decides whether it is built from level files in the editor.** Why: until then the 5 USD half of 1.0 has no owner, and the mine keeps growing as one-off Rust. Recommended: build the chosen game in the editor on physics and objects, and keep today's mine as the free demo. This includes his reserved decision on moving the mine to physics.
5. **Level changes that remember, with inventory and notes shown on screen (ROADMAP 0.19.0), before any more object kinds.** Why: a two-hour game is many levels, and every kind built first has to be redone for it. Then get one GTX 1080 measurement before the renderer work of 0.17.0 starts, so PBR and anti-aliasing are costed against a real number.

---

## What I could not judge without running it

- Whether any test passes today. I read stored logs only: merge Linux debug 2,393 passed; base Linux 616 passed on steps 16-17; merge final Windows not run.
- Frame time, and anything about a GTX 1080.
- How the mine, the starter or the editor look, sound and feel, and whether the mine is frightening.
- Whether the editor is "as comfortable by hand as UE4".
- Why the MCP server does not connect.
- Whether a real controller works, and whether a packaged zip starts on a clean machine.
- The exact count of MCP tools.

## Earlier audits

I read `docs/research/engine-verdict.md` only after forming the view above. Its count was 1/24/52 of 77 on an older commit. Since then saving, placed-mesh collision, skeleton loading, own files, controllers and the object rules were built, which accounts for the move to 6 done. Its main sentence, "a framework for programmers with one demo and the start of a level editor", still holds for merge.
