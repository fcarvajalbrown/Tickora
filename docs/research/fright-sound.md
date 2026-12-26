# Why the frights do not frighten by ear

**The guess, in one sentence:** the frights do not hit, because the game is already as loud just before them as in them: the hit stands 0.4 LU above the loudest sound of the three seconds before it, in one case 4.4 LU below it, and there is never a quiet moment first.

How sure: about two in three that this is what he felt. That it is true of the mix is measured. If it is not the level, the next guess is reason 2: the hit is a sound he already knew from the lamp.

## What was measured

- Two sessions Felipe played last, replayed without a window by the programs he played them on. Both replays end in the state and replay hashes recorded while he played, so this is the mix the game sent out, sample for sample. The tick, the distance and the gain of every sound are known.
- There was no settings file in either session, so the volume was the default, the highest, a gain of 1.
- The coal mine demo left no session on this computer. Its frights as he met them are not measured.
- The new first fright of the coal mine was not built, for want of disk. Its scream was measured in the full mix of an earlier build that has the same scream file and mix gain. What comes around it was read in the code of `overnight/mine-scares`.
- Not known: how loud his headphones were in dB, and what Windows or the headphones do to the sound. Nobody has heard these files yet; everything here is by measurement.
- LU are loudness units, one LU is one dB. "Hit" is the loudest 50 ms. The meter is the one of `tools/audio_listen`, which reads about 0.25 dB under a strict one.

## The frights he met

Mine story, 116 s. Lighthouse story, 207 s. The names are neutral on purpose.

| Fright | At | Loudness 1 s before | Loudest in 3 s before | Hit | Over the second before | Over the loudest before | Near full after | New energy, 2 to 5 kHz |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Mine: the lamp shows the crowd | 37.3 s | -32.4 | -23.1 | -13.6 | 18.8 LU | 9.5 LU | 40 ms | +2.4 dB |
| Mine: first sight of the walker | 40.2 s | -19.3 | -13.6 | -12.9 | 6.4 LU | 0.7 LU | 58 ms | -1.4 dB |
| Mine: he stands close | 44.6 s | -17.7 | -13.4 | -13.0 | 4.7 LU | 0.4 LU | 62 ms | -1.8 dB |
| Mine: his first touch | 72.1 s | -21.0 | -15.7 | -12.5 | 8.5 LU | 3.2 LU | at once | +4.8 dB |
| Mine: the gas explodes, the end | 110.9 s | -22.0 | -16.4 | -9.1 | 12.8 LU | 7.2 LU | at once | +9.3 dB |
| Lighthouse: caught on the stair | 177.1 s | -19.6 | -12.2 | -16.6 | 3.0 LU | -4.4 LU | about 20 ms | +5.8 dB |
| Coal mine, new: the scream in the face | not heard | -35.0 | -26.9 | -21.6 | 13.4 LU | 5.3 LU | at once | +17.3 dB |

"Near full" is the time to within 3 LU of the loudest 20 ms. In all of them left and right are the same to two decimals (correlation 1.00). Quiet before the hit, counted as time under -40 LUFS: 0.0 s in every row.

What sounded around the two that matter most:

- **He stands close, 44.6 s.** Ten seconds before: the lamp sting twice, a choir loop, seven breaths, two thuds. In the last second: a dull blow at 43.58 s, then six fast steps, one each 150 ms, the last 130 ms before the hit. At the hit: one breath and the lamp sting. After: three more breaths, and the choir goes on. The next lamp sting is 3.4 s later.
- **Caught on the stair, 177.1 s.** 77 steps of the same man in the 30 s before, the loudest at -12.2 LUFS. Then the catch at -16.6. A lantern click 200 ms later, a breath 900 ms later.

## The reasons, strongest first

**1. No room for the hit.** In the mine session the mix is under -40 LUFS for 0.3% of the time, and never for longer than 0.2 s. The lighthouse has wind all the time and is no quieter: 0.5%.
- *Instead:* Dead Space's audio director wanted "contrast from very loud to very soft". Amnesia's HPL2 source keeps the sounds of the world apart from those of the player and can fade the world alone: on death it fades the world to nothing, in a flashback it turns it down, and the shock plays over that. Our mixer has no such fade. It has no limiter either, only a hard clip, and it never clipped here; so nothing was taken away from the hits, there was just nothing under them.
- *Smallest mend:* a gain that can move while playing on the submix that holds the beds and far sounds. Turn it down 26 dB, 1.5 s before the hit, and leave it there until 2 s after.

