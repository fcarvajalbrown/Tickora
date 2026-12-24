# Image audits against Amnesia: The Bunker

One entry per big change: the same views before and after, beside the closest frames of the game's official videos and screenshots (studied locally, not committed), with a verdict and comments. The comparison that started this is `bunker-comparison.md`.

## Normal maps, mipmaps and filtered sampling

- Looked at: 12 standard views from `mine_shot` before and after; `start_lamp` beside store screenshot 4, `tunnel_power` beside the gameplay demo at 240 s, `monster_4m` beside the demo at 372 s; the raked wall of `tunnel_power` and the lift enlarged three times.
- Better: raked walls and ceiling gain relief, the blocky pixels up close are gone, and so is the sparkle on the far floor.
- Checked: dark specks low on the raked wall. Enlarged, they follow the cracks of the rock and come from relief turned away from a grazing lamp. The orientation tests cover plain, mirrored and rotated surfaces.
- Worse: distant gravel is now smooth and has little character. Walls lit head-on hardly change.
- Still far from the reference: the beam is wide and bright, the timber is orange, the air is clean, and the monster has no surface detail.
- Cost: about 0.3 to 0.5 ms more per frame at 1280x720 on the RTX 3060, measured while other builds shared the GPU.
- Verdict: accepted.

## Hands and the hand lamp

- Looked at: 16 poses from `mine_shot --hands`; lamp on, off, carrying and reaching beside the gameplay demo at 252 s, 300 s and 372 s; both hands enlarged.
- Better: the view has a person in it. The left hand comes from the lower left like the reference, fingers and thumb close around the grip, the cuff is wrapped, the lens glows from the side, and the lamp sinks into the dark when off. The right hand carries the can and reaches for things.
- Weaker than the reference: the skin is smooth and evenly lit, without veins, dirt or cuts. The lamp throws no visible light into the air, and close to a wall the whole hand is lit flat.
- Verdict: accepted. Skin relief and haze in the beam are the next steps for it.

## Menus, prompts and end screens

- Looked at: 16 screens at 1280x720 and 1920x1080, beside the gameplay demo's inventory at 264 s and 444 s.
- Better: before, there was no menu and the text was a pixel font. Now a typewriter face, an amber marker for the chosen line, a dimmed live view of the mine behind, brightness marks, a goal card and end screens with the run's numbers.
- Fixed after looking: "Pour fuel" was lost against the bright generator, so prompts sit on a dark plate.
- Weaker than the reference: the Bunker's pause screen is an object, a worn leather satchel with paper notes. Ours is plain text on black.
- Not proven: mouse, hover, fullscreen and focus changes in a real window.
- Verdict: accepted.

## Torch beam, haze, fog, bloom and grain

- Looked at: 14 standard views before and after, beside the gameplay demo at 252 s, 276 s, 360 s, 396 s and 576 s and store screenshot 0, with brightness and saturation measured; then five fog and haze strengths side by side.
- Better: this is the largest step towards the reference so far. The beam is narrow and uneven, the lamps glow and light the air below them, the timber is no longer orange, and unlit stretches are dark.
- Changed after looking: the far end of a tunnel read as a flat grey rectangle and the monster could not be seen at 12 m. The cause was haze in the player's own beam, not the fog. The beam's haze is a sixth of what was built and the fog colour is half.
- Weaker than the reference: the middle of the beam is still too bright on a near wall, and nothing drifts in the air.
- Cost: median 4.4 ms before and 6.0 ms after at 1920x1080 on the RTX 3060, measured with the machine quiet. After all merges it measured 7.0 to 7.2 ms while another build was running.
- Verdict: accepted.

## Hand lantern, generator, fuel can and lift cage

- Looked at: `mine_shot` standard and hand views before and after beside the gameplay demo at 096 s, 252 s and 348 s and the `bio_ascensor` photo, and `object_shot` views of each object from about 1.5 m and 4 m with the lamp and with the generator running.
- Better: none of the four reads as a stack of boxes. A brass lantern with a visible flame hangs from a fist by its bail; the generator has a finned cylinder, a spoked flywheel that turns while it runs, a belt, drum, tank, exhaust and a needle fuel gauge; the can is chamfered with a pressed X, three handle bars and worn paint, and its spout no longer sits beside the forearm; the cage has barred sides, a floor plate, a shackle under a black hole, a folded barrier and a bell.
- Departures from the build plan: the cage sides and back stand about 1.3 m from the centre, not 1.1 m, because the player can walk 1.15 m off centre. The bell hangs above eye height for the same reason.
- Weaker than the reference: flat facets on every round part, the skin still shows little of the knuckles and nails in this light, there is no glass on the lantern, and the cable into the hole is barely seen from the floor. No powered lamp stands near the can or the lift, so their two lightings look almost alike.
- Cost: median 6.9 ms at 1920x1080 on the RTX 3060 with the rules, monster and objects merged (two headless runs, 99th percentile 9.5 and 9.9 ms, one frame of 122 to 126 ms in each). The heaviest frame in the triangle test has 13,846 triangles against the limit of 25,000.
- Checked by the builder only.

