# Joining the branches

`overnight/joined` holds the pieces that were written side by side, each as one merge commit on top of `overnight/merge`. **It is built and passes every test on Windows and Linux; see "State and next step".** What follows was written before the first build. It was joined by reading; the only programs run were git and `rustfmt --check`, which parses every source file of every crate and found no fault of syntax or format.

The pieces' own branches are unchanged. Each is still built alone first, in the order of `notes/task-board.md`. This page is for the build of the joined branch after that.

## What is joined

| Order | Piece | Head | Text conflicts | Commit |
| --- | --- | --- | --- | --- |
| 1 | Placed objects, `objects` | db79476 | 8 files | ab35abf |
| 2 | Renderer detail, `detail` | aa8e41d | the decisions log | 23640ee |
| 3 | Real surfaces, `surfaces` | fee0e05, then 95d9751 | its design page, the log | 1cc0f0f, 03b1dd4 |
| 4 | Creatures, `monsters` | 916ce28 | the log | a9d0c4a |
| 5 | Scanned models and tools, `models` | 4e2317e | the log | ec79802 |
| 6 | Editor views with culling, `views-detail` | 3819c99 | `renderer.rs`, the log | 0fa38b6 |
| 7 | Levels, items, meters, `levels` | 4d1ad83 | `remembering.md`, the log | 49adf2e |
| 8 | Live editing, `live` | 57b5307 | editor `app.rs`, `lib.rs`, project `lib.rs`, the log | d54ccdf |

- **`views` (8f02337) has no commit of its own.** `views-detail` holds all of it and already settles it against the detail, so merging `views` first would have meant settling the same lines twice.
- **Why this order.** What others stand on goes first: `objects` is inside `levels` and `live`, `detail` inside `surfaces` and `views-detail`. The renderer is finished (2, 3) before anything that draws with it (4, 6). `live` is last because it touches the editor files that the views changed.

## Conflicts of meaning, worst first

1. **A match that no longer covers every case.** The surfaces add the effect `Effect::SmoothEdges` (`crates/tickora-render/src/renderer/timer.rs:13`). The views list every effect by name in `effect_name` (`crates/tickora-editor/src/shades.rs`), written before that effect existed. Git merged both without a word and the editor would not compile. Settled in the views merge: the legend calls it "Smooth edges", the name of the switch in the mine.
2. **The light-only view against the new light.** That view emptied `scene.materials` (`shades.rs`, `painted`). With real surfaces every surface fell back to the old light, so the view showed a light the lit view does not use. Settled in 1cd70ec: each material keeps which light it takes (`Material::shading`) and loses colour, pictures, glow and holes. A test is added. The triangle and culling views go through the same function; they are unlit, so nothing changes for them by reading. Logged as an open choice.
3. **An agent that removes the open level.** `serve_link` (`crates/tickora-editor/src/linked.rs`) lets the link move the editor to another level when the open one is gone. Undo by hand calls `change_level_from` for that (`orders.rs`, `go_in_history`); the link did not. On `live` alone the selection of the lost level stays; joined with the views, the remembered view of that level is not kept either. Settled in 211398e: the link calls `change_level_from` too.
4. **Two things called `Detailed`.** `tickora_render::Detailed` (`src/detail.rs`) makes simpler meshes of a still mesh and picks one by its error in pixels. `Detailed` in `crates/tickora-mine/src/creature.rs` holds a near and a far skinned mesh made by hand and picks by a fixed distance (8 m for the Stooper). Both are kept: the renderer's cannot serve a mesh with bones, as `docs/design/detailed-creatures.md` explains, and no file uses both names. Not renamed, to keep the join small; a rename of the mine's type is a mend for after the first build.
5. **The record of a placement.** The detail page said 96 bytes; with the surfaces it is 144 (`PLACED_BYTES`, `renderer/packed.rs:10`), 13 vertex attributes of 16 allowed. The surfaces were written on top of the detail, so the code agrees with itself; only `docs/design/detail.md` was wrong and is corrected. The views draw their own passes from `Scene3::triangles()` and `lines()` (`renderer/inspect.rs`) and do not read the record.
6. **One rule for what is skipped.** The culling view and the renderer both ask `Sight::of` (`renderer/sight.rs`), a change that `views-detail` made. One implementation; nothing to settle.
7. **Triangle limits.** The mine's tests allow 25,000 triangles, and 25,000 plus 50,000 with a creature (`look/mod.rs`, `stays_cheap`, from `monsters`). Step 6 of the detail page plans to replace 25,000 once speed is measured. Whoever does that step must keep the creature's share.

