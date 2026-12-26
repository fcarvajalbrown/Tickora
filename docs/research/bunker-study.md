# How Amnesia: The Bunker reaches its look and its tension

Question: what does The Bunker do, in numbers, that our coal mine does not, so that a renderer programmer, a level artist and a gameplay programmer can each start work.

State: all three steps are written: public sources, the game's text files, and the program.

## How each finding is marked

| Mark | Meaning |
| --- | --- |
| SRC | Read in Frictional's public HPL2 and Amnesia: The Dark Descent source |
| WIKI | Frictional's HPL3 wiki |
| POST | A Frictional tech post |
| TXT | Read in the game's plain text files, in place |
| BIN | Read in the game's program |
| TALK | An interview or article; a developer's words where quoted |
| PIC | Seen in a picture or video frame |

Sure, likely or guess is given beside each. HPL2 is the engine of Amnesia 1, so an SRC value tells what the old look was made of, not what The Bunker uses.

## Step 1: public sources

### Why our mine reads as Amnesia 1

HPL2's frame, in order (SRC, sure; `RendererDeferred.cpp`, `RenderObjects`): depth, G-buffer, decals into the G-buffer, lights, glow, fog areas, full-screen fog, edge smoothing, sky, see-through things; then bloom, image trail, radial blur and a colour lookup as post effects. Everything is 8-bit and lit in gamma space, with one flat ambient box light per room. Our renderer already left that behind (linear, 16-bit float, Hable's curve, spot shadows). What still matches Amnesia 1 is the content side: flat ambient, few lights of one kind, no decals, no probes in the mine, tiling walls.

| HPL2 value | Number | Mark |
| --- | --- | --- |
| SSAO | 8 samples, half size, scatter length 0.2 of depth held between 0.015 and 0.13, depth difference factor 1.5 | SRC, sure |
| Shadow edge samples | 32, 16 or 0 by quality on a 32 by 32 jitter map | SRC, sure |
| Shadow quality by distance to the light | full to 10 m, medium to 20 m, low to 40 m, none beyond | SRC, sure |
| Bloom | 2 blur rounds, blur size 1.0, brightness weights 0.3, 0.58, 0.12 | SRC, sure |
| Enemy hearing | heard volume = volume x (1 - clamp((d - min) / (max - min))), acted on when above the enemy's `HearVolume` | SRC, sure |
| Enemy sight | a normal range and a shorter range when the player stands still in light below 0.35; a lit lantern makes the range 1.5 times longer | SRC, sure |

### What HPL3 added, from Frictional's pages

Already recorded in `bunker-look.md`: pre-pass lighting, linear space, Hable's curve with exposure set by hand in areas, SSAO at half size with 16 samples and 1.5 m radius, spot-only shadows, probes, fog with height and noise. New here:

| Finding | Mark |
| --- | --- |
| Tone mapping has three level settings: MiddleGrey (stored as `ToneMappingKey`), Exposure from -10 to +10, WhitePoint (stored as `ToneMappingWhiteCut`). SOMA's first level stores key 0.5, exposure 0, white cut 3.5. So exposure 0 is neutral, which fits a power of two, and the white point is far lower than the 11.2 we default to | WIKI, sure for the numbers; the power of two is a guess until step 2 |
| "The brightness of a light is typically 0 to 10" | WIKI, sure |
| Colour grading is a 16x16x16 lookup stored as a 256 by 16 strip, a volume texture without mipmaps, one for each level, and two can be faded | WIKI, sure |
| Level budget for an indoor level at 1080p: about 400 draw calls (500 at most), 1.0 million triangles (1.5 at most), 700 MB, about 50 occlusion queries | WIKI, sure |
| Shadows from spot lights are the second most expensive part of an indoor level. A light not needed for play has "shadows affect dynamic" off, so its map is drawn once and kept | WIKI, sure |
| Every lamp is four things: a glowing material on the bulb, a billboard for the glow, a small point light for what is near, a spot light for the beam and the shadows | WIKI, sure |
| Lights carry radius, brightness, falloff power, spot falloff power, gobo with type (diffuse, specular or both), "affected by SSAO", culled by distance, culled by fog, and flicker with random on and off times, an off colour and an off radius, sounds and particles | WIKI, sure |
| A light mask is a box; lights tied to it light nothing outside it. Only boxes exist | WIKI, sure |
| Materials: specular map with RGB strength and power in alpha; detail maps that tile over the base (grey 127 changes nothing) with a fade distance; height map for parallax; a "liquid trickle" layer that spreads and dries; decals write straight into the G-buffer, are lit, and need alpha blend for their normal map | WIKI, sure |
| Dust in the air: one box of particles wrapped round the eye. SOMA's Delta level uses 3,000 particles in a 10 m box, 8 cm each, fading in from 0.1 to 1 m and out from 10 to 16 m, 2 layers | WIKI, sure |
| Small things are faded out by their size on the screen (a setting such as 0.1 of the screen height), never lamps or things the player needs | WIKI, sure |
| Rooms are kept apart on at least two axes and joined by bent or zigzag corridors, so that one room hides the next | WIKI, sure |