## Monster

- Looked at: the monster at 12 m, 9 m and 4 m, lamp only and powered, listening, lunging and caught, a walk, eight frames of a right-angle turn, and the caught moment in the game, beside `launch-trailer/038.jpg` and the coal face photo `veta_carbon`.
- Better: before, a pale upright stick figure with two white cubes for eyes. Now a low four-legged mass with a humped back, thick jointed forelimbs, wet coal hide with relief, shale plates and three broken props. The head sits in the shoulders with no snout, the mouth is a gap with a few broken shards, the two small eyes are uneven and glint only in the lamp beam, and a faint light behind it outlines it from far off. Its paws stay where they land while it walks and stay under it through a turn.
- Weaker than the reference: the shards still read as teeth, the hide is speckled where the photo has broad planes of shine, at 12 m the eyes carry it more than the outline, and in the game the death fade leaves the caught face almost black.
- Cost: about 4,200 triangles and one unshadowed point light while it is in the beam past 4.8 m. The merged frame time is in the entry above; the start view it was measured from does not show the monster.
- Changed after looking: at the catch one eye glared like a headlamp and hid the face. Its size and glow are lower; twelve catch frames were rendered before and after, and the eye is now a small glint.
- Verdict: not yet judged by Felipe.

## Settings tabs, graphics switches and the engine tab

- Looked at: the five settings tabs, the unlit and wireframe views and the stats overlay at 1280x720 and 1920x1080, and two views of the mine for every preset and every switch turned once. The Bunker's pause screen at 264 s and 444 s of the gameplay demo is the closest reference.
- Better: the graphics and engine tabs barely veil the mine, so a switch shows its effect behind the list. The engine's lit, unlit and wireframe views and its numbers can be seen from inside the game.
- Unchanged: every other screen of `examples/screens` at both sizes is identical pixel for pixel to the build before this change, so Epic is the old look.
- Weaker than the reference: the Bunker's menus are part of its world; ours is a list of text. Shadows off, shadow edges and filtering are hard to tell apart at a glance in these two views.
- Cost: none at Epic beyond noise. Median of six alternating headless runs at 1920x1080 on the RTX 3060, other builds running: 11.65 ms before and 11.44 ms after. With the machine quieter, `graphics_shots` medians were Low 4.7, Medium 7.6, High 8.1 and Epic 8.2 ms.
- Verdict: not yet judged by Felipe.

## Settings review: High preset, stats overlay and the engine tab

- Looked at: the engine tab lit, unlit and wireframe, the stats overlay over the start card, both at 1280x720 and 1920x1080, and the four presets side by side in four views of the mine.
- Changed after review: the engine tab lost its full-height dark plate, which had hidden the left half of the mine behind a hard edge. Wireframe now has a soft fade and outlined text. The start card moves below the stats overlay instead of printing over it. High now turns bloom off, as does Medium, because at 4x filtering alone it could not be told from Epic.
- Weaker than the reference: in wireframe the readout sits over dense lines and reads less easily than in the other two views. Grain and vignette change the picture by no more than about 12 levels of 255.
- Cost: none at Epic beyond noise. Median of three alternating headless runs at 1920x1080 on the RTX 3060, other builds running and the numbers noisy: 10.62 ms before and 8.13 ms after. `graphics_shots` medians: Low 7.1, Medium 9.7, High 10.7, Epic 11.8 ms.
- Verdict: not yet judged by Felipe.

## Gallery shell and vault