Looked for and not found: two branches setting the same default setting; two branches moving the same state hash. Only `objects` changes hashed play code (`tickora-play`: `stalker.rs`, `nav.rs`, used by `tickora-objects` only); `levels` only adds to the store in `tickora-core`; the creatures change looks, not rules.

## Faults that belong to one branch

Mended here, to be taken back to the branch:

| Branch | Where | Fault |
| --- | --- | --- |
| `objects` | `crates/tickora-script/src/check.rs:821` | It still zipped `check.callers`, which `overnight/merge` renamed to `runs` (d458198). The branch is 94 commits behind and does not have that mend; its own build passes, the join would not |
| `objects` | `templates/starter/src/level.rs:490`, `:510` | It read kinds with `project_kinds`; the mend 232ca44 on `overnight/merge` uses `level_kinds`, so that a kind file that no longer fits is a warning. Joined: `level_kinds` for kinds, `scripts_for` for scripts |
| `views-detail` | `crates/tickora-render/src/renderer.rs:10` | Nothing to mend on the branch. Joined with the surfaces, `NEAR_PLANE` must stay out of the import and `Post` in it; a wrong pick here is an unused import, which clippy refuses |
| `live` | `crates/tickora-editor/src/linked.rs`, `serve_link` | Point 3 above: the selection of a level the agent removed stays |
| `surfaces`, `detail`, `monsters`, `views`, `levels` | `CHANGELOG.md` | None of them wrote an entry. Written on the joined branch, under Unreleased |
| `monsters` | `crates/tickora-mine/src/creature.rs`, `appear` | A new posed mesh of up to 50,000 triangles is made every frame (`Arc::new(skin.posed(..))`), where it was under 6,000. By reading it is sent again each frame through the moving stream. Not mended; measure it with `creature_cost` |

## Build order for the joined branch

One step at a time, `-j 2`, own target folder, never while Felipe plays. Lower crates first, so that an error names the piece that caused it.

| Step | Command | What can break | Look at |
| --- | --- | --- | --- |
| 0 | `cargo fmt --check`, then `cargo metadata --locked` | `Cargo.lock`: `meshopt-pure` 1.3.0 and `tickora-link` were written by hand. Names and versions agree with every manifest, checked by script; the checksum of `meshopt-pure` cannot be checked without the network | If `--locked` refuses, run `cargo check -p tickora-render` once without it and commit the lock |
| 1 | `cargo test -p tickora-core -p tickora-project -p tickora-script` | The three merged files of `tickora-project` (`folder.rs`, `lib.rs`, `tests/scripts.rs`); the script check | `check.rs:820`; the exports in `tickora-project/src/lib.rs:28` |
| 2 | `cargo test -p tickora-play -p tickora-objects -p tickora-link` | Pinned hashes of `tickora-objects` | They must equal the ones `objects` got alone. If not, `levels` (`away.rs`, `following.rs`, `pack.rs`, `meter.rs`) is the only other change there |
| 3 | `cargo test -p tickora-render` | Everything of detail, surfaces and the views' inspector at once. Goldens | Build the branches alone first: `detail` must leave every golden unchanged, which proves that instancing is neutral. Then a failing picture here is the surfaces or the join. Tests that count textures (`cached_textures`) count pictures since 95d9751 |
| 4 | `cargo test -p tickora-assets -p tickora-physics -p tickora-collision -p tickora-level` | The picture cache of the loader; outlines for the views | `tickora-assets/src/set.rs`, `pictures_read` |
| 5 | `cargo test -p tickora-mine` | The creatures on the new renderer. `tests/drawing.rs` is where detail, surfaces and creatures meet: nothing may be uploaded or allocated after a preload, and `creature::stock` now preloads a near and a far mesh | If it uploads: `shelf.rs` and `stock`. If pictures differ between a kept and a fresh renderer: kept shadow maps of the detail |
| 6 | `cargo test -p tickora-app -p tickora-mcp -p tickora-mine-mcp` | `measure.rs` prints every effect; the agent's tools through the link | `tickora-mcp/tests/linked.rs` |
| 7 | `cargo test -p tickora-editor` | `app.rs` holds views and link together; `shades.rs`, `linked.rs` were changed here | The two mends above; `tests/views.rs`, `tests/linked.rs` |
| 8 | `cargo test -p coal-mine -p rooms -p starter-game` | Settings file of the mine (two new switches); the starter's level and saving | `templates/starter/src/level.rs:484` to `:520` |
| 9 | `cargo clippy --workspace --all-targets -- -D warnings` | Unused imports left by the join | |
| 10 | Goldens and pictures, then Linux, then release | Three pieces change pictures: surfaces (only with the switch on, by its page), creatures (beyond 8 m, and after the bakes), and the detail (must not) | Compare with the switch "Real surfaces" off first |
| 11 | Python: `tests/tools` | Tools of `models` and `monsters` | The material file written by `tools/surface_bake/material_file.py` uses only members that `crates/tickora-render/src/surface.rs` knows, format and version equal, by reading |

