# Scanned models in the mine

A plan for replacing the mine's simple shapes with free scans. Nothing here is in the game yet. The scripts for larger pictures and for the first pieces are written and their tests pass. The five pieces that are not walls were made once, into a scratch folder, and only measured: nobody has looked at them. The walls were built in memory from the real height pictures and only measured; their colour pictures have not been made, and nobody has seen them. The 24 larger surfaces have not been made.

Decided by Felipe: pictures of 2048 pixels for walls and floor, 1024 for the rest; scans first for rock, wood, metal, floors and props; our own models only for special things (creatures, lantern, lift). The detail in view rises to about a million triangles.

## Short answer

- Of 183 models, 108 have a match: 38 become a scanned rock or ground surface, 55 take a scanned or finely made model, and 15 keep their shape and get a scanned skin at full size. The other 75 stay ours.
- Triangles are only half of the low-poly look. Nearly all pictures in the mine are 128 or 256 pixels wide, cut to between 48 and 128 colours where the yard's list says so. Rock has 128 pixels over 2 m, which is 0.6 pixels per centimetre. A 2048 pixel scan over 3 m has 6.8, ten times as many.
- No free scan of a mine tunnel was found. The walls come from scanned rock surfaces that already repeat and carry a height picture. Our tool turns that height into real shape.
- No match was found for coal carts, rails, the winch, the stove, the lamp hooks, the window, the stretcher and the bell.
- "Scan" is not true of everything on Poly Haven. The rocks and surfaces look photographed; the lantern, the can, the pipes and the table look modelled by hand. The site's list does not say which is which.

## What was downloaded

All fifteen are in `work/models-in`, which git ignores, about 145 MB. The files of the ten models match the MD5 the site gives. The five surfaces were not compared with it; their SHA-256 is in `surfaces.json`. Poly Haven states: "Our assets are all licensed as CC0". Triangles and sizes below were read from the files.

