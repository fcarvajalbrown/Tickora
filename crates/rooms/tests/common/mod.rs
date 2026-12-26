#![allow(dead_code)]

use rooms::command::Command;
use rooms::rooms::Rooms;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mcp::game::to_json;
use tickora_physics::CharacterMovement;

pub struct Walk {
    pub runner: Runner<Rooms>,
    pub log: InputLog<Command>,
    pub yaw: i32,
}

impl Walk {
    pub fn new(start: &str) -> Walk {
        let sim = Rooms::open(1, Some(start)).unwrap();
        Walk {
            yaw: sim.player::<rooms::view::Player>().yaw,
            runner: Runner::new(sim, 1),
            log: InputLog::new(),
        }
    }

    pub fn say(&mut self, command: Command) {
        println!(
            "    {{\"at\": {}, \"inputs\": [{}]}},",
            self.runner.tick(),
            to_json(&command)
        );
        self.log.push(self.runner.tick(), command);
    }

    pub fn place(&self) -> [f64; 3] {
        let feet: &Location = self.runner.sim().player();
        [feet.x, feet.y, feet.z].map(|part| part.to_f64())
    }

    pub fn movement(&self) -> CharacterMovement {
        *self.runner.sim().player()
    }

    pub fn rest(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    pub fn face(&mut self, yaw: i32, pitch: i32) {
        let turn = (yaw - self.yaw + 18_000).rem_euclid(36_000) - 18_000;
        self.yaw += turn;
        self.say(Command::Look { yaw: turn, pitch });
    }

    pub fn forward(&mut self, forward: i8) {
        self.say(Command::Move { forward, right: 0 });
    }

    pub fn walk_to(&mut self, x: f64, y: f64) {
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
