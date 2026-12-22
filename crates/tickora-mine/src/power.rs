use std::collections::BTreeSet;

use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::component::Generator;
use crate::grid::{Grid, TILE_CM, Tile};
use crate::movement;

pub const START_FUEL: u32 = 1_200;
pub const MAX_FUEL: u32 = 10_800;
pub const CAN_FUEL: u32 = 3_600;
pub const LAMP_REACH_CM: i32 = 450;
pub const GENERATOR_REACH_CM: i32 = 200;
pub const CAN_REACH_CM: i32 = 150;
pub const LIFT_REACH_CM: i32 = 200;
pub const WINCH_TICKS: u32 = 1_500;
pub const LIFT_REFUSED_TICKS: u32 = 180;
pub const LAMP_CHARGE_TICKS: u32 = 2_400;
pub const LAMP_DIM_TICKS: u32 = 600;
pub const LAMP_WIND_PER_TICK: u32 = 10;
pub const FLICKER_RARE_TICKS: u32 = 1_800;
pub const FLICKER_HEAVY_TICKS: u32 = 300;

const _: () = assert!(START_FUEL < WINCH_TICKS);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    PickUp(Entity),
    Pour,
    Start,
    Stop,
    NoFuel,
    StartWinch,
    Winching,
    NoPower,
}

impl Action {
    pub fn prompt(self) -> &'static str {
        match self {
            Action::PickUp(_) => "E  PICK UP FUEL",
            Action::Pour => "E  POUR FUEL",
            Action::Start => "E  START GENERATOR",
            Action::Stop => "E  STOP GENERATOR",
            Action::NoFuel => "NO FUEL",
            Action::StartWinch => "E  START THE WINCH",
            Action::Winching => "STAY BY THE LIFT",
            Action::NoPower => "THE LIFT HAS NO POWER",
        }
    }
}

pub fn action(
    grid: &Grid,
    at: Location,
    carried: u32,
    generator: Generator,
    winching: bool,
    cans: &[(Entity, Location)],
) -> Option<Action> {
    let reach = Fx::from_int(CAN_REACH_CM);
    let can = cans
        .iter()
        .map(|(entity, can)| (movement::distance(at, *can), *entity))
        .filter(|(distance, _)| *distance <= reach)
        .min_by_key(|(distance, entity)| (*distance, entity.index()));
    if let Some((_, entity)) = can {
        return Some(Action::PickUp(entity));
    }
    let engine = distance_to(grid, b'G', at).filter(|d| *d <= Fx::from_int(GENERATOR_REACH_CM));
    let lift = distance_to(grid, b'L', at).filter(|d| *d <= Fx::from_int(LIFT_REACH_CM));
    let at_lift = lift.is_some_and(|lift| engine.is_none_or(|engine| lift < engine));
    if at_lift {
        return Some(if !generator.running {
            Action::NoPower
        } else if winching {
            Action::Winching
        } else {
            Action::StartWinch
        });
    }
    engine?;
    Some(if carried > 0 && generator.fuel <= MAX_FUEL - CAN_FUEL {
        Action::Pour
    } else if generator.running {
        Action::Stop
    } else if generator.fuel > 0 {
        Action::Start
    } else {
        Action::NoFuel
    })
}

pub fn by_lift(grid: &Grid, at: Location) -> bool {
    distance_to(grid, b'L', at).is_some_and(|d| d <= Fx::from_int(LIFT_REACH_CM))
}

fn distance_to(grid: &Grid, cell: u8, at: Location) -> Option<Fx> {
    let tile = *grid.find(cell).first()?;
    Some(distance_to_edge(grid.centre(tile), at))
}

fn distance_to_edge(centre: Location, at: Location) -> Fx {
    let half = Fx::from_int(TILE_CM / 2);
    let mut nearest = at;
    nearest.x = at.x.max(centre.x - half).min(centre.x + half);
    nearest.y = at.y.max(centre.y - half).min(centre.y + half);
    movement::distance(at, nearest)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flicker {
    Steady,
    Rare,
    Heavy,
}

pub fn flicker(generator: Generator) -> Flicker {
    if generator.fuel <= FLICKER_HEAVY_TICKS {
        Flicker::Heavy
    } else if generator.fuel <= FLICKER_RARE_TICKS {
        Flicker::Rare
    } else {
        Flicker::Steady
    }
}

pub fn burn(generator: &mut Generator) -> bool {
    if !generator.running {
        return false;
    }
    generator.fuel = generator.fuel.saturating_sub(1);
    generator.running = generator.fuel > 0;
    !generator.running
}

pub fn pour(generator: &mut Generator, can: u32) {
    generator.fuel = generator.fuel.saturating_add(can).min(MAX_FUEL);
}

pub fn lit_tiles(grid: &Grid) -> BTreeSet<Tile> {
    grid.tiles()
        .filter(|tile| !grid.blocks_walking(*tile) && is_lit(grid, &grid.centre(*tile)))
        .collect()
}

pub fn is_lit(grid: &Grid, at: &Location) -> bool {
    let reach = Fx::from_int(LAMP_REACH_CM);
    grid.tiles()
        .filter(|tile| grid.cell(*tile) == b'o')
        .map(|tile| grid.centre(tile))
        .any(|lamp| movement::distance(*at, lamp) <= reach && grid.line_clear(at, &lamp))
}
