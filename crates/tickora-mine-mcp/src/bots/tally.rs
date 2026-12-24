use std::collections::{BTreeMap, BTreeSet};

use tickora_core::noise::Noise;
use tickora_mine::{
    BELL_LOUDNESS, CLICK_LOUDNESS, CRANK_LOUDNESS, FuelCan, GENERATOR_START_LOUDNESS, Generator,
    Grid, LAMP_LOUDNESS, LUMP_LOUDNESS, Mine, Mode, Monster, Outcome, PICKUP_LOUDNESS,
    POUR_LOUDNESS, PROP_LOUDNESS, Player, ROOF_LOUDNESS, RUN_LOUDNESS, STRIKE_LOUDNESS, Tile,
    WALK_LOUDNESS, WALL_LOUDNESS, WIND_LOUDNESS, monster,
};

use tickora_mine::grid::{BROKEN_WALL, LIFT, PICKAXE, WEAK_WALL};

use super::{Tool, ground};

const CHECK_EVERY_TICKS: u64 = 60;
const MOMENT_TICKS: u64 = 600;
const CLOSER_CM: f64 = 300.0;

pub(super) struct Moment {
    all: &'static str,
    shaken_off: &'static str,
    caught: &'static str,
    came_closer: &'static str,
}

pub(super) const THROW: Moment = Moment {
    all: "moments to throw",
    shaken_off: "moments to throw, not hunted 10 s later",
    caught: "moments to throw, caught within 10 s",
    came_closer: "moments to throw, it came 3 m closer",
};
pub(super) const KNOCK: Moment = Moment {
    all: "moments to knock a prop out",
    shaken_off: "moments to knock a prop out, not hunted 10 s later",
    caught: "moments to knock a prop out, caught within 10 s",
    came_closer: "moments to knock a prop out, it came 3 m closer",
};

struct Watch {
    moment: &'static Moment,
    until: u64,
    apart_cm: f64,
    nearest_cm: f64,
}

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
    armed: bool,
    broken: usize,
    laden: bool,
    lumps: u32,
    propped: Option<usize>,
    last_progress: u64,
    watches: Vec<Watch>,
}

impl Tally {
    pub fn add(&mut self, name: &'static str, by: i64) {
        *self.counts.entry(name).or_default() += by;
    }

    pub fn mark(&mut self, name: &'static str) {
        self.counts.insert(name, 1);
    }

    pub fn has(&self, name: &str) -> bool {
        self.counts.contains_key(name)
    }

    pub fn watch(&mut self, moment: &'static Moment, tick: u64, apart_cm: f64) {
        if self.watches.iter().any(|w| w.moment.all == moment.all) {
            return;
        }
        self.add(moment.all, 1);
        self.watches.push(Watch {
            moment,
            until: tick + MOMENT_TICKS,
            apart_cm,
            nearest_cm: apart_cm,
        });
    }

    pub fn follow_the_watches(&mut self, tick: u64, mine: &Mine, apart_cm: f64) {
        let outcome = mine.outcome();
        let hunted = mine.get::<Monster>(mine.monster()).mode == Mode::Hunt;
        for mut watch in std::mem::take(&mut self.watches) {
            watch.nearest_cm = watch.nearest_cm.min(apart_cm);
            if outcome == Outcome::Playing && tick < watch.until {
                self.watches.push(watch);
                continue;
            }
            let moment = watch.moment;
            if outcome == Outcome::Caught {
                self.add(moment.caught, 1);
            } else if outcome == Outcome::Escaped || !hunted {
                self.add(moment.shaken_off, 1);
            }
            let closer = watch.apart_cm - watch.nearest_cm >= CLOSER_CM;
            self.add(moment.came_closer, i64::from(closer));
        }
    }

