# The target corner, piece by piece

The one corner that goes to final quality first: the crushed gallery, tiles 9 to 12 of column 7, 12 m of straight tunnel. The plan is [mine-look.md](mine-look.md), the data `specs/mine/look/`. This page is the list for whoever builds it. **None of it is built.**

- **Order and numbers:** [bunker-look-order.md](bunker-look-order.md) gives the steps; light numbers are in "The light, in numbers" of [mine-look.md](mine-look.md), not here.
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
| Walls, 8 of 12 | `look_wall_shale_low_a` to `_l` | `tools/scan_import/walls.py`, `specs/mine/scans.json`, from `dark_rock` and `dark_rock_02` | Script on `overnight/models`, never run in full, never seen. **Now at 2,000 triangles, with three layers painted on their corners** (solid, broken, dust) | A run; the painting rule in the script; the material kind `layers` |
| Shale that leans in at the top | no name yet | Own, plates let into the wall above 193 cm, or within 10 cm below | Missing in script and list | A mesh agent |
| Hollows of half a metre | no name yet | `rock_face_01`, `rock_face_02`, set behind the wall | Downloaded; no script cuts them | A mesh agent |
| Roof, stepped, 200 to 230 cm high | no name yet | Shape: own. Picture: `wall_shale` | Missing: no script and no entry in `assets.json`. Today's three roofs all hang at 220 | A mesh agent |
| Fallen plates below their hole | no name yet | `dress_rubble_a` to `_c`, `rubble_slab` as a first shape | Those exist, low in detail | A mesh agent |
| Floor that rises to the walls, trodden in the middle | no name yet | `rocky_trail` | Downloaded; no script and no entry | A mesh agent |
| Banks | `gallery_bank_a`, `_b` | `tools/meshkit/gallery.py`, material `culm` | In the game with 40 triangles; 2,500 planned | A mesh agent |
| Sets with a bowed cap, 2 | `look_set_bent_cap` | `tools/meshkit/gallery.py`, poles of `modular_wooden_pier` | On the list, not made | A mesh agent |
| Sets with a split post, 2 | `look_set_split_post` | The same | On the list, not made | A mesh agent |
| Leaning sets, 3 | `look_set_leaning` | The same | On the list, not made | A mesh agent |
| Poles for the three above | `scan_post_a`, `scan_post_b`, `scan_cap` | `tools/scan_import/scan_import.py` | Made once into a scratch folder; only measured | A run |
| Broken cap on a chain, one post bowed | `look_broken_cap` | Own, `tools/meshkit/events.py` | On the list, not made. The V may reach 37 cm below a roof of 230, cap included | A mesh agent; the choice of a deeper V |
| Chain | part of the broken cap | Own | No chain exists in the kit | The same |
| Rail, worn on top, sleepers half sunk | `gallery_rail` | `tools/meshkit/gallery.py` | In the game with 108 triangles; no better one is on a list | A mesh agent |
| Lamp and bulb, hanging crooked | `gallery_lamp`, `gallery_lamp_bulb` | `tools/meshkit/gallery.py`; `lightbulb_01` for the bulb | In the game, straight, 32 and 64 triangles. The better bulb is not downloaded | A mesh agent |
| Jack left under a cap | no name yet | Own | Missing, not on a list | A mesh agent |
| One boot under rubble | no name yet | Own | Missing, not on a list | A mesh agent |
| Splinters at the posts, wedges, wire | no name yet | Own | Missing, not on a list | A mesh agent |
| The player's lantern and hand | `hand_lamp` | `tools/meshkit/hands.py`, `objects.py` | In the game. In every picture, so its brass and sleeve count | New pictures of `brass`, `sleeve`, `flesh` |

Give the new pieces names that start with `look_`, and add them to `assets.json` with their triangles before making them.

## Pictures

