mod common;

use common::*;
use tickora_core::ecs::Component;
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::rng::Rng;
use tickora_physics::turn::sin_cos;
use tickora_physics::{
    BodySetup, Channel, CharacterInput, CharacterMovement, CharacterStep, CharacterTuning,
    LevelPart, PhysicsWorld, Placed, QueryParams, Size, Struck,
};

const EAST: CharacterInput = CharacterInput {
    forward: 1,
    right: 0,
    lean: None,
    yaw: Fx::ZERO,
    pitch: Fx::ZERO,
    running: false,
    crouching: false,
    jumping: false,
};
const RUN: CharacterInput = CharacterInput {
    running: true,
    ..EAST
};
const REST: CharacterInput = CharacterInput { forward: 0, ..EAST };

struct Walker {
    world: PhysicsWorld,
    tuning: CharacterTuning,
    movement: CharacterMovement,
    feet: Location,
}

impl Walker {
    fn new(world: PhysicsWorld, feet: Location) -> Walker {
        let tuning = CharacterTuning::default();
        Walker {
            world,
            tuning,
            movement: CharacterMovement::standing(&tuning, feet),
            feet,
        }
    }

    fn step(&mut self, input: CharacterInput) -> CharacterStep {
        let params = QueryParams::on(Channel::Characters);
        self.movement
            .step(&self.world, &self.tuning, &mut self.feet, &input, &params)
    }

    fn go(&mut self, input: CharacterInput, ticks: u32) {
        for _ in 0..ticks {
            self.step(input);
        }
    }

    fn place(&self) -> [f64; 3] {
        [self.feet.x, self.feet.y, self.feet.z].map(Fx::to_f64)
    }

    fn hash(&self) -> u64 {
        let mut hasher = StateHasher::new();
        self.movement.hash_into(&mut hasher);
        Component::hash_into(&self.feet, &mut hasher);
        hasher.finish()
    }
}

fn ground() -> LevelPart {
    slab("ground", at(-1_000, -500, -20), at(4_000, 500, 0))
}

fn stairs(count: i32, rise: i32, depth: i32) -> Vec<LevelPart> {
    let step = |index: i32| {
        slab(
            &format!("step {index}"),
            at(100 + index * depth, -100, 0),
            at(3_000, 100, (index + 1) * rise),
        )
    };
    [ground()].into_iter().chain((0..count).map(step)).collect()
}

fn slope(degrees: i32, length: i32) -> Vec<LevelPart> {
    let (sin, cos) = sin_cos(cm(degrees));
    let top = cm(length) * sin / cos;
    vec![
        ground(),
        wedge("slope", at(100, -200, 0), at(100 + length, 200, 0), top),
    ]
}

#[test]
fn it_stands_still_and_walks_at_its_speed() {
    let mut walker = Walker::new(standing_on(&[ground()]), at(0, 0, 0));
    walker.go(REST, 120);
    assert_eq!(walker.feet, at(0, 0, 0));
    assert!(walker.movement.on_ground());
    walker.go(EAST, 60);
    walker.go(REST, 30);
    let [x, y, z] = walker.place();
    assert!((230.0..250.0).contains(&x), "{x}");
    assert!(y.abs() < 0.01 && z.abs() < 0.02, "{y} {z}");
    let from = x;
    walker.go(RUN, 60);
    assert!((430.0..445.0).contains(&(walker.place()[0] - from)));
    let mut slanted = Walker::new(standing_on(&[ground()]), at(0, 0, 0));
    let input = CharacterInput { right: 1, ..EAST };
    slanted.go(input, 60);
    let [x, y, _] = slanted.place();
    assert!((x - y).abs() < 0.1 && (220.0..240.0).contains(&x.hypot(y)));
}