    pub fn note(&mut self, tick: u64, mine: &Mine, forbidden: &BTreeSet<Tool>) {
        self.follow_the_noise(mine);
        self.follow_the_player(tick, mine);
        if tick.is_multiple_of(CHECK_EVERY_TICKS) {
            let may_fetch = !forbidden.contains(&Tool::Cans);
            let may_dig = !forbidden.contains(&Tool::Pickaxe);
            let dry = out_of_fuel(mine, may_fetch, false);
            let may_crank = !forbidden.contains(&Tool::Crank);
            if dry && self.dry_at.is_none() {
                self.dry_at = Some(tick);
            }
            self.stranded =
                dry && !(may_crank && lift_in_reach(mine)) && out_of_fuel(mine, may_fetch, may_dig);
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
                    if let Some(came) = self.lure.and_then(came_for) {
                        self.add(came, 1);
                    }
                }
                Mode::Hunt => {
                    self.add("hunts", 1);
                    self.hunt_from = self.lure.filter(|_| self.before != Mode::Patrol);
                    if let Some(hunt) = self.hunt_from.and_then(hunt_after) {
                        self.add(hunt, 1);
                    }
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
        if mine.has_pickaxe() && !self.armed {
            self.armed = true;
            self.add("pickaxe taken", 1);
            progress = true;
        }
        self.add("ticks digging", i64::from(mine.swing().is_some()));
        let broken = mine.walls().filter(|wall| wall.broken).count();
        if broken > self.broken {
            self.add("walls broken", (broken - self.broken) as i64);
            progress = true;
        }
        self.broken = broken;
        let laden = mine.has_prop();
        let propped = mine.roofs().filter(|roof| roof.is_propped()).count();
        let before = self.propped.unwrap_or(propped);
        if laden && !self.laden {
            self.add("props taken", 1);
        }
        if propped > before {
            self.add("roofs propped", 1);
            progress = true;
        }
        if propped < before {
            self.add("props knocked out", 1);
            progress = true;
        }
        if self.laden && !laden && propped == before {
            self.add("props dropped", 1);
        }
        self.add("coal thrown", i64::from(self.lumps > mine.lumps()));
        self.lumps = mine.lumps();
        self.laden = laden;
        self.propped = Some(propped);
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
        (STRIKE_LOUDNESS, "the pickaxe"),
        (WALL_LOUDNESS, "a wall breaking"),
        (PROP_LOUDNESS, "a prop"),
        (LUMP_LOUDNESS, "a thrown lump"),
    ]
    .into_iter()
    .find(|(loudness, _)| *loudness == noise.loudness)
    .map_or("another noise", |(_, name)| name)
}

fn came_for(lure: &str) -> Option<&'static str> {
    match lure {
        "the pickaxe" | "a wall breaking" => Some("came to look at the digging"),
        "a prop" | "a roof fall" => Some("came to look at a prop or a fall"),
        "a thrown lump" => Some("came to look at a lump"),
        _ => None,
    }
}

fn hunt_after(lure: &str) -> Option<&'static str> {
    match lure {
        "the pickaxe" | "a wall breaking" => Some("hunts that the digging began"),
        "a prop" | "a roof fall" => Some("hunts that a prop or a fall began"),
        "a thrown lump" => Some("hunts that a lump began"),
        _ => None,
    }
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

fn pickaxe_in_reach(grid: &Grid, here: Tile) -> bool {
    grid.marked(PICKAXE)
        .into_iter()
        .any(|tile| grid.path(here, tile).is_some())
}

fn out_of_fuel(mine: &Mine, may_fetch: bool, may_dig: bool) -> bool {
    let generator: &Generator = mine.get(mine.generator());
    let player: &Player = mine.get(mine.player());
    if mine.cage_is_here() || generator.fuel > 0 || player.cans > 0 {
        return false;
    }
    if !may_fetch {
        return true;
    }
    let at = mine.location(mine.player());
    let mut grid = ground(mine).clone();
    let here = grid.tile_at(at.x, at.y);
    if may_dig && (mine.has_pickaxe() || pickaxe_in_reach(&grid, here)) {
        for wall in grid.marked(WEAK_WALL) {
            grid.set_cell(wall, BROKEN_WALL)
                .expect("the legend has a broken wall");
        }
    }
    let reach = grid.walking_distances(here);
    !mine.world().query::<FuelCan>().into_iter().any(|(can, _)| {
        let at = mine.location(can);
        grid.distance_in(&reach, grid.tile_at(at.x, at.y)).is_some()
    })
}
