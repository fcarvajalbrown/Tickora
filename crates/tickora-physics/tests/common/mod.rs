#![allow(dead_code)]

pub mod walking;

use tickora_core::ecs::Entity;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_physics::{
    BodySetup, CollisionLevel, CollisionProfile, Form, LevelPart, PhysicalMaterial, PhysicsWorld,
    Placed, Placement, Shape,
};

pub fn cm(value: i32) -> Fx {
    Fx::from_int(value)
}

pub fn at(x: i32, y: i32, z: i32) -> Location {
    Location::new(cm(x), cm(y), cm(z))
}

pub fn entity(index: u32) -> Entity {
    Entity::new(index, 0)
}

pub fn block(x: i32, y: i32, z: i32) -> Shape {
    Shape::Box { half: at(x, y, z) }
}

pub fn ball(radius: i32) -> Shape {
    Shape::Sphere { radius: cm(radius) }
}

pub fn crate_of(half: i32, mass: i32) -> BodySetup {
    BodySetup::loose(vec![Placed::from(block(half, half, half))], cm(mass))
}

pub fn quad(corners: [Location; 4]) -> Vec<[Location; 3]> {
    let [a, b, c, d] = corners;
    vec![[a, b, c], [a, c, d]]
}

pub fn part(name: &str, triangles: Vec<[Location; 3]>) -> LevelPart {
    LevelPart {
        name: name.to_string(),
        form: Form::Triangles(triangles),
        material: PhysicalMaterial::default(),
        profile: CollisionProfile::BLOCK_ALL,
    }
}

pub fn floor_tile(name: &str, x: i32, y: i32, side: i32) -> LevelPart {
    part(
        name,
        quad([
            at(x, y, 0),
            at(x + side, y, 0),
            at(x + side, y + side, 0),
            at(x, y + side, 0),
        ]),
    )
}

pub fn level(parts: &[LevelPart]) -> CollisionLevel {
    let built = CollisionLevel::build(parts);
    assert_eq!(built.faults, []);
    built.level
}

pub fn on_floor() -> PhysicsWorld {
    let mut world = PhysicsWorld::new();
    let tiles: Vec<LevelPart> = (-2..2)
        .flat_map(|x| (-2..2).map(move |y| (x, y)))
        .map(|(x, y)| floor_tile(&format!("floor {x} {y}"), x * 200, y * 200, 200))
        .collect();
    world.set_level(Some(level(&tiles))).unwrap();
    world
}

pub fn put(world: &mut PhysicsWorld, index: u32, setup: BodySetup, place: Location) {
    world
        .spawn_body(entity(index), setup, Placement::at(place))
        .unwrap();
}

pub fn height(world: &PhysicsWorld, index: u32) -> f64 {
    world.body(entity(index)).unwrap().place.at.z.to_f64()
}

pub fn steps(world: &mut PhysicsWorld, ticks: u32) {
    for _ in 0..ticks {
        world.step();
    }
}

pub fn slab(name: &str, low: Location, high: Location) -> LevelPart {
    wedge(name, low, high, high.z)
}

pub fn wedge(name: &str, low: Location, high: Location, far: Fx) -> LevelPart {
    let corner = |x: Fx, y: Fx, z: Fx| Location::new(x, y, z);
    let [a, b, c, d] = [
        corner(low.x, low.y, low.z),
        corner(high.x, low.y, low.z),
        corner(high.x, high.y, low.z),
        corner(low.x, high.y, low.z),
    ];
    let [e, f, g, h] = [
        corner(low.x, low.y, high.z),
        corner(high.x, low.y, far),
        corner(high.x, high.y, far),
        corner(low.x, high.y, high.z),
    ];
    let sides = [
        [e, f, g, h],
        [d, c, b, a],
        [a, b, f, e],
        [b, c, g, f],
        [c, d, h, g],
        [d, a, e, h],
    ];
    let flat = |[a, b, c]: &[Location; 3]| a == b || b == c || a == c;
    let triangles = sides.into_iter().flat_map(quad);
    part(name, triangles.filter(|one| !flat(one)).collect())
}

pub fn standing_on(parts: &[LevelPart]) -> PhysicsWorld {
    let mut world = PhysicsWorld::new();
    world.set_level(Some(level(parts))).unwrap();
    world
}
