use std::collections::BTreeMap;

use tickora_assets::source::AssetSource;
use tickora_assets::{AssetPath, AssetSet, Pack, pack};
use tickora_audio::{ChangeOn, wav};
use tickora_core::fx::Fx;

const RATE: u32 = 48_000;
const FILE: &str = "music/below.music.json";
const WHOLE: &str = r#"{
  "format": "tickora-music",
  "beats_per_minute": 92.5,
  "beats_per_bar": 3,
  "change_on": "bar",
  "rises_after": 0,
  "rise": 0.5,
  "falls_after": 2,
  "fall": 8,
  "layers": [
    {"sound": "audio/low.wav", "calm": 60, "searched": 80, "hunted": 100},
    {"sound": "audio/hunt/drums.wav", "hunted": 90}
  ]
}"#;

fn path(text: &str) -> AssetPath {
    AssetPath::new(text).unwrap()
}

fn sound(frames: usize) -> Vec<u8> {
    wav::encode(RATE, &vec![[1 << 20, -(1 << 20)]; frames]).unwrap()
}

fn packed(music: &str) -> Pack {
    let files = BTreeMap::from([
        (path("manifest.json"), b"{}".to_vec()),
        (path("audio/low.wav"), sound(4_800)),
        (path("audio/short.wav"), sound(480)),
        (path("audio/hunt/drums.wav"), sound(4_800)),
        (path(FILE), music.as_bytes().to_vec()),
    ]);
    Pack::parse(pack::write(&files).unwrap()).unwrap()
}

fn refused(music: &str) -> String {
    let pack = packed(music);
    let source: &dyn AssetSource = &pack;
    let kept = AssetSet::load_what_works(source);
    assert!(kept.music.is_empty());
    assert_eq!(kept.sounds.len(), 3);
    let error = AssetSet::load(source).unwrap_err().to_string();
    assert!(error.contains(FILE), "{error}");
    error
}

#[test]
fn a_text_file_sets_the_layers_the_tempo_and_the_times() {
    let pack = packed(WHOLE);
    let set = AssetSet::load(&pack).unwrap();
    let def = set.music[&path(FILE)].def();
    assert_eq!(def.beats_per_minute, Fx::from_ratio(925, 10));
    assert_eq!((def.beats_per_bar, &def.change_on), (3, &ChangeOn::Bar));
    assert_eq!((def.rises_after_ms, def.rise_ms), (0, 500));
    assert_eq!((def.falls_after_ms, def.fall_ms), (2_000, 8_000));
    let volumes = |layer: usize| def.layers[layer].volumes.map(|it| it.to_f64());
    assert_eq!(
        volumes(0).map(|it| (it * 100.0).round()),
        [60.0, 80.0, 100.0]
    );
    assert_eq!(volumes(1).map(|it| (it * 100.0).round()), [0.0, 0.0, 90.0]);
    assert_eq!(def.layers[1].left.len(), 4_800);
    assert!(def.layers[1].left[100] > 0 && def.layers[1].right[100] < 0);
}

#[test]
fn a_short_file_takes_the_times_of_amnesia_and_changes_on_the_beat() {
    let short =
        r#"{"format": "tickora-music", "layers": [{"sound": "audio/low.wav", "calm": 50}]}"#;
    let set = AssetSet::load(&packed(short)).unwrap();
    let def = set.music[&path(FILE)].def();
    assert_eq!(def.change_on, ChangeOn::Beat);
    assert_eq!((def.rises_after_ms, def.rise_ms), (100, 1_500));
    assert_eq!((def.falls_after_ms, def.fall_ms), (1_200, 5_000));
}

#[test]
fn points_are_read_in_seconds() {
    let points = r#"{"format": "tickora-music", "change_on": "points", "points": [0.05, 0.025],
        "layers": [{"sound": "audio/low.wav", "calm": 50}]}"#;
    let set = AssetSet::load(&packed(points)).unwrap();
    let wanted = [5, 25].map(|part| Fx::from_ratio(part, if part == 5 { 100 } else { 1_000 }));
    let def = set.music[&path(FILE)].def();
    assert_eq!(def.change_on, ChangeOn::Points(wanted.to_vec()));
}

#[test]
fn a_mistake_in_the_file_is_named_and_the_rest_still_loads() {
    for (from, to, words) in [
        ("audio/low.wav", "audio/lost.wav", "audio/lost.wav"),
        ("audio/low.wav", "audio/short.wav", "equally long"),
        ("\"calm\"", "\"clam\"", "unknown \"clam\""),
        ("\"fall\"", "\"fell\"", "unknown \"fell\""),
        ("\"bar\"", "\"verse\"", "beat, bar or points"),
        ("\"bar\"", "\"points\"", "no \"points\""),
        ("92.5", "9000", "from 20 to 400"),
        ("\"rise\": 0.5", "\"rise\": -1", "from 0 to 60"),
        (
            "tickora-music",
            "tickora-song",
            "should be \"tickora-music\"",
        ),
    ] {
        assert!(WHOLE.contains(from), "{from}");
        let error = refused(&WHOLE.replacen(from, to, 1));
        assert!(error.contains(words), "{error}");
    }
}