| Picture | Size | Source | State |
| --- | ---: | --- | --- |
| `wall_coal`, `wall_shale`, with tinted `wall_pale` and `wall_ochre` | 2048 | `dark_rock`, `dark_rock_02` | Downloaded, not baked |
| `floor_rock` | 2048 | `rocky_trail` | Downloaded. Nothing bakes it yet |
| `pole` | 1024 | `modular_wooden_pier` | Downloaded; baked once with the poles |
| `gravel`, `culm` | 2048 | `rocks_ground_02` at 2k | Not downloaded; `large_surfaces.json` has the entry |
| `rust`, `steel`, `iron`, `slate` for rail, chain and jack | 1024 | `large_surfaces.json` | Sources at 2k not downloaded |
| `brass`, `sleeve`, `flesh`, `wrap` for the hand | 1024 | `large_surfaces.json` | The same |
| Leather for the boot | 1024 | none chosen | Missing |
| Heights for relief | 2048 | What `walls.py` leaves over | Not written, step D3. The corner does not need it |

Each needs its `materials/<name>.material.json`, which only `overnight/surfaces` reads.

## Stains

The rules go in `specs/mine/look/marks/crushed_gallery.marks.json`; two of them stand as an example in [bunker-air.md](bunker-air.md). **No picture of a stain exists and no source was looked for.**

| Stain | Material | Where |
| --- | --- | --- |
| Coal dirt below the knee | `marks/dirt` | Walls and posts, to 50 cm |
| Soot over the lamp | `marks/soot` | Roof at (11,7), one |
| Cracks | `marks/crack` | Shale beside the broken cap, by hand |
| Rust runs | `marks/rust_run` | Below chain, wire and jack, by hand |
| Hand marks at shoulder height | none of the six ready materials | Posts, by hand: a seventh picture |
| Damp, chalk | - | None here: the place is dry |

Until steps A1 and A2 are built, they are thin meshes, and dust is left out or made the same way. The sheet says which.

## Light and air

| Part | Where it is set | State |
| --- | --- | --- |
| Open lantern, 124 degrees, 9 m, with shadows | `beam` in `look/mod.rs` | In the game; new brightness and falloff in step 1 |
| Shut lantern, 53 degrees, 13 m, with its pattern | The same | In the game; a sharper edge is planned |
| Bulb at (11,7): a spot, a fill light, glow sprites, a housing light, dust and a fog box | `ceiling_lamps` in `look/mod.rs` | The spot and a glow are in the game; the rest is steps 1, 3, 7 and 8. Its reach of 500 cm keeps the ring of 450 cm that the rules count as lit |
| Even light, fog | `AMBIENT`, `FOG` | In the game; warm from step 1, even light to nought after the bake |
| Bounced light | Steps B1 to B3 | Can start now, once builds are allowed |
| Grade | `grades/crushed_gallery.grade.json` | Numbers in `bunker-air.md`. Leave out `picture`, which names a file that does not exist. Steps C1 and C2 can start once builds are allowed |
| Dust at the bulb and in the beam; grains that fall | Steps E1 to E3 | Wait for `overnight/surfaces` |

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
| Shapes in `tools/meshkit`: broken cap, three kinds of sets, roof, rail, lamp, jack, boot, splinters | When the computer is free. Needs no other branch, except the poles | - |
| Poles and walls: run `scan_import.py`, look at ten walls in a row | When the computer is free | - |
| Floor and roof from `rocky_trail` and `wall_shale`: a script beside `walls.py` | Now, on `overnight/models` | - |
| Names, sizes and triangles of the pieces without a name | Now | - |
| Pictures of stains: find or paint seven | Now for the search | - |
| Bigger pictures: fetch 110 MB, bake | When downloads are allowed | - |
| Bounced light and grade, B1 to B3, C1, C2 | When builds are allowed | - |
| Placing it all: `look/places.rs`, `look/gallery.rs`, `look/dressing.rs` | Last | `overnight/surfaces` with `overnight/detail`, then `overnight/models`, built and merged; the pieces |
| The two pictures and the frame time | After that | A GTX 1080 for the real number |

## Triangles

A near tile here came to 52,600 to 59,800 with its things and stains, and camera 4 to 257,000, when walls had 8,000 triangles. With walls of 2,000 a near tile loses 22,500 of those; the script has not been run again. The frame time is the plan's open point, see "Does it fit" in [mine-look.md](mine-look.md).
