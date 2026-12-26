use std::collections::BTreeMap;

use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::body::body_apply_force;
use tickora_solver::geometry::Capsule;

use crate::body::Mobility;
use crate::character::motion::sideways;
use crate::character::{CharacterInput, CharacterMovement, CharacterTuning, TICKS_PER_SECOND};
use crate::hung::{along, plus, times};
use crate::query::{QueryParams, Struck};
use crate::units::{centimetres, metres, plain, solver_plain, to_metres};
use crate::world::PhysicsWorld;

const WITHIN: Fx = Fx::from_int(3);
const CENTIMETRES_IN_A_METRE: Fx = Fx::from_int(100);

#[derive(Clone, Copy, Debug, Default)]
struct Against {
    points: Location,
    normals: Location,
    count: i32,
}

impl CharacterMovement {
    pub fn push_what_is_ahead(
        &self,
        world: &mut PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
        input: &CharacterInput,
        params: &QueryParams,
    ) {
        if tuning.push_force <= Fx::ZERO || !input.is_moving() {
            return;
        }
        let wanted = times(
            input.direction(),
            tuning.speed(self.size, input.running),
        );
        for (entity, against) in self.met(world, tuning, feet, params) {
            let share = Fx::ONE / Fx::from_int(against.count);
            let point = times(against.points, share);
            let Some(way) = away_from(against.normals) else {
                continue;
            };
            world.push(entity, point, way, along(wanted, way), tuning.push_force);
        }
    }

    fn met(
        &self,
        world: &PhysicsWorld,
        tuning: &CharacterTuning,
        feet: Location,
        params: &QueryParams,
    ) -> BTreeMap<Entity, Against> {
        let body = tuning.body(self.size);
        let wider = Capsule {
            radius: body.radius + to_metres(WITHIN),
            ..body
        };
        let above = feet.z + tuning.max_step_height;
        let under = self.floor.map(|floor| floor.struck);
        let mut met: BTreeMap<Entity, Against> = BTreeMap::new();
        for touch in world.touches(metres(feet), &wider, params) {
            let Struck::Body(entity) = touch.struck else {
                continue;
            };
            let at = centimetres(touch.at);
            if at.z <= above
                || under == Some(touch.struck)
                || !world.can_be_pushed(entity, tuning.heaviest_push)
            {
                continue;
            }
            let against = met.entry(entity).or_default();
            against.points = plus(against.points, at);
            against.normals = plus(against.normals, plain(touch.plane.normal));
            against.count += 1;
        }
        met
    }
}

fn away_from(normals: Location) -> Option<Location> {
    let flat = Location::new(-normals.x, -normals.y, Fx::ZERO);
    sideways(solver_plain(flat)).map(plain)
}

impl PhysicsWorld {
    fn can_be_pushed(&self, entity: Entity, heaviest: Fx) -> bool {
        self.bodies.get(&entity).is_some_and(|entry| {
            entry.setup.mobility == Mobility::Dynamic && entry.setup.mass <= heaviest
        }) && !self.hung.contains_key(&entity)
    }

    fn push(&mut self, entity: Entity, point: Location, way: Location, wanted: Fx, most: Fx) {
        let (Some(entry), Some(middle), Some(speed)) = (
            self.bodies.get(&entity),
            self.middle(entity),
            self.speed_there(entity, point),
        ) else {
            return;
        };
        let missing = wanted - along(speed, way);
        if wanted <= Fx::ZERO || missing <= Fx::ZERO {
            return;
        }
        let needed = entry.setup.mass * missing * Fx::from_int(TICKS_PER_SECOND);
        let force = times(way, needed.min(most * CENTIMETRES_IN_A_METRE));
        let low = Location::new(point.x, point.y, point.z.min(middle.z));
        let id = entry.id;
        body_apply_force(&mut self.solver, id, metres(force), metres(low), true);
    }
}
