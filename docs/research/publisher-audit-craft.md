# Craft audit of the two demos

Chair: technical and art lead, doing due diligence for a publisher before signing. Nothing in the repositories was changed. The pictures named below are beside this file.

| Demo | Verdict | In one line |
| --- | --- | --- |
| 1. El Chiflon del Diablo | Sign with changes | One idea good enough to sell a game, and today the best way to play is not to use it. |
| 2. The Relief | Sign with changes | Better written and more varied, but it has one threat in the whole game and very little to do. |

**Sounder base for a full game: the mine.** Reasons at the end.

## How I played, and what that is worth

- I played with my own small driver around the real game window class: look at a picture, choose keys and mouse, look again. No window was opened and no sound was played. No bot played any part of it.
- The Relief: two full playthroughs to both endings, 78,269 frames, seed 4711, in Spanish and English.
- The mine: 103,980 frames (about 28 minutes of game time), seed 4711. Six shifts: up from level 2, up from the last gallery, and the rope twice (the second time by accident), plus two shifts lost to the main menu.
- From level 2 of the mine onward I was lost for about 70 seconds of game time. After that I used a map: a small script that rebuilds the level layouts from the source. **So I cannot say how a stranger finds the way in levels 2 to 4, only that I failed to before I had the map.** A second script turned the route into walking and turning keys; I chose the route, speed, lamp and flame.
- Nobody has heard either game with ears. The sound findings are measurements of rendered files.

## 1. El Chiflon del Diablo

### Play diary

| Tick | What happened |
| --- | --- |
| 0 to 1,700 | Lamp room. Stood still for 1,000 ticks: no goal, no prompt. Took lamp 48, read the book, rode down. |
| 2,700 | Level 1. Raised the lamp in an empty gallery and rows of seated dead men appeared. Best moment of either demo. |
| 3,599 | Ignored "The gauze is red". The gas caught. Fair. |
| 5,400 | Retry. Walked in yellow light, turned round, saw an empty gallery, and was taken by something not on screen. |
| 7,200 | Retry. Saw him in blue, lowered the lamp, he vanished from the picture, raised it, he was two metres nearer. |
| 7,300 | Pressed F with him about two metres away and stepped back. He gave up. |
| 12,400 | Level 2. Took the wrong branch at the landing and circled identical rooms for over 4,000 ticks. No men, no monster, no sign. |
| 19,500 | Went up from level 2 with no tokens. Was asked to "hang up the tokens". Ending: "0 men are back on their hooks". |
| 29,500 | Next shift, one token taken, then met him face to face in the pit pony level and died. Pressed a movement key on the death screen, which moved the choice to Main menu. The shift was gone. |
| 30,526 to 40,369 | New shift, holding Shift the whole way: lamp room to last gallery in 164 seconds, never meeting him, never raising the lamp by hand. |
| 42,400 | Last gallery, the rope, he goes up, his token 47 is hung. Superb. |
| 53,800 to 82,000 | Running again on other maps: caught six times. Running is a gamble, not a sure win. |
| 88,300 to 95,300 | Creeping with the flame down: levels 2, 3 and 4 each passed at the first try. |
| 99,500 | Into the cage instead. He rings, you go up. |

Tried to break: pause and language during the ride and with a page open, E and Space out of order, walking during rides, corners of the cage, ringing too fast, standing in the middle of the gallery in the dark (he takes you, as the rule says), waiting 40 seconds in the cage. No crash, no dead end.

### Findings, worst first

