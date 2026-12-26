use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;

use crate::belief::Belief;
use crate::director::{Lesson, Order, pick, steps};
use crate::grid::{Grid, Tile};
use crate::mover::{approach, distance, footfall};
use crate::place::Place;
use crate::senses::{Ear, Felt, SensesTuning};
use crate::stalker::Mode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SeekerTuning {
    pub senses: SensesTuning,
    pub prowl_cm_per_tick: Fx,
    pub search_cm_per_tick: Fx,
    pub hunt_cm_per_tick: Fx,
    pub stride_cm: i32,
    pub catch_cm: i32,
    pub notice_full: u32,
    pub notice_fades: u32,
    pub stands_for_a_glimpse_every: u32,
    pub rear_ticks: u32,
    pub knock_ticks: u32,
    pub knocks: u32,
    pub listen_ticks: u32,
    pub give_up_ticks: u32,
    pub spread_every: u32,
    pub draws_among: usize,
    pub rears_again_after: u32,
    pub knocks_on_its_rounds: bool,
    pub mild_after_search: u32,
    pub breath_rests: u32,
    pub quiet_on_its_rounds: (u32, u32),
    pub hush_before_a_knock: (u32, u32),
    pub skips_stops_percent: u32,
    pub sweep_spots: u32,
    pub stay_tiles: u32,
    pub stay_ticks: u32,
    pub leave_tiles: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Act {
    #[default]
    Prowl,
    Sweep,
    Withdraw,
    Leave,
    Answer,
    Seek,
    Knock,
    Listen,
    Rear,
    Track,
    Chase,
}

impl Act {
    pub fn name(self) -> &'static str {
        match self {
            Act::Prowl => "prowl",
            Act::Sweep => "sweep",
            Act::Withdraw => "withdraw",
            Act::Leave => "leave",
            Act::Answer => "answer",
            Act::Seek => "seek",
            Act::Knock => "knock",
            Act::Listen => "listen",
            Act::Rear => "rear",
            Act::Track => "track",
            Act::Chase => "chase",
        }
    }

    fn hunts(self) -> bool {
        matches!(self, Act::Rear | Act::Track | Act::Chase)
    }

    fn stands(self) -> bool {
        matches!(self, Act::Knock | Act::Listen | Act::Rear)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Did {
    pub to: Location,
    pub before: Mode,
    pub after: Mode,
    pub footfall: bool,
    pub knocked: bool,
    pub reared: bool,
    pub gave_up: bool,
    pub lesson: Lesson,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Seeker {
    pub act: Act,
    pub after_listening: Act,
    pub ticks: u32,
    pub target: Tile,
    pub facing: Tile,
    pub stride: Fx,
    pub notice: u32,
    pub sure: bool,
    pub reared: bool,
    pub stands_for_it: bool,
    pub since_it_stood: u32,
    pub last_sensed: Tile,
    pub follows: u32,
    pub search_left: u32,
    pub spread_in: u32,
    pub spots: u32,
    pub post: Tile,
    pub stayed: u32,
    pub leaving: bool,
    #[serde(default)]
    pub mild_left: u32,
    #[serde(default = "long_ago")]
    pub since_breath: u32,
    #[serde(default)]
    pub quiet_left: u32,
    pub sent: Option<Order>,
    pub belief: Belief,
    pub dice: Rng,
}

fn long_ago() -> u32 {
    u32::MAX
}

fn drawn_between((least, most): (u32, u32), dice: &mut Rng) -> u32 {
    if most <= least {
        return least;
    }
    least + dice.below(most - least + 1)
}

impl Seeker {
    pub fn at(tile: Tile, dice: Rng) -> Seeker {
        Seeker {
            act: Act::Prowl,
            after_listening: Act::Prowl,
            ticks: 0,
            target: tile,
            facing: Tile::new(tile.row + 1, tile.column),
            stride: Fx::ZERO,
            notice: 0,
            sure: false,
            reared: false,
            stands_for_it: false,
            since_it_stood: u32::MAX,
            last_sensed: tile,
            follows: 0,
            search_left: 0,
            spread_in: 0,
            spots: 0,
            post: tile,
            stayed: 0,
            leaving: false,
            mild_left: 0,
            since_breath: long_ago(),
            quiet_left: 0,
            sent: None,
            belief: Belief::default(),
            dice,
        }
    }

    pub fn searches(&self) -> bool {
        self.search_left > 0
    }

    pub fn touches_lightly(&self) -> bool {
        !self.act.hunts() && (self.searches() || self.mild_left > 0)
    }

    pub fn has_just_searched(&self) -> bool {
        self.mild_left > 0
    }

    pub fn wanders(&self) -> bool {
        !self.sure && !self.act.hunts() && self.act != Act::Answer
    }

    fn lost_for(&self, tuning: &SeekerTuning) -> u32 {
        tuning.give_up_ticks.saturating_sub(self.search_left)
    }

    fn rests_after_its_breath(&self, tuning: &SeekerTuning) -> bool {
        !self.act.hunts()
            && self.since_breath < tuning.breath_rests
            && (!self.reared || self.lost_for(tuning) >= tuning.rears_again_after)
    }

    pub fn mode(&self) -> Mode {
        match self.act {
            Act::Rear | Act::Track | Act::Chase => Mode::Hunt,
            Act::Answer => Mode::Investigate,
            _ if self.searches() => Mode::Search,
            _ => Mode::Patrol,
        }
    }

    pub fn ear(&self) -> Ear {
        match self.act {
            Act::Listen => Ear::Listening,
            Act::Track | Act::Chase => Ear::Running,
            _ => Ear::Plain,
        }
    }

    pub fn listens(&self) -> bool {
        self.act == Act::Listen
    }

    pub fn may_catch(&self) -> bool {
        self.reared && self.act == Act::Chase
    }

    pub fn catches(
        &self,
        tuning: &SeekerTuning,
        place: &impl Place,
        at: Location,
        quarry: Location,
    ) -> bool {
        self.may_catch()
            && distance(at, quarry) <= Fx::from_int(tuning.catch_cm)
            && place.within_arms(&at, &quarry)
    }

    pub fn step(
        &mut self,
        tuning: &SeekerTuning,
        place: &impl Place,
        from: Location,
        felt: Felt,
        order: Option<Order>,
    ) -> Did {
        let grid = place.grid();
        let here = place.tile_of(from);
        let reach = grid.walking_distances(here);
        let reached = |tile: Tile| grid.distance_in(&reach, tile).is_some();
        let mut did = Did {
            to: from,
            before: self.mode(),
            after: self.mode(),
            footfall: false,
            knocked: false,
            reared: false,
            gave_up: false,
            lesson: Lesson::default(),
        };
        self.since_it_stood = self.since_it_stood.saturating_add(1);
        self.since_breath = self.since_breath.saturating_add(1);
        self.mild_left = self.mild_left.saturating_sub(1);
        self.quiet_left = self.quiet_left.saturating_sub(1);
        let rests = self.rests_after_its_breath(tuning);
        let felt = Felt {
            glimpse: felt.glimpse.filter(|_| !rests),
            ..felt
        };
        self.notice = match felt.glimpse {
            Some(_) if felt.glimpse_near => tuning.notice_full,
            Some(_) => (self.notice + 1).min(tuning.notice_full),
            None => self.notice.saturating_sub(tuning.notice_fades),
        };
        let by_feel = felt.glimpse.filter(|_| self.notice >= tuning.notice_full);
        let hunting = self.act.hunts();
        let by_ear = felt
            .heard
            .filter(|heard| !rests && (heard.near || hunting))
            .map(|heard| heard.at);
        let sure_of = by_feel.or(by_ear).filter(|at| reached(place.tile_of(*at)));
        self.sure = sure_of.is_some();
        self.count_the_stay(tuning, here);
        self.sent = order;

        if let Some(at) = sure_of {
            self.last_sensed = place.tile_of(at);
            self.target = self.last_sensed;
            self.follows = 0;
            self.leaving = false;
            self.stands_for_it = false;
        }
        let lost_for = self.lost_for(tuning);
        if self.sure && self.searches() && !hunting && lost_for >= tuning.rears_again_after {
            self.reared = false;
        }
        if self.act == Act::Rear {
            self.ticks = self.ticks.saturating_sub(1);
            if self.ticks == 0 {
                self.reared = true;
                self.act = Act::Chase;
            }
        } else if self.sure && !self.reared {
            self.act = Act::Rear;
            self.ticks = tuning.rear_ticks;
            self.since_breath = 0;
            did.reared = true;
        } else if self.sure {
            self.act = Act::Chase;
        } else if self.act.hunts() {
            if here == self.target {
                did.lesson.shaken_at = Some(here);
                self.begin_search(tuning, here);
            } else {
                self.act = Act::Track;
            }
        } else {
            self.go_about(tuning, grid, here, felt, &reached, &mut did);
        }

        if self.searches() && !self.act.hunts() {
            self.search_left -= 1;
            self.spread_in = self.spread_in.saturating_sub(1);
            if self.spread_in == 0 {
                self.belief.spread(grid);
                self.spread_in = tuning.spread_every;
            }
            if self.search_left == 0 {
                self.give_up(tuning, &mut did);
                self.next(tuning, grid, here, &reached, &mut did);
            }
        }

        let speed = match self.act {
            act if act.stands() || self.stands_for_it => Fx::ZERO,
            Act::Chase | Act::Track => tuning.hunt_cm_per_tick,
            Act::Answer | Act::Seek => tuning.search_cm_per_tick,
            _ => tuning.prowl_cm_per_tick,
        };
        did.to = match sure_of {
            _ if speed == Fx::ZERO => from,
            Some(at) if place.within_reach(from, at) => approach(from, at, speed),
            _ => place.step_towards(from, self.target, speed),
        };
        if did.to != from {
            self.facing = place.ahead(from, did.to);
        }
        did.footfall = footfall(&mut self.stride, distance(from, did.to), tuning.stride_cm);
        did.after = self.mode();
        did
    }

    fn go_about(
        &mut self,
        tuning: &SeekerTuning,
        grid: &Grid,
        here: Tile,
        felt: Felt,
        reached: &impl Fn(Tile) -> bool,
        did: &mut Did,
    ) {
        let glimpsed = felt.glimpse.map(|at| grid.tile_at(at.x, at.y));
        let stood = self.stands_for_it;
        self.stands_for_it = glimpsed.is_some()
            && (stood || self.since_it_stood >= tuning.stands_for_a_glimpse_every);
        if self.stands_for_it && !stood {
            self.since_it_stood = 0;
        }
        let called = glimpsed
            .filter(|_| !self.stands_for_it)
            .map(|tile| (tile, u32::MAX))
            .or(felt
                .heard
                .map(|heard| (grid.tile_at(heard.at.x, heard.at.y), heard.loudness)));
        if let Some((tile, loudness)) = called
            && reached(tile)
            && (self.act != Act::Answer || loudness > self.follows)
        {
            self.act = Act::Answer;
            self.target = tile;
            self.follows = loudness;
            if self.searches() {
                self.belief.heard_at(tile);
            }
        }
        if self.stands_for_it {
            return;
        }
        match self.act {
            Act::Knock if self.ticks > tuning.knock_ticks => self.ticks -= 1,
            Act::Knock => {
                let between = (tuning.knock_ticks / tuning.knocks.max(1)).max(1);
                let done = tuning.knock_ticks - self.ticks;
                did.knocked = done.is_multiple_of(between) && done / between < tuning.knocks;
                self.ticks = self.ticks.saturating_sub(1);
                if self.ticks == 0 {
                    self.act = Act::Listen;
                    self.ticks = tuning.listen_ticks;
                }
            }
            Act::Listen => {
                self.ticks = self.ticks.saturating_sub(1);
                if self.ticks == 0 {
                    self.belief.rule_out_around(here);
                    self.next(tuning, grid, here, reached, did);
                }
            }
            Act::Answer if here == self.target => {
                self.follows = 0;
                if !self.searches() {
                    self.begin_search(tuning, here);
                }
                self.knock(tuning, Act::Seek);
            }
            Act::Seek if here == self.target => {
                if self.skips_this_stop(tuning) {
                    self.belief.rule_out(here);
                    self.next(tuning, grid, here, reached, did);
                } else {
                    self.hush_and_knock(tuning, Act::Seek);
                }
            }
            Act::Prowl if self.knocks_now(tuning, here) => {
                self.quiet_left = drawn_between(tuning.quiet_on_its_rounds, &mut self.dice);
                self.knock(tuning, Act::Prowl);
            }
            Act::Prowl if here == self.target => self.next(tuning, grid, here, reached, did),
            Act::Sweep if here == self.target => {
                self.spots = self.spots.saturating_sub(1);
                did.lesson.order_done = self.spots == 0;
                self.hush_and_knock(tuning, Act::Sweep);
            }
            Act::Leave if here == self.target => {
                self.leaving = false;
                self.stayed = 0;
                self.post = here;
                self.next(tuning, grid, here, reached, did);
            }
            Act::Withdraw if matches!(self.sent, Some(Order::Withdraw(_))) => {}
            Act::Withdraw => self.next(tuning, grid, here, reached, did),
            Act::Prowl | Act::Seek | Act::Sweep | Act::Leave => {
                let called_off = matches!(self.sent, Some(Order::Withdraw(_)));
                let swept = matches!(self.sent, Some(Order::Sweep(_)));
                let turns = called_off
                    || self.leaving && self.act != Act::Leave
                    || self.act == Act::Prowl && swept
                    || !reached(self.target);
                if turns {
                    self.next(tuning, grid, here, reached, did);
                }
            }
            Act::Answer => {
                if !reached(self.target) {
                    self.next(tuning, grid, here, reached, did);
                }
            }
            Act::Rear | Act::Track | Act::Chase => {}
        }
    }

    fn knocks_now(&self, tuning: &SeekerTuning, here: Tile) -> bool {
        let by_the_clock = tuning.quiet_on_its_rounds.1 > 0;
        tuning.knocks_on_its_rounds && self.quiet_left == 0 && (by_the_clock || here == self.target)
    }

    fn skips_this_stop(&mut self, tuning: &SeekerTuning) -> bool {
        tuning.skips_stops_percent > 0 && self.dice.below(100) < tuning.skips_stops_percent
    }

    fn hush_and_knock(&mut self, tuning: &SeekerTuning, then: Act) {
        self.knock(tuning, then);
        self.ticks += drawn_between(tuning.hush_before_a_knock, &mut self.dice);
    }

    fn knock(&mut self, tuning: &SeekerTuning, then: Act) {
        self.act = Act::Knock;
        self.after_listening = then;
        self.ticks = tuning.knock_ticks;
    }

    fn begin_search(&mut self, tuning: &SeekerTuning, lost_at: Tile) {
        self.belief = Belief::lost_at(lost_at);
        self.search_left = tuning.give_up_ticks;
        self.spread_in = tuning.spread_every;
        self.knock(tuning, Act::Seek);
    }

    fn give_up(&mut self, tuning: &SeekerTuning, did: &mut Did) {
        self.search_left = 0;
        self.mild_left = tuning.mild_after_search;
        self.belief.forget();
        self.reared = false;
        did.gave_up = true;
    }

    fn next(
        &mut self,
        tuning: &SeekerTuning,
        grid: &Grid,
        here: Tile,
        reached: &impl Fn(Tile) -> bool,
        did: &mut Did,
    ) {
        let elsewhere = |tile: Tile| tile != here && reached(tile);
        let tiles = || grid.tiles().filter(|tile| elsewhere(*tile));
        self.follows = 0;
        if self.leaving {
            let far: Vec<Tile> = tiles()
                .filter(|tile| steps(*tile, self.post) >= tuning.leave_tiles)
                .collect();
            let all: Vec<Tile> = tiles().collect();
            self.act = Act::Leave;
            self.target = pick(&far, &mut self.dice)
                .or_else(|| pick(&all, &mut self.dice))
                .unwrap_or(here);
            self.end_the_search(tuning, did);
            return;
        }
        if let Some(Order::Withdraw(to)) = self.sent {
            self.act = Act::Withdraw;
            self.target = if reached(to) { to } else { here };
            self.end_the_search(tuning, did);
            return;
        }
        if self.searches() {
            let drawn = self
                .belief
                .draw(tuning.draws_among, elsewhere, &mut self.dice);
            if let Some(tile) = drawn {
                self.act = Act::Seek;
                self.target = tile;
                return;
            }
            self.give_up(tuning, did);
        }
        if let Some(Order::Sweep(area)) = self.sent {
            let inside: Vec<Tile> = tiles()
                .filter(|tile| steps(*tile, area.centre) <= area.tiles)
                .collect();
            if let Some(tile) = pick(&inside, &mut self.dice) {
                if self.act != Act::Sweep && self.after_listening != Act::Sweep {
                    self.spots = tuning.sweep_spots;
                }
                self.act = Act::Sweep;
                self.target = tile;
                return;
            }
        }
        let all: Vec<Tile> = tiles().collect();
        self.act = Act::Prowl;
        self.target = pick(&all, &mut self.dice).unwrap_or(here);
    }

    fn end_the_search(&mut self, tuning: &SeekerTuning, did: &mut Did) {
        if self.searches() {
            self.give_up(tuning, did);
        }
    }

    fn count_the_stay(&mut self, tuning: &SeekerTuning, here: Tile) {
        if steps(here, self.post) > tuning.stay_tiles || self.sure {
            self.post = here;
            self.stayed = 0;
        } else if !self.searches() {
            self.stayed += 1;
        }
        if self.stayed >= tuning.stay_ticks {
            self.leaving = true;
        }
    }

    pub fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.act.name().as_bytes());
        hasher.write_len_prefixed(self.after_listening.name().as_bytes());
        for tile in [self.target, self.facing, self.last_sensed, self.post] {
            hasher.write_i32(tile.row);
            hasher.write_i32(tile.column);
        }
        for count in [
            self.ticks,
            self.notice,
            self.since_it_stood,
            self.follows,
            self.search_left,
            self.spread_in,
            self.spots,
            self.stayed,
            self.mild_left,
            self.since_breath,
            self.quiet_left,
        ] {
            hasher.write_u32(count);
        }
        self.stride.hash_into(hasher);
        for flag in [self.sure, self.reared, self.stands_for_it, self.leaving] {
            hasher.write_bool(flag);
        }
        hasher.write_len_prefixed(self.sent.map_or("none", Order::name).as_bytes());
        self.belief.hash_into(hasher);
        let (state, stream) = self.dice.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(stream);
    }
}
