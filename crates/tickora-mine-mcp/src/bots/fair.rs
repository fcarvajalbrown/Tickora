use std::collections::VecDeque;
use std::fmt::Write;

use tickora_audio::math::mul_fx;
use tickora_audio::mixer::{UNITY, linear_gain, listener_distance};
use tickora_audio::occlusion::OCCLUDED_GAIN;
use tickora_audio::{Attenuation, Listener, Occluder, PlaySound, SoundEmitter, SoundId};
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_mine::movement::distance;
use tickora_mine::occlusion::Rock;
use tickora_mine::{Mine, Mode, Monster, Outcome, Player, monster, sounds};
use tickora_playtest::campaign::CRASHED;
use tickora_playtest::report::{groups, interval};
use tickora_playtest::{Record, stats};

use super::senses::sees_the_monster_lit;
use super::tally::Tally;

const ITS_SOUNDS: [&str; 7] = [
    sounds::MONSTER_KNOCK,
    sounds::MONSTER_REAR,
    sounds::MONSTER_STEP,
    sounds::MONSTER_ALERT,
    sounds::MONSTER_GROWL,
    sounds::MONSTER_EXHALE,
    sounds::MONSTER_LISTEN,
];
const HEARD_ABOVE_ONE_PART_IN: i64 = 10;
const GAIN_DISTANCE_FRACTION_BITS: u32 = 16;
const WARNS_FROM_TICKS: u64 = 180;
const WARNS_UNTIL_TICKS: u64 = 45;
const STANDS_STILL_TICKS: u64 = 60;
const HIDING_PLACE_CM: i32 = 300;
const TICKS_PER_SECOND: u64 = 60;

pub(super) const HIDES: &str = "hides in ticks";
pub(super) const WARNED: &str = "warned before the catch in ticks";
pub(super) const CHASED: &str = "chased before the catch in ticks";
pub(super) const MET_THE_STOOPER: &str = "met the stooper";
pub(super) const MET_THE_HIDE: &str = "met the hide";
pub(super) const MET_THE_MARE: &str = "met the mare";
pub(super) const MET_ALL_THREE: &str = "met all three creatures";
const NO_SIGN: &str = "caught without a sign";
const NO_SIGN_BUT_BREATH: &str = "caught without a sign but its breath";
const QUIET: &str = "longest stretch without a sign in ticks";
const FOUND: &str = "hides that ended found";
const PASSED_BY: &str = "hides that it passed by";
const CAME_OUT: &str = "hides that he left";
const FOUND_STILL: &str = "found while still";
const FOUND_MOVING: &str = "found while moving";
const MOVED_LATELY_TICKS: u64 = 30;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Situation {
    breath: bool,
    sound: bool,
    sight: bool,
    sought: bool,
    hunts: bool,
    sure: bool,
    near: bool,
    lies_low: bool,
    at: Location,
    outcome: Outcome,
}

impl Situation {
    pub(super) fn of(mine: &Mine) -> Situation {
        let monster: &Monster = mine.get(mine.monster());
        let player: &Player = mine.get(mine.player());
        let at = mine.location(mine.player());
        let hunter = mine.location(mine.monster());
        let breath = mine
            .world()
            .get::<SoundEmitter>(mine.monster())
            .is_some_and(|voice| reaches_him(mine, voice.sound, voice.gain, hunter));
        let sound = mine
            .world()
            .query::<PlaySound>()
            .into_iter()
            .any(|(_, play)| {
                let name = sounds::sound_bank().name(play.sound);
                name.is_some_and(|name| ITS_SOUNDS.contains(&name))
                    && (play.location.x, play.location.y) == (hunter.x, hunter.y)
                    && reaches_him(mine, play.sound, play.gain, play.location)
            });
        let has_light = mine.lamp_shining() || mine.stands_under_a_lamp();
        Situation {
            breath,
            sound,
            sight: sees_the_monster_lit(mine),
            sought: monster.mode != Mode::Patrol,
            hunts: monster.mode == Mode::Hunt,
            sure: monster.sees_player,
            near: distance(at, hunter) <= Fx::from_int(monster::SIGHT_LIT_CM),
            lies_low: !has_light && !player.winding && !mine.crank().turning,
            at,
            outcome: mine.outcome(),
        }
    }

