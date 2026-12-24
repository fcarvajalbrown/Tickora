use std::io::Cursor;
use std::sync::Arc;

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::format::{BITS_PER_SAMPLE, MAX_SAMPLE};
use crate::resample::resample;
use crate::wav::{READ_SAMPLE_RATE, READ_SAMPLE_RATES, Recording, ends_early, read_recording};

pub const ENDINGS: [&str; 5] = ["wav", "ogg", "oga", "mp3", "flac"];
pub const MOST_SECONDS: usize = 30 * 60;
const RATES: std::ops::RangeInclusive<u32> = 1_000..=768_000;
const TO_24_BITS: u32 = 32 - BITS_PER_SAMPLE as u32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub recording: Recording,
    pub faults: Vec<String>,
    pub dropped: Vec<String>,
}

struct Decoded {
    channels: Vec<Vec<i32>>,
    count: usize,
    rate: u32,
    damaged: usize,
}

pub fn import(bytes: Vec<u8>, ending: &str) -> Result<Imported, String> {
    if let Ok(recording) = read_recording(&bytes)
        && !recording.samples.is_empty()
    {
        return Ok(Imported {
            recording,
            faults: Vec::new(),
            dropped: Vec::new(),
        });
    }
    let mut faults = Vec::new();
    if ends_early(&bytes) {
        faults.push("ends early; only what is there is played".to_string());
    }
    let decoded = decode(bytes, ending)?;
    let mut dropped = Vec::new();
    if decoded.count > 2 {
        dropped.push(format!(
            "has {} channels; only front left and front right are played",
            decoded.count
        ));
    }
    if decoded.damaged > 0 {
        faults.push(format!(
            "has {} damaged parts, which are left out",
            decoded.damaged
        ));
    }
    let rate = if READ_SAMPLE_RATES.contains(&decoded.rate) {
        decoded.rate
    } else {
        READ_SAMPLE_RATE
    };
    let mut channels = decoded
        .channels
        .into_iter()
        .map(|channel| Arc::from(resample(&channel, decoded.rate, rate)));
    let samples: Arc<[i32]> = channels.next().ok_or("has no channels")?;
    let right = channels.next().filter(|right| *right != samples);
    Ok(Imported {
        recording: Recording {
            samples,
            right,
            rate,
        },
        faults,
        dropped,
    })
}

fn decode(bytes: Vec<u8>, ending: &str) -> Result<Decoded, String> {
    let unreadable = |error: Error| format!("cannot be read as a sound: {error}");
    let stream = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension(ending);
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| "is not a WAV, OGG Vorbis, MP3 or FLAC sound".to_string())?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("has no sound in it")?;
    let id = track.id;
    let settings = track
        .codec_params
        .as_ref()
        .and_then(|codec| codec.audio())
        .ok_or("does not say how its sound is stored")?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(settings, &AudioDecoderOptions::default())
        .map_err(|error| format!("holds a sound of a kind that is not read: {error}"))?;
    let mut decoded = Decoded {
        channels: Vec::new(),
        count: 0,
        rate: 0,
        damaged: 0,
    };
    let mut planes: Vec<Vec<i32>> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) | Err(Error::ResetRequired) => break,
            Err(Error::IoError(_) | Error::DecodeError(_)) if !decoded.is_empty() => {
                decoded.damaged += 1;
                break;
            }
            Err(error) => return Err(unreadable(error)),
        };
        if packet.track_id != id {
            continue;
        }
        let part = match decoder.decode(&packet) {
            Ok(part) => part,
            Err(Error::IoError(_) | Error::DecodeError(_)) => {
                decoded.damaged += 1;
                continue;
            }
            Err(error) => return Err(unreadable(error)),
        };
        if part.frames() == 0 {
            continue;
        }
        let (rate, count) = (part.spec().rate(), part.spec().channels().count());
        if decoded.is_empty() {
            if !RATES.contains(&rate) {
                return Err(format!("has a sample rate of {rate} Hz"));
            }
            (decoded.rate, decoded.count) = (rate, count);
            decoded.channels = vec![Vec::new(); count.min(2)];
        } else if (rate, count) != (decoded.rate, decoded.count) {
            return Err("changes its sample rate or channels on the way".to_string());
        }
        part.copy_to_vecs_planar(&mut planes);
        for (channel, plane) in decoded.channels.iter_mut().zip(&planes) {
            channel.extend(
                plane
                    .iter()
                    .map(|sample| (sample >> TO_24_BITS).max(-MAX_SAMPLE)),
            );
        }
        if decoded.channels[0].len() > MOST_SECONDS * rate as usize {
            return Err(format!("is longer than {} minutes", MOST_SECONDS / 60));
        }
    }
    if decoded.is_empty() {
        return Err("holds no samples".to_string());
    }
    Ok(decoded)
}

