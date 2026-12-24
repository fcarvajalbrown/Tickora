# Greenlight audit: El Chiflón del Diablo and The Relief

Chair: the greenlight producer. The question is whether a stranger buys it, understands it in five minutes, finishes it, gets frightened and tells a friend, at 5 USD or more.

**Verdicts**

| Demo | Verdict | In one line |
| --- | --- | --- |
| El Chiflón del Diablo | Sign with changes, second in line | The best opening idea and the best last gallery, with a dull maze between them |
| The Relief | Sign with changes | The money goes here: the ghost that follows you is your own previous night |

## How this was played, and what that means

- Both games were played by hand from the first screen, before reading any source or design note. I looked at a picture, decided, sent keys and mouse, and looked again. No bot run is reported as play.
- The programs I played with draw off screen and use each game's own menu, key handling and text. No window was opened. My Relief run was then loaded into the shipped `pitch-lighthouse-mcp.exe` and replayed to the same result (37,002 ticks, `matches_recorded: true`), so it is the same game Felipe has. My first mine death also replayed to its recorded result in a tool server built from the same source.
- Time is in ticks, 60 to a second. My thinking time between looks does not run the clock, so a real player is slower and more nervous than I was. Difficulty here is therefore a lower bound.
- To see the other endings I put the game back to a point I had already reached, by replaying my own keys, and played on by hand from there. In the mine I also did this once to recover a run that the death menu threw away (finding 3).
- Seed 1 only. Mine: first run in Spanish, later parts in English. Relief: played in English, the Spanish read as text.
- **Nobody heard either game with ears.** Sound was rendered to files and measured.
- No frame times were measured.

Pictures are in `greenlight/`. My runs are `greenlight/relief-my-run.tkil` and `greenlight/mine-death-1.tkil`.

---

# 1. El Chiflón del Diablo

## Verdict: sign with changes, second in line

The first minute and the last two minutes are good enough to sell a game. The middle is a generated maze where I walked past the same pit props for minutes, died five times, and learned the most important rule after it had already killed me.

## Play diary, short

| Tick | What I saw, thought, did |
| --- | --- |
| 2 to 836 | Lamp room. "24 de agosto. Lota. Esta noche no baja nadie." A board of 48 hooks and a shift book. Superb writing. The book says the cage only moves if somebody rings from below. I noted that as my job. It never is, until the end |
| 2538 to 2648 | "El aire tira de la llama." I raise the lamp, the flame turns blue, and the empty gallery is full of seated men. This is the trailer (`mine-full-p110.png`) |
| about 3152 | Dead. A black man I had not seen walked into me. I did not know he existed or what I did wrong |
| 4544 | Only now: "Con la llama azul se queda quieto. Con la amarilla, viene." |
| 5325 | Dead by firedamp. Fair: the book had warned me |
| 5567 | Enter on a fully visible death menu does nothing. It is ignored for 5.5 seconds |
| 8350, 10183, 10222 | I try to ring the bell rope, as the book insists. No prompt, no answer. I walk through the rope |
| 8502 | Third death |
| 11032 | Level 2. The dead point toward the cage. Brilliant idea (`mine-p298.png` shows him behind me). Still about 40 seconds of dead ends |
| 15893 | Cage found. The prompt and the token line print on top of each other (`mine-p309.png`) |
| 16455 | Level 3, burnt silhouettes on the wall. Excellent place (`mine-p316.png`). He never came |
| 19751 | Level 4. "Ya no miran la salida. Te miran a ti." I turn the lamp down against the wall and he walks past me. Best tension in the game (`mine-p396.png`) |
| 23800 | Fourth death. I was still holding W. W moved the menu to "Menú principal" and Enter threw the run away (`mine-p403.png`) |
| about 27600 | Fifth death, in the dark flooded room, with no warning that I saw (`mine-p442.png`) |
| about 31764 | Level 4 cage, after about two minutes of near-identical galleries |
| 32034 to 34434 | The last gallery. All of them seated, him walking ahead of me to the bell. "Entra a la jaula, o toma la cuerda." Outstanding (`mine-p499.png`) |

**Endings reached by hand: all three.** The rope (I ring for him and stay), the cage from the bottom, and going up early from level 2. The endless shift was opened and left after its first screen: it starts with the same intro and nothing tells the player it is another mode.

## Findings, by how much they hurt

