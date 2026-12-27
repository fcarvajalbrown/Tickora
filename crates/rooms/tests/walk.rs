mod common;

use std::path::Path;
use std::process::Command as Program;

use common::Walk;
use rooms::command::Command;
use rooms::level;
use tickora_assets::Folder;
use tickora_physics::Size;
use tickora_project::{Kinds, Level};

#[test]
fn the_round_goes_up_the_stair_down_the_drop_and_back_through_the_passage() {
    let mut walk = Walk::new(level::FIRST);
    walk.walk_to(430.0, 270.0);
    walk.walk_to(690.0, 270.0);
    assert!((walk.place()[2] - 150.0).abs() < 0.2);
    walk.walk_to(1_010.0, 210.0);
    walk.rest(30);
    assert!(walk.place()[2].abs() < 0.2);
    walk.walk_to(1_120.0, 30.0);
    walk.walk_to(1_060.0, -82.0);
    walk.say(Command::Crouch(true));
    walk.rest(20);
    walk.walk_to(890.0, -23.0);
    walk.say(Command::Crouch(false));
    walk.rest(30);
    assert_eq!(walk.movement().size, Size::Crouching);
    walk.walk_to(700.0, 43.0);
    assert_eq!(walk.movement().size, Size::Standing);
}

#[test]
fn the_ramp_leads_to_the_ledge() {
    let mut walk = Walk::new(level::FIRST);
    walk.walk_to(440.0, 330.0);
    walk.walk_to(330.0, 480.0);
    walk.walk_to(660.0, 490.0);
    assert!((walk.place()[2] - 150.0).abs() < 0.2);
}

#[test]
fn the_placed_crate_stops_the_player() {
    let mut walk = Walk::new(level::FIRST);
    walk.walk_to(260.0, 250.0);
    walk.say(Command::Look {
        yaw: 9_000 - walk.yaw,
        pitch: 0,
    });
    walk.say(Command::Move {
        forward: 1,
        right: 0,
    });
    walk.rest(20);
    walk.say(Command::Jump);
    walk.rest(130);
    let [x, y, z] = walk.place();
    let from_the_crate = (x - 260.0).hypot(y - 390.0);
    assert!(from_the_crate > 70.0 && z < 1.0, "{x} {y} {z}");
}

#[test]
fn the_collision_files_belong_to_the_levels() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let kinds = Kinds::engine();
    let assets = Folder::open(root.join("assets")).unwrap();
    for name in level::NAMES {
        let file = root.join("levels").join(format!("{name}.level.json"));
        let level = Level::read(&kinds, &std::fs::read(file).unwrap()).unwrap();
        let built = tickora_collision::build(&level, &kinds, &assets);
        assert!(built.faults.is_empty() && built.warnings.is_empty());
        let kept = std::fs::read(root.join("levels").join(format!("{name}.tkc"))).unwrap();
        let kept = tickora_collision::SolidFile::from_bytes(&kept).unwrap();
        let renew = "run cargo run --release -p tickora-collision -- crates/rooms";
        assert!(built.level.to_bytes() == kept.level.to_bytes(), "{renew}");
        assert_eq!(
            kept.stamp,
            tickora_collision::stamp(&level, &kinds, &assets),
            "{renew}"
        );
    }
}

#[test]
fn the_scenarios_pass() {
    let run = Program::new(env!("CARGO_BIN_EXE_rooms-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/round.json", "scenarios/climbs.json"])
        .output()
        .unwrap();
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}