    fn is_a_sign(&self) -> bool {
        self.breath || self.is_more_than_breath()
    }

    fn is_more_than_breath(&self) -> bool {
        self.sound || self.sight
    }
}

pub(super) fn reaches_him(mine: &Mine, sound: SoundId, gain: Fx, from: Location) -> bool {
    let Some(ears) = mine.world().get::<Listener>(mine.player()) else {
        return false;
    };
    let Some(def) = sounds::sound_bank().get(sound) else {
        return false;
    };
    let Attenuation::Linear {
        inner_radius,
        falloff_distance,
    } = def.attenuation
    else {
        return false;
    };
    let Some(away_cm) = listener_distance(Some(ears), Some(from)) else {
        return false;
    };
    let away = away_cm << GAIN_DISTANCE_FRACTION_BITS;
    let near = linear_gain(inner_radius, falloff_distance, away);
    let open = mul_fx(near, gain.raw());
    let is_heard = |level: i64| level * HEARD_ABOVE_ONE_PART_IN > UNITY;
    if !is_heard(open) || is_heard(mul_fx(open, OCCLUDED_GAIN)) {
        return is_heard(open);
    }
    let blocked = Rock::new(mine.grid())
        .occlusion(ears.location, from)
        .clamp(0, UNITY);
    let kept = UNITY - mul_fx(blocked, UNITY - OCCLUDED_GAIN);
    is_heard(mul_fx(open, kept))
}

#[derive(Default)]
pub(super) struct Fair {
    recent: VecDeque<(u64, Situation)>,
    sign_at: Option<u64>,
    quiet: u64,
    no_sign: bool,
    no_sign_but_breath: bool,
    stands: Option<(Location, u64)>,
    hidden: Option<(Location, u64)>,
    found: i64,
    passed_by: i64,
    came_out: i64,
    warned_from: Option<u64>,
    warned_at: Option<u64>,
    hunted_from: Option<u64>,
    was_sure: bool,
    found_still: i64,
    found_moving: i64,
    pub hides: Vec<u64>,
    pub warned: Vec<u64>,
    pub chased: Vec<u64>,
}

impl Fair {
    pub(super) fn note(&mut self, tick: u64, now: Situation) {
        self.follow_the_signs(tick, now);
        self.follow_the_warnings(tick, now);
        self.follow_the_hiding(tick, now);
    }

    fn follow_the_signs(&mut self, tick: u64, now: Situation) {
        self.quiet = self.quiet.max(tick - self.sign_at.unwrap_or(0));
        if now.is_a_sign() {
            self.sign_at = Some(tick);
        }
        if now.outcome == Outcome::Caught {
            self.no_sign = !self.was_warned(tick, Situation::is_a_sign);
            self.no_sign_but_breath = !self.was_warned(tick, Situation::is_more_than_breath);
        }
        self.recent.push_back((tick, now));
        if self.recent.len() as u64 > WARNS_FROM_TICKS {
            self.recent.pop_front();
        }
    }

    fn follow_the_warnings(&mut self, tick: u64, now: Situation) {
        let lately = |at: u64| tick - at <= WARNS_FROM_TICKS;
        if !self.warned_at.is_some_and(lately) {
            self.warned_from = None;
        }
        if now.is_more_than_breath() {
            self.warned_from.get_or_insert(tick);
            self.warned_at = Some(tick);
        }
        if now.hunts {
            self.hunted_from.get_or_insert(tick);
        } else if now.outcome == Outcome::Playing {
            self.hunted_from = None;
        }
        if now.outcome == Outcome::Caught {
            self.warned.push(tick - self.warned_from.unwrap_or(tick));
            self.chased.push(tick - self.hunted_from.unwrap_or(tick));
        }
    }

