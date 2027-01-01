mod common;

use common::walking::*;
use common::*;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_physics::{BodySetup, CharacterInput, CharacterTuning, Lift, PhysicsWorld, Placed};

const LIFT: u32 = 50;
const HASH_OF_THE_YARD: u64 = 6_244_395_973_948_745_539;

fn boxed(half: Location, mass: i32) -> BodySetup {
    let shape = block(
        half.x.floor_to_int() as i32,
        half.y.floor_to_int() as i32,
        half.z.floor_to_int() as i32,
    );
    BodySetup::loose(vec![Placed::from(shape)], cm(mass))
}

fn far(from: [f64; 3], to: [f64; 3]) -> f64 {
    let parts = from.iter().zip(to).map(|(from, to)| (from - to).powi(2));
    parts.sum::<f64>().sqrt()
}

fn with_a_lift(low: Location, high: Location, feet: Location) -> Walker {
    let mut world = on_floor();
    put(&mut world, LIFT, platform(at(60, 60, 10)), low);
    let mut walker = Walker::new(world, feet);
    walker.lift = Some((LIFT, Lift::between(low, high)));
    walker
}

fn send(walker: &mut Walker, up: bool) {
    walker.lift.as_mut().unwrap().1.goes_up = up;
}

#[test]
fn a_crate_he_stands_on_for_a_minute_stays_where_it_is() {
    for (x, y) in [(0, 0), (15, 10)] {
        let mut world = on_floor();
        put(&mut world, 1, crate_of(30, 20), at(0, 0, 30));
        let mut walker = Walker::new(world, at(x, y, 60));
        let (crate_at, feet) = (walker.at(1), walker.place());
        for _ in 0..3_600 {
            walker.step(REST);
            assert!(walker.movement.on_ground());
        }
        assert!(far(walker.at(1), crate_at) < 1.0, "{:?}", walker.at(1));
        assert!(far(walker.place(), feet) < 1.0, "{:?}", walker.place());
    }
}

#[test]
fn a_crate_tips_when_he_stands_over_its_edge() {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(30, 20), at(0, 0, 30));
    let mut walker = Walker::new(world, at(45, 0, 60));
    let mut upright = 1.0f64;
    for _ in 0..90 {
        walker.step(REST);
        let up = walker.body(1).place.turn.axes().up.z.to_f64();
        upright = upright.min(up);
    }
    assert!(upright < 0.99, "{upright}");
}

#[test]
fn two_crates_lead_him_up_to_a_ledge() {
    let ledge = slab("ledge", at(205, -100, 0), at(500, 100, 120));
    let ground = slab("ground", at(-500, -500, -20), at(1_000, 500, 0));
    let mut world = standing_on(&[ground, ledge]);
    put(&mut world, 1, boxed(at(30, 30, 20), 60), at(100, 0, 20));
    put(&mut world, 2, boxed(at(30, 30, 40), 60), at(170, 0, 40));
    let mut walker = Walker::new(world, at(0, 0, 0));
    for height in [40.0, 80.0, 120.0] {
        walker.go(EAST, 60);
        walker.step(LEAP);
        walker.go(EAST, 60);
        let [x, _, z] = walker.place();
        assert!((z - height).abs() < 1.0, "{height}: {x} {z}");
    }
}

#[test]
fn a_lift_carries_him_and_a_sleeping_crate_up_and_down() {
    let mut walker = with_a_lift(at(0, 0, 10), at(0, 0, 310), at(0, 0, 20));
    put(&mut walker.world, 1, crate_of(10, 10), at(45, 45, 30));
    walker.go(REST, 120);
    assert!(walker.body(1).asleep);
    for (up, top) in [(true, 320.0), (false, 20.0)] {
        send(&mut walker, up);
        for _ in 0..480 {
            walker.step(REST);
            let lift = walker.at(LIFT)[2] + 10.0;
            let [x, y, z] = walker.place();
            assert!(walker.movement.on_ground());
            assert!((z - lift).abs() < 1.0, "{z} on {lift}");
            assert!(x.abs() < 0.1 && y.abs() < 0.1, "{x} {y}");
            let on_it = walker.at(1)[2] - 10.0;
            assert!((on_it - lift).abs() < 1.5, "{on_it} on {lift}");
        }
        let z = walker.place()[2];
        assert!((z - top).abs() < 0.1, "{z}");
        assert_eq!(walker.body(LIFT).velocity, Location::default());
    }
}

#[test]
fn a_floor_that_slides_takes_him_along_even_when_he_jumps() {
    let mut walker = with_a_lift(at(-200, 0, 10), at(200, 0, 10), at(-200, 0, 20));
    walker.go(REST, 2);
    send(&mut walker, true);
    for tick in 0..90 {
        let step = walker.step(REST);
        assert!(step.travelled.to_f64() < 0.05, "{tick}: {step:?}");
        let beside = walker.place()[0] - walker.at(LIFT)[0];
        assert!(beside.abs() < 0.5, "{tick}: {beside}");
    }
    let jump = CharacterInput {
        jumping: true,
        ..REST
    };
    assert!(walker.step(jump).jumped);
    let mut highest = 0.0f64;
    for _ in 0..50 {
        walker.step(REST);
        highest = highest.max(walker.place()[2]);
    }
    let beside = walker.place()[0] - walker.at(LIFT)[0];
    assert!(highest > 55.0 && beside.abs() < 10.0, "{highest} {beside}");
    assert!(walker.movement.on_ground());
}