1. **The best way to play is to ignore the game.** Flame down and walking, I passed levels 2, 3 and 4 at the first try, including the map that had caught me four times in a row at a run. He sees you at 1,400 cm lit and 125 cm dark (`tuning.rs`, `sight_lit_cm`, `sight_dark_cm`), and walking dark costs nothing. Reproduce: press F in the cage, never raise the lamp, walk. The same run gives both endings with zero men. *Fix:* the dark has to cost something (the flame dies if left low, or he hunts by sound in the dark) and the cage should ask for something from the level, a number of tokens or the way shown by the men.
2. **It cannot be handed to anyone as it is.** `play/1 - El Chiflon del Diablo` holds only the program and the pitch page. `assets.rs:141` looks beside the program, then in the source folder of the PC that built it, and then stops with an error. It runs here only because that folder exists. Settings and sessions are also written to `work/pitch-mine/` in whatever folder you start from (`settings.rs:7`, `game.rs:139`), and the credits point to a file that is not shipped. *Fix:* package it as The Relief is, and test on a clean PC.
3. **The first death reads as a bug.** In yellow light he is not drawn at all (`mine-him-yellow.png`, `mine-him-near.png`: same place, 90 ticks apart). At tick 5,424 I was taken while looking down an empty gallery. The rule is good; the lesson is missing. *Fix:* one safe, forced meeting on level 1 (yellow, blue, yellow, blue) and a clear footstep or breath with a direction before he can touch you.
4. **Levels 2 to 4 look the same.** Same posts, same rock, same brown. Over 4,000 ticks in level 2 with nothing happening. The one landmark, the pit pony hall with its shaft of light, shows how good a room can be. *Fix:* two or three more rooms of that quality, and a sign at each branch that can be read in yellow light.
5. **Blue light fails beside the men it should show.** In the hall on level 2 (position 1223, 1078, tick 27,492) I held the lamp up in thick gas, three men a few steps away: the flame stayed yellow and nobody appeared (`mine-no-blue-beside-men.png`). One step away it burns blue. Cause: `layout.rs:28` and `:129` cap the gas unless two men sit ahead *toward the cage*. To the player the main tool simply does not work. *Fix:* count men in any direction.
6. **No save, and the death screen is a trap.** Movement keys move the choice on it, and "Main menu" throws the shift away with no question. I lost two shifts this way. There is no Continue. *Fix:* ignore input for a second, ask before leaving, save at each cage.
7. **The dead are one doll.** 24 to 34 men per level with the same face, cap, jumper and age; a man whose line says he was fifteen has the same body. Close up: flat black holes for eyes and mouth, needle fingers, clothes like rubber (`mine-men-turned.png`, `mine-men-close.png`). The game asks you to care about each name. *Fix:* six heads, three builds, a boy, two jackets.
8. **Taking a token has no weight.** The man vanishes in one frame. No hand reaches, no token is seen, and the prompt needs you nearer than it looks (150 cm; `mine-man-no-prompt.png` shows no prompt with him filling the corner). *Fix:* a hand, a token, a beat.
9. **Rock surfaces break up.** Triangles of different shading all over the hall walls (`mine-hall-triangles.png`), smeared rock at arm's length (`mine-wall-close.png`), stretched strips behind the posts, seams in the shaft (`mine-shaft-seams.png`). The camera also passes between the cage bars in the corners.
10. **The monster's body.** Three swapped poses and a smooth glide (`mine-gait.png`), no idle movement when he stops. His head turns with no limit and can face fully backwards (`mine-head-backwards.png`; `look.rs:825`): frightening, so either stage it or limit it. At the rope his head goes into the bell (`mine-bell-clip.png`). In the cage his lantern hangs beside his shoulder, in no hand (`mine-lantern-in-air.png`).
11. **The horse.** Wonderful from five metres. Close up the muzzle is cut flat and the eyes stand outside the skull (`mine-horse-sides.png`).
12. **Dead hint.** "Running chokes the flame" (`words.rs:352`) needs `blown > 0`, but the counter is set back to 0 when the flame drops (`flame.rs:76`). I ran for thousands of ticks and never saw it.
13. **Smaller.** With no tokens you are still told to hang them up, and wait for it (`mine-zero-men.png`). After the rope ending the screen says 0 men though his token is on the board. The shaft of light looks like a lampshade from far away (`mine-light-cone.png`). The bell marks sit under the subtitle. The book looks like a laptop and the arm ends in a stump when you look down (`mine-book-and-arm.png`). Coats are flat (`mine-coats.png`). By reading only, not seen in play: 46 names can repeat among the men (`mine.rs:259`, `:730`). No run toggle, no key changes, no field of view, no subtitle size.