**1. The first death teaches nothing (tick 3152).** The rule that keeps you alive appears at tick 4544, after you die. The code explains why: the hint only shows while he is already held still by a blue flame on levels 1 and 2 (`words.rs`, `hint`), so a player who lowers the lamp, as the book told him to, never sees it. He starts hunting after 150 ticks of blue light (`WAKES_AFTER_BLUE_TICKS`). His steps are audible for about 4 seconds before the death in the rendered sound, but there is no caption and no first look at him.
*Fix:* a staged first meeting. He stands still in the blue at the end of the straight gallery, the line appears, the flame goes yellow for one second, he is closer. Then he is let loose.

**2. The levels are a maze of one corridor.** Same props, same beams, same rock, same men. Levels 2 and 4 are mostly dead ends, about 40 seconds and about 2 minutes of them in my run. The special rooms are the only places I remember. This is where a player refunds.
*Fix:* ship hand-made levels, or generate only the order of hand-made rooms. Each side branch must hold something: a man, an object, a scare or a shortcut.

**3. The death menu can throw away the run.** Holding W to run from him moves the cursor down to "Main menu" (`game.rs`, `menu_key` treats Forward and Back as Up and Down). There is no confirmation, and the mine has no saved run at all: only settings go to disk. It happened to me twice; once it cost the run.
*Fix:* ignore movement keys on that screen until they are released, save on reaching each level, add "Continue".

**4. The monster stops being frightening when you see him.** Close up he is a mannequin with a flat black oval for a mouth and red dots for eyes, and he is most visible in the finale, the scene that has to carry the game (`mine-full-p504.png`). The dead have the same oval mouth and two faces side by side are clones (`mine-full-p375.png`). The same lunge plays at every death.
*Fix:* a sculpted head with a real mouth cavity, or never light the face. At least four heads for the dead. Two or three death scenes.

**5. No goal is ever stated, and what you win is not kept.** How many tokens? What for? Going from level 2 to level 4 added one man in my run (7 against 8), so going deeper pays almost nothing. "Next shift" starts with an empty board (`mine-p514.png`). Only the choice of the rope passes to the next shift, and nothing passes to disk.
*Fix:* keep the board. Forty-seven hooks that stay filled is the reason to play a second evening, and it is already designed.

**6. The bell promise is broken.** The best rule in the book says the cage needs a man at the bell. In play the cage just goes, and the rope ignores you.
*Fix:* on each level, one line or sound at the cage that shows somebody else rang. The finale then lands twice as hard.

**7. Text prints over text.** Ride prompts sit at 74% of the height plus a second row, and the token caption at 79% and 84% (`hud.rs`, `play`). It happens in both languages: `mine-p309.png`, `mine-p531.png`, and in `mine-full-p504.png` the bell strokes run through the words.
*Fix:* one text column that stacks.

**8. The lamp rises by itself (ticks 7453 to 7537).** It is deliberate, a rescue rule in heavy gas on level 1, but nothing says so. It reads as a broken control.
*Fix:* show the gas pulling the arm, or remove it.

**9. Unfinished surfaces.** White hexagon ends on logs (`mine-full-p375.png`), hard seams between rock textures (`mine-full-p110.png`, right wall), and the player walks through the cage bars into the rock (`mine-p485.png`).

## What is truly good

- The blue reveal. It explains the game, sells it and frightens, in one picture, 43 seconds in.
- One lamp, three positions, each with a cost. That is a real mechanic, not decoration.
- The token lines: "Inocencio. Tenía quince y dijo dieciocho." "Serafín. Le creyó al de la campana." The best writing in either demo.
- "Te sientas a esperar la jaula." The best death line I have read for this kind of game.
- The last gallery and its choice.

## Language

The Spanish is Chilean, sober and natural. "Uno se paró" for a man standing up is exactly right. The English keeps the tone. I would change nothing in the story text.

## What it needs to be worth 5 USD

About two hours of hand-made levels, at least six places as distinct as the burnt gallery, the board kept between shifts, a taught first meeting, and a new face for him.

---

# 2. The Relief

## Verdict: sign with changes

I knew what to do in five seconds, I never got stuck for long, I finished it, and I would tell somebody about it the same day. Its problems are mostly pictures that fail at the moment they matter.

## Play diary, short