#[test]
fn a_lift_stops_for_whoever_is_under_it_and_for_a_low_roof() {
    let mut walker = with_a_lift(at(0, 0, 10), at(0, 0, 310), at(150, 0, 0));
    send(&mut walker, true);
    walker.go(REST, 480);
    walker.feet = at(0, 0, 0);
    walker.go(REST, 2);
    send(&mut walker, false);
    walker.go(REST, 480);
    assert!(walker.lift.unwrap().1.is_blocked());
    let under = walker.at(LIFT)[2] - 10.0;
    assert!((189.0..200.0).contains(&under), "{under}");
    walker.feet = at(150, 0, 0);
    walker.go(REST, 480);
    assert!((walker.at(LIFT)[2] - 10.0).abs() < 0.1);

    let mut walker = with_a_lift(at(0, 0, 10), at(0, 0, 310), at(0, 0, 20));
    let roof = BodySetup::fixed(vec![Placed::from(block(100, 100, 10))]);
    put(&mut walker.world, 9, roof, at(0, 0, 310));
    walker.go(REST, 2);
    send(&mut walker, true);
    walker.go(REST, 480);
    assert!(walker.lift.unwrap().1.is_blocked());
    let head = walker.place()[2] + 190.0;
    assert!((285.0..301.0).contains(&head), "{head}");
}

fn left_alone(mass: i32) -> [f64; 3] {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(30, mass), at(-200, 0, 30));
    let mut walker = Walker::new(world, at(-350, 0, 0));
    walker.go(REST, 112);
    walker.at(1)
}

fn pushed(mass: i32, tuning: Option<CharacterTuning>) -> ([f64; 3], f64) {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(30, mass), at(-200, 0, 30));
    let mut walker = Walker::new(world, at(-350, 0, 0));
    walker.tuning = tuning.unwrap_or(walker.tuning);
    walker.go(REST, 2);
    walker.go(EAST, 110);
    let up = walker.body(1).place.turn.axes().up.z.to_f64();
    (walker.at(1), up)
}

#[test]
fn he_pushes_a_light_crate_by_walking_and_never_one_of_200_kg() {
    let (moved, upright) = pushed(10, None);
    let by = moved[0] - left_alone(10)[0];
    assert!(by > 40.0 && upright > 0.99, "{by} {upright}");
    let (still, _) = pushed(200, None);
    assert_eq!(still, left_alone(200));
    assert!((still[0] + 200.0).abs() < 0.2, "{still:?}");
    let (still, _) = pushed(10, Some(CharacterTuning::default()));
    assert_eq!(still, left_alone(10));
}

fn yard() -> Walker {
    let mut world: PhysicsWorld = on_floor();
    put(&mut world, LIFT, platform(at(60, 60, 10)), at(200, 200, 10));
    for (index, (x, y)) in [(-200, 0), (0, 150), (100, -150), (-100, -200)]
        .into_iter()
        .enumerate()
    {
        let index = index as i32;
        let setup = boxed(at(20 + index * 3, 25, 20), 5 + index * 15);
        put(&mut world, 1 + index as u32, setup, at(x, y, 20));
    }
    let mut walker = Walker::new(world, at(0, 0, 0));
    let lift = Lift::between(at(200, 200, 10), at(200, 200, 160));
    walker.lift = Some((LIFT, lift));
    walker
}

fn wander(walker: &mut Walker, ticks: u32) {
    let mut rng = Rng::from_seed(28);
    let mut input = REST;
    for _ in 0..ticks {
        if rng.below(25) == 0 {
            input = CharacterInput {
                forward: rng.below(4) as i8 / 2,
                right: 0,
                lean: None,
                yaw: cm(rng.below(360) as i32),
                pitch: Fx::ZERO,
                running: rng.below(3) == 0,
                crouching: rng.below(6) == 0,
                jumping: rng.below(3) == 0,
            };
        }
        if rng.below(300) == 0 {
            let lift = &mut walker.lift.as_mut().unwrap().1;
            lift.goes_up = !lift.goes_up;
        }
        let edge = |at: Fx| at.abs() > cm(350);
        if edge(walker.feet.x) || edge(walker.feet.y) {
            walker.feet = at(0, 0, 0);
        }
        walker.step(input);
    }
}

#[test]
fn a_walk_among_crates_and_a_lift_is_the_same_everywhere() {
    let mut walker = yard();
    wander(&mut walker, 3_000);
    assert_eq!(walker.hash(), HASH_OF_THE_YARD);
}

#[test]
fn a_lift_that_is_told_how_far_stops_there() {
    let mut walker = with_a_lift(at(0, 0, 10), at(0, 0, 210), at(300, 0, 0));
    for (percent, height) in [(50, 110.0), (100, 210.0), (25, 60.0), (0, 10.0)] {
        walker.lift.as_mut().unwrap().1.share = Some(Fx::from_ratio(percent, 100));
        for _ in 0..240 {
            walker.step(REST);
        }
        let there = walker.at(LIFT)[2];
        assert!((there - height).abs() < 0.05, "{percent}: {there}");
    }
}