### Sound (measured, not heard)

About 29 minutes in three stretches: peaks between -0.8 and -1.8 dB, average level about -24 dB, no clipped samples, no silences. Twenty-second averages move from -40 to -20 dB, so quiet and loud parts really differ. Watch the gauze: around tick 3,130 to 3,460 it is a run of ticks about 0.2 s apart, peaking near -3.5 dB over a bed near -30 dB. It may be painful on headphones. Somebody has to listen.

### What is truly well made

The lamp idea and its picture. His embers in the dark (`mine-hiding.png`). The death, where you sit down among them (`mine-death.png`). The pit pony hall. The men who point the way (`mine-men-point.png`). The last gallery, where he walks ahead of you and the men turn to watch (`mine-last-gallery.png`), and the rope. The short lines about each man, in both languages. The hiding rule is honest: when I broke it, I lost.

## 2. The Relief

### Play diary

| Night | What happened |
| --- | --- |
| 1 | Chores in any order, with spoken reasons when the order is wrong. Footsteps above, a shutter. |
| 2 | A man climbs behind you. He blinks out in plain view as you get near. |
| 3 | The kitchen mirrored under water, a giant eye passes the window. The strongest scene here. |
| 4 | The stair does not end. Look down the well and see copies of yourself, one of them wrong. Kept the light on: taken. Hid as told: he passes. |
| 5 | Dawn, and your earlier self at work. Sign the log, or put out the lamp. |

First run about 9.5 minutes, ending "Signed" (tick 34,087). Second run ended "Left" (tick 77,349), with night 1 restarted, chores skipped, the light kept on, and the language changed half way. No crash and no dead end.

### Findings, worst first

1. **One threat in the whole game, and it is toothless.** Only night 4 can hurt you. Being taken costs one turn of stair, and he becomes merciful after two (`tuning.rs:49`). The screen prints the answer before you have seen him (`relief-hint-solves.png`), and the stair is brightly lit at the moment of most danger (`relief-threat-too-bright.png`). *Fix:* a price on nights 2, 3 and 5 too, and let the rules card be the only help.
2. **The game tells you to do what got you killed.** Taken for keeping the light on, the first prompt afterwards is "F light the lantern", and he comes again (tick 59,434, `relief-bad-advice.png`; `relief.rs:311`, `wants_a_light` is true whenever he is not on the stair). *Fix:* ask for a light only after he has passed.
3. **Your hand goes into the wall you are told to hug.** The hand and lantern sink in and leave a floating fingertip and a scrap of sleeve (tick 68,122, `relief-hand-in-wall.png`). *Fix:* draw the hand on its own layer or pull it back near walls.
4. **Text that is wrong.** "One landing down" is two (`words.rs:72` against `tuning.rs:51`; I walked it), said by a man holding a lit lantern (`relief-no-matches-lit-lantern.png`). The card on the wall has three rules, always in Spanish; the page has four in another order (`relief-card-wall.png`, `relief-card-read.png`). "The pen is on the page": there is no pen (`relief-no-pen.png`).
5. **After an ending, "Continue" goes back to night 1.** Seeing the second ending means replaying everything. *Fix:* offer the last night again.
6. **Prompts ignore where you look.** "Fill the lamp" shows while you face the sea (`relief-prompt-facing-sea.png`), and nothing shows at 200 cm or more while you face it (`relief.rs:374`, `relief-lamp-no-prompt.png`). I pressed E three times out of reach and got no answer.
7. **Set pieces show their seams.** The follower blinks out while you watch (`relief-climber.png`, `relief-climber-gone.png`; `relief.rs:1097`). Your arm is drawn through the passing man's face (`relief-arm-through-him.png`). Water light falls in big square blocks beside the card (`relief-blocky-light.png`). The camera is taken from you in every big scene.
8. **Hands do nothing.** Filling, winding, lighting, taking the key: no hand, no object. Legs are one rigid piece each (`figure.rs`).
9. **Sound without direction.** The man who passes, the latch, the rail and the door below have no place in the room (`sounds.rs:15` to `:42`, `EVERYWHERE`), so "somebody is trying the door" cannot be located.
10. **Finish.** Oval moon, lamp beam ending in a blunt blob, a step in the wall paint at a landing, a strut ending in mid-air, painted numbers made of visible pixels, flat coats, a ship cut by the haze (pictures `relief-*`). The end count adds looks over the rail that the game forced on you.

