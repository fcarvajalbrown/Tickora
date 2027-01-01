# Echo zones and music in layers

Two parts of the sound of 1.0: rooms that ring, and music that follows what the creatures do. A maker sets both in text files. Neither writes to the state of the simulation.

## What a maker writes

An echo zone is an object of a level file:

```json
{"id": "echo_zone-hall", "kind": "echo_zone", "at": [400, 300, 150],
 "set": {"size": [900, 600, 400], "ring": 1.8, "dullness": 30, "amount": 45, "delay": 0.02, "fade": 1}}
```

`docs/design/objects.md`, "Echo zone", lists every setting. As a start: 0.4 seconds of `ring` for a small room, 1.8 for a hall, 4.5 for a cave.

Music is a file in `assets/music`, and the level names it with `"world": {"music": "music/below.music.json"}`:

```json
{
  "format": "tickora-music",
  "beats_per_minute": 90,
  "beats_per_bar": 4,
  "change_on": "bar",
  "rises_after": 0.1, "rise": 1.5,
  "falls_after": 1.2, "fall": 5,
  "layers": [
    {"sound": "audio/low_strings.ogg", "calm": 80, "searched": 100, "hunted": 60},
    {"sound": "audio/drums.ogg", "hunted": 100}
  ]
}
```

| Member | Meaning | Without it |
| --- | --- | --- |
| `layers` | 1 to 8 recordings of the same length that play together from the start. `calm`, `searched` and `hunted` are the volume in percent, 0 to 200; one that is left out is 0 | needed |
| `change_on` | `beat`, `bar` or `points`. The start of the loop always counts as a beat and a bar | `beat` |
| `points` | With `"change_on": "points"`: the seconds in the recording at which the music may change. For music without a beat | |
| `beats_per_minute`, `beats_per_bar` | 20 to 400, and 1 to 32 | 120, 4 |
| `rises_after`, `falls_after` | Seconds the new mood has to last before the music looks for its next point | 0.1, 1.2 |
| `rise`, `fall` | Seconds the change takes from that point | 1.5, 5 |

`hunted` counts while a creature hunts the player or follows him through a door, `searched` while one is awake and looks for him, `calm` otherwise. When the game is over the music fades out. A mistake in the file is named with the file, and the rest of the game still loads.

## How it works

**Echo.** `crates/tickora-audio/src/echo.rs`. Every sound with a place sends a share of itself, after distance and walls, to the echo of the zone the ears are in. The echo is Freeverb's: eight combs with a filter in the loop, side by side, then four all-pass filters in a row, for each ear, with its published delays. Three things differ from Freeverb:

- Whole numbers only. The hash of the sound has to be equal on Windows and Linux (`docs/scenarios.md`). Rounding goes towards zero, so a ring ends in complete silence.
- Each comb has its own feedback, from its length and the time asked for: `10 ^ (-3 * delay / ring)`. So `ring` is the time in which the echo falls by 60 decibels, and not a number without a unit.
- The all-pass filters are true ones, and each comb takes in less the longer it rings. A long ring is therefore not louder by itself.

A far sound sends more than it is heard directly (`2g - g²` for a distance gain `g`), so distance is heard as more echo. A sound without a place, such as music and most beds, sends nothing, unless the game says so with `SoundBank::set_echo`; the starter does for the steps and the lamp of the player.

There are two echoes in a mixer. On the way into another zone one fades out while the other fades in. In a third zone within that time, the third waits until one of the two is silent.

**Music.** `crates/tickora-audio/src/music.rs`. All layers advance together from the first sample, heard or not, so a layer always comes in where the others are. The change begins on the exact sample of the beat, bar or point, and then fades in a straight line. If the mood changes back before the point, nothing happens. Another piece of music starts when the one before has faded, within 2 seconds. A submix called `music` is used when the game has one.

**Threads.** The mixer, the echo and the music run in the game thread, one block for each tick. Their buffers are made when the mixer is made and do not grow. The audio thread only took finished frames before, but it took a lock for each one. Now it reads them from a queue without locks (`crates/tickora-app/src/feed.rs`, with `rtrb`), and everything it uses is as large as it can get from the start.

**On a real sound card.** `cargo run --release -p tickora-app --example sound_card -- templates/starter/assets/audio 60` plays recordings of the starter to the default device through the same code as a game, and nothing is heard: the audio thread measures each frame after the queue and writes silence in its place (`crates/tickora-app/src/unheard.rs`). It covers a pause, a restart and a game that stands still for 2 seconds. On one Windows PC (48,000 Hz, blocks of 480 to 1,056 frames), against the code with the lock (71a80970):

