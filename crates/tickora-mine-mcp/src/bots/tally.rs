use std::collections::{BTreeMap, BTreeSet};

use tickora_core::noise::Noise;
use tickora_mine::{
    BELL_LOUDNESS, CLICK_LOUDNESS, CRANK_LOUDNESS, FuelCan, GENERATOR_START_LOUDNESS, Generator,
    LAMP_LOUDNESS, Mine, Mode, Monster, PICKUP_LOUDNESS, POUR_LOUDNESS, Player, ROOF_LOUDNESS,
    RUN_LOUDNESS, WALK_LOUDNESS, WIND_LOUDNESS, monster,
};

use tickora_mine::grid::LIFT;

use super::{Tool, ground};

const CHECK_EVERY_TICKS: u64 = 60;

#[derive(Default)]
pub(super) struct Tally {
    pub counts: BTreeMap<&'static str, i64>,
    pub lure: Option<&'static str>,
    pub hunt_from: Option<&'static str>,
    pub dry_at: Option<u64>,
    pub stranded: bool,
    before: Mode,
    winding: bool,
    called: bool,
    landed: bool,
    powered: bool,
    cans: u32,
    last_progress: u64,
}

impl Tally {
    pub fn add(&mut self, name: &'static str, by: i64) {
        *self.counts.entry(name).or_default() += by;
    }

    pub fn note(&mut self, tick: u64, mine: &Mine, forbidden: &BTreeSet<Tool>) {
        self.follow_the_noise(mine);
        self.follow_the_player(tick, mine);
        if tick.is_multiple_of(CHECK_EVERY_TICKS) {
            let dry = out_of_fuel(mine, !forbidden.contains(&Tool::Cans));
            let may_crank = !forbidden.contains(&Tool::Crank);
            if dry && self.dry_at.is_none() {
                self.dry_at = Some(tick);
            }
            self.stranded = dry && !(may_crank && lift_in_reach(mine));
        }
    }

    fn follow_the_noise(&mut self, mine: &Mine) {
        let loudest = mine
            .world()
            .query::<Noise>()
            .into_iter()
            .map(|(_, noise)| *noise)
            .max_by_key(|noise| noise.loudness);
        if let Some(noise) = loudest {
            self.add("noises", 1);
            self.add("loud noises", i64::from(noise.loudness >= monster::LOUD));
        }
        let mode = mine.get::<Monster>(mine.monster()).mode;
        if mode == Mode::Hunt {
            self.add("hunted ticks", 1);
        }
        if mode != self.before {
            match mode {
                Mode::Investigate => {
                    self.add("times it came to look", 1);
                    self.lure = loudest.map(|noise| name_of(&noise));
                }
                Mode::Hunt => {
                    self.add("hunts", 1);
                    self.hunt_from = self.lure.filter(|_| self.before != Mode::Patrol);
                }
                Mode::Patrol => self.lure = None,
                Mode::Search => {}
            }
            self.before = mode;
        }
    }

    fn follow_the_player(&mut self, tick: u64, mine: &Mine) {
        let player: &Player = mine.get(mine.player());
        let hoist = mine.hoist();
        let mut progress = false;
        if player.cans > self.cans {
            self.add("cans taken", 1);
            progress = true;
        }
        if player.cans < self.cans {
            self.add("cans poured", 1);
            progress = true;
        }
        if hoist.called && !self.called {
            self.add("lift called", 1);
            progress = true;
        }
        let crank = mine.crank();
        self.add("ticks at the crank", i64::from(crank.turning));
        let landed = mine.cage_is_here();
        if landed && !self.landed && crank.turning {
            self.add("lift cranked all the way", 1);
        }
        self.landed = landed;
        progress |= crank.turning;
        if player.winding && !self.winding {
            self.add("lamp wound", 1);
        }
        let powered = mine.lamps_powered();
        if self.powered && !powered {
            self.add("power lost", 1);
        }
        self.powered = powered;
        self.winding = player.winding;
        self.called = hoist.called;
        self.cans = player.cans;
        if progress || hoist.called && powered && !mine.cage_is_here() {
            self.last_progress = tick;
        }
        let idle = (tick - self.last_progress) as i64;
        let longest = self
            .counts
            .entry("longest ticks without progress")
            .or_default();
        *longest = idle.max(*longest);
    }
}

fn name_of(noise: &Noise) -> &'static str {
    [
        (WALK_LOUDNESS, "a walking step"),
        (RUN_LOUDNESS, "a running step"),
        (LAMP_LOUDNESS, "the lit lamp"),
        (CLICK_LOUDNESS, "the lamp switch"),
        (PICKUP_LOUDNESS, "a can picked up"),
        (POUR_LOUDNESS, "fuel poured"),
        (WIND_LOUDNESS, "winding the lamp"),
        (BELL_LOUDNESS, "the lift bell"),
        (CRANK_LOUDNESS, "the crank"),
        (GENERATOR_START_LOUDNESS, "the generator starting"),
        (ROOF_LOUDNESS, "a roof fall"),
    ]
    .into_iter()
    .find(|(loudness, _)| *loudness == noise.loudness)
    .map_or("another noise", |(_, name)| name)
}

fn lift_in_reach(mine: &Mine) -> bool {
    let grid = ground(mine);
    let at = mine.location(mine.player());
    let reach = grid.walking_distances(grid.tile_at(at.x, at.y));
    let shaft = mine.grid().marked(LIFT)[0];
    shaft
        .neighbours()
        .into_iter()
        .any(|landing| grid.distance_in(&reach, landing).is_some())
}

fn out_of_fuel(mine: &Mine, may_fetch: bool) -> bool {
    let generator: &Generator = mine.get(mine.generator());
    let player: &Player = mine.get(mine.player());
    if mine.cage_is_here() || generator.fuel > 0 || player.cans > 0 {
        return false;
    }
    if !may_fetch {
        return true;
    }
    let grid = ground(mine);
    let at = mine.location(mine.player());
    let reach = grid.walking_distances(grid.tile_at(at.x, at.y));
    !mine.world().query::<FuelCan>().into_iter().any(|(can, _)| {
        let at = mine.location(can);
        grid.distance_in(&reach, grid.tile_at(at.x, at.y)).is_some()
    })
}
