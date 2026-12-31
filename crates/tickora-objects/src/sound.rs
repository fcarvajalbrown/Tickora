use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{Hearing, Location, Noise, hears};
use tickora_project::Object;

use crate::plan::Row;
use crate::progress::ObjectProgress;
use crate::stages::Objects;
use crate::volume::Volume;
use crate::waiting::TICKS_PER_SECOND;

const TICKS_OF_A_MISSING_SOUND: u32 = TICKS_PER_SECOND as u32;
const TICKS_A_LOOP_IS_READ: u32 = 5 * TICKS_PER_SECOND as u32;
const TICKS_BETWEEN_NOISES: u32 = TICKS_PER_SECOND as u32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundState {
    pub playing: bool,
    pub ticks_played: u32,
}

#[derive(Clone, Debug)]
pub(crate) struct SoundPlan {
    file: String,
    at: Location,
    volume: Fx,
    reach: Fx,
    is_loop: bool,
    loudness: Fx,
    length: u32,
    subtitle: String,
    is_speech: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playing<'a> {
    pub id: &'a str,
    pub file: &'a str,
    pub at: Location,
    pub volume: Fx,
    pub reach: Fx,
    pub is_loop: bool,
    pub ticks_played: u32,
    pub subtitle: &'a str,
    pub is_speech: bool,
}

impl Playing<'_> {
    pub fn is_read_at(&self, ear: Location) -> bool {
        let reach = Hearing { range: self.reach };
        let sound = Noise::new(self.at, Fx::ONE);
        let is_near = self.reach == Fx::ZERO || hears(&ear, &reach, &sound);
        let is_fresh = !self.is_loop || self.ticks_played <= TICKS_A_LOOP_IS_READ;
        !self.subtitle.is_empty() && is_near && is_fresh
    }
}

impl Component for SoundState {
    const NAME: &'static str = "placed_sound";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_bool(self.playing);
        hasher.write_u32(self.ticks_played);
    }

    fn fields(&self) -> Fields {
        vec![
            ("playing", FieldValue::Bool(self.playing)),
            ("ticks_played", FieldValue::Int(self.ticks_played.into())),
        ]
    }
}

impl SoundState {
    pub(crate) fn at_start(row: &Row) -> SoundState {
        SoundState {
            playing: row.flag("starts_playing"),
            ticks_played: 0,
        }
    }
}

impl SoundPlan {
    pub fn new(object: &Object, row: &Row, sound_ticks: &dyn Fn(&str) -> Option<u32>) -> SoundPlan {
        let file = row.text("sound");
        SoundPlan {
            at: Volume::place_of(object),
            volume: row.share("volume"),
            reach: row.number("reach").to_fx(),
            is_loop: row.flag("loop"),
            loudness: row.share("loudness"),
            length: sound_ticks(&file)
                .unwrap_or(TICKS_OF_A_MISSING_SOUND)
                .max(1),
            subtitle: row.text("subtitle"),
            is_speech: row.flag("speech"),
            file,
        }
    }

    fn is_over(&self, state: &SoundState) -> bool {
        state.playing && !self.is_loop && state.ticks_played >= self.length
    }
}

pub fn ticks_of_samples(samples: usize, samples_per_second: u32) -> Option<u32> {
    let ticks = (samples as u64)
        .checked_mul(TICKS_PER_SECOND as u64)?
        .div_ceil(u64::from(samples_per_second).max(1));
    u32::try_from(ticks).ok().filter(|ticks| *ticks > 0)
}

pub(crate) fn playing<'a>(world: &World, row: &'a Row, plan: &'a SoundPlan) -> Option<Playing<'a>> {
    let state = world.get::<SoundState>(row.entity?)?;
    (state.playing && row.is_on(world)).then_some(Playing {
        id: &row.id,
        file: &plan.file,
        at: plan.at,
        volume: plan.volume,
        reach: plan.reach,
        is_loop: plan.is_loop,
        ticks_played: state.ticks_played,
        subtitle: &plan.subtitle,
        is_speech: plan.is_speech,
    })
}

pub(crate) fn act(
    objects: &mut Objects,
    world: &mut World,
    row: &Row,
    plan: &SoundPlan,
    action: &str,
) -> bool {
    let state = row.entity.and_then(|it| world.get_mut::<SoundState>(it));
    let Some(state) = state else {
        return false;
    };
    let wanted = SoundState {
        playing: action == "play",
        ticks_played: 0,
    };
    let before = std::mem::replace(state, wanted);
    if plan.is_over(&before) {
        objects.raise(row, "finished", None);
    }
    before != wanted
}

pub(crate) fn step(objects: &mut Objects, world: &mut World, row: &Row, plan: &SoundPlan) {
    let state = row.entity.and_then(|it| world.get_mut::<SoundState>(it));
    let Some(state) = state.filter(|state| state.playing) else {
        return;
    };
    let played = state.ticks_played;
    if plan.is_over(state) {
        *state = SoundState::default();
        objects.raise(row, "finished", None);
        return;
    }
    state.ticks_played = played.saturating_add(1);
    if played == 0 {
        objects.raise(row, "started", None);
    }
    if played.is_multiple_of(TICKS_BETWEEN_NOISES) {
        objects.noise(plan.at, plan.loudness);
    }
}

pub(crate) fn keep(world: &World, row: &Row, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<SoundState>(it));
    if let Some(state) = state.filter(|state| **state != SoundState::at_start(row)) {
        (done.playing, done.ticks) = (Some(state.playing), state.ticks_played);
    }
}

pub(crate) fn lay(world: &mut World, row: &Row, plan: &SoundPlan, done: &ObjectProgress) {
    let state = row.entity.and_then(|it| world.get_mut::<SoundState>(it));
    if let (Some(state), Some(playing)) = (state, done.playing) {
        *state = SoundState {
            playing,
            ticks_played: if plan.is_loop {
                done.ticks
            } else {
                done.ticks.min(plan.length)
            },
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_lasts_until_its_last_sample_was_heard() {
        for (samples, rate, wanted) in [
            (48_000, 48_000, Some(60)),
            (48_001, 48_000, Some(61)),
            (1, 44_100, Some(1)),
            (0, 44_100, None),
            (usize::MAX, 1, None),
        ] {
            assert_eq!(ticks_of_samples(samples, rate), wanted);
        }
    }
}