### Sound (measured, not heard)

Run 1: 568 s, peak -7.5 dB, average -32.5 dB. Run 2: 721 s, peak -5.0 dB, average -31.8 dB. No clipping, no silences. Twenty-second averages stay between -37 and -27 dB in run 1: very even, so scares may not land. Page, key and pour are probably too quiet.

### What is truly well made

The log that answers what you did. Night 3 as a whole. The well of selves (`relief-well.png`). The face (`relief-face.png`). Dawn and both endings. Out-of-order actions blocked with a reason in words. It ships as a proper package and restarts by night.

## Speed

Shipped programs, `--headless --measure`, RTX 3060, dx12. **17 to 19 compiler processes were running**, so these are pessimistic, and this is not a GTX 1080.

| | Size | Median | p95 | p99 | Worst | Load |
| --- | --- | --- | --- | --- | --- | --- |
| Mine | 1280x720 | 16.6 ms | 60.5 | 89.4 | 153.4 | 4.5 s |
| Mine | 1920x1080 | 20.5 ms | 41.4 | 49.9 | 111.4 | 4.5 s |
| The Relief | 1280x720 | 24.1 ms | 59.8 | 88.9 | 115.4 | 7.1 s |
| The Relief | 1920x1080 | 8.7 ms | 50.9 | 84.9 | 107.3 | 7.2 s |

The two sizes were measured under different load; do not compare them with each other. Both stutter in the same way: single frames spend 20 to 65 ms on geometry, and one frame can upload 14 MB (mine) or 33 MB (The Relief). That is a loading problem in the engine, not a slow picture, and it should be measured again on a quiet PC. The goal of 30 frames a second on a GTX 1080 is **not proven**.

## Code

Both are clean, deterministic and readable, about 15,000 lines together, with tests. In each, two files carry most of the game at about 1,400 lines apiece (`mine.rs`, `look.rs`, `relief.rs`, `look.rs`); split them before growing. I read all of The Relief except `look.rs`, `screens.rs`, `shapes.rs` and `pilot.rs`, and all of the mine except its bot, its dressing and parts of the layout, sound and data files.

## Which one to grow: the mine

- Its idea is a tool with a cost, a danger and a reward in one button. It can carry many levels. The Relief is a chain of scenes, each built once, so every extra hour has to be written and staged by hand.
- It already has a hunter that can beat you, levels that change, and retries. The Relief would need all three.
- It has the pictures that sell: the empty gallery that fills with men, and the last gallery.
- Its worst fault (the dark is free) is a rule to change, not a game to rebuild.
- What to take from The Relief: the writing that reacts to you, scenes as strong as night 3 between the levels, the packaging, and restarting from a chapter.
- Risk: if finding 1 is not solved, the mine is a corridor walk with a great trailer. Prove it with strangers on levels 1 and 2 before building more.

## Not checked, and mistakes of mine

- Not heard with ears. Not run on a GTX 1080, nor on a quiet or clean PC. No real mouse or window, so the feel of the mouse is not judged.
- Endless shift opened only at its first room. No level deeper than 4 played. Only one random seed. Only one or two tokens taken in a run, so the board with many men was not seen.
- A port I first tried belonged to the other auditor's session. One line of mine ("wait 60", one picture) may have moved their game forward 60 frames.
- An early measurement probably overwrote one existing log (`l.txt`) in the shared scratch folder.
- The PC could not build at the end: drive D:, where the C++ linker lives, was not mounted.
