use std::collections::BTreeSet;

use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_play::{Charge, CrankTuning, DoorTuning, HoistTuning, Spot, Stance, interact, light};

use crate::component::{Belt, Collapse, Generator, Hoist};
use crate::grid::{CEILING_LAMP, DOOR, GENERATOR, Grid, HAND_LAMPS, LIFT, OPEN_DOOR, Tile};
use crate::movement;
use crate::words::Words;
use tickora_play::collapse::Stage;

pub const START_FUEL: u32 = 1_200;
pub const MAX_FUEL: u32 = 10_800;
pub const CAN_FUEL: u32 = 3_600;
pub const LAMP_REACH_CM: i32 = 450;
pub const GENERATOR_REACH_CM: i32 = 200;
pub const CAN_REACH_CM: i32 = 150;
pub const LIFT_REACH_CM: i32 = 200;
pub const HAND_LAMP_REACH_CM: i32 = 60;
pub const DOOR_REACH_CM: i32 = 100;
pub const DOOR_TUNING: DoorTuning = DoorTuning {
    open_cell: OPEN_DOOR,
    swing_ticks: 75,
};
pub const HOIST_TUNING: HoistTuning = HoistTuning {
    strokes: &[(0, ()), (72, ()), (96, ()), (120, ())],
    travel_ticks: 720,
};
pub const CRANK_TUNING: CrankTuning = CrankTuning {
    turn_ticks: 96,
    clank_ticks: 48,
    pull_ticks: 3,
};
pub const CRANK_STAND_CM: [i32; 2] = [212, -100];
pub const CRANK_GAZE_ASIDE: i32 = 800;
pub const CRANK_GAZE_DOWN: i32 = -4_600;
pub const ROOF_REACH_CM: i32 = 170;
pub const LAMP_CHARGE_TICKS: u32 = 2_400;
pub const LAMP_DIM_TICKS: u32 = 600;
pub const LAMP_WIND_PER_TICK: u32 = 10;
pub const FLICKER_RARE_TICKS: u32 = 1_800;
pub const FLICKER_HEAVY_TICKS: u32 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    TakeLamp,
    NoLamp,
    PickUp(Entity),
    Pour,
    Start,
    Stop,
    NoFuel,
    RingBell,
    CageComing,
    Board,
    Crank,
    TakeProp(Entity),
    SetProp(Tile),
    KnockOut(Tile),
}

