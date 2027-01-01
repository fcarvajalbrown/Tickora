use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::body::{body_apply_force, body_set_mass_data, body_set_target_transform};
use tickora_solver::types::ShapeDef;

use crate::body::BodySetup;
use crate::error::PhysicsError;
use crate::hung::{along, minus, plus, times};
use crate::material::PhysicalMaterial;
use crate::query::{Channel, QueryParams};
use crate::shape::{Placed, Placement, Shape, mass_of};
use crate::units::{metres, to_real};
use crate::world::{PhysicsWorld, TICK};

const TICKS_PER_SECOND: Fx = Fx::from_int(60);
const GRAVITY: Fx = Fx::from_int(981);
const REACHES_BELOW: Fx = Fx::from_int(4);
const WHEELS: Fx = Fx::from_int(4);
const STANDS: Fx = Fx::from_raw(Fx::ONE.raw() / 2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wheels {
    pub ahead: Fx,
    pub aside: Fx,
    pub radius: Fx,
    pub rolls: Fx,
    pub grips: Fx,
}

impl Wheels {
    fn places(&self) -> [Location; 4] {
        [(1, 1), (1, -1), (-1, 1), (-1, -1)].map(|(ahead, aside)| {
            let ahead = self.ahead * Fx::from_int(ahead);
            let aside = self.aside * Fx::from_int(aside);
            Location::new(ahead, aside, self.radius)
        })
    }
}

impl PhysicsWorld {
    pub fn glide(&mut self, entity: Entity, goal: Placement) -> Result<(), PhysicsError> {
        let id = self.bodies.get(&entity).ok_or(PhysicsError::Unknown)?.id;
        body_set_target_transform(&mut self.solver, id, goal.to_solver(), TICK, true);
        Ok(())
    }

    pub fn spawn_on_wheels(
        &mut self,
        entity: Entity,
        setup: BodySetup,
        place: Placement,
        wheels: &Wheels,
    ) -> Result<(), PhysicsError> {
        self.spawn_body(entity, setup, place)?;
        let id = self.bodies[&entity].id;
        let smooth = PhysicalMaterial {
            friction: Fx::ZERO,
            ..self.bodies[&entity].setup.material.clone()
        };
        let def = ShapeDef {
            base_material: self.surface(&smooth),
            filter: crate::world::loose_filter(&self.bodies[&entity].setup.profile),
            update_body_mass: false,
            ..ShapeDef::default()
        };
        for at in wheels.places() {
            let wheel = Placed {
                shape: Shape::Sphere {
                    radius: wheels.radius,
                },
                place: Placement::at(at),
            };
            let flat = || PhysicsError::setup("has a wheel without a volume");
            let geometry = wheel.geometry().ok_or_else(flat)?;
            self.add_shape(id, &def, &geometry);
        }
        let setup = &self.bodies[&entity].setup;
        let flat = || PhysicsError::setup("has wheels and no volume of its own");
        let mass = mass_of(&setup.shapes, to_real(setup.mass)).ok_or_else(flat)?;
        body_set_mass_data(&mut self.solver, id, mass);
        Ok(())
    }

    pub fn roll(&mut self, entity: Entity, wheels: &Wheels) {
        let Some(body) = self.body(entity).filter(|it| !it.asleep) else {
            return;
        };
        let axes = body.place.turn.axes();
        if axes.up.z < STANDS {
            return;
        }
        let mass = self.setup(entity).map_or(Fx::ONE, |it| it.mass);
        let share = mass / WHEELS;
        let ignore = [entity];
        let params = QueryParams {
            ignore: &ignore,
            ..QueryParams::on(Channel::Bodies)
        };
        let down = times(axes.up, -(wheels.radius + REACHES_BELOW));
        let mut pushes = Vec::new();
        for (index, place) in wheels.places().into_iter().enumerate() {
            let hub = plus(body.place.at, axes.turn(place));
            let Some(ground) = self.line_trace(hub, plus(hub, down), &params) else {
                continue;
            };
            let on_the_ground = |way: Location| {
                let flat = minus(way, times(ground.normal, along(way, ground.normal)));
                let long = along(flat, flat).sqrt();
                times(flat, Fx::ONE / long.max(Fx::EPSILON))
            };
            let (ahead, aside) = (on_the_ground(axes.forward), on_the_ground(axes.right));
            let speed = self.speed_there(entity, ground.at).unwrap_or_default();
            let is_fixed = index >= 2;
            let stops = |speed: Fx, most: Fx| {
                let needed = -speed * TICKS_PER_SECOND / WHEELS;
                needed.clamp(-most, most)
            };
            let grips = if is_fixed {
                GRAVITY * wheels.grips * Fx::from_int(2)
            } else {
                GRAVITY * wheels.rolls
            };
            let slows = stops(along(speed, ahead), GRAVITY * wheels.rolls);
            let holds = stops(along(speed, aside), grips);
            let push = plus(times(ahead, slows), times(aside, holds));
            pushes.push((ground.at, times(push, share)));
        }
        let Some(id) = self.bodies.get(&entity).map(|it| it.id) else {
            return;
        };
        for (at, push) in pushes {
            body_apply_force(&mut self.solver, id, metres(push), metres(at), false);
        }
    }
}
