# The target corner, piece by piece

The one corner that goes to final quality first: the crushed gallery, tiles 9 to 12 of column 7, 12 m of straight tunnel. The plan is [mine-look.md](mine-look.md), the data `specs/mine/look/`. This page is the list for whoever builds it. **Nothing of it stands in the game yet.** Floor, roof, shale, sets, broken cap and jack have scripts, see "The kit of the target corner" in [scanned-models.md](scanned-models.md). Nobody has seen them with their pictures or in the engine.

- **Question:** can we really finish art this good, and does it run at 30 frames a second?
- **Pictures:** camera 4 of `views.json` stands at row 12, column 7, looks north and 2 degrees up. Its light is `glow`: lantern open, generator off, so **the bulb is dark in it**. Take a second picture with the light `lit`, or the bulb is never judged.
- **Beside it:** The Bunker's store picture 1, on its [store page](https://store.steampowered.com/app/1944430).
- **The camera sees past the corner.** Column 7 is open up to row 3, 27 m. The open lantern reaches 9 m, so rows 8 and 7 show weakly: they need the new walls and sets too, or a black end. With `lit`, the bulb of row 3 shows as well.

## What the place gives

| | |
| --- | --- |
| Tiles | (9,7), (10,7), (11,7), (12,7). Rock on both sides of each: 8 wall faces, 4 floors, 4 roofs, 8 banks |
| Timber | Three sets a tile, two at the lamp: 11 sets, 1 m apart. The broken cap at (10,7) takes the place of the middle one |
| Rail | Straight through all four |
| Lamp | (11,7), on the roof |
| Room to keep free | 115 cm to each side of the middle and 192.9 cm up; walls come out 10.1 cm at most, things 35 cm |
| Near by, not in the corner | Sacking and a draught at (14,7), the propped roof at (15,7), a shovel at (16,7) |
| Drawn by lot today, to be switched off here | Alcoves, planks, rubble, pipe stubs, braces (`walls` and `braces` in `look/dressing.rs`), walls, roofs, floors and sets (`look/gallery.rs`) |

## Pieces