## Read as someone who plays

- The mine with real surfaces off should look as before; that is the first picture to compare.
- A creature changes mesh at a fixed distance with no fade. In the dark of the mine it may not show; look for a pop at 8 m with the lamp on it.
- In the editor, the light-only view of a level with metal now shows the new light on grey. Cut-out leaves are whole in that view.
- When an agent deletes the level that is open, the editor should land on another level with nothing selected and say what the agent did.
- After a reload of assets in the editor every picture is sent to the card once more, because a reload makes new pictures. Not measured.

## The renderer read as compiler and graphics driver

Read without building: every file of `tickora-render/src`, its tests `materials.rs` and `inspect.rs`, the loader in `tickora-assets/src/set.rs`, the creatures of `tickora-mine`, the graphics settings of `coal-mine`, and `shades.rs`, `canvas.rs` and `picture.rs` of the editor. No fault was found, so nothing was mended. The faults named above for `objects`, `views-detail` and `live` are right on this branch.

Proved by reading, with the source:

- The assembled shaders (mesh, mesh with openness, shadow, surfaces for the contact shadows, grading, smooth edges) define each name once, close every brace and use no reserved word of naga 30.0.1 as a name.
- Within `Limits::downlevel_defaults` of `wgpu-types` 30.0.1: 13 vertex attributes of 16, 4 vertex buffers of 8, records of 144 and 112 bytes of 2,048, 9 values between the stages of 15, 7 sampled textures of 16.
- The bytes of a placement and of a material follow the order of the attributes; bind groups follow their layouts; every struct literal of a type that grew has its new fields, tests and examples too.
- Calls into `gltf` 1.4.1 exist as written. Every embedded file exists.

Not proved, with the first place to look:

| What | Why not | If it fails |
| --- | --- | --- |
| `meshopt-pure` 1.3.0: its checksum in `Cargo.lock`, that its library is called `meshoptimizer`, and the fifteen arguments and the result of `simplify_with_attributes` | The crate is not in the registry of this computer and nothing was downloaded | Step 0 refuses: remove the `checksum` line of `meshopt-pure` from `Cargo.lock` and run `cargo metadata` once. Step 3 refuses in `crates/tickora-render/src/detail.rs:1` or at the call: open the crate's `lib.rs` in `~/.cargo/registry/src` |
| Types the compiler infers in long chains, and clippy's opinion of them | Read by eye only | The first error names the line; the newest code is `renderer/geometry.rs`, `renderer/inspect.rs`, `creature/room.rs` |
| The numbers the tests expect (`tests/materials.rs`, the Mare and the walls, the far mesh) | Need a run | A failing number is not a broken build: read the test's message first |
| Goldens | Positions go to the card as `f32` in the mesh's own space now | Compare with real surfaces and smooth edges off; a difference of one step in a few pixels is rounding |
| What a real driver refuses beyond wgpu's checks | No card was asked | `TICKORA_ADAPTER` chooses the card; try WARP first, then the NVIDIA card |
| Whether the lamp rows of `tests/views.rs` lie inside the Details panel, and which pixels its marks and views change | Sizes were added up by hand; the picture needs a card | Step 7: make `TALL` in `tests/views.rs` larger, or the share in `SHARE_ABOVE` smaller |

