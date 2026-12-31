use tickora_core::ecs::{Component, FieldValue, Fields};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::limits::{THINNEST_LOOSE_PART_CM, THINNEST_LOOSE_WALL_CM};
use tickora_core::noise::Location;
use tickora_solver::real::Real;
use tickora_solver::types::BodyType;

use crate::error::PhysicsError;
use crate::material::{CollisionProfile, PhysicalMaterial};
use crate::shape::{Placed, Placement};
use crate::units::to_metres;

const LIGHTEST: Fx = Fx::from_raw(Fx::ONE.raw() / 20);
const HEAVIEST: i32 = 1_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mobility {
    #[default]
    Static,
    Kinematic,
    Dynamic,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BodySetup {
    pub shapes: Vec<Placed>,
    pub mass: Fx,
    pub mobility: Mobility,
    pub material: PhysicalMaterial,
    pub profile: CollisionProfile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Body {
    pub place: Placement,
    pub velocity: Location,
    pub spin: Location,
    pub asleep: bool,
}

impl Mobility {
    pub(crate) fn to_solver(self) -> BodyType {
        match self {
            Mobility::Static => BodyType::Static,
            Mobility::Kinematic => BodyType::Kinematic,
            Mobility::Dynamic => BodyType::Dynamic,
        }
    }
}

impl BodySetup {
    pub fn fixed(shapes: Vec<Placed>) -> BodySetup {
        BodySetup {
            shapes,
            mass: Fx::ZERO,
            mobility: Mobility::Static,
            material: PhysicalMaterial::default(),
            profile: CollisionProfile::default(),
        }
    }

    pub fn loose(shapes: Vec<Placed>, mass: Fx) -> BodySetup {
        BodySetup {
            mass,
            mobility: Mobility::Dynamic,
            ..BodySetup::fixed(shapes)
        }
    }

    pub(crate) fn check(&self) -> Result<(), PhysicsError> {
        if self.shapes.is_empty() {
            return Err(PhysicsError::setup("has no shape"));
        }
        let shapes = self.shapes.iter().find_map(Placed::fault);
        if let Some(reason) = shapes.or_else(|| self.material.fault()) {
            return Err(PhysicsError::setup(reason));
        }
        if self.mobility != Mobility::Dynamic {
            return Ok(());
        }
        if self.mass < LIGHTEST || self.mass > Fx::from_int(HEAVIEST) {
            return Err(PhysicsError::setup(format!(
                "weighs {:.3} kg; a loose body weighs from 0.05 to {HEAVIEST} kg",
                self.mass.to_f64()
            )));
        }
        let least = if self.shapes.len() > 1 {
            THINNEST_LOOSE_WALL_CM
        } else {
            THINNEST_LOOSE_PART_CM
        };
        let least_size = to_metres(Fx::from_int(least)) - Real::from_raw(4);
        if self
            .shapes
            .iter()
            .any(|placed| placed.thickness() < least_size)
        {
            return Err(PhysicsError::setup(format!(
                "has a part thinner than {least} cm, which would fall through floors"
            )));
        }
        Ok(())
    }

    pub(crate) fn hash_into(&self, hasher: &mut StateHasher) {
        hasher.write_u64(self.shapes.len() as u64);
        for placed in &self.shapes {
            placed.hash_into(hasher);
        }
        self.mass.hash_into(hasher);
        hasher.write_u8(self.mobility as u8);
        self.material.hash_into(hasher);
        hasher.write_u8(self.profile.bits());
    }
}

impl Component for Body {
    const NAME: &'static str = "body";

    fn hash_into(&self, hasher: &mut StateHasher) {
        self.place.hash_into(hasher);
        for part in [self.velocity, self.spin] {
            for value in [part.x, part.y, part.z] {
                value.hash_into(hasher);
            }
        }
        hasher.write_bool(self.asleep);
    }

    fn fields(&self) -> Fields {
        let (at, turn) = (self.place.at, self.place.turn);
        vec![
            ("x", FieldValue::Fx(at.x)),
            ("y", FieldValue::Fx(at.y)),
            ("z", FieldValue::Fx(at.z)),
            ("turn_x", FieldValue::Fx(turn.x)),
            ("turn_y", FieldValue::Fx(turn.y)),
            ("turn_z", FieldValue::Fx(turn.z)),
            ("turn_w", FieldValue::Fx(turn.w)),
            ("velocity_x", FieldValue::Fx(self.velocity.x)),
            ("velocity_y", FieldValue::Fx(self.velocity.y)),
            ("velocity_z", FieldValue::Fx(self.velocity.z)),
            ("spin_x", FieldValue::Fx(self.spin.x)),
            ("spin_y", FieldValue::Fx(self.spin.y)),
            ("spin_z", FieldValue::Fx(self.spin.z)),
            ("asleep", FieldValue::Bool(self.asleep)),
        ]
    }
}