| Piece | Name | File or source | State | Waits for |
| --- | --- | --- | --- | --- |
| Walls, 8 of 12 | `look_wall_shale_low_a` to `_l` | `tools/scan_import/walls.py`, `specs/mine/scans.json`, from `dark_rock` and `dark_rock_02` | Script on `overnight/models`, never run in full, never seen | A run |
| Shale that leans in at the top, 3 | `look_shale_lean_a` to `_c` | `tools/scan_import/corner_kit.py`, `specs/mine/look/corner.json` | Script; measured, not seen with its picture | A run |
| Hollows of half a metre | no name yet | `rock_face_01`, `rock_face_02`, set behind the wall | Downloaded; no script cuts them | A mesh agent |
| Roof, stepped, 200 to 233 cm high, 4 | `look_roof_shale_a`, `_b`, `_lamp`, `_break` | `tools/scan_import/corner_kit.py`, `specs/mine/look/corner.json`, from `dark_rock_02` | Script; measured, not seen with its picture | A run |
| Fallen plates below their hole, 2 | `look_shale_fallen_a`, `_b` | `tools/scan_import/corner_kit.py`, `specs/mine/look/corner.json` | Script; measured, not seen with its picture | A run |
| Floor that rises to the walls, trodden in the middle, 4 and 2 ends | `look_floor_rock_a` to `_d`, `_end_a`, `_end_b` | `tools/scan_import/corner_kit.py`, `specs/mine/look/corner.json`, from `rocky_trail` | Script; measured, not seen with its picture | A run |
| Banks | `gallery_bank_a`, `_b` | `tools/meshkit/gallery.py`, material `culm` | In the game with 40 triangles; 2,500 planned | A mesh agent |
| Sets with a bowed cap, 2 | `look_set_bent_cap_a`, `_b` | `tools/scan_import/corner_kit.py`, `specs/mine/look/corner.json`, poles of `modular_wooden_pier` | Script; measured, not seen with its picture | A run |
| Sets with a split post, 2 | `look_set_split_post_a`, `_b` | The same | Script; measured, not seen with its picture | A run |
| Leaning sets, 3; whole sets, 3 | `look_set_leaning_a` to `_c`, `look_set_sound_a` to `_c` | The same | Script; measured, not seen with its picture | A run |
| Poles for the sets | - | Taken straight from the pier; of `scan_import.py` only the picture `pole` is needed | Downloaded | A run |
| Broken cap on a chain, one post bowed | `look_broken_cap` | `tools/scan_import/corner_kit.py`, `specs/mine/look/corner.json` | Script; measured, not seen with its picture. Over the way nothing of it hangs below 193.2 cm | A run; the choice of a deeper V |
| Chain | part of the broken cap | Two slings of links, from the roof round each half | In the broken cap | The same |
| Rail, worn on top, sleepers half sunk | `gallery_rail` | `tools/meshkit/gallery.py` | In the game with 108 triangles; no better one is on a list | A mesh agent |
| Lamp and bulb, hanging crooked | `gallery_lamp`, `gallery_lamp_bulb` | `tools/meshkit/gallery.py`; `lightbulb_01` for the bulb | In the game, straight, 32 and 64 triangles. The better bulb is not downloaded | A mesh agent |
| Jack left under a cap | `look_screw_jack` | `tools/scan_import/corner_kit.py`, `specs/mine/look/corner.json`, own shape | Script; measured, not seen with its picture | A run |
| One boot under rubble | `look_boot` | What is asked is under `asked` in `corner.json`; `rubber_boots` of Poly Haven is a first shape | Missing | A download, or a person or generator |
| Splinters, wedges, wire | part of the sets | The same script | In the sets, at the break; none lie on the floor | A run |
| The player's lantern and hand | `hand_lamp` | `tools/meshkit/hands.py`, `objects.py` | In the game. In every picture, so its brass and sleeve count | New pictures of `brass`, `sleeve`, `flesh` |

New pieces get names that start with `look_`. Those of the kit are in `corner.json` with size, origin, triangles and picture, and `placed` there says which piece stands on which tile. `assets.json` keeps the walls, sets and landmarks of the whole mine.

## Pictures

| Picture | Size | Source | State |
| --- | ---: | --- | --- |
| `wall_coal`, `wall_shale`, with tinted `wall_pale` and `wall_ochre` | 2048 | `dark_rock`, `dark_rock_02` | Downloaded, not baked |
| `floor_rock` | 2048 | `rocky_trail` | Downloaded; `corner_kit.py` bakes it, not run |
| `roof_shale` | 1024 | `dark_rock_02` | Downloaded; `corner_kit.py` bakes it, not run. Not needed if the roof may use `wall_shale` |
| `cutwood` | 1024 | `rough_wood` | Downloaded; `surface_bake.py` bakes it. Fresh breaks, wedges, pole ends |
| `pole` | 1024 | `modular_wooden_pier` | Downloaded; baked once with the poles |
| `gravel`, `culm` | 2048 | `rocks_ground_02` at 2k | Not downloaded; `large_surfaces.json` has the entry |
| `rust`, `steel`, `iron`, `slate` for rail, chain and jack | 1024 | `large_surfaces.json` | Sources at 2k not downloaded |
| `brass`, `sleeve`, `flesh`, `wrap` for the hand | 1024 | `large_surfaces.json` | The same |
| Leather for the boot | 1024 | none chosen | Missing |
| Heights for relief | 2048 | What `walls.py` leaves over | Not written, step D3. The corner does not need it |

Each needs its `materials/<name>.material.json`, which only `overnight/surfaces` reads.

## Stains

The rules go in `specs/mine/look/marks/crushed_gallery.marks.json`; two of them stand as an example in [bunker-air.md](bunker-air.md). The sheets are made and looked at, see "What the look showed" there; none is in the game.