**2. He had learned the sound.** The sting of the close stand is the sound of the lamp turning blue. It played 8 times in 116 s; the close stand is the 3rd and the touch the 6th. The dull blow with it played 5 times. It says "lamp", not "him". His own sound there is a breath from the same three files as the harmless men, 43 breaths in the session. It arrives at about -32 LUFS, 14 LU under the mix: covered.
- *Instead:* the startle gets smaller each time the same sound comes, most in the first few times. Frictional's Thomas Grip says of jump scares that if you use them too much "players will get used to them and the effect will wear off".
- *Smallest mend:* one sound for the walker's fright that plays nowhere else, and no lamp sting in the same second.

**3. The wrong part of the spectrum, and too soft a start.** The sting is a synthetic swell. Between 20 and 80 Hz it is at -15 dB, between 2 and 5 kHz at -40, and there the close stand brings less than the second before it had (-1.8 dB). It starts 17 LU under its own peak and needs 60 ms to come near full.
- *Instead:* the startle needs a fast start. Reviews call a rise fast when it is under 15 to 25 ms, and say that even a very loud sound gives no blink if it rises slowly enough. Broad noise startles more often than a tone. The ear is most sensitive between 2 and 5 kHz, and headphones are weak under 80 Hz.
- *Smallest mend:* a first instant with everything in it, from a recorded crack, at full level within 5 ms.

**4. Something warns the ear just before.** A dull blow comes 200 ms before the breath and sting of the touch. The last step comes 130 ms before the close stand.
- *Instead:* a weak sound 30 to 500 ms before a loud one makes the startle smaller, most at about 120 ms, by as much as 65%. Longer than 500 ms before, it tends to help.
- *Smallest mend:* nothing new in the last 0.7 s.

**5. It has no place and no throat.** Every hit is the same in both ears, so it is heard in the middle of the head and not in front of the player. None has a voice in it: they are saws, sines and filtered noise. Screams are rough, with their loudness trembling 30 to 150 times a second, and rougher is heard as more frightening.
- *Smallest mend:* a recorded throat made rough, and an echo that differs between the ears. The bank plays mono files, so width needs two voices, one at each side.

**What it is not.** The delay is not it: the sound of a tick starts in the same tick as its picture, and the output queue holds 50 ms, plus the device's own, which was not measured. Broadcast tests find sound that is late only from about 125 ms. Clipping is not it. Too few frights is not it.

## The new first fright

Better than both: the mine is quieter there (-35 LUFS), the scream is at full level at once, it has energy at 2 to 5 kHz and it is rough. Still wrong:

- **Too soft.** The hit is -21.6 LUFS, 8.6 LU softer than the close stand that did not work. The file itself is at -12.6; half the gain of the mine's mix (6 dB) and the 3 dB of the panning in the middle take 9 of it.
- **Announced.** A flap at the start of the drop, 267 ms before the scream, inside the window that weakens a startle. The claws tap every 0.67 s for two seconds or more before that; that is the fair warning and can stay, if it stops 0.7 s before.
- **A machine's voice.** Two saw waves and noise. No recording in it.
- **No body and no place.** Nothing under 300 Hz (-52 dB and less), and the same in both ears, though it hangs in his face.

Mend first: leave out the flap at the start of the drop, take the scream out of the halved submix, and turn the beds down while it drops.

## A recipe for a fright in this engine

| What | Number |
| --- | --- |
| Quiet before | 1.5 s under -45 LUFS. Not silence: a drip or his own cloth may stay. Fall in 0.4 s |
| Last warning | Ends 0.7 s or more before the hit |
| Hit | -9 LUFS in its loudest 50 ms, 30 LU or more over the second before, 9 or more over anything in the last 3 s |
| Start | Full within 5 ms |
| Spectrum | 300 Hz to 5 kHz carries it. 2 to 5 kHz at least 30 dB over the second before. A short drop from 95 to 42 Hz under it |
| Voice | A recorded throat, trembling at 50 to 80 Hz |
| Place | The crack where he is seen, the throat round it, the echo different in each ear |
| Length | 0.3 to 0.6 s, then 20 dB down within 0.6 s. The room stays down 2 s: then one near, quiet sound |
| Picture | Same tick. Never the sound after the picture by design |
| How often | Its own sound, once for each fright. Two loud ones in ten minutes at most, and never the same one twice |
| Ceiling | -3 dB true peak. Never louder than -9 LUFS, which the explosion he already heard had |