    fn was_warned(&self, tick: u64, warns: fn(&Situation) -> bool) -> bool {
        self.recent.iter().any(|(at, then)| {
            (WARNS_UNTIL_TICKS..=WARNS_FROM_TICKS).contains(&(tick - *at)) && warns(then)
        })
    }

    fn follow_the_hiding(&mut self, tick: u64, now: Situation) {
        let stands_since = match self.stands {
            Some((at, since)) if at == now.at => since,
            _ => tick,
        };
        self.stands = Some((now.at, stands_since));
        let found = now.sure || now.outcome == Outcome::Caught;
        if found && !self.was_sure {
            if tick - stands_since >= MOVED_LATELY_TICKS {
                self.found_still += 1;
            } else {
                self.found_moving += 1;
            }
        }
        self.was_sure = found;
        let playing = now.outcome == Outcome::Playing;
        let Some((spot, since)) = self.hidden else {
            let stands_still = tick - stands_since >= STANDS_STILL_TICKS;
            let sought_in_vain = now.sought && now.near && !now.sure;
            if playing && stands_still && sought_in_vain && now.lies_low {
                self.hidden = Some((now.at, tick));
            }
            return;
        };
        let left = !now.lies_low || distance(spot, now.at) > Fx::from_int(HIDING_PLACE_CM);
        let ended = if now.sure || now.outcome == Outcome::Caught {
            &mut self.found
        } else if !playing {
            self.hidden = None;
            return;
        } else if !now.sought {
            &mut self.passed_by
        } else if left {
            &mut self.came_out
        } else {
            return;
        };
        *ended += 1;
        self.hides.push(tick - since);
        self.hidden = None;
        self.stands = Some((now.at, tick));
    }

    pub(super) fn write_to(&self, tally: &mut Tally) {
        for (name, count) in [
            (NO_SIGN, i64::from(self.no_sign)),
            (NO_SIGN_BUT_BREATH, i64::from(self.no_sign_but_breath)),
            (QUIET, self.quiet as i64),
            (FOUND, self.found),
            (PASSED_BY, self.passed_by),
            (CAME_OUT, self.came_out),
            (FOUND_STILL, self.found_still),
            (FOUND_MOVING, self.found_moving),
        ] {
            tally.add(name, count);
        }
    }
}