| Stain | Material | Where |
| --- | --- | --- |
| Coal dirt below the knee | `marks/dirt` | Walls and posts, to 50 cm |
| Pale dust | `marks/dust` | The strip of coal at the foot of the walls; on shale it cannot be seen |
| Soot over the lamp | `marks/soot` | Roof at (11,7), one |
| Cracks | `marks/crack` | Shale beside the broken cap, by hand |
| Rust runs | `marks/rust_run` | Below chain, wire and jack, by hand |
| Hand marks at shoulder height | `marks/hand` | Posts, by hand |
| Damp, chalk | - | None here: the place is dry |

Until steps A1 and A2 are built, they are thin meshes, and dust is left out or made the same way. The sheet says which.

## Light and air

| Part | Where it is set | State |
| --- | --- | --- |
| Open lantern, 124 degrees, 9 m, with shadows | `beam` in `look/mod.rs` | In the game |
| Shut lantern, 53 degrees, 13 m, with its pattern | The same | In the game; a sharper edge is planned |
| Bulb at (11,7), a spot of 165 degrees with a glow | `ceiling_lamps` in `look/mod.rs` | In the game, straight and without a shade. It must still light the ring of 450 cm that the rules count as lit |
| Even light, fog | `AMBIENT`, `FOG` | In the game; lower for this corner |
| Bounced light | Steps B1 to B3 | Can start now, once builds are allowed |
| Grade | `grades/crushed_gallery.grade.json` | Numbers in `bunker-air.md`. Leave out `picture`, which names a file that does not exist. Steps C1 and C2 can start once builds are allowed |
| Dust in the beam; grains that fall | Steps E1 to E3 | Wait for `overnight/surfaces` |

## Sound

| Sound | File in `assets/gen/mine/audio` | State |
| --- | --- | --- |
| Grains falling | `pebbles_1`, `pebbles_2` | Exist, but play anywhere near the player by lot. Nothing ties them to this place, and doing so changes the hash |
| Wood that settles | `creak_1`, `creak_2` | The same |
| A roof about to go, one tile away | `roof_crack_1`, `roof_crack_2`, `roof_fall` | In the game at (15,7) |
| Draught at (14,7) | `draught_loop` | In the game |
| Steps on grit and splinters | `step_walk_1` to `_4`, `step_run_1` to `_4` | One kind of dry step for the whole mine; its own kind comes in pass 10 |
| The bulb's hum; the chain | none | Missing, not on a list |

The corner is judged as a picture, so none of these holds it up.

## Who can start, and on what

| Work | Can start | Waits for |
| --- | --- | --- |
| Shapes in `tools/meshkit`: rail, lamp, banks | When the computer is free. Needs no other branch | - |
| Poles and walls: run `scan_import.py`, look at ten walls in a row | When the computer is free | - |
| Floor, roof, shale, sets, broken cap, jack: run `corner_kit.py`, look at them | When the computer is free | - |
| Hollows behind the wall: name, size, triangles, script | Now | - |
| Pictures of stains: find or paint seven | Now for the search | - |
| Bigger pictures: fetch 110 MB, bake | When downloads are allowed | - |
| Bounced light and grade, B1 to B3, C1, C2 | When builds are allowed | - |
| Placing it all: `look/places.rs`, `look/gallery.rs`, `look/dressing.rs` | Last | `overnight/surfaces` with `overnight/detail`, then `overnight/models`, built and merged; the pieces |
| The two pictures and the frame time | After that | A GTX 1080 for the real number |

## Triangles

With what is placed in `corner.json`, the planned banks and boot, and no stains or other things, the four tiles come to 46,040, 45,040, 53,440 and, one level further, 11,744 triangles: 156,264 together. The plan has 52,600 to 59,800 for a near tile with things and stains, the most at the broken cap; camera 4 sees 257,000 in all by the plan's budget. The frame time is the plan's open point, see "Does it fit" in [mine-look.md](mine-look.md).

