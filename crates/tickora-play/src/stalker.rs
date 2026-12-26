use std::cmp::Reverse;
use std::collections::BTreeSet;

use tickora_core::ecs::{Component, Entity, FieldValue, Fields, World};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::{self, HeardNoise, Hearing, Location, Noise};
use tickora_core::rng::Rng;

use crate::director::pick;
use crate::grid::{Grid, Tile};
use crate::mover::{approach, distance, footfall};
use crate::place::{Place, advance_through};
pub use crate::place::{advance, within_reach};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    #[default]
    Patrol,
    Investigate,
    Hunt,
    Search,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Patrol => "patrol",
            Mode::Investigate => "investigate",
            Mode::Hunt => "hunt",
            Mode::Search => "search",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Temper {
    pub patrol_cm_per_tick: Fx,
    pub wait_ticks: u32,
    pub search_ticks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StalkerTuning {
    pub shy: Temper,
    pub bold: Temper,
    pub investigate_cm_per_tick: Fx,
    pub hunt_cm_per_tick: Fx,
    pub stride_cm: i32,
    pub catch_cm: i32,
    pub sight_lit_cm: i32,
    pub sight_dark_cm: i32,
    pub sight_cosine_squared: (u16, u16),
    pub loud: Fx,
    pub turn_ticks: u32,
    pub prowl_picks: u32,
    pub drone_picks: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stalker {
    pub mode: Mode,
    pub target: Tile,
    pub facing: Tile,
    pub timer: u32,
    pub stride: Fx,
    pub sees_quarry: bool,
    pub drawn: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quarry {
    pub at: Location,
    pub lit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heard {
    pub at: Location,
    pub loudness: Fx,
}

impl Heard {
    pub fn loudest<'a>(
        listener: Location,
        hears_to: Fx,
        noises: impl IntoIterator<Item = &'a Noise>,
    ) -> Option<Heard> {
        let hearing = Hearing { range: hears_to };
        noises
            .into_iter()
            .filter(|noise| noise::hears(&listener, &hearing, noise))
            .min_by_key(|noise| Reverse(noise.loudness))
            .map(|noise| Heard {
                at: noise.location,
                loudness: noise.loudness,
            })
    }

    pub fn this_tick(
        world: &World,
        listener: Entity,
        tick: u64,
        instigator: Entity,
    ) -> Option<Heard> {
        world
            .get::<HeardNoise>(listener)
            .filter(|heard| heard.tick == tick && heard.instigator == Some(instigator))
            .map(|heard| Heard {
                at: heard.location,
                loudness: heard.loudness,
            })
    }
}

pub fn hears_drone(world: &World, listener: Entity, noise: Noise) -> Option<Location> {
    let at = world.get::<Location>(listener)?;
    let hearing = world.get::<Hearing>(listener)?;
    noise::hears(at, hearing, &noise).then_some(noise.location)
}

#[derive(Clone, Copy, Debug)]
pub struct Senses<'a> {
    pub quarry: Quarry,
    pub heard: Option<Heard>,
    pub shunned_light: Option<&'a BTreeSet<Tile>>,
    pub drone: Option<Location>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub to: Location,
    pub before: Mode,
    pub after: Mode,
    pub alerted: bool,
    pub footfall: bool,
    pub caught: bool,
}

impl Stalker {
    pub fn at(tile: Tile) -> Stalker {
        Stalker {
            mode: Mode::Patrol,
            target: tile,
            facing: Tile::new(tile.row + 1, tile.column),
            timer: 0,
            stride: Fx::ZERO,
            sees_quarry: false,
            drawn: false,
        }
    }

    pub fn step(
        &mut self,
        tuning: &StalkerTuning,
        place: &impl Place,
        from: Location,
        senses: Senses,
        rng: &mut Rng,
    ) -> Report {
        let Senses {
            quarry,
            heard,
            shunned_light,
            drone,
        } = senses;
        let before = self.mode;
        let mut alerted = false;
        let grid = place.grid();
        let here = place.tile_of(from);
        let there = place.tile_of(quarry.at);
        let stands = grid.tile_at(from.x, from.y);
        let distances = grid.walking_distances(here);
        let reachable = |tile: Tile| grid.distance_in(&distances, tile).is_some();
        let shy = shunned_light.is_some();
        let temper = if shy { tuning.shy } else { tuning.bold };
        let lit = |tile: Tile| shunned_light.is_some_and(|light| light.contains(&tile));
        let dark = |tile: Tile| !lit(tile);

        self.sees_quarry = sees(place, tuning, self.facing, from, quarry);
        let lure = drone.filter(|_| tuning.drone_picks > 0).map(|at| Lure {
            at,
            picks: tuning.drone_picks,
        });
        let mut answered = false;
        if self.sees_quarry && reachable(there) {
            alerted = self.mode != Mode::Hunt;
            self.mode = Mode::Hunt;
            self.target = there;
            self.timer = 0;
            self.drawn = false;
        } else if let Some(noise) = heard {
            let loud = noise.loudness >= tuning.loud;
            let tile = place.tile_of(noise.at);
            let ignored = shy && !loud && self.mode != Mode::Hunt;
            if !ignored && reachable(tile) {
                if self.mode != Mode::Hunt {
                    self.mode = Mode::Investigate;
                    self.timer = 0;
                    self.drawn = loud;
                }
                self.target = tile;
                answered = true;
            }
        }

        if shy && self.mode == Mode::Investigate && !self.drawn {
            self.mode = Mode::Patrol;
            self.target = here;
        }
        if self.mode == Mode::Patrol && !self.drawn && lit(here) {
            self.target = home(grid, here, &dark, lure, rng);
            self.timer = 0;
            self.drawn = true;
        }
        let kept_out = shy && self.mode == Mode::Patrol && !self.drawn;
        if kept_out
            && grid
                .distance_in(&grid.walking_distances_through(here, dark), self.target)
                .is_none()
        {
            self.target = skulk(grid, here, &dark, lure, rng);
        }
        let cut_off = self.target != here && !reachable(self.target);
        match self.mode {
            Mode::Hunt | Mode::Investigate if cut_off => {
                self.mode = Mode::Search;
                self.timer = temper.search_ticks;
            }
            Mode::Patrol if cut_off && shy => self.target = home(grid, here, &dark, lure, rng),
            Mode::Patrol if cut_off => {
                self.target = prowl(grid, here, there, tuning.prowl_picks, lure, rng);
            }
            _ => {}
        }

        let speed = match self.mode {
            Mode::Patrol if self.timer > 0 => Fx::ZERO,
            Mode::Patrol => temper.patrol_cm_per_tick,
            Mode::Investigate => tuning.investigate_cm_per_tick,
            Mode::Hunt => tuning.hunt_cm_per_tick,
            Mode::Search => Fx::ZERO,
        };
        let knows = self.sees_quarry || answered && self.target == there;
        let to = if speed == Fx::ZERO {
            from
        } else if knows && place.within_reach(from, quarry.at) {
            approach(from, quarry.at, speed)
        } else if kept_out {
            advance_through(grid, from, self.target, speed, dark)
        } else {
            place.step_towards(from, self.target, speed)
        };
        if to != from {
            self.facing = place.ahead(from, to);
        }
        let footfall = footfall(&mut self.stride, distance(from, to), tuning.stride_cm);
        let caught = distance(to, quarry.at) <= Fx::from_int(tuning.catch_cm)
            && place.within_arms(&to, &quarry.at);

        match self.mode {
            Mode::Search => {
                self.timer = self.timer.saturating_sub(1);
                if self.timer == 0 {
                    self.mode = Mode::Patrol;
                    self.drawn = shy;
                    self.target = if shy {
                        home(grid, here, &dark, lure, rng)
                    } else {
                        prowl(grid, here, there, tuning.prowl_picks, lure, rng)
                    };
                } else if self.timer.is_multiple_of(tuning.turn_ticks) {
                    self.facing = turned(stands, self.facing);
                }
            }
            Mode::Patrol if self.timer > 0 => {
                self.timer -= 1;
                if self.timer.is_multiple_of(tuning.turn_ticks) {
                    self.facing = turned(stands, self.facing);
                }
                if self.timer == 0 {
                    self.target = if shy {
                        skulk(grid, here, &dark, lure, rng)
                    } else {
                        prowl(grid, here, there, tuning.prowl_picks, lure, rng)
                    };
                }
            }
            _ if to == place.centre(self.target) && !self.sees_quarry => {
                if self.mode == Mode::Patrol {
                    self.drawn = false;
                    self.timer = temper.wait_ticks;
                } else {
                    self.mode = Mode::Search;
                    self.timer = temper.search_ticks;
                }
            }
            _ => {}
        }

        Report {
            to,
            before,
            after: self.mode,
            alerted,
            footfall,
            caught,
        }
    }
}

impl Component for Stalker {
    const NAME: &'static str = "stalker";

    fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_len_prefixed(self.mode.name().as_bytes());
        for tile in [self.target, self.facing] {
            hasher.write_i32(tile.row);
            hasher.write_i32(tile.column);
        }
        hasher.write_u32(self.timer);
        self.stride.hash_into(hasher);
        hasher.write_bool(self.sees_quarry);
        hasher.write_bool(self.drawn);
    }

    fn fields(&self) -> Fields {
        let int = |value: i32| FieldValue::Int(i64::from(value));
        vec![
            ("mode", FieldValue::Text(self.mode.name().to_string())),
            ("target_row", int(self.target.row)),
            ("target_column", int(self.target.column)),
            ("facing_row", int(self.facing.row)),
            ("facing_column", int(self.facing.column)),
            ("timer", FieldValue::Int(i64::from(self.timer))),
            ("stride", FieldValue::Fx(self.stride)),
            ("sees_quarry", FieldValue::Bool(self.sees_quarry)),
            ("drawn", FieldValue::Bool(self.drawn)),
        ]
    }
}

pub fn sees(
    place: &impl Place,
    tuning: &StalkerTuning,
    facing: Tile,
    from: Location,
    quarry: Quarry,
) -> bool {
    let range = if quarry.lit {
        tuning.sight_lit_cm
    } else {
        tuning.sight_dark_cm
    };
    if distance(from, quarry.at) > Fx::from_int(range) {
        return false;
    }
    let here = place.grid().tile_at(from.x, from.y);
    let ahead_x = i128::from(here.row - facing.row);
    let ahead_y = i128::from(facing.column - here.column);
    let x = i128::from(quarry.at.x.raw()) - i128::from(from.x.raw());
    let y = i128::from(quarry.at.y.raw()) - i128::from(from.y.raw());
    let dot = ahead_x * x + ahead_y * y;
    let (part, whole) = tuning.sight_cosine_squared;
    let (part, whole) = (i128::from(part), i128::from(whole));
    let inside_cone = dot >= 0
        && whole * dot * dot >= part * (ahead_x * ahead_x + ahead_y * ahead_y) * (x * x + y * y);
    inside_cone && place.clear(&from, &quarry.at)
}

pub(crate) fn turned(here: Tile, facing: Tile) -> Tile {
    let (row, column) = (facing.row - here.row, facing.column - here.column);
    Tile::new(here.row + column, here.column - row)
}

#[derive(Clone, Copy)]
pub(crate) struct Lure {
    pub at: Location,
    pub picks: u32,
}

fn skulk(
    grid: &Grid,
    here: Tile,
    dark: &impl Fn(Tile) -> bool,
    lure: Option<Lure>,
    rng: &mut Rng,
) -> Tile {
    let distances = grid.walking_distances_through(here, dark);
    let reachable = |tile: &Tile| *tile != here && grid.distance_in(&distances, *tile).is_some();
    let mut choices: Vec<Tile> = grid
        .tiles()
        .filter(|tile| grid.is_dead_end(*tile) && reachable(tile))
        .collect();
    if choices.is_empty() {
        choices = grid.tiles().filter(reachable).collect();
    }
    pick_near(grid, &choices, lure, rng).unwrap_or(here)
}

fn home(
    grid: &Grid,
    here: Tile,
    dark: &impl Fn(Tile) -> bool,
    lure: Option<Lure>,
    rng: &mut Rng,
) -> Tile {
    let distances = grid.walking_distances(here);
    let choices: Vec<Tile> = grid
        .tiles()
        .filter(|tile| *tile != here && dark(*tile) && grid.is_dead_end(*tile))
        .filter(|tile| grid.distance_in(&distances, *tile).is_some())
        .collect();
    pick_near(grid, &choices, lure, rng).unwrap_or_else(|| skulk(grid, here, dark, lure, rng))
}

pub(crate) fn pick_near(
    grid: &Grid,
    choices: &[Tile],
    lure: Option<Lure>,
    rng: &mut Rng,
) -> Option<Tile> {
    let Some(lure) = lure else {
        return pick(choices, rng);
    };
    (0..lure.picks)
        .filter_map(|_| pick(choices, rng))
        .min_by_key(|tile| distance(grid.centre(*tile), lure.at))
}

fn prowl(
    grid: &Grid,
    here: Tile,
    quarry: Tile,
    picks: u32,
    lure: Option<Lure>,
    rng: &mut Rng,
) -> Tile {
    let from_here = grid.walking_distances(here);
    let choices: Vec<Tile> = grid
        .tiles()
        .filter(|tile| *tile != here && grid.distance_in(&from_here, *tile).is_some())
        .collect();
    if lure.is_some() {
        return pick_near(grid, &choices, lure, rng).unwrap_or(here);
    }
    let from_quarry = grid.walking_distances(quarry);
    (0..picks)
        .filter_map(|_| pick(&choices, rng))
        .min_by_key(|tile| grid.distance_in(&from_quarry, *tile).unwrap_or(u32::MAX))
        .unwrap_or(here)
}