impl Decoded {
    fn is_empty(&self) -> bool {
        self.channels.first().is_none_or(Vec::is_empty)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(format: u16, rate: u32, channels: u16, bits: u16, data: &[u8]) -> Vec<u8> {
        let frame = channels * bits / 8;
        [
            &b"RIFF"[..],
            &(36 + data.len() as u32).to_le_bytes(),
            b"WAVEfmt ",
            &16u32.to_le_bytes(),
            &format.to_le_bytes(),
            &channels.to_le_bytes(),
            &rate.to_le_bytes(),
            &(rate * u32::from(frame)).to_le_bytes(),
            &frame.to_le_bytes(),
            &bits.to_le_bytes(),
            b"data",
            &(data.len() as u32).to_le_bytes(),
            data,
        ]
        .concat()
    }

    fn shorts(samples: &[i16]) -> Vec<u8> {
        samples.iter().flat_map(|s| s.to_le_bytes()).collect()
    }

    #[test]
    fn a_file_the_engine_already_reads_is_not_touched() {
        let bytes = wave(1, 24_000, 1, 16, &shorts(&[1, -1, 300]));
        let found = import(bytes.clone(), "wav").unwrap();
        assert_eq!(found.recording, read_recording(&bytes).unwrap());
        assert!(found.dropped.is_empty());
    }

    #[test]
    fn stereo_keeps_both_sides_apart_and_two_equal_sides_become_one() {
        let bytes = wave(1, 48_000, 2, 16, &shorts(&[1, -2, 3, -4]));
        let found = import(bytes, "wav").unwrap().recording;
        assert_eq!(found.samples[..], [256, 768]);
        assert_eq!(found.right.unwrap()[..], [-512, -1024]);
        let same = wave(1, 48_000, 2, 16, &shorts(&[1, 1, 3, 3]));
        assert_eq!(import(same, "wav").unwrap().recording.right, None);
    }

    #[test]
    fn every_bit_depth_lands_on_the_same_level() {
        let half = 1 << 22;
        let floats: Vec<u8> = [0.5f32; 8].iter().flat_map(|s| s.to_le_bytes()).collect();
        let cases = [
            (1, 8, vec![192u8; 8]),
            (1, 24, [0, 0, 0x40].repeat(8)),
            (1, 32, [0, 0, 0, 0x40].repeat(8)),
            (3, 32, floats),
        ];
        for (format, bits, data) in cases {
            let found = import(wave(format, 48_000, 1, bits, &data), "wav").unwrap();
            assert_eq!(found.recording.samples[..], [half; 8], "{bits} bits");
        }
    }

    #[test]
    fn another_sample_rate_becomes_48_khz_with_the_same_length_in_seconds() {
        let bytes = wave(1, 44_100, 2, 16, &shorts(&[500, -500].repeat(44_100)));
        let found = import(bytes, "wav").unwrap().recording;
        assert_eq!((found.rate, found.samples.len()), (48_000, 48_000));
        assert_eq!(found.samples[24_000], 500 << 8);
        assert_eq!(found.right.unwrap()[24_000], -500 << 8);
    }

    #[test]
    fn more_than_two_channels_keep_the_front_pair_and_say_so() {
        let bytes = wave(1, 48_000, 4, 16, &shorts(&[1, 2, 3, 4]));
        let found = import(bytes, "wav").unwrap();
        assert_eq!(found.recording.samples[..], [256]);
        assert!(found.dropped[0].contains("4 channels"), "{found:?}");
    }

    #[test]
    fn what_is_not_a_sound_is_refused_in_words() {
        for bytes in [&b""[..], b"no sound at all", b"RIFF\0\0\0\0WAVE"] {
            assert!(import(bytes.to_vec(), "ogg").is_err());
        }
        let empty = import(wave(1, 48_000, 2, 16, &[]), "wav").unwrap_err();
        assert!(!empty.is_empty());
    }
}