impl Action {
    pub fn prompt(self) -> &'static str {
        self.words().english
    }

    pub fn is_offered(self) -> bool {
        !matches!(
            self,
            Action::NoLamp | Action::NoFuel | Action::CageComing | Action::Board
        )
    }

    pub fn words(self) -> Words {
        match self {
            Action::TakeLamp => Words::new("E  TAKE A LAMP", "E  TOMA UNA LÁMPARA"),
            Action::NoLamp => Words::new("TAKE A LAMP FIRST", "TOMA UNA LÁMPARA PRIMERO"),
            Action::PickUp(_) => Words::new("E  PICK UP FUEL", "E  RECOGE EL COMBUSTIBLE"),
            Action::Pour => Words::new("E  POUR FUEL", "E  ECHA COMBUSTIBLE"),
            Action::Start => Words::new("E  START GENERATOR", "E  ENCIENDE EL GENERADOR"),
            Action::Stop => Words::new("E  STOP GENERATOR", "E  APAGA EL GENERADOR"),
            Action::NoFuel => Words::new("NO FUEL", "SIN COMBUSTIBLE"),
            Action::RingBell => Words::new("E  RING FOR THE CAGE", "E  LLAMA A LA JAULA"),
            Action::CageComing => Words::new("THE CAGE IS COMING", "LA JAULA VIENE EN CAMINO"),
            Action::Board => Words::new("STEP INTO THE CAGE", "ENTRA A LA JAULA"),
            Action::TakeProp(_) => Words::new("E  TAKE THE PROP", "E  TOMA EL PUNTAL"),
            Action::SetProp(_) => Words::new("E  PROP THE ROOF", "E  APUNTALA EL TECHO"),
            Action::KnockOut(_) => Words::new(
                "E  KNOCK THE PROP OUT, THE ROOF FALLS",
                "E  BOTA EL PUNTAL, EL TECHO CAE",
            ),
            Action::Crank => Words::new(
                "HOLD E  NO POWER, CRANK IT BY HAND",
                "MANTÉN E  SIN ENERGÍA, SUBE LA JAULA A MANO",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Can,
    Prop,
}

#[derive(Clone, Copy, Debug)]
pub struct Carrier {
    pub at: Location,
    pub has_lamp: bool,
    pub cans: u32,
    pub belt: Belt,
}

pub fn action(
    grid: &Grid,
    player: Carrier,
    generator: Generator,
    hoist: Hoist,
    items: &[(Entity, Item, Location)],
    roofs: &[Collapse],
) -> Option<Action> {
    let Carrier {
        at,
        has_lamp,
        cans: carried,
        belt,
    } = player;
    let mut items = items.to_vec();
    items.sort_by_key(|(entity, _, _)| entity.index());
    let propping = roofs.iter().filter_map(|roof| match roof.stage {
        Stage::Propped => Some((Near::Prop(roof.tile), roof.tile)),
        Stage::Standing | Stage::Cracking if !belt.prop.is_empty() => {
            Some((Near::BadRoof(roof.tile), roof.tile))
        }
        _ => None,
    });
    let spots = items
        .into_iter()
        .map(|(entity, item, there)| {
            Spot::item(Near::Item(entity, item), there, CAN_REACH_CM).ranked(match item {
                Item::Prop => 2,
                _ => 0,
            })
        })
        .chain(propping.map(|(near, tile)| Spot::tile(near, grid, tile, ROOF_REACH_CM).ranked(1)))
        .chain(machine(
            grid,
            GENERATOR,
            Near::Generator,
            GENERATOR_REACH_CM,
        ))
        .chain(machine(grid, LIFT, Near::Lift, LIFT_REACH_CM))
        .chain(machine(grid, HAND_LAMPS, Near::HandLamps, HAND_LAMP_REACH_CM).filter(|_| !has_lamp))
        .chain(machine(grid, DOOR, Near::Door, DOOR_REACH_CM).filter(|_| !has_lamp));
    Some(match interact::choose(at, spots)? {
        Near::HandLamps => Action::TakeLamp,
        Near::Door => Action::NoLamp,
        Near::Item(entity, Item::Can) => Action::PickUp(entity),
        Near::Item(entity, Item::Prop) => Action::TakeProp(entity),
        Near::Prop(roof) => Action::KnockOut(roof),
        Near::BadRoof(roof) => Action::SetProp(roof),
        Near::Lift if hoist.has_arrived(&HOIST_TUNING) => Action::Board,
        Near::Lift if !generator.running => Action::Crank,
        Near::Lift if hoist.called => Action::CageComing,
        Near::Lift => Action::RingBell,
        Near::Generator if carried > 0 && tank(generator).has_room_for(CAN_FUEL) => Action::Pour,
        Near::Generator if generator.running => Action::Stop,
        Near::Generator if generator.fuel > 0 => Action::Start,
        Near::Generator => Action::NoFuel,
    })
}

pub fn by_lift(grid: &Grid, at: Location) -> bool {
    machine(grid, LIFT, Near::Lift, LIFT_REACH_CM).is_some_and(|lift| lift.in_reach(at))
}

pub fn crank_station(grid: &Grid) -> Option<Stance> {
    let lift = *grid.marked(LIFT).first()?;
    let opening = lift
        .neighbours()
        .into_iter()
        .find(|next| !grid.blocks_walking(*next))?;
    let (from, to) = (grid.centre(lift), grid.centre(opening));
    let out = [to.x - from.x, to.y - from.y].map(|way| way.raw().signum() as i32);
    let facing = match out {
        [1, _] => 18_000,
        [-1, _] => 0,
        [_, 1] => 27_000,
        _ => 9_000,
    };
    let [ahead, aside] = CRANK_STAND_CM;
    let mut at = from;
    at.x += Fx::from_int(out[0] * ahead - out[1] * aside);
    at.y += Fx::from_int(out[1] * ahead + out[0] * aside);
    at.z = grid.floor_height(at.x, at.y);
    movement::free(grid, at.x, at.y).then_some(Stance {
        at,
        yaw: facing + CRANK_GAZE_ASIDE,
        pitch: CRANK_GAZE_DOWN,
    })
}

#[derive(Clone, Copy)]
enum Near {
    HandLamps,
    Door,
    Item(Entity, Item),
    Prop(Tile),
    BadRoof(Tile),
    Generator,
    Lift,
}

fn machine(grid: &Grid, mark: &str, what: Near, reach_cm: i32) -> Option<Spot<Near>> {
    let tile = *grid.marked(mark).first()?;
    Some(Spot::tile(what, grid, tile, reach_cm).ranked(1))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flicker {
    Steady,
    Rare,
    Heavy,
}

pub fn flicker(generator: Generator) -> Flicker {
    match tank(generator).stage(&[FLICKER_HEAVY_TICKS, FLICKER_RARE_TICKS]) {
        0 => Flicker::Heavy,
        1 => Flicker::Rare,
        _ => Flicker::Steady,
    }
}

pub fn burn(generator: &mut Generator) -> bool {
    if !generator.running {
        return false;
    }
    let mut tank = tank(*generator);
    let dry = tank.drain(1);
    generator.fuel = tank.left;
    generator.running = !dry;
    dry
}

pub fn pour(generator: &mut Generator, can: u32) {
    let mut tank = tank(*generator);
    tank.fill(can);
    generator.fuel = tank.left;
}

pub fn lit_tiles(grid: &Grid) -> BTreeSet<Tile> {
    light::lit_tiles(grid, CEILING_LAMP, LAMP_REACH_CM)
}

pub fn is_lit(grid: &Grid, at: &Location) -> bool {
    light::is_lit(grid, CEILING_LAMP, LAMP_REACH_CM, at)
}

fn tank(generator: Generator) -> Charge {
    Charge::new(generator.fuel, MAX_FUEL)
}
