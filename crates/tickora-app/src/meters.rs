use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tickora_audio::SoundEmitter;
use tickora_core::ecs::{Component, EcsError, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_project::{Effect, Hundredths, Meter, Meters, OnScreen, Show};
use tickora_render::Post;

use crate::canvas::Canvas;
use crate::paint::{PLATE, TEXT, faded};

const FINE: i64 = 1_000;
const PART_OF_THE_GAP: i64 = 20;
const LEAST_STEP: i64 = 2 * FINE;
const STAYS_FOR: u32 = 90;
const FADES_FOR: u32 = 30;
const FULL_STRENGTH: i64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ShownMeter {
    wanted: i64,
    value: i64,
    still_for: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownMeters(BTreeMap<String, ShownMeter>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MeterVoice {
    pub meter: String,
    pub number: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voice<'a> {
    pub of: MeterVoice,
    pub file: &'a str,
    pub gain: Fx,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Felt {
    pub dark_edges: f32,
    pub grain: f32,
    pub less_colour: f32,
}

fn fine(value: Hundredths) -> i64 {
    value.count() * FINE
}

fn strength(show: &Show, value: i64) -> Fx {
    let (from, to) = (fine(show.from), fine(show.to));
    let full = (to - from).abs();
    let along = ((value - from) * (to - from).signum()).clamp(0, full);
    Fx::from_ratio(along, full) * Fx::from_ratio(show.strength.count(), FULL_STRENGTH)
}

impl ShownMeter {
    fn at(value: i64) -> ShownMeter {
        ShownMeter {
            wanted: value,
            value,
            still_for: STAYS_FOR + FADES_FOR,
        }
    }

    fn follow(&mut self, wanted: i64) {
        self.still_for = if wanted == self.wanted {
            (self.still_for + 1).min(STAYS_FOR + FADES_FOR)
        } else {
            0
        };
        self.wanted = wanted;
        let gap = wanted - self.value;
        let step = (gap.abs() / PART_OF_THE_GAP).max(LEAST_STEP);
        self.value += step.min(gap.abs()) * gap.signum();
    }

    fn opacity(&self, meter: &Meter) -> f64 {
        match meter.on_screen {
            OnScreen::Never => 0.0,
            OnScreen::Always => 1.0,
            OnScreen::WhenItMoves => {
                let left = (STAYS_FOR + FADES_FOR).saturating_sub(self.still_for);
                (f64::from(left) / f64::from(FADES_FOR)).min(1.0)
            }
        }
    }

    fn share(&self, meter: &Meter) -> f64 {
        let (from, to) = (fine(meter.from), fine(meter.to));
        ((self.value - from) as f64 / (to - from) as f64).clamp(0.0, 1.0)
    }
}

impl ShownMeters {
    pub fn follow(&mut self, name: &str, value: Hundredths) {
        let wanted = fine(value);
        match self.0.get_mut(name) {
            Some(shown) => shown.follow(wanted),
            None => {
                self.0.insert(name.to_string(), ShownMeter::at(wanted));
            }
        }
    }

    fn with<'a>(
        &'a self,
        meters: &'a Meters,
    ) -> impl Iterator<Item = (&'a String, &'a Meter, &'a ShownMeter)> {
        let all = meters.iter();
        all.filter_map(move |(name, meter)| Some((name, meter, self.0.get(name)?)))
    }

    pub fn felt(&self, meters: &Meters) -> Felt {
        let mut felt = Felt::default();
        for (_, meter, shown) in self.with(meters) {
            for show in &meter.shows {
                let strongest = match show.effect {
                    Effect::DarkEdges => &mut felt.dark_edges,
                    Effect::Grain => &mut felt.grain,
                    Effect::LessColour => &mut felt.less_colour,
                    Effect::Sound => continue,
                };
                *strongest = strongest.max(strength(show, shown.value).to_f32());
            }
        }
        felt
    }

    pub fn voices<'a>(&self, meters: &'a Meters) -> Vec<Voice<'a>> {
        let mut voices = Vec::new();
        for (name, meter) in meters.iter() {
            let Some(shown) = self.0.get(name) else {
                continue;
            };
            for (number, show) in (0..).zip(&meter.shows) {
                if show.effect == Effect::Sound {
                    voices.push(Voice {
                        of: MeterVoice {
                            meter: name.clone(),
                            number,
                        },
                        file: &show.file,
                        gain: strength(show, shown.value),
                    });
                }
            }
        }
        voices
    }

    pub fn draw(&self, canvas: &mut Canvas, meters: &Meters) {
        let metrics = canvas.metrics();
        let unit = metrics.unit as i32;
        let (width, thick) = (unit / 4, (unit / 90).max(2));
        let edge = (thick / 3).max(1);
        let left = metrics.margin / 2;
        let mut top = metrics.margin / 2;
        for (_, meter, shown) in self.with(meters) {
            let opacity = shown.opacity(meter);
            if opacity <= 0.0 {
                continue;
            }
            let filled = (f64::from(width) * shown.share(meter)).round() as i32;
            let (right, bottom) = (left + width, top + thick);
            canvas.fill(
                (left - edge, top - edge),
                (right + edge, bottom + edge),
                faded(PLATE, opacity),
            );
            canvas.fill((left, top), (left + filled, bottom), faded(TEXT, opacity));
            top = bottom + thick * 2;
        }
    }
}

pub fn register(world: &mut World) {
    world.register::<ShownMeters>();
    world.register::<MeterVoice>();
}

fn who_voices(world: &World, wanted: &MeterVoice) -> Option<Entity> {
    let voiced = world.query::<MeterVoice>();
    let same = voiced.into_iter().find(|(_, of)| *of == wanted);
    same.map(|(entity, _)| entity)
}

pub fn show(
    world: &mut World,
    player: Entity,
    meters: &Meters,
    value: impl Fn(&str) -> Option<Hundredths>,
    mut emitter: impl FnMut(&str) -> Option<SoundEmitter>,
) -> Result<(), EcsError> {
    let Some(shown) = world.get_mut::<ShownMeters>(player) else {
        return Ok(());
    };
    for (name, _) in meters.iter() {
        if let Some(value) = value(name) {
            shown.follow(name, value);
        }
    }
    for voice in shown.voices(meters) {
        match who_voices(world, &voice.of) {
            Some(entity) if voice.gain > Fx::ZERO => {
                if let Some(sounding) = world.get_mut::<SoundEmitter>(entity) {
                    sounding.gain = voice.gain;
                }
            }
            Some(entity) => {
                world.despawn(entity);
            }
            None if voice.gain > Fx::ZERO => {
                if let Some(mut sounding) = emitter(voice.file) {
                    sounding.gain = voice.gain;
                    let entity = world.spawn();
                    world.insert(entity, sounding)?;
                    world.insert(entity, voice.of)?;
                }
            }
            None => {}
        }
    }
    Ok(())
}

pub fn silence(world: &mut World) {
    let voiced = world.query::<MeterVoice>().into_iter();
    let voiced: Vec<Entity> = voiced.map(|(entity, _)| entity).collect();
    for entity in voiced {
        world.despawn(entity);
    }
}

impl Felt {
    pub fn change(&self, post: &mut Post) {
        post.vignette = post.vignette.max(self.dark_edges);
        post.grain = post.grain.max(self.grain);
        post.saturation *= 1.0 - self.less_colour;
    }
}

impl Component for ShownMeters {
    const NAME: &'static str = "shown_meters";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.0.len() as u64);
        for (name, shown) in &self.0 {
            hasher.write_len_prefixed(name.as_bytes());
            hasher.write_i64(shown.wanted);
            hasher.write_i64(shown.value);
            hasher.write_u32(shown.still_for);
        }
    }

    fn fields(&self) -> Fields {
        let shown = self.0.iter();
        let shown: Vec<String> = shown
            .map(|(name, shown)| {
                let value = Hundredths::new(shown.value / FINE).unwrap_or_default();
                format!("{name} {value}")
            })
            .collect();
        vec![("values", FieldValue::Text(shown.join(", ")))]
    }
}

