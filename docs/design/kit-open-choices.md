# The kit: open choices

Every choice below was taken as the recommended option while Felipe was away and is still his to make. Each row names the options, what was taken and how to undo it.

## The kit of the target corner

The numbers and the reasons are under "The kit of the target corner" in `docs/design/scanned-models.md`. Nothing the game loads has changed. Frictional's guide that could be read says nothing on caves; it turns and scales repeated pieces and lays dirt decals on floor and wall.

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| Picture of the roof | its own at 1024; the walls' shale at 2048 | its own at 1024, as asked until he decides. **Recommended is the walls' shale:** no memory in place of 16 MiB, and sharper. This stands against "The picture of the roof" under "Walls without a line" | `picture` of `roof` in `specs/mine/look/corner.json` |
| How floor and roof meet the wall | run on behind it; a trim or heap at every edge | run on behind it. Any piece fits, at the price of a hard edge until dirt covers it | the last of `knots_cm` |
| How far the floor rises | 10 cm at the wall; more; flat | 10 cm, because the rules know a flat floor | `rise_cm` |
| Floor at a crossing | two pieces that run out level; the same floor everywhere | two pieces | `raised` |
| Height of every roof's end | 220 as today; following the steps | 220, so that old and new roofs meet | `level_cm` |
| How far the broken cap sinks | 15 cm, about all that 193 cm allows; a deeper V under an opened roof | 15 cm | `sink_cm`, and `highest_cm` of the roof |
| Timber of the sets | scanned poles, bent and split by a script; own logs in `tools/meshkit` | scanned poles, so they are not made in `meshkit` as the plan had it | the commits of `timber.py` |
| Green moss on the poles | taken out of the picture; left | out: moss needs light | `moss` in `specs/mine/scans.json` |
| The jack | own shape; a bought scan | own: no free one was found | `jack` in `corner.json` |
| The boot | the free rubber boot, mostly hidden; one made by a person or a generator; none | left missing. A leather boot made for it is recommended | `asked` in `corner.json` |

## Old wood and stains on the corner

How it is made is under "How it is made" in `docs/design/target-corner.md`. Nothing the game loads has changed. The Bunker breaks repetition with a colour painted on the corners of the wall and about three stains on each piece (`docs/design/bunker-look-order.md`).

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| How the wood gets dark | a colour on the corners of the mesh; a second, dark picture | the corner colour (recommended): each log differs, no memory for pictures, and the layered walls need it too. The engine does not read it yet | `grime.painted` in `build` of `timber.py` |
| Dust on walls, roof and floor | the same corner colour until the layered material is there; stains only | the corner colour | `dusty_rock` |
| Cracks and axe cuts | two small new sheets of stains; shape | sheets, because the triangles of a log do not reach that fine. Room was made by halving the sheet of scratches, 12 to 6 pixels a centimetre | `axe`, `split`, `scratch` in `stains.json` |
| Stains on this corner | about eight a tile, as `bunker-air.md` planned; many small ones on the wood besides | many small ones, because one log needs a crack, a cut and a scratch to look used. Their cost in the engine is not measured | `each_square_metre` in `crushed_gallery.marks.json` |
| How far posts differ | 18 to 23 cm thick and 2.2 degrees off plumb; more | as named: the way stays free and the shapes he approved stay | `POST_THICK_CM`, `UPRIGHT_DEG` |
| White or yellow mould on the wood, as on real props | none; some | none: this place is dry | - |

Next step: when Python may run again, the list for the target corner under "To run" in `docs/design/scanned-models.md`, from its first line.

## The kit for the whole mine

The pieces are listed in `specs/mine/look/kit.json`, the rule that lays them is `tools/mine_kit/lay.py`, and its result is the table `specs/mine/look/laid.json`. Nothing the game loads has changed: the game does not read the table yet. The Bunker builds walls from three mixed layers and breaks repetition with a colour painted on the corners (`docs/design/bunker-look-order.md`).

