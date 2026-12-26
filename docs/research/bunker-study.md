# How Amnesia: The Bunker reaches its look and its tension

Question: what does The Bunker do, in numbers, that our coal mine does not, so that a renderer programmer, a level artist and a gameplay programmer can each start work.

State: step 1 of 3 (public sources) is written. Step 2 (the game's own text files) and step 3 (the program) follow; sections marked "waits for step 2" are filled then.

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

### Not found in public

Searched and not found: any Frictional post or talk on The Bunker's rendering, any published breakdown of its creature's states or numbers, any artist's breakdown of its props with triangle counts. Nordic Game lists a talk by Fredrik Olsson, "With challenge comes reward"; no recording or text was found. The game's own files answer most of this in step 2.

## Sources

- Frictional Games, HPL2 and Amnesia: The Dark Descent source: https://github.com/FrictionalGames/AmnesiaTheDarkDescent
- HPL3 wiki: [materials](https://wiki.frictionalgames.com/page/Hpl3:Engine:materials), [rendering](https://wiki.frictionalgames.com/page/Hpl3:Engine:rendering), [HDR](https://wiki.frictionalgames.com/page/HPL3/Level_Design/HDR), [colour grading](https://wiki.frictionalgames.com/page/HPL3/Color_Grading), [indoor performance](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Indoor_Level_Performance), [point lights](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Point_Lights), [spot lights](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Spot_Lights), [light masks](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Light_Masks), [environment particles](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Environment_Particles), [decals](https://wiki.frictionalgames.com/page/HPL3/Level_Design/Decals), [level settings](https://wiki.frictionalgames.com/page/HPL3/SOMA/Level_Design/Level_Settings)
- Superjump, "The Making of Amnesia: The Bunker": https://www.superjumpmagazine.com/the-making-of-amnesia-the-bunker
- GamingBolt, interview with Fredrik Olsson: https://gamingbolt.com/amnesia-the-bunker-interview-semi-open-world-structure-stalker-and-more
- The Escapist on the cut trap: https://www.escapistmagazine.com/amnesia-the-bunkers-monster-used-to-be-an-even-bigger-nightmare/
- PlayStation Blog, Thomas Grip: https://blog.playstation.com/2023/06/01/amnesia-the-bunker-launches-june-6/
- Dread Central on the Beast: https://www.dreadcentral.com/editorials/492723/monster-mania-the-beast-is-frictionals-best-creation-yet/
- Nordic Game, speaker page: https://nordicgame.com/speakers/fredrik-olsson/
