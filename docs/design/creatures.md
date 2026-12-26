# The three creatures of the coal mine

Felipe's choice, in his words: "I LOVE ALL 3 USE THEM FOR DIFFERENT PURPOSES THE HIDE CAN BE A SMALL ENEMY LIKE A BAT THAT JUMP SCARES LIKE ALIEN ISOLATION AI FOR THE OTHERS THE HORSE LIKE FINAL BOSS IN A DREAM LIKE PLEASE LIKE THE ENDING OF AMNESIA THE BUNKER".

| Creature | Purpose | State |
| --- | --- | --- |
| The Stooper | Hunts the player through the whole mine | In the game |
| The Hide | A small thing on the roof that startles and gives the player away | In the game |
| The Blind Mare | Hunts with the same mind, and is the last enemy, in a dream | Built, not yet played by a person |

What the models are and how they are made: `notes/creatures.md`. Choices marked **Open** are Felipe's. Each has the option an agent took meanwhile, and all are in `notes/overnight-decisions.md`.

## What the research says

### Alien: Isolation

| Finding | Source | What it becomes here |
| --- | --- | --- |
| Two minds. A director always knows where the player is; the alien does not, and "has to figure it out for itself" | [1] | `Director` and `Hunter`. The hunter is only ever handed an area, and a test proves it |
| The director sends the alien toward the player's general area now and then, never to the exact place | [1], [2] | An area is a ring of walking distance round the player with the near part left out |
| A menace gauge rises when the alien is near, in view, or close by on the tracker. When it stays high too long the alien is sent away, into the vents | [1], [2] | `menace`. The mine has no vents, so the Stooper walks off to a far dark place |
| Over 100 nodes in the behaviour tree, about 30 at the top that pick the kind of behaviour | [1] | A small tree, about ten leaves, in the order given below |
| Some behaviours start locked and open when the player reaches conditions or places in the story. Never because the player died | [1] | `Trick`s, opened by what the player gets away with |
| Four cones of sight. The longer the player stays in one, the stronger the signal, and readings fade | [2] | `notice`, which fills faster when near and drains again |
| It searches places of interest in an order that is not the best one, and sometimes turns back | [1] | It combs dead ends and corners near where it lost the player |
| Patrols near a goal are rings that keep it off the goal itself | [2] | The lift is kept clear |
| It never cheats: no teleport and no knowledge, but for two cutscenes | [1] | No teleport at all |

Known only second hand: both articles report a talk by Andy Bray at nucl.ai in 2016. The talk itself was not found. Exact timings are not public.

### The end of Amnesia: The Bunker

| Finding | Source |
| --- | --- |
| The player blows open the way out, and falls deeper instead, into Roman ruins under the bunker | [3], [4] |
| A great cavern over an abyss, with a stone structure joined by bridges. Some are wood and break, some are stone and do not. Which ones changes in every game | [5], [6], [7] |
| The player sees the place first. The beast comes when he is about half way | [8], search summary |
| The way out is behind a low wall. Two crates must be moved and stacked to climb it, so he has to lead the beast far away first | [5], [6] |
| The beast walks round by the bridges, or jumps a gap and hangs from the edge for a moment | [6] |
| A toy or a flare on a bridge makes it stand still for a few seconds | [5], [6] |
| He wins by dropping it with a bridge, or by getting past it alive. If he falls, something older finds him below | [5] |
| Last picture: a crater with dead soldiers, and the enemy's lights coming nearer | [4], [5] |
| Players were divided: "strangely out of place", too easy with a shotgun, too abrupt | [9] to [11], search summaries |

Not found in ten searches: how the cavern is lit, whether the beast there avoids light, and anything said by Frictional on this ending. No source calls it a dream. The dream is Felipe's own wish.

From Frictional itself: the stalker "should not feel too random, but rather have a clear logic that the player can understand" [12]. Repeating a meeting wears its fear out [13]. HPL2's published `LuxEnemy_Grunt.cpp` goes from patrol to investigate, alert, hunt and search, and hands a sound over as a place and a loudness.

### What is reused

