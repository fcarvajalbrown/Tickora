mod common;

use common::{at, block, cm, crate_of, entity, floor_tile};
use tickora_core::fx::Fx;
use tickora_core::hash::StateHasher;
use tickora_core::noise::Location;
use tickora_core::save::Parts;
use tickora_physics::{
    Body, BodySetup, CollisionLevel, Passerby, PhysicsWorld, Placed, Placement, Rope, RopeEnds,
    RopeTuning, Wheels,
};

const TUNING: RopeTuning = RopeTuning {
    radius: Fx::from_raw(Fx::ONE.raw() * 3 / 2),
    keeps_speed: Fx::from_raw(Fx::ONE.raw() / 100 * 99),
};

fn with_a_floor() -> PhysicsWorld {
    let mut world = PhysicsWorld::new();
    let built = CollisionLevel::build(&[floor_tile("floor", -1_000, -1_000, 2_000)]);
    world.set_level(Some(built.level)).unwrap();
    world
}

fn away(a: Location, b: Location) -> f64 {
    let way = [a.x - b.x, a.y - b.y, a.z - b.z].map(Fx::to_f64);
    way.iter().map(|part| part * part).sum::<f64>().sqrt()
}

fn hash(rope: &Rope) -> u64 {
    let mut hasher = StateHasher::new();
    rope.hash_into(&mut hasher);
    hasher.finish()
}

fn swinging(ticks: u32) -> (Rope, Option<u32>, f64) {
    let world = with_a_floor();
    let top = at(0, 0, 300);
    let mut rope = Rope::between(top, at(120, 0, 140), cm(200), 20);
    let ends = RopeEnds {
        start: Some(top),
        ..RopeEnds::default()
    };
    let (mut slept, mut longest) = (None, 0.0_f64);
    for tick in 0..ticks {
        rope.step(&world, &TUNING, &ends, &[], &[]);
        let points: Vec<Location> = rope.points().collect();
        let long = points.windows(2).map(|two| away(two[0], two[1])).sum();
        longest = longest.max(long);
        if rope.is_asleep() && slept.is_none() {
            slept = Some(tick);
        }
    }
    (rope, slept, longest)
}

#[test]
fn a_hanging_rope_swings_keeps_its_length_comes_to_rest_and_sleeps() {
    let (rope, slept, longest) = swinging(3_000);
    let slept = slept.expect("it comes to rest");
    assert!(slept > 120, "{slept}");
    assert!(longest < 212.0, "{longest}");
    let end = rope.points().last().unwrap();
    assert!(away(end, at(0, 0, 100)) < 6.0, "{end:?}");
    assert_eq!(hash(&rope), hash(&swinging(3_000).0));
}

#[test]
fn a_sleeping_rope_wakes_when_somebody_walks_into_it_and_gives_way() {
    let (mut rope, _, _) = swinging(3_000);
    let world = with_a_floor();
    let ends = RopeEnds {
        start: Some(at(0, 0, 300)),
        ..RopeEnds::default()
    };
    let him = |x: i32| Passerby {
        feet: at(x, 0, 0),
        radius: cm(30),
        height: cm(190),
    };
    rope.step(&world, &TUNING, &ends, &[him(-60)], &[]);
    assert!(rope.is_asleep());
    for _ in 0..30 {
        rope.step(&world, &TUNING, &ends, &[him(-15)], &[]);
    }
    assert!(!rope.is_asleep());
    let end = rope.points().last().unwrap();
    assert!(end.x > cm(14), "{end:?}");
}

#[test]
fn a_cut_rope_falls_to_the_floor_and_lies_there() {
    let (mut rope, _, _) = swinging(600);
    let world = with_a_floor();
    let ends = RopeEnds {
        start: Some(at(0, 0, 300)),
        ..RopeEnds::default()
    };
    assert!(rope.cut(Fx::from_ratio(1, 2)));
    assert!(!rope.cut(Fx::from_ratio(1, 4)));
    for _ in 0..1_200 {
        rope.step(&world, &TUNING, &ends, &[], &[]);
    }
    let points: Vec<Location> = rope.points().collect();
    assert!(points[10].z > cm(195), "{:?}", points[10]);
    for point in &points[11..] {
        assert!(point.z > Fx::ONE && point.z < cm(5), "{point:?}");
    }
    assert!(rope.is_asleep());
}

