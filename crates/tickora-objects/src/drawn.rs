use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::animation::AnimationState;
use crate::crank::CrankState;
use crate::door::DoorState;
use crate::hung::HungState;
use crate::key::KeyState;
use crate::note::NoteState;
use crate::oil::OilState;
use crate::plan::{Body, Row};
use crate::waiting::TICKS_PER_SECOND;
use crate::{item, lamp};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub id: String,
    pub file: String,
    pub at: Location,
    pub turn: [Fx; 3],
    pub glow: Option<Fx>,
    pub scale: Fx,
    pub poses: Vec<Posed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posed {
    pub animation: String,
    pub ticks: Fx,
    pub share: Fx,
}

impl Posed {
    pub fn seconds(&self) -> f32 {
        self.ticks.to_f32() / TICKS_PER_SECOND as f32
    }
}

fn standing(row: &Row, setting: &str) -> Drawn {
    Drawn {
        id: row.id.clone(),
        file: row.text(setting),
        at: row.at,
        turn: row.turn,
        glow: None,
        scale: Fx::ONE,
        poses: Vec::new(),
    }
}

fn parts(world: &World, row: &Row, tick: u64) -> Option<Vec<Drawn>> {
    let entity = row.entity?;
    let model = || standing(row, "model");
    let is_there = match &row.body {
        Body::Door(door) => {
            let state = world.get::<DoorState>(entity)?;
            let frame = standing(row, "frame");
            let hung = world.get::<HungState>(entity);
            let leaves = door.leaves_to_draw(state, hung).map(|(at, yaw)| Drawn {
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
            let glow = (brightness > Fx::ZERO).then_some(glow);
            return Some([model()].into_iter().chain(glow).collect());
        }
        Body::Animated(plan) => {
            return Some(vec![Drawn {
                scale: row.number("scale").to_fx(),
                poses: plan.poses(world.get::<AnimationState>(entity)?),
                ..standing(row, "mesh")
            }]);
        }
        Body::Hung(hung) => {
            let place = hung.place(world.get::<HungState>(entity)?);
            return Some(vec![Drawn {
                at: place.at,
                turn: place.turn.to_degrees(),
                ..model()
            }]);
        }
        Body::Crank(crank) => {
            let place = crank.place(world.get::<CrankState>(entity)?);
            let handle = Drawn {
                at: place.at,
                turn: place.turn.to_degrees(),
                ..model()
            };
            return Some(vec![standing(row, "frame"), handle]);
        }
        Body::Loose(_) | Body::Lift(_) | Body::Cart(_) => {
            let place = world.get::<tickora_physics::Body>(entity)?.place;
            return Some(vec![Drawn {
                at: place.at,
                turn: place.turn.to_degrees(),
                ..model()
            }]);
        }
        Body::Key(_) => *world.get::<KeyState>(entity)? == KeyState::Lying,
        Body::Note(_) => !world.get::<NoteState>(entity)?.gone,
        Body::Oil(_) => !world.get::<OilState>(entity)?.taken,
        Body::Item(_) => item::is_there(world, row),
        Body::SavePlace(_) | Body::Climb(_) => true,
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
