use tickora_audio::import::import;

const FILES: [(&str, &[u8]); 3] = [
    ("ogg", include_bytes!("files/two_tones.ogg")),
    ("mp3", include_bytes!("files/two_tones.mp3")),
    ("flac", include_bytes!("files/two_tones.flac")),
];
const HALF_LEVEL: f64 = 0.5 * 8_388_608.0;

fn level_at(samples: &[i32], hz: f64) -> f64 {
    let middle = &samples[4_800..19_200];
    let [mut across, mut along] = [0.0, 0.0];
    for (at, sample) in middle.iter().enumerate() {
        let turn = std::f64::consts::TAU * hz * at as f64 / 48_000.0;
        across += f64::from(*sample) * turn.cos();
        along += f64::from(*sample) * turn.sin();
    }
    2.0 * across.hypot(along) / middle.len() as f64
}

#[test]
fn ogg_mp3_and_flac_become_48_khz_stereo_with_each_tone_on_its_side() {
    for (ending, bytes) in FILES {
        let found = import(bytes.to_vec(), ending).unwrap();
        assert!(found.dropped.is_empty(), "{ending}: {:?}", found.dropped);
        let (left, right) = (found.recording.samples, found.recording.right.unwrap());
        assert_eq!(found.recording.rate, 48_000, "{ending}");
        assert_eq!(left.len(), right.len(), "{ending}");
        assert!(
            left.len().abs_diff(24_000) < 1_300,
            "{ending}: {}",
            left.len()
        );
        for (side, own, other) in [(&left, 440.0, 880.0), (&right, 880.0, 440.0)] {
            let level = level_at(side, own) / HALF_LEVEL;
            assert!((level - 1.0).abs() < 0.06, "{ending} {own}: {level}");
            let leaked = level_at(side, other) / HALF_LEVEL;
            assert!(leaked < 0.02, "{ending} {other}: {leaked}");
        }
    }
}

#[test]
fn a_wrong_ending_does_not_matter_and_cut_or_changed_files_never_panic() {
    for (_, bytes) in FILES {
        assert!(import(bytes.to_vec(), "wav").is_ok());
        for part in 0..40 {
            let kept = bytes.len() * part / 40;
            let _ = import(bytes[..kept].to_vec(), "wav");
            let mut changed = bytes.to_vec();
            for byte in changed.iter_mut().skip(kept).step_by(97) {
                *byte = byte.wrapping_mul(31).wrapping_add(part as u8);
            }
            let _ = import(changed, "wav");
        }
    }
}
