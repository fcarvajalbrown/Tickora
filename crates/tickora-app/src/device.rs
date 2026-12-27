use crate::report::tell;
use crate::sound::Sound;

#[cfg(any(windows, all(target_os = "linux", feature = "alsa")))]
mod output {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    use tickora_audio::Source;
    use tickora_audio::format::FULL_SCALE;

    use crate::feed::{Feed, Playing, feed};
    use crate::report::tell;
    use crate::sound::{Resampler, Sound, played_at, spread};
    use crate::unheard::Ear;

    pub struct Output<S> {
        _stream: cpal::Stream,
        feed: Feed,
        resampler: Resampler,
        sound: Sound<S>,
        fresh: fn() -> Option<Sound<S>>,
        gain: f32,
        device: String,
        rate: u32,
    }

    impl<S> Output<S> {
        pub fn open(
            sound: Sound<S>,
            fresh: fn() -> Option<Sound<S>>,
            ear: Option<Ear>,
        ) -> Result<Self, String> {
            let device = cpal::default_host()
                .default_output_device()
                .ok_or("no output device")?;
            let supported = device.default_output_config().map_err(|e| e.to_string())?;
            let config = supported.config();
            let (feed, playing) = feed(config.sample_rate);
            let stream = match supported.sample_format() {
                SampleFormat::F32 => stream::<f32>(&device, config, playing, ear),
                SampleFormat::I16 => stream::<i16>(&device, config, playing, ear),
                SampleFormat::I32 => stream::<i32>(&device, config, playing, ear),
                other => Err(format!("unsupported sample format {other}")),
            }?;
            stream.play().map_err(|e| e.to_string())?;
            Ok(Output {
                _stream: stream,
                feed,
                resampler: Resampler::new(sound.mixer.format().sample_rate(), config.sample_rate),
                sound,
                fresh,
                gain: 1.0,
                rate: config.sample_rate,
                device: format!(
                    "{} channels at {} Hz as {}",
                    config.channels,
                    config.sample_rate,
                    supported.sample_format()
                ),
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
                self.feed.cut();
            }
            let block = (self.sound.render)(&mut self.sound.mixer, sim);
            let scale = self.gain / FULL_SCALE as f32;
            let frames = self.resampler.push(
                block
                    .frames
                    .iter()
                    .map(|frame| frame.map(|value| value as f32 * scale)),
            );
            let trim = self.feed.push(&frames);
            self.resampler.set_trim(trim);
        }

        pub fn pause(&mut self) {
            self.feed.pause();
        }

        pub fn device(&self) -> &str {
            &self.device
        }

        pub fn rate(&self) -> u32 {
            self.rate
        }

        pub fn waiting(&self) -> usize {
            self.feed.waiting()
        }

        pub fn underruns(&self) -> u64 {
            self.feed.underruns()
        }

        pub fn dropped(&self) -> u64 {
            self.feed.dropped()
        }
    }

    impl<S> Drop for Output<S> {
        fn drop(&mut self) {
            println!(
                "audio: {} underruns, {} frames dropped",
                self.underruns(),
                self.dropped()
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
        mut playing: Playing,
        mut ear: Option<Ear>,
    ) -> Result<cpal::Stream, String> {
        blocks_out(device, config, move |data: &mut [T], channels| {
            fill(data, channels, &mut playing, ear.as_mut());
        })
    }

    fn fill<T: SizedSample + FromSample<f32>>(
        data: &mut [T],
        channels: usize,
        playing: &mut Playing,
        ear: Option<&mut Ear>,
    ) {
        let Some(ear) = ear else {
            playing.take_what_was_sent();
            write(data, channels, || playing.pop());
            playing.tell();
            return;
        };
        ear.begin();
        playing.take_what_was_sent();
        write(data, channels, || ear.keep(playing.pop()));
        playing.tell();
        let is_sound = |sample: &&T| **sample != T::EQUILIBRIUM;
        ear.end(data.iter().filter(is_sound).count());
    }

    fn write<T: SizedSample + FromSample<f32>>(
        data: &mut [T],
        channels: usize,
        mut next: impl FnMut() -> [f32; 2],
    ) {
        for samples in data.chunks_mut(channels) {
            let frame = next();
            for (channel, sample) in samples.iter_mut().enumerate() {
                *sample = T::from_sample(spread(frame, channel, channels));
            }
        }
    }

    fn frames_out<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        mut next: impl FnMut() -> [f32; 2] + Send + 'static,
    ) -> Result<cpal::Stream, String> {
        blocks_out(device, config, move |data: &mut [T], channels| {
            write(data, channels, &mut next);
        })
    }

    fn blocks_out<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        mut fill: impl FnMut(&mut [T], usize) + Send + 'static,
    ) -> Result<cpal::Stream, String> {
        let channels = usize::from(config.channels.max(1));
        let mut reported = false;
        device
            .build_output_stream(
                config,
                move |data: &mut [T], _| fill(data, channels),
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

    #[cfg(test)]
    mod tests {
        use super::*;

        const CHANNELS: usize = 2;

        fn is_sound_in_a_block<T: SizedSample + FromSample<f32>>(ear: Option<&mut Ear>) -> bool {
            let (mut feed, mut playing) = feed(1_000);
            feed.push(&[[0.5, -0.5]; 80]);
            let mut data = [T::from_sample(0.25); 60 * CHANNELS];
            fill(&mut data, CHANNELS, &mut playing, ear);
            data.iter().any(|sample| *sample != T::EQUILIBRIUM)
        }

        #[test]
        fn nothing_of_what_an_ear_keeps_reaches_the_device() {
            assert!(is_sound_in_a_block::<f32>(None));
            assert!(!is_sound_in_a_block::<f32>(Some(&mut Ear::default())));
            assert!(!is_sound_in_a_block::<i16>(Some(&mut Ear::default())));
            assert!(!is_sound_in_a_block::<i32>(Some(&mut Ear::default())));
        }
    }
}

#[cfg(not(any(windows, all(target_os = "linux", feature = "alsa"))))]
mod output {
    use std::marker::PhantomData;

    use crate::sound::Sound;
    use crate::unheard::Ear;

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
        pub fn open(
            _sound: Sound<S>,
            _fresh: fn() -> Option<Sound<S>>,
            _ear: Option<Ear>,
        ) -> Result<Self, String> {
            Err("this build has no audio output (on Linux build with --features alsa)".to_string())
        }

        pub fn set_gain(&mut self, _gain: f32) {}

        pub fn tick(&mut self, _sim: &S, _restarted: bool) {}

        pub fn pause(&mut self) {}

        pub fn device(&self) -> &str {
            ""
        }

        pub fn rate(&self) -> u32 {
            0
        }

        pub fn waiting(&self) -> usize {
            0
        }

        pub fn underruns(&self) -> u64 {
            0
        }

        pub fn dropped(&self) -> u64 {
            0
        }
    }
}

pub(crate) use output::Output;
pub use output::Preview;

pub struct Audio<S>(Option<Output<S>>);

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
        match Output::open(sound, fresh, None) {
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
