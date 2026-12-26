mod common;

use common::*;
use tickora_core::fx::Fx;
use tickora_core::noise::Location;
use tickora_core::save::Parts;
use tickora_physics::{
    BodySetup, Eye, GrabTuning, Hang, Hold, Joint, PhysicsWorld, Placed, Placement, Rotation,
    Shape, Steps, Way,
};

const FEET: (i32, i32) = (-100, 0);

fn eye(pitch: i32, yaw: i32) -> Eye {
    Eye {
        at: at(FEET.0, FEET.1, 165),
        pitch: cm(pitch),
        yaw: cm(yaw),
    }
}

fn take(world: &mut PhysicsWorld, index: u32) -> Hold {
    let focus = world.body(entity(index)).unwrap().place.at;
    let feet = at(FEET.0, FEET.1, 0);
    let tuning = GrabTuning::default();
    let hold = world.take_hold(entity(index), focus, &eye(-45, 0), feet, &tuning);
    hold.unwrap()
}

fn carry(world: &mut PhysicsWorld, hold: &mut Hold, eye: Eye, ticks: u32) -> bool {
    (0..ticks).all(|_| {
        let is_held = world.carry(hold, &eye, &GrabTuning::default());
        world.step();
        is_held
    })
}

fn far(a: Location, b: Location) -> f64 {
    let parts = [a.x - b.x, a.y - b.y, a.z - b.z].map(Fx::to_f64);
    parts.iter().map(|part| part * part).sum::<f64>().sqrt()
}

#[test]
fn a_held_crate_follows_the_view_turns_with_it_and_falls_when_let_go() {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(15, 8), at(0, 0, 16));
    steps(&mut world, 60);
    let mut hold = take(&mut world, 1);
    assert_eq!(hold.way, Way::Lift);
    assert!(carry(&mut world, &mut hold, eye(0, 90), 120));
    let body = world.body(entity(1)).unwrap();
    assert!(body.place.at.y > cm(80), "{body:?}");
    assert!((body.place.at.z - cm(165)).abs() < cm(3), "{body:?}");
    let [_, yaw, _] = body.place.turn.to_degrees();
    assert!((yaw.abs() - cm(90)).abs() < cm(4), "{yaw:?}");
    assert!(far(body.velocity, at(0, 0, 0)) < 3.0);
    let before = body.place.turn;
    hold.turn_by(cm(40), Fx::ZERO);
    assert!(carry(&mut world, &mut hold, eye(0, 90), 90));
    assert_ne!(world.body(entity(1)).unwrap().place.turn, before);
    assert!(carry(&mut world, &mut hold, eye(0, 90), 400));
    world.let_go(&hold, &GrabTuning::default());
    steps(&mut world, 180);
    assert!(height(&world, 1) < 25.0);
}

#[test]
fn a_wall_stops_a_held_crate_and_going_away_from_it_drops_it() {
    let mut world = on_floor();
    let wall = BodySetup::fixed(vec![Placed::from(block(200, 5, 200))]);
    put(&mut world, 9, wall, at(0, 60, 200));
    put(&mut world, 1, crate_of(15, 8), at(0, 0, 16));
    steps(&mut world, 30);
    let mut hold = take(&mut world, 1);
    assert!(carry(&mut world, &mut hold, eye(0, 90), 120));
    let body = world.body(entity(1)).unwrap();
    assert!(body.place.at.y < cm(42), "{body:?}");
    let away = Eye {
        at: at(-100, 400, 165),
        ..eye(0, 90)
    };
    assert!(!carry(&mut world, &mut hold, away, 5));
}

#[test]
fn a_light_thing_flies_farther_than_a_heavy_one() {
    let flown = [2, 20].map(|mass| {
        let mut world = on_floor();
        put(&mut world, 1, crate_of(10, mass), at(0, 0, 11));
        let mut hold = take(&mut world, 1);
        carry(&mut world, &mut hold, eye(0, 0), 60);
        let gaze = Location::new(Fx::ONE, Fx::ZERO, Fx::ZERO);
        world.throw(&hold, gaze, &GrabTuning::default());
        steps(&mut world, 20);
        world.body(entity(1)).unwrap().place.at.x
    });
    assert!(flown[0] > flown[1] + cm(100), "{flown:?}");
}

#[test]
fn what_is_too_heavy_is_dragged_and_never_leaves_the_floor() {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(30, 60), at(0, 0, 30));
    steps(&mut world, 30);
    let hold = take(&mut world, 1);
    assert_eq!(hold.way, Way::Drag);
    let mut feet = at(FEET.0, FEET.1, 0);
    for _ in 0..120 {
        let wanted = at(-240, 0, 0);
        let steps = Steps { feet, wanted };
        assert!(world.drag(&hold, &steps, &GrabTuning::default()));
        world.step();
        feet.x -= world.dragged_at(&hold, wanted) / cm(60);
    }
    let body = world.body(entity(1)).unwrap();
    assert!(body.place.at.x < cm(-60), "{body:?}");
    assert!((body.place.at.z - cm(30)).abs() < cm(2), "{body:?}");
}