impl Component for MeterVoice {
    const NAME: &'static str = "meter_voice";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.meter.as_bytes());
        hasher.write_u32(self.number);
    }

    fn fields(&self) -> Fields {
        vec![
            ("meter", FieldValue::Text(self.meter.clone())),
            ("number", FieldValue::Int(i64::from(self.number))),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "fear";

    fn show(effect: Effect, from: i16, to: i16, strength: i16) -> Show {
        let file = if effect == Effect::Sound {
            "audio/heart.wav"
        } else {
            ""
        };
        Show {
            effect,
            file: file.to_string(),
            from: Hundredths::whole(from),
            to: Hundredths::whole(to),
            strength: Hundredths::whole(strength),
        }
    }

    fn meters(on_screen: OnScreen, shows: Vec<Show>) -> Meters {
        let mut meter = Meter::new("Fear");
        meter.shows = shows;
        meter.on_screen = on_screen;
        let mut meters = Meters::default();
        meters.add(NAME, meter).unwrap();
        meters
    }

    fn at(value: i16) -> ShownMeters {
        let mut shown = ShownMeters::default();
        shown.follow(NAME, Hundredths::whole(value));
        shown
    }

    #[test]
    fn an_effect_grows_between_its_two_numbers_up_or_down_and_stops_at_its_strength() {
        let fear = meters(OnScreen::Never, vec![show(Effect::DarkEdges, 20, 100, 50)]);
        let edges = |value| at(value).felt(&fear).dark_edges;
        assert_eq!([0, 20, 60, 100].map(edges), [0.0, 0.0, 0.25, 0.5]);
        let air = meters(OnScreen::Never, vec![show(Effect::LessColour, 40, 0, 100)]);
        let less = |value| at(value).felt(&air).less_colour;
        assert_eq!([100, 40, 20, 0].map(less), [0.0, 0.0, 0.5, 1.0]);
    }

    #[test]
    fn the_strongest_of_two_counts_and_the_look_of_the_level_is_kept() {
        let both = meters(
            OnScreen::Never,
            vec![
                show(Effect::Grain, 0, 100, 20),
                show(Effect::Grain, 0, 100, 40),
                show(Effect::DarkEdges, 0, 100, 30),
                show(Effect::LessColour, 0, 100, 50),
            ],
        );
        let mut post = Post {
            vignette: 0.6,
            saturation: 0.8,
            ..Post::default()
        };
        at(100).felt(&both).change(&mut post);
        assert!((post.grain - 0.4).abs() < 1e-6);
        assert_eq!(post.vignette, 0.6);
        assert!((post.saturation - 0.4).abs() < 1e-6);
        let mut untouched = Post::default();
        at(0).felt(&both).change(&mut untouched);
        assert_eq!(untouched, Post::default());
    }

    #[test]
    fn a_jump_of_the_meter_is_followed_smoothly_and_reached_exactly() {
        let fear = meters(OnScreen::Never, vec![show(Effect::Sound, 0, 100, 100)]);
        let mut shown = at(0);
        let loudness = |shown: &ShownMeters| shown.voices(&fear)[0].gain.to_f64();
        let mut before = loudness(&shown);
        let mut ticks = 0;
        while before < 1.0 {
            shown.follow(NAME, Hundredths::whole(100));
            let now = loudness(&shown);
            assert!(now > before && now - before < 0.051, "{before} {now}");
            before = now;
            ticks += 1;
        }
        assert!((30..240).contains(&ticks), "{ticks}");
    }

    #[test]
    fn a_meter_is_drawn_only_as_its_file_says() {
        let drawn = |on_screen, shown: &ShownMeters| {
            let mut canvas = Canvas::new(1280, 720);
            shown.draw(&mut canvas, &meters(on_screen, Vec::new()));
            assert_eq!(canvas.spilled, 0);
            canvas.rects
        };
        let mut shown = at(50);
        assert!(drawn(OnScreen::Never, &shown).is_empty());
        assert!(drawn(OnScreen::WhenItMoves, &shown).is_empty());
        let bar = drawn(OnScreen::Always, &shown);
        assert_eq!(bar.len(), 2);
        assert_eq!(bar[1].x1 - bar[1].x0, 720 / 4 / 2);
        shown.follow(NAME, Hundredths::whole(51));
        assert_eq!(drawn(OnScreen::WhenItMoves, &shown).len(), 2);
        for _ in 0..STAYS_FOR + FADES_FOR {
            shown.follow(NAME, Hundredths::whole(51));
        }
        assert!(drawn(OnScreen::WhenItMoves, &shown).is_empty());
        assert!(drawn(OnScreen::Never, &shown).is_empty());
    }
}
