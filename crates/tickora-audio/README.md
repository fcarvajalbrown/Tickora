# tickora-audio

Deterministic audio for a Tickora simulation: a sound bank, a submix graph and a mixer that renders one block of integer stereo samples per tick. It never opens an audio device. The caller decides whether a block is played, hashed, written to a WAV file or measured.

## Sound bank and mixer

Sounds are sine, square, noise, PCM or a set of takes. A play is a component in the `World`, so it is part of the simulation state. The mixer reads the world and returns a `Block` of 24 bit frames with its summary and voice events.

```rust
use std::sync::Arc;

use tickora_audio::component::{self, Listener};
use tickora_audio::{
    Attenuation, AudioFormat, Envelope, MixGraph, Mixer, SoundBank, SoundDef, Source, SubmixId,
    TakeHistory, Variation, VoiceEvent,
};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

let mut bank = SoundBank::new();
let beep = bank.add(
    "beep",
    SoundDef {
        source: Source::Sine { hz: Fx::from_int(440) },
        envelope: Envelope { attack: 48, release: 480, duration: 4800 },
        variation: Variation::default(),
        attenuation: Attenuation::Linear {
            inner_radius: Fx::from_int(200),
            falloff_distance: Fx::from_int(2000),
        },
        submix: SubmixId::MASTER,
    },
)?;

let mut world = World::new();
component::register(&mut world);
let ears = world.spawn();
world.insert(ears, Listener::default()).map_err(|e| e.to_string())?;

let mut mixer = Mixer::new(AudioFormat::DEFAULT, Arc::new(bank), MixGraph::default())?;
let mut rng = component::audio_rng(1);
let mut takes = TakeHistory::new();
let ahead = Location {
    x: Fx::from_int(300),
    ..Location::default()
};
component::play(&mut world, mixer.bank(), &mut rng, &mut takes, beep, ahead)?;

let block = mixer.render(&world);
component::clear(&mut world);

assert_eq!(block.frames.len(), 800);
assert!(block.summary.peak[0] > 0);
assert!(matches!(block.events[0], VoiceEvent::Start(start) if start.sound == beep));
# Ok::<(), String>(())
```

Envelope lengths are in samples at the mixer's rate. Call `render` once per tick, and `component::clear` after it so that a play starts only once. `Capture` collects block summaries for hashes and level meters, and `wav::encode` turns frames into a 24 bit stereo WAV.

## Echo and music

`Mixer::render_in` also takes what is around the listener: walls that muffle (`Occluder`), the `Echo` of the room the ears are in, and a `MusicCue`, which is a `Score` of layers and the `Mood` of the moment. A new echo fades in over its `fade_ms`; a new mood is heard from the next beat, bar or point of the score. `docs/design/echo-music.md` has the rules, the costs and the text files. `listen::decay::ring_seconds` measures how long an echo rings.

## Headphones

`Mixer::set_levels` with `headphones: true` gives every sound with a place its direction all around a listener who wears headphones, and `Surroundings::head_pitch` says in degrees how far he looks up. With it off, the samples are the same to the bit as without it. `docs/design/headphones.md` has the model, its cost and what it was compared with.
