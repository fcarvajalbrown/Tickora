# 3D sound for headphones

A setting of the player, *Headphones*, off at first. With it on, every sound with a place comes from where it is: left and right, in front and behind, above and below. The starter has it in English and Spanish.

It changes only the mix. The simulation, its hashes and what a creature hears do not know it. Off, the samples are the ones of before, to the bit. Music and every sound without a place, such as the player's own steps and lamp, stay as they are.

## How it works

`crates/tickora-audio/src/ears.rs`. Each placed sound goes through a small model of a head, after distance and walls:

| Part | What it gives |
| --- | --- |
| Three weak reflections in the outer ear, 3 to 12 samples late, moving with the direction | A dip near 8 kHz in front that fills when the sound rises or falls |
| Two filters for the upper tones, by direction | Duller behind and below |
| A delay for each ear, up to 0.66 ms, around a ball with a radius of 8.75 cm | Left and right |
| A shadow filter for each ear | The far ear is duller |

Every number glides through the tick, so a fast turn has no click, and switching fades over one tick. A sound inside the head loses its direction smoothly. A sound that ends rings on for 3 ms. Looking up and down counts: a game passes `head_pitch` in `Surroundings`. Echo stays as it was.

The filters use whole numbers. Their settings are computed once a tick with `libm`, so one mix has one hash on Windows and Linux.

With headphones on, the mix is not cut at full scale but rounded from 7/8 of it (-1.2 dB). Below that nothing changes.

**Where the numbers come from.** The parts follow Brown and Duda, *A structural model for binaural sound synthesis* (1998). They tested only sounds in front, and their table could not be read, so its numbers are not used. Ours were fitted to the ears of a dummy head, MIT's KEMAR (710 directions). `tools/ear_fit/ear_fit.mjs` does the fit and prints measured and modelled levels side by side. No measured data is in the engine.

| Difference, dB | Measured | Model |
| --- | --- | --- |
| Front against behind, 13 kHz | 6.3 | 5.8 |
| Front against behind, 15 kHz | 11.8 | 7.7 |
| Front against behind, 7.5 kHz | -5.4 | -3.3 |
| Overhead against front, 7.5 kHz | 9.1 | 8.1 |
| Near ear against far ear at the side, 4.5 kHz | 10.6 | 16.1 |

## What it costs

64 voices at once, the most the mixer has, on GitHub's machines:

| A tick | Linux, two runs | Windows |
| --- | --- | --- |
| Speakers | 0.70, 0.48 ms | 0.66 ms |
| Headphones, head still | 1.97, 1.33 ms | 1.85 ms |
| Headphones, head turning | 2.11, 1.40 ms | 1.96 ms |

At most 1.4 ms more, 4.3 % of 33 ms. That is about 0.02 ms for each voice. A game at 30 frames a second computes two ticks for each picture, so twice that. No cap was added. An older processor was not measured.

## What was compared

| Choice | For | Against |
| --- | --- | --- |
| **Our model of a head (taken)** | No data file, no crate, whole numbers, under 20 multiplications a sample | One head for everybody, a rougher likeness than measured ears |
| MIT KEMAR, measured | 200 KB in its compact form, free to use when the authors are named | A data file; 128 taps for each ear and sample; a dummy head is not the player either |
| CIPIC | Many real people | 1.8 MB a person as SOFA, and nobody knows which one fits a player |
| SADIE II | 48 kHz already, people and dummy heads | 8 to 35 MB each |
| OpenAL Soft's HRTF | Its set is made from KEMAR, 382 KB | A whole sound engine in floating point beside the mixer |
| Steam Audio (`audionimbus` in Rust) | Built-in ears, reads SOFA | C library, floating point; scenarios and `tickora_listen` would not hear it |
| The `hrtf` crate | Small, Rust | Floating point with `rustfft`, and needs a file of ears |
| FFmpeg's `sofalizer` | Good for checking a recording | For finished recordings, up to 9 fixed channels |

## What Frictional does

The Bunker plays through FMOD Ex (`fmodex64.dll`). Its script `MenuHandler.hps` has *Speaker type* with *Headphones* beside small TV, medium TV, home cinema and night mode, but only on consoles; on PC the page has volumes and subtitles. Whether it places sounds in 3D was not found in four searches. In the public source of The Dark Descent a search for HRTF and headphones finds nothing.

## Tests

| Test | Shows |
| --- | --- |
| `crates/tickora-audio/tests/headphones.rs` | Front against behind, above against below, left against right, each in decibels and the same as before when off; no click on turns of 180 degrees in one tick, on switching, or through the head; silence; 64 full voices without clipping; one hash |
| `templates/starter/tests/mix.rs` | In the starter, a sound overhead changes as the player looks up |
| `templates/starter/tests/screens.rs` | A bot switches it with the keys and finds it on after a restart |
| `crates/tickora-mcp/tests/mixer.rs` | An agent hears it: `tickora_listen` with `"headphones": true` |

`cargo run --release -p tickora-audio --example headphones -- <a WAV> <folder>` writes three recordings to listen to and prints the cost.

## Not in it

- Nobody has listened yet. Whether a sound behind is heard behind is for ears.
- Every head is the same head.
- The coal mine has its own settings and does not offer it.
- No level of its own: any level with placed sounds shows it.

The open choices are in `notes/overnight-decisions.md`, "3D sound for headphones".
