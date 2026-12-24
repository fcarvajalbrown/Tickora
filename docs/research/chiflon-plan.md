# El Chiflon del Diablo: build plan

All proposed changes had a verdict. The tile map, the coordinate offset, the arch offset and the package split below are my integration work and nobody has checked them a second time. Loop safety for the three weak tiles was checked by script on the proposed grid. Nothing was built or run.

Dropped: a separate mine yard, a separate stove room, the skyline and No. 18 house (deferred), the draught hearing rule (sacking strips only), flooding (a pipe and puddles only), lamp swapping at a rack, rebuilding the map into pillar panels, falling water streaks, an extra painted board (the real entrance sign and lettered wall already name the mine).

## 1. Path from surface to lift

1. Start in the lamp room, facing the door: stove embers, clerk's table with open register, board of numbered hand lamps. Six slow bell strokes and wind; control is immediate.
2. Take the lamp (E). The door unlocks.
3. Step into the shed. To the left is the black wall lettered CHIFLON DEL DIABLO; to the right, past carts, logs and winch, the way down. The key list appears here.
4. Reach the landing of the cutting: brick walls, painted sign over the arch, rails left, stair right, yellow handrail between.
5. Go down the stair (about 5 m) through the arch into the masonry vault with crown bulbs.
6. Two tiles past the arch, a crack, then the roof falls behind you. A faint slot of sky remains. A distant monster sound, no hunt.
7. In the timbered galleries, follow chalk numbers and arrows. Avoid marked weak roof, or run it to cut off a pursuer.
8. Keep the generator fuelled from the cans.
9. At the cage, with power, ring the bell: one stroke, then three. The cage takes 10 to 15 s; the monster can hear the bell.
10. Step into the cage. Win card with Lillo's closing clause.

## 2. Tile map

One character per 3 m tile, north up, same notation as `specs/mine/layout.txt`.

```
   0123456789012345678901234
 0 #########################
 1 #######..o....o...#####L#
 2 #######.#####.###.#####.#
 3 ##F....ok###...wo....o..#
 4 ##.####.####.###.#.#.####
 5 ##.####.##...o.#.#F#.####
 6 ##....o.##w###.#.###o####
 7 #######.##.###...###.####
 8 ##..o......M..o#.....####
 9 ##.####.#####.##.###.####
10 ##.####.##G.#.##.###F####
11 ##o####o##....o#.########
12 ##w####.##.###.#.o..#####
13 ##......o..###.....o#####
14 ##.####.######.####.#####
15 ##o####.#F.o...####.#####
16 ##.####.####.######F#####
17 ##..o...o...o.###########
18 ###.###.#################
19 ###.###o#################
20 ###.....#################
21 ###t#####################
22 ###b#####################
23 ###A#####################
24 ##rv#####################
25 ##rv#####################
26 ##rc#####################
27 ##xhx####################
28 ##xhx####################
29 ##xhxRn##################
30 ##xhDRS##################
31 ##aaa####################
32 ##aaa####################
33 #########################
```

Existing: `#` rock, `.` tunnel, `o` lamp tile, `S` start (moved), `L` lift, `G` generator, `F` fuel, `M` monster.

| New | Meaning | Walk | Sight | Floor height |
|---|---|---|---|---|
| `a` | shed apron, open sky; lettered wall on its south face | yes | yes | +5 m |
| `h` | shed walkway, open rafters | yes | yes | +5 m |
| `x` | shed solid: carts, logs, planks, winch | no | yes | +5 m |
| `R` | lamp room floor | yes | yes | +5 m |
| `D` | lamp room door | after lamp taken | after lamp taken | +5 m |
| `n` | lamp board pickup | yes | yes | +5 m |
| `c` | cutting landing | yes | yes | +5 m |
| `r` | rails strip | no | yes | follows stair |
| `v` | stair | yes | yes | ramps down |
| `A` | arch, first vault tile, foot of stair; fall lands here | until the fall | until the fall | ramps to 0 |
| `b` | vault | yes | yes | 0 |
| `t` | vault, fall trigger | yes | yes | 0 |
| `w` | weak roof (3, all on loops) | until it falls | until it falls | 0 |
| `k` | cart wreck in a dead end | no | yes | 0 |