- Looked at: the 14 standard `mine_shot` views before and after, extra views of side walls, a bend, a junction and a lamp at several distances, and five `vault_shot` views, beside the photos `veta_carbon`, `tosca`, `Interior_mina`, `Walking_through_Chiflon`, `interior_entrada` and `bio_bajando` and the gameplay demo and launch trailer frames.
- Better: the walls read as strata (near-black coal, a lip, a pale band with olive-yellow patches, a thin ochre seam, grey shale), three timber sets a tile give the close rhythm of the photos, the roof is low and stepped, black banks edge the walkway, rails follow one haulage way to the lift, and the vault is close to `interior_entrada` with its courses, handrail, two cables and warm crown bulbs.
- Changed after a review: the rail heads used the floor plate texture and read as twisted rope, and are now plain worn steel. The lamp glass was a cone that showed only its tip below the caps; it is now a rounded bulb, so the halo is back: clear at 6 m, small at 9 and 12 m. Its unshadowed glow is stronger and reaches further, so the walls between the posts are lit. The banks turned pale under a lamp and now have almost no shine. The pale band pinches over several vertices instead of one, its olive, ochre and dark patches come from the texture and not from triangles, and each wall shape reads the texture at another offset.
- Measured: mean brightness of `tunnel_power` 28.4 before the gallery and 36.1 after, `lamp_near` 20.5 and 22.3, `monster_12m_power` 28.3 and 36.0.
- Weaker than before: the generator room is a little darker (14.9 and 12.8), because its walls are now coal.
- Weaker than the reference: the shale roof is barely lit by the lantern, streaks of the roof texture stand out close to a powered lamp, the lower edge of the pale band is still drawn by straight segments, and the vault brick changes direction of mapping where the arch turns.
- Cost: at 1920x1080 on the RTX 3060, six alternating headless runs each, some while other builds ran: median of the run medians 8.2 ms before and 10.7 ms after, p99 12.6 and 16.2 ms, longest frame 127 and 187 ms. Every pair was slower after, by 1.5 to 5.0 ms. The start view has 22,200 vertices against 15,500, and this renderer moves all of them on the CPU each frame. On the speed branch's renderer, which keeps still meshes on the GPU, the same six pairs gave 2.9 ms without the gallery and 3.2 ms with it, p99 4.3 and 4.7 ms, longest frame 6.7 and 12.3 ms. The heaviest frame in the triangle test has 22,590 triangles, up from 13,846, against the limit of 25,000. No GTX 1080 has run it.
- Checked by the builder only.

## Fog areas and exposure areas, engine only

- Looked at: 12 views of the `air_areas` example, a lit hall with a door to a dark boiler room, each effect on and off. 51 `mine_shot` and 5 `vault_shot` views, each on the RTX 3060 and on WARP, hash the same before and after, so nothing changed in the mine.
- Better: the room reads as holding its own damp air from the hall, and the hall stays clear. Raising the exposure to 3 inside brings out the boiler, the floor and the timber without touching a lamp, and the fade shows no jump.
- Changed after looking: the first version of the example was so dark, and its fog so pale, that the room was a flat grey plate. The lamps are stronger and the fog darker now.
- Changed after a review: a long pale box beside the eye was drawn over a separate dark box ahead of it, as a pale wedge cutting through the dark fog. Boxes are now sorted by the plane between them; in the same view the dark box covers the pale one where it stands in front. The 12 views of the example did not change.
- Weaker than the reference: the fog is even through the box, without the noise and movement HPL3 has, and it ignores the lamps, so a raised exposure makes it glow. Mine fog must stay near black. Thick fog over plain walls shows faint bands.
- Not compared with frames of the game, because the example is not a mine view.
- Cost: `docs/design/phase-8-exposure-fog-volumes.md`, GPU cost.
- Checked by the builder only.

## The way in: lamp room, shed, stair and vault