Posing a creature each frame, and what `docs/design/frame-time.md` says of it, is in `docs/design/detailed-creatures.md`, "Posing each frame". The same page's other claim is right by reading: `preload` paints once, a mesh reaches lasting memory two pictures later, so a mesh first seen in play is packed once and sent twice in that picture (`home`, then `settle`, in `renderer/geometry.rs`). Three paints in `preload` in place of one would settle all of them.

## The rest of the editor and the measuring code read as compiler

Read without building: `marks.rs`, `remembered.rs`, `several.rs`, `app.rs`, `acts.rs` and `tests/views.rs` of the editor, `detail_cost.rs`, `frame_cost.rs` and `import.rs` of the renderer, `measure.rs` of `tickora-app`. Mended on this branch:

| Branch | Where | Fault |
| --- | --- | --- |
| `live` | `tickora-editor/src/app.rs`, `EditorApp::context` | Private to its module, but `linked.rs` reads it: the editor would not compile. To be taken back to `live`, which fails alone in the same way |
| `live` | `tickora-editor/src/open.rs`, `run` | A step over the link that deletes or moves the open level left the editor on a level that is gone, with Undo switched off. The mend of point 3 was reached only by undo and redo. No tool of `tickora-mcp` sends such a step today. A test is added |
| `views` | `tickora-editor/src/remembered.rs` | The warning that `views.json` was not used vanished with the next save, half a second later |
| `views` | `tickora-editor/tests/views.rs`, `two_lamps` | By adding up the rows, Intensity lay below the edge of Details at 1280x960; the window is now 1300 high |

## State and next step

**Built and green.** Run 51923646117 tested 64174724: format, clippy, the Python tools, and every test in debug and release on Windows and Linux, the starter in its editor and a newly made game. No stored picture was recorded again and no hash of a recorded game changed.

What the first build found, beyond compile errors and lints:

| Piece | Fault | Mend |
| --- | --- | --- |
| `detail` | Shadow casters were placed by 32 bit numbers counted from the middle of the level. A wall facing a lamp far from there shaded itself; `lighting/shadow-gobo`, `second-overview` and `specular-spot` lost their lit wall | `caster_bytes` in `renderer/packed.rs` counts from the lamp |
| `live` | On Windows a link that was quiet for two seconds was closed, because the time allowed for the greeting stayed on the copied socket | The waiting time is set on the handle that reads |
| `monsters` | The listening Mare swung her head up to 17 cm into the cliff | Her outline follows her neck as posed (`neck_line` in `creature/mare.rs`). Open for Felipe |
| `views` | Shift+Esc stopped the game when the editor had the keys | Only a plain Esc does |
| `surfaces` | The help of two new settings ran out of the smallest window | Shorter words |
| Terminal, not from a joined piece | A million lines kept the window waiting for over 250 ms | 92bd7564 from main |

Tests changed because a piece changed what they pinned: twenty thousand crates of one mesh are drawn now instead of refused (`tests/select.rs` of the editor; no test of the editor covers the refusal itself any more, one in `renderer/geometry.rs` does); the fog is two lines lower in the settings; checkpoints of a level without letters are objects; the starter has a third level; a click beside the view needs a game that gave the mouse back.

Not done: frame time was not measured, neither for the joined renderer nor for `neck_line`. Nobody has looked at the Mare's feet on the ledge while she listens, or played the joined version.

Next step: take the mends above back to their branches if those go on, and measure `creature_cost` and `detail_cost` when no game runs.

## The second join: the new gallery in one engine

`overnight/joined-2` brings five pieces together on the published engine, in this order: corner colours and walls of layers, stains, the lamps with an edge and true black, the light that falls on a place (`Objects::light_at`), and the roof that stuns the hunter. Each had passed alone; nobody had seen them together. The step is still step 4 of `game-production-steps`, the target picture.

### Where two pieces meet