| Tick | What I saw, thought, did |
| --- | --- |
| 2 | Night 1. A beautifully dressed kitchen (`relief-p106.png`). The log says: 40 steps, oil, key, fill, wind, light, write (`relief-p112.png`). Goal clear at once |
| 1565 | "(steps on the iron, above)". Nobody there |
| 2537 | I light the lamp and the beam is a floating pill (`relief-full-beam.png`). The magic breaks |
| 6682 | Log: "His coffee was hot." It also counts how many times I looked over the rail |
| 8241 | Night 2. I look over the rail and a man in a hat is climbing below me (`relief-p218.png`) |
| 12394 | The kitchen door opens on a corridor with his back in it (`relief-p274.png`). First real scare, at 3 minutes 27 |
| 14363 | One lap later he is facing me (`relief-p296.png`) |
| 16601 | I walked a second lap, lost. The hint only repeated the task |
| 17749 | "He walked the way I walked last night." (`relief-p329.png`). He had. This is the hook of the whole game |
| 20349 | Night 3. My kitchen, mirrored, under the sea. Its log tells my night with my exact numbers, and the nights to come (`relief-p357.png`, `relief-p360.png`). Brilliant |
| 20821 | Then an eye passes the window and it is a paper cut-out (`relief-full-eye.png`) |
| 26153 | Night 4. I lean over: copies of me on every turn below, all leaning. "One of them is not me. He is still coming up." (`relief-p409.png`, `relief-p412.png`). The best moment in either demo |
| 26813 to 27563 | I put out the lantern but stay at the rail. Caught. The camera turned to an empty wall, no face, then a black card (`relief-p421.png`) |
| 28876 to 29226 | Second try, back to the wall. He stops, looks at me and walks on (`relief-p443.png`) |
| 30534 to 30989 | "My kitchen. The table is laid for two." (`relief-p460.png`). His log is my own first entry, almost word for word (`relief-p469.png`). "(somebody outside is trying the door)" |
| 34063 | Night 5. "(steps below. I know them.)" The newcomer looks up at me |
| 36840 | "Sign here, or go up and put it out." (`relief-p543.png`). The clearest choice screen I have seen in a demo |

**Endings reached by hand: both.** Signing: the new man climbs toward you, "Aurelio has been relieved." Putting it out: day, a ship, and "A ship is coming in close, with no light to steer by." (`relief-p606.png`).

**Failing on purpose:** I kept the lantern lit and faced him. That catch works very well (`relief-p615.png`). It costs one turn of stair and about ten seconds. After two catches he lets you go. "Continue: Night 4" worked.

## Findings, by how much they hurt

**1. The lighthouse beam looks wrong, and it is on the title screen.** It ends in a round blob a few metres past the glass (`relief-full-beam.png`, `relief-p622.png`). The beam is a spotlight that reaches 15 metres (`look.rs`, `crown`: radius 1,500 cm, haze 0.11). A lighthouse game sells its beam. This picture would be on the store page.
*Fix:* a long cone that fades toward the horizon, drawn as its own shape and not by the haze of a short light.

**2. Leaving and pressing Continue silently kills the hook.** The save holds only the night number (`settings.rs`, `Progress`; the file on disk reads `night=4`). The recorded walk is lost and replaced by a canned one, `Walk::steady()` (`relief.rs`, `begin`). The log still says "He walked the way I walked last night." For anybody who stops after night 1, that is no longer true, and the counts for the ending are lost too. I saw the file and read the code; I did not play night 2 after a Continue.
*Fix:* save the walk and the tally. It is small data, one sample every 6 ticks.

**3. Three scares fail in the picture.**
- The eye at the second kitchen's window is a flat drawing with a hard white arc (`relief-full-eye.png`). The page has just said "It is passing the window now", so everybody looks. *Fix:* darkness that moves, a wet skin, no eye, or an eye that is only a reflection.
- Caught at the rail, the camera shows a bare wall and no man for over a second (`relief-p421.png`). *Fix:* place him in front of the camera for that shot.
- The moon is a squashed ellipse (`relief-p229.png`).

**4. The stair is walked too often with nothing on it.** Each night is the same climb, roughly 20 to 40 seconds each way, past the same portraits, and the way down is empty. My whole run was 10 minutes and the first thing that can hurt you comes at about 7. For a demo it holds. For two hours it would not.
*Fix:* never let two climbs be the same. One change per landing per night, something on every way down, and a threat by night 2.

**5. Nothing is at stake.** Being caught costs seconds, and after two he gives up. The pitch says the monster is a rule, but the player uses that rule once.
*Fix:* keep the kindness, but use the other lines of the card as rules too ("Write down only what you saw", "The lamp is never left dark"), and let breaking them change the log and the ending.

**6. The rule card is easy to miss.** The card on the wall is painted in Spanish, and I took it for decoration for four nights. It can be read in English, but the prompt only appears close to it, and I found it at the very end (`relief-p596.png`). The game rescued me with a hint at the last moment, which spoils its own best trick.
*Fix:* make the log on night 1 send the player to the card, or make him sign it.