| Model | Triangles in the file | On the page | Size, cm | Pictures | Author | For |
| --- | ---: | ---: | --- | --- | --- | --- |
| [modular_wooden_pier](https://polyhaven.com/a/modular_wooden_pier) | 84,780 in 7 parts | 84,780 | whole pier 310 x 1903 x 752 | 2k | Rico Cilliers | Posts, caps, props, planks |
| [rock_face_01](https://polyhaven.com/a/rock_face_01) | 20,174 | 20,174 | 495 x 383 x 356 | 2k | Dario Barresi | Broken-out wall places, cliffs |
| [rock_face_02](https://polyhaven.com/a/rock_face_02) | 29,566 | 29,566 | 271 x 213 x 247 | 2k | Dario Barresi, Rico Cilliers | The same |
| [boulder_01](https://polyhaven.com/a/boulder_01) | 66,122 | 123,976 | 127 x 183 x 100 | 2k | Rico Cilliers | Rubble, roof falls |
| [namaqualand_boulder_03](https://polyhaven.com/a/namaqualand_boulder_03) | 64,826 | 121,546 | 241 x 307 x 147 | 2k | Dario Barresi, Jenelle van Heerden | Roof falls |
| [modular_industrial_pipes_01](https://polyhaven.com/a/modular_industrial_pipes_01) | 12,340 in 8 parts | 12,340 | 140 x 31 x 196 | 2k | Jorge Camacho | Drain pipes |
| [Lantern_01](https://polyhaven.com/a/Lantern_01) | 33,902, of which glass 3,072 | 33,902 | 12 x 10 x 29 | 1k | Rajil Jose Macatangay | The 19 lanterns on the rack |
| [rusted_spade_01](https://polyhaven.com/a/rusted_spade_01) | 11,436 | 11,436 | 17 x 5 x 110 | 2k | Blemonade | Shovels |
| [metal_jerrycan](https://polyhaven.com/a/metal_jerrycan) | 20,022 | 20,022 | 35 x 17 x 46 | 1k | Sean Buckley | Fuel can |
| [WoodenTable_01](https://polyhaven.com/a/WoodenTable_01) | 952 | 952 | 180 x 66 x 55 | 1k | Ethan Place | Too low for the clerk's table; a bench for the lamp room |

| Surface | Side of the photographed square, cm | Pictures | For |
| --- | ---: | --- | --- |
| [dark_rock](https://polyhaven.com/a/dark_rock) | 242 | 2k, with height | Coal walls |
| [dark_rock_02](https://polyhaven.com/a/dark_rock_02) | 200 | 2k, with height | Bedded shale: the roof and the upper wall |
| [rocky_trail](https://polyhaven.com/a/rocky_trail) | 200 | 2k, with height | Floor |
| [wood_trunk_wall](https://polyhaven.com/a/wood_trunk_wall) | 125 | 2k, with height | Walls of close logs, for barricades |
| [rough_wood](https://polyhaven.com/a/rough_wood) | 50 | 2k, with height | Already the source of our timber; now at full size |

Where file and page differ:

- The glTF of the two boulders holds about half the triangles the page names. The site marks both as having several levels, but its file list names no level and the glTF holds only one.
- The page gives larger outer sizes for the two rock faces (711 x 562 x 498 and 487 x 347 x 473). The sizes above come from the corners in the file.
- Each of the ten files holds one level of detail. The levels for near and far are ours to make.

The pier's loose parts fit us almost as they are: three poles 333 to 384 cm long and 18, 25 and 27 cm thick, about 800 triangles each, and ten planks 224 to 250 cm long, 15 to 26 cm wide, about 550 triangles each. Our posts are 2 m high and 20 to 24 cm thick.

## Other sources

| Source | Result |
| --- | --- |
| [ambientCG](https://ambientcg.com) | CC0. Its 34 models are food, one stump and one stick: nothing for the mine. It has many scanned rock, gravel and plank surfaces, a second choice for variety |
| [ShareTextures](https://www.sharetextures.com/p/license) | Has a scanned log and stones. Its page says "No automated downloads" and "No asset redistribution on other websites, in plugins, or as part of collections without our written permission". Not used |
| [Smithsonian 3D](https://3d.si.edu) | The search of its file list gave no mining object |
| OpenGameArt | A search named two CC0 mine packs with carts and tracks: [Mine Object collection](https://opengameart.org/content/mine-object-collection) and [Free mine assets pack](https://opengameart.org/content/free-mine-assets-pack). The site refuses automated reading (403), so neither terms, triangles nor look were checked. Only a person can look |
| [3D Static Minecart](https://kiokurashi.itch.io/3d-static-minecart) | CC0 by its page, but made low-poly on purpose |
| CGTrader, Fab | Mine tunnels exist there, for money or behind a login |

## Order of the swap

By how much of the picture a piece fills, judged from where the code puts it; no picture was measured. The mine has 166 underground tiles, 301 wall faces and about 300 timber sets.

| Step | Piece | From | Why here |
| --- | --- | --- | --- |
| 1 | Pictures at 1024 or 2048 pixels on the shapes we have | the scans we already use, at full size | No new shape and no new triangles; shows at once in every view |
| 2 | Walls, alcoves, coal face | `dark_rock`, `dark_rock_02` | On both sides of every view |
| 3 | Roof and its steps | `dark_rock_02` | Near the head, in every view |
| 4 | Floor and banks | `rocky_trail` | In every view, and lit by the lantern |
| 5 | Timber sets, props, braces, planks | the pier: poles for posts and caps, since its planks are only 5 cm thick and our caps are 18 | About three to a tile, in front of the wall |
| 6 | Rubble, roof falls, weak roof | the boulders | The player looks closely at them |
| 7 | Vault, cutting, shed, yard ground | brick, planks, `rocky_trail` | The first minutes, and the store pictures |
| 8 | Lanterns, pipes, shovel, can, bulb, table | the props | Small, but seen close |
| 9 | The dream: cliffs, pillars, giant gallery, stalls | rock faces, the pier | Last, because it draws on 2, 3 and 5 |
| 10 | Our own: carts, rails, winch, stove, generator | made again in more detail | No scan exists |

## What Amnesia does

Twelve searches, and three pages opened: static objects, level design and the PlayStation Blog. The rest is what the search results quoted. How Frictional makes its rock was not found: no source says whether it is sculpted, photographed or both. What was found:

| Found | Source | What it means here |
| --- | --- | --- |
| Static pieces that stand near each other, such as walls of one type, "should all share the same material". Pieces with the same material are joined into one mesh when the level loads. A shared picture may be up to 4096 pixels | [HPL3, static objects](https://oldwiki.frictionalgames.com/hpl3/engine/static_objects) | All walls share two rocks and four materials. One material for all would need one picture with the layers in it, and then another picture for every kind of wall |
| Walls come in fixed sizes that snap together; 4 by 4 is the most common in The Dark Descent | [HPL2, tutorial 5](https://oldwiki.frictionalgames.com/hpl2/tutorials/level_editor/tutorial_5), read through a search | The same idea as our 3 m tiles |
| Repeated pieces are turned and scaled, and faint dirt decals break up a repeating picture | [HPL2, level design](https://wiki.frictionalgames.com/page/HPL2/Tutorials/Level_Design) | The rock inside our walls is turned and mirrored too. Decals over the shared wall, once 0.17.0 has them |
| Height pictures give depth without triangles | [HPL3, materials](https://oldwiki.frictionalgames.com/hpl3/engine/materials), read through a search | We make real shape instead, as Felipe asked for more triangles |
| SOMA's terrain was to use tessellation with height, but there was no time to make the pictures for it | [DSOGaming, interview](https://www.dsogaming.com/interviews/frictional-games-tech-interview-cpu-multi-threading-chromatic-aberration-hpl-engine-tech-details/), read through a search | Height pressed into shape is a way Frictional had planned too |
| The caves of Rebirth have their own pieces: "Most of the assets for the caves really only work within those caves" | [PlayStation Blog](https://blog.playstation.com/2020/10/09/creating-the-world-of-amnesia-rebirth/) | A set made only for the mine is normal |

## How a scan becomes a tile

What must stay true comes from the tests in `crates/tickora-mine/src/look/gallery.rs`:

- A tile is 300 cm and walking is decided by the grid, not by the mesh. The scan never touches the simulation.
- No wall comes further into the tunnel than 10.1 cm, and all walls have the same edge, so any wall can stand beside any other.
- Posts stay outside 115 cm from the middle, or above 192.9 cm. The sagging roof stays above 194.9 cm.

### How others join and vary such pieces

Read for this: the guides below and about ten searches. No official Unreal guide on rock kits was found, only its page on snapping, and no source from Frictional on seams between rock walls.

| Found | Source | What it means here |
| --- | --- | --- |
| Terrain tiles that snap in any order have "identical edge vertex position and normals" | [A pack of 42 cliff tiles](https://assetsale.herokuapp.com/cn/contents/157580) | **Taken.** All our walls share position, normal and picture at the border |
| Unreal users see shading seams between modular pieces and hide them with a trim or a pipe, called a last resort | [Unreal forum](https://forums.unrealengine.com/t/seams-and-weird-shadows-in-modular-meshes/377963), read through a search | Our posts stand 50 cm away, so the joint must hold without cover |
| Skyrim turns kit pieces freely and covers the gaps with an arch. It asks for variants of one footprint, and for kits to be mixed. "Art fatigue sets in where this repetition becomes obvious" | [Burgess and Purkeypile](https://gamedeveloper.com/design/skyrim-s-modular-approach-to-level-design) | Many variants of one footprint. An arch at each joint would fight with the timber sets |
| In one mine the built parts are modules and the coal is "organic and not modular at all", its rocks scaled and moved by hand | [80 Level, Rutkovsky](https://80.lv/articles/environment-design-from-small-to-big/) | By hand only for landmarks; we have about 300 wall faces |
| Several surfaces mixed by a mask, decals, props, flipped UVs | [80 Level](https://80.lv/articles/breaking-down-repetition-in-epic-3d-spaces/) | Flipping is taken; decals and props are later passes |
| Two pieces of one picture are joined along the crooked path where they differ least | [Efros and Freeman, image quilting](https://people.csail.mit.edu/billf/papers/efrosFreeman.pdf) | **Taken** for the change from the shared border to a wall's own rock |

| Way to unlike walls | For | Against |
| --- | --- | --- |
| Mirror the second and fourth of five walls | One line of code | The same stones still come back every few metres; two mirrored halves meet like a butterfly at the joint; the slope must be flat there, which draws the line again |
| A picture set for each wall or kind of wall | Free choice | 67 MB plain on the card for each set |
| **Two rocks as pictures, a different part of each on every wall** | Twelve unlike walls of every kind from the same two sets | Up to four materials to draw for a wall instead of one, as today's walls have; the borders between layers follow triangle edges and are not soft |

### The walls

`tools/scan_import/walls.py` makes them, from the list in `specs/mine/scans.json`:

1. **Two pictures for all walls,** `wall_coal` from `dark_rock` and `wall_shale` from `dark_rock_02`, each laid on 3 m. The pale and ochre bands are the shale picture with a tint. The roof can use `wall_shale` too, so the list still has 40 sets.
2. **The kinds are numbers.** How high the coal, the pale and the ochre band reach makes `coal_two_sides`, `coal_under_shale`, `coal_glitter` and `shale_low` of the look plan. Only the 124 cm of the first come from today's walls; the others are proposals.
3. **Twelve walls of each kind.** Each takes one of three strips of each rock, upright or upside down, mirrored or not. No two take the same strip the same way round, and coal and shale are paired differently each time. Each adds its own broad swelling of up to 2 cm.
4. **Every border is the same.** From the border to a crooked cut 9 to 22 cm away (18 and 38 cm on the two coarser levels), all walls show the same piece of rock, which simply runs on from one wall into the next. The tool looks for the place in each picture that is most level from floor to roof and still steep to both sides. What is left of its unevenness is taken off over 40 cm, so the border itself lies on the wall's plane: corners close, and walls of any kind and any level of detail meet without a gap.
5. **The cut** follows the path where both rocks have nearly the same height, preferably low, and is pressed in by 0.6 cm like a crack. The colour changes there from one triangle to the next.
6. **Height becomes shape,** from about 7 cm behind the wall's plane to 8 cm in front of it, never more than 10. It is not pressed behind the plane at the floor and the roof, where a gap would open. What became shape leaves the bump picture, or the light would count it twice.
7. **Three levels on even grids.** No reducing program is needed for walls.
8. **Break the repetition further** with `rock_face_01` and `rock_face_02`, let into the rock behind the wall, in alcoves and dead ends only.

### Measured

`tools/scan_import/wall_check.py` measures the real height pictures and writes nothing. Near level, 8,120 triangles, `coal_two_sides`:

| | Five walls before | Twelve now |
| --- | ---: | ---: |
| Step in height, and in the normal, between any two at the joint | 0 and 0 | 0 and 0 |
| Slope in the outer 10 cm, against the middle | 0.09 against 0.17 | 0.23 against 0.19 |
| Change of slope at the joint, against that between neighbouring columns inside | 0.08 against 0.16 | 0.19 against 0.19 |
| Likeness in depth at the same places: usual pair, most alike pair | 0.75, 0.95 | 0.09, 0.33 |
| Pieces of 86 cm whose shape is found again in another wall, the same way up | 92% | 3% |

- Two unrelated rocks give 5 percent in the last row, so 3 percent is chance. The other kinds have 3 to 7 percent, `shale_low` 19: its shale is 210 cm high, and the picture holds only 300.
- The coarser levels change slope less at the joint than inside, 0.04 to 0.09 against 0.08 to 0.15.
- No wall that was tried has an open edge inside its outline or a triangle that faces the rock.

**What it does not do.** One picture is 9 square metres, and 30 m of gallery show 150. Every stone is therefore seen again; what is gone is the same stone the same way up in the same company. The order in the wall set brings a piece back after 36 m on the same side, which is the end of sight, and after 18 m on the opposite wall. The strip of 9 to 22 cm on each side of every joint is the same everywhere. More would need another picture, decals or things in front.

### The wall set

The build writes `walls/<kind>.json` beside the meshes: the names of the pieces at each level, the order they are placed in, and `texture_step`, which is 0. The mine moves the picture of each wall sideways when it loads (`WALL_TEXTURE_STEP`, 0.37, in `look/gallery.rs`). For these walls it must take the number from the set, or the picture slides off its stones. **Nothing the game loads today changes, and it does not read this file yet.** The piece for a face is `(row + 5 x column + 3 x side) mod 12`; today's rule has other numbers and five pieces.

### What each kind in the look plan still needs

| Kind | State |
| --- | --- |
| `coal_two_sides`, `coal_under_shale`, `coal_glitter`, `shale_low` | Made by the tool. Missing: hollows of half a metre, cubes in the glittering coal, shale that leans in at the top |
| `limewash` | Needs a white tint and worn places: a mask or decals |
| `fault_stone` | A wall with no coal is not written; nor is the slanting crack |
| `coal_pillars`, `coal_low_slot` | Need their own large shape |
| `boards_and_rock`, and those of boards and brick | Belong to `tools/meshkit`. They fit beside these walls if their side borders lie on the plane |

In the look plan's map, no two of the four kinds made here meet along a straight wall, so no joining piece between them is needed. In corners their layers end at different heights.

`wood_trunk_wall` has a visible step in height at its side border (4 times the step inside). It needs a blend, or a post in front of the seam.

## The kit of the target corner

`tools/scan_import/corner_kit.py` makes what no scan gives whole, from `specs/mine/look/corner.json`. It writes to `work/corner-out`, refuses folders and names of the game, and goes on where it stopped. `--measure` writes nothing and prints the numbers below.

| Piece | Variants, and by what they differ | Triangles at most, near / middle / far | Largest size, cm | Origin | Picture |
| --- | --- | --- | --- | --- | --- |
| `look_floor_rock` | 4 and 2 ends: another strip of the scan, turned or mirrored | 7,936 / 1,920 / 288 | 300 x 15 x 320 | Middle of the tile, walked floor | `floor_rock` 2048 |
| `look_roof_shale` | 4: where plates break; one level for the lamp, one open over the broken cap | 5,936 / 1,456 / 288 | 300 x 32 x 320 | The same | `roof_shale` 1024 |
| `look_shale_lean` | 3: outline, lean, depth | 1,680 / 420 / 96 | 39 x 43 x 70 | On the wall's plane, floor, between two sets | `wall_shale`, shared |
| `look_shale_fallen` | 2: outline and heap | 2,240 / 560 / 128 | 35 x 27 x 90 | On the wall's plane, floor | `wall_shale`, shared |
| `look_set_sound`, `look_set_leaning` | 3 each: which pole stands where, turn, thickness; lean of 5, 7.5 and 6 degrees the other way | 1,380 / 478 / 72 | 47 x 224 x 309 | Middle of the gallery, walked floor | `pole`, `cutwood`, shared |
| `look_set_bent_cap` | 2: bow of 9 and 6.5 cm | 2,144 / 646 / 108 | 51 x 227 x 303 | The same | The same |
| `look_set_split_post` | 2: split from 105 and from 80 cm, on the other side | 1,956 / 658 / 120 | 35 x 224 x 308 | The same | The same, and `iron` |
| `look_broken_cap` | 1 | 4,984 / 1,470 / 216 | 30 x 242 x 302 | The same | The same, and `iron` |
| `look_screw_jack` | 1 | 2,328 / 564 / 176 | 28 x 46 x 22 | Under its foot | `iron`, `steel`, shared |

- **Floor and roof are made as the walls are:** the same strip at both ends, a crooked cut to the piece's own rock, even grids. Two galleries that should differ take other variants. All 27 pieces at three levels are 4.2 MB.
- **They meet the walls by running on behind them,** 10 cm past the plane, deeper than any wall lies. Any height at the edge closes, and no trim is needed. The line where they cross is a hard edge; dirt and the banks have to soften it.
- **Joints, real scans, near level:** straight floors and roofs meet with no step in height, normal or picture in the test with made-up rock. **The change of slope at a joint has to be measured again:** the numbers taken so far compared heights in order of size, not along the gallery.
- **The floor rises 10 cm to the wall** and stays under 3 cm where the rail lies. The two ends run out level, for a crossing; the picture does not run on there.
- **Every roof ends at 220,** as today's do, so old and new can stand side by side.
- **The head stays free:** nothing of a set, the roof or the shale hangs below 192.9 cm within 115 cm of the middle. The script lifts each cap until that holds.
- **All but floor and roof are closed.** Those two are single sheets like the walls, with no hole inside their outline.
- **Poles are bent, split and cut before their triangles are taken away.** Fresh breaks and lids show `cutwood`. From 18 m on they have six sides. The green moss is taken out of their picture.
- **Memory:** one new picture set, `roof_shale`, 16 MiB plain and 4 packed. A boot would add as much. With `wall_shale` for the roof, one word in `corner.json`, the roof adds nothing and is sharper.
- **Seen so far:** plain grey shapes of some near pieces, outside the engine. No picture, no light.

What others do:

| Found | Source | What it means here |
| --- | --- | --- |
| Dirt decals on floor and walls, welders in corners, repeated pieces turned and scaled a little; nothing on caves | [HPL2, level design](https://wiki.frictionalgames.com/page/HPL2/Tutorials/Level_Design) | Turning and mirroring are taken; decals over the edge of floor and wall come with the stains. The HPL2 tutorial on sizes could not be read, and the HPL3 tips leave static objects empty |
| Blend from floor to wall by painted corners | [80 Level, Crumpler](https://80.lv/articles/clinton-crumpler-closed-quaters-environmen-design), read through a search | Needs a blend of two pictures in the engine |
| Collars and connecting pieces hide seams | [Polycount](https://polycount.com/discussion/90233/organic-environment-where-to-begin), read through a search | Not needed where borders are the same |
| Rubble to hide the seam of the floor, asked for in a review of a cave kit on CGTrader | read through a search | Fallen plates and banks do this |

**Jack and boot.** No free jack was found; the one railway jack that turned up is offered on Fab, its terms not read. So the jack is our own turned shape. For the boot, Poly Haven has [rubber_boots](https://polyhaven.com/a/rubber_boots), CC0, 35,004 triangles for the pair, not downloaded: green rubber with a raised name, so only a part of it could show. A search named costume and ski boots at the Smithsonian, which do not fit. A leather boot has to be made; `asked` in `corner.json` says how.

## The first pieces

`tools/scan_import/scan_import.py --spec specs/mine/scans.json` makes them. They come out under their own names and replace nothing.

| Piece | From | Triangles, near / middle / far |
| --- | --- | --- |
| `look_wall_<kind>_a` to `_l`, four kinds | `dark_rock`, `dark_rock_02` | 8,120 / 1,972 / 416 |
| `scan_post_a`, `scan_post_b` | two poles of the pier, 205 cm cut from each | 440 / 192 / 42 and 400 / 196 / 42 |
| `scan_cap` | the third pole, 304 cm of it, laid down | 514 / 186 / 40 |
| `scan_lantern` | `Lantern_01` without its glass | 3,000 / 800 / 500; it does not go below about 460 |
| `scan_jerrycan` | `metal_jerrycan` | 6,000 / 1,500 / 199 |

- Each is a plain GLB, which the mine's strict loader accepts, with pictures and a [material file](surfaces.md#material-file) beside it. The site's third picture already holds corners, roughness and metal in the order the engine reads.
- The file format is the one on `overnight/surfaces`. Until that is merged, this branch's engine ignores the material files.
- Triangles are removed with pymeshlab, which `tools/creatures` uses already. It is not in `tools/requirements.txt`, but it is in the `.venv` of the main folder; the other tools and the walls work without it. The model goes to it as an OBJ file, because it refuses to reduce a textured model handed over in memory.
- The poles are cut at both ends. The cuts are shut with flat lids, so the poles are closed for shadows; the lids are counted in the table. The wood on a lid is only streaks from its rim, and floor, cap and wall should hide it. The lantern and the can have open edges in the files as they come.
- A run goes on where it stopped and leaves what is there. After a change to the list, `--again` remakes it.
- A round cap has no flat face. The chalk marks and hung signs lie on that face (`cap_depth` in `look/dressing.rs`), so they must be moved when the caps change.
- The can keeps the 20L pressed in its side. Smoothing it away is not written.

## The same surfaces, larger

`tools/surface_bake/surface_bake.py` remakes 24 repeating surfaces from their sources at 2048 pixels for what lies on walls and floors (brick, coal, earth, gravel, ochre, olive, pale, rock), 512 for dial and nail, and 1024 for the rest: colour, roughness and metal, bumps, height for rock and gravel, and a material file. Tint, contrast and patches come from `specs/mine/psx_bake.json`, so there is one place for the look. Which surface gets which size is in `specs/mine/large_surfaces.json`.

```
python -I tools/surface_bake/surface_bake.py --spec specs/mine/large_surfaces.json --sources
python -I tools/cc0_textures/fetch_polyhaven.py --normals --resolution 2k --dest work/cc0-2k --manifest work/cc0-2k/sources.json <the names it gives as missing>
python -I tools/surface_bake/surface_bake.py --spec specs/mine/large_surfaces.json
```

- The eleven sources at 2k are not downloaded yet: about 110 MB, judged from their 1k files.
- It writes to `work/surfaces-out/2048`, or to the folder given with `--out`, and goes on where it stopped. `--largest 1024` makes a smaller set beside it.
- `work` is in the main folder, not in a worktree. From a worktree, add `--root` or `--sources` and `--out`.
- `culm`, the loose coal on the banks, uses the pictures of `gravel` with a dark tint that gives it the average light of today's coal, and no shine. Small stones suit a heap better than the rock face it shows today. The source is `rocks_ground_02`, already on the list, so nothing more is fetched. Bank and floor then show the same stones, one black and one grey.
- Tinted copies (`culm`, `wall_pale`, `wall_ochre`) cost no memory only if the engine keeps one picture for one file. The asset loader on `overnight/surfaces` does so for bumps, not for colour and surface (`AssetSet::image` in `crates/tickora-assets/src/set.rs`). Until it does, the three cost 134 MB plain.
- The yard's brick with soot and moss, its boards, steps and painted signs are made by `tools/signs/paint.py` and are not covered. Only earth and cut wood are.
- Brass and steel are metal; iron and rust are not, because they are covered in rust.

## To run

Not run, because the computer was in use. In this order:

1. `python -I tools/scan_import/scan_import.py --spec specs/mine/scans.json --root <folder with assets> --sources <main folder>/work/models-in --out <main folder>/work/scans-out --only walls --largest 1024`. It makes the two picture sets and 144 meshes; a run that is stopped goes on.
2. **Look at one straight gallery of ten walls with a lamp held to the side,** without timber: the crooked cuts beside each joint, the strip that is the same at every joint, the borders between the layers, and stones that stand on their head.
3. The same with timber sets, and one corner of each sort.
4. The frame time of a gallery with four materials for each wall against one.
5. `surface_bake.py --only gravel culm`, once the 2k sources are there, and a look at a bank beside the floor.
6. The same walls at 2048 pixels.

**No Python at all until Felipe's game is closed and the word is given.** For the target corner, after that:

1. Again, since the documents changed after them: `test_corner_kit.py`, `test_scan_import.py`, `test_surface_bake.py` and `test_mine_look_plan.py` in `tests/tools`. **The first has not run on the last script.** It passed before a reading of the code changed four things: how `slopes` measures a joint, the picture on cut wood, the ends of a split post, and the props of the bowed cap. It has 23 tests now; the one that needs pymeshlab is skipped without the Python of `.venv`. The walls were tested in parts, because all of `test_scan_import.py` took ten seconds beside a game; not every wall test was run after the change to `walls.py`.
2. `corner_kit.py --measure`, with the Python of `.venv`: the joints and the triangles of the bowed and split sets in the table above are older than the script. Then `corner_kit.py --meshes-only`, with the Python of `.venv`, since it needs pymeshlab: 81 meshes, about ten seconds. The run made once into a scratch folder is older than the last change to the floor.
3. `corner_kit.py --only look_floor_rock_a look_roof_shale_a`: the pictures `floor_rock` and `roof_shale`.
4. `scan_import.py --only scan_post_a --again`: `pole` without its moss. Then `surface_bake.py --only cutwood iron steel`, once the 2k sources of iron and steel are there.
5. **Look at the four tiles of `placed` in `corner.json` with walls:** the edge where floor and wall cross, the joints, the straight sides of the gap over the broken cap, and whether the grain of `cutwood` runs along a split post, whether the wedges can be seen at all beside a post as thick as they are long, and whether the first fallen plate is lost in the rising floor.
6. The boot: `fetch_polyhaven_model.py` with `rubber_boots`, if it is to be tried.

From a worktree, `corner_kit.py` needs `--sources <main folder>/work/models-in` and `--out <main folder>/work/corner-out`.

`python -m unittest tests/tools/test_scan_import.py tests/tools/test_surface_bake.py` takes about four seconds and passes. The test that needs pymeshlab was skipped, as it is not in the Python that ran it.

## Triangles near and far

Relief lost at each spacing of an even grid, measured on `dark_rock`: 13 percent of the depth at 20 cm, 9 at 10 cm, 5 at 5 cm, 3 at 2.5 cm. With 10 cm of relief, 5 percent is half a centimetre. `rocky_trail` loses 15 percent at 5 cm, because its stones are small: the floor needs its bump picture more than triangles.

| Piece | Now, near / far | Near, to 8 m | Middle, to 18 m | Far, to 36 m |
| --- | --- | ---: | ---: | ---: |
| Wall | 152 / 62 | 8,000 | 2,000 | 400 |
| Roof | 84 / 62 | 6,000 | 1,500 | 300 |
| Floor | 44 / 6 | 8,000 | 2,000 | 300 |
| Bank | 40 / 20 | 2,500 | 600 | 100 |
| Timber set | 72 / 36 | 1,400 | 500 | 100 |
| Lantern on the rack | 132 | 3,000 | 800 | 500 |
| Heap of a roof fall | 298 | 20,000 | 5,000 | 800 |
| Shovel, can | 52, 768 | 3,000, 6,000 | 800, 1,500 | 150, 200 |

On paper, a view with 8 near tiles, 12 middle ones and 12 far ones holds about 460,000 triangles before shadows: 39,200 for a near tile, 10,200 for a middle one and 1,900 for a far one. That leaves room under a million for shadows, creatures and props. The numbers are proposals. The frame time on a GTX 1080 decides, and no such card has run the mine.

The distances are the ones the mine already uses where it has them: 8 m between near and far, 36 m as the end of sight. The change at 8 m shows today. The middle level and the shared grid make it smaller; whether it still shows must be looked at.

## Memory on the graphics card

From `surface_bake.py --budget`. The list holds the 24 surfaces above and 16 sets for scans, each with colour, surface and bumps and all smaller levels. Twelve are 2048 pixels wide (the eight surfaces above, the two rocks of the walls, the new floor and the mossy brick), 26 are 1024 and two are 512. The roof shares the shale of the walls. The timber, boards, boulders and the cliffs of the dream are among the 1024.

| Largest picture allowed | Plain RGBA, as today | BC7 for colour and surface, BC5 for bumps |
| ---: | ---: | ---: |
| 2048, as decided | 1,250 MB | 312 MB |
| 1024 | 646 MB | 161 MB |
| 512 | 168 MB | 42 MB |

- A GTX 1080 has 8 GB, so even plain pictures fit: 15 percent of the card. Compression is still worth it: a quarter of the memory to read for every pixel, a shorter load, and room for games larger than the mine.
- Proposed limit: 1 GB of pictures for a game, an eighth of the card, so that models, shadows and the desktop have room. The mine meets it only when compressed.
- The renderer asks for no optional features and allows pictures up to 2048 pixels (`downlevel_defaults`). BC pictures need the optional feature `TEXTURE_COMPRESSION_BC`, and plain pictures where it is missing.
- BC5 keeps two channels of the bumps; the third is worked out in the shader. HPL3 also keeps two.
- Compression belongs in the packing step, not at start. The encoder is not chosen; the reuse rule asks for a comparison first.

## Size of the game after it

Estimates. The sets of pole, can, lantern and wall were made at 1024 pixels and take 1.9, 2.5, 0.6 and 1.2 MB; the rest is judged from them and from the downloaded files.

| | Now | After |
| --- | ---: | ---: |
| Pictures of the mine, the yard and the dream | small | about 130 MB as JPEG, between 90 and 160 |
| Models | small | about 17 MB, for 500,000 triangles |
| `mine`, `surface` and `dream` together | 19 MB, sound included | about 165 MB |
| Creatures | 11 MB | unchanged |

JPEG hardly shrinks in a zip, so the download grows by nearly as much. Shipping BC pictures instead of JPEG would make the unpacked game larger.

Git should not take such pictures, which change with every bake: each bake would add about 130 MB to a repository whose history is 184 MB today. Made by the script, they add nothing. Where they live is an open question.

## What the importer and the renderer lack

The importer is `crates/tickora-render/src/import.rs`. It was read against these files, not run on them, because the computer was busy with builds.

| Missing | Where | What it means here |
| --- | --- | --- |
| The mine's loader refuses a model that has its own colour picture, or anything that is not drawn | `Mesh::from_glb`, `mesh.rs` | Every scan is refused as it comes. `tools/scan_import` writes plain meshes with pictures beside them |
| The mine reads only PNG pictures | `shared.rs`, `load_texture` in `look/mod.rs` | A 2k PNG is several times larger than its JPEG. The renderer can already read JPEG |
| Roughness and metal pictures are left out | `look_for_what_is_not_drawn` | Wet coal and dry shale shine alike. Planned as 0.17.0, [ADR 0011](../adr/0011-metal-and-roughness-materials.md) |
| Glass is drawn solid | the same | The lantern comes without its glass until 0.17.0 |
| All parts of a file become one mesh | `Reader::scene` | The pier and the pipes are kits. `tools/scan_import` takes one part by name |
| No levels of detail | the mine swaps two sets by hand at 8 m | Three levels per piece need a common way to choose |
| No compressed pictures on the card | `renderer.rs` uploads plain RGBA with its levels | 1.25 GB instead of 312 MB |
| Smaller picture levels are made on the processor at start | `texture.rs` | Forty sets will lengthen the start. Better made in the bake |

Our own checks must change with it: the limit of 25,000 triangles in `look/mod.rs`, the wall and roof tests that look for backs at a fixed depth, and `tests/tools/test_mine_assets.py`, which rebuilds the meshes byte for byte.

## Open questions for Felipe

They are in `notes/overnight-decisions.md`, under "Scanned models".

## Every model

`python -I tools/model_list/model_list.py assets/gen/mine assets/gen/surface assets/gen/dream` prints the first columns again. Size is length, width, height. A number under "Repeated" is how often the yard's layout places it. The eight files in `assets/gen/creatures` are not listed, because creatures stay ours. "Not downloaded" means that only the site's data was read. `painted_wooden_table` was not looked at.

| Model | Triangles | Size, cm | Used in `look/` or beside it | Repeated | Match |
| --- | ---: | --- | --- | --- | --- |
| `mine/dress_alcove_a` | 170 | 149 x 300 x 253 | dressing.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/dress_alcove_b` | 170 | 151 x 300 x 253 | dressing.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/dress_barricade` | 140 | 39 x 290 x 125 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_brace_a` | 20 | 5 x 308 x 24 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_brace_b` | 20 | 5 x 306 x 23 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_brace_c` | 20 | 5 x 253 x 26 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_cable_inside` | 24 | 32 x 32 x 6 | dressing.rs |  | own |
| `mine/dress_cable_lamp` | 32 | 111 x 5 x 23 | dressing.rs |  | own |
| `mine/dress_cable_outside` | 56 | 272 x 272 x 20 | dressing.rs |  | own |
| `mine/dress_cable_over` | 40 | 3 x 301 x 20 | dressing.rs |  | own |
| `mine/dress_cable_source` | 32 | 142 x 97 x 122 | dressing.rs |  | own |
| `mine/dress_cable_wall` | 56 | 3 x 300 x 12 | dressing.rs |  | own |
| `mine/dress_cart_wreck` | 528 | 214 x 192 x 102 | dressing.rs |  | own |
| `mine/dress_chalk_0` | 38 | 2 x 8 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_1` | 14 | 2 x 4 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_2` | 26 | 2 x 8 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_3` | 26 | 2 x 7 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_4` | 22 | 2 x 7 x 13 | dressing.rs |  | own |
| `mine/dress_chalk_5` | 32 | 2 x 7 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_6` | 32 | 2 x 6 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_7` | 14 | 2 x 7 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_8` | 38 | 2 x 7 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_9` | 32 | 2 x 7 x 13 | dressing.rs |  | own |
| `mine/dress_chalk_ahead` | 22 | 2 x 9 x 14 | dressing.rs |  | own |
| `mine/dress_chalk_left` | 22 | 2 x 14 x 13 | dressing.rs |  | own |
| `mine/dress_chalk_right` | 22 | 2 x 14 x 13 | dressing.rs |  | own |
| `mine/dress_coal_face` | 104 | 61 x 300 x 120 | dressing.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/dress_logs` | 140 | 26 x 279 x 161 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_pipe` | 44 | 21 x 300 x 18 | dressing.rs | a few | `modular_industrial_pipes_01`, without its blue paint |
| `mine/dress_pipe_end` | 84 | 21 x 243 x 30 | dressing.rs | a few | `modular_industrial_pipes_01`, without its blue paint |
| `mine/dress_pipe_from` | 44 | 21 x 324 x 18 | dressing.rs | a few | `modular_industrial_pipes_01`, without its blue paint |
| `mine/dress_pipe_into` | 44 | 21 x 324 x 18 | dressing.rs | a few | `modular_industrial_pipes_01`, without its blue paint |
| `mine/dress_pipe_stub` | 44 | 21 x 136 x 24 | dressing.rs | a few | `modular_industrial_pipes_01`, without its blue paint |
| `mine/dress_planks_a` | 60 | 5 x 309 x 64 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_planks_b` | 40 | 5 x 302 x 56 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_planks_c` | 60 | 5 x 308 x 166 | dressing.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/dress_plaque` | 12 | 2 x 60 x 25 | dressing.rs |  | own |
| `mine/dress_puddle_a` | 48 | 160 x 188 x 8 | dressing.rs | 166 tiles | `rocky_trail`, darkened; water stays ours |
| `mine/dress_puddle_b` | 72 | 166 x 182 x 8 | dressing.rs | 166 tiles | `rocky_trail`, darkened; water stays ours |
| `mine/dress_rubble_a` | 72 | 37 x 148 x 20 | dressing.rs | yes | `boulder_01`, `namaqualand_boulder_03` |
| `mine/dress_rubble_b` | 60 | 31 x 108 x 21 | dressing.rs | yes | `boulder_01`, `namaqualand_boulder_03` |
| `mine/dress_rubble_c` | 48 | 47 x 143 x 22 | dressing.rs | yes | `boulder_01`, `namaqualand_boulder_03` |
| `mine/dress_sacking_a` | 284 | 21 x 176 x 136 | dressing.rs |  | own |
| `mine/dress_sacking_b` | 264 | 20 x 176 x 176 | dressing.rs |  | own |
| `mine/dress_shovel` | 52 | 20 x 56 x 139 | dressing.rs | 3 | `rusted_spade_01`, 110 cm where ours is 139 |
| `mine/fuel_can` | 768 | 36 x 20 x 45 | hands.rs, objects.rs | a few | `metal_jerrycan`; it has 20L pressed in its side |
| `mine/gallery_bank_a` | 40 | 45 x 300 x 25 | gallery.rs | along most walls | `rocky_trail`, blackened, with pieces of `boulder_01` |
| `mine/gallery_bank_a_far` | 20 | 38 x 300 x 25 | gallery.rs | along most walls | `rocky_trail`, blackened, with pieces of `boulder_01` |
| `mine/gallery_bank_b` | 40 | 44 x 300 x 25 | gallery.rs | along most walls | `rocky_trail`, blackened, with pieces of `boulder_01` |
| `mine/gallery_bank_b_far` | 20 | 40 x 300 x 25 | gallery.rs | along most walls | `rocky_trail`, blackened, with pieces of `boulder_01` |
| `mine/gallery_floor_a` | 44 | 300 x 300 x 24 | gallery.rs | 166 tiles | `rocky_trail`, darkened; water stays ours |
| `mine/gallery_floor_a_far` | 6 | 300 x 300 x 20 | gallery.rs | 166 tiles | `rocky_trail`, darkened; water stays ours |
| `mine/gallery_floor_b` | 44 | 300 x 300 x 24 | gallery.rs | 166 tiles | `rocky_trail`, darkened; water stays ours |
| `mine/gallery_floor_b_far` | 6 | 300 x 300 x 20 | gallery.rs | 166 tiles | `rocky_trail`, darkened; water stays ours |
| `mine/gallery_frame_a` | 72 | 25 x 304 x 219 | gallery.rs | about 300 sets | `modular_wooden_pier`: two poles and a plank |
| `mine/gallery_frame_a_far` | 36 | 24 x 304 x 219 | gallery.rs | about 300 sets | `modular_wooden_pier`: two poles and a plank |
| `mine/gallery_frame_b` | 72 | 24 x 304 x 219 | gallery.rs | about 300 sets | `modular_wooden_pier`: two poles and a plank |
| `mine/gallery_frame_b_far` | 36 | 24 x 304 x 219 | gallery.rs | about 300 sets | `modular_wooden_pier`: two poles and a plank |
| `mine/gallery_frame_c` | 72 | 26 x 304 x 219 | gallery.rs | about 300 sets | `modular_wooden_pier`: two poles and a plank |
| `mine/gallery_frame_c_far` | 36 | 24 x 304 x 219 | gallery.rs | about 300 sets | `modular_wooden_pier`: two poles and a plank |
| `mine/gallery_lamp` | 32 | 32 x 32 x 11 | gallery.rs |  | own |
| `mine/gallery_lamp_bulb` | 64 | 16 x 16 x 14 | gallery.rs | at each lamp | `lightbulb_01`, not downloaded |
| `mine/gallery_rail` | 108 | 300 x 106 x 13 | gallery.rs |  | own |
| `mine/gallery_rail_curve` | 256 | 198 x 200 x 13 | gallery.rs |  | own |
| `mine/gallery_rail_swerve` | 268 | 300 x 277 x 13 | gallery.rs |  | own |
| `mine/gallery_roof_a` | 84 | 300 x 300 x 47 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_roof_a_far` | 62 | 300 x 300 x 46 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_roof_b` | 84 | 300 x 300 x 47 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_roof_b_far` | 62 | 300 x 300 x 47 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_roof_c` | 84 | 300 x 300 x 47 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_roof_c_far` | 62 | 300 x 300 x 47 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_roof_sag` | 84 | 300 x 300 x 61 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_roof_sag_far` | 62 | 300 x 300 x 61 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_step` | 12 | 6 x 300 x 32 | gallery.rs | 166 tiles | `dark_rock_02` |
| `mine/gallery_wall_a` | 152 | 60 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_a_far` | 62 | 58 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_b` | 152 | 60 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_b_far` | 62 | 56 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_c` | 152 | 59 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_c_far` | 62 | 58 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_d` | 152 | 60 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_d_far` | 62 | 57 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_e` | 152 | 58 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/gallery_wall_e_far` | 62 | 56 x 300 x 250 | gallery.rs | faces of 301 | `dark_rock`; `rock_face_01`, `rock_face_02` for a few broken-out places |
| `mine/generator` | 2654 | 202 x 89 x 148 | objects.rs |  | own |
| `mine/generator_led` | 56 | 5 x 2 x 5 | objects.rs |  | own |
| `mine/generator_needle` | 56 | 4 x 1 x 13 | objects.rs |  | own |
| `mine/generator_wheel` | 370 | 79 x 14 x 77 | objects.rs |  | own |
| `mine/hand_can` | 1734 | 24 x 36 x 32 | hands.rs |  | own |
| `mine/hand_lamp` | 2410 | 43 x 36 x 33 | hands.rs |  | own |
| `mine/hand_lamp_flame` | 56 | 3 x 3 x 6 | hands.rs |  | own |
| `mine/hand_lamp_shutter` | 36 | 9 x 15 x 11 | hands.rs |  | own |
| `mine/hand_reach` | 1736 | 48 x 35 x 11 | hands.rs |  | own |
| `mine/lift` | 984 | 278 x 275 x 262 | objects.rs |  | own |
| `mine/lift_crank` | 162 | 17 x 25 x 171 | objects.rs |  | own |
| `mine/lift_crank_handle` | 284 | 23 x 20 x 36 | objects.rs |  | own |
| `mine/lift_gate` | 172 | 8 x 236 x 120 | objects.rs |  | own |
| `mine/lift_landing` | 298 | 308 x 272 x 249 | objects.rs |  | own |
| `mine/prop` | 60 | 14 x 14 x 190 | hands.rs, objects.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/prop_set` | 172 | 24 x 250 x 209 | objects.rs | yes | `modular_wooden_pier`: poles, planks |
| `mine/rubble_a` | 298 | 326 x 300 x 285 | events.rs | yes | `boulder_01`, `namaqualand_boulder_03` |
| `mine/rubble_b` | 298 | 333 x 300 x 284 | events.rs | yes | `boulder_01`, `namaqualand_boulder_03` |
| `mine/rubble_slab` | 36 | 110 x 130 x 43 | events.rs | 166 tiles | `dark_rock_02` |
| `mine/rubble_vault` | 298 | 332 x 375 x 413 | events.rs | yes | `boulder_01`, `namaqualand_boulder_03` |
| `mine/vault_end` | 44 | 6 x 445 x 275 | gallery.rs |  | `castle_brick_07`, already used, at full size |
| `mine/vault_fittings` | 152 | 300 x 82 x 139 | gallery.rs |  | own |
| `mine/vault_floor` | 52 | 300 x 385 x 25 | gallery.rs | a few | `rocky_trail` |
| `mine/vault_lintel` | 32 | 20 x 346 x 125 | gallery.rs |  | `castle_brick_07`, already used, at full size |
| `mine/vault_shell` | 84 | 300 x 435 x 270 | gallery.rs |  | `castle_brick_07`, already used, at full size |
| `mine/weak_roof` | 218 | 230 x 293 x 269 | events.rs | 3 | `dark_rock_02`, `modular_wooden_pier` for the props |
| `surface/brace_east_high` | 80 | 268 x 20 x 660 | surface.rs | 1 | own |
| `surface/brace_east_low` | 80 | 311 x 20 x 660 | surface.rs | 2 | own |
| `surface/brace_west_high` | 80 | 268 x 19 x 660 | surface.rs | 1 | own |
| `surface/brace_west_low` | 80 | 313 x 19 x 660 | surface.rs | 2 | own |
| `surface/broken_planks` | 204 | 240 x 133 x 180 | surface.rs | 2 | `modular_wooden_pier`: poles, planks |
| `surface/cart_full` | 564 | 168 x 84 x 84 | surface.rs | 2 | own |
| `surface/cart_low` | 528 | 168 x 84 x 85 | surface.rs | 1 | own |
| `surface/cutting_wall` | 96 | 300 x 65 x 664 | surface.rs | 4 | `castle_brick_07`, already used, at full size |
| `surface/cutting_wall_moss` | 192 | 600 x 65 x 664 | surface.rs | 1 | `castle_brick_07`, already used, at full size |
| `surface/door_leaf_north` | 192 | 137 x 9 x 218 | surface.rs | 1 | `weathered_planks`, not downloaded |
| `surface/door_leaf_south` | 192 | 137 x 9 x 218 | surface.rs | 1 | `weathered_planks`, not downloaded |
| `surface/facade` | 272 | 30 x 450 x 650 | surface.rs | 1 | own |
| `surface/ground_apron` | 48 | 600 x 900 x 44 | surface.rs | 1 | `rocky_trail` |
| `surface/ground_shed` | 60 | 1200 x 898 x 40 | surface.rs | 1 | `rocky_trail` |
| `surface/handrail_flat` | 92 | 300 x 6 x 128 | surface.rs | 1 | own |
| `surface/handrail_slope` | 92 | 303 x 6 x 252 | surface.rs | 3 | own |
| `surface/haul_cable` | 176 | 1496 x 469 x 782 | surface.rs | 1 | own |
| `surface/lamp_board` | 12 | 5 x 360 x 160 | surface.rs | 1 | own |
| `surface/lamp_hooks` | 624 | 13 x 372 x 171 | surface.rs | 1 | own |
| `surface/landing` | 24 | 302 x 300 x 40 | surface.rs | 1 | own |
| `surface/lettered_wall` | 152 | 11 x 1020 x 510 | surface.rs | 1 | `weathered_planks`, not downloaded |
| `surface/log_stack` | 696 | 242 x 162 x 160 | surface.rs | 1 | `modular_wooden_pier`: poles, planks |
| `surface/rack_lantern` | 132 | 12 x 12 x 30 | surface.rs | 19 | `Lantern_01`, 29.4 cm high where ours is 29.8 |
| `surface/rails_flat` | 192 | 300 x 150 x 58 | surface.rs | 1 | own |
| `surface/rails_shed` | 120 | 300 x 86 x 24 | surface.rs | 3 | own |
| `surface/rails_slope_a` | 192 | 328 x 150 x 217 | surface.rs | 2 | own |
| `surface/rails_slope_b` | 192 | 328 x 151 x 217 | surface.rs | 1 | own |
| `surface/register` | 44 | 58 x 40 x 5 | surface.rs | 1 | own |
| `surface/room_shell` | 504 | 766 x 736 x 330 | surface.rs | 1 | `weathered_planks`, not downloaded |
| `surface/shed_corner_post` | 24 | 84 x 17 x 324 | surface.rs | 2 | `modular_wooden_pier`: poles, planks |
| `surface/shed_end` | 88 | 17 x 150 x 284 | surface.rs | 1 | `weathered_planks`, not downloaded |
| `surface/shed_end_wide` | 88 | 17 x 296 x 284 | surface.rs | 2 | `weathered_planks`, not downloaded |
| `surface/shed_post` | 24 | 84 x 17 x 324 | surface.rs | 8 | `modular_wooden_pier`: poles, planks |
| `surface/shed_roof_a` | 216 | 310 x 953 x 177 | surface.rs | 2 | `weathered_planks`, not downloaded |
| `surface/shed_roof_b` | 204 | 310 x 953 x 176 | surface.rs | 2 | `weathered_planks`, not downloaded |
| `surface/shed_truss` | 72 | 14 x 945 x 173 | surface.rs | 5 | `modular_wooden_pier`: poles, planks |
| `surface/shed_wall_east` | 88 | 300 x 17 x 282 | surface.rs | 4 | `weathered_planks`, not downloaded |
| `surface/shed_wall_west` | 88 | 300 x 17 x 282 | surface.rs | 6 | `weathered_planks`, not downloaded |
| `surface/stair_flight` | 180 | 302 x 300 x 195 | surface.rs | 3 | own |
| `surface/stove` | 758 | 107 x 111 x 273 | surface.rs | 1 | own |
| `surface/stove_embers` | 146 | 70 x 75 x 14 | surface.rs |  | own |
| `surface/stretcher` | 388 | 60 x 9 x 186 | surface.rs | 1 | own |
| `surface/table` | 316 | 210 x 68 x 85 | surface.rs | 1 | `painted_wooden_table` at 0.88, not downloaded |
| `surface/wall_cables` | 300 | 892 x 28 x 438 | surface.rs | 1 | own |
| `surface/winch` | 1456 | 210 x 148 x 139 | surface.rs | 1 | own |
| `surface/window` | 144 | 130 x 14 x 100 | surface.rs | 3 | own |
| `dream/dream_bell` | 160 | 37 x 37 x 118 | dream.rs |  | own |
| `dream/dream_daylight` | 2 | 0 x 340 x 580 | dream.rs |  | own |
| `dream/dream_dropped_halter` | 390 | 176 x 99 x 8 | dream.rs |  | own |
| `dream/dream_far_cliff` | 276 | 370 x 3720 x 2750 | dream.rs | yes | `rock_face_01`, `rock_face_02`; `namaqualand_cliff_02` as a larger one, not downloaded |
| `dream/dream_gangway_a` | 96 | 164 x 154 x 23 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_gangway_b` | 96 | 164 x 148 x 23 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_gate` | 228 | 8 x 292 x 292 | dream.rs |  | own |
| `dream/dream_giant_frame` | 72 | 288 x 3648 x 2626 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_giant_roof` | 84 | 3600 x 3600 x 564 | dream.rs | yes | `rock_face_01`, `rock_face_02`; `namaqualand_cliff_02` as a larger one, not downloaded |
| `dream/dream_giant_wall` | 152 | 714 x 3600 x 3000 | dream.rs | yes | `rock_face_01`, `rock_face_02`; `namaqualand_cliff_02` as a larger one, not downloaded |
| `dream/dream_hoof_mark` | 56 | 12 x 12 x 0 | dream.rs |  | own |
| `dream/dream_near_cliff` | 268 | 64 x 3720 x 2750 | dream.rs | yes | `rock_face_01`, `rock_face_02`; `namaqualand_cliff_02` as a larger one, not downloaded |
| `dream/dream_pillar_a` | 162 | 474 x 479 x 1403 | dream.rs | yes | `rock_face_01`, `rock_face_02`; `namaqualand_cliff_02` as a larger one, not downloaded |
| `dream/dream_pillar_b` | 162 | 464 x 465 x 1403 | dream.rs | yes | `rock_face_01`, `rock_face_02`; `namaqualand_cliff_02` as a larger one, not downloaded |
| `dream/dream_pillar_c` | 162 | 492 x 477 x 1401 | dream.rs | yes | `rock_face_01`, `rock_face_02`; `namaqualand_cliff_02` as a larger one, not downloaded |
| `dream/dream_rail_far` | 14 | 300 x 110 x 5 | dream.rs |  | own |
| `dream/dream_sea` | 352 | 6800 x 4400 x 31 | dream.rs |  | own |
| `dream/dream_span_a` | 36 | 164 x 155 x 89 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_span_b` | 36 | 164 x 155 x 78 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_stall_a` | 352 | 161 x 300 x 255 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_stall_a_far` | 104 | 161 x 300 x 252 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_stall_b` | 352 | 165 x 300 x 255 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_stall_b_far` | 104 | 165 x 300 x 252 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_stump` | 93 | 123 x 120 x 245 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_track_bed` | 30 | 300 x 171 x 4 | dream.rs | yes | `rocky_trail` |
| `dream/dream_trestle` | 168 | 33 x 277 x 1280 | dream.rs | yes | `modular_wooden_pier`: poles, planks |
| `dream/dream_winch_board` | 72 | 12 x 96 x 364 | dream.rs |  | own |