| Pieces | What was missing | Mended |
| --- | --- | --- |
| Stain that covers, on a wall of layers | The stain knew one bump picture and one roughness for a wall. On a wall of layers it would have taken the bumps of whichever picture the mesh carries, and no roughness | The cut keeps the colour of the wall's corners. A shader of its own mixes the bumps and the roughness of the three layers with the same rule as the wall. It is built when the first such stain is seen, and reads 9 pictures, 13 with those of the frame and occlusion, of the 16 allowed |
| Roughness picture of a stain | It was multiplied over the mix of wall and stain, so it changed the wall's share too | It belongs to the stain alone |
| Stains that darken | Each was grouped by the bump picture of its wall, which it never reads | One group, so fewer draws |
| Lantern of the mine and the dream | Occlusion was switched on in code that both share. The dream was meant to keep its pictures, and three of them became darker by up to 12 of 255 | `occluded` is a number of each lantern; the dream's is off |
| Shadows of bulbs and the check of the monster's picture | The bulb now throws the monster's shadow to the lower edge, and the check took it for feet out of the picture | The check looks for the feet in a picture without shadows. With them the monster fills 5.7% of the picture, without them only 1.8% differs enough to be plain |

A stain that covers a wall of layers hides the darkening painted in the fourth part of the corner colour, as it hides dirt.

### Only the light changed

The eight pictures of the mine changed on both systems. The proof that nothing else did: the joined engine with the light numbers of the published mine (`tickora-mine/src/look` and `objects.rs`), everything else as joined, passes all fourteen stored pictures of the mine and every hash of their scenarios. The pictures of the arena and of the lighting room are equal, byte for byte, to those of the published engine on the software renderer of Linux.

### All together, drawn and timed

`cargo run --release -p tickora-level --example all_together` draws the crushed gallery near, middle and far, with walls of layers and dense walls, stains at every level of detail, a bulb and the open lantern. Its light is read from `specs/mine/look/light.json`.

RTX 3060, 1920x1080, release build, median of 150 in shuffled order, other builds running on the computer:

| | Near, card and processor ms | Middle | Far |
| --- | --- | --- | --- |
| As published: dense walls, old light, no stains | 1.74 and 1.44 | 2.27 and 0.91 | 2.35 and 1.33 |
| New light, dense walls | 2.16 and 2.14 | 2.69 and 1.25 | 2.74 and 1.88 |
| with stains | 2.39 and 2.47 | 2.91 and 1.56 | 2.97 and 2.35 |
| New light, walls of layers | 2.06 and 2.09 | 2.59 and 1.21 | 2.66 and 1.84 |
| **with stains: all together** | **2.42 and 2.37** | **2.79 and 1.43** | **2.86 and 2.23** |
| All together on a GTX 1080, card x 1.43 plus processor x 1.25 | 6.4, was 4.3 | 5.8, was 4.4 | 6.9, was 5.0 |

The last row is a sum. No GTX 1080 has run it, and there is one bulb in this gallery and no creature. "As published" is the published light and walls drawn by the joined engine, not by the published build.

### What is still wrong in the picture

- **A slit between two posts throws a ladder of bright spots** on the wall behind them, seen at the left of the far view. The bulb's shadow map is 256 wide over 135 degrees and a slit of a few centimetres falls between its points. The same on both kinds of wall.
- **A bulb near the eye is a white ball** a quarter of the picture high. Its glass was made four times as bright for the thin light of the first step.
- **A large damp stain on a wall of layers has straight sides** where its shine begins, and reads as tar rather than water.
- Above the edge of the pool the wall is one even dark grey: bounced light, step 6 of `bunker-look-order.md`.
- The end of the example's gallery is a brown square: fog over nothing. It is not in the mine.

### Open choices

| Choice | Taken | Other ways | To undo |
| --- | --- | --- | --- |
| Shadow map of the nearest bulb | 256, as The Bunker has it | 512 for the nearest one or two, which should soften the ladder; not tried | One line in `look/mod.rs`, `ceiling_lamps` |
| Brightness of the bulb's glass | As it came, 120 | About 40, with the bloom to match; not drawn | `ceiling_lamps` |
| Does a covering stain keep the painted darkening of the wall | No | Multiply it in, so chalk in a sooty corner is darker | `fs_stain_covers_layers` |
| The checks that only ran for one branch (`layers.yml`, `stains.yml`, `playtests.yml`, `pictures.yml`) | Kept as they came | Delete the first two, which `ci.yml` covers | Delete the files |

### State and next step of the second join

**Green.** Run 51950848079 passed all thirteen jobs on 9fb408fc: format, clippy, the Python tools, every test in debug and release on Windows and Linux, the starter in its editor and a newly made game. The pieces were merged one after another; the layers and the meeting of layers and stains were built and tested here in between, the last three only together, on GitHub.