#[test]
fn the_placed_cube_of_the_audit_stops_it() {
    let mut world = standing_on(&[ground()]);
    let cube = BodySetup::fixed(vec![Placed::from(block(50, 50, 50))]);
    put(&mut world, 9, cube, at(500, 0, 50));
    let mut walker = Walker::new(world, at(150, 0, 0));
    walker.go(EAST, 150);
    let x = walker.place()[0];
    assert!((414.0..416.0).contains(&x), "{x}");
    let blocker = walker.movement.blocked_by.map(|(struck, _)| struck);
    assert_eq!(blocker, Some(Struck::Body(entity(9))));
}

#[test]
fn it_slides_along_a_slanted_wall() {
    let wall = slab("wall", at(200, -500, 0), at(220, 500, 250));
    let mut walker = Walker::new(standing_on(&[ground(), wall]), at(0, -300, 0));
    let input = CharacterInput {
        yaw: cm(45),
        ..EAST
    };
    walker.go(input, 120);
    let [x, y, _] = walker.place();
    assert!((164.0..166.0).contains(&x), "{x}");
    assert!((0.0..60.0).contains(&y), "{y}");
}

#[test]
fn it_climbs_and_descends_stairs_of_25_cm_walking_and_running() {
    for (input, most) in [(EAST, 6.0), (RUN, 10.0)] {
        let mut walker = Walker::new(standing_on(&stairs(8, 25, 30)), at(0, 0, 0));
        let mut ticks = 0;
        let mut eye = walker.movement.eye(walker.feet).z;
        while walker.place()[0] < 420.0 {
            walker.step(input);
            ticks += 1;
            assert!(ticks < 160, "stuck at {:?}", walker.place());
            assert!(walker.movement.on_ground(), "{:?}", walker.place());
            let now = walker.movement.eye(walker.feet).z;
            assert!((now - eye).to_f64().abs() < most, "the eye jumps");
            eye = now;
        }
        walker.go(REST, 60);
        assert!((walker.place()[2] - 200.0).abs() < 0.05);
        let back = CharacterInput {
            forward: -1,
            ..input
        };
        for _ in 0..160 {
            walker.step(back);
            assert!(walker.movement.on_ground(), "{:?}", walker.place());
        }
        assert!(walker.place()[2].abs() < 0.05);
    }
}

#[test]
fn a_step_of_30_cm_is_climbed_and_one_of_31_is_refused() {
    for input in [EAST, RUN] {
        for rise in [28, 30, 31, 32, 35, 40, 60, 64, 70] {
            let mut walker = Walker::new(standing_on(&stairs(1, rise, 30)), at(0, 0, 0));
            walker.go(input, 200);
            walker.go(REST, 30);
            let [x, _, z] = walker.place();
            if rise <= 30 {
                assert!(x > 300.0 && (z - f64::from(rise)).abs() < 0.05, "{rise}");
            } else {
                assert!(x < 100.0 && z.abs() < 0.05, "{rise}: {x} {z}");
            }
        }
    }
}

#[test]
fn a_slope_of_45_degrees_holds_and_one_of_46_does_not() {
    for input in [EAST, RUN] {
        let mut walker = Walker::new(standing_on(&slope(45, 400)), at(0, 0, 0));
        walker.go(input, 70);
        let up = walker.feet;
        assert!(up.z.to_f64() > 100.0);
        walker.go(REST, 40);
        let rested = walker.feet;
        walker.go(REST, 300);
        assert_eq!(walker.feet, rested);

        let mut walker = Walker::new(standing_on(&slope(46, 400)), at(0, 0, 0));
        walker.go(input, 300);
        let [x, _, z] = walker.place();
        assert!(x < 110.0 && z.abs() < 1.0, "{x} {z}");
        let (sin, cos) = sin_cos(cm(46));
        let on_it = Location::new(cm(300), Fx::ZERO, cm(200) * sin / cos + cm(1));
        let mut walker = Walker::new(standing_on(&slope(46, 400)), on_it);
        walker.go(input, 300);
        assert!(walker.place()[0] < 110.0, "{:?}", walker.place());
    }
}