| Found | Language | Verdict |
| --- | --- | --- |
| `Stalker` in `tickora-play` | Rust | Used: its sight, steps and catching are the hunter's legs |
| HPL2's `LuxEnemy_Grunt` | C++ | Its states and its sound message are the model |
| [Micro-Macro-AI](https://github.com/Rhidian12/Micro-Macro-AI), a student version of Alien: Isolation's two minds | C++ | Read. No licence, tied to a course framework, two jobs only. Its queue of jobs is not needed: one order at a time is enough |
| Left 4 Dead's director: build up, peak, relax | Talk by Mike Booth | Its three stages are used |
| `bonsai-bt` | Rust | Not used: its tree keeps floating point time inside, and the rules are hashed in whole numbers |
| `big-brain` | Rust | Not used: it needs the Bevy engine |
| `ozz-animation-rs` | Rust | Not used: it only runs files made by ozz's C++ tools, and its page asks for nightly Rust. glTF already carries skeletons and clips, and the `gltf` crate reads them |
| HPL2's `cSubMeshEntity` and `cMeshEntity` | C++ | Ported idea: bones move the points on the processor, clips are mixed by weights that add up to one |

Our own director and tree are written because no candidate keeps to whole numbers, and because each is under 300 lines.

## What belongs where

| General, in the engine | The mine's |
| --- | --- |
| `tickora_play::tree`: a behaviour tree of plain data, read from the top every tick | - |
| `tickora_play::director`: menace, stages, areas, tricks | Its numbers, what counts as a milestone, the places to keep clear |
| `tickora_play::hunter`: senses, tree, what each leaf does | Its numbers and speeds |
| `tickora_render::skin`: skeleton, clips, mixing, points moved by bones | Which clip goes with which act, the reach for the timbers |
| Noise, light and grid, as today | The generator, lantern, crank, props, roofs, sounds, words |

A game gives numbers and gets a hunter. ADR 0012 wants the tree as text and as a graph; plain data is the first half of that, and the text form is its own later task.

## The Stooper, the hunter

**Purpose.** The one danger that is always there. It comes from the first minute underground until the lift.

**Where and when.** Anywhere in the mine but the surface. With the generator on it keeps to the dark galleries, as today. With it off, everywhere.

### What it senses

- **Sound.** Every noise the player makes, as today: steps, the lantern's hiss, winding, cans, the bell, the crank, props, falls. With the lamps on, only loud ones draw it.
- **Light on its skin.** It has no eyes. A lantern with its shutter open, or a ceiling lamp over the player, is felt up to 15 m ahead of it. With the shutter closed only a beam that falls on it is felt. In the dark it finds the player at 2.4 m. **Open 1.**
- **Noticing takes time.** A glimpse is not a hunt. Close by it is nearly at once, far away about half a second.
- **It does not know the rest.** Not the player's place, not his goal.

### How it thinks

The tree, first match wins:

1. The player is noticed and can be reached: **chase**.
2. It has just lost him: **go to where it lost him**.
3. It heard something: **answer**, and go there.
4. It has stayed near one place too long with nothing sensed: **leave**, at least eight tiles away.
5. The director calls it off: **withdraw** to a far dark place and rest there.
6. It has lost him and knows how: **comb** the dead ends and corners near that place, listening at each.
7. The director names an area and it has learned to: **lurk** on the way there, still and silent, for a limited time.
8. The director names an area: **sweep** it.
9. Otherwise: **prowl** as today, with stops to listen.

### What it learns

Only from what the player gets away with, never from his death. A new game starts from nothing.

| Trick | Opened by |
| --- | --- |
| Combs dead ends after losing him | Shaking it off once |
| Turns back: leaves, then comes to look once more | Shaking it off twice |
| Lurks beside the way | Calling the lift or turning the crank |

### How it moves

Seven clips on a skeleton of 54 bones, blended by weight in `tickora-render`'s `skin` module, the way HPL2 does it on the processor.

| Clip | When |
| --- | --- |
| Stand, listen | Still. Listening turns its ear to the rock and its knuckles tap the timber |
| Walk | One hand after the other on the roof beams, feet planted. It stays under the lowest beam, 193 cm |
| Low | Under a sagging or cracked roof it goes down on both hands |
| Hunt | One hand on the floor, one on the roof |
| Attack | From 270 cm, by how near it is |

The knocking is heard only while it looks for a player it has lost.

### What it never does

- It never moves but by walking, at the speeds it always has.
- An order from the director waits while it is chasing or answering.
- It never stays at one place for good. After a set time near one spot with nothing sensed, it must go at least eight tiles away.
- It never lurks or waits beside the lift.

### What the player can do

| Thing | Use against it |
| --- | --- |
| Lantern | Off hides him beyond 2.4 m. Open, it glows 8 m all round and shows him to the Stooper from any side. Closed, its beam lights 15 m ahead and is felt only by what it falls on |
| Generator | Its light keeps the Stooper in the dark galleries. Starting it is loud. Its hum hides nothing, but gathers the Stooper near it |
| Props | A prop knocked out drops the roof between them. The noise also calls it |
| Falling roofs | Close its way. The mine stays joined whatever falls, so nothing locks it in or him out |
| Crank | Brings the cage without fuel, and is heard far away |
| Standing still in the dark | It passes. After it has learned to comb, dead ends are no longer safe |
| Running | Outruns it, and is loud |

### Told apart

| By ear | By sight |
| --- | --- |
| Slow bare palms on timber, then a foot | Pale fingers over a beam before the head |
| Listening: breath stops, knuckles tick on the wood | Palms on the timbers, ear to the rock |
| Hunting: hard breath, timber complaining under its weight | Back flat, head up, long pulls along the roof |

## The first fright

Felipe's answer: the Hide surely startles the player once, soon after the first fuel can, and the Mare is heard and glimpsed in the same stretch. It must frighten and not cheat.

1. **What he does.** He has just lifted his first can and walks on with it, the lantern in the other hand. For four seconds nothing happens.
2. **The sign.** Ahead of him, out of his light, claws tap on wood, wet and close, again and again. In the beam a dark bundle shines on the roof. It never lets go before it could be heard for two seconds, so a runner outruns it and it waits for him farther on.
3. **The drop.** He walks under it. A quarter of a second later it is open in his face and screams there for half a second. His lantern goes out.
4. **How he gets rid of it.** It leaves by itself, flapping away down the gallery, and does him no harm. Who hears the claws, stops and holds his light on it for a second and a half drives it off without a scream. It tries again later, three times at most.
5. **The hooves.** Two and a half seconds after it lets go of his face, while he feels for the lamp, something heavy walks in the dark: four hooves, the third late, four to seven tiles off and going away.
6. **The glimpse.** The next time a crossing lies straight ahead, 12 to 18 m away, she walks across it from one side gallery into the other, about two seconds in his sight. She is a black shape: under a burning lamp by its light, elsewhere in a cold gleam that rises and dies with her, so long as his lantern burns. She does not look at him and never stops.
7. **If he follows,** the side gallery is empty. It always leads somewhere, so she can have gone on.
8. **Somebody else.** The place is chosen from where he goes, so it does not matter from which side he comes. With the lantern shut or out he has only the claws. If he turns round, it moves to the new way while he cannot see it. A Hide driven off counts as seen, not as the fright.
9. **The hunter.** It lets go only when the hunter is six tiles away or more and not hunting. For the 30 seconds from then the hunter goes away from him, neither sees nor hears, and starts no hunt. It still kills whoever walks into its arms.
10. **Once a game.** After the fright the Hide does not come again. Place, side and moment come from the seed and his way.

What The Bunker does: our notes say that its scares hang on what the player does, moving a crate, and not on places he walks over. The can is that deed here.

## The Hide, the bat

**Purpose.** A start, and a price. It never kills: its rules cannot end a run. Built: `hide.rs` (rules), `sim/hide.rs` (what it does to the mine), `creature/hide.rs` (drawing).

- **Where and when.** Not before the first can is taken; then it follows "The first fright" above. It hangs on the roof of a tile that no ceiling lamp reaches, never under a sagging or weak roof or in a dead end, 3 to 6 tiles ahead of him, out of his sight or in the dark. The order in which the places are tried comes from the seed.
- **Limits.** It startles once a game. Driven off with the light, it comes back after 20 seconds, three times at most. It lets go only with 6 tiles of walking or more between it and the Stooper, never during a hunt, and only when its claws could be heard for 2 seconds. **Open 2.**
- **What it senses.** A player within 1.5 m of it, and a lantern held on it.
- **What it does.** Lets go of the roof and is in his face in a quarter of a second, opens and screams there for about half a second, then flaps away along the gallery until he cannot see it. The Stooper does not answer the scream: for 30 seconds it goes away. The lantern goes out and must be lit again. **Open 3.**
- **What the player can do.** Stop within 6 m with the light on it for 1.5 seconds, the beam held on it or the open glow round it: it shrinks and crawls off without a scream. That uses up one of its three times. A beam that only passes over it while he walks does nothing. Or go another way; it moves there too.
- **By ear.** A wet drip that does not echo, then a small tapping of claws. **By sight.** A dark bundle with a wet shine under a beam.
- **Falls.** If the roof under its place falls, it crawls off. It does not scream, because the fall is louder. The first design had it scream.
- **Size.** 75 cm from claw to claw when open, a large bat's size. Felipe said "SMALL ENEMY LIKE A BAT", so the first design's half a gallery was dropped. The exact size is **Open 4.**

| Clip | When |
| --- | --- |
| Hang | Head down, wrapped in its own hem, breathing |
| Shrink | The lantern is on it: tighter, higher, shaking |
| Crawl | Leaving along the roof, under each lintel |
| Drop | From the bundle to open, 0.27 s in the game |
| Burst | Open in his face, mouth gaping |
| Fly | Flapping away |

## The Blind Mare, the end

**Purpose.** The last enemy. She is in the dream only. Before it she is heard once and seen for one glimpse, in "The first fright". **Open 5.**

- **What she senses.** Sound alone. Light means nothing to her, which turns round what the player has learned from the Stooper.
- **Mind.** The same `Hunter`, with no director as built, with sight at nought, better hearing, a faster chase and slow turns.
- **By ear.** Four split hooves, the third late, and a breath like a bellows. **By sight.** A long pale face low down and one white eye.

### The dream, step by step

1. **The lift.** The cage takes the player up, as at today's ending. The lantern swings. The bell rings by itself.
2. **It stops** between levels. The rope goes slack and the light goes out. When it is back, the cage stands open, and the sound of the winch goes on far above.
3. **The stable.** A row of stalls with halters and nobody in them. The gallery is as he knows it, but too long, and the floor holds a thin sheet of water that shows a roof higher than the real one. No generator, no hum: every step is heard.
4. **The chasm.** The gallery ends at a black drop with the sea moving in it. Pillars of rock stand in it, joined by gangways. Some rest on timber props, some are rock. Which ones changes with every game. Across it, high up, is a square of daylight.
5. **He sees the place first.** Nothing comes until he is half way. Then the hooves.
6. **She hunts by sound.** Each pillar has a shift bell on a cord. Rung, it brings her there. It works once.
7. **The gate.** The way to the daylight is shut and opens with a crank, twenty seconds of turning that can be left and taken up again, and that she hears.
8. **Winning, two ways.** Drop her: ring a bell across a propped gangway, wait till she is on it, knock the prop out. Or slip past: send her to the far side with the bells and finish the crank.
9. **Losing.** Caught by her, or fallen with a gangway. Either starts again at the stable, not in the mine, so a death costs a minute or two.
10. **The last picture.** **Open 6.** The cage stands at the surface in the early morning, its gate open, and the lamp room door open. His lantern hangs on its hook, lit. If she fell, there is silence. If she did not, there is a halter on the ground and wet hoof marks leading out of the cage.

### The dream as built

`crates/tickora-mine/src/dream.rs` is a set of rules of its own, with its own world and its own tiles of 150 cm. The mine keeps its tiles and its hashes: the dream is hashed only once it has begun, 180 ticks after the win. `"start": "dream"` begins in it.

- **The way there.** The picture fades for three seconds, then the cage of the dream. Its bell rings by itself at 1 s, it stops and goes dark at 4 s, the light is back at 7 s and it opens at 8 s.
- **The layout.** Up to twelve pillars in three lanes and four ranks. Bridges of rock join all of them, so no fall of a gangway ever cuts the player off. Five to eight more links are gangways on props. A layout is drawn again until the way over rock crosses at least six links, some gangway can drop her, and two bells can be reached from the crank without crossing her way.
- **Gangways.** A prop knocked out brings one down after 1 s. A run cracks it and it falls 1.5 s later. A walk is safe. Whoever stands on it falls.
- **Bells** work once. A bell always wakes her, even before the player is half way.
- **The gate** takes 1,200 ticks at the crank, in as many visits as he likes.
- **Death** starts again in the stable of the same layout. Restarting after a win starts the mine again.
- **The look.** The chasm is the mine's own gallery twelve times as large: the same timber sets, coal seams and roof, 36 m wide, with the sea on its floor and the bars of the gate thrown over the pillars by one light with shadows. The stable's water is a second, stretched gallery drawn upside down under the floor, since the renderer has no reflections.

### The Mare as built

`crates/tickora-mine/src/dream/mare.rs` holds her rules and `creature/mare.rs` her body. She is a `Hunter` with sight at nought, so a silent player beside her is not noticed, lit or not.

- **Asleep** until he is half way, or until a bell. While asleep she is not drawn and the stalls look empty. Then she comes up from behind to the ledge.
- **She hears** to 30 m, times how loud the sound is. A sound of his within 9 m makes her stand, scream for 45 ticks and gallop at the place it came from, not at him. Farther off she only walks there. Then she listens for 4 s.
- **Speeds** in cm a tick: 3 while she looks, 5.5 to a sound, 8 in a hunt. He walks 4 and runs 7.5. She catches at 1.4 m.
- **What he hears.** Four hooves with the third late, breath, a snort, the scream, and the gangway groaning under her, which is the sign to knock the prop out.
- **She has no director.** Between sounds she drifts towards the crank.
- **Falling.** On a gangway that comes down she goes with it, and does not come back.

1,000 seeds, 0 to 999, the same on Windows and Linux, `cargo test --release -p tickora-mine-mcp --test dream -- --nocapture`:

| Won | By dropping her | By slipping past | Caught | Fallen | Dead ends | Time of a win, shortest, median and longest |
| --- | --- | --- | --- | --- | --- | --- |
| 660 | 350 | 310 | 335 | 5 | 0 | 53, 72 and 340 s |

The bot hears her sounds only, within 36 m, 15 ticks late, and misplaces them by up to an eighth of their distance; it knocks up to 50 ticks late. It does know the map. Each seed tries one way first, and goes over to slipping past if the trap fails. `Place` still draws a layout again until both ways are open in it, but no test now plays both ways to a win on every layout, as the bot that knew where she was did.

### The endings as built

The way out of the dream is the end of the game. The picture goes black, and 110 ticks after the win the yard at dawn stands there, drawn by `look/ending.rs` with the mine's own surface: the cage in the shed with its gate open, the lamp room open, his lantern lit on its hook. It is seen alone for two seconds, then come a title and two lines, and nine seconds after the black the time, the cans and the choices.

- **She fell.** Nothing on the ground and no sound at all. "The morning is yours."
- **She did not.** A halter on the ground, hoof marks from the cage out of the picture, twelve of her steps going away and one snort. "She came up with you."

The words are in `words.rs`, in English and Spanish. The sounds are played by the rules, so they are hashed; everything before the win keeps its hash.

What it takes from The Bunker: falling deeper instead of getting out, the place seen before the beast, breakable and solid bridges that change, bait, two ways to win, an ending that does not explain. What it does better, going by the complaints: it uses only what the mine taught, there is no gun, and it says more at the end.

## What it costs

Budget at 1920x1080 on a GTX 1080: 33 ms a frame. That card is not here. The numbers are from an RTX 3060.

| Part | Triangles | Frame time |
| --- | --- | --- |
| Stooper, moved by bones | 5,960 | 3.5 ms at 2.5 m, 2.7 ms at 8 m. Posing it is 0.2 ms of that, on the processor |
| Hide | 2,416 | 0.8 to 1.0 ms while it is in view, with 0.08 ms to pose it |
| Mare | 5,918 | 4.7 ms at 4.5 m in the stable, 2.6 ms at 3 m on the ledge. The dream holds no other creature |
| Dream place | 23,121 in the heaviest view, with the Mare in it | 13.9 ms in the cage, 9.8 in the stable, 9.0 on the ledge and 5.6 at the gate, against 13.3 in a gallery of the mine. With her in view: 14.5 in the stable, 11.6 on the ledge |

Measured with `creature_cost` on an RTX 3060 (DirectX 12), 300 frames of each, median: 6.8 ms without it and 10.3 ms with it walking at 2.5 m, 5.8 ms and 8.5 ms at 8 m. Other builds were using more than half of the processor meanwhile, so the real numbers are a little lower. The GTX 1080 itself has not been measured.

The Hide, `creature_cost hide 300` on the same card with no other build running, median: 4.96 ms without it and 5.75 ms with it flapping in the face, 4.87 and 5.68 ms at 2.5 m; hanging still 5.94 and 5.79 ms.

The dream, `creature_cost dream 600` on the same card, median, each view drawn in turn with the mine's gallery. Other builds were running, so compare the numbers with each other only.

Mind: one hunter and one director should stay under 0.1 ms a tick.

## Build steps

| Step | What | Done when |
| --- | --- | --- |
| 1 | Bots measure meetings, time hunted and the longest quiet stretch | 1,000 seeds of each bot are saved for the old monster |
| 2 | Tree, director and hunter in `tickora-play` | Tests: same seed same hash; the hunter gets no player place; no trick from a death; it leaves every spot in the set time |
| 3 | The Stooper in the mine's rules | Human-like bot wins 40 to 70% of 1,000 seeds; no dead end; scenarios and hashes written again |
| 4 | Skeleton and clips in `tickora-render`, the Stooper's walk, listening and attack | Pictures at 2, 5 and 10 m and twelve frames of the walk; mesh gate; frame time |
| 5 | Its own sounds | Levels measured with Keel; a person still has to listen |
| 6 | The Hide. Done | It never kills, never comes in a hunt, at most three times; human-like bot still at 40 to 70% |
| 7 | The dream's place and its rules, without the Mare. Done | A bot can walk it; every random layout can be won in both ways |
| 8 | The Mare in the dream. Built; the Linux pictures and tests are listed in `notes/creatures.md` | A bot wins 40 to 70% of tries, by each way at least once in ten wins |
| 9 | Both endings, words in English and Spanish. Built, not played by a person | Played by hand from start to finish |

## Open choices

| | Question | Options | Taken meanwhile |
| --- | --- | --- | --- |
| 1 | The Stooper has no eyes, but the lantern must matter. How does it find light? | Feels it on its skin; hears the lantern only, so light is harmless; give it eyes | Feels it. The lantern stays a risk and the look stays as chosen |
| 2 | How often does the Hide come? | At most 3 times a game; once; no limit | 3. A startle wears out |
| 3 | What does the Hide cost the player? | Noise and the lantern out; noise only; nothing but the fright | Noise and the lantern out |
| 4 | How big is the Hide? Felipe: "small", "like a bat" | 75 cm open, a large bat; 40 cm, a common bat; 100 cm | 75 cm. Small, and it still fills the view when it opens in the face |
| 5 | Is the Mare met before the dream? | Only heard; seen once, far off; hunts in the mine too | Only heard, so that the dream is hers |
| 6 | Last picture | The lantern on its hook at dawn; the cage opens back in the mine; he wakes in the lamp room | The lantern on its hook |
| 7 | Does dying in the dream send him back to the stable or to the mine? | The stable; the mine | The stable |

## Sources

1. The Perfect Organism: <https://www.gamedeveloper.com/design/the-perfect-organism-the-ai-of-alien-isolation>
2. Revisiting the AI of Alien: Isolation: <https://www.gamedeveloper.com/design/revisiting-the-ai-of-alien-isolation>
3. Gamepressure, walkthrough: <https://www.gamepressure.com/amnesia-the-bunker/walkthrough/z710ca2>
4. Wikipedia: <https://en.wikipedia.org/wiki/Amnesia:_The_Bunker>
5. PCGamesN, the ending explained: <https://www.pcgamesn.com/amnesia-the-bunker/ending-explained>
6. Common Sense Gamer, all endings: <https://commonsensegamer.com/amnesia-the-bunker-all-endings-guide/>
7. Prima Games: <https://primagames.com/?p=132583>, search summary
8. Found by search among guides to the endings, page refused reading
9. GameSkinny: <https://gameskinny.com/reviews/amnesia-the-bunker-review-a-dark-descent>, search summary
10. TV Tropes: <https://tvtropes.org/pmwiki/pmwiki.php/YMMV/AmnesiaTheBunker>, search summary
11. Steam discussions: <https://steamcommunity.com/app/1944430/discussions/0/3802777845429655986/>, search summary
12. GamingBolt's interview: <https://gamingbolt.com/amnesia-the-bunker-interview-semi-open-world-structure-stalker-and-more>
13. Thomas Grip: <https://www.gamedeveloper.com/game-platforms/road-to-the-igf-thomas-grip-of-frictional-games-talks-i-amnesia-i->
