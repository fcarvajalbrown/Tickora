use std::collections::BTreeSet;

use tickora_core::ecs::Entity;
use tickora_core::noise::Location;
use tickora_play::{
    BreachTuning, Charge, CrankTuning, DoorTuning, HoistTuning, Prompt, Spot, interact, light,
};

use crate::component::{Belt, Collapse, Generator, Hoist};
use crate::grid::{
    BROKEN_WALL, CEILING_LAMP, DOOR, GENERATOR, Grid, HAND_LAMPS, LIFT, OPEN_DOOR, Tile, WEAK_WALL,
};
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
pub const ROOF_REACH_CM: i32 = 170;
pub const WALL_REACH_CM: i32 = 160;
pub const BREACH_TUNING: BreachTuning = BreachTuning {
    swing_ticks: 48,
    strike_at: 26,
    blows: 3,
    broken_cell: BROKEN_WALL,
};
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
    TakePickaxe(Entity),
    Dig(Tile),
    LooseWall { store: bool },
    TakeProp(Entity),
    TakeCoal,
    SetProp(Tile),
    KnockOut(Tile),
}

impl Action {
    pub fn prompt(self) -> &'static str {
        self.offer().text
    }

    pub fn offer(self) -> Prompt {
        match self {
            Action::TakeLamp => Prompt::offer("E  TAKE A LAMP"),
            Action::NoLamp => Prompt::notice("TAKE A LAMP FIRST"),
            Action::PickUp(_) => Prompt::offer("E  PICK UP FUEL"),
            Action::Pour => Prompt::offer("E  POUR FUEL"),
            Action::Start => Prompt::offer("E  START GENERATOR"),
            Action::Stop => Prompt::offer("E  STOP GENERATOR"),
            Action::NoFuel => Prompt::notice("NO FUEL"),
            Action::RingBell => Prompt::offer("E  RING FOR THE CAGE"),
            Action::CageComing => Prompt::notice("THE CAGE IS COMING"),
            Action::Board => Prompt::notice("STEP INTO THE CAGE"),
            Action::TakePickaxe(_) => Prompt::offer("E  TAKE THE PICKAXE"),
            Action::Dig(_) => Prompt::offer("HOLD E  BREAK THE WALL, IT IS LOUD"),
            Action::TakeProp(_) => Prompt::offer("E  TAKE THE PROP"),
            Action::TakeCoal => Prompt::offer("E  TAKE COAL TO THROW WITH G"),
            Action::SetProp(_) => Prompt::offer("E  PROP THE ROOF"),
            Action::KnockOut(_) => Prompt::offer("E  KNOCK THE PROP OUT, THE ROOF FALLS"),
            Action::LooseWall { store: true } => {
                Prompt::notice("FUEL BEHIND THIS WALL, IT NEEDS A PICKAXE")
            }
            Action::LooseWall { store: false } => Prompt::notice("LOOSE WALL, IT NEEDS A PICKAXE"),
            Action::Crank => Prompt::offer("HOLD E  NO POWER, CRANK IT BY HAND"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Can,
    Pickaxe,
    Prop,
    Coal,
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
    let walls = grid
        .marked(WEAK_WALL)
        .into_iter()
        .filter(|wall| grid.is_weak_wall(*wall));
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
                Item::Prop | Item::Coal => 2,
                _ => 0,
            })
        })
        .chain(propping.map(|(near, tile)| Spot::tile(near, grid, tile, ROOF_REACH_CM).ranked(1)))
        .chain(walls.map(|wall| Spot::tile(Near::Wall(wall), grid, wall, WALL_REACH_CM).ranked(1)))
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
        Near::Item(entity, Item::Pickaxe) => Action::TakePickaxe(entity),
        Near::Item(entity, Item::Prop) => Action::TakeProp(entity),
        Near::Item(_, Item::Coal) => Action::TakeCoal,
        Near::Prop(roof) => Action::KnockOut(roof),
        Near::BadRoof(roof) => Action::SetProp(roof),
        Near::Wall(wall) if !belt.pickaxe.is_empty() => Action::Dig(wall),
        Near::Wall(wall) => Action::LooseWall {
            store: grid.store_behind(wall).is_some(),
        },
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

#[derive(Clone, Copy)]
enum Near {
    HandLamps,
    Door,
    Item(Entity, Item),
    Wall(Tile),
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
