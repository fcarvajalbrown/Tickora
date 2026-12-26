# The look of the mine

Felipe on what he saw: "it looks like amnesia 1 not amnesia the bunker". He picked flat, painted surfaces, too simple shapes, empty and clean rooms and wrong light, and added that all tunnels look the same and that the people look like placeholders, though he loves that they appear in a different light. Nothing is offered for download before the mine looks close to The Bunker.

This page is the plan. **Start at [bunker-look-order.md](bunker-look-order.md):** it gives the order of work after The Bunker's own files were read, and says which numbers of this page changed. The data that goes with it is in `specs/mine/look/`. The game reads none of it yet. Everything about the layout, the rooms and what men left in them is invented for the game unless a source is named.

## The step it is in

**Step 4, the target picture,** of the `game-production-steps` skill. The prototype can be played. What is not answered:

| Step | Question | State |
| --- | --- | --- |
| 4. Target picture | Can we really finish art this good, and does it run? | **Missing.** No corner of the mine has stood beside a picture of The Bunker and held |
| 5. Macro plan | Can the work be counted? | Partly: this page counts the demo's art, not the whole game |
| 6. Vertical slice | Do outsiders get scared early and want more? | **Missing.** Only bots and agents have played it. The question decides whether the game goes on |

So one corner, the crushed gallery, goes first to final quality. The passes over the whole mine start when Felipe has said yes to that corner. Until then only lists, specs and tests are made.

There are two mines. The **demo** (`crates/tickora-mine`, one drawn map) has the Stooper, the Hide and the Mare. The **story version** (`crates/pitch-mine` on `overnight/pitch-mine`, dug levels) has the men and the Blackened One. They share walls, timber and hands, so a better kit serves both. Sections 3 and 6 are about the demo, section 5 about the story version.

## 1. What the pictures show

Looked at: the press pictures, all stored pictures of the mine, five from the story version's pitch page and three from its work folder. Beside them, the five store pictures of The Bunker and frames of its official videos. The press pictures and stored pictures may be older than the newest code.

| Picture | What a player sees | What breaks it, worst first |
| --- | --- | --- |
| `creature.jpg` | A pale thin man under beams | Wall bands of one flat colour with a hard, pixelled edge. The lantern is a turned wooden toy: its brass has wood grain. The sleeve is five stacked rings. The skin is one beige. Beams are clean boxes |
| `gallery.jpg`, `title.jpg` | A tidy timber corridor with a lamp | Every set is a box of the same size at the same distance. The floor is a flat plane with a blurred picture. The rail lies on it like a ladder. Nothing was left by anybody. This is the title picture |
| `generator.jpg` | A machine in the dark | Triangles are visible in the lit wall. The cylinder is a stack of plates. Pipe and lantern look like pine. The roof is a black sheet of smeared rock |
| `lamp-room.jpg` | A log cabin | New, clean, even boards. The stove shows its few flat sides. No stain, no soot over the stove, no cup, no coat |
| `mine-mouth.jpg` | A painted front and a stair | The best place of all, because it has a landmark. But the sign is flat vector art without wear, and the stair is a striped plane |
| `creature-tunnel.jpg` | The Stooper in the beam | The same corridor as `gallery.jpg`. It is too far off to frighten, and stands lit and complete |
| `walk-0`, `walk-3`, `walk-4` | Dark corridor, dark corridor, a cage | Only the cage says where we are |
| `walk-1` | A wall | Three stripes: grey, cream, black. No depth at all |
| `walk-2` | Nearly nothing | Dark without a shape in it. The Bunker's dark frames still keep an edge, a doorway or a far light |
| `monster` | It stands under a bulb | Good idea, the bulb behind it. The fuel can has flat red sides |
| `hide-hangs`, `hide-bursts` | A bundle, then a wet star with a mouth | The strongest scare. White patches of shine look like plastic |
| `dream-cage`, `dream-chasm`, `dream-gate` | A tunnel, a great hall, a plank | The hall is grey in every corner, so it has no depth; the cliffs are the gallery wall made larger, with its cream patches |
| `dream-mare`, `dream-mare-falls` | A small grey horse, a leg behind a post | She is lost against rock of the same grey |
| `first-blue.png` (story) | Men along both walls in blue | The best picture we have: a new light, depth and people. The men are the same smooth dummy with other hats |
| `burnt-level.png` (story) | Men, and shapes on the wall | The shapes are shop dummies cut in plaster. The rock looks like crumpled foil |
| `he-walks-past.png` (story) | A burnt man at arm's length | Strong light and closeness. Two flat orange darts on his chest, a mouth like a hole in a mask |
| `stable.png` (story) | A shaft of moonlight | The beam is a solid blue block with stripes |
| `the-choice.png` (story) | A cage and a man at a rope | White, even bars. The man at the rope is cut off by a post |

### The three worst faults

1. **Every gallery is the same average.** `walls` in `look/dressing.rs` and `timber_set` in `look/gallery.rs` draw lots for each tile with the same chances all over the mine. Five walls, three sets and three roofs, mixed evenly, give every place the same face. More variants thrown into the same lottery would not help. A place needs its own list.
2. **Surfaces have no small depth.** One picture of 128 or 256 pixels lies on nearly flat shapes, and one material answers the light in one way. The Bunker's plaster shows pits, cracks and lost corners under a raking lamp.
3. **No trace of people, and people without traces of life.** Rooms hold no cup, coat or bottle; the men have no fold, dirt or worn knee.

### The light, measured

`tools/shot_luminance`, values from 0 to 255:

| Picture | Darkest 5% | Middle | Brightest 5% | Black, part of the picture |
| --- | ---: | ---: | ---: | ---: |
| Ours, `gallery` | 8 | 28 | 82 | 4% |
| Ours, `creature` | 9 | 35 | 90 | 3% |
| Ours, `generator` | 3 | 12 | 79 | 29% |
| The Bunker, store picture 1 | 1 | 27 | 66 | 32% |
| The Bunker, store picture 5 | 16 | 43 | 155 | 2% |
| The Bunker, demo at 348 s | 5 | 10 | 37 | 25% |
| The Bunker, demo at 372 s | 5 | 8 | 48 | 47% |