| | Queue: underruns, frames dropped | Lock: underruns, frames dropped |
| --- | --- | --- |
| 60 seconds, PC otherwise idle | 0, 0 | 0, 0 |
| 60 seconds beside a build with 12 jobs, both at once, first run | 3, 0 | 5, 0 |
| The same, second run | 0, 135 | 1, 0 |
| 2 seconds of standing still, idle | 1, 480 | 1, 164 |

The underruns beside a build come from the game thread being late by more than the 50 ms that wait, so both have them. Sound is back within 50 ms after a pause and 29 ms after a restart. After standing still it is back at once, with 40 to 57 ms waiting 5 seconds later.

## What it costs

One echo, whatever the size or the number of zones in the level. Nothing outside every zone once the last echo has faded. Two echoes while one fades into another. About 130 KB for each echo.

| | On GitHub's Linux machine | Share of 33 ms |
| --- | --- | --- |
| One zone | 0.063 ms a tick | 0.2 % |
| Two, while one fades into the other | 0.124 ms a tick | 0.4 % |

A game that draws 30 frames a second computes two ticks for each, so twice that: 0.13 and 0.25 ms. An older processor may take two or three times as long, which would still be under 1 ms. That was not measured on one.

Measured with the example below, a footstep of the starter rings for 1.78 seconds in a hall of 1.8, and for 4.51 in a cave of 4.5. In a room of 0.4 it is 0.56, because the footstep itself is longer than the room rings.

## What was compared

| Choice | For | Against |
| --- | --- | --- |
| **Freeverb, rewritten in whole numbers (taken)** | Public domain, small, its sound and its faults are well known, no change of tone while it rings | Its first moments are sparse; a sharp click in a long room can sound a little metallic |
| The `freeverb` crate | Ready to use, tested against the original | Floating point only, one feedback for all combs, needs a mixer in floating point |
| `fundsp` 0.23 | Reverbs with fuller sound, much else | Floating point; brings a whole system for graphs of sound of which we need one part |
| Feedback delay network, as in Faust's `reverbs.lib` | Denser than Freeverb for the same work | Nothing ready in whole numbers; its matrix has to be tuned by ear, and nobody here has listened yet |
| Convolution with recorded rooms | The most real | Costs far more for long rooms; a recording for each room |
| Steam Audio | Follows the walls by itself | Floating point and outside the mixer, so scenarios and `tickora_listen` would not hear it |
| `rtrb` for the queue (taken) | Made for this, no lock and no waiting on both sides, no dependencies | One more crate |
| `std::sync::mpsc`, or a lock as before | Nothing new | Can meet a lock inside |

No library was found for the music. FMOD and Wwise do it and are not free; the part needed here is small.

**Keel** is not used. It balances and masters finished recordings to a loudness, on the maker's desk, and its README says that it adds no reverb. It is the right tool for the recordings that become layers: give all of them the same treatment before they go into `assets/audio`, so that their lengths stay equal.

## What Frictional does