#[test]
fn a_jump_rises_46_cm_and_needs_the_ground() {
    let mut walker = Walker::new(standing_on(&[ground()]), at(0, 0, 0));
    let jump = CharacterInput {
        jumping: true,
        ..REST
    };
    walker.go(REST, 2);
    assert!(walker.step(jump).jumped);
    let mut top = 0.0f64;
    let mut landed = None;
    for _ in 0..60 {
        let step = walker.step(if landed.is_none() { jump } else { REST });
        top = top.max(walker.place()[2]);
        if let Some(speed) = step.landed_at {
            landed = Some(speed.to_f64());
            break;
        }
        assert!(!step.jumped);
    }
    assert!((42.0..47.0).contains(&top), "{top}");
    assert!((280.0..330.0).contains(&landed.unwrap()), "{landed:?}");
    walker.go(REST, 60);
    assert!(walker.place()[2].abs() < 0.05);
    let crouched = CharacterInput {
        crouching: true,
        ..jump
    };
    assert!(!walker.step(crouched).jumped);
    walker.go(REST, 60);
    walker.tuning.jump_z_velocity = Fx::ZERO;
    assert!(!walker.step(jump).jumped);
}

#[test]
fn a_jump_lands_on_a_ledge_that_a_step_cannot_reach() {
    let mut walker = Walker::new(standing_on(&stairs(1, 40, 30)), at(0, 0, 0));
    walker.go(EAST, 60);
    assert!(walker.place()[0] < 100.0);
    walker.step(CharacterInput {
        jumping: true,
        ..EAST
    });
    walker.go(EAST, 90);
    let [x, _, z] = walker.place();
    assert!(x > 200.0 && (z - 40.0).abs() < 0.05, "{x} {z}");
}

#[test]
fn a_long_fall_reports_its_speed_and_ends_on_the_floor() {
    let shelf = slab("shelf", at(-300, -100, 0), at(0, 100, 400));
    let mut walker = Walker::new(standing_on(&[ground(), shelf]), at(-60, 0, 400));
    let landings: Vec<f64> = (0..240)
        .filter_map(|_| walker.step(EAST).landed_at)
        .map(Fx::to_f64)
        .collect();
    let [speed] = landings[..] else {
        panic!("{landings:?}");
    };
    assert!((840.0..930.0).contains(&speed), "{speed}");
    assert!(walker.place()[2].abs() < 0.05);
}

#[test]
fn it_crawls_through_a_passage_and_cannot_stand_up_in_it() {
    let roof = slab("roof", at(200, -200, 150), at(600, 200, 300));
    let crawl = CharacterInput {
        crouching: true,
        ..EAST
    };
    let mut walker = Walker::new(standing_on(&[ground(), roof]), at(0, 0, 0));
    walker.go(EAST, 120);
    assert!(walker.place()[0] < 200.0, "{:?}", walker.place());
    walker.go(crawl, 120);
    assert!(walker.place()[0] > 300.0, "{:?}", walker.place());
    walker.go(REST, 60);
    assert_eq!(walker.movement.size, Size::Crouching);
    let eye = walker.movement.eye(walker.feet).z.to_f64();
    assert!((eye - 110.0).abs() < 0.1, "{eye}");
    let blocked = walker.place();
    walker.go(EAST, 60);
    assert!(walker.place()[0] > blocked[0]);
    walker.go(crawl, 200);
    walker.go(REST, 60);
    assert_eq!(walker.movement.size, Size::Standing);
    let eye = walker.movement.eye(walker.feet).z.to_f64();
    assert!((eye - 180.0).abs() < 0.1, "{eye}");
}

#[test]
fn a_ramp_that_runs_into_a_ceiling_stops_it_before_its_legs_are_squeezed() {
    let mut parts = slope(30, 600);
    parts.push(slab("ceiling", at(-500, -300, 300), at(1_500, 300, 320)));
    let mut walker = Walker::new(standing_on(&parts), at(0, 0, 0));
    walker.go(EAST, 300);
    let [x, _, z] = walker.place();
    let under = (x - 100.0) * 30f64.to_radians().tan();
    assert!((95.0..111.0).contains(&z), "{x} {z}");
    assert!((under - z).abs() < 1.0, "{under} {z}");
}

