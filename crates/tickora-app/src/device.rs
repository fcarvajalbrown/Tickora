use crate::report::tell;
use crate::sound::Sound;

#[cfg(any(windows, all(target_os = "linux", feature = "alsa")))]
mod output {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    use tickora_audio::Source;
    use tickora_audio::format::FULL_SCALE;

    use crate::report::tell;
    use crate::sound::{Resampler, Ring, Sound, played_at, spread};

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

    pub struct Preview {
        _stream: cpal::Stream,
        left: Arc<AtomicUsize>,
    }

    impl Preview {
        pub fn play(source: &Source) -> Result<Self, String> {
            let device = cpal::default_host()
                .default_output_device()
                .ok_or("no output device")?;
            let supported = device.default_output_config().map_err(|e| e.to_string())?;
            let config = supported.config();
            let frames = played_at(source, config.sample_rate).ok_or("it holds no recording")?;
            let left = Arc::new(AtomicUsize::new(frames.len()));
            let heard = left.clone();
            let mut frames = frames.into_iter();
            let next = move || {
                heard.store(frames.len().saturating_sub(1), Ordering::Relaxed);
                frames.next().unwrap_or_default()
            };
            let stream = match supported.sample_format() {
                SampleFormat::F32 => frames_out::<f32>(&device, config, next),
                SampleFormat::I16 => frames_out::<i16>(&device, config, next),
                SampleFormat::I32 => frames_out::<i32>(&device, config, next),
                other => Err(format!("unsupported sample format {other}")),
            }?;
            stream.play().map_err(|e| e.to_string())?;
            Ok(Preview {
                _stream: stream,
                left,
            })
        }

        pub fn is_playing(&self) -> bool {
            self.left.load(Ordering::Relaxed) > 0
        }
    }

    fn stream<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        ring: Arc<Mutex<Ring>>,
    ) -> Result<cpal::Stream, String> {
        let next = move || ring.lock().unwrap_or_else(PoisonError::into_inner).pop();
        frames_out::<T>(device, config, next)
    }

    fn frames_out<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        mut next: impl FnMut() -> [f32; 2] + Send + 'static,
    ) -> Result<cpal::Stream, String> {
        let channels = usize::from(config.channels.max(1));
        let mut reported = false;
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _| {
                    for samples in data.chunks_mut(channels) {
                        let frame = next();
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

    pub struct Preview;

    impl Preview {
        pub fn play(_source: &tickora_audio::Source) -> Result<Self, String> {
            Err("this build has no audio output (on Linux build with --features alsa)".to_string())
        }

        pub fn is_playing(&self) -> bool {
            false
        }
    }

    impl<S> Output<S> {
        pub fn open(_sound: Sound<S>, _fresh: fn() -> Option<Sound<S>>) -> Result<Self, String> {
            Err("this build has no audio output (on Linux build with --features alsa)".to_string())
        }

        pub fn set_gain(&mut self, _gain: f32) {}

        pub fn tick(&mut self, _sim: &S, _restarted: bool) {}

        pub fn pause(&mut self) {}
    }
}

pub use output::Preview;

pub struct Audio<S>(Option<output::Output<S>>);

impl<S> Audio<S> {
    pub fn set_gain(&mut self, gain: f32) {
        if let Some(output) = &mut self.0 {
            output.set_gain(gain);
        }
    }

    pub fn silent() -> Self {
        Audio(None)
    }

    pub fn open(fresh: fn() -> Option<Sound<S>>) -> Self {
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