Code rules:
- 12 surface rows (21 to 32) are added on the south. Define `SURFACE_ROWS = 12` and use `rows - 1 - SURFACE_ROWS - row` in `centre`, `tile_at` and `touches`, so every existing world coordinate stays the same.
- `S` starts facing west (yaw -9000).
- Before the fall the monster never targets, sees or hears into rows 21 to 32. After it, rows 21 and 22 are ordinary tunnel.
- Height is view only: eye, meshes, lights and sounds follow it on the stair. The sim stays flat.
- The cutting is 4.5 m wide: walls at -3.0 m and +1.5 m from the centre of column 3. Arch and vault walls at -2.3 and +1.45 m, rails inside on the left, handrail on the tile edge at -1.5 m. No mesh is inside the player's reach.

## 3. Build packages

Start after the running air, gui and rules branches are merged (rules touches `sim.rs`).

Shared checks for every package:
- Render the same views before and after, set them beside the named photos (`work/chiflon/ref/`) and the closest Bunker frames, have the claims checked a second time, and append to `docs/research/bunker-audits.md`.
- Keep `every_tile_and_heading...` under 25,000 triangles.
- Report `measure` median frame time at 1920x1080 before and after. Reference: about 5.2 ms on the RTX 3060. Target: 16.7 ms on a GTX 1080 (our chosen target; no GTX 1080 has run it).
- No alpha blending, alpha test or MSAA: signs and chalk are opaque, and no thin bars or mesh.
- Each builder owns a new spec folder `specs/mine/<package>/pieces.json`, its own meshes and its own textures.

### Wave 0: one builder alone

**0. Foundation.**
- Owns `grid.rs`, `specs/mine/layout.txt`, `sim.rs`, `component.rs`, `monster.rs`, `movement.rs`, `power.rs`, `scenarios/`, and the split of `look.rs` into `look/mod.rs` plus one empty file per package.
- Targets: all new cells (`w` and `k` inert except collision), height ramp, lamp pickup and door, monster surface rule, all new materials registered with placeholders, updated normal-map test, a `start: underground` scenario option so existing input logs still begin at the old start.
- Check: walk the path in shots with placeholder meshes; tests pass; record the current heaviest triangle count and split the headroom among packages.
- Frame time risk: low. The sim change alters state hashes and goldens.

### Wave 1: three in parallel

**A. Surface and entrance.** Owns `look/surface.rs`, surface specs, `tools/signs/`.
- Room: pale yellow plank walls; black hooded stove about 1.2 m with embers and flue (one weak orange light); table and open register; timber board with numbered iron hooks, 3 rows of low-poly lanterns, some empty; small-pane windows; dim blue doorway with the stretcher cage against one weak lantern.
- Shed: exposed rafters at about 3.5 m with sky strips; plank carts 1.5 x 0.8 x 0.9 m with rock, log stack, broken planks, winch drum 1.2 m with cable. No museum plates.
- Lettered wall: black vertical planks, white capitals about 1 m, small DEL.
- Cutting: black-stained brick about 5 m high, rusted uprights and diagonals every 3 m, loose cables, hooks, moss low on the right wall.
- Facade: yellow-ochre, red-edged arch; our own painted sign with name, two bare-backed miners and two carts. No slogan, notice or dates.
- Stair: ridged grey treads 0.3 m, risers 0.17 m. Rails 0.6 m gauge on pale sleepers. Yellow iron handrail 1 m, posts every 1.5 m.
- Sky: flat dark blue-grey.
- Photos: `sala_espera`, `lampareria`, `Mina_Chiflon.jpg`, `Chiflon_del_Diablob.jpg`, `Mina_Chiflon_del_Diablobb.jpg`, `Mina_Chiflon_del_Diablob.jpg`, `Chiflon_Stairway.jpg`.
- Frame time risk: medium to high. Longest view and most new meshes; instance the steps, sleepers and lanterns.