- Looked at: 17 `mine_shot --way` views from the lamp room to the first gallery and back, the 14 standard views, and close views of the lamp rack, the rails and two gallery walls before and after, beside the photos `lampareria`, `galpon_acceso`, `sala_espera`, `Chiflon_Stairway`, `Mine_Entrance`, `Chiflon_del_Diablo`, `interior_entrada`, `bio_bajando` and `Walking_through_Chiflon`.
- Better: the demo now begins somewhere. The stove, the numbered rack, the panelled door, the shed trusses, the painted front over the arch, the yellow rail and the two bulbs in the brick vault can each be matched to a photo.
- Changed after looking: the rack was too dark to be found, so one lantern hangs lit and throws light on the board. Dusk light was raised by about two thirds, because the shed and stair read as black. The bent rails were inside out and looked like black tubes; both now have lit rust sides and steel heads.
- The pale band: its lower edge no longer steps up and down between vertices. It bends gently, still in straight segments, with the same number of triangles.
- Weaker than the reference: the photos are daylight and ours is dusk, so the front is only readable by lamp. The stair is dark between the landing and the vault. The wrecked cart is a shed cart lying on its side and not a wreck of its own.
- Cost: at 1920x1080 on the RTX 3060, four alternating headless runs each, machine quiet. The same four underground views drawn with all effects: median of the medians 3.93 ms before and 3.75 ms after. The game's start view is now the lamp room, so its numbers compare two places: median 3.10 ms before and 1.76 after, p99 4.88 and 3.18, longest frame 22.6 and 29.3 ms, the last one a single spike. Four views of the yard, shed, stair and vault with all effects gave 6.0, 3.8 and 5.8 ms in three runs, against 4.1, 3.7 and 4.4 ms underground in the same minutes; the spread says these are noisy, but the way in costs more than the galleries. The triangle counts of this first version are replaced by the ones below. No GTX 1080 has run it.
- Changed after a review: a strip of sky showed between the painted arch and the vault brick on the way down, and dark wedges cut into the last vault ring seen from the first gallery. A brick lintel now closes the first, and the ring now follows the same curve as the vault and hangs 3 cm below the gallery roof. Looked at: 23 views of the arch from row 24.6 to 23.6 at four pitches, from the side, from below and looking back, and six views back from the gallery, before and after.
- Triangles: the earlier test left out the monster, which adds about 4,200. With it in view this version had 28,220 before the review. The yard is no longer drawn from the level vault and the galleries, nor the galleries from the yard, because the vault roof hides them. With that, the test's heaviest frame has 20,456 triangles of scenery and 22,590 with the monster in view. A finer sweep of 2,016 views for each walkable tile peaked at 22,874 and 24,578, against the limit of 25,000. In 108 views drawn with and without the new rules, no pixel changed.
- Cost of the changes after the review, same card and size, all effects, each view held for 50 rounds, four alternating runs, median of the medians: yard 2.42 ms before and 2.37 after, shed 2.32 and 2.30, up the stair from the landing 2.64 and 2.79, back from the gallery 3.18 and 2.98; longest frame of any run 6.7 and 4.9 ms. `effect_cost --surface` as it stands shows the opposite, 6.3 ms before and 8.8 after in three noisy pairs. It changes view every nine frames, and the likely reason is that a mesh moves to a static buffer only after 30 frames in a row: the yard used to be drawn in all four views and now is not. So a player who keeps crossing between vault and yard pays for uploads that one who stays does not. The game's headless start view did not change beyond noise: 1.86 and 1.97 ms, p99 3.24 and 3.42, longest 19.5 and 13.0.
- Checked by the builder and one reviewer.

## Dressing and lettering

- Looked at: the 14 standard `mine_shot` views, 18 `--way` views and 26 dressed places before and after, and about 50 closer views after, beside the photos `Interior_mina`, `veta_carbon`, `tosca` and `Mina_Chiflon` and ten frames of the gameplay demo.
- Better: the galleries carry traces of work. Caps have chalk gallery numbers with an arrow to the lift, braces run along the posts, some walls are planked or cut into low black alcoves, a cable follows the roof edge from the generator, a drain pipe runs along one wall, and the coal face, the barricade and the smashed cart each give a place its own look. Six black plaques name the winch sector, point to the lift and warn before a weak roof.
- Changed after looking: chalk and plaques in the middle of a tile were hidden behind nearer caps, so chalk now sits mostly after a junction or a lamp gap, and most plaques moved to end walls. The cable was a pale ribbon and is now dark. Puddles were grey discs and now show wet gravel. The cart wreck read as a heap of boards until it was turned with its wheel and split side to the gallery.
- Repetition: no two neighbouring tiles on one side have the same wall cover. In the views looked at no pattern stood out, but braces use only three shapes over 83 places.
- Weaker than the Bunker: its rooms hold single objects worth walking up to and scattered litter on the floor; ours are still mostly structure.
- Changed after a review: the sacking was rigid striped panels. It now hangs from a rod in uneven folds, with sagging top edges, torn hems and loose threads, and has its own painted texture with a coarse weave, damp stains and coal dust.
- Weaker than the reference: the narrow half of one sacking still looks a little like slats from the side, puddles have a hard edge because there is no blending, chalk is thinner and more even than a hand would leave it, and the photos have more broken timber on the floor than the 0.35 m limit allows. Far chalk is cut by the cap in front of it, so only one or two marks can be read at a time.
- Cost: at 1920x1080 on the RTX 3060, four alternating headless runs each, other builds possibly running, median of the medians. Four underground views with all effects: 3.86 ms before and 4.12 after, p99 5.75 and 6.22, longest frame 8.0 and 8.0; an earlier set of four gave the same gap, 3.58 and 3.86. The start view, the lamp room, did not change beyond noise: 1.97 and 1.97 ms, p99 2.95 and 2.99, longest frame 10.3 and 12.7. No GTX 1080 has run it.
- Cost after the review, same card and size, four alternating runs of the three builds, other builds compiling meanwhile, median of the medians: the four underground views took 3.67 ms before the package, 3.84 with it and 3.70 now; the start view 1.73, 1.71 and 1.69. The p99 is too noisy to compare: 6.5, 6.0 and 9.8 ms for the underground views, 3.7, 2.9 and 3.1 for the start view. The longest frames were 21.0, 22.7 and 24.2 ms, and 17.6, 12.0 and 31.1.
- Triangles: the first figures left out the fuel can. A player who carries one holds 2,502 more triangles (arm 1,734, can 768), and with the monster added that gave 25,330 at (7.38, 7.00) and 27,080 on the stair at (21.87, 2.62), over the limit of 25,000. The test and `triangle_sweep` now count the can in every view. Three changes brought the views back under the limit without removing any dressing: tiles are tested exactly against the picture, the monster is left out when no part of it can reach the picture, and the faces that closed walls, roofs, floors and alcoves inside the rock are not drawn. Two finer sweeps of 777,000 and 745,920 views both peak at 23,438, lamp and can in hand and the monster drawn, at (7.38, 6.62). The heaviest view without the monster has 22,958, in the lamp room.
- Pictures before and after those cuts: of 260 random views, 188 are identical and 72 differ by at most 5 of 255 levels, all from the faces inside the rock; the tile test alone changed none of those 72. In 56 views from the stair and vault with the monster next to them, the last monster rule changed nothing.
- Checked by the builder and one reviewer; the changes after the review by the builder only.