pub fn fairness(records: &[Record]) -> String {
    let played: Vec<Record> = records
        .iter()
        .filter(|run| run.result != CRASHED)
        .cloned()
        .collect();
    let groups = groups(&played);
    let mut out = String::from("\n## Fair, and how tense\n\n");
    out += "What each number means is in `docs/playtests.md`. Shares are percent with their 95% interval.\n\n";
    out +=
        "| Bot | Tools | Deaths by the hunter | Without a sign | Without a sign but its breath |\n";
    out += "| --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let caught = Outcome::Caught.name();
        let deaths = runs.iter().filter(|run| run.result == caught).count() as u64;
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {deaths} | {} | {} |",
            part(total(runs, NO_SIGN), deaths),
            part(total(runs, NO_SIGN_BUT_BREATH), deaths)
        );
    }
    out += "\n| Bot | Tools | Warned before the catch, median | 1 in 10 under | Chased before the catch, median | 1 in 10 under | Caught within 0.75 s of the chase |\n";
    out += "| --- | --- | --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let (warned, chased) = (lengths(runs, WARNED), lengths(runs, CHASED));
        let at_once = chased.partition_point(|ticks| *ticks < WARNS_UNTIL_TICKS);
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {} | {} | {} | {} | {} |",
            seconds(&warned, 50),
            seconds(&warned, 10),
            seconds(&chased, 50),
            seconds(&chased, 10),
            part(at_once as u64, chased.len() as u64)
        );
    }
    out += "\n| Bot | Tools | Hides | Found | Passed by | He left | A hide lasts, median | Middle half |\n";
    out += "| --- | --- | --- | --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let lengths = lengths(runs, HIDES);
        let hides = lengths.len() as u64;
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {hides} | {} | {} | {} | {} | {} to {} |",
            part(total(runs, FOUND), hides),
            part(total(runs, PASSED_BY), hides),
            part(total(runs, CAME_OUT), hides),
            seconds(&lengths, 50),
            seconds(&lengths, 25),
            seconds(&lengths, 75)
        );
    }
    out +=
        "\n| Bot | Tools | Times it became sure of him | While he stood still | While he moved |\n";
    out += "| --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let (still, moving) = (total(runs, FOUND_STILL), total(runs, FOUND_MOVING));
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {} | {} | {} |",
            still + moving,
            part(still, still + moving),
            part(moving, still + moving)
        );
    }
    out += "\n| Bot | Tools | Longest stretch without a sign, median | 9 in 10 runs under | Longest of all |\n";
    out += "| --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let mut quiet: Vec<u64> = runs.iter().map(|run| run.count(QUIET) as u64).collect();
        quiet.sort_unstable();
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {} | {} | {} |",
            seconds(&quiet, 50),
            seconds(&quiet, 90),
            seconds(&quiet, 100)
        );
    }
    out += "\n| Bot | Tools | Met the Stooper | Met the Hide | Met the Mare | Met all three |\n";
    out += "| --- | --- | --- | --- | --- | --- |\n";
    for ((bot, variant), runs) in &groups {
        let games = runs.len() as u64;
        let _ = writeln!(
            out,
            "| {bot} | {variant} | {} | {} | {} | {} |",
            part(total(runs, MET_THE_STOOPER), games),
            part(total(runs, MET_THE_HIDE), games),
            part(total(runs, MET_THE_MARE), games),
            part(total(runs, MET_ALL_THREE), games)
        );
    }
    out
}

fn lengths(runs: &[&Record], name: &str) -> Vec<u64> {
    let mut lengths: Vec<u64> = runs
        .iter()
        .filter_map(|run| run.spans.get(name))
        .flatten()
        .copied()
        .collect();
    lengths.sort_unstable();
    lengths
}

fn total(runs: &[&Record], name: &str) -> u64 {
    runs.iter().map(|run| run.count(name) as u64).sum()
}

fn part(hits: u64, of: u64) -> String {
    if of == 0 {
        return "none".to_string();
    }
    interval(stats::share(hits, of), 100.0)
}

