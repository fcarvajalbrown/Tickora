# How other games made a hunter think

The reading behind `story/design/hunter-mind.md`.

How each line is marked:

| Mark | Meaning |
| --- | --- |
| SAID | A maker's own words, in an interview or talk |
| READ | Read by an author in the game's data with modding tools, or read by us in public source code |
| TOLD | Reported by an article from a maker's talk that we could not read ourselves |
| SEEN | Inferred by players or authors from play |

## Alien: Isolation

| Finding | Mark | Source |
| --- | --- | --- |
| "I think that really this just wouldn't work if it's scripted" (Jude Bond). The alien "ultimately utilises its senses and does what it wants when it's hunting", and designers "tweak the amount it hunts and the amount that the player sees it" in "different flavours" for each level (Gary Napper) | SAID | [3] |
| "It was listening for the player, it was looking for the player, and responding accordingly." Seeing the player was not at once a kill. "Every action has to have a risk or a cost associated with it." "We never really wanted anyone to feel 100 per cent safe." The first build with a working alien "felt really flat" until light and sound were in (Alistair Hope) | SAID | [4] |
| The alien never cheats, jumps from place to place only twice, for cutscenes, and no behaviour is ever unlocked because the player died (Andy Bray) | SAID, through [1] | [1] |
| A director always knows the player's place and sends the alien to his general area, never to him. A menace gauge rises when the alien is near, seen, or close and able to reach him; at its top the alien is sent away into the vents | TOLD | [1], [2] |
| In the vents it is not drawn, moves in straight lines above the level, and its sounds are played from where it is | TOLD | [2] |
| Four cones of sight, each with its own fill rate; a reading builds while the player stays in one and fades after. A torch is noticed almost at once. Light levels seem not to matter to the alien | TOLD and READ | [2] |
| Three loudnesses of movement, each with a reach. Loud sounds give the exact place and can pull it out of the vents | TOLD | [2] |
| A search visits points in an order that is not the best one, so it turns back. A search area is a circle or a ring, and the ring shrinks with each pass. Goals get a ring so it never stands on them | TOLD | [1], [2] |
| Searching lockers and crawling vents open after the player has escaped it several times. It keeps a count of flamethrower hits and answers differently later | TOLD | [2] |
| Tuning data: time to the top of menace, cooldowns, how long it stays out, at least 12 sets of settings by place and phase. Harder means less time in the vents and a smaller area round the player | READ | [2] |
| Levels are loops with almost no dead ends | SAID (James Green) | [5] |
| That it learns is what "many players felt" | SEEN | [5] |

Exact numbers are not public.

## Frictional: SOMA and The Bunker

| Finding | Mark | Source |
| --- | --- | --- |
| "If it's too random, monster interactions will be a haze that the player can't make sense of." Too mechanical gives "a very uninteresting, systemic feel". The aim is "the richest possible mental models of a monster in a player's mind" (Thomas Grip) | SAID | [6] |
| Players of SOMA either ran at monsters or ignored them, so enemies were made clearly docile or clearly aggressive. Hiding was "getting boring" for old players: "The player needs agency in how the encounters play out" (Grip) | SAID | [6] |
| The stalker "should not feel too random, but rather have a clear logic that the player can understand": "it prefers darkness over light and can hear the player." Some "uncertainty, variation, or escalation is necessary to prevent the stalker from becoming too predictable" (Fredrik Olsson) | SAID | [7] |
| "Can you just hide under a table for a while? Is that still the solution?" "I can't sit there for too long. The monster is here walking around." (Olsson) | SAID | [8] |
| Testers said the generator made no difference. "The moment we said, 'Let's try and put him in the holes more' ... that just ramped up the horror." The holes are "also a camouflage" (Olsson) | SAID | [8] |
| Lamps flicker round it so the player can tell it is close, and the flicker hides it. Olsson compares this to the tracker of Alien: Isolation | SAID | [8] |
| "Firing the gun at the Stalker once will [make him] come back and take two bullets next time." Bullets are "a tool", never a kill (Olsson) | SAID | [8] |
| "You need to tie it into the players' actions more instead of adding trigger points on the floor." (Olsson) | SAID | [8] |
| It waits at the opening nearest a sound; a heavy thing blocks an opening; a shot or fire drives it off for a while | SEEN | `docs/research/bunker-study.md` |
| On a change of map, The Bunker's hunter is told where the player is | READ | `docs/design/levels.md` on `overnight/levels` |

The Bunker's own files are being studied by another agent. The plan uses none of them beyond what `levels.md` already holds.

## Amnesia: The Dark Descent, the public source

Read in `LuxEnemy_Grunt.cpp` [9].