So we are **not** simply too bright, and colour strength underground is about the same (0.13 to 0.27 against 0.09 to 0.38; the lamp room has 0.43). What differs is where the light goes. In The Bunker a cone with a clear edge falls on a rough wall and dies in black, and small things on the floor throw shadows. Ours is spread evenly, and there is nothing to throw a shadow.

### The light, in numbers

**This is the one place for the mine's tone, lamp, ambient and fog numbers as they were planned.** Step 1 has been drawn since, and some did not hold: the numbers that stand are in `specs/mine/look/light.json`, and [bunker-look-order.md](bunker-look-order.md), "Step 1, as drawn", says which changed and why. Other pages point here. The data is `specs/mine/look/light.json`; the order of work is [bunker-look-order.md](bunker-look-order.md). The game's values are from `docs/research/bunker-study.md`. All sums below were worked out by hand, because no program could be run while this was written: `tools/shot_luminance` and a short script must repeat them in step 1.

**Why ours reads as Amnesia 1, in numbers.**

1. Our curve keeps white at light 11.2 and then raises the result to 1/2.2. The game's curve reaches white at light 1.5, lifts a dark value of 0.1 about 2.2 times higher than ours, and then uses the exact sRGB curve, which holds near-black down where ours lifts it. So ours is grey in the middle and grey in the dark.
2. Our bulb is one light of brightness 22 that fades in a straight line over 520 cm, with a second light of 3.6 on everything round it. The game's lamp has brightness 6, keeps most of it to the edge of 350 to 500 cm (falloff power 0.5), then stops. Ours is a long soft slope, theirs a pool with an edge.
3. Our dark is cold and even: ambient (0.003, 0.003, 0.004), blue-grey fog, saturation 0.75, vignette 0.35, and one bulb with a shadow. The game's dark is warm, red about three times blue, and 43 lamps of one wing throw shadows.

**The game's curve is ours with two other numbers.** The game computes `hable(1.5 x light x key x exposure) x 2 / hable(2 x white cut x key)`. With key 0.5 and white cut 3.5 that is `hable(0.75 x light) / hable(1.137)`, because `hable(3.5) / 2 = hable(1.137)`. So nothing is ported: `exposure` 0.75 and `white_point` 1.137 in our own `tone_map`. The earlier plan, white 3.5 with exposure 0.66, was three times too high in the white.

| | Today | After | The game | Kind |
| --- | --- | --- | --- | --- |
| Exposure | 1.0 | **0.75** | 1.5 x key 0.5, stored exposure 0 | Sure as arithmetic; that stored 0 means a factor of 1 is a guess |
| White point | 11.2 | **1.137** | white cut 3.5 through its formula | Sure as arithmetic |
| Encode | power 1/2.2, player gamma | **exact sRGB**, player gamma on top, 1.0 neutral | exact sRGB, fixed | Sure |
| Bloom threshold | 11.2 | **1.5**, the light that reaches white | not read | Guess |
| Saturation, vignette | 0.75, 0.35 | **1.0, 0**; a place's grade does both | neither in its tone pass | Ours |
| Bulb, spot | 22, 520 cm, power 1, 165 degrees, cone power 1.1, (1, 0.78, 0.45) | **6, 500 cm, power 0.5, 150 degrees, cone power 0.8, square shape, (1, 0.92, 0.72)** | 6, 350 cm (350 to 500), power 0.5, 100 degrees (20 to 150), cone power 0.8 | The game's, but see below for radius and width |
| Bulb, light round it | 3.6, 520 cm, power 1 | **0.3, 400 cm, power 1.5** | 0.3, 400 cm, power 1.5 | The game's fill light |
| Bulbs with a shadow | 1 | **every one within 18 m of the eye, 5 at most**, 256 wide, fading out from 14 m | 43 in a wing, most at low size, fading at 18 m | [frame-time.md](frame-time.md) |
| Lantern, shut | 8, 1,300 cm, power 1, 53 degrees, (1, 0.95, 0.86) | **2.5, 1,300 cm, power 0.5, 53 degrees, (1, 0.73, 0.43)** | 2.5, 1,200 cm, power 0.5, 60 degrees, (1, 0.73, 0.43) | The game's |
| Lantern, open | 2.6, 900 cm, 124 degrees | **0.8, 900 cm, power 0.5** | has no open lantern | Ours, by the factor 2.5 / 8 |
| Light round the hand | 1.3, 800 cm, power 1 | **0.75, 400 cm, power 2** | 0.75, 400 cm, power 2 | The game's |
| Ambient underground | (0.003, 0.003, 0.004), flat | **(0.003, 0.002, 0.001)** until the bake, then **0** and probes | probes with values near 0.01, brightness 0.025, red three times blue | Level is ours; whether the game multiplies the two is not known |
| Fog colour | (0.0021, 0.0020, 0.0024) | **(0.006, 0.0038, 0.0014)** | (0.14, 0.09, 0.03), capped at 0.78 | The hue is the game's, the strength ours: see below |

**Why 500 cm and 150 degrees.** Our bulb hangs 193 cm over the floor in a gallery 230 cm wide. The game's usual lamp of 100 degrees, hung there and pointing down, lights the floor to 230 cm and no wall above 97 cm. A cone as wide as its reach needs 150 degrees, the widest the game uses. 500 cm is the top of the game's usual range, and it keeps the ring of 450 cm that the rules count as lit.

**Why the fog is not the game's 0.14.** The game's file gives the colour but not how thick it is at a distance: its density is in a unit the text does not explain. Its store picture 1 is 32% black, so at the length of a corridor it adds almost nothing. Taken at full strength, 0.14 would paint the far end of our 36 m views at about 86 of 255 and end the dark. So we take the hue and set the strength so that the far end of an unlit gallery reads about 14 of 255 in red: an edge to see timber against, not a glow.

**One wall point, before and after.** Shale (74 of 255, so 0.066 in light), 100 cm up the wall, at 1, 3 and 6 m along the gallery from the bulb. Light before the surface, then the value on the screen from 0 to 255.

| | 1 m | 3 m | 6 m | Floor under the bulb |
| --- | ---: | ---: | ---: | ---: |
| Today: spot + light round it | 2.09 + 1.55 = 3.64 | 0.19 + 0.45 = 0.63 | 0 | 16.1 |
| Today, on the screen | 85 | 39 | 3 | 152 |
| After: spot + fill | 1.95 + 0.08 = 2.03 | 0.15 + 0.01 = 0.16 | 0 | 4.7 |
| After, on the screen | **95** | **24** | **1** | **138** |
| The game's usual lamp (350 cm, 100 degrees) in our place | 0 + 0.08 | 0 + 0.01 | 0 | 4.0 |
| The same, on the screen | 15 | 2 | 1 | 129 |

