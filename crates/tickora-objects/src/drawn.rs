use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::door::DoorState;
use crate::key::KeyState;
use crate::lamp;
use crate::note::NoteState;
use crate::oil::OilState;
use crate::plan::{Body, Row};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub id: String,
    pub file: String,
    pub at: Location,
    pub turn: [Fx; 3],
    pub glow: Option<Fx>,
}

fn standing(row: &Row, setting: &str) -> Drawn {
    Drawn {
        id: row.id.clone(),
        file: row.text(setting),
        at: row.at,
        turn: row.turn,
        glow: None,
    }
}

fn parts(world: &World, row: &Row, tick: u64) -> Option<Vec<Drawn>> {
    let entity = row.entity?;
    let model = || standing(row, "model");
    let is_there = match &row.body {
        Body::Door(door) => {
            let state = world.get::<DoorState>(entity)?;
            let frame = standing(row, "frame");
            let leaves = door.leaves_to_draw(state).map(|(at, yaw)| Drawn {
                at,
                turn: [Fx::ZERO, yaw, Fx::ZERO],
                ..model()
            });
            return Some([frame].into_iter().chain(leaves).collect());
        }
        Body::Lamp(plan) => {
            let brightness = lamp::brightness(world, row, plan, tick)?;
            let glow = Drawn {
                glow: Some(brightness),
                ..standing(row, "glow")
            };
            let glow = Some(glow).filter(|_| brightness > Fx::ZERO);
            return Some([model()].into_iter().chain(glow).collect());
        }
        Body::Key(_) => *world.get::<KeyState>(entity)? == KeyState::Lying,
        Body::Note(_) => !world.get::<NoteState>(entity)?.gone,
        Body::Oil(_) => !world.get::<OilState>(entity)?.taken,
        Body::SavePlace(_) => true,
        _ => false,
    };
    is_there.then(|| vec![model()])
}

pub(crate) fn all<'a>(
    world: &'a World,
    rows: &'a [Row],
    tick: u64,
) -> impl Iterator<Item = Drawn> + 'a {
    let parts = rows.iter().filter_map(move |row| parts(world, row, tick));
    parts.flatten().filter(|part| !part.file.is_empty())
}