#[test]
fn it_is_not_trapped_between_two_steep_sides() {
    let side = |name: &str, near: i32, far: i32, low: i32, high: i32| {
        let ends = (at(near, -200, 0), at(far, 200, low));
        wedge(name, ends.0, ends.1, cm(high))
    };
    let parts = [side("left", -200, 0, 300, 0), side("right", 0, 200, 0, 300)];
    let mut walker = Walker::new(standing_on(&parts), at(5, 0, 40));
    walker.go(REST, 120);
    assert!(!walker.movement.on_ground());
    let jumped = (0..10).any(|_| {
        walker
            .step(CharacterInput {
                jumping: true,
                ..REST
            })
            .jumped
    });
    assert!(jumped, "{:?} {:?}", walker.place(), walker.movement);
}

#[test]
fn a_gap_narrower_than_the_body_holds_it() {
    let parts = [
        slab("left", at(-300, -200, 0), at(-15, 200, 100)),
        slab("right", at(15, -200, 0), at(300, 200, 100)),
    ];
    let mut walker = Walker::new(standing_on(&parts), at(-100, 0, 100));
    for _ in 0..60 {
        walker.step(EAST);
        assert!(walker.movement.on_ground());
        assert!((walker.place()[2] - 100.0).abs() < 0.05);
    }
    assert!(walker.place()[0] > 100.0);
}

#[test]
fn a_corner_of_many_small_triangles_holds_it() {
    let fine = |name: &str, point: fn(i32, i32) -> Location| {
        let cells = (0..50).flat_map(|a| (0..50).map(move |b| (a, b)));
        let triangles = cells.flat_map(|(a, b)| {
            quad([
                point(a, b),
                point(a + 1, b),
                point(a + 1, b + 1),
                point(a, b + 1),
            ])
        });
        part(name, triangles.collect())
    };
    let parts = [
        fine("floor", |a, b| at(a * 5, b * 5, 0)),
        fine("east", |a, b| at(250, b * 5, a * 5)),
        fine("north", |a, b| at(a * 5, 250, b * 5)),
    ];
    let mut walker = Walker::new(standing_on(&parts), at(100, 100, 0));
    let input = CharacterInput { yaw: cm(40), ..RUN };
    walker.go(input, 600);
    let [x, y, z] = walker.place();
    assert!((214.0..216.0).contains(&x) && (214.0..216.0).contains(&y));
    assert!(z.abs() < 0.2, "{x} {y} {z}");
}

fn full_room() -> Vec<LevelPart> {
    let mut parts = vec![
        slab("floor", at(-20, -20, -20), at(1_020, 1_020, 0)),
        slab("ceiling", at(-20, -20, 400), at(1_020, 1_020, 420)),
        slab("west", at(-20, -20, -20), at(0, 1_020, 420)),
        slab("east", at(1_000, -20, -20), at(1_020, 1_020, 420)),
        slab("south", at(-20, -20, -20), at(1_020, 0, 420)),
        slab("north", at(-20, 1_000, -20), at(1_020, 1_020, 420)),
        wedge("ramp", at(200, 0, 0), at(400, 150, 0), cm(150)),
        wedge("steep", at(600, 0, 0), at(700, 200, 0), cm(170)),
        slab("roof", at(700, 400, 150), at(1_000, 700, 170)),
        slab("pillar", at(480, 480, 0), at(520, 520, 400)),
        slab("low", at(100, 700, 0), at(180, 780, 45)),
        slab("lower", at(180, 700, 0), at(260, 780, 28)),
        slab("slit", at(310, 700, 0), at(400, 780, 45)),
    ];
    parts.extend((0..6).map(|index| {
        slab(
            &format!("step {index}"),
            at(500 + index * 30, 850, 0),
            at(1_000, 1_000, (index + 1) * 25),
        )
    }));
    parts
}