- **What changes:** from 1 m to 3 m the wall falls by 4 to 1 where it fell by 2 to 1, and black is black. The brightest place stays where it was.
- **The game's numbers do not paste.** Its usual lamp gives our walls 15 of 255. Radius and width are ours for that reason; brightness, falloff and tone are the game's.
- **Coal is nearly black whatever the lamp:** 22 of 255 is 0.005 in light, which comes to 39 on the screen right under the new bulb. Coal is seen by its shine and by the dust on it. That is why the shine formula and the dust layer of the walls matter more here than in a concrete bunker.
- **Along the lantern's beam** on shale: 96 and 63 today at 5 and 10 m, 93 and 74 after. As bright near, brighter far, then a harder end.

**The order in which to set them,** because one alone makes the picture worse: tone and all lamp numbers in one step; then judge the black share and the brightest 5% of "Dark, wet, dirty" below; then, if the pool is dull, raise the bulb toward 12, the game's highest, before touching the tone; ambient and fog last.

**If Felipe chooses otherwise.** With the cosine shape kept for spots, `fov` and cone power of the bulb are found again by picture, and the game's values for them cannot be used. With Blinn-Phong for shine, nothing in this section changes: these are matte sums.

## 2. The art bible

### References

| For | Look at |
| --- | --- |
| Mine, general | [National Monuments Council, file of the mine](https://www.monumentos.gob.cl/sites/default/files/2024-12/ficha_-_mina_chiflon_del_diablo.pdf): pillars of coal 1 to 1.2 m high, worked on the knees, a web of joined galleries |
| Timber, walls, coal, lamp room, shed | The photographs listed in [chiflon-del-diablo.md](../research/chiflon-del-diablo.md), local copies in `work/chiflon/ref`. Most used here: `Interior_mina`, `Walking_through_Chiflon`, `veta_carbon`, `tosca`, `interior_entrada`, `lampareria`, `sala_espera`. All are of the mine as a museum, not of its working time |
| How timber warns and fails | [Underground Miners, timbering methods](https://undergroundminers.com/anthracite-mine-timbering-methods/): logs used round, wedged caps 5 to 15 cm wider than the post, wood that bends before it breaks. About Pennsylvania, not Lota |
| Cribs of crossed logs | [NIOSH, wood cribs](https://stacks.cdc.gov/view/cdc/220820), read as a search summary. American mines |
| Miners' meal and bottle | Oreste Plath, [Folclor del carbón](https://uchile.cl/cultura/oplath/antologia/folkcarbon2.html): the *manche*, and the *charra*, a bottle with coffee, tea or maté; horses that pulled coal, and rats, dogs and canaries. Read as a search summary, the site refused reading |
| Period photographs of Lota | [Memoria Chilena](https://www.memoriachilena.gob.cl/602/w3-article-734.html) |
| The Bunker | [Store page](https://store.steampowered.com/app/1944430) pictures 1 to 5; our frame study in [bunker-comparison.md](../research/bunker-comparison.md) |
| The Bunker, from its makers | [Superjump](https://www.superjumpmagazine.com/the-making-of-amnesia-the-bunker), Fredrik Olsson: "It's a fairly small environment, but we mix things up within that environment"; flickering light "disguises the Stalker", and holes in walls work as "a camouflage". [GamingBolt](https://gamingbolt.com/amnesia-the-bunker-interview-semi-open-world-structure-stalker-and-more): its parts each have their own character |
| Breaking repetition | [80 Level](https://80.lv/articles/breaking-down-repetition-in-epic-3d-spaces/): several surfaces mixed by a mask, decals, props, pieces pushed into each other, seams covered |

**Not found:** an interview with an environment artist of The Bunker; its texture sizes and triangle counts; a photograph of the inside of this mine from its working time; what Lota's miners wore; the gauge of its rails. Nothing is claimed about these.

### Shapes

- **No straight line longer than a metre,** except iron, sawn wood in the boarded road and brick.
- **A timber set** is two round logs of 20 to 24 cm and a round or roughly hewn cap of 18 to 22 cm, never a box. Feet stand wider than heads. Bark in strips, axe marks where the cap sits, a wedge on each side, a cap end that sticks out unevenly. No neighbours alike. Every tenth has failed: bowed, split, tied with wire or doubled.
- **A wall** has three depths: hollows of half a metre, blocks of a hand, grit. The coal breaks in small cubes and shines, the pale band is dull and sheds sand on the ledge below, shale hangs in sheets. The borders between them are torn, not drawn.
- **A roof** steps like broken slate. Plates hang, and some lie on the floor below their hole.
- **A floor** is trodden: a shiny path in the middle, coal dust to the sides, a heel print in the wet, splinters at each post.
- **A rail** is worn bright on top and rusty at the sides, on sleepers half sunk in dirt, with joints that do not meet. Never a ladder on a carpet.
- **A door** is made of upright planks with gaps, on two crosswise planks and iron straps, scraped where it drags. Sacking is nailed over its edge against the draught.
- **Things** come in groups of three to five that tell one small event, and lie where a hand would drop them.

### Colour

| | sRGB | Where |
| --- | --- | --- |
| Coal | 22, 22, 26 | Lower walls; shines cold |
| Shale | 74, 76, 82 | Roof, upper wall |
| Pale band | 138, 128, 108 | One stripe, never pure cream |
| Old wood | 92, 78, 62 | Timber, greyed |
| New wood | 158, 126, 84 | The timber store only |
| Rust | 104, 56, 34 | Rails, straps, water stains |
| Lime | 168, 164, 150 | The white gallery only |
| Brass | 150, 112, 58 | Lantern, checks, bell |
| Red | 120, 34, 26 | Fuel cans only, so that they are found |

Lights: lantern and bulbs warm (about 2,000 to 2,700 K), sky and shaft cold blue. Blue flame only in the story version, where it means the dead. A place has one warm or one cold source, not both, except the stair foot and the cage.

### Dark, wet, dirty

- **Dark:** with the lantern shut and the generator off, 25 to 50% of a picture is black (below 8 of 255), and there is always one readable edge. With bulbs on, at least 15% is black. The brightest thing is a lamp or what stands right under it. The game keeps its brightness slider.
- **Wet:** the six puddles stay where they are (stair foot, white gallery, horse road, loop of the cart, drain, pillars), because water there changes the sound of steps. Elsewhere damp shows as darker rock, runs below cracks and drops at caps.
- **Dirty:** everything below the knee is black. Hands leave marks on posts and doors at shoulder height. Soot over each lamp and over the stove.

### Sharpness and triangles

- Walls and floor: 2048 pixels over 2 to 3 m, 7 to 10 pixels a centimetre. Everything else 1024, roof and timber too, which is 3 to 5 a centimetre there. Felipe's decision. A [help page of Cinema 4D](https://help.maxon.net/c4d/en-us/Content/html/Texel_Density.html.md) gives about 10 for first person, read as a search summary.
- Each surface has colour, roughness and bumps. **Changed after The Bunker's files:** the mesh of a wall carries only shape above 10 cm (hollows and blocks), at 2,000 triangles; what is finer is bumps and relief, and what stops a wall from repeating is three layers mixed by vertex colour, see "Walls" in [bunker-look-order.md](bunker-look-order.md). Before, depth above 2.5 cm was shape; joints and chips of 0.3 to 2.5 cm are planned as relief in [bunker-air.md](bunker-air.md), which the engine does not have yet.
- **Rock walls share two pictures,** coal and shale, as `docs/design/scanned-models.md` on `overnight/models` builds them: a kind is only a set of heights for its layers. Four of the nine rock walls here come out of its tool so far, twelve pieces each: `coal_two_sides`, `coal_under_shale`, `coal_glitter` and `shale_low`. Still missing in all four are the half metre hollows, in `coal_glitter` the cubes, in `shale_low` the shale that leans in at the top.

| Piece | Near, to 8 m | To 18 m | To 36 m |
| --- | ---: | ---: | ---: |
| Wall | 2,000 | 800 | 400 |
| Roof | 1,500 | 600 | 300 |
| Floor | 2,000 | 800 | 300 |
| Timber set | 900 to 2,600 | 300 to 900 | 80 to 180 |
| Landmark | up to 20,000 | up to 5,000 | up to 800 |
| Things in one tile, together | 10,000 | 2,500 | 0 |
| Creature | 40,000 to 48,000 | 6,000 | 6,000 |
| Man, still | 18,000 | 5,000 | 1,200 |

### Does it fit

`python tools/look_budget/look_budget.py` adds up the table above over every tile and eight directions, with the numbers in `specs/mine/look/budget.json`. It prints the kind of each memory number; the kind of each time is in the file.

| | Median view | Heaviest view | Limit |
| --- | ---: | ---: | ---: |
| Triangles in view, with one near creature | 302,000 | 553,000 | 1,000,000 |
| Triangles drawn over all passes: lit, contact shadows, lantern and one lamp | 1.1 million | 2.1 million | none set |
| Frame on a GTX 1080, processor and card in turn as today | 10.9 to 21.1 ms | 19.9 to 52.0 ms | 33.3 ms |
| The same with both at once, one number to change | 8.5 to 15.0 ms | 12.2 to 26.2 ms | 33.3 ms |
| Graphics memory, plain pictures | 2.0 GB | the same | 8 GB |
| Graphics memory, packed pictures | 0.8 GB | the same | 8 GB |

- **Memory holds.** Plain pictures alone are 1.6 GB, over the 1 GB that `scanned-models.md` proposes. No encoder is chosen and nothing packs them yet.
- **Time holds only if processor and card work at once.** [frame-time.md](frame-time.md) goes through the frame pass by pass, corrects the earlier 32 to 43 ms, and lists what to save, what to measure first and what to cut. The median column is a frame without a creature; the heaviest has one under a lamp.
- **The triangle and time rows above were added up for walls of 8,000 triangles.** `budget.json` and `assets.json` now hold 2,000; `look_budget.py` has not been run since, so the true sums are lower than printed here. [frame-time.md](frame-time.md), "After The Bunker's numbers", has the estimate.
- **Almost everything is still a guess.** Measured on an RTX 3060: today's mine, contact shadows, fog, bloom and bounced light. No GTX 1080 has run anything, and all of it needs the drawing of `overnight/detail`, which has never been compiled.
- **Draw calls:** 104 to 162 for one pass at the median, 327 to 503 at most, counted with guessed materials. SOMA stayed at 400 for a view. A scanned wall in four pictures is four draws in each pass.

## 3. The map

Every tile now belongs to a place: `specs/mine/look/places.txt` is the layout with one letter for each tile, and `places.json` holds everything below and more (roof heights, sets, lamps, cans, what lies there). Tiles are 3 m. The rails lead from the stair to the lift through a, b, e, f, m, k, i and j, as today.

```
   0123456789012345678901234
 1 #######hhhhhhhhhhh#####j#      a  foot of the stair   k  fault
 2 #######h#####h###h#####j#      b  long haulage        l  meal place
 3 ##ggggggg###iiiiiiiijjjj#      c  white gallery       m  black face
 4 ##g####g####i###l#i#s####      d  forest of props     n  machine room
 5 ##g####g##kkkkk#l#i#s####      e  crushed gallery     o  drain
 6 ##gggggg##k###k#l###s####      f  horse road          p  hall of pillars
 7 #######f##k###kll###s####      g  loop of the cart    q  low seam
 8 ##ffffffmmmmmmm#sssss####      h  boarded road        r  timber store
 9 ##c####e#####m##p###s####      i  crossroads          s  gallery of coats
10 ##c####e##nn#m##p###s####      j  gallery of the cage
11 ##c####e##nnnnn#p########
12 ##c####e##o###p#pppp#####
13 ##cddddeooo###pppppp#####
14 ##c####e######p####r#####
15 ##c####e#qqqqqq####r#####
16 ##c####e####q######r#####
17 ##bbbbbbbbbbbb###########
18 ###a###a#################
19 ###a###a#################
20 ###aaaaa#################
```

| | Purpose | Landmark | Seen width, roof (cm) | Wall and timber | Light and sound | What happens |
| --- | --- | --- | --- | --- | --- | --- |
| a | The way back is gone | Chalk strokes by the hundred | 250 to 300, 220 | Brick that ends torn, new logs | Grey slot behind; wind that stops | The fall |
| b | A long view | Haulage rope and hooks under the roof | 230 to 280, 230 | Coal, leaning sets | Three bulbs; rope ticks | He learns how far lamps reach |
| c | A quiet edge | Lime with hand prints at the wrong height | 260 to 300, 240 | Limewash, doubled sets | Lantern carries far; sacking breathes | The Hide can be learned: dark on white |
| d | Teaches the loose prop | A crowd of thin props | 230, 215 | Coal to the hip, bowed caps | None; wood cracks | First prop knocked out |
| e | The feared roof | A broken cap hanging in a V | 230 to 260, 200 to 230 | Pressing shale, failed sets | One crooked bulb; grains fall | A roof can shut the short way |
| f | Horses worked here | Manger, halter, wall rubbed smooth | 280 to 400, 250 | Boards and rock, thick logs | A bulb over water; a drip | The Mare's hooves, once |
| g | First fuel, off the road | The cart on its side | 230 to 300, 230 | Coal, split posts | Bright east, black west; coal slides | He turns to the dark by choice |
| h | What is behind the wall? | A board torn out from behind | 230, 212 | Boards, sawn posts | Gaps throw stripes; air between boards | The Stooper heard behind them |
| i | Where all ways meet | A dome of fallen roof, black | 300 to 500, up to 370 | Coal, doubled sets | One bulb west; a drop falls long | The cage is seen from here |
| j | The goal | Cage, bell, water in the shaft | 300, 280 | Wet brick | Blue from above; chain | Ring and wait |
| k | Another part begins | The seam stops at a slanting crack | 240 to 300, 240 | Pale stone, no coal | Crack stays black; thin whistle | A roof can cut him off |
| l | A human room | Bench with bottles and bread cloths | 230 to 400, 225 | Boards and rock | A dead candle; only a faint draught | Nothing, on purpose |
| m | Home of the Stooper | Caps worn smooth, long palm prints above | 250 to 420, 240 | Glittering coal | One bulb at the east end; palms on wood | Its first full sight, against that bulb |
| n | Safety that must be fed | Generator on a brick bed | 420 to 600, 270 | Oiled brick | Warm; the engine | Fuel in, lamps on |
| o | Warns with its sound | Gutter that mirrors the bulb | 230 to 260, 220 | Brick to coal | Bulb in water; loud water | Steps carry farther |
| p | Nothing to hold on to | Cribs of crossed logs | 500 to 900, 270 | Stumps of coal | Two bulbs cut by pillars; echo | A hunt round the pillars |
| q | How men worked | A slot one metre high | 230 to 330, 210 | Coal with the slot | Bulb at floor height; breath comes back | He passes it twice for fuel |
| r | A trap that says so | Pale new logs to the roof | 230, 230 | Coal to the hip, new logs | None; dull | The way out is the way in |
| s | Cloth that is only cloth | Coats on cords in two rows | 230 to 300, 235 | Pressing shale | A bulb behind the coats; cord | The Hide may hang among them |

Above ground the vault, the cutting, the shed and the lamp room keep their landmarks. The lamp room needs a coat, a cup, soot and stains most.

### What the game depends on, and is kept

- The grid, its lamps, cans, weak roofs, loose props, wet tiles and draughts. Tests in `test_mine_look_plan.py` hold the plan to them.
- 115 cm free on each side of the middle, 192.9 cm free below caps, solid things within 35 cm of a wall. Sets stay 100 cm apart. The broken cap of e hangs across the way, so its V may come down only to 193 cm: 37 cm below a roof of 230, cap included. A deeper V needs the roof opened above it, as at the dome; that is an open choice. Whether the Stooper's hands meet a leaning or bowed cap must be seen in a picture.
- Wider and higher places are made by going **into** the rock, never by moving the floor's edge. The player still walks 3 m wide tiles. Culling must learn of it: `ALCOVE_CM` (100) and `GALLERY_TOP_CM` (280) in `look/mod.rs` are too small for the slot (280 deep) and the dome (370 high).

- **The Hide hangs at 219 cm in the rules** (`ROOF_CM` in `hide.rs`), wherever the drawn roof is. Under a roof of 200 to 215 (d, e, h, o, q) it would sit in the rock, under one of 240 or more (c, f, m, s) in the air. Draw it at the drawn roof or on a cap; moving it in the rules changes hashes.
- **Rails, the walk and the lit tiles do not know the picture.** The Stooper keeps out of tiles within 450 cm of a bulb, so a shade, a crooked bulb (e) or a bulb at floor height (q) must still light that ring, or he sees it avoid a dark place.
- **Things wider than 35 cm have no body.** The player walks through the loaded cart at b (84 cm wide), the saw horse at r, the crate at i and the rope at p, unless they stand in a recess, lie flat, or the grid changes.

### What changes stored hashes

The passes keep the grid, but not the hashes. Each row needs the scenarios and saved sessions recorded again, so do them together.

| Change | Step |
| --- | --- |
| Bounced light follows the generator: `Generator::level` | B2, pass 9 |
| Looks and exposure of places, with their fade | C4, pass 9 |
| The puddle of the next drop is chosen earlier | E4, pass 9 |
| A tone or bed of its own for each place, and any new sound that is drawn by lot | Passes 4 and 10: the soundscape is in the hash |
| The first meetings with the Stooper, the Hide and the Mare | Pass 4, section 6 |

Stains, grading of the whole picture, relief, dust and falls change pictures only.

### Would two galleries look different?

By lantern a player sees about 8 metres, so past the landmark only wall and timber tell him where he is. Landmarks cover that in most places, but in 12 of the 17 tiles of g, 8 of 14 of h and 7 of 12 of b none is near. No two touching galleries share a wall. **Three pairs share the wall and a kind of timber as well,** and will look alike away from their landmarks: b and g (coal, common sets), e and s (pressing shale, leaning sets), f and l (boards and rock, round logs). The test only refuses pairs that are equal in full. Roofs and floors have no kind of their own in any list, though every view shows them. How to part the pairs is an open choice.

**Not on any list of pieces yet:** roofs, floors, banks, the things of `left_behind` (`things.json` is still to be written), the pictures of stains, and the pictures of limewash and pale fault stone. Wet, oiled and sooty brick can be plain brick under stains.

### What would change the grid

| Change | Gain | Price |
| --- | --- | --- |
| A crib that stands on tile 13,17 | The hall of pillars reads as one from every side | Hashes, bots, stored pictures. Counted: with any of the seven weak roofs down, every other tile stays joined |
| Real bends of 30 or 45 degrees | No more square corners | The grid has none. A new way of walking, for the paid game and its levels, not for the demo |

Neither is taken. Until then corners are softened by a post, a heap and rock cut round, and straights by leaning sets and rails that wander by a hand.

### The story version

Its levels are dug from numbers, so no map can be drawn, but each level already has a wall, a hall and a colour of its own. The new walls and sets give: gallery 1 the walls of b, level 2 (stable) f, level 3 (burnt) e in charred wood, level 4 (sea) j and o, the last gallery h.

## 4. The passes

First the **target corner**, then the passes of the skill, with its numbers and questions. Each goes over the **whole** mine.

**After every pass, without exception:**

- **Ten pictures** from the same ten places (`specs/mine/look/views.json`): lamp room, mine mouth, long haulage, crushed gallery, horse road, boarded road, crossroads, machine room, pillars, cage. They go to `work/mine-look/pass-N`, each beside a picture of the same kind of place in The Bunker, in one sheet for Felipe. The command is in [bunker-shots.md](../research/bunker-shots.md), "Measuring them later".
- **Light** is set again for what has changed. It has its own passes, 3 and 9, and is touched in all others.
- **Speed** is measured at the ten places and on a recorded walk, against the pass before. A pass that breaks the limit is mended before the next one.
- **Bots** play 1,000 games: 40 to 70% wins for the human-like one, no dead end.

### One command for the fixed pictures

`tools/shot_luminance/mine_views.py` draws every camera of `specs/mine/look/views.json` at 1920x1080: the ten places, and two more under `pair_views` that only exist to stand beside a picture of The Bunker. Ten of the twelve have a partner there; `07_crossroads` and `10_cage` wait for one. Run it only when no game runs, in a new folder for each pass:

```
cargo build --release -p tickora-mine --example mine_shot
python tools/shot_luminance/mine_views.py C:/Projects/Tickora/work/mine-look/pass-1
```

**The pictures from before** come from the free mine of today, on `overnight/merge`. Build the same example in its tree, `work/trees/merge`, then run the command here with that program, so that both sets share their cameras:

```
python tools/shot_luminance/mine_views.py C:/Projects/Tickora/work/mine-look/pass-0 --mine C:/Projects/Tickora/work/trees/merge/target/release/examples/mine_shot.exe
```

- Pictures are drawn one after another, without a window. Each is saved when it is done, and the same command goes on where it stopped. A folder refuses a second build or changed cameras.
- `mine_shot` starts every picture from seed 1 at tick 0, so film grain and flicker stand still. Two runs should give the same bytes on the same card and driver. **Not run yet:** draw into two folders and compare them with `git diff --no-index`.
- The Stooper starts at (9,7), inside the crushed gallery and in front of camera 4. `creature_away` puts it at (10,2) in the white gallery, which no camera sees.

| Added camera | Stands | Light | Why there |
| --- | --- | --- | --- |
| `09_pillars_dark` | Where `09_pillars` stands, same direction | `dark`: lantern and generator off | Stop 2 of The Bunker is stop 3 without the flashlight |
| `04_crushed_gallery_close` | (11.0, 6.833), looking east and 20 degrees down | `lamp`: the shut lantern's narrow beam, generator off | 2 m from the rock line. At the lamp the middle timber set is missing, so 2 m of wall lie free, about as wide as the beam. Our picture is only 50 degrees high, so without looking down no floor would show |

- **`09_pillars` is not a fair partner yet.** Its light is `torch`, so the generator and two bulbs burn, while The Bunker's stop 3 has the generator off. `lamp` would be fair. Open choice, best made before the first pictures.
- What lies on the wall of the close view is still drawn by lot. If boards or a hollow cover it, use the west wall: column 7.167, yaw 270.

### The target corner (step 4)

The crushed gallery, tiles 9 to 12 of column 7, seen by camera 4. Everything at final quality: sets, scanned walls, roof and floor, the broken cap, stains, dust, things on the floor, light. What the engine cannot do yet, decals and dust, is made by hand there as thin meshes, and is named on the sheet as made by hand. Step A5 of `bunker-air.md` replaces them later. Every piece, picture and sound of the corner is in [target-corner.md](target-corner.md).

- **Files:** `specs/mine/look`, `scans.json`, `large_surfaces.json`, `look/real.rs`, `look/gallery.rs`. **Who:** one agent. **Waits for:** `overnight/surfaces`, `overnight/detail` and `overnight/models` built and merged.
- **Question:** can we really finish art this good, and does it run? Answered by camera 4 beside The Bunker's store picture 1, and by its frame time.

### The passes

| Pass | Exact work | Files | Who | Waits for | Question, and the pictures that answer it |
| --- | --- | --- | --- | --- | --- |
| 1. Purpose | Done here: section 3 and `places.json` | `specs/mine/look` | Done; Felipe reads it | - | Why is this level in the game? For each place, its row in section 3 |
| 2. Blockout | Today's grid stays. Only culling learns of depth and height, for the slot and the dome | `look/mod.rs` | One Rust agent | Builds | Is the way clear, and can the monster and player both move? Cameras 4, 7, 9; the tests for paths |
| 3. Rough light | The numbers of "The light, in numbers", steps 1 to 3 of [bunker-look-order.md](bunker-look-order.md). Each lamp gets a height, a shade and a cone; a sharper edge for the lantern; ambient light and fog made warm. **Lamps stay on their tiles** | `look/mod.rs`, `tests/drawing.rs` | One Rust agent | Pass 2 | Does the light lead the player? All ten, in grey: 15 to 50% black, one thing that draws the eye |
| 4. Play and correct | A person plays it from start to end; the first meetings of section 6; rough sound for each place | `hide.rs`, `sim/`, `dream.rs`, `specs/mine/synth.json` | One Rust agent; Felipe plays | Pass 3 | Does it work before any art? No picture: a played game, and the bots |
| 5. Art blockout | 13 walls, 8 kinds of timber set, 17 landmarks, in one plain material. Each place's own list replaces the drawing of lots. Rough creatures and men move in it. Then it is played again | `tools/meshkit`, `tools/scan_import/walls.py`, a new `look/places.rs`, `look/gallery.rs`, `look/dressing.rs` | One mesh agent, then one Rust agent | The corner's yes; pass 4 | Is it striking with no detail at all? All ten, without names: does Felipe know each place? |
| 6. Architecture | 24 surfaces at 2048 or 1024; scans on walls, roof, floor and timber; roughness and metal; new brass, sleeve and hands; boards and brick above ground | `large_surfaces.json`, `scans.json`, `look/real.rs`, `hands.rs` | One agent bakes, one places | Pictures packed on the card, or 1024 | Can few pieces build all of it? Cameras 1, 2, 4, 8 from an arm's length: does anything look painted? |
| 7. Breaking repetition | Turned and broken pieces; damp and dirt blended in; stains, cracks, soot, prints, wheel marks; water; fallen plates | `specs/mine/look/marks/`, one file for each place, new | One artist agent | **Stains**, steps A1 to A5 of `bunker-air.md`. Not started | Do two places still look the same? 3, 4, 5, 6, 9 side by side |
| 8. Set dressing | About forty small things in groups of different size, from the `left_behind` lists, with empty stretches between; stove, desk and cart made again | `tools/meshkit/dressing.py`, `specs/mine/look/things.json`, new | One mesh agent | Pass 7 | What happened here, and can the eye rest? 1, 5, 6, 8, 9 |
| 9. Final light | Contrast, probes for bounced light, exposure by place, fog, dust in the beam, drips, grading | `look/mod.rs`, a probe bake | One Rust agent | Steps B1 to B3, C1 to C4 and E1 to E4 of `bunker-air.md`. B and C can start before the others | Does the important thing still read without colour? All ten in grey, then in colour beside The Bunker |
| 10. Final sound | Steps for each surface, one tone for each place, near sounds, the room going quiet as the Stooper comes, near silence at l | `synth.json`, `sim/soundscape.rs`; levels with Keel | One agent, then ears | Pass 8 | Can the player hear where the danger is? No picture: eyes shut, with headphones, he points |
| 11. Speed and play test | Measure on a GTX 1080, mend, play it all again, then six invited people | `docs/playtests.md` | Felipe finds the people and the card | All | Is it still fast, clear and frightening? Only then a download |

**Creatures and people** (sections 5 and 6) follow the skill's own order beside the passes: rough ones move in the game by pass 5, sculpture and skin are made during 6 to 8, and they are judged in the game's own light in pass 9.

### Testing with people

- **Six invited for each round,** five are enough. They are watched, not helped. The question is written down before.
- **After pass 4,** two or three people: do they find the way, the fuel and the cage, and do they understand what the Stooper does? Fear is not asked yet.
- **After pass 9 and 10,** a full round: where were you afraid, which place do you remember, which creatures did you meet, do you want more? This is also the question of the vertical slice.
- Felipe plays alone at night with headphones before each round. That does not replace them. Bots and agents cannot say whether it frightens.

**Two gaps in the engine found while writing, both planned since in `bunker-air.md`:**

- **Colour grading.** Today there is one number, `saturation`. HPL3 remaps colours through a picture and can fade between two ([Frictional's page](https://wiki.frictionalgames.com/page/HPL3/Color_Grading), read as a search summary). Steps C1 to C5.
- **A scene holds 96 probes, the mine has 166 tiles.** 96 is the limit of one frame, not of a file: one probe for each tile, the near ones sent, needs 56 to 60. Steps B1 to B3.

## 5. The people

The order of the skill: first the rough figure in the game with its behaviour, then its skin. How the men come and go is built and loved, so for them that first half is done; the shape and the skin are what is missing. Darkness, flicker and half views stay honest tools: a man half behind a post needs less than one in the open.

Seen in the story version: seated men in blue light for some seconds at a time (the gauze is red after about 6 s), out to 10 m, near ones at an arm's length when a token is taken; and the Blackened One.

### What makes them placeholders

1. **One body.** Smooth, wide shoulders like armour, with other hats. From 5 m they are a row of the same figure.
2. **Cloth without folds.** Coats are shells. Nothing gathers at the elbow, lap or armpit.
3. **Heads like balls:** a shining bare skull, a beard like a cup, and round white eyes that stare.
4. **Nothing touches.** They float a little on the floor and off the wall. No dust on them, no dent in the coal dust below.
5. **Nothing moves,** not even breath.
6. **The shapes on the burnt wall** are front views of the dummy with clear edges.
7. **The Blackened One** has the body of a statue, a mouth like a hole and flat orange darts for embers. His light and his closeness already work.

### How each is made real enough

The way of `docs/design/detailed-creatures.md` on `overnight/monsters`: a sculpture from distance fields, a game mesh with even triangles, everything baked down, a near and a far mesh, checked by `judge.py`. One difference saves much: **the seated men are still**, so they need no bones, and the renderer's own simpler meshes with distance serve them.

| Who | Seen | What he needs | Triangles near, far |
| --- | --- | --- | --- |
| Seated man, 3 to 10 m | 2 to 6 s, blue, from the side | Silhouette: a bent back, knees at two heights, a head that hangs. Four bodies of really different build, large folds, dust on shoulders and knees | 5,000, 1,200 |
| Man whose token is taken | 3 to 5 s, under 1 m, lifts his head | Folds, seams, a mended knee; stubble in the picture and not as a cup; eyes half shut, wet, looking past you; black nails. The neck and head have bones | 18,000, 5,000 |
| Man who points | 2 to 4 s | A tired arm held by the other hand, not a signpost | 5,000, 1,200 |
| You, seated, after a death | 2 s | The same coat and wrapped hands that the player sees each minute | 18,000, 5,000 |
| Shapes on the burnt wall | Still | No figure: a pale place in the soot, soft at its edge, sat or crouched, one arm up. A decal | 0 |
| The Blackened One | Under 1 m in the dark, 2 to 10 m in blue | Crust that cracks at the joints, embers **deep in** the cracks that brighten with his breath, lips and teeth, cloth burnt into the skin, thinner and older | 40,000, 6,000 |

- The limit today is 3,500 triangles a man on average for 40 men in view. 38 at 1,200 to 5,000 and two at 18,000 come to about 150,000. The test must change to a sum.
- **A place for each:** a dent in the dust, a rubbed patch on the wall behind his back, his dead lamp, bottle or cap beside him.
- **Breath:** two still shapes, chest out and chest in, mixed over four seconds and only within 3 m.
- **How they come and go stays as it is.** They are there only in the blue light, spread outwards with it, and are gone without a fade. The dead lamp and the dent in the dust stay in yellow light: that is the promise that somebody sits there.
- **Clothes:** no source for Lota was found. Plain wool, sacking, wrapped feet and caps are ours. No real person, name or accident is used.
- **Until they pass,** the men stay out of store pictures from nearer than 3 m.

In the demo there are no people. The coats at s and the prints at c are its people, until Felipe says otherwise.

## 6. Meeting the three

What the bots say today, over 2,000 games of the human-like one with the Hide in the mine (seeds 0 to 1,999, `notes/creatures.md`). `playtests.md` holds the numbers from before the Hide, 47.7% wins among them:

| | Today | So a normal player |
| --- | --- | --- |
| Stooper | Met in 97% of the games, 4.1 times a game, hunted 2.0 times | sees it |
| Hide | Startles in 50% of the games, 0.7 times a game | misses it in every second game |
| Mare | Only in the dream, after a win; the human-like bot wins 44% | misses her in more than every second game. `creatures.md` says her hooves are heard at the lift. **No code plays them** |

That is why somebody can play and see only one: all three are met in 25% of these games.

| Creature | First | Then | Limit |
| --- | --- | --- | --- |
| **Stooper** | **Heard** behind the boards at h or on caps at m, within the first two minutes. **Seen** whole and still at the east end of m against the bulb, for two seconds at 9 to 12 m, then it bends out of the light | Its own mind, as built | The director's rests stay as they are |
| **Hide** | **Seen without harm:** hanging on the white at c or among the coats at s, when he comes to one of them. **Startles once for certain:** if it has not come when the second can is poured, its next place is on his way, still out of sight, never in a hunt, never with the Stooper within 14 tiles | At most three times, 90 s apart, as built | Three |
| **Mare** | **Hooves** far below when he first stands at the manger, f. **Again** while he waits for the cage. **Seen** once: when the cage has come and the light in the shaft goes, a long pale face low down beyond the bars, for less than a second, then dark | The dream is hers | Two sounds and one glimpse. She never hunts in the mine |

- The hooves at the cage reach everybody who calls it, 67% of the games. The glimpse comes with the cage, so it misses those who die waiting: a third of all who call it do not get out. It is new: the open choice so far was "only heard".
- For those who never get that far: after the second death the game offers to start at the cage with what they had. A choice for Felipe, not built.
- All of it changes hashes. First count with bots how many games now show each creature; the aim is 95% for the Hide's startle and the Mare's hooves, and still 40 to 70% wins.
- **As written, the plan misses that aim.** Counted in the same games:

| Rule | Reaches at most |
| --- | ---: |
| The Hide is certain after the second can is **poured** (24% of games get there) | 54% |
| The Hide is certain after the first can is poured | 80% |
| The Hide is certain after the first can is **taken** | 93% |
| Hooves when he rings for the cage | 67% |
| All three met: Stooper, Hide by the second can, hooves at the cage | 43% |
| All three met: Stooper, Hide by the first can taken, hooves at the cage | 64% |

- The hooves at the manger are not counted: it stands four tiles off the rails, and the shortest ways to the generator and the cage do not pass it. To reach nearly everybody they need a moment that all games have, such as the first can taken or the first minutes below.
- `hunter-mind.md`, written beside this plan, lets the Hide drop only while the director builds up. "Certain" then needs an exception there, or it reaches fewer than the table says.
- The Hide already cost the human-like bot 3 to 5 points of wins (from 47.7 and 48.7% to 45.0 and 43.2%). A certain startle costs more, and 40% is the floor.

## 7. Built already: switch on or place

| What | Where | To do |
| --- | --- | --- |
| Metal and roughness for 31 materials, smooth edges | `look/real.rs` and two switches on `overnight/surfaces`. **Never compiled** | Build, correct the table by eye |
| Simpler meshes with distance, hiding behind walls | `overnight/detail`. Its page lists what to build and measure | Use for walls, sets, seated men |
| Larger pictures of 24 surfaces, the first scanned walls, posts, can and lantern | Scripts on `overnight/models`, 15 sources in `work/models-in`. Posts, cap, can and lantern were made once and only measured; **the walls and the 24 surfaces never** | Run, about 110 MB more to fetch |
| Bounced light | Probes and their bake in `tickora-render`; the mine uses none | A bake for the mine, one probe for each tile, at most 96 in a frame |
| Exposure areas and fog areas | In the renderer; no use in the mine | One for each place in pass 9 |
| Lamps with a pattern in the light (gobo) | The lantern uses one | Boards at h, cage at j, shade for each bulb |
| Detailed creatures, the Mare kept out of walls | `overnight/monsters`. The Rust was never compiled, the sculptures of the Mare and the Hide never run | Its page has the order |
| Limewash, scorched, sodden, slick, charred surfaces; high halls; water that mirrors; a shaft of light; straw | Story version, `specs/pitch-mine/skin.json`, `look/hall.rs` | Lime for c, water for o, straw for f |
| Rubble, planks, pipes, shovels, sacking, coal face, chalk | `look/dressing.rs` | Place by hand and not by lot |

## To start when builds are allowed

1. `python -m unittest tests.tools.test_mine_look_plan` after every change of the data. It passes and takes two seconds.
2. Take the ten pictures as they are today, into `work/mine-look/pass-0`, with `mine_shot NAME ROW COLUMN YAW PITCH LIGHT` from `views.json`.
   The command that does this is in section 4, "One command for the fixed pictures".
3. Merge and mend `overnight/surfaces` with `overnight/detail`, then `overnight/models`.
4. The target corner, camera 4, with its frame time. Then Felipe judges it.
5. Beside it, passes 2 to 4, which add no art. Pass 5 after the corner's yes, places e, h, i, p and c first: they differ most.

## Open choices

In `notes/overnight-decisions.md` under "The look of the mine".
