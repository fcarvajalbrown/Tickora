use tickora_core::rng::Rng;
use tickora_core::save::Parts;
use tickora_physics::{BodySetup, PhysicsWorld, Placed, Shape};

mod common;
use common::{at, ball, block, cm, crate_of, entity, on_floor, put};

const TICKS_AFTER: u32 = 600;
const MOST_BODIES: u32 = 14;

fn shape(rng: &mut Rng) -> Shape {
    match rng.below(4) {
        0 => ball(12),
        1 => block(15, 10, 12),
        2 => Shape::Capsule {
            radius: cm(10),
            half_height: cm(22),
        },
        _ => Shape::Cylinder {
            radius: cm(12),
            half_height: cm(14),
        },
    }
}

fn disturb(world: &mut PhysicsWorld, tick: u32, seed: u64) {
    let mut rng = Rng::new(seed.wrapping_mul(1_000_003) ^ u64::from(tick), 5);
    if !rng.chance(1, 20) {
        return;
    }
    let index = rng.below(MOST_BODIES);
    let one = entity(index);
    match rng.below(5) {
        0 => {
            world.remove_body(one);
        }
        1 if world.body(one).is_some() => {
            let push = at(rng.below(300) as i32 - 150, 80, rng.below(200) as i32);
            world.set_speeds(one, push, at(1, 0, 2)).unwrap();
        }
        _ if world.body(one).is_none() => {
            let place = at(rng.below(120) as i32, rng.below(120) as i32, 60);
            let setup = BodySetup::loose(vec![Placed::from(shape(&mut rng))], cm(5));
            put(world, index, setup, place);
        }
        _ => {}
    }
}

fn run(world: &mut PhysicsWorld, seed: u64, from: u32, ticks: u32) -> Vec<u64> {
    (from..from + ticks)
        .map(|tick| {
            disturb(world, tick, seed);
            world.step();
            world.state_hash()
        })
        .collect()
}

#[test]
fn piles_saved_at_any_tick_go_on_exactly() {
    for seed in 0..24 {
        let ticks = Rng::new(seed, 1).below(700);
        let mut world = on_floor();
        run(&mut world, seed, 0, ticks);
        let mut parts = Parts::default();
        world.save(&mut parts).unwrap();
        let mut loaded = on_floor();
        loaded.load(&mut parts).unwrap();
        parts.finish().unwrap();
        assert_eq!(loaded.state_hash(), world.state_hash(), "seed {seed}");
        assert_eq!(
            run(&mut loaded, seed, ticks, TICKS_AFTER),
            run(&mut world, seed, ticks, TICKS_AFTER),
            "seed {seed}, saved at {ticks}"
        );
    }
}

#[test]
fn a_sleeping_pile_wakes_the_same() {
    let mut world = on_floor();
    for index in 0..4 {
        let height = 11 + 21 * index as i32;
        put(&mut world, index, crate_of(10, 5), at(20, 20, height));
    }
    for _ in 0..400 {
        world.step();
    }
    assert!(world.body(entity(0)).unwrap().asleep);
    let mut parts = Parts::default();
    world.save(&mut parts).unwrap();
    let mut loaded = on_floor();
    loaded.load(&mut parts).unwrap();
    for world in [&mut world, &mut loaded] {
        world
            .set_speeds(entity(3), at(200, 0, 0), at(0, 0, 0))
            .unwrap();
        for _ in 0..TICKS_AFTER {
            world.step();
        }
    }
    assert_eq!(loaded.state_hash(), world.state_hash());
}

#[test]
fn another_level_is_refused_and_the_world_stays_as_it_was() {
    let mut parts = Parts::default();
    on_floor().save(&mut parts).unwrap();
    let mut bare = PhysicsWorld::new();
    let before = bare.state_hash();
    let error = bare.load(&mut parts).unwrap_err().to_string();
    assert!(error.contains("level have changed"), "{error}");
    assert_eq!(bare.state_hash(), before);
}