- **Recorded again:** `walk-0` to `walk-4`, `monster`, `hide-hangs` and `hide-bursts`, on both systems, in one commit of their own (9fb408fc). No other stored picture and no hash changed.
- **Seen in the new pictures:** with the lamp out, the Hide that hangs in `walk-3` can hardly be made out. Whether that is fair is for a player to say.
- **Not done:** nobody has played the joined mine. The mine itself still has neither walls of layers nor stains; only the example draws them. No GTX 1080 has run it. A sharper shadow for the nearest bulb was not drawn.

Next step: draw the ladder of light with a map of 512 for the nearest bulb, and give the bulb's glass a lower number, both in `all_together` first.

## The third join: bounced light, stains by rules, the first fright, a man, the monsters in detail

First `overnight/joined-2` took `origin/main` (5a735c43): the test that plays the mine to its ends while it is drawn, and the window that outlives a refused picture. Then `overnight/joined-3` took five branches, one at a time. The step is step 7, production, for the joining; the picture is still judged as step 4, the target picture.

None of the first four branches stood on the clean history. Each went through `tools/clean_history` first; because the same history gives the same commits, only the new commits of the first three came in: 4, 6 and 13.

| Order | Piece | Text conflicts | What two pieces broke together |
| --- | --- | --- | --- |
| 1 | Bounced light, `look-3` | `bake.rs` | The bake took a surface's colour in two ways. One rule now: picture, times the colour of the piece, times the colour of its material, times the paint of its corners; walls of layers mix their three materials. The test of the light's numbers still asked for the ambient of before the bake |
| 2 | Stains by rules, `stains-2` | the example `stains`, its rules, a test | The rules know shale and coal by name, and a wall of layers has one name for both. `all_together` lets each rule for shale lie on layers too; the rules file is left as its author made it. The nails, lamp, rails and way that rules ask for are in `examples/stains/places.rs`, used by both examples |
| 3 | The first fright, `mine-scares` | `game.rs`, stored pictures | The look of the mine draws what crosses the crossing by itself (`creature::passing::join` in `staged_supplied`), so the tool server no longer adds it. The game takes it out and puts it back between two ticks, as it does with the other creatures |
| 0 | `origin/main` | `ci.yml`, `CHANGELOG.md`, `window.rs` | Test meshes without the colour of corners |
| 4 | The miner, `miner-body` | None | Nothing: he is in no level |
| 5 | The three monsters in detail, `new-monsters` | `CHANGELOG.md`, a test | Their stored pictures, see below. Two Python tools were both called `surface`; the one that looks at skin is `skin_surface` now |

The mouth of the detailed Hide read as a dull ring. Its wet parts now shine about twice as much (`hide_wet` in `look/real.rs` and `creature/hide.rs`): gums and the roots of the teeth glisten. The points of the teeth share the material of the gums; light of their own needs a material of their own in `tools/creatures/hide.py` and a new build.

A fault found on the way: two plays begun in the editor in the same second could ask for the same folder, and one failed. The second now takes the next number.

### Five things seen in the pictures

| Seen | Mended | How |
| --- | --- | --- |
| A near bulb is a huge white ball | Yes | `glass_share`: nearer than 6 m the glass dims with the square of the distance, so it gives the picture as much light from near as from there. The glass and its cap can be seen |
| The far end is a grey-brown square, lighter than the black it was | Yes | The fog had a colour of its own and gave light where no lamp burns. It is black now: distance only takes light away |
| A slit between posts throws a ladder of bright spots | Mostly | The nearest bulb has a shadow map of 1024, the second 512, the others 256. At 512 the ladder is weaker, at 1024 it is a line with a faint ripple |
| Damp ends in straight edges and reads as tar | Yes, by the join | The new sheets of `stains-2` have torn edges and bumps |
| With the lamp out the Hide is barely seen | Not changed | A darker and a brighter variant are drawn side by side, see the choice below |

New in the same pictures and not mended: pale runs of lime on the left of the near view stand in the lantern like stripes of paint.

The sheets are in `work/mine-look/joined-3`, outside git: `all_together.jpg` (second join, third join, mended), `ladder_256_512_1024.jpg`, `hide_in_the_dark.png`, `mine_old_new_linux.jpg`.

### Time

