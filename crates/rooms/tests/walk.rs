use std::path::Path;
use std::process::Command as Program;

use rooms::command::Command;
use rooms::rooms::Rooms;
use tickora_assets::Folder;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_mcp::game::to_json;
use tickora_physics::{CharacterMovement, Size};
use tickora_project::{Kinds, Level};

struct Walk {
    runner: Runner<Rooms>,
    log: InputLog<Command>,
    yaw: i32,
}

impl Walk {
    fn new() -> Walk {
        let sim = Rooms::start(1);
        Walk {
            yaw: sim.player::<rooms::view::Player>().yaw,
            runner: Runner::new(sim, 1),
            log: InputLog::new(),
        }
    }

    fn say(&mut self, command: Command) {
        println!(
            "    {{\"at\": {}, \"inputs\": [{}]}},",
            self.runner.tick(),
            to_json(&command)
        );
        self.log.push(self.runner.tick(), command);
    }

    fn place(&self) -> [f64; 3] {
        let feet: &Location = self.runner.sim().player();
        [feet.x, feet.y, feet.z].map(|part| part.to_f64())
    }

    fn movement(&self) -> CharacterMovement {
        *self.runner.sim().player()
    }

    fn rest(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn walk_to(&mut self, x: f64, y: f64) {
        let [from_x, from_y, _] = self.place();
        let wanted = (y - from_y).atan2(x - from_x).to_degrees() * 100.0;
        let turn = (wanted.round() as i32 - self.yaw + 18_000).rem_euclid(36_000) - 18_000;
        self.yaw += turn;
        self.say(Command::Look {
            yaw: turn,
            pitch: 0,
        });
        self.say(Command::Move {
            forward: 1,
            right: 0,
        });
        let far = (x - from_x).hypot(y - from_y);
        for _ in 0..900 {
            self.runner.step(&self.log);
            let [now_x, now_y, _] = self.place();
            if (now_x - from_x).hypot(now_y - from_y) >= far - 8.0 {
                break;
            }
        }
        self.say(Command::Move {
            forward: 0,
            right: 0,
        });
        self.rest(20);
        let [now_x, now_y, z] = self.place();
        eprintln!(
            "tick {} at {now_x:.1} {now_y:.1} {z:.1}",
            self.runner.tick()
        );
        assert!(
            (now_x - x).hypot(now_y - y) < 45.0,
            "stopped at {now_x:.1} {now_y:.1} {z:.1} on the way to {x} {y}: {:?}",
            self.movement()
        );
    }
}

#[test]
fn the_round_goes_up_the_stair_down_the_drop_and_back_through_the_passage() {
    let mut walk = Walk::new();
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
    let mut walk = Walk::new();
    walk.walk_to(440.0, 330.0);
    walk.walk_to(330.0, 480.0);
    walk.walk_to(660.0, 490.0);
    assert!((walk.place()[2] - 150.0).abs() < 0.2);
}

#[test]
fn the_placed_crate_stops_the_player() {
    let mut walk = Walk::new();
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
fn the_collision_file_belongs_to_the_level() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let level = std::fs::read(root.join("levels/rooms.level.json")).unwrap();
    let kinds = Kinds::engine();
    let level = Level::read(&kinds, &level).unwrap();
    let assets = Folder::open(root.join("assets")).unwrap();
    let built = tickora_collision::build(&level, &kinds, &assets);
    assert!(built.faults.is_empty() && built.warnings.is_empty());
    let kept = std::fs::read(root.join("levels/rooms.tkc")).unwrap();
    let kept = tickora_collision::SolidFile::from_bytes(&kept).unwrap();
    let renew = "run cargo run --release -p tickora-collision -- crates/rooms";
    assert!(built.level.to_bytes() == kept.level.to_bytes(), "{renew}");
    assert_eq!(
        kept.stamp,
        tickora_collision::stamp(&level, &kinds, &assets),
        "{renew}"
    );
}

#[test]
fn the_scenarios_pass() {
    let run = Program::new(env!("CARGO_BIN_EXE_rooms-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/round.json"])
        .output()
        .unwrap();
    let said = [run.stdout, run.stderr].map(|text| String::from_utf8_lossy(&text).into_owned());
    assert!(run.status.success(), "{}", said.concat());
}