## Next step: the wood, and the stains on the corner

Felipe on the second preview of the corner: "yes looks more photoreal but its missing as you said stains; nature has variety and even wooden beams scratches etc. like option 2". Option 2 was: the same shapes, but the wood much darker, with coal dust and soot on it, before anything goes into the game. **The shapes stand.** In this order:

1. **Darker wood** in `tools/scan_import/timber.py`: coal and lamp smoke, most at the top; worn lighter where hands and shoulders rub; damp at the feet. By a colour painted on the corners of the mesh, not by more pictures. `glb.written` writes no corner colour yet, and `draw_corner.py` reads none.
2. **No two posts alike** in colour, thickness, lean and wear, from the seed of each piece. Today three scanned poles make all of them, and their lean and thickness differ little.
3. **Marks of work:** scratches, axe and saw marks, splits, old nails.
4. **The sawn boards over the caps** were the worst, pale and new. Since the third round they take the old wood of the poles, see `old_wood`; look whether that is enough.
5. **The plates of roof over the caps** show hard facets in the lamp. They come from `broken_edges` in `shell.py`, which gives every steep triangle a flat normal.
6. **The stains on the corner in the preview:** `draw_corner.py` knows no stains yet. The sheets come from the `stains` job; each job stands alone, so the corner job has to make the few it needs or take them from a cache.

Run it with a push to `overnight/art`. The words `without-corner`, `without-stains` and `without-creature` in the last commit message leave a job out, and a job whose files did not change ends at once if it passed before. The previews are drawn in Blender with a light of their own: they judge shape and picture, not the game's tone.

### What makes mine timber look old

