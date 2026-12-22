use std::collections::BTreeSet;

use tickora_core::ecs::{Entity, World};
use tickora_core::fx::Fx;
use tickora_core::noise::{self, HeardNoise, Location};
use tickora_core::rng::Rng;

use crate::component::{Mode, Monster};
use crate::grid::{Grid, Tile};
use crate::movement;

pub const PATROL_CM_PER_TICK: i32 = 3;
pub const PROWL_CM_PER_TICK: i32 = 4;
pub const INVESTIGATE_CM_PER_TICK: i32 = 5;
pub const HUNT_CM_PER_TICK: i32 = 6;
pub const STRIDE_CM: i32 = 150;
pub const CATCH_CM: i32 = 110;
pub const SIGHT_LIT_CM: i32 = 2_400;
pub const SIGHT_DARK_CM: i32 = 240;
pub const HEARING_CM: i32 = 2_400;
pub const SEARCH_TICKS: u32 = 180;
pub const TURN_TICKS: u32 = 45;
pub const WAIT_LIT_TICKS: u32 = 120;
pub const WAIT_DARK_TICKS: u32 = 30;
pub const SEARCH_DARK_TICKS: u32 = 90;
pub const PROWL_PICKS: u32 = 3;
pub const LOUD: Fx = Fx::from_raw(3_221_225_472);

#[derive(Clone, Copy, Debug)]
pub struct Quarry {
    pub entity: Entity,
    pub at: Location,
    pub lit: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub alerted: bool,
    pub footfall: bool,
    pub caught: bool,
    pub from: Mode,
    pub to: Mode,
}