RTX 3060, 1920x1080, release build. **The computer was not quiet:** other builds ran the whole time, so the two versions were run in turn three times. The card's times agree to 0.02 ms; the processor's do not (up to twice), and a quiet computer should give less. Median of three, all together, milliseconds:

| | Near, card and processor | Middle | Far |
| --- | --- | --- | --- |
| Second join | 2.38 and 1.21 | 2.74 and 1.65 | 2.85 and 1.95 |
| Third join | 2.56 and 1.82 | 2.93 and 1.95 | 3.00 and 2.21 |
| Third join on a GTX 1080, card x 1.43 plus processor x 1.25 | 5.9, was 4.9 | 6.6, was 6.0 | 7.1, was 6.5 |

The slowest single run of the far view gives 7.6 ms by the same sum, which is 131 pictures a second. The dearest monster at 2 m adds 4.1 ms by the sum in [detailed-creatures.md](detailed-creatures.md): 11.7 ms, 85 a second. No GTX 1080 has run it. What the third join adds on the card, 0.15 to 0.19 ms, is the finer shadow map and more stains together; they were not timed apart.

The mine itself, `effect_cost`, whole frame of four views with every effect on, three runs: 4.4, 6.4 and 4.7 ms before, 5.3, 5.0 and 5.2 after. It does not part card from processor, and the runs before the detailed monsters were joined; none stands in these views.

### Recorded again

`walk-0` to `walk-4`, `monster`, `hide-hangs` and `hide-bursts`, on both systems, after a look at each. The first fright changed the way of the recorded games, so `walk-1` to `walk-3` and both pictures of the Hide show other places and moments. In `walk-0`, `walk-4` and `monster` the light changed: the brown of the far dark is gone, the shadow under the monster is sharper, the bulb is smaller. With the monsters in detail, `monster`, `hide-hangs`, `hide-bursts`, `dream-mare` and `dream-mare-falls` were recorded once more, each looked at beside the one before: only the monsters differ. All other stored pictures of the arena, the light room and the dream are the same, byte for byte, as those GitHub drew of the second join.

### Open choices of the third join

| Choice | Taken | Other ways | To undo |
| --- | --- | --- | --- |
| How much of the Hide is seen with the lamp out | As it is: at 2 m a dim shape, at 5 m nothing. Recommended for a player to judge: twice the light at the eye | Half: nothing at 2 m either. Twice: its folds can be told at 2 m, still nothing at 5. Four times: plain at 2 m, and the dark is grey | `EYE_INTENSITY` in `look/mod.rs`, 0.15. `mine_shot --eye-light 2 --hide` draws it |
| Colour of the fog underground | Black | The warm hue of The Bunker only near lit bulbs, as boxes of fog at lamps, step 7 of `bunker-look-order.md` (recommended next); the hue everywhere, as before | `FOG` in `look/mod.rs` and `light.json` |
| Where the glass of a bulb begins to dim | At 6 m, down to a twenty-fifth | Another distance; a glow drawn as a picture at the lamp, as The Bunker does, step 7 | `GLASS_FULL_FROM_CM`, `GLASS_LEAST` in `tickora-render/src/light.rs` |
| Shadow maps of the bulbs | 1024, 512, then 256 | 256 for all, as The Bunker has for most lamps: the ladder comes back. 512 for the first two: weaker ladder, cheaper | `LAMP_SHADOW_SIDES` in `look/mod.rs` |
| Rules for shale on a wall of layers | Every rule for shale also takes the wall of layers, coal and pale rock alike | A rules file of its own for walls of layers, or rules that read the painted layer | `on_layers_too` in `all_together` |
| The first fright in the look of the mine | Drawn in `staged_supplied`, so every tool shows it | Only the game adds it | One line in `look/mod.rs` |

The choices each branch brought stay with the branch and are kept outside git, in `work/night-builds/decisions`.

### State and next step of the third join

**Green.** Run 51966070225 passed all thirteen jobs on b6d07b56; what follows it on the branch is text. Nobody has played the joined mine with sound, and nobody but its makers has been frightened by it. The mine still has neither walls of layers nor stains; only the example draws them.

Next step: fog and glow at the lamps themselves, step 7 of [bunker-look-order.md](bunker-look-order.md), so that the air under a bulb is seen again now that the dark is black.
