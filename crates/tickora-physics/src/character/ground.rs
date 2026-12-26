use tickora_core::fx::Fx;
use tickora_core::noise::Location;

use crate::character::{CharacterTuning, Size};
use crate::error::PhysicsError;
use crate::query::{Hit, QueryParams, Struck};
use crate::shape::{Placement, Shape};
use crate::turn::sin_cos;
use crate::world::PhysicsWorld;

const PERCH_INSET: Fx = Fx::from_int(5);
const FIT_INSET: Fx = Fx::ONE;
const FLAT_ENOUGH: Fx = Fx::from_raw(Fx::ONE.raw() / 500);
const NUDGES: [(i32, i32); 5] = [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)];

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Floor {
    pub height: Fx,
    pub normal: Location,
    pub struck: Struck,
    pub part: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Under {
    Nothing,
    Steep(Floor),
    Walkable(Floor),
}

impl From<Hit> for Floor {
    fn from(hit: Hit) -> Floor {
        Floor {
            height: hit.at.z,
            normal: hit.normal,
            struck: hit.struck,
            part: hit.part,
        }
    }
}

fn at_height(at: Location, z: Fx) -> Location {
    Location::new(at.x, at.y, z)
}

impl CharacterTuning {
    fn judge(&self, floor: Floor) -> Under {
        let (_, least) = sin_cos(self.walkable_floor_angle);
        if floor.normal.z >= least - FLAT_ENOUGH {
            Under::Walkable(floor)
        } else {
            Under::Steep(floor)
        }
    }

    fn knee(&self) -> Fx {
        self.max_step_height + self.radius
    }

    pub(crate) fn tread_below(
        &self,
        world: &PhysicsWorld,
        from: Location,
        lowest: Fx,
        params: &QueryParams,
    ) -> Option<Fx> {
        let hit = world.line_trace(from, at_height(from, lowest), params)?;
        match self.judge(hit.into()) {
            Under::Walkable(floor) => Some(floor.height),
            _ => None,
        }
    }

    pub(crate) fn straight_below(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        lowest: Fx,
        params: &QueryParams,
    ) -> Under {
        let from = at_height(feet, feet.z + self.knee());
        world
            .line_trace(from, at_height(feet, lowest), params)
            .map_or(Under::Nothing, |hit| self.judge(hit.into()))
    }

    pub(crate) fn floor_below(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        lowest: Fx,
        params: &QueryParams,
    ) -> Option<Floor> {
        if let Under::Walkable(floor) = self.straight_below(world, feet, lowest, params) {
            return Some(floor);
        }
        let radius = self.radius - PERCH_INSET;
        let from = Placement::at(at_height(feet, feet.z + self.knee()));
        let to = at_height(feet, lowest + radius);
        let perched = world
            .sweep(&Shape::Sphere { radius }, from, to, params)
            .ok()
            .flatten()
            .filter(|hit| !hit.starts_touching && hit.at.z >= lowest)?;
        match self.judge(perched.into()) {
            Under::Walkable(floor) => Some(floor),
            _ => None,
        }
    }

    pub(crate) fn low_ceiling(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        floor: Fx,
        size: Size,
        params: &QueryParams,
    ) -> Option<Location> {
        let height = self.height(size);
        let from = at_height(feet, feet.z + height - self.radius);
        let to = at_height(feet, floor + height - FIT_INSET);
        if to.z <= from.z {
            return None;
        }
        world.line_trace(from, to, params).map(|hit| hit.normal)
    }

    pub fn touches(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        size: Size,
        params: &QueryParams,
    ) -> Result<Vec<Struck>, PhysicsError> {
        let half_height = (self.height(size) - self.max_step_height - FIT_INSET)
            .saturating_mul(Fx::from_ratio(1, 2));
        let body = Shape::Capsule {
            radius: self.radius - FIT_INSET,
            half_height: half_height.max(self.radius - FIT_INSET),
        };
        let middle = at_height(feet, feet.z + self.max_step_height + half_height);
        world.overlap(&body, Placement::at(middle), params)
    }

    pub fn fits(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        size: Size,
        params: &QueryParams,
    ) -> bool {
        let touched = self.touches(world, feet, size, params);
        touched.is_ok_and(|touched| touched.is_empty())
    }

    pub(crate) fn place_that_fits(
        &self,
        world: &PhysicsWorld,
        feet: Location,
        size: Size,
        params: &QueryParams,
    ) -> Option<Location> {
        NUDGES
            .iter()
            .map(|(x, y)| {
                Location::new(feet.x + Fx::from_int(*x), feet.y + Fx::from_int(*y), feet.z)
            })
            .find(|place| self.fits(world, *place, size, params))
    }
}