| Question | Options | Taken | Undo |
| --- | --- | --- | --- |
| Walls of the mine | three mixed layers on 2,000 triangles; dense rock of 8,000 | layers as the rule, dense rock on three named walls. He has not chosen between A and B of `work/cloud-art/layers/both_walls.jpg` | `walls_by` in `kit.json`, then `lay.py` |
| Which walls are dense | none; a few named ones; all | three: the machine room's glittering coal and two low shale walls in the crushed gallery | `special` in `kit.json` |
| Why wood was soft | one scanned picture stretched over each log; fine pictures that repeat, mixed as three layers (grey, brown, black) | layers. Not yet seen in the engine | `timber_by` in `kit.json` |
| Coal and shale walls and roofs | one material of three layers for all; one per kind | one, `look_seam`: coal, shale, pale dust. Fewer pictures in memory | `materials` in `kit.json` |
| A place with two wall kinds (a, o) | split by the order of its tiles; mixed by chance | split, so that a stretch reads as one bed | `walls` of the place |
| Roof heights | from `places.json` as today, with three fits (pressing on the caps, resting, open above them) | as today | `roof_fit` of the place |
| Lamps | at the height of the table, under the roof piece | from the table (`lamps_cm`) | `lay.py` |
| Is a set turned half round another set | yes; no | yes: its lean and its marks change sides | `combos` in `lay.py` |
| How often a set has failed | at most every third; by chance | every third | `failed` in `kit.json` |
| Sets added to places | boarded and cribbed in f, l, d, p; sound as a filler in o | added, because ten unlike sets in a row need more than those places had | `sets` of the place |
| Floors and roofs turned by chance | no; yes | no: the picture runs on from tile to tile | `fitted` in `lay.py` |
| How the game gets the placing | a table made by the script that Rust only reads; the rule written again in Rust | the table: one rule in one language, and no state of the game is touched | `laid` in `kit.json` |
| Rails on a bend or a swerve | today's pieces; new ones | today's; only the straight rail has dirt | `rail` in `kit.json` |
| Limits for pieces `budget.json` does not know | packing 620, 200, 100; heap 1,800, 600; far rail 130; far doubled set 200 | as named | `triangles` in `kit.json` |
| New free pictures | bark (`bark_brown_02`) and limewash (`white_plaster_rough_01`) from Poly Haven, 1k | fetched to `work/cc0`, out of git, listed in `work/cc0/kit_sources.json`. To add to `specs/mine/cc0_textures.json` and the credits when the kit goes into the game | `pictures` in `kit.json` |
| How many sets stand in a tile | three everywhere as today; fewer and uneven where the rock holds | three stay in the crushed, pressed and boarded places (d, e, f, h, l, q); elsewhere a tile takes one of seven ways to stand one, two or three sets on the game's three spots, so the walls show | `stand` and `close_in` under `timber` in `kit.json`, then `lay.py` |
| One thickness of timber | all posts 18 to 23 cm; each set its own | each set its own: posts from 14 to 26 cm, caps 16 to 21 cm | `OWN_THICK` in `wood.py` |
| The dense wall of the machine room | kept; a wall of layers like the rest | a wall of layers: its pale band shone orange beside the bulb | `special` in `kit.json` |
| Brick | the picture's red; greyed | greyed to a quarter of its colour and twice as large, with soot in patches | `saturation` and `repeats` in `kit.json` |
| How the game gets the kit's pieces | built into the program like today's meshes; read at start from a folder | from a folder: 795 meshes and their pictures, about 32 MB, are not final and would grow the repository and every build. The game draws the kit only when `TICKORA_MINE_KIT` names that folder, and without it nothing changes | `crates/tickora-mine/src/look/laid.rs` on `overnight/mine-new` |
| A name the game and the kit both use (`iron`, `steel`) | the game's wins; the kit's wins | the game's, so today's objects keep their look | `dress` in `laid.rs` |
| A tile one of whose pieces is not in the folder | the game stops; that tile is drawn as today | as today, and the missing names are printed | `read` in `laid.rs` |
| Lamps under the kit's roofs | at today's height; at the table's | at the table's (`lamps_cm`), so a lamp hangs from the roof piece made for it | `ceiling_lamps` in `look/mod.rs` |
| What the kit does not draw yet in the game | banks at the foot of walls, the fallen galleries of the table, bends of rail | today's bends of rail stay, banks are left out, a fall is drawn as today | `tunnel` in `look/gallery.rs` |
| Over the frame time in the slowest 1% (42.45 ms summed for a GTX 1080, of 33.3) | leave the kit off until it is mended; shadows from the far level; nearer changes of level; fewer triangles a piece | nothing built: the kit stays off by default, and the order to try is in "Measured" of `docs/design/target-corner.md` | none needed |
| Tones of the kit | set in Blender's drawing; set in the game | in the game: Blender's lamp is far stronger than the lantern, and what looked pale there was black here | the colours in `kit.json` and `STYLES` in `wood.py` |
