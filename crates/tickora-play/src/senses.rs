use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;

use crate::mover::distance;
use crate::place::Place;

const WHOLE: u64 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SensesTuning {
    pub hears_to_cm: i32,
    pub acts_above: u32,
    pub exact_above: u32,
    pub listens_better: u32,
    pub runs_duller: u32,
    pub misplaced_by_one_in: i32,
    pub feels_lit_cm: i32,
    pub feels_dark_cm: i32,
    pub sure_within_cm: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sound {
    pub at: Location,
    pub loudness: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub at: Location,
    pub lit: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ear {
    #[default]
    Plain,
    Listening,
    Running,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeardSound {
    pub at: Location,
    pub loudness: u32,
    pub near: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Felt {
    pub glimpse: Option<Location>,
    pub glimpse_near: bool,
    pub heard: Option<HeardSound>,
}

pub fn walked_cm(
    place: &impl Place,
    steps_from_here: &[Option<u32>],
    from: Location,
    to: Location,
) -> Option<i32> {
    let grid = place.grid();
    let steps = grid.distance_in(steps_from_here, place.tile_of(to))?;
    let straight = distance(from, to).floor_to_int();
    let through = i64::from(steps) * i64::from(grid.tile_cm());
    let walked = if steps <= 1 {
        straight
    } else {
        through.max(straight)
    };
    i32::try_from(walked).ok()
}

pub fn arriving(tuning: &SensesTuning, ear: Ear, loudness: u32, walked_cm: i32) -> u32 {
    let reach = i64::from(tuning.hears_to_cm);
    let left = (reach - i64::from(walked_cm)).max(0) as u64;
    let hearing = match ear {
        Ear::Plain => WHOLE,
        Ear::Listening => u64::from(tuning.listens_better),
        Ear::Running => u64::from(tuning.runs_duller),
    };
    let arrived = u64::from(loudness) * left * hearing / (reach.max(1) as u64 * WHOLE);
    u32::try_from(arrived).unwrap_or(u32::MAX)
}

pub fn feel(
    tuning: &SensesTuning,
    place: &impl Place,
    from: Location,
    ear: Ear,
    body: Body,
    sounds: &[Sound],
    dice: &mut Rng,
) -> Felt {
    let apart = distance(from, body.at);
    let feels_to = if body.lit {
        tuning.feels_lit_cm
    } else {
        tuning.feels_dark_cm
    };
    let felt = apart <= Fx::from_int(feels_to) && place.clear(&from, &body.at);
    let glimpse = felt.then_some(body.at);
    let glimpse_near = felt && apart <= Fx::from_int(tuning.sure_within_cm);
    if sounds.is_empty() {
        return Felt {
            glimpse,
            glimpse_near,
            heard: None,
        };
    }
    let steps = place.grid().walking_distances(place.tile_of(from));
    let loudest = sounds
        .iter()
        .filter_map(|sound| {
            let walked = walked_cm(place, &steps, from, sound.at)?;
            let loudness = arriving(tuning, ear, sound.loudness, walked);
            (loudness > tuning.acts_above).then_some((loudness, walked, sound.at))
        })
        .max_by_key(|(loudness, walked, _)| (*loudness, -*walked));
    let heard = loudest.map(|(loudness, walked, at)| {
        let exact = loudness > tuning.exact_above;
        HeardSound {
            at: if exact {
                at
            } else {
                misplaced(tuning, place, at, walked, dice)
            },
            loudness,
            near: walked <= tuning.sure_within_cm,
        }
    });
    Felt {
        glimpse,
        glimpse_near,
        heard,
    }
}

fn misplaced(
    tuning: &SensesTuning,
    place: &impl Place,
    at: Location,
    walked_cm: i32,
    dice: &mut Rng,
) -> Location {
    let most = walked_cm / tuning.misplaced_by_one_in.max(1);
    if most <= 0 {
        return at;
    }
    let span = (2 * most + 1) as u32;
    let mut drawn = || Fx::from_int(dice.below(span) as i32 - most);
    let mut guess = at;
    guess.x += drawn();
    guess.y += drawn();
    if place.grid().blocks_walking(place.tile_of(guess)) {
        at
    } else {
        guess
    }
}
