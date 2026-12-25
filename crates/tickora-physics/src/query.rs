use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_solver::id::ShapeId;
use tickora_solver::math_functions::{Vec3, length};
use tickora_solver::real::Real;
use tickora_solver::types::QueryFilter;
use tickora_solver::world::{world_cast_ray, world_cast_shape, world_overlap_shape};

use crate::error::PhysicsError;
use crate::material::PhysicalMaterial;
use crate::shape::{Placed, Placement, Shape};
use crate::units::{centimetres, metres, plain, to_centimetres};
use crate::world::{LevelPiece, PhysicsWorld, QUERY_BIT, owner};

const IGNORE: Real = Real::from_int(-1);
const TIE: Real = Real::from_raw(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Bodies,
    Characters,
    Sight,
    Sound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueryParams<'a> {
    pub channel: Channel,
    pub ignore: &'a [Entity],
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum Struck {
    Level,
    Body(Entity),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub struck: Struck,
    pub part: Option<u32>,
    pub at: Location,
    pub normal: Location,
    pub distance: Fx,
    pub starts_touching: bool,
    pub material: PhysicalMaterial,
}

struct Found {
    fraction: Real,
    distance: Fx,
    struck: Struck,
    part: Option<u32>,
    at: Vec3,
    normal: Vec3,
    material: u64,
}

impl Channel {
    pub(crate) fn bit(self) -> u64 {
        1 << self as u8
    }
}

impl QueryParams<'_> {
    pub fn on(channel: Channel) -> QueryParams<'static> {
        QueryParams {
            channel,
            ignore: &[],
        }
    }

    pub(crate) fn filter(&self) -> QueryFilter {
        QueryFilter {
            category_bits: QUERY_BIT,
            mask_bits: self.channel.bit(),
            ..QueryFilter::default()
        }
    }
}

impl Found {
    fn order(&self) -> (Fx, Struck, Option<u32>) {
        (self.distance, self.struck, self.part)
    }
}

impl PhysicsWorld {
    pub(crate) fn struck(&self, shape: ShapeId, triangle: i32) -> (Struck, Option<u32>) {
        let index = shape.index1 - 1;
        match self.level_pieces.get(&index) {
            Some(LevelPiece::Solid(part)) => (Struck::Level, Some(*part)),
            Some(LevelPiece::Mesh(mesh)) => {
                let parts = self.level.as_ref().map(|level| &level.meshes[*mesh].parts);
                let part = usize::try_from(triangle)
                    .ok()
                    .and_then(|triangle| parts?.get(triangle).copied());
                (Struck::Level, part)
            }
            None => {
                let body = self.solver.shapes[index as usize].body_id;
                let code = self.solver.bodies[body as usize].user_data;
                (Struck::Body(owner(code)), None)
            }
        }
    }

    fn hit(&self, found: Found) -> Hit {
        Hit {
            struck: found.struck,
            part: found.part,
            at: centimetres(found.at),
            normal: plain(found.normal),
            distance: found.distance,
            starts_touching: found.fraction == Real::ZERO,
            material: self.materials[found.material as usize].clone(),
        }
    }

    fn trace(&self, from: Location, to: Location, params: &QueryParams, all: bool) -> Vec<Found> {
        let start = metres(from);
        let step = metres(to) - start;
        let mut found: Vec<Found> = Vec::new();
        let mut nearest = Real::ONE;
        world_cast_ray(
            &self.solver,
            start,
            step,
            &params.filter(),
            |shape, at, normal, fraction, material, triangle, _| {
                let (struck, part) = self.struck(shape, triangle);
                if matches!(struck, Struck::Body(entity) if params.ignore.contains(&entity)) {
                    return IGNORE;
                }
                found.push(Found {
                    fraction,
                    distance: to_centimetres(length(at - start)),
                    struck,
                    part,
                    at,
                    normal,
                    material,
                });
                nearest = nearest.min(fraction);
                if all {
                    Real::ONE
                } else {
                    (nearest + TIE).min(Real::ONE)
                }
            },
        );
        found.sort_by_key(Found::order);
        found
    }

    pub fn line_trace(&self, from: Location, to: Location, params: &QueryParams) -> Option<Hit> {
        let first = self.trace(from, to, params, false).into_iter().next()?;
        Some(self.hit(first))
    }

    pub fn line_trace_all(&self, from: Location, to: Location, params: &QueryParams) -> Vec<Hit> {
        let found = self.trace(from, to, params, true);
        found.into_iter().map(|one| self.hit(one)).collect()
    }

    fn proxy(
        shape: &Shape,
        place: Placement,
    ) -> Result<tickora_solver::distance::ShapeProxy, PhysicsError> {
        let turned = Placed {
            shape: shape.clone(),
            place: Placement {
                turn: place.turn,
                ..Placement::default()
            },
        };
        if let Some(reason) = turned.fault().or_else(|| place.fault()) {
            return Err(PhysicsError::setup(reason));
        }
        let geometry = turned.geometry();
        let geometry =
            geometry.ok_or_else(|| PhysicsError::setup("has a shape without a volume"))?;
        Ok(geometry.proxy())
    }

    pub fn sweep(
        &self,
        shape: &Shape,
        from: Placement,
        to: Location,
        params: &QueryParams,
    ) -> Result<Option<Hit>, PhysicsError> {
        let proxy = PhysicsWorld::proxy(shape, from)?;
        let start = metres(from.at);
        let step = metres(to) - start;
        let way = to_centimetres(length(step));
        let mut found: Vec<Found> = Vec::new();
        let mut nearest = Real::ONE;
        world_cast_shape(
            &self.solver,
            start,
            &proxy,
            step,
            &params.filter(),
            |shape, at, normal, fraction, material, triangle, _| {
                let (struck, part) = self.struck(shape, triangle);
                if matches!(struck, Struck::Body(entity) if params.ignore.contains(&entity)) {
                    return IGNORE;
                }
                found.push(Found {
                    fraction,
                    distance: way * crate::units::to_fx(fraction),
                    struck,
                    part,
                    at,
                    normal,
                    material,
                });
                nearest = nearest.min(fraction);
                (nearest + TIE).min(Real::ONE)
            },
        );
        Ok(found
            .into_iter()
            .min_by_key(Found::order)
            .map(|first| self.hit(first)))
    }

    pub fn overlap(
        &self,
        shape: &Shape,
        place: Placement,
        params: &QueryParams,
    ) -> Result<Vec<Struck>, PhysicsError> {
        let proxy = PhysicsWorld::proxy(shape, place)?;
        let mut found: Vec<Struck> = Vec::new();
        world_overlap_shape(
            &self.solver,
            metres(place.at),
            &proxy,
            &params.filter(),
            |shape| {
                let (struck, _) = self.struck(shape, -1);
                let ignored =
                    matches!(struck, Struck::Body(entity) if params.ignore.contains(&entity));
                if !ignored {
                    found.push(struck);
                }
                true
            },
        );
        found.sort_unstable();
        found.dedup();
        Ok(found)
    }
}