| Finding | What it means here |
| --- | --- |
| States: idle, wait, patrol, investigate, alert, search, hunt, hunt wander, hunt pause, break door, two attacks, hurt | Our acts cover the same ground |
| A sound is acted on only above the enemy's `HearVolume`, and while it walks to one, only a louder one takes its place | Taken |
| Between noticing and hunting stands **alert**: it walks to the last known place faster, with four times its field of view | Our rearing, and the knock |
| A hunt that has lost sight waits 1.5 s before it turns into a search | Our trail: it first runs to the last place it sensed him |
| **Its search picks points 4 to 12 m from where the player really is**, for a set time | Not taken. This is the cheat that makes hiding a wait: it circles the player whatever he does |
| Stuck at a door in any state: break it. A hit makes it flinch, and half the time it strikes back at once | Doors as below; the hatchet |
| A hunt asks other enemies within half its activation distance for help | Not taken: our creatures ignore each other |

## Pacing and search, from other games

| Finding | Mark | Source |
| --- | --- | --- |
| Left 4 Dead: build up until intensity crosses a peak, hold it 3 to 5 s, fade until it has decayed, then relax for 30 to 45 s. Intensity does not decay while the player is attacked. "Long periods of inactivity are boring", constant action "is fatiguing" | SAID (Michael Booth's slides) | [10] |
| A map of how likely the target is in each cell: it spreads to neighbours each step, cells the searcher can see are set to nought, the rest is scaled up again. A creature with it looks where a lost thing most likely went | SAID (paper by Isla and Blumberg) | [11] |

## What is already written

| Found | Language | Verdict |
| --- | --- | --- |
| `Director`, `Hunter`, `tree` in `tickora-play` | Rust | Kept and grown. They already keep to whole numbers and hash |
| HPL2 `LuxEnemy_Grunt` | C++ | Its states and its rule for sounds are ported as ideas. Its search is not |
| Isla and Blumberg's occupancy map | Paper | Ported, in whole numbers, on a small window of the level |
| Left 4 Dead's four phases | Slides | Ported into the director |
| Micro-Macro-AI, `bonsai-bt`, `big-brain` | C++, Rust | Judged in `creatures.md`: not used |
| A student stealth project with an occupancy map in Unreal, a 2D game after Alien: Isolation (`diresys`) | Unreal, unknown | Found by search, code not read. Neither keeps to whole numbers |

No library was found that gives a director, a search by likelihood and exact replay together. Each part is under 300 lines, so they are written here.

## Sources

1. The Perfect Organism, Tommy Thompson: <https://www.gamedeveloper.com/design/the-perfect-organism-the-ai-of-alien-isolation>
2. Revisiting the AI of Alien: Isolation, Tommy Thompson: <https://www.gamedeveloper.com/design/revisiting-the-ai-of-alien-isolation>
3. PCGamesN, interview with Gary Napper and Jude Bond: <https://www.pcgamesn.com/interview-creative-assembly-alien-isolations-terrifying-alien-ai>
4. MCV, "A tiger in the office", Alistair Hope: <https://www.mcvuk.com/a-tiger-in-the-office-how-alien-isolations-xenomorph-took-shape/>
5. Game Informer, retrospective with the team: <https://gameinformer.com/retrospective/2025/06/24/how-creative-assembly-built-its-perfectly-evolved-ai-xenomorph>
6. Game Developer, Thomas Grip on SOMA's monsters: <https://www.gamedeveloper.com/design/the-tricky-design-problem-of-i-soma-i-s-memorable-monsters>
7. GamingBolt, interview with Fredrik Olsson: <https://gamingbolt.com/amnesia-the-bunker-interview-semi-open-world-structure-stalker-and-more>
8. SUPERJUMP, The Making of Amnesia: The Bunker, Fredrik Olsson: <https://superjumpmagazine.com/the-making-of-amnesia-the-bunker>
9. Frictional Games, `LuxEnemy_Grunt.cpp`: <https://github.com/FrictionalGames/AmnesiaTheDarkDescent/blob/master/amnesia/src/game/LuxEnemy_Grunt.cpp>
10. Michael Booth, The AI Systems of Left 4 Dead, slides: <https://cdn.fastly.steamstatic.com/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf>
11. Damian Isla and Bruce Blumberg, Object Persistence for Synthetic Creatures: <https://characters.media.mit.edu/Papers/objectPersistence.pdf>

Searched and not read: Alistair Hope's talk "Building Fear in Alien: Isolation" (the recording needs a membership), Andy Bray's talk of 2016 (not found), TechRadar's article on the alien (the page came back empty), Kotaku's interview with Grip and Olsson and a Steam guide on The Bunker's creature (both refused). Read through a summariser, not word by word: sources 1 to 9. Read as text: 10 and 11.
