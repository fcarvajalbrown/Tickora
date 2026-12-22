use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::component::Generator;
use crate::grid::{Grid, TILE_CM};
use crate::movement;

pub const START_FUEL: u32 = 3_600;
pub const MAX_FUEL: u32 = 10_800;
pub const CAN_FUEL: u32 = 2_700;
pub const LAMP_REACH_CM: i32 = 450;
pub const GENERATOR_REACH_CM: i32 = 200;
pub const CAN_REACH_CM: i32 = 150;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    PickUp(Entity),
    Pour,
    Start,
    Stop,
    NoFuel,
}

impl Action {
    pub fn prompt(self) -> &'static str {
        match self {
            Action::PickUp(_) => "E  PICK UP FUEL",
            Action::Pour => "E  POUR FUEL",
            Action::Start => "E  START GENERATOR",
            Action::Stop => "E  STOP GENERATOR",
            Action::NoFuel => "NO FUEL",
        }
    }
}

pub fn action(
    grid: &Grid,
    at: Location,
    carried: u32,
    generator: Generator,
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
    let tile = *grid.find(b'G').first()?;
    if distance_to_edge(grid.centre(tile), at) > Fx::from_int(GENERATOR_REACH_CM) {
        return None;
    }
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

fn distance_to_edge(centre: Location, at: Location) -> Fx {
    let half = Fx::from_int(TILE_CM / 2);
    let mut nearest = at;
    nearest.x = at.x.max(centre.x - half).min(centre.x + half);
    nearest.y = at.y.max(centre.y - half).min(centre.y + half);
    movement::distance(at, nearest)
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

pub fn is_lit(grid: &Grid, at: &Location) -> bool {
    let reach = Fx::from_int(LAMP_REACH_CM);
    grid.tiles()
        .filter(|tile| grid.cell(*tile) == b'o')
        .map(|tile| grid.centre(tile))
        .any(|lamp| movement::distance(*at, lamp) <= reach && grid.line_clear(at, &lamp))
}