const HASH_AFTER_20_000_TICKS: u64 = 14_965_868_615_136_939_483;

#[test]
fn random_walking_never_leaves_the_room_and_is_the_same_each_time() {
    let ticks = if cfg!(debug_assertions) {
        20_000
    } else {
        1_000_000
    };
    let run = |ticks: u32| {
        let mut rng = Rng::from_seed(24);
        let mut walker = Walker::new(standing_on(&full_room()), at(300, 300, 0));
        let mut input = REST;
        for tick in 0..ticks {
            if rng.below(20) == 0 {
                input = CharacterInput {
                    forward: rng.below(3) as i8 - 1,
                    right: rng.below(3) as i8 - 1,
                    lean: None,
                    yaw: cm(rng.below(360) as i32),
                    pitch: Fx::ZERO,
                    running: rng.below(2) == 0,
                    crouching: rng.below(3) == 0,
                    jumping: rng.below(3) == 0,
                };
            }
            walker.step(input);
            let [x, y, z] = walker.place();
            let inside = |at: f64| (34.0..=966.0).contains(&at);
            let head = z + walker.tuning.height(walker.movement.size).to_f64();
            assert!(
                inside(x) && inside(y) && z > -31.0 && head < 401.0,
                "tick {tick}: {x} {y} {z} {input:?} {:?}",
                walker.movement
            );
        }
        walker.hash()
    };
    run(ticks);
    assert_eq!(run(20_000), HASH_AFTER_20_000_TICKS);
}

#[test]
fn a_body_it_is_told_to_ignore_does_not_stop_it() {
    let mut world = standing_on(&[ground()]);
    let cube = BodySetup::fixed(vec![Placed::from(block(50, 50, 50))]);
    put(&mut world, 9, cube, at(300, 0, 50));
    let mut walker = Walker::new(world, at(0, 0, 0));
    let ignore = [entity(9)];
    let params = QueryParams {
        ignore: &ignore,
        ..QueryParams::on(Channel::Characters)
    };
    for _ in 0..150 {
        let Walker {
            world,
            tuning,
            movement,
            feet,
        } = &mut walker;
        movement.step(world, tuning, feet, &EAST, &params);
    }
    let [x, _, z] = walker.place();
    assert!(x > 500.0 && z.abs() < 0.05, "{x} {z}");
}

#[test]
fn the_hash_moves_with_every_value_that_is_kept() {
    let mut walker = Walker::new(standing_on(&[ground()]), at(0, 0, 0));
    walker.go(EAST, 5);
    let hash = |movement: &CharacterMovement| {
        let mut hasher = StateHasher::new();
        movement.hash_into(&mut hasher);
        hasher.finish()
    };
    let still = hash(&walker.movement);
    let one = Fx::from_raw(1);
    type Change = fn(&mut CharacterMovement, Fx);
    let changes: [Change; 13] = [
        |movement, one| movement.velocity.x += one,
        |movement, one| movement.velocity.y += one,
        |movement, one| movement.velocity.z += one,
        |movement, _| movement.size = Size::Crouching,
        |movement, _| movement.floor = None,
        |movement, one| movement.floor.as_mut().unwrap().height += one,
        |movement, one| movement.floor.as_mut().unwrap().normal.z += one,
        |movement, _| movement.floor.as_mut().unwrap().part = None,
        |movement, one| movement.floor_height += one,
        |movement, one| movement.fall_speed += one,
        |movement, one| movement.eye_height += one,
        |movement, one| movement.eye_lag += one,
        |movement, _| movement.still_ticks += 1,
    ];
    for (index, change) in changes.into_iter().enumerate() {
        let mut changed = walker.movement;
        change(&mut changed, one);
        assert_ne!(hash(&changed), still, "change {index}");
    }
    let mut changed = walker.movement;
    changed.blocked_by = Some((Struck::Body(entity(3)), None));
    assert_ne!(hash(&changed), still);
}