fn door(world: &mut PhysicsWorld, joint: Joint) {
    let half = Location::new(cm(3), cm(40), cm(100));
    let leaf = Placed {
        shape: Shape::Box { half },
        place: Placement::at(at(0, 40, 100)),
    };
    let hang = Hang {
        joint,
        at: at(0, 0, 0),
        along: match joint {
            Joint::Hinge => at(0, 0, 1),
            Joint::Slide => at(1, 0, 0),
        },
        opens_to: cm(90),
        starts_at: Fx::ZERO,
    };
    let place = Placement {
        at: at(50, 0, 5),
        turn: Rotation::from_degrees(Fx::ZERO, cm(30), Fx::ZERO),
    };
    let setup = BodySetup::loose(vec![leaf], cm(20));
    world.spawn_hung(entity(5), setup, place, &hang).unwrap();
}

#[test]
fn a_door_and_a_drawer_stop_at_both_ends_and_stay_where_they_are_left() {
    for joint in [Joint::Hinge, Joint::Slide] {
        let mut world = on_floor();
        door(&mut world, joint);
        let mut run = |speed: i32, gain: i32, ticks: u32| {
            world.drive(entity(5), cm(speed), cm(gain));
            steps(&mut world, ticks);
            world.hung_at(entity(5)).unwrap().to_f64()
        };
        let half = run(60, 1_700, 45);
        assert!((half - 45.0).abs() < 4.0, "{joint:?} {half}");
        let rests = run(0, 1_700, 60);
        assert!((rests - half).abs() < 4.0, "{joint:?} {rests}");
        let open = run(120, 1_700, 60);
        assert!((open - 90.0).abs() < 1.5, "{joint:?} {open}");
        let shut = run(-120, 1_700, 90);
        assert!(shut.abs() < 1.5, "{joint:?} {shut}");
    }
}

#[test]
fn a_heavy_crate_holds_a_door_that_a_weak_hand_pushes() {
    let mut world = on_floor();
    door(&mut world, Joint::Hinge);
    put(&mut world, 1, crate_of(30, 200), at(0, 60, 31));
    world.drive(entity(5), cm(60), cm(300));
    steps(&mut world, 240);
    let open = world.hung_at(entity(5)).unwrap();
    assert!(open < cm(70), "{open:?}");
}

#[test]
fn a_hung_thing_and_a_held_one_saved_and_loaded_go_on_with_the_same_hash() {
    let make = || {
        let mut world = on_floor();
        door(&mut world, Joint::Hinge);
        put(&mut world, 1, crate_of(15, 8), at(0, 0, 16));
        world
    };
    let mut world = make();
    let mut hold = take(&mut world, 1);
    world.drive(entity(5), cm(60), cm(600));
    carry(&mut world, &mut hold, eye(0, 40), 25);
    let mut parts = Parts::default();
    world.save(&mut parts).unwrap();
    let mut loaded = make();
    loaded.load(&mut parts).unwrap();
    parts.finish().unwrap();
    let mut again = hold;
    for tick in 0..300 {
        assert_eq!(world.state_hash(), loaded.state_hash(), "tick {tick}");
        carry(&mut world, &mut hold, eye(10, 60), 1);
        carry(&mut loaded, &mut again, eye(10, 60), 1);
    }
    assert!(world.remove_body(entity(5)));
    assert_eq!(world.hung_at(entity(5)), None);
}

#[test]
fn an_impact_tells_how_fast_what_it_was_and_where() {
    let mut world = on_floor();
    put(&mut world, 1, crate_of(10, 3), at(0, 0, 210));
    world.listen_to(entity(1)).unwrap();
    let mut hits = Vec::new();
    for _ in 0..60 {
        world.step();
        hits.extend(world.impacts());
    }
    let first = &hits[0];
    assert!((first.speed.to_f64() - 626.0).abs() < 25.0, "{first:?}");
    assert!(first.at.z.abs() < cm(3), "{first:?}");
    let mut gently = on_floor();
    put(&mut gently, 1, crate_of(10, 3), at(0, 0, 13));
    gently.listen_to(entity(1)).unwrap();
    for _ in 0..60 {
        gently.step();
        assert_eq!(gently.impacts(), []);
    }
}

#[test]
fn degrees_come_back_as_they_went_in() {
    for (pitch, yaw, roll) in [(0, 0, 0), (30, 100, -20), (-70, -170, 45), (90, 40, 0)] {
        let turn = Rotation::from_degrees(cm(pitch), cm(yaw), cm(roll));
        let told = turn.to_degrees();
        let again = Rotation::from_degrees(told[0], told[1], told[2]);
        let (a, b) = (turn.axes(), again.axes());
        for (a, b) in [(a.forward, b.forward), (a.right, b.right), (a.up, b.up)] {
            assert!(far(a, b) < 0.01, "{pitch} {yaw} {roll}: {told:?}");
        }
    }
}
