use serde::{Deserialize, Serialize};
use tickora_core::ecs::{Component, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_project::{ANIMATIONS, AnimationWords};

use crate::drawn::Posed;
use crate::plan::Row;
use crate::progress::{ObjectProgress, share_of};
use crate::stages::Objects;
use crate::waiting::{TICKS_PER_SECOND, ticks};

const TICKS_OF_A_MISSING_ANIMATION: u32 = TICKS_PER_SECOND as u32;
const MOST_LAYERS: usize = 4;
const HALF_OF_THE_BITS: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimationLayer {
    pub number: u8,
    pub at: Fx,
    pub share: Fx,
    pub runs: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnimationState {
    pub layers: Vec<AnimationLayer>,
}

#[derive(Clone, Debug)]
struct Animation {
    name: String,
    is_loop: bool,
    speed: Fx,
    mark: Option<Fx>,
    length: Fx,
}

#[derive(Clone, Debug)]
pub(crate) struct AnimatedPlan {
    animations: [Animation; ANIMATIONS.len()],
    fade: Fx,
    begins_at: Fx,
    starts_playing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Passed {
    the_mark: bool,
    the_end: bool,
}

impl Component for AnimationState {
    const NAME: &'static str = "placed_animation";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u32(self.layers.len() as u32);
        for layer in &self.layers {
            hasher.write_u32(layer.number.into());
            layer.at.hash_into(hasher);
            layer.share.hash_into(hasher);
            hasher.write_bool(layer.runs);
        }
    }

    fn fields(&self) -> Fields {
        let newest = self.layers.last();
        let number = newest.map_or(0, |layer| i64::from(layer.number) + 1);
        vec![
            ("animation", FieldValue::Int(number)),
            ("at", FieldValue::Fx(newest.map_or(Fx::ZERO, |it| it.at))),
            (
                "playing",
                FieldValue::Bool(newest.is_some_and(|it| it.runs)),
            ),
            (
                "fading",
                FieldValue::Int(self.layers.len().saturating_sub(1) as i64),
            ),
        ]
    }
}

pub fn ticks_of_seconds(seconds: f32) -> Option<u32> {
    let ticks = (f64::from(seconds) * TICKS_PER_SECOND as f64).round();
    let range = 1.0..=f64::from(i32::MAX);
    range.contains(&ticks).then_some(ticks as u32)
}

fn whole(ticks: u32) -> Fx {
    Fx::from_int(i32::try_from(ticks).unwrap_or(i32::MAX))
}

fn round_again(at: Fx, length: Fx) -> Fx {
    Fx::from_raw(at.raw().rem_euclid(length.raw()))
}

fn a_share_of_its_own(id: &str) -> Fx {
    let mut hasher = StateHasher::new();
    hasher.write_len_prefixed(id.as_bytes());
    Fx::from_raw((hasher.finish() >> HALF_OF_THE_BITS) as i64)
}

impl Animation {
    fn new(row: &Row, words: &AnimationWords, length: impl Fn(&str) -> Option<u32>) -> Animation {
        let name = row.text(words.animation);
        let length = length(&name).unwrap_or(TICKS_OF_A_MISSING_ANIMATION);
        let length = whole(length.max(1));
        let mark = row.number(words.mark).to_fx() * Fx::from_int(TICKS_PER_SECOND as i32);
        Animation {
            is_loop: row.flag(words.is_loop),
            speed: row.share(words.speed),
            mark: (mark > Fx::ZERO && mark <= length).then_some(mark),
            length,
            name,
        }
    }

    fn advance(&self, layer: &mut AnimationLayer) -> Passed {
        let before = layer.at;
        let after = before + self.speed;
        let passes = |mark: Fx| before < mark && mark <= after;
        let the_mark = self
            .mark
            .is_some_and(|mark| passes(mark) || (self.is_loop && passes(mark + self.length)));
        let is_over = after >= self.length;
        layer.at = match (is_over, self.is_loop) {
            (false, _) => after,
            (true, true) => round_again(after, self.length),
            (true, false) => self.length,
        };
        layer.runs = !is_over || self.is_loop;
        Passed {
            the_mark,
            the_end: !layer.runs,
        }
    }
}

impl AnimatedPlan {
    pub fn new(row: &Row, animation_ticks: &dyn Fn(&str, &str) -> Option<u32>) -> AnimatedPlan {
        let file = row.text("mesh");
        let animations = ANIMATIONS
            .each_ref()
            .map(|words| Animation::new(row, words, |name| animation_ticks(&file, name)));
        let [first, ..] = &animations;
        let starts_playing = row.flag("starts_playing");
        let starts_at = whole(ticks(row.number("starts_at")));
        let has_its_own = starts_playing && first.is_loop && row.flag("starts_anywhere");
        let own = if has_its_own {
            a_share_of_its_own(&row.id) * first.length
        } else {
            Fx::ZERO
        };
        let begins_at = if first.is_loop {
            round_again(starts_at + own, first.length)
        } else {
            starts_at.min(first.length)
        };
        AnimatedPlan {
            fade: match ticks(row.number("fade")) {
                0 => Fx::ONE,
                ticks => Fx::from_ratio(1, ticks.into()),
            },
            begins_at,
            starts_playing,
            animations,
        }
    }

    pub fn at_start(&self) -> AnimationState {
        AnimationState {
            layers: vec![AnimationLayer {
                number: 0,
                at: self.begins_at,
                share: Fx::ONE,
                runs: self.starts_playing,
            }],
        }
    }

    pub fn poses(&self, state: &AnimationState) -> Vec<Posed> {
        let poses = state.layers.iter().filter_map(|layer| {
            Some(Posed {
                animation: self.of(layer)?.name.clone(),
                ticks: layer.at,
                share: layer.share,
            })
        });
        poses.collect()
    }

    fn of(&self, layer: &AnimationLayer) -> Option<&Animation> {
        self.animations.get(usize::from(layer.number))
    }
}

impl AnimationState {
    pub fn answer(&self, reading: &str) -> bool {
        let newest = self.layers.last().filter(|layer| layer.runs);
        let playing = newest.and_then(|layer| ANIMATIONS.get(usize::from(layer.number)));
        playing.is_some_and(|words| words.is_playing == reading)
    }

    fn begin(&mut self, number: u8, fades: bool) {
        if !fades {
            self.layers.clear();
        }
        let share = if self.layers.is_empty() {
            Fx::ONE
        } else {
            Fx::ZERO
        };
        self.layers.push(AnimationLayer {
            number,
            at: Fx::ZERO,
            share,
            runs: true,
        });
        let too_many = self.layers.len().saturating_sub(MOST_LAYERS);
        self.layers.drain(..too_many);
    }

    fn fade(&mut self, step: Fx) {
        let Some((newest, older)) = self.layers.split_last_mut() else {
            return;
        };
        newest.share = (newest.share + step).min(Fx::ONE);
        let is_alone = newest.share == Fx::ONE;
        for layer in older {
            layer.share = if is_alone {
                Fx::ZERO
            } else {
                layer.share - step
            };
        }
        self.layers.retain(|layer| layer.share > Fx::ZERO);
    }
}

pub(crate) fn act(
    world: &mut World,
    row: &Row,
    plan: &AnimatedPlan,
    action: &str,
) -> Result<bool, String> {
    let state = row
        .entity
        .and_then(|it| world.get_mut::<AnimationState>(it));
    let Some(state) = state else {
        return Ok(false);
    };
    let newest = state.layers.last_mut();
    let Some(number) = ANIMATIONS.iter().position(|words| words.play == action) else {
        return Ok(newest.is_some_and(|layer| std::mem::replace(&mut layer.runs, false)));
    };
    if number > 0 && plan.animations[number].name.is_empty() {
        let setting = ANIMATIONS[number].animation;
        return Err(format!("its {setting:?} is empty"));
    }
    if newest.is_some_and(|layer| layer.runs && usize::from(layer.number) == number) {
        return Ok(false);
    }
    state.begin(number as u8, plan.fade < Fx::ONE);
    Ok(true)
}

pub(crate) fn step(objects: &mut Objects, world: &mut World, row: &Row, plan: &AnimatedPlan) {
    let state = row
        .entity
        .and_then(|it| world.get_mut::<AnimationState>(it));
    let Some(state) = state else {
        return;
    };
    let mut told = None;
    for layer in state.layers.iter_mut() {
        let animation = plan.of(layer).filter(|_| layer.runs);
        let passed = animation.map(|animation| animation.advance(layer));
        told = passed.map(|passed| (usize::from(layer.number), passed));
    }
    state.fade(plan.fade);
    let Some((number, passed)) = told else {
        return;
    };
    let words = &ANIMATIONS[number];
    if passed.the_mark {
        objects.raise(row, words.marked, None);
    }
    if passed.the_end {
        objects.raise(row, words.finished, None);
    }
}

pub(crate) fn keep(world: &World, row: &Row, plan: &AnimatedPlan, done: &mut ObjectProgress) {
    let state = row.entity.and_then(|it| world.get::<AnimationState>(it));
    let newest = state.and_then(|state| state.layers.last());
    let Some((layer, animation)) = newest.and_then(|it| Some((it, plan.of(it)?))) else {
        return;
    };
    let start = plan.at_start();
    let began = &start.layers[0];
    let only_goes_round = animation.is_loop && (layer.number, layer.runs) == (0, began.runs);
    if layer != began && !only_goes_round {
        done.animation = Some(layer.number);
        done.share = share_of(layer.at, animation.length);
        done.playing = Some(layer.runs);
    }
}

pub(crate) fn lay(world: &mut World, row: &Row, plan: &AnimatedPlan, done: &ObjectProgress) {
    let state = row
        .entity
        .and_then(|it| world.get_mut::<AnimationState>(it));
    let (Some(state), Some(number)) = (state, done.animation) else {
        return;
    };
    let animation = plan.animations.get(usize::from(number));
    let known = animation.filter(|it| number == 0 || !it.name.is_empty());
    if let Some(animation) = known {
        state.layers = vec![AnimationLayer {
            number,
            at: animation.length * done.share,
            share: Fx::ONE,
            runs: done.playing.unwrap_or(false),
        }];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn animation(is_loop: bool, speed: Fx, mark: i32) -> Animation {
        Animation {
            name: String::new(),
            is_loop,
            speed,
            mark: Some(Fx::from_int(mark)),
            length: Fx::from_int(10),
        }
    }

    fn passed(animation: &Animation, ticks: usize) -> (Vec<usize>, Vec<usize>) {
        let mut layer = AnimationLayer {
            number: 0,
            at: Fx::ZERO,
            share: Fx::ONE,
            runs: true,
        };
        let (mut marks, mut ends) = (Vec::new(), Vec::new());
        for tick in 1..=ticks {
            if !layer.runs {
                break;
            }
            let passed = animation.advance(&mut layer);
            marks.extend(passed.the_mark.then_some(tick));
            ends.extend(passed.the_end.then_some(tick));
        }
        (marks, ends)
    }

    #[test]
    fn a_marked_moment_is_passed_once_in_each_round_and_the_end_only_without_a_loop() {
        let two = Fx::from_int(2);
        let half = Fx::ONE / two;
        for (is_loop, speed, mark, wanted) in [
            (false, Fx::ONE, 4, (vec![4], vec![10])),
            (false, Fx::ONE, 10, (vec![10], vec![10])),
            (false, half, 4, (vec![8], vec![20])),
            (true, Fx::ONE, 4, (vec![4, 14, 24], vec![])),
            (true, Fx::ONE, 10, (vec![10, 20, 30], vec![])),
            (true, two, 1, (vec![1, 6, 11, 16, 21, 26], vec![])),
            (
                true,
                Fx::from_int(3),
                1,
                (vec![1, 4, 7, 11, 14, 17, 21, 24, 27], vec![]),
            ),
        ] {
            let found = passed(&animation(is_loop, speed, mark), 30);
            assert_eq!(found, wanted, "{is_loop} {speed:?} {mark}");
        }
    }

    #[test]
    fn the_length_of_an_animation_is_counted_in_whole_ticks() {
        for (seconds, wanted) in [
            (1.0, Some(60)),
            (0.8, Some(48)),
            (0.001, None),
            (f32::NAN, None),
            (f32::INFINITY, None),
        ] {
            assert_eq!(ticks_of_seconds(seconds), wanted, "{seconds}");
        }
    }

    #[test]
    fn two_names_begin_at_two_moments_and_none_past_the_end() {
        let [one, other] = ["animated_mesh-a", "animated_mesh-b"].map(a_share_of_its_own);
        assert_ne!(one, other);
        assert!(
            [one, other]
                .iter()
                .all(|it| (Fx::ZERO..Fx::ONE).contains(it))
        );
    }
}
