use crate::report::tell;
use crate::sound::Sound;

#[cfg(any(windows, all(target_os = "linux", feature = "alsa")))]
mod output {
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    use tickora_audio::format::FULL_SCALE;

    use crate::report::tell;
    use crate::sound::{Resampler, Ring, Sound, spread};

    pub struct Output<S> {
        _stream: cpal::Stream,
        ring: Arc<Mutex<Ring>>,
        resampler: Resampler,
        sound: Sound<S>,
        fresh: fn() -> Option<Sound<S>>,
        gain: f32,
    }

    impl<S> Output<S> {
        pub fn open(sound: Sound<S>, fresh: fn() -> Option<Sound<S>>) -> Result<Self, String> {
            let device = cpal::default_host()
                .default_output_device()
                .ok_or("no output device")?;
            let supported = device.default_output_config().map_err(|e| e.to_string())?;
            let config = supported.config();
            let ring = Arc::new(Mutex::new(Ring::new(config.sample_rate)));
            let stream = match supported.sample_format() {
                SampleFormat::F32 => stream::<f32>(&device, config, ring.clone()),
                SampleFormat::I16 => stream::<i16>(&device, config, ring.clone()),
                SampleFormat::I32 => stream::<i32>(&device, config, ring.clone()),
                other => Err(format!("unsupported sample format {other}")),
            }?;
            stream.play().map_err(|e| e.to_string())?;
            Ok(Output {
                _stream: stream,
                ring,
                resampler: Resampler::new(sound.mixer.format().sample_rate(), config.sample_rate),
                sound,
                fresh,
                gain: 1.0,
            })
        }

        pub fn set_gain(&mut self, gain: f32) {
            self.gain = gain;
        }

        pub fn tick(&mut self, sim: &S, restarted: bool) {
            if restarted {
                if let Some(sound) = (self.fresh)() {
                    self.sound = sound;
                }
                self.ring().cut();
            }
            let block = (self.sound.render)(&mut self.sound.mixer, sim);
            let scale = self.gain / FULL_SCALE as f32;
            let frames = self.resampler.push(
                block
                    .frames
                    .iter()
                    .map(|frame| frame.map(|value| value as f32 * scale)),
            );
            let trim = {
                let mut ring = self.ring();
                ring.push(&frames);
                ring.trim()
            };
            self.resampler.set_trim(trim);
        }

        pub fn pause(&mut self) {
            self.ring().pause();
        }

        fn ring(&self) -> MutexGuard<'_, Ring> {
            self.ring.lock().unwrap_or_else(PoisonError::into_inner)
        }
    }

    impl<S> Drop for Output<S> {
        fn drop(&mut self) {
            let ring = self.ring();
            println!(
                "audio: {} underruns, {} frames dropped",
                ring.underruns(),
                ring.dropped()
            );
        }
    }

    fn stream<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        ring: Arc<Mutex<Ring>>,
    ) -> Result<cpal::Stream, String> {
        let channels = usize::from(config.channels.max(1));
        let mut reported = false;
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _| {
                    let mut ring = ring.lock().unwrap_or_else(PoisonError::into_inner);
                    for samples in data.chunks_mut(channels) {
                        let frame = ring.pop();
                        for (channel, sample) in samples.iter_mut().enumerate() {
                            *sample = T::from_sample(spread(frame, channel, channels));
                        }
                    }
                },
                move |error| {
                    if !reported {
                        reported = true;
                        tell(format!("audio stream: {error}"));
                    }
                },
                None,
            )
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(any(windows, all(target_os = "linux", feature = "alsa"))))]
mod output {
    use std::marker::PhantomData;

    use crate::sound::Sound;

    pub struct Output<S>(PhantomData<S>);

    impl<S> Output<S> {
        pub fn open(_sound: Sound<S>, _fresh: fn() -> Option<Sound<S>>) -> Result<Self, String> {
            Err("this build has no audio output (on Linux build with --features alsa)".to_string())
        }

        pub fn set_gain(&mut self, _gain: f32) {}

        pub fn tick(&mut self, _sim: &S, _restarted: bool) {}

        pub fn pause(&mut self) {}
    }
}

pub struct Audio<S>(Option<output::Output<S>>);

impl<S> Audio<S> {
    pub fn set_gain(&mut self, gain: f32) {
        if let Some(output) = &mut self.0 {
            output.set_gain(gain);
        }
    }

    pub fn open(mute: bool, fresh: fn() -> Option<Sound<S>>) -> Self {
        if mute {
            return Audio(None);
        }
        let Some(sound) = fresh() else {
            return Audio(None);
        };
        match output::Output::open(sound, fresh) {
            Ok(output) => Audio(Some(output)),
            Err(error) => {
                tell(format!(
                    "Playing without sound. Connect speakers or headphones and start the game again.\n\
                     Details: {error}"
                ));
                Audio(None)
            }
        }
    }

    pub fn tick(&mut self, sim: &S, restarted: bool) {
        if let Some(output) = &mut self.0 {
            output.tick(sim, restarted);
        }
    }

    pub fn pause(&mut self) {
        if let Some(output) = &mut self.0 {
            output.pause();
        }
    }
}