The numbers for quiet, jump and how often are our choice, drawn from the sources and from what failed here. No source gives them for games. The WHO and ITU standard for games gives -23 LUFS over 30 minutes, 2 LU either way, and a true peak under -1 dB; a loud half second in a quiet mine fits under it. Contrast has to come from the quiet, not from a louder hit.

**Keel** was checked first. Its meter was used on the two files below. Its mastering was not: it brings a whole track to one loudness, which takes away the contrast a fright lives on. It fits music and finished trailers.

## What to try first

1. The moving gain on the bed submix. It mends every fright at once, old and new.
2. The new first fright: no flap before the scream, and the scream 9 to 12 dB louder.
3. One recorded hit for each fright, used nowhere else.

## The proof

`work/fright-sound/a.wav` and `work/fright-sound/b.wav`, 12 s each, from the close stand in his own session, the hit at 8.0 s. Listen before reading on. `tools/fright_sound` holds the measuring, the replay and the plan that made them. Everything in them is from the game or CC0 recordings by Joseph Sardin already in the mine's credits.

Which is which: `b.wav` is as he heard it. `a.wav` is made again by the recipe: the blow, the six steps, the breath and the sting were taken out of his mix exactly, and the new hit laid in.

| | b | a |
| --- | --- | --- |
| Quiet before | 0 s | 1.6 s |
| Loudness 1 s before | -17.7 | -48.6 |
| Hit, loudest 50 ms | -13.1 | -9.1 |
| Over the second before | 4.7 LU | 39.5 LU |
| Over the loudest in 3 s before | 0.3 LU | 9.2 LU |
| Near full after | 54 ms | at once |
| New energy, 2 to 5 kHz | -1.6 dB | +38.6 dB |
| Left and right alike | 1.00 | 0.0 |
| True peak | -5.0 dB | -2.8 dB |

The second lamp sting at 11.4 s in both is the game going on.

## Sources

Read in full or in the part used: Frictional's [Amnesia source](https://github.com/FrictionalGames/AmnesiaTheDarkDescent) (`LuxPlayerHelpers.cpp`, `LuxPlayer.cpp`, `LuxEnemy_Grunt.cpp`, `SoundHandler.cpp`); [Prepulse inhibition](https://en.wikipedia.org/wiki/Prepulse_inhibition); [Dead Space's sound, Game Informer](https://gameinformer.com/b/features/archive/2009/12/11/feature-noises-in-the-dark-exploring-the-sounds-of-dead-space); [WHO and ITU, safe listening in games](https://www.itu.int/dms_pub/itu-t/opb/joint/T-JOINT-WHO-2025-1-PDF-E.pdf).

Known only from the search result's extract, so weaker:

- Startle: [rise time and duration, a review](https://www.taylorfrancis.com/books/9781317783299/chapters/10.4324/9781315807355-6); [rise times of 2.5 to 25 ms in adults](https://link.springer.com/content/pdf/10.3758/BF03205275.pdf); [noise against a tone](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC4562592/); [habituation](https://pmc.ncbi.nlm.nih.gov/articles/PMC9539862).
- Screams: [roughness, 30 to 150 Hz](https://pmc.ncbi.nlm.nih.gov/articles/PMC4562283); [film sound that breaks up](https://pmc.ncbi.nlm.nih.gov/articles/PMC3001365).
- Games: [what makers think of jump scares](https://www.pcgamer.com/what-horror-game-creators-think-about-jump-scares), with Grip's words; [Alien: Isolation's sound](https://www.pcgamer.com/au/the-audio-of-alien-isolation/); [Resident Evil 7 and silence](https://www.vice.com/en/article/the-scariest-thing-in-resident-evil-7-is-the-silence); [reviews of The Bunker](https://www.pcgamer.com/au/amnesia-the-bunker-review/).
- Delay: [ITU-R BT.1359](https://www.itu.int/dms_pubrec/itu-r/rec/bt/R-REC-BT.1359-1-199811-I!!PDF-E.pdf).

Not found: how The Bunker, Outlast, P.T. or Resident Evil 7 set the levels of a fright, in numbers, or a measurement of players' startle against the level of the sound in a game. Players' complaints that were found are about scares that are loud and empty, not about scares that are too soft.
