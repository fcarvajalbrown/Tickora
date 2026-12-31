use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

use tickora_assets::{AssetPath, AssetSet};
use tickora_audio::{
    Attenuation, AudioFormat, Envelope, MixGraph, Mixer, Pick, Score, SoundBank, SoundDef, SoundId,
    SubmixDef, SubmixId, Variation,
};
use tickora_audio::graph::{EFFECTS, VOICES};
use tickora_audio::music::MUSIC;
use tickora_core::fx::Fx;
use tickora_objects::ticks_of_samples;

use crate::assets;
use crate::level::Rules;

const EVERYWHERE: i32 = 0;

const ONCE: [&str; 5] = ["step_walk", "step_run", "lamp", "caught", "escaped"];
const MADE_BY_THE_PLAYER: [&str; 3] = ["step_walk", "step_run", "lamp"];
const PLACED_REACHES: [i32; 5] = [EVERYWHERE, 600, 1_200, 2_400, 4_800];
const LOOPS: [&str; 1] = ["cellar"];

struct Heard {
    rules: Arc<SoundBank>,
    assets: Arc<AssetSet>,
    bank: Arc<SoundBank>,
}

thread_local! {
    static HEARD: RefCell<Option<Heard>> = const { RefCell::new(None) };
}

pub fn heard(rules: &Rules) -> Arc<SoundBank> {
    let assets = assets::now();
    if Arc::ptr_eq(&assets, &rules.assets) {
        return rules.bank.clone();
    }
    HEARD.with_borrow_mut(|heard| {
        let known = heard.take().filter(|known| {
            Arc::ptr_eq(&known.rules, &rules.bank) && Arc::ptr_eq(&known.assets, &assets)
        });
        let known = known.unwrap_or_else(|| Heard {
            rules: rules.bank.clone(),
            bank: Arc::new(rules.bank.sounding_like(&bank(&assets))),
            assets,
        });
        let bank = known.bank.clone();
        *heard = Some(known);
        bank
    })
}

pub fn bank(assets: &AssetSet) -> SoundBank {
    let once = ONCE.map(|name| (name, Envelope::default()));
    let fades = Envelope {
        attack: 4_800,
        release: 9_600,
        duration: 0,
    };
    let loops = LOOPS.map(|name| (name, fades));
    let mut bank = SoundBank::new();
    let own = once.into_iter().chain(loops);
    let mut sounds: Vec<(String, &str, i32, Envelope)> = own
        .map(|(name, envelope)| (name.to_string(), name, EVERYWHERE, envelope))
        .collect();
    for recording in assets.sounds.keys() {
        for reach in PLACED_REACHES {
            for (is_loop, envelope) in [(false, Envelope::default()), (true, fades)] {
                sounds.push((
                    placed_name(recording, reach, is_loop),
                    recording,
                    reach,
                    envelope,
                ));
            }
        }
    }
    let graph = graph();
    let group = |name: &str| graph.id(name).expect("the graph has every group");
    let effects = group(EFFECTS);
    let voices = group(VOICES);
    let spoken: Vec<_> = sounds
        .iter()
        .filter(|(name, recording, ..)| name != recording)
        .map(|(name, recording, reach, envelope)| {
            (spoken_name(name), *recording, *reach, *envelope)
        })
        .collect();
    let groups = [(sounds, effects), (spoken, voices)];
    for (sounds, submix) in groups {
        for (name, recording, reach, envelope) in sounds {
            add(&mut bank, assets, &name, recording, reach, envelope, submix)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        }
    }
    bank
}

fn graph() -> MixGraph {
    let groups = [MUSIC, EFFECTS, VOICES].map(|name| SubmixDef {
        name: name.to_string(),
        parent: tickora_audio::graph::MASTER.to_string(),
        gain: Fx::ONE,
    });
    MixGraph::new(Fx::ONE, &groups).expect("every group feeds the master")
}

fn spoken_name(placed: &str) -> String {
    format!("{placed}, spoken")
}

fn placed_name(recording: &str, reach: i32, is_loop: bool) -> String {
    let way = if is_loop { "around" } else { "once" };
    format!("{recording}, {way}, {reach} cm")
}

fn stem(file: &str) -> Option<&str> {
    Path::new(file).file_stem()?.to_str()
}

pub fn placed(bank: &SoundBank, file: &str, reach: Fx, is_loop: bool) -> Option<SoundId> {
    bank.id(&name_at(file, reach, is_loop)?)
}

pub fn spoken(bank: &SoundBank, file: &str, reach: Fx, is_loop: bool) -> Option<SoundId> {
    bank.id(&spoken_name(&name_at(file, reach, is_loop)?))
}

fn name_at(file: &str, reach: Fx, is_loop: bool) -> Option<String> {
    let [.., farthest] = PLACED_REACHES;
    let mut reaches = PLACED_REACHES.into_iter();
    let reach = reaches.find(|it| Fx::from_int(*it) >= reach);
    Some(placed_name(
        stem(file)?,
        reach.unwrap_or(farthest),
        is_loop,
    ))
}

fn add(
    bank: &mut SoundBank,
    assets: &AssetSet,
    name: &str,
    recording: &str,
    reach: i32,
    envelope: Envelope,
    submix: SubmixId,
) -> Result<(), String> {
    let source = assets.sound_or_silence(recording, Pick::NoRepeats(1));
    let steps = name.contains("step");
    let variation = Variation {
        gain: if steps {
            (Fx::from_ratio(4, 5), Fx::ONE)
        } else {
            (Fx::ONE, Fx::ONE)
        },
        pitch: if steps {
            (Fx::from_ratio(19, 20), Fx::from_ratio(21, 20))
        } else {
            (Fx::ONE, Fx::ONE)
        },
    };
    let attenuation = if reach == EVERYWHERE {
        Attenuation::None
    } else {
        Attenuation::Linear {
            inner_radius: Fx::from_int(150),
            falloff_distance: Fx::from_int(reach - 150),
        }
    };
    let sound = SoundDef {
        source,
        envelope,
        variation,
        attenuation,
        submix,
    };
    let id = bank.add(name, sound)?;
    if MADE_BY_THE_PLAYER.contains(&name) {
        bank.set_echo(id, Fx::ONE);
    }
    Ok(())
}

pub fn music(file: &str) -> Option<Arc<Score>> {
    let file = AssetPath::new(file).ok()?;
    assets::now().music.get(&file).cloned()
}

pub fn ticks_of(assets: &AssetSet, file: &str) -> Option<u32> {
    let recording = assets.recordings(stem(file)?).ok()?.into_iter().next()?;
    ticks_of_samples(recording.samples.len(), recording.rate)
}

pub fn mixer() -> Mixer {
    let bank = Arc::new(bank(&assets::now()));
    Mixer::new(AudioFormat::DEFAULT, bank, graph())
        .expect("every sound feeds a group of the graph")
        .ramped()
}