Read off photographs of the real Chiflón del Diablo in Lota ([its gallery with chalk on the caps](https://commons.wikimedia.org/wiki/File:Interior_mina_Chifl%C3%B3n_del_Diablo,_Lota.JPG)) and of props in the [Philippstollen](https://commons.wikimedia.org/wiki/File:Phillipsstollen,_Grubenholz,_Sauerland_GLAM_360_PK.jpg), an old ore mine:

1. **Each log has a colour of its own:** grey, red brown and umber stand side by side in one gallery, and the oldest are nearly black.
2. **Dirt follows the place, not the log:** black and soft at the foot, where it runs into the floor; grey dust on what faces up; paler only where it is cut or rubbed.
3. **It has been worked and has worked:** cut heads, notches, long cracks along the grain, torn fibres, bent nails with rust round them.

### How it is made

| Point | Where | How |
| --- | --- | --- |
| Dark wood | `tools/scan_import/grime.py` | A colour on each corner of the mesh, multiplied with the picture: smoke from about the chest up, damp at the foot, a worn patch on the side to the way, dust on what faces up |
| No two posts alike | `timber.py`, `first_pole` | Each log takes its own piece of a scan, half of them upside down, 18 to 23 cm thick, up to 2.2 degrees off, bent by up to 2.5 cm; its tone is mixed from seven |
| Marks | `stains.json`, kinds `axe` and `split`; nails in `timber.py` | Cuts and cracks are stains, because no corner colour is that fine. Nails are 24 triangles each, near only, inside the old limits |
| Boards on the caps | `old_wood` in `timber.py` | The picture at its true size, and the same dirt |
| Roof plates | `broken_edges` in `shell.py` | Neighbours within 48 degrees share a normal |
| Stains | `specs/mine/look/marks/crushed_gallery.marks.json`, `tools/scan_import/stains.py` | The rules file of [bunker-air.md](bunker-air.md), read by the preview. New in it: `hangs`, a stain that starts at its thing and runs down |
| Dust on rock | `dusty_rock` in `grime.py` | The same corner colour on walls, roof, floor and shale, equal where two pieces meet. It stands in for the dirty layer of `bunker-look-order.md` and goes when that material is there |

Four bytes a corner: three for the colour, one for how much shine is left (soot is dull, rubbed wood is not). No new picture on the wood, no new triangle beyond the limits.

### What the engine needs before this can go in

**It does not read a corner colour today.** `import.rs` says of such a file "has colours painted on its corners, which are not shown" and draws it without them, so these sets would stand there in the pale wood of the pier. Wanted, and used by the layered wall material too:

1. `import.rs` reads `COLOR_0` into `Primitive`, white where a file has none.
2. `packed.rs` carries it: `SHADING_BYTES` from 20 to 24, as `Unorm8x4`. `skin.rs`, `bake.rs` and `detail.rs` build or copy primitives and must keep it; `detail.rs` should count it when it simplifies.
3. The surface shader multiplies its colour with the albedo and its fourth part with the shine. For the layered material the same four bytes are the weights of the layers: the material says which.
4. A test that a mesh without paint gives the same picture byte for byte, and the frame time before and after. The card reads four more bytes a corner; that cost is not measured.

**Stains are not in the engine either:** steps A1 and A2 of [bunker-air.md](bunker-air.md). Without them the wood is dark and uneven, but has no cracks, cuts or hands.

### What the fifth round shows

Drawn on `overnight/art-wood`, in Blender, beside the third round of the corner. The wood is dark and old at a glance, no log is alike in tone or cut, the boards no longer look new, the roof plates have lost their facets, and rock has dirt at its foot and smoke at its head. All 81 meshes stay inside their triangle limits. 342 stains of 41,279 triangles lie on the four tiles, about 86 a tile where `bunker-air.md` planned eight: **the engine must be measured with that, or the list shortened.**

Still wrong:

- The wood is soft up close: 1024 pixels for a whole pole. A larger picture, or a fine second one laid over it, is the cure; no paint is.
- Everything turns orange in the lantern of the preview, so grey and brown logs come closer together than in even light. The game has another light.
- Two splinters on the first bowed cap lie on it like chips of plywood: flat triangles.
- Scratches by carts still run round a post like a string, as their sheet was made for a flat wall.
- The roof is drawn out where it steps down over a cap, seen from right below.
- Rail, sleepers and jack are as clean as before.

Next step: `COLOR_0` in the engine, points 1 to 4 above, then these sets in the game.

## Next step: the kit for the whole mine

The pieces, their limits and their places are in `specs/mine/look/kit.json`; `tools/mine_kit/lay.py` lays them on the map and writes `specs/mine/look/laid.json`; `tools/mine_kit/mine_kit.py` makes them; `tools/mine_kit/draw_mine.py` draws the views in Blender; `tests/tools/test_mine_kit.py` checks limits, the free way, joins and that no two of ten sets in a row are alike. The open choices are in [kit-open-choices.md](kit-open-choices.md).

To make and draw, with a Python that has `pymeshlab`:

```
python -I tools/mine_kit/lay.py
python -I tools/mine_kit/mine_kit.py --sources work/models-in --surfaces work/cc0 --out work/kit-out --again
blender -b --factory-startup -P tools/mine_kit/draw_mine.py -- --made work/kit-out work/cloud-art/made-wood-5 --out work/kit-drawn/r2
```

What the first round of drawings shows, view by view:

- 3, long haulage: reads as a timbered road, but the wood is clean and of one brown, and three sets a tile hide the walls.
- 4, crushed gallery: the coal wall is pale grey like plaster; the roof is one flat slab.
- 5, horse road: lagging boards behind the posts read well.
- 6, boarded road: unlike any other place; the boards are too clean.
- 7, crossroads: reads as a crossing; pale dust band too strong.
- 8, machine room: almost black in the drawing, nothing can be judged.
- 9, pillars: an orange band of dust runs along the wall at one height.
- 10, cage: brick too red; the crib's logs have six flat sides and float.

Rounds two to four, each on a sheet in `work/kit-drawn/r2` to `r4`; today's views beside the fourth are `work/kit-drawn/mine_kit_before_after.jpg`:

- Round two: the wood came out in patches of orange and pale grey with hard edges, because grey and brown were mixed by a blotch inside each log. Now a log is grey or brown as a whole and only its shade varies.
- Round three: wood even but brighter than the tile; the machine room could be seen for the first time: plain brick, a pale band of dust far too bright on the coal beside it.
- Round four, what is still wrong: the wood is cleaner and paler than the tile's and has no soot under the roof; posts are all of one thickness; coal walls are grey, not black; the brick picture is red however its colour is set; roofs are flat slabs; the crib over the cage has six-sided logs; the pillars show an orange band at one height; the floor is one grey gravel everywhere. The machine, the cage's gate and the marks on the caps are today's objects and are not in these drawings.
- What the rounds do show: the boarded road, the horse road with its lagging, the brick rooms and the crossing can be told apart at a glance, which today's views cannot.

### Rounds five to eleven, and the kit in the game

**The game draws the kit.** On `overnight/mine-new` (from `overnight/joined-2`), `crates/tickora-mine/src/look/laid.rs` reads `specs/mine/look/laid.json` and, when `TICKORA_MINE_KIT` names the folder the kit was made into, `tunnel` in `look/gallery.rs` places the table's pieces in place of today's floor, roof, walls, banks, roof steps, frames and straight rail, each at the level of detail its distance asks for. Without the variable nothing changes: no file is read and the same meshes are drawn. No rule of the game and no hash is touched. Today's alcoves, bends of rail, lamps, objects and marks stay. GitHub builds it, tests it and draws the twelve views before and after on every push (`.github/workflows/mine-new.yml`, which takes the kit from the last good `art` run on `overnight/art-wood`).

```
python -I tools/mine_kit/mine_kit.py --sources work/models-in --surfaces work/cc0 --out work/kit-out --again
TICKORA_MINE_KIT=work/kit-out cargo run --release -p tickora-mine --example mine_shot -- --out work/kit-drawn/after
TICKORA_MINE_KIT=work/kit-out cargo run --release -p tickora-mine --example mine_walk_cost
python -I tools/mine_kit/pairs_sheet.py before after --out pairs.jpg
```

The folder must also hold `cutwood`, `iron`, `steel` and the materials of the old shale plates, which the corner's tools make (the `kit` job of `art.yml` copies them in).

**What the rounds changed.** Round five and six were judged in Blender and made everything darker, as the planner's list asked: darker wood with soot under the roof, each set its own thickness, dark ends of logs, black coal, greyed and larger brick, roofs broken into plates with hard edges, two sizes of stone on the floor, fewer and uneven sets, packing whose logs lie close. **Then the game drew it and nearly all of it was black:** Blender's lamp is far stronger than the game's lantern, so a tone that looked pale there is dark here. Rounds seven to eleven were judged only in the game, on GitHub, and took the tones back up. From now on a tone is set in the game, never in Blender; the Blender drawing judges shape only.

**One fault found on the way:** the game replaces every material whose name ends in `_wet` by a wet skin (`BY_PART` in `look/real.rs`), so the wet brick lost its layers and showed its weights as red, green and blue. Its materials are now called `look_brick_damp`, `brick_damp` and `brick_damp_lost`. A kit material must not end in `_skin`, `_belly`, `_wet` or `_eye`.

**View by view, the game with the kit against today's**, from `work/kit-drawn/engine-9/pairs.jpg` and `engine-10/pairs.jpg` (640 pixels wide, GitHub's software renderer):

| View | Better than today's at first sight | Why |
| --- | --- | --- |
| 3, long haulage | no | the tile under the eye drew no set, so nothing near catches the lantern and the coal walls stay black; today's frames read at once |
| 4, crushed gallery | about even | round logs and a real wall of shale, but darker, and the chalk mark on the cap is gone |
| 5, horse road | yes | logs with bark of unlike thickness, boards behind them |
| 6, boarded road | yes | walls of boards with black gaps; no other road looks like it |
| 7, crossroads | no | a broken roof of coal that the light does not reach; darker than today's |
| 8, machine room | about even | a wall of old brick beside the machine, the roof lost in black |
| 9, pillars | about even | the same room, a little darker |
| 10, cage | about even | brick and a crib over the cap; the roof shines too blue |

Near The Bunker: none yet. What is missing most is light on the surfaces, not shape: bounced light, stains, and things lying about. The walls of layers are soft from two metres (view 4 close) where today's coal glitters.

**What repeats:** the three scanned poles make every round log, the one wood picture every sawn piece, one rock picture every floor; eight wall pieces a kind.

### Measured: the whole mine, today's and with the kit

`mine_walk_cost 3 1920 1080` on `overnight/mine-new`: every one of the 166 open tiles under ground, looking north, east, south and west, generator running, lantern lit, three counted frames a look. RTX 3060, release build, the kit of round twelve. **Other programs were compiling on the processor at the same time**, so the processor's times and the slowest frames are too high by an unknown amount; the card's times are its own clock. The last row is a sum, card x 1.43 and processor x 1.25, not a measurement on a GTX 1080.

| | Today's mine | With the kit |
| --- | --- | --- |
| Card, middle and slowest 1%, ms | 3.68 and 11.13 | 4.38 and 20.79 |
| Processor, middle and slowest 1%, ms | 2.73 and 12.07 | 3.30 and 10.18 |
| Whole frame, middle and slowest 1%, ms | 8.23 and 37.12 | 10.61 and 42.31 |
| Triangles drawn, middle and slowest 1% | 4,976 and 14,284 | 34,554 and 89,924 |
| Triangles in shadow maps, middle and slowest 1% | 2,168 and 9,026 | 28,672 and 112,442 |
| Loading to the first picture, with every mesh sent, s | 7.6 | 11.3 |
| Memory of the program at the end, MB | 497 | 760 |
| Pictures on the card, MB | 2 | 103 |
| Sum for a GTX 1080, middle, ms | 8.67 | 10.39 |
| Sum for a GTX 1080, slowest 1%, ms | 31.01 | **42.45, over 33.3** |

**The middle frame holds 30 a second with room; the slowest 1% does not.** The slowest looks with the kit are at the crossroads and the roads beside it (rows 3 and 4, columns 7 to 16), where the card alone takes 15 to 30 ms. What goes first, in this order:

1. **Shadow maps draw the kit at the level of detail of the eye:** 112,000 triangles in the slowest looks, twelve times today's. A shadow needs the far level, or the sets and walls only without floors, packing and small pieces.
2. The three levels change at 8, 18 and 36 m, counted from the eye to the middle of a tile; at a crossing four roads of near pieces are in view. Bring the first change nearer, to 6 m.
3. Only then fewer triangles in the pieces themselves: walls of layers have 2,000, floors 2,000, a set 1,400 to 2,600.

Measure again with nothing else running before any of this is decided.

**Why the kit was dark in the game, and the mend,** are measured in `docs/design/mine-light.md` on `overnight/mine-new`: the bulbs light the floor alone, the lantern lights only what is straight ahead, and the surfaces give back a twentieth. `tools/mine_kit/albedo.py` measures the last. Item 1 below is answered there; items 2 to 5 stand.

Still to do, in this order:

1. Light: the kit's surfaces are darker than today's in the game. Either the lantern and bulbs get stronger for the kit, or walls and roofs get lighter still. Decide with both pictures side by side at 1920x1080 on the card.
2. View 3: a set near the eye, or the haulage among the places where three sets stand.
3. The marks on caps and what hangs from frames stand where today's frames stood; move them to the kit's sets.
4. Banks at the foot of walls, the fallen galleries of the table and bends of rail are not drawn from the kit.
5. Views 1 and 2 are above ground, which the kit does not lay.