pub fn step(
    world: &mut World,
    grid: &Grid,
    tick: u64,
    rng: &mut Rng,
    entity: Entity,
    quarry: Quarry,
    lamps: Option<&BTreeSet<Tile>>,
) -> Report {
    noise::hear(world, tick);
    let heard = world
        .get::<HeardNoise>(entity)
        .filter(|heard| heard.tick == tick && heard.instigator == Some(quarry.entity))
        .map(|heard| (heard.location, heard.loudness >= LOUD));
    let from = *world
        .get::<Location>(entity)
        .expect("the monster stands somewhere");
    let mut monster = *world
        .get::<Monster>(entity)
        .expect("the monster entity has its component");
    let mut report = Report {
        from: monster.mode,
        ..Report::default()
    };
    let here = grid.tile_at(from.x, from.y);
    let there = grid.tile_at(quarry.at.x, quarry.at.y);
    let distances = grid.walking_distances(here);
    let reachable = |tile: Tile| grid.distance_in(&distances, tile).is_some();

    let lit = |tile: Tile| lamps.is_some_and(|lamps| lamps.contains(&tile));
    let dark = |tile: Tile| !lit(tile);

    monster.sees_player = sees(grid, &monster, from, quarry);
    let mut answered = false;
    if monster.sees_player && reachable(there) {
        report.alerted = monster.mode != Mode::Hunt;
        monster.mode = Mode::Hunt;
        monster.target = there;
        monster.timer = 0;
        monster.drawn = false;
    } else if let Some((noise, loud)) = heard {
        let tile = grid.tile_at(noise.x, noise.y);
        let ignored = lamps.is_some() && !loud && monster.mode != Mode::Hunt;
        if !ignored && reachable(tile) {
            if monster.mode != Mode::Hunt {
                monster.mode = Mode::Investigate;
                monster.timer = 0;
                monster.drawn = loud;
            }
            monster.target = tile;
            answered = true;
        }
    }

    if lamps.is_some() && monster.mode == Mode::Investigate && !monster.drawn {
        monster.mode = Mode::Patrol;
        monster.target = here;
    }
    if monster.mode == Mode::Patrol && !monster.drawn && lit(here) {
        monster.target = home(grid, here, &dark, rng);
        monster.timer = 0;
        monster.drawn = true;
    }
    let kept_out = lamps.is_some() && monster.mode == Mode::Patrol && !monster.drawn;
    if kept_out
        && grid
            .distance_in(&grid.walking_distances_through(here, dark), monster.target)
            .is_none()
    {
        monster.target = skulk(grid, here, &dark, rng);
    }

    let speed = match monster.mode {
        Mode::Patrol if monster.timer > 0 => 0,
        Mode::Patrol if lamps.is_none() => PROWL_CM_PER_TICK,
        Mode::Patrol => PATROL_CM_PER_TICK,
        Mode::Investigate => INVESTIGATE_CM_PER_TICK,
        Mode::Hunt => HUNT_CM_PER_TICK,
        Mode::Search => 0,
    };
    let knows = monster.sees_player || answered;
    let to = if speed == 0 {
        from
    } else if knows && within_reach(grid, here, there) {
        approach(from, quarry.at, Fx::from_int(speed))
    } else if kept_out {
        advance_through(grid, from, monster.target, Fx::from_int(speed), dark)
    } else {
        advance(grid, from, monster.target, Fx::from_int(speed))
    };
    if to != from {
        monster.facing = ahead(grid, from, to);
    }
    let travelled = movement::distance(from, to);
    report.footfall = movement::footfall(&mut monster.stride, travelled, STRIDE_CM);

    report.caught = movement::distance(to, quarry.at) <= Fx::from_int(CATCH_CM)
        && grid.line_clear(&to, &quarry.at);

    match monster.mode {
        Mode::Search => {
            monster.timer = monster.timer.saturating_sub(1);
            if monster.timer == 0 {
                monster.mode = Mode::Patrol;
                monster.drawn = lamps.is_some();
                monster.target = if lamps.is_none() {
                    prowl(grid, here, there, rng)
                } else {
                    home(grid, here, &dark, rng)
                };
            } else if monster.timer.is_multiple_of(TURN_TICKS) {
                monster.facing = turned(here, monster.facing);
            }
        }
        Mode::Patrol if monster.timer > 0 => {
            monster.timer -= 1;
            if monster.timer.is_multiple_of(TURN_TICKS) {
                monster.facing = turned(here, monster.facing);
            }
            if monster.timer == 0 {
                monster.target = if lamps.is_none() {
                    prowl(grid, here, there, rng)
                } else {
                    skulk(grid, here, &dark, rng)
                };
            }
        }
        _ if to == grid.centre(monster.target) && !monster.sees_player => {
            if monster.mode == Mode::Patrol {
                monster.drawn = false;
                monster.timer = if lamps.is_none() {
                    WAIT_DARK_TICKS
                } else {
                    WAIT_LIT_TICKS
                };
            } else {
                monster.mode = Mode::Search;
                monster.timer = if lamps.is_none() {
                    SEARCH_DARK_TICKS
                } else {
                    SEARCH_TICKS
                };
            }
        }
        _ => {}
    }

    report.to = monster.mode;
    *world
        .get_mut::<Location>(entity)
        .expect("the monster stands somewhere") = to;
    *world
        .get_mut::<Monster>(entity)
        .expect("the monster entity has its component") = monster;
    report
}

pub fn sees(grid: &Grid, monster: &Monster, from: Location, quarry: Quarry) -> bool {
    let range = if quarry.lit {
        SIGHT_LIT_CM
    } else {
        SIGHT_DARK_CM
    };
    if movement::distance(from, quarry.at) > Fx::from_int(range) {
        return false;
    }
    let here = grid.tile_at(from.x, from.y);
    let ahead_x = i128::from(here.row - monster.facing.row);
    let ahead_y = i128::from(monster.facing.column - here.column);
    let x = i128::from(quarry.at.x.raw()) - i128::from(from.x.raw());
    let y = i128::from(quarry.at.y.raw()) - i128::from(from.y.raw());
    let dot = ahead_x * x + ahead_y * y;
    let inside_cone =
        dot >= 0 && 4 * dot * dot >= (ahead_x * ahead_x + ahead_y * ahead_y) * (x * x + y * y);
    inside_cone && grid.line_clear(&from, &quarry.at)
}

