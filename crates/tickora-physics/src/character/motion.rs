use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::constants::linear_slop;
use tickora_solver::fix;
use tickora_solver::geometry::{Capsule, CollisionPlane};
use tickora_solver::id::ShapeId;
use tickora_solver::math_functions::{Plane, Vec3, dot, length_squared, normalize};
use tickora_solver::mover::{clip_vector, solve_planes};
use tickora_solver::real::Real;
use tickora_solver::world::{world_cast_mover, world_collide_mover};

use crate::character::CharacterTuning;
use crate::query::{QueryParams, Struck};
use crate::units::{centimetres, metres};
use crate::world::PhysicsWorld;

const ROUNDS: usize = 5;
const CLOSE_ENOUGH: Real = fix!(0.0001);
const LEAST_SIDEWAYS: Real = fix!(0.1);
const TREAD: Real = fix!(0.05);
const LEAST_WALL: Real = fix!(0.7);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Touch {
    pub plane: Plane,
    pub at: Vec3,
    pub struck: Struck,
    part: Option<u32>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Footing<'a> {
    pub floor: Fx,
    pub tuning: &'a CharacterTuning,
}

#[derive(Clone, Debug)]
pub(crate) struct Motion<'a> {
    pub body: Capsule,
    pub feet: Location,
    pub step: Vec3,
    pub velocity: Location,
    pub footing: Option<Footing<'a>>,
    pub fences: &'a [Vec3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Moved {
    pub feet: Location,
    pub velocity: Location,
    pub blocked_by: Option<(Struck, Option<u32>)>,
}

pub(crate) fn sideways(normal: Vec3) -> Option<Vec3> {
    let flat = Vec3 {
        z: Real::ZERO,
        ..normal
    };
    (length_squared(flat) >= LEAST_SIDEWAYS * LEAST_SIDEWAYS).then(|| normalize(flat))
}

impl Footing<'_> {
    fn is_step(&self, world: &PhysicsWorld, touch: &Touch, params: &QueryParams) -> bool {
        let highest = self.tuning.max_step_height;
        let at = centimetres(touch.at);
        if at.z - self.floor <= highest {
            return true;
        }
        let Some(inwards) = sideways(touch.plane.normal) else {
            return false;
        };
        let beside = centimetres(touch.at + TREAD * inwards);
        let below = Location::new(beside.x, beside.y, at.z);
        match self.tuning.tread_below(world, below, self.floor, params) {
            Some(tread) => at.z - tread <= highest && tread - self.floor <= highest,
            None => false,
        }
    }

    fn seen(&self, world: &PhysicsWorld, touch: &Touch, params: &QueryParams) -> Vec3 {
        let normal = touch.plane.normal;
        let stays = normal.z >= Real::ZERO && self.is_step(world, touch, params);
        if stays {
            normal
        } else {
            sideways(normal).unwrap_or(normal)
        }
    }
}

impl PhysicsWorld {
    fn is_ignored(&self, shape: ShapeId, ignore: &[Entity]) -> bool {
        matches!(self.struck(shape, -1).0, Struck::Body(entity) if ignore.contains(&entity))
    }

    pub(crate) fn touches(
        &self,
        feet: Vec3,
        body: &Capsule,
        params: &QueryParams,
    ) -> Vec<Touch> {
        let mut found = Vec::new();
        world_collide_mover(
            &self.solver,
            feet,
            body,
            &params.filter(),
            |shape, planes| {
                if !self.is_ignored(shape, params.ignore) {
                    found.extend(planes.iter().map(|one| {
                        let (struck, part) = self.struck(shape, one.triangle_index);
                        Touch {
                            plane: one.plane,
                            at: feet + one.point,
                            struck,
                            part,
                        }
                    }));
                }
                true
            },
        );
        found.sort_by_key(|touch| {
            let Plane { normal, offset } = touch.plane;
            (
                touch.struck,
                touch.part,
                normal.x,
                normal.y,
                normal.z,
                offset,
            )
        });
        found
    }

    fn free_share(&self, feet: Vec3, body: &Capsule, step: Vec3, params: &QueryParams) -> Real {
        let mut stops = |shape: ShapeId| !self.is_ignored(shape, params.ignore);
        world_cast_mover(
            &self.solver,
            feet,
            body,
            step,
            &params.filter(),
            Some(&mut stops),
        )
    }

    pub(crate) fn move_character(&self, motion: &Motion, params: &QueryParams) -> Moved {
        let start = metres(motion.feet);
        let target = start + motion.step;
        let mut feet = start;
        let mut touches = Vec::new();
        let mut planes: Vec<CollisionPlane> = Vec::new();
        for _ in 0..ROUNDS {
            touches = self.touches(feet, &motion.body, params);
            let solid = |normal: Vec3, offset: Real| CollisionPlane {
                plane: Plane { normal, offset },
                push_limit: Real::MAX,
                push: Real::ZERO,
                clip_velocity: true,
            };
            planes = touches
                .iter()
                .map(|touch| {
                    let normal = motion.footing.map_or(touch.plane.normal, |footing| {
                        footing.seen(self, touch, params)
                    });
                    solid(normal, touch.plane.offset)
                })
                .collect();
            planes.extend(
                motion
                    .fences
                    .iter()
                    .map(|normal| solid(*normal, dot(*normal, start - feet) + linear_slop())),
            );
            let wanted = solve_planes(target - feet, &mut planes).delta;
            let share = self.free_share(feet, &motion.body, wanted, params);
            let step = share * wanted;
            feet += step;
            if length_squared(step) < CLOSE_ENOUGH * CLOSE_ENOUGH {
                break;
            }
        }
        let is_wall = |plane: &CollisionPlane| {
            plane.push > Real::ZERO
                && sideways(plane.plane.normal).is_some()
                && plane.plane.normal.z.abs() < LEAST_WALL
        };
        let blocked_by = planes
            .iter()
            .zip(&touches)
            .filter(|(plane, _)| is_wall(plane))
            .max_by_key(|(plane, _)| plane.push)
            .map(|(_, touch)| (touch.struck, touch.part));
        Moved {
            feet: centimetres(feet),
            velocity: centimetres(clip_vector(metres(motion.velocity), &planes)),
            blocked_by,
        }
    }
}