- **Echo, HPL2.** One echo for the whole level at a time, set to one of the sound environments (a file with the 20 or so values of OpenAL's reverb), and `FadeSoundEnvironment` moves every value from one environment to the next. It only sounds where the sound card's driver has the effect (`HPL2/core/sources/impl/LowLevelSoundOpenAL.cpp`).
- **Echo, HPL3.** The SoundScape area: `UseReverb`, `ReverbType`, `ReverbPrio`, `ReverbAmount` (may be above 1), `ReverbFadeTime` ([wiki](https://wiki.frictionalgames.com/page/HPL3/Areas/SoundScape_Area)). The echo zone has the same parts. In place of a type from a list it has the values themselves, because the wiki does not list the types.
- **Music, HPL2.** `amnesia/src/game/LuxMusicHandler.cpp`: one song at a time by priority. Attack music starts after 0.1 seconds with a fade of 1.5, and stops 1.2 seconds after the last attacker with a fade of 5. These are our defaults. Music for a search is a step below it, and "danger" music for an enemy nearby comes after 2 seconds with a fade of 6. Nothing waits for a beat; songs fade across each other.
- **The Bunker.** Reviews describe its music as mostly drones. How it changes was not found, neither in four searches nor in `research-private/bunker/NOTES.md`. `points` is there for music of that sort.

## Tests

They measure the sound that comes out of the mixer.

| Test | Measures |
| --- | --- |
| `crates/tickora-audio/tests/echo.rs` | The time to fall by 60 decibels, from the energy that is left (Schroeder's method, `listen/decay.rs`), against 0.6, 1.5 and 3 seconds; the level half a second after the same clap inside and outside; near against far; loudness and jumps while walking in and out; one hash on both systems |
| `crates/tickora-audio/tests/music.rs` | The sample at which a layer is first heard, for beat, bar and point; the way down; the largest jump; layers in step after a loop |
| `crates/tickora-assets/tests/music.rs` | The file and its mistakes |
| `crates/tickora-objects/tests/echoing.rs` | Which zone counts, switching off, the mood of the creatures |
| `templates/starter/tests/things.rs` | Steps of the player ring once he is in a zone, while the state of the game keeps the same hash with and without the echo |
| `crates/tickora-app/src/feed.rs` | The queue sounds like the ring it feeds; nothing of the audio thread grows |

`cargo run --release -p tickora-audio --example echo_and_music -- templates/starter/assets/audio <folder>` writes four recordings to listen to and prints the measured rings and costs. The workflow `sound samples` does the same on GitHub, for every push to a branch `sound/...`.

## The sliders of the player

The switch beside them, *Headphones*, is in [headphones.md](headphones.md).

A game made from the starter has four sliders from 0 to 10: Volume over everything, and Music, Effects and Voices for the groups `music`, `sfx` and `voices` of the mix graph. A voice is a placed sound with *speech* on and words in *subtitle*; every other sound is an effect. The sliders scale the groups while the block is mixed, so the simulation, its hashes and what a creature hears do not know them, and at 10 the sound is bit for bit the sound without groups. A paused game plays no sound, so a change made in the pause menu is heard from the first moment after it. `tickora_listen` takes `levels` to hear a range as a player would.

The public source of Amnesia: The Dark Descent has one slider, the master volume (`LuxMainMenu_Options.cpp`). In Unreal a maker groups sounds into Sound Classes, often named Master, Music, SFX and Voice, and a Sound Class Mix changes their volumes while the game runs. Keel is not used: it levels finished recordings on the maker's desk, and these sliders act while the game runs.

## Open choices for Felipe

Built as the first option of each. None is an ADR.

| Choice | Built (recommended) | Others | What Amnesia does | To undo it |
| --- | --- | --- | --- | --- |
| Whose room counts | The one the ears are in | The one the sound is in, so a scream in a hall rings when heard from a corridor: truer, one echo for each room in use | The ears | `echo_at` in `echoing.rs`, and one send for each room |
| How a zone is described | Seconds and percent | A list of room types | HPL3: a type from a list | Settings of `echo_kind.rs`; types could fill these values |
| How the edge is crossed | A fade in time | A fade by distance to the edge, so standing in a doorway is half and half | A fade in time | `Echoes::ring_into` |
| Where music changes | On the next beat | At once; on the next bar | At once | `change_on` in the file; "at once" needs one more value |
| Moods | Three: calm, searched, hunted | A fourth for a creature nearby that knows nothing | HPL2 has that fourth, called danger | `Mood` in `music.rs`. A fourth tells the player that it is near, which The Bunker leaves to its noises |
| Where music is named | In the world of the level | A placed object, or a call in a script | HPL2: a call in a script | The setting `music` in `engine_kinds.rs` |
| Steps and lamp of the player | They echo | They stay dry | HPL3 also changes the recording with the room | `MADE_BY_THE_PLAYER` in the starter's `sounds.rs` |

## Not in it

- Nobody has listened yet. The numbers are right; whether a room sounds like a room is for ears.
- The coal mine is unchanged: it names no zone and no music.
- The music of the starter's `hunting_room` is made of two blows that were there already, `thud_hard` and `wood_break`, because both are 0.8 seconds long. It shows how layers work; no music has been chosen. Its `stone_hall` has a zone. A zone is an object with a state, so one in `store_room` or `hanging_room` would change their pinned hashes.
- Music is kept in memory as whole samples: 8 bytes for each sample in stereo, so one layer of 3 minutes takes about 70 MB. Reading it from the disk while it plays is the next step if long pieces are wanted.
- MP3 files often begin and end with a little silence, which would be heard at the loop. It was not measured here; WAV or FLAC is the safe choice for a layer.