fn hung_crate() -> PhysicsWorld {
    let mut world = with_a_floor();
    let place = Placement::at(at(150, 0, 170));
    world
        .spawn_body(entity(1), crate_of(15, 40), place)
        .unwrap();
    world
        .tie(entity(9), entity(1), at(0, 0, 300), at(0, 0, 15), cm(190))
        .unwrap();
    world
}

#[test]
fn a_crate_on_a_rope_swings_comes_to_rest_and_falls_when_it_is_untied() {
    let mut world = hung_crate();
    let mut farthest = cm(0);
    for _ in 0..3_600 {
        world.step();
        let tied = world.tied_at(entity(9)).unwrap();
        farthest = farthest.max(cm(0) - tied.x);
        assert!(away(tied, at(0, 0, 300)) < 193.0);
    }
    assert!(farthest > cm(60), "{farthest:?}");
    let body = world.body(entity(1)).unwrap();
    assert!(body.asleep);
    assert!(body.place.at.x.abs() < cm(5), "{body:?}");
    assert!(world.untie(entity(9)) && !world.untie(entity(9)));
    for _ in 0..240 {
        world.step();
    }
    assert!(world.body(entity(1)).unwrap().place.at.z < cm(16));
}

#[test]
fn a_saved_rope_goes_on_as_if_nothing_had_been_saved() {
    let mut world = hung_crate();
    for _ in 0..50 {
        world.step();
    }
    let mut parts = Parts::default();
    world.save(&mut parts).unwrap();
    let mut other = with_a_floor();
    other.load(&mut parts).unwrap();
    assert_eq!(other.state_hash(), world.state_hash());
    for _ in 0..100 {
        world.step();
        other.step();
    }
    assert_eq!(other.state_hash(), world.state_hash());
    assert!(other.remove_body(entity(1)));
    assert_eq!(other.tied_at(entity(9)), None);
}

fn rolled(velocity: Location) -> (Location, Body) {
    let mut world = with_a_floor();
    let deck = Placed {
        shape: block(40, 25, 5),
        place: Placement::at(at(0, 0, 21)),
    };
    let wheels = Wheels {
        ahead: cm(30),
        aside: cm(20),
        radius: cm(8),
        rolls: Fx::from_ratio(2, 100),
        grips: Fx::from_ratio(7, 10),
    };
    let setup = BodySetup::loose(vec![deck], cm(60));
    let place = Placement::at(at(0, 0, 0));
    world
        .spawn_on_wheels(entity(1), setup, place, &wheels)
        .unwrap();
    let mut soon = Location::default();
    for tick in 0..900 {
        if tick == 30 {
            let still = Location::default();
            world.set_speeds(entity(1), velocity, still).unwrap();
        }
        world.roll(entity(1), &wheels);
        world.step();
        if tick == 60 {
            soon = world.body(entity(1)).unwrap().velocity;
        }
    }
    let body = world.body(entity(1)).unwrap();
    assert!(body.asleep, "{body:?}");
    (soon, body)
}

#[test]
fn wheels_roll_ahead_more_easily_than_sideways() {
    let (speed, straight) = rolled(at(150, 0, 0));
    assert!(speed.x > cm(130), "{speed:?}");
    assert!(straight.place.at.x > cm(300), "{straight:?}");
    assert!(straight.place.at.y.abs() < cm(5), "{straight:?}");
    let (speed, shoved) = rolled(at(0, 150, 0));
    assert!(speed.y < cm(90), "{speed:?}");
    let nose = shoved.place.turn.axes().forward;
    assert!(nose.y > Fx::from_ratio(8, 10), "{nose:?}");
}