**B. Gallery shell and vault.** Owns `look/gallery.rs`, gallery specs, gallery textures.
- Walls in stacked relief: near-black coal 0 to 1.25 m (specular 0.2 to 0.3, high power), dark lip, pale mottled band to 1.55 m overhanging at most 0.10 m (some olive-yellow, some nearly absent), thin ochre, grey shale above. Heights continuous; relief depth about 0.10; under 150 triangles per wall; no visible two-panel repeat.
- Frames: 3 sets per straight tile at about 1 m, none through a lamp; rough grey-brown posts 0.20 to 0.24 m at y = +/-1.34 to 1.38 m; hewn flat cap 0.18 m, underside 1.93 to 1.98 m.
- Roof: stepped blue-grey shale at about 2.20 m in timbered galleries; 2.5 m at lift and vault. Sagging slab no lower than 1.95 m and only beyond |y| 0.8 m. Flush lamp, lowest point at least 1.95 m, light lowered to match.
- Floor: grey-brown walkway, coal-black banks 0.15 to 0.3 m beyond |y| 1.15 m, at most 150 triangles per side.
- Rails only in the vault and one haulage route to the lift (tile list in code): dark rust with bright top, grey-black irregular sleepers.
- Vault (`A`, `b`, `t`): sooty grey-brown masonry courses, crown 2.35 m above the walk, 8 arc segments, handrail, 2 cables on the left, 2 warm view-only bulbs on generator power counted in the 9-light limit.
- Photos: `veta_carbon`, `Interior_mina...`, `Walking_through_Chiflon.jpg`, `tosca`, `interior_entrada`, `bio_bajando.jpg`.
- Frame time risk: high. Frames alone are about 324 triangles per tile and share the 25,000 limit.

**C. Held and machine objects.** Owns `look/objects.rs`, `hands.rs`, `tools/meshkit/hands.py`, object specs.
- Lantern: aged brass, 0.28 x 0.13 m, font, glass with flame visible from the player, 4 rods at least 8 mm, vented cap, bail held by a closed fist; about 800 triangles; same click and beam origin.
- Generator within 2.0 x 0.9 m: finned cylinder, spoked flywheel, cable drum, tank, exhaust, black oiled iron; round lamp still red off and green on; about 2,500 triangles.
- Can 0.34 x 0.17 x 0.42 m, chamfered, pressed X, three-bar handle, worn medium red; fix the carry pose.
- Cage 2.2 x 2.2 m, top 2.10 m, ring radius 0.15 m ending near 2.42 m, cable into a black hole, bars at least 25 mm at 0.25 m on 3 sides, dull yellow corners, dark floor plate, barrier folded aside, bell post. Keep the blue light; about 1,200 triangles.
- Photos: `bio_ascensor.jpg`, `Mine_Entrance.jpg`; `Mina_Chiflon.jpg` (drums) as style only. No photo exists for the lantern, generator or can: judge those against our `hands_on`, `hands_carry`, `generator`, `lift` frames.
- Frame time risk: low to medium.

### Wave 2: three in parallel

**D. Dressing and lettering.** Owns `look/dressing.rs`, dressing specs and textures.
- Chalk as opaque strokes on about 1 cap in 6: gallery number and arrow, about 25 cm, readable at 6 m, no dates.
- Black plaques 0.60 x 0.25 m: SECTOR WINCHES at the generator, ASCENSOR with arrow at 2 or 3 junctions, one warning.
- Braces at 1.2 m along the posts; 2 or 3 planks above 0.5 m on 1 wall in 5.
- Barricade to 1.2 m at dead end (17,13); coal face with 3 to 5 logs at (10,11); cart wreck at (3,8), about 600 triangles.
- Low black alcove wall variant, 2.2 x 1.0 x 1.0 m with its own floor, 1 face in 6.
- Pipes, rubble and props within 0.35 m of walls.
- Bare bulb on a drop flex at 2.07 to 2.15 m, 3 cm cable along the roof edge to the generator.
- Sacking strips at 3 to 5 spots with a whistle at 2 or 3; drain pipe from the generator; darker wet patches and puddles on 4 to 6 deep tiles.
- Photos: `Interior_mina...`, `veta_carbon`, `tosca`, `Mina_Chiflon.jpg`.
- Frame time risk: medium to high (many small pieces). Cut debris first.

**E. Monster.** Owns `look/monster.rs`, `tools/meshkit/creature.py`, monster specs.
- Low heavy four-limbed mass, back 1.2 m, thick tapered limbs, dark coal with sharp facets, a few grey shale slabs and 2 or 3 snapped props, two faint wet glints. Reuse walk and reach poses.
- Check: stills at 4 m and 12 m, lamp only and powered, under the new fog and narrow beam, against `monster_4m`, `monster_12m`, `5-face` and `veta_carbon`, `tosca` for material. The silhouette must read.
- Frame time risk: low.