**7. The hands do nothing.** Filling, winding and lighting are three E presses while you look at the sea (night 3, ticks 22978 to 23132). The job is the ritual of this game and it is invisible.
*Fix:* aim at the thing, short hand animations, sound that follows them. Winding should be held, not pressed.

**8. "Somebody is trying the door" plays in a room whose other doorway stands open (`relief-p473.png`).** The threat has an obvious way in.
*Fix:* shut the stair door behind the player for that scene.

**9. Surfaces.** A dark vertical band under the kitchen lamp in every foggy shot (`relief-p539.png`), a milk can with a torn hole, pipes for firewood, portraits that are blurred silhouettes, the lantern hand passing through walls, and the day arriving in one second in the second ending.

**10. The sound is quiet and almost mono.** The first 40 seconds measure -31.9 LUFS and the corridor of night 2 measures -33.7, with left and right 97 to 100% alike. The captions say "above" and "below", and the mix gives little help to believe it. The two mine passages measured -27.5 and -20.5.
*Fix:* a louder mix and real direction for the steps. Then somebody has to listen to it with headphones.

## What is truly good

- **The hook.** The man who follows you is your own previous night, step for step. It can be said in one sentence, and it is true.
- The goal is always known. The pause menu states it, and the game captions its sounds.
- The well on night 4. That is the capsule picture and the trailer.
- Two endings that both cost somebody something, asked in plain words.
- The kitchen, the drowned kitchen and the dawn light are the best rooms in either demo.
- The log uses what the player really did.

## Language

The Spanish is natural and Chilean in the right places ("fierro", "farol", "antes de que aclare"). Two changes: "alguien prueba la puerta desde afuera" reads as translated, better "alguien trata de abrir desde afuera"; and in the controls a Chilean player expects "Mouse", not "Ratón". "Sólo", "Ésta" and "Ése" with accents suit 1948, but then keep that spelling everywhere.

## What it needs to be worth 5 USD

About two hours. Ten to twelve nights where the job is the same and the fault is always new. The player's recordings used again and again: two of you, then five, one that does something you never did. Four or five card rules that each save you once. More of the rock than one stair and one kitchen. And findings 1, 2 and 3 fixed before anybody sees a trailer.

---

# 3. Where I would put the money

**The Relief.**

| | El Chiflón del Diablo | The Relief |
| --- | --- | --- |
| Understood in five minutes | No. I died without knowing why | Yes, in seconds |
| First scare | 43 seconds, superb | 3 minutes 27, very good |
| Told to a friend | "The mine is full when the flame turns blue" | "The ghost is you, last night" |
| Finished in one go | Five deaths and a lost run | One soft failure |
| Middle of the game | Maze of repeated galleries | Repeated stair, but something new each night |
| Reason to come back | Strong idea (47 hooks), not built | Two endings; weak after that |
| Art | Uneven, and the monster is the weakest thing in it | Better, with three bad pictures |
| Trailer | One great shot and a great finale | The well, the corridor, the laid table, the ship |
| Cost to fix | High: levels, faces, structure | Moderate: beam, eye, save, more nights |

**Why.** The Relief already works from the first screen to the last, and its idea gets stronger the more the player plays, because the player supplies the ghost. It is also the idea that shows the engine best: exact recording and replay is the scare itself. What it lacks is quantity, and quantity can be scheduled. The mine lacks a middle that is worth walking through, and that is design work whose end nobody can date.

**What argues the other way.** The mine has the stronger place, the stronger mechanic, the better writing and a natural reason to replay. `CLAUDE.md` also names the mine, grown into a small game, as the way to 1.0. If Felipe keeps the mine, the condition should be this: three hand-made levels and the first meeting, rebuilt, before anything else is added.

**Decision for Felipe.** Recommended: The Relief as the full game, and keep the mine as the engine's showcase, which `CLAUDE.md` already says it is. That way the mine's work is not lost and it does not have to hold a player for two hours.

## Not checked

- Nobody listened with ears; only four passages of The Relief and two of the mine were rendered and measured.
- Frame times, a GTX 1080, Linux, gamepads, a real window and a real mouse.
- Any seed but 1; the endless shift past its first screen; a second shift played through after the rope ending.
- The Relief played in Spanish, and nights 2 and 3 after a Continue.
- No outside player has tried either. The price judgement is mine and no store comparison was made.