pub fn within_reach(grid: &Grid, here: Tile, there: Tile) -> bool {
    let near = (here.row - there.row).abs() <= 1 && (here.column - there.column).abs() <= 1;
    near && [here.row, there.row].into_iter().all(|row| {
        [here.column, there.column]
            .into_iter()
            .all(|column| !grid.blocks_walking(Tile::new(row, column)))
    })
}

pub fn advance(grid: &Grid, from: Location, target: Tile, speed: Fx) -> Location {
    advance_through(grid, from, target, speed, |_| true)
}

fn advance_through(
    grid: &Grid,
    from: Location,
    target: Tile,
    speed: Fx,
    passable: impl Fn(Tile) -> bool,
) -> Location {
    let here = grid.tile_at(from.x, from.y);
    let next = if here == target {
        target
    } else {
        match grid.next_step_through(here, target, passable) {
            Some(next) => next,
            None => return from,
        }
    };
    approach(from, grid.centre(next), speed)
}

fn approach(from: Location, to: Location, speed: Fx) -> Location {
    let length = movement::distance(from, to);
    if length <= speed {
        let mut arrived = from;
        arrived.x = to.x;
        arrived.y = to.y;
        return arrived;
    }
    let part = |from: Fx, to: Fx| {
        let delta = i128::from(to.raw()) - i128::from(from.raw());
        let step = delta * i128::from(speed.raw()) / i128::from(length.raw());
        from + Fx::from_raw(step as i64)
    };
    let mut next = from;
    next.x = part(from.x, to.x);
    next.y = part(from.y, to.y);
    next
}

fn ahead(grid: &Grid, from: Location, to: Location) -> Tile {
    let here = grid.tile_at(to.x, to.y);
    let x = (to.x - from.x).raw();
    let y = (to.y - from.y).raw();
    if x.unsigned_abs() >= y.unsigned_abs() {
        Tile::new(here.row - x.signum() as i32, here.column)
    } else {
        Tile::new(here.row, here.column + y.signum() as i32)
    }
}

fn turned(here: Tile, facing: Tile) -> Tile {
    let (row, column) = (facing.row - here.row, facing.column - here.column);
    Tile::new(here.row + column, here.column - row)
}

fn skulk(grid: &Grid, here: Tile, dark: &impl Fn(Tile) -> bool, rng: &mut Rng) -> Tile {
    let distances = grid.walking_distances_through(here, dark);
    let reachable = |tile: &Tile| *tile != here && grid.distance_in(&distances, *tile).is_some();
    let mut choices: Vec<Tile> = grid
        .tiles()
        .filter(|tile| grid.is_dead_end(*tile) && reachable(tile))
        .collect();
    if choices.is_empty() {
        choices = grid.tiles().filter(reachable).collect();
    }
    pick(&choices, rng).unwrap_or(here)
}

fn home(grid: &Grid, here: Tile, dark: &impl Fn(Tile) -> bool, rng: &mut Rng) -> Tile {
    let distances = grid.walking_distances(here);
    let choices: Vec<Tile> = grid
        .tiles()
        .filter(|tile| *tile != here && dark(*tile) && grid.is_dead_end(*tile))
        .filter(|tile| grid.distance_in(&distances, *tile).is_some())
        .collect();
    pick(&choices, rng).unwrap_or_else(|| skulk(grid, here, dark, rng))
}

fn prowl(grid: &Grid, here: Tile, quarry: Tile, rng: &mut Rng) -> Tile {
    let from_here = grid.walking_distances(here);
    let from_quarry = grid.walking_distances(quarry);
    let choices: Vec<Tile> = grid
        .tiles()
        .filter(|tile| *tile != here && grid.distance_in(&from_here, *tile).is_some())
        .collect();
    (0..PROWL_PICKS)
        .filter_map(|_| pick(&choices, rng))
        .min_by_key(|tile| grid.distance_in(&from_quarry, *tile).unwrap_or(u32::MAX))
        .unwrap_or(here)
}

fn pick(choices: &[Tile], rng: &mut Rng) -> Option<Tile> {
    match choices.len() {
        0 => None,
        count => Some(choices[rng.below(count as u32) as usize]),
    }
}
