use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::body::body_enable_hit_events;
use tickora_solver::world::world_get_contact_events;

use crate::error::PhysicsError;
use crate::material::PhysicalMaterial;
use crate::query::Struck;
use crate::units::{centimetres, to_centimetres};
use crate::world::PhysicsWorld;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Impact {
    pub between: [Struck; 2],
    pub materials: [PhysicalMaterial; 2],
    pub at: Location,
    pub speed: Fx,
}

impl PhysicsWorld {
    pub fn listen_to(&mut self, entity: Entity) -> Result<(), PhysicsError> {
        let id = self.bodies.get(&entity).ok_or(PhysicsError::Unknown)?.id;
        body_enable_hit_events(&mut self.solver, id, true);
        Ok(())
    }

    pub fn impacts(&self) -> Vec<Impact> {
        let events = world_get_contact_events(&self.solver).hit_events;
        let material = |place: u64| {
            let known = usize::try_from(place).ok();
            let known = known.and_then(|place| self.materials.get(place));
            known.cloned().unwrap_or_default()
        };
        let mut impacts: Vec<Impact> = events
            .iter()
            .map(|event| Impact {
                between: [event.shape_id_a, event.shape_id_b].map(|it| self.struck(it, -1).0),
                materials: [event.user_material_id_a, event.user_material_id_b].map(material),
                at: centimetres(event.point),
                speed: to_centimetres(event.approach_speed),
            })
            .collect();
        impacts.sort_by_key(|it| (it.between, -it.speed, it.at.x, it.at.y, it.at.z));
        impacts
    }
}