### How the game was designed

| Finding | Mark |
| --- | --- |
| Gameplay first, then the place, then the story. It began as an add-on to Rebirth, with a very early prototype | TALK, Olsson |
| One sentence: one monster, a gun, the First World War | TALK, Grip |
| The creature "prefers darkness over light and can hear the player", and its logic is meant to be understood by the player. It "crawls around in the walls" | TALK, Olsson |
| Late in development it was sent into its holes more often and kept away from lit places, because testers felt the generator made no difference | TALK, Olsson |
| Lamps flicker when it is near while the generator runs. That tells the player where it is and hides its animation | TALK, Olsson |
| Each bullet that hits it makes it need more next time | TALK, Olsson, paraphrased |
| A cut idea: it left a fuel can outside a hole as bait. Cut as out of character | TALK, Olsson |
| The generator's sound carries a tone that seems to fall for ever, and stops when the fuel is gone | TALK, Olsson |
| Scares hang on what the player does (moving a crate), not on places he walks over | TALK, Olsson |
| One hub with a safe room, the rest open from the start, places of things and codes changed every game, 4 to 6 hours | TALK, Olsson |

### What players report of the creature

Observed by players, not confirmed by Frictional (community wiki and Steam guides, read as search summaries because the pages refused to load): it waits at the opening nearest a sound and can be heard breathing there; quiet sounds may or may not bring it out and loud ones (a shot, an explosion, a trap, a door broken with a brick) nearly always do; a heavy thing in front of an opening blocks it, and it then tries the next one; with the lights on it rarely leaves the walls to patrol and comes out in a lit place only for a loud sound near by; a shot, a grenade or a torch drives it off for a while. A later update "added new Stalker behaviors that increase unpredictability". Likely, all of it; the scripts in the game's folder settle it in step 2.

### Not found in public

Searched and not found: any Frictional post or talk on The Bunker's rendering, any published breakdown of its creature's states or numbers, any artist's breakdown of its props with triangle counts. Nordic Game lists a talk by Fredrik Olsson, "With challenge comes reward"; no recording or text was found. The game's own files answer most of this in step 2.

## Step 2: the game's own text files

Read in place in the installed game, build 13346472: the shaders (the game ships all of them as text), the creature's script, the generator and lantern scripts, the difficulty file, one level (the maintenance wing) and its wall kit. All TXT and sure, unless said. Nothing was copied; these are numbers and our own words. Distances are metres as the game stores them.

### For the renderer programmer

**It is deferred shading now.** The light shader reads a G-buffer (colour with a translucency amount, normal, specular colour, specular power, depth) and writes finished light. The 2010 pre-pass design in `bunker-look.md` is not what ships.