fn seconds(sorted: &[u64], percent: usize) -> String {
    if sorted.is_empty() {
        return "none".to_string();
    }
    let ticks = stats::quantile(sorted, percent);
    format!("{:.1} s", ticks as f64 / TICKS_PER_SECOND as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tickora_core::rng::Rng;
    use tickora_mine::Grid;

    const IN_A_ROW: &str = "#########\n#M....SG#\n#L#######\n#########\n";
    const BEHIND_ROCK: &str = "########\n#SF.GoL#\n########\n#M######\n########\n";

    fn quiet() -> Situation {
        Situation::default()
    }

    fn step() -> Situation {
        Situation {
            sound: true,
            ..quiet()
        }
    }

    fn breath() -> Situation {
        Situation {
            breath: true,
            ..quiet()
        }
    }

    fn catch() -> Situation {
        Situation {
            breath: true,
            sound: true,
            outcome: Outcome::Caught,
            ..quiet()
        }
    }

    fn sought() -> Situation {
        Situation {
            sought: true,
            near: true,
            lies_low: true,
            ..quiet()
        }
    }

    fn made_up(game: &[(u64, Situation)]) -> Fair {
        let mut fair = Fair::default();
        let mut tick = 0;
        for (ticks, moment) in game {
            for _ in 0..*ticks {
                fair.note(tick, *moment);
                tick += 1;
            }
        }
        fair
    }

    fn caught_after(before: &[(u64, Situation)]) -> Fair {
        let mut game = before.to_vec();
        game.push((1, catch()));
        made_up(&game)
    }

    #[test]
    fn a_death_after_a_step_he_could_answer_had_a_sign() {
        let fair = caught_after(&[(300, quiet()), (10, step()), (100, quiet())]);
        assert!(!fair.no_sign && !fair.no_sign_but_breath);
    }

    #[test]
    fn a_death_whose_signs_came_too_early_or_too_late_had_none() {
        let fair = caught_after(&[(300, step()), (200, quiet()), (20, step())]);
        assert!(fair.no_sign && fair.no_sign_but_breath);
    }

    #[test]
    fn a_death_with_only_its_breath_before_is_told_apart() {
        let fair = caught_after(&[(300, breath())]);
        assert!(!fair.no_sign && fair.no_sign_but_breath);
    }

    #[test]
    fn the_warning_and_the_chase_are_counted_back_from_the_catch() {
        let chase = Situation {
            hunts: true,
            ..step()
        };
        let fair = caught_after(&[(9, step()), (200, quiet()), (30, step()), (50, chase)]);
        assert_eq!((fair.warned, fair.chased), (vec![80], vec![50]));
        let fair = caught_after(&[(300, breath())]);
        assert_eq!((fair.warned, fair.chased), (vec![0], vec![0]));
        assert!(made_up(&[(300, chase)]).chased.is_empty());
    }

    #[test]
    fn the_quiet_stretch_runs_from_sign_to_sign() {
        let fair = made_up(&[(100, step()), (250, quiet()), (1, step())]);
        assert_eq!(fair.quiet, 251);
    }

    #[test]
    fn a_hide_that_ends_with_it_sure_of_him_was_found() {
        let sure = Situation {
            sure: true,
            ..sought()
        };
        let fair = made_up(&[(200, sought()), (1, sure)]);
        assert_eq!((fair.found, fair.passed_by, fair.came_out), (1, 0, 0));
        assert_eq!(fair.hides, [140]);
    }

    #[test]
    fn a_hide_that_ends_with_it_calm_was_not_found() {
        let calm = Situation {
            sought: false,
            ..sought()
        };
        let fair = made_up(&[(200, sought()), (100, calm)]);
        assert_eq!((fair.found, fair.passed_by, fair.came_out), (0, 1, 0));
        assert_eq!(fair.hides, [140]);
    }

    #[test]
    fn he_may_shift_in_his_hiding_place_but_not_walk_out_of_it() {
        let at = |cm: i32| Situation {
            at: Location::new(Fx::from_int(cm), Fx::ZERO, Fx::ZERO),
            ..sought()
        };
        let fair = made_up(&[(200, at(0)), (10, at(250)), (1, at(310))]);
        assert_eq!((fair.found, fair.passed_by, fair.came_out), (0, 0, 1));
        assert_eq!(fair.hides, [150]);
    }

    #[test]
    fn nobody_hides_with_a_light_or_while_it_is_not_looking() {
        let lit = Situation {
            lies_low: false,
            ..sought()
        };
        let calm = Situation {
            sought: false,
            ..sought()
        };
        assert!(made_up(&[(200, lit), (200, calm)]).hides.is_empty());
    }

    #[test]
    fn its_breath_is_heard_through_rock_beside_him_and_not_fifteen_metres_off() {
        let breath_in = |layout: &str| {
            let grid = Grid::parse(layout).unwrap();
            Situation::of(&Mine::with_grid(grid, Rng::from_seed(9))).breath
        };
        assert!(breath_in(BEHIND_ROCK));
        assert!(!breath_in(IN_A_ROW));
    }
}