## Events: roof falls, the shut way in and the cage

- Looked at: `mine_shot --events`, 16 views at 960x540: a weak roof standing, 8, 16 and 60 ticks into its fall and settled, from the front and the side; the arch open, falling, in dust and closed, and closed as seen from the landing and from the stair above; the lift with its cage away, coming and landed. Compared with `launch-trailer/013.jpg`, the plan's photos and our own start view. All 14 standard and 18 `--way` views were drawn before and after: only `lift` changed, on purpose.
- Better: the way back closes in front of the player with slabs, dust and a short shake. The lift is a gate over an empty shaft until the cage comes down into it, so ringing and waiting can be seen.
- Changed after looking: the first rubble was one smooth mound of coal. It is now a stepped heap with shale slabs and broken timber. The weak roof got a sagging slab, a leaning prop and a split bar.
- Weaker than the reference: the Bunker's blocked passage is mostly timber, with a warm slot of sky at the top. Ours is mostly stone, the plan's slot of sky is not there, and the arch heap shows a flat pale slab under the crown bulb. By lamp alone the sag of a weak roof is hard to see from two tiles away; the prompt and the groan carry the warning. A settled fall in an unlit gallery is nearly black.
- Changed after a review: the view from above looked over the arch at the sign and showed no rubble. It now looks down the stair: stone, a slab and a broken timber fill the arch from side to side under the red rim, darker toward the foot, with no gap to the vault.
- Changed after a review: a player killed by a roof saw the slabs hang at the ceiling and the view shake without end. `mine_shot --crush` plays that death, 0 to 600 ticks after it: the slabs drop past the lamp in a quarter of a second, by half a second the rubble covers the view, and it is still from then on. The end screen fades in over it.
- Triangles: with every roof down and the cage landed, the heaviest frame has 20,748, and 22,882 with the monster in view. Untouched, 20,456 and 22,590, against the limit of 25,000.
- Cost: 1920x1080 on the RTX 3060, other builds running, so noisy. The game's headless start view, four alternating runs each, median of the runs before and after: median 1.82 and 1.80 ms, p99 4.2 and 3.4, longest frame 12.0 and 9.1; one run before had a single frame of 86 ms. `effect_cost --events 5`, three runs, median of the medians: weak roof standing 2.94 ms, in dust 2.61, settled 2.59; way in open 2.57, in dust 2.62, closed 2.63; lift away 2.44, landed 2.50. The worst p99 of any view and run was 8.2 ms and the longest frame 15.5, both in the dust of the way in, in one run of three. No GTX 1080 has run it.
- Checked by the builder and one reviewer.
