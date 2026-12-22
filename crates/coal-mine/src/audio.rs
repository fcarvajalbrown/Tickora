use tickora_mine::Mine;

#[cfg(any(windows, all(target_os = "linux", feature = "alsa")))]
mod device {
    use std::sync::{Arc, Mutex, PoisonError};

    use coal_mine::sound::{Resampler, Ring, spread};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, SampleFormat, SizedSample};
    use tickora_audio::Mixer;
    use tickora_audio::format::FULL_SCALE;
    use tickora_mine::{Mine, sounds};

    pub struct Output {
        _stream: cpal::Stream,
        ring: Arc<Mutex<Ring>>,
        resampler: Resampler,
        mixer: Mixer,
        gain: f32,
    }

    impl Output {
        pub fn open() -> Result<Self, String> {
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
            let mixer = sounds::mixer();
            Ok(Output {
                _stream: stream,
                ring,
                resampler: Resampler::new(mixer.format().sample_rate(), config.sample_rate),
                mixer,
                gain: 1.0,
            })
        }

        pub fn set_gain(&mut self, gain: f32) {
            self.gain = gain;
        }

        pub fn tick(&mut self, mine: &Mine, restarted: bool) {
            if restarted {
                self.mixer = sounds::mixer();
            }
            let block = self.mixer.render(mine.world());
            let scale = self.gain / FULL_SCALE as f32;
            let frames = self.resampler.push(
                block
                    .frames
                    .iter()
                    .map(|frame| frame.map(|value| value as f32 * scale)),
            );
            self.ring
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(&frames);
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
                        eprintln!("audio stream: {error}");
                    }
                },
                None,
            )
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(any(windows, all(target_os = "linux", feature = "alsa"))))]
mod device {
    use tickora_mine::Mine;

    pub struct Output;

    impl Output {
        pub fn open() -> Result<Self, String> {
            Err("this build has no audio output (on Linux build with --features alsa)".to_string())
        }

        pub fn set_gain(&mut self, _gain: f32) {}

        pub fn tick(&mut self, _mine: &Mine, _restarted: bool) {}
    }
}

pub struct Audio(Option<device::Output>);

impl Audio {
    pub fn set_gain(&mut self, gain: f32) {
        if let Some(output) = &mut self.0 {
            output.set_gain(gain);
        }
    }

    pub fn open(mute: bool) -> Self {
        if mute {
            return Audio(None);
        }
        match device::Output::open() {
            Ok(output) => Audio(Some(output)),
            Err(error) => {
                eprintln!("running without sound: {error}");
                Audio(None)
            }
        }
    }

    pub fn tick(&mut self, mine: &Mine, restarted: bool) {
        if let Some(output) = &mut self.0 {
            output.tick(mine, restarted);
        }
    }
}
