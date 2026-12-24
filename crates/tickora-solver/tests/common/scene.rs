use tickora_solver::body::{body_set_mass_data, create_body};
use tickora_solver::fix;
use tickora_solver::geometry::MassData;
use tickora_solver::hull::make_box_hull;
use tickora_solver::id::{BodyId, ShapeId};
use tickora_solver::math_functions::{Pos, VEC3_ZERO, Vec3, make_diagonal_matrix};
use tickora_solver::real::Real;
use tickora_solver::shape::create_hull_shape;
use tickora_solver::types::{BodyDef, BodyType, ShapeDef};
use tickora_solver::world::World;

pub const TICK: Real = fix!(0.016666667);
pub const SUB_STEPS: i32 = 4;

pub fn at(x: Real, y: Real, z: Real) -> Pos {
    Pos { x, y, z }
}

pub fn add_body(world: &mut World, type_: BodyType, position: Pos) -> BodyId {
    let def = BodyDef {
        type_,
        position,
        ..BodyDef::default()
    };
    create_body(world, &def)
}

pub fn add_box(
    world: &mut World,
    type_: BodyType,
    position: Pos,
    half: Vec3,
    shape: &ShapeDef,
) -> (BodyId, ShapeId) {
    let body = add_body(world, type_, position);
    let hull = make_box_hull(half.x, half.y, half.z);
    let shape = create_hull_shape(world, body, shape, &hull.base);
    (body, shape)
}

#[derive(Clone, Copy)]
pub struct Weight {
    pub mass: Real,
    pub half: Real,
}

pub const HEAVY: Weight = Weight {
    mass: fix!(1000.0),
    half: fix!(0.5),
};

pub const LIGHT: Weight = Weight {
    mass: fix!(0.1),
    half: fix!(0.05),
};

pub fn add_weight(world: &mut World, weight: Weight, position: Pos) -> BodyId {
    let half = Vec3::new(weight.half, weight.half, weight.half);
    let shape = ShapeDef::default();
    let body = add_box(world, BodyType::Dynamic, position, half, &shape).0;
    let side = fix!(2.0) * weight.half;
    let inertia = weight.mass * side * side / fix!(6.0);
    let mass_data = MassData {
        mass: weight.mass,
        center: VEC3_ZERO,
        inertia: make_diagonal_matrix(inertia, inertia, inertia),
    };
    body_set_mass_data(world, body, mass_data);
    body
}

pub fn step(world: &mut World, ticks: i32) {
    for _ in 0..ticks {
        world.step(TICK, SUB_STEPS);
    }
}

pub fn assert_near(value: Real, wanted: Real, tolerance: Real) {
    assert!(
        (value - wanted).abs() <= tolerance,
        "{} is not near {}",
        value.raw(),
        wanted.raw()
    );
}