**F. Events.** Owns `sim.rs`, `component.rs`, new `roof.rs` and `hoist.rs`, `monster.rs`, `look/events.rs`, `sounds.rs`, audio specs (check Keel for levels).
- Fall: crack, 0.5 s, logs and rubble to about 2.2 m, dust as opaque pieces, short shake, sky faded to a slot; `fallen` state hashed; no monster alert.
- Weak tiles: split prop, tilted crossbar, shale pile. Running gives a crack and 1.5 s, then a fall with a player noise of loudness about 3; walking only creaks; death only if still on the tile.
- Lift: NO POWER when off; bell one then three (loudness about 1.5); 10 to 15 s wait, paused without fuel; cage stays once arrived.
- Check: tests that lift, generator, every can and monster stay connected for every fall combination; a bot run that wins; shots of the fall against `ours/start_lamp.png` and the Bunker `launch-trailer/013.jpg`.
- Frame time risk: low.

### Wave 3: one builder

**G. Story text.** Owns `crates/tickora-app/src/font.rs`, `crates/coal-mine/src/hud.rs`, end screens.
- Add accented letters and the Spanish N with tilde.
- Two-line start card, Spanish with English under it. Five tally cards in carts on the safe route, one original line each.
- Win card: "era el aliento del monstruo ahíto de sangre en el fondo de su cubil", credited to Baldomero Lillo.
- Check: `1-hint`, `6-end` and the new cards. Frame time risk: none expected.

## 4. Fact and fiction

**Fact (photos or listed sources)**
- Undersea coal mine at El Morro, Lota Alto, Gulf of Arauco; room and pillar; natural draught; Historic Monument.
- Today's entrance: brick cutting, steel bracing, painted sign, arch, stair beside rails, yellow handrail.
- A round vault with crown bulbs, handrail and wall cables.
- Galleries with close timber sets, chalk on beams, plank boarding, pipes, rubble, layered grey roof.
- A black coal face under pale and ochre layers.
- Shed with coal carts, logs and winch; stove waiting room; numbered lamps on racks.
- Historic lamps include bronze lanterns burning petrol and alcohol.
- The black wall lettered CHIFLON DEL DIABLO exists.
- Closure in 1997 per the monument file; the painted sign reads 1884 to 1976; these are not reconciled.

**From Lillo's story (fiction, public domain)**
- Saved timber and roof falls, seepage, the register and lamp hooks, the winter morning, tally cords, the bell of one then three, the closing clause.

**Our invention**
- The layout, the order and placement of rooms, where the lettered wall stands, all sizes (estimated by eye), the stair's drop.
- The roof fall at the entrance, the monster, weak tiles, generator, fuel, lantern shape, cage details.
- Plaque placement and wording other than SECTOR WINCHES, chalk numbers and arrows, the protagonist, tally lines, the sky, bulbs in galleries, the puddles' placement.
- Using the 1904 bell signal to win is a nod to the story, not a documented procedure of this mine.

## 5. Open questions

| Question | Recommended answer |
|---|---|
| Night (as the ROADMAP says) or pre-dawn? | Pre-dawn winter, dark enough to count as night. It matches Lillo's opening. |
| Put 1884 and 1976 on the sign? | No. The game reads as an older period and the dates conflict with the 1997 closure. |
| Is the game set in Lillo's time? | Yes, loosely. Lantern, hooks and register; no battery lamps or plastic helmets. The painted sign and winch board are later heritage items kept for recognition. |
| Should the hand lantern need winding, as planned for the lamp? | Keep the winding charge as a later, separate rules item; it is not in these packages. |
| Chalk: dates as photographed, or numbers with arrows? | Numbers with arrows. They guide, and nothing reads as a record of a real day. |
| Should the cart and weak tiles change the map? | Yes, as marked. Existing coordinates are kept and lift, generator and cans stay reachable. |
| Let old scenarios start underground? | Yes. Keeps their input logs; add one new scenario for the surface path. |
| Is 60 fps at 1080p the GTX 1080 target? | Yes, and have it run on a real GTX 1080 when one is available. |
| Add a headframe silhouette? | Not now. No photo shows one; revisit with a surface ending. |
