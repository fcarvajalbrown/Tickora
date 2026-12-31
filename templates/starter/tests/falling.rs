use std::sync::Arc;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::Plan;
use tickora_audio::component::audio_rng;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_physics::CharacterMovement;

const SEED: u64 = 1;
const TICKS_OF_A_FALL: u32 = 900;
const TICKS_OF_THE_WALK: u64 = 60;
const LEDGE_AT: [i32; 2] = [1_100, 300];
const STRIP_ACROSS_CM: [i32; 2] = [1_000, 1_200];
const STRIP_LENGTH_CM: std::ops::Range<i32> = 300..4_100;
const PIECE_CM: usize = 200;

struct Fall {
    lowest: i64,
    fastest: i64,
    feet: Location,
}

fn floor(id: &str, [x, y, z]: [i32; 3]) -> String {
    format!(
        r#"{{"id": "mesh-{id}", "kind": "mesh", "at": [{x}, {y}, {z}], "set": {{"mesh": "meshes/floor.glb"}}}}"#
    )
}

fn start(z: i32) -> String {
    let [x, y] = LEDGE_AT;
    format!(r#"{{"id": "start-a", "kind": "start", "at": [{x}, {y}, {z}], "turn": [0, 90, 0]}}"#)
}

fn ledge(z: i32) -> Vec<String> {
    let [x, y] = LEDGE_AT;
    vec![start(z), floor("ledge", [x, y, z])]
}

fn shaft(depth: i32) -> Vec<String> {
    let mut objects = ledge(depth);
    for y in STRIP_LENGTH_CM.step_by(PIECE_CM) {
        for x in STRIP_ACROSS_CM {
            objects.push(floor(&format!("bottom{x}x{y}"), [x, y, 0]));
        }
    }
    objects
}

fn walk_off_the_ledge(objects: &[String]) -> Fall {
    let objects = objects.join(",");
    let text =
        format!(r#"{{"format": "tickora-level 0", "name": "Shaft", "objects": [{objects}]}}"#);
    let plan = Plan::read(text.as_bytes()).unwrap();
    let cellar = Cellar::new(Arc::new(plan), audio_rng(SEED));
    let mut runner = Runner::new(cellar, SEED);
    let mut log = InputLog::new();
    log.push(
        1,
        Command::Move {
            forward: 1,
            right: 0,
        },
    );
    log.push(
        TICKS_OF_THE_WALK,
        Command::Move {
            forward: 0,
            right: 0,
        },
    );
    let mut lowest = i64::MAX;
    let mut fastest = 0;
    for _ in 0..TICKS_OF_A_FALL {
        runner.step(&log);
        let feet: &Location = runner.sim().player();
        lowest = lowest.min(feet.z.floor_to_int());
        let movement: &CharacterMovement = runner.sim().player();
        fastest = fastest.max(movement.fall_speed.floor_to_int());
    }
    let feet: Location = *runner.sim().player();
    Fall {
        lowest,
        fastest,
        feet,
    }
}

fn ends_at_the_bottom_of_a_shaft(depth: i32) {
    let fall = walk_off_the_ledge(&shaft(depth));
    let height = fall.feet.z.floor_to_int();
    assert!(
        (-1..=1).contains(&height),
        "he fell to {} and stands at {:?}",
        fall.lowest,
        fall.feet
    );
    assert!(
        fall.lowest >= -35,
        "he went through the floor to {}",
        fall.lowest
    );
    assert!(fall.fastest >= 2_999, "he fell at {}", fall.fastest);
}

#[test]
fn who_falls_down_a_shaft_of_sixty_metres_lands_at_its_bottom_at_full_speed() {
    ends_at_the_bottom_of_a_shaft(6_000);
}

#[test]
fn who_falls_down_a_shaft_of_two_hundred_metres_lands_at_its_bottom_at_full_speed() {
    ends_at_the_bottom_of_a_shaft(20_000);
}

#[test]
fn who_falls_out_of_the_world_is_put_back_at_the_start_soon_below_it() {
    let fall = walk_off_the_ledge(&ledge(0));
    assert!(
        (-1_200..-900).contains(&fall.lowest),
        "he fell to {}",
        fall.lowest
    );
    let [x, y] = LEDGE_AT.map(i64::from);
    let feet = [fall.feet.x, fall.feet.y, fall.feet.z].map(|part| part.floor_to_int());
    assert!(
        (feet[0] - x).abs() <= 1 && (feet[1] - y).abs() <= 1 && feet[2].abs() <= 1,
        "he stands at {feet:?}"
    );
}

#[test]
fn a_lift_far_below_every_floor_still_catches_who_falls_onto_it() {
    let lift = r#"{"id": "lift-a", "kind": "lift", "at": [1100, 1400, -6000],
        "set": {"model": "meshes/lift_platform.glb", "moves": [0, 0, 100], "size": [400, 2400, 10]}}"#;
    let mut objects = ledge(0);
    objects.push(lift.to_string());
    let fall = walk_off_the_ledge(&objects);
    let height = fall.feet.z.floor_to_int();
    assert!(
        (-6_005..=-5_980).contains(&height),
        "he fell to {} and stands at {:?}",
        fall.lowest,
        fall.feet
    );
}

#[test]
fn where_nothing_is_solid_he_stays_at_the_start() {
    let fall = walk_off_the_ledge(&[start(0)]);
    assert!(fall.lowest >= -35, "he fell to {}", fall.lowest);
}