| Piece | What the game does | Ours today |
| --- | --- | --- |
| Tone values | Key 0.5, exposure 0, white cut 3.5 in the level read; the same three numbers as SOMA's first level, so they are the engine's defaults. No exposure area in this level | White point 11.2, exposure 1 |
| Tone formula | `out = hable(1.5 x light x key x exposure) x 2 / hable(2 x white_cut x key)`, Hable's constants as we have them. By our arithmetic, with the defaults a lit value of about 1.5 is already full white, where ours needs 11.2; and a dark value of 0.1 comes out about 2.2 times brighter than ours | `hable(c x exposure) / hable(white)` |
| Exposure scale | The shader multiplies by the exposure it is handed. The level stores 0 as neutral, so the program turns the stored value into a factor first. Which function is not in the text | A plain factor |
| Encode | The exact sRGB curve, fixed | A 2.2 power with a player gamma |
| Grading | After the encode, on display values: a 16x16x16 lookup read at `(c + 1/32) / (1 + 1/32)`, up to 8 lookups in a row, each mixed in by its own strength. That is how places fade into one another. This level has one | None |
| Bloom | A bright pass (`max(0, c - threshold)`, faded to zero at the screen's border), three blurred copies of growing size joined by three weights, square root of their mean, times a tint, added before exposure. Taps are jittered by noise and 1/128 of triangular noise is added against banding | Three levels, no square root, no dither |
| Light distance | `pow(1 - min(d / radius, 1), falloff power)`, as we have | Same |
| Spot shape | Without a gobo: `pow(max(0, 1 - 2 x distance from the centre of the projected square), spot falloff power)`. With a gobo: no angular falloff at all, only the picture | We built the cosine form. The game's is the other one |
| Diffuse | `albedo x N.L x colour`, no division by pi | Same |
| Specular | Blinn-Phong, `power = 2^(10 x gloss) + 1`, normalised by `(power + 8) / (8 pi)`, Schlick Fresnel that rises to white at grazing angles, held to 1, not tinted by the surface. A gobo's alpha shapes it. A light can be specular only | GGX for new materials (ADR 0011) |
| Shadows | Spot only. Receiver moved 0.5 cm along its normal (HPL2: 3 cm). 2x2, 4x4 or 6x6 filtered taps for low, medium, high. Each light fades its shadow out by distance from the eye | Jittered disk of 16 |
| Light box mask | Tested for each pixel in world space, hard edge; a box can also shut light out | None |
| SSAO | Radius 2 m, power 4.4, half size. A spiral of taps in fours, turned by a random angle for each pixel and by time; far taps read coarser depth. Each tap adds `max(0, 1 - length / radius)` along its direction. Gone beyond 64 m, fading from 32. Blur of 3 taps each side (0.93, 0.77, 0.56), a pass that reuses the last frame, then `occlusion ^ (power / 2.2)` | 1.5 m, 16 taps, no time pass, by choice |
| Probes | A box light with 9 coefficients for each colour. Overlapping boxes are joined as a weighted mean (sum of colour x weight, divided by the sum of weights). The same probe gives a dull reflection: higher bands are dimmed as gloss falls, and it is scaled by `diffuse / (diffuse + specular)` so dark places do not shine. The normal is tilted a quarter toward the box's edge "for more detail" | Weighted mean too; reflection planned |
| Fog | Four kinds: linear with an eased start, exponential, by height, and both. Colour's alpha caps it. Noise is a 3D picture read at four points in the first 8 m. A second fog can lie under the first. Fog areas are the same shader in a box | Distance and height, areas built |
| Decals | Blended by their alpha into all four buffers: colour, normal, specular colour and gloss. So a stain changes how the wall shines. Lifted 1 cm from the wall. No triangle limit set in the level | Planned as lit meshes; lift 0.2 cm |
| Relief | 2 to 14 steps, more at flat angles (`2 + 12 x (1 - z^2)`), then 3 refinements. Height scale 0.05 on the walls | Planned: 8 to 24 |
| Lamp beam and glow | No volumetric pass. A cone is 3 or 4 flat billboards along the beam with brightness 0.01 to 0.1, and a fog box of the lamp's size where light should hang in the air | Haze marched in the cone |
| Player defaults | Trilinear, anisotropy 16, SSAO, bloom, parallax and shadows on | |

### For the level artist

One wing of the bunker, counted:

| Thing | Number |
| --- | --- |
| Spot lights | 74, of which 43 cast shadows: 28 at low, 6 at medium, 9 at high resolution |
| Point lights | 116, none with shadows, 26 without highlight |
| Probe boxes | 37, plus 3 plain ambient boxes |
| Light boxes (masks) | 5 |
| Fog areas | 28 |
| Decals | 406, of 29 kinds |
| Static pieces | 1,391, of only 59 kinds |
| Entities (props, doors, lamps, things to pick up) | 2,037 |
| Particle systems | 48, of which 47 are dust in a lamp's light |
| Openings for the creature | about 25 |

- **A room lamp** is a spot of 3.5 m radius (most are 3.5 to 5), about 100 degrees wide, brightness 6, distance falloff power 0.5, with a low-resolution shadow that fades out 18 m from the eye. Lamps are short and strong: light does not reach from one lamp to the next. Point lights are fill: 4 m, brightness 0.3, falloff power 1.5. Colours are warm white, about (1, 0.92, 0.72) to (0.97, 0.82, 0.70).
- **Ambient is nearly black and warm.** Probe boxes carry brightness 0.025 and values near 0.01, red about three times blue. The level's fog is a dark warm brown (0.14, 0.09, 0.03), exponential, out to 40 m.
- **The lamp fixture itself** has a 27 cm point light of brightness 3, two 4 cm lights of brightness 35 that only make sparks on the glass, two glow billboards of 20 to 50 cm, and its own dust.
- **Dust is local, not everywhere.** Each lamp has 80 specks of 2 to 3 cm that live 4 s in a 2.4 m box, and 5 soft clouds of 2 m at a fifth of full strength. The box wrapped round the eye is switched off in this level.
- **Darkness is placed.** 26 small black fog boxes of about 1 x 1.3 x 1.4 m, opaque after half a metre: by size and count they plug the creature's openings, so a hole in the wall is a black mouth, never a lit tunnel.
- **Walls are three layers painted with vertex colour.** One material mixes clean concrete, damaged concrete and dirt, each with colour, shine and bumps, by the red, green and blue painted on the wall's corners. Clean and dirt are 2048 pixels, damaged 1024, the floor 2048 with a height map, trim strips 2048 by 256. That, not more geometry, is what stops a corridor from repeating: the straight wall piece has 274 polygons, the median piece of the kit 332.
- **Decals by kind:** 157 light blood splatters, 61 rock debris, 57 grunge, 35 painted signs, 14 scratches, then dirt, damage patches, leaks, oil, splinters and paper. About three for every wall piece.
- **The kit is small and reused**, some of it from the studio's earlier game: 331 straight walls, 239 scaffolding beams, 98 girders, 78 heaps of concrete dust, 52 pipes.

### For the gameplay programmer

The creature is one script of about 21,000 lines: a state machine of some 25 states under two modes, with a shared board that other things read.

**The rule that makes the generator matter.** While it wants the player (mode Active) and is in the walls: generator on, it only travels inside the walls to the opening nearest its interest and waits; generator off, it comes out. With the generator on, only the loudest sounds bring it out.

**Presence, the gauge that sends it away.**

| | Number |
| --- | --- |
| Fills while Active, each second | 1/210, doubled when it is right beside the player (falls to nothing at 30 m), plus 1/60 while on the screen, plus 1/30 while attacking or hunting |
| Generator on | fills 1.5 times faster, so visits are shorter |
| Generator off | fills at half speed, so visits are twice as long |
| Full | it turns Passive and walks to the nearest opening |
| Drains while Passive, only once it is inside the walls | 1/240 a second; 0.75 of that with the generator on, twice that with it off |
| So one rest lasts about | 320 s with light, 120 s in the dark |
| The safe room | it never turns Active while the player is in it, and hears nothing |

**Interest, how sound becomes a place.** One circle with a centre and a radius, starting as wide as the level.

- Each sound it accepts moves the centre to the sound and shrinks the radius by a fixed step, sized so that the loudest sounds alert at once, the next class after 2, then 8, 10 and 12 sounds.
- Steps count half. Winding the lantern counts 1.5 times with the generator on and a quarter with it off. Dragging a thing counts up to double by its weight (full at 15 kg). Walking is not heard at all.
- At 15 m radius it is alerted: it draws a wait of 9 to 15 s, and the next sound after that brings it out.
- Silence lets the circle grow back: nothing for 5 s, then slowly until 30 s, then fast.
- In the walls it listens from one metre in front of its opening, ignores what a wall hides unless it is within 4 m, and hears running only within 8 m. In Passive mode it needs several sounds in a few seconds before it looks.
- It ignores its own noise: things it bumped in the last 4 s and anything within 2 m of them.

**Lamps tell where it is.** One lamp is checked each frame. A lamp flickers when the creature is within 25 m walking, or 15 m inside the walls, in three stages that get more frantic at 70 and 40 percent of that distance.

**Other numbers.** It runs at 6.2 m/s. One or two shots drive it off. An alert lasts 8 s. It searches up to 6 places. It cuts through the walls when the way round is over 30 m. Player within 2.25 m in front of the opening it comes out of: struck down. The generator runs 3.5 minutes on one can and holds 5; lamps flicker on the last can. Winding the lantern is heard within 15 m. The hand lantern is a 60 degree spot of 12 m and brightness 2.5 with a gobo and a sharp shadow, a faint 85 degree spill without shadow, and two small fill lights round the hand.

### What this answers in our plans

| Our guess | The Bunker |
| --- | --- |
| `bunker-air.md`: white point 3.5 is SOMA's | It is The Bunker's too. But the formula has a gain ours lacks. Worked out since: with key 0.5 it is our own formula with exposure 0.75 and white point 1.137, so two numbers and no port; see "The light, in numbers" in `docs/design/mine-look.md` |
| Exposure is a power of two | Still not seen; 0 is neutral, and the shader multiplies. The program decides |
| Where grading sits | After the encode, on display values |
| How probes join | Weighted mean |
| Dust: a 4 m box round the eye, specks of 0.15 to 0.4 cm | Dust at each lamp, specks of 2 to 3 cm, 80 of them, plus soft clouds |
| Decal lift 0.2 cm | 1 cm |
| Relief of 8 to 24 steps | 2 to 14, then 3 refinements |
| `hunter-mind.md`: presence 30 percent, longest quiet 120 s | By our arithmetic from the rates: it wants the player for 70 to 140 s with the generator on (spent inside the walls) and 210 to 420 s with it off, less while it is seen; then it is away for about 320 s with light and 120 s in the dark |
| A hit shortens the next rest | A hit makes it leave, and the rest after it is tuned apart, by difficulty |
| `frame-time.md`: one shadowed lantern and a few lamps | 43 shadowed spots in one wing, two thirds at low resolution, all fading out at 18 m |

## The ten changes, ranked

Ranked by how much of The Bunker each brings for its work, now from the game's own numbers. None has been rendered here, so the frame times are our earlier estimates.

| # | Change | From | Cost |
| --- | --- | --- | --- |
| 1 | The tone formula with its gain, white cut 3.5, and the sRGB encode | Tone pass | Small: one shader. Every stored picture changes |
| 2 | Lamps short and strong: radius 3.5 to 5 m, brightness about 6, falloff power 0.5, wide, with low-resolution shadows that fade at 18 m; ambient nearly black and warm | Level's lights | Small: numbers in the mine. Needs more than 4 shadowed spots in a frame, at low size |
| 3 | Walls from three layers mixed by vertex colour: clean, broken, dirty | Wall material | Middle: one new material kind, painted by rule in the generator |
| 4 | Decals that change colour, bumps and shine, about three a wall piece, in some 30 kinds | Decal track | Middle; planned in `surfaces.md`. Our lit-mesh plan must also carry shine |
| 5 | Probes in every room of the mine, with their dull reflection | Box lights | Small: built, unused |
| 6 | Dust at each lamp (80 specks and 5 clouds) and a fog box where light hangs; black fog plugs in every hole | Particle and fog tracks | Middle: particles are planned; fog boxes are built |
| 7 | Lamp fixtures: spark lights on the glass, two glow billboards, cone billboards for the hand lantern | Lamp entities | Small to middle: billboards are new |
| 8 | One grading lookup for each place | Tone pass | Small |
| 9 | The creature's two gauges, presence and the interest circle, with the generator rule | Creature script | Large: replaces parts of the director; whole numbers needed |
| 10 | Lamps that flicker by its distance, in three stages | Creature script | Small once lamps can flicker by script |

Left out on purpose: SSAO's time pass (our pictures must not depend on earlier frames), and more triangles (the kit is low in polygons).

## Step 3: the program's answers

Read in the game's main program with Ghidra (BIN). The first analysis ran out of memory and was thrown away; these come from a second one that ended without an error. Each answer was read in decompiled code, none was run.

| # | Question | Answer | How sure |
| --- | --- | --- | --- |
| 1 | Stored exposure to factor | `factor = 2 ^ exposure`. Stored 0 is 1, each step is one stop. The engine's own defaults are key 0.5, exposure 0, white cut 3.2, gamma 2.2; levels store 3.5. Scripts and exposure areas add an offset that eases toward its goal. Film grain is tied to it: stronger when exposure is low | Sure |
| 2 | Where occlusion is multiplied in | Once, over the finished light buffer, after every light: probe boxes, sun, point and spot lights, shadowed spots, then a clamp, then occlusion. It darkens lamp light too, not only ambient | Sure of the order; that the blend is a multiply is read from the blend mode's number |
| 3 | Shadow maps | Sizes come from one table: 128, 256, 256, 512, 1024, 2048. The player's setting (0 to 3) picks where low starts; medium and high are the next two. Default (2): low 256, medium 512, high 1024. Highest: 512, 1024, 2048. The pool is made once: 16 low, 12 medium, 4 high, so at most 32 shadowed spots at a time. Bias is a polygon offset: a global constant and slope times each light's two multipliers | Sure of sizes and pool. The global bias constants and how a still light keeps its map were not read |
| 4 | Bloom | Bright pass at half size. Threshold = 0.75 x white cut in light units, so 2.6 where full white is about 1.5: only lamps and flames bloom. Three blur levels at a quarter, an eighth and a sixteenth of the screen. Their weights are `clamp((width - 4) / 4)^2` and the same with 8 and 16; with the default width of 128 all three are 1. Tint white, falloff 0.5 | Sure of the defaults; a level or script could change them and that was not looked for |
| 5 | Probe baking | Not in the game. It only loads the 27 numbers of each box and can fade a box between named sets. Baking is an action of the level editor, which was not analysed. Levels keep one named set for each area (three in the wing read, thirteen in the hub), and no script switches sets: ambient does not change with the generator | Sure that the game does not bake; how the editor bakes is unknown |
| 6 | Loudness and walls | From the scripts: a sound for creatures is a place, a reach in metres and a class. Crawl 1.5 m and sneak 2 m (class -1, ignored), walk 3 m (2), run 10 m (3), dry trigger 6 m (1), lantern 15 m (2), flare 25 m (3), wood breaking 15, 35 or 50 m (3, 4, 5), grenade 500 m (5), shot 500 m (6). From the program: a wall hides a sound by rooms, not by a ray. The level has sound areas and connections between them, each tied to a door; a sound in another area is hidden unless a connection between the two is open. The creature drops hidden sounds of class 3 and lower; 4 and above pass | Table sure (step values are the base script's). Room test fairly sure: some jumps were lost in decompiling |

What this changes:

- Exposure in our settings is a power of two, and 0 is neutral: the guess in `bunker-air.md` holds.
- Occlusion over all light is the opposite of our plan (ambient only). It is why lamp-lit corners in The Bunker look dirty and deep.
- Shadows for many lamps are cheap there because most are 256 wide. A pool of 16, 12 and 4 is the budget to copy; ours allows 4 to 6.
- Bloom's threshold is far above white, so walls never glow.
- Hearing through walls needs no rays: rooms and doors, which the mine's tiles and doors already give.

## Sources

- Frictional Games, HPL2 and Amnesia: The Dark Descent source: https://github.com/FrictionalGames/AmnesiaTheDarkDescent
- HPL3 wiki: [materials](https://wiki.frictionalgames.com/page/Hpl3:Engine:materials), [rendering](https://wiki.frictionalgames.com/page/Hpl3:Engine:rendering), [HDR](https://wiki.frictionalgames.com/page/HPL3/Level_Design/HDR), [colour grading](https://wiki.frictionalgames.com/page/HPL3/Color_Grading), [indoor performance](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Indoor_Level_Performance), [point lights](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Point_Lights), [spot lights](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Spot_Lights), [light masks](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Light_Masks), [environment particles](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Environment_Particles), [decals](https://wiki.frictionalgames.com/page/HPL3/Level_Design/Decals), [level settings](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Level_Settings)
- Superjump, "The Making of Amnesia: The Bunker": https://www.superjumpmagazine.com/the-making-of-amnesia-the-bunker
- GamingBolt, interview with Fredrik Olsson: https://gamingbolt.com/amnesia-the-bunker-interview-semi-open-world-structure-stalker-and-more
- The Escapist on the cut trap: https://www.escapistmagazine.com/amnesia-the-bunkers-monster-used-to-be-an-even-bigger-nightmare/
- PlayStation Blog, Thomas Grip: https://blog.playstation.com/2023/06/01/amnesia-the-bunker-launches-june-6/
- Dread Central on the Beast: https://www.dreadcentral.com/editorials/492723/monster-mania-the-beast-is-frictionals-best-creation-yet/
- Steam guide, "How the Monster roughly works": https://steamcommunity.com/sharedfiles/filedetails/?id=2986005498
- Amnesia fan wiki, Beast: https://amnesia.fandom.com/wiki/Beast
- Nordic Game, speaker page: https://nordicgame.com/speakers/fredrik-olsson/
