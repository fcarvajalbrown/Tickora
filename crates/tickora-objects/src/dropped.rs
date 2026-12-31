use serde::{Deserialize, Serialize};
use tickora_core::ecs::World;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_physics::{Axes, Channel, PhysicsWorld, QueryParams};
use tickora_play::Prompt;

use crate::drawn::Drawn;
use crate::hand::Offer;
use crate::item::{NO_ROOM, SIDE_CM, pack};
use crate::pack::MOST_PLACES;
use crate::stages::Objects;
use crate::volume::Volume;

pub const MOST_DROPPED: usize = 256;
const DROPPED: &str = "dropped";
const ID: &str = "drop:";
const AWAY_CM: i32 = 70;
const ROOM_CM: i32 = 90;
const HAND_CM: i32 = 100;
const UNDER_THE_LOWEST_CM: i32 = 100;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dropped {
    pub number: u32,
    pub item: String,
    pub at: Location,
}

impl Dropped {
    fn id(&self) -> String {
        format!("{ID}{}", self.number)
    }

    fn volume(&self) -> Volume {
        let half = Fx::from_int(SIDE_CM.into()) / Fx::from_int(2);
        let axes = Axes::from_degrees(Fx::ZERO, Fx::ZERO, Fx::ZERO);
        Volume::around(self.at, axes, Location::new(half, half, half))
    }
}

pub(crate) fn hash_into(dropped: &[Dropped], hasher: &mut StateHasher) {
    if dropped.is_empty() {
        return;
    }
    hasher.write_len_prefixed(DROPPED.as_bytes());
    hasher.write_u64(dropped.len() as u64);
    for one in dropped {
        hasher.write_u32(one.number);
        hasher.write_len_prefixed(one.item.as_bytes());
        for part in [one.at.x, one.at.y, one.at.z] {
            hasher.write_i64(part.raw());
        }
    }
}

pub(crate) fn floor_under(physics: &PhysicsWorld, above: Location) -> Option<Location> {
    let lowest = physics.lowest_solid()?;
    let under = lowest.min(above.z) - Fx::from_int(UNDER_THE_LOWEST_CM);
    let below = Location::new(above.x, above.y, under);
    let floor = physics.line_trace(above, below, &QueryParams::on(Channel::Characters))?;
    Some(Location::new(above.x, above.y, floor.at.z))
}

pub fn place_to_drop(physics: &PhysicsWorld, feet: Location, forward: Location) -> Location {
    let solid = QueryParams::on(Channel::Characters);
    let hand = Location::new(feet.x, feet.y, feet.z + Fx::from_int(HAND_CM));
    let ahead = |cm: i32| {
        let cm = Fx::from_int(cm);
        Location::new(hand.x + forward.x * cm, hand.y + forward.y * cm, hand.z)
    };
    let is_free = physics.line_trace(hand, ahead(ROOM_CM), &solid).is_none();
    let above = if is_free { ahead(AWAY_CM) } else { hand };
    floor_under(physics, above).unwrap_or(feet)
}

impl Objects {
    pub(crate) fn lay_down(&mut self, item: &str, at: Location) -> bool {
        let dropped = self.dropped_mut();
        if dropped.len() >= MOST_DROPPED {
            return false;
        }
        let number = dropped.last().map_or(1, |last| last.number + 1);
        dropped.push(Dropped {
            number,
            item: item.to_string(),
            at,
        });
        true
    }

    pub(crate) fn offers_of_dropped(&self) -> Vec<(String, Offer)> {
        let items = self.items();
        let offers = self.dropped().iter().filter_map(|one| {
            let label = &items.get(&one.item)?.label;
            let offer = Offer {
                prompt: Prompt::offer(format!("take the {label}")),
                volumes: vec![one.volume()],
            };
            Some((one.id(), offer))
        });
        offers.collect()
    }

    pub(crate) fn take_dropped(&mut self, world: &mut World, id: &str) -> bool {
        let Some(place) = self.dropped().iter().position(|one| one.id() == id) else {
            return false;
        };
        let items = self.items();
        let Dropped { item, at, .. } = self.dropped()[place].clone();
        let taken = pack(world).map_or(0, |pack| pack.take(&items, &item, 1, MOST_PLACES));
        if taken == 0 {
            self.say(NO_ROOM);
            return true;
        }
        self.dropped_mut().remove(place);
        self.about_an_item(&item, "is picked up again");
        self.sound_an_item(&items, &item, at);
        if let Some(item) = items.get(&item) {
            self.say(&format!("You have the {}", item.label));
        }
        true
    }

    pub(crate) fn drawn_dropped(&self) -> impl Iterator<Item = Drawn> {
        let items = self.items();
        self.dropped().iter().filter_map(move |one| {
            Some(Drawn {
                id: one.id(),
                file: items.get(&one.item)?.model.clone(),
                at: one.at,
                turn: [Fx::ZERO; 3],
                glow: None,
                scale: Fx::ONE,
                poses: Vec::new(),
            })
        })
    }
}
