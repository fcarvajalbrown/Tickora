mod common;

use common::Walk;
use rooms::climbs;
use rooms::command::Command;
use rooms::rooms::Rooms;
use tickora_core::sim::{Origin, Runner};
use tickora_physics::Climbing;

const NORTH: i32 = 9_000;
const DOWN: i32 = -3_000;

fn climbing(walk: &Walk) -> bool {
    walk.runner.sim().player::<Climbing>().0.is_some()
}

fn body_at(walk: &Walk, index: usize) -> [f64; 3] {
    let rooms = walk.runner.sim();
    let (thing, _) = rooms.climbs().unwrap().drawn[index];
    let at = rooms.physics().body(thing).unwrap().place.at;
    [at.x, at.y, at.z].map(|part| part.to_f64())
}

fn up_the_ladder(walk: &mut Walk) {
    walk.walk_to(500.0, 150.0);
    walk.walk_to(540.0, 225.0);
    walk.face(0, DOWN);
    walk.say(Command::Use);
    walk.rest(35);
    assert!(climbing(walk));
    walk.forward(1);
    walk.rest(150);
    walk.forward(0);
    walk.rest(20);
    assert!(!climbing(walk));
    let [x, _, z] = walk.place();
    assert!(x > 615.0 && (z - 150.0).abs() < 0.2, "{x} {z}");
}

fn down_on_the_lift(walk: &mut Walk) {
    let [x, y, _] = walk.place();
    walk.walk_to(x + 60.0, y + 60.0);
    walk.walk_to(690.0, 450.0);
    walk.face(NORTH, 0);
    walk.say(Command::Use);
    walk.rest(300);
    assert!((body_at(walk, 3)[2] - 90.0).abs() < 0.1);
    walk.walk_to(555.0, 450.0);
    walk.face(NORTH, 0);
    walk.say(Command::Use);
    walk.rest(300);
    let z = walk.place()[2];
    assert!((z - 10.0).abs() < 0.2, "{z}");
}

#[test]
fn the_ladder_the_lift_and_the_crates_can_be_used_in_one_walk() {
    let mut walk = Walk::new(climbs::NAME);
    up_the_ladder(&mut walk);
    down_on_the_lift(&mut walk);
    walk.walk_to(470.0, 400.0);
    walk.walk_to(330.0, 370.0);
    let before = body_at(&walk, 2)[0];
    walk.face(18_000, 0);
    walk.forward(1);
    walk.rest(60);
    walk.forward(0);
    walk.rest(60);
    let after = body_at(&walk, 2)[0];
    assert!(before - after > 20.0, "{before} {after}");
    println!("replay {}", walk.runner.replay_hash().hash);
    println!("state {}", walk.runner.state_hash());
    println!("ticks {}", walk.runner.tick());
}

#[test]
fn two_crates_are_climbed_one_after_the_other() {
    let mut walk = Walk::new(climbs::NAME);
    walk.walk_to(230.0, 250.0);
    walk.face(0, 0);
    walk.forward(1);
    for height in [40.0, 80.0] {
        walk.rest(60);
        walk.say(Command::Jump);
        walk.rest(35);
        let z = walk.place()[2];
        assert!((z - height).abs() < 1.0, "{z} on {height}");
    }
}

#[test]
fn a_marked_ledge_is_climbed_and_a_ladder_let_go() {
    let mut walk = Walk::new(climbs::NAME);
    walk.walk_to(500.0, 150.0);
    walk.walk_to(540.0, 330.0);
    walk.face(0, DOWN);
    walk.say(Command::Use);
    walk.rest(70);
    assert!(!climbing(&walk));
    let [x, y, z] = walk.place();
    assert!((x - 662.0).abs() < 1.0 && (y - 330.0).abs() < 1.0);
    assert!((z - 150.0).abs() < 0.2, "{z}");

    let mut walk = Walk::new(climbs::NAME);
    walk.walk_to(500.0, 150.0);
    walk.walk_to(540.0, 225.0);
    walk.face(0, DOWN);
    walk.say(Command::Use);
    walk.rest(35);
    walk.forward(1);
    walk.rest(40);
    assert!(walk.place()[2] > 60.0);
    walk.forward(0);
    walk.say(Command::Use);
    walk.rest(60);
    assert!(!climbing(&walk) && walk.place()[2].abs() < 0.2);
}

#[test]
fn a_game_saved_on_the_ladder_goes_on_the_same() {
    let mut walk = Walk::new(climbs::NAME);
    walk.walk_to(500.0, 150.0);
    walk.walk_to(540.0, 225.0);
    walk.face(0, DOWN);
    walk.say(Command::Use);
    walk.forward(1);
    walk.rest(50);
    assert!(climbing(&walk));
    let origin = Origin {
        game: "rooms",
        start: Some(climbs::NAME),
        seed: 1,
    };
    let save = walk.runner.save(origin, &walk.log).unwrap();
    let fresh = Rooms::open(1, Some(climbs::NAME)).unwrap();
    let (mut again, log) = Runner::load(fresh, &save).unwrap();
    for _ in 0..200 {
        again.step(&log);
        walk.runner.step(&walk.log);
    }
    assert_eq!(again.state_hash(), walk.runner.state_hash());
    assert!(!climbing(&walk));
}
