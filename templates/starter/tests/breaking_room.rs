use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use tickora_app::Place;
use tickora_core::ecs::World;
use tickora_core::input::InputLog;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner, Sim};
use tickora_objects::{LampState, LooseState, Placed};
use tickora_physics::Body;
use tickora_play::Mover;

const LEVEL: &str = "breaking_room";
const SEED: u64 = 1;
const BOTTLE: &str = "loose_thing-br01";
const CRATE: &str = "loose_thing-br03";
const STONE: &str = "loose_thing-br05";
const HIGH_BOARD: &str = "loose_thing-br08";
const LAMP: &str = "point_light-wk49";
const WALL: [f64; 3] = [100.0, 400.0, 160.0];

struct Bot {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

fn fresh() -> Cellar {
    Cellar::at(SEED, Place::named(LEVEL)).unwrap_or_else(|error| panic!("{error}"))
}

fn count(world: &World) -> usize {
    world.query::<LooseState>().len()
}

fn is_lit(cellar: &Cellar) -> bool {
    let world = cellar.what_there_is();
    let placed = world.query::<Placed>().into_iter();
    let mut lamps = placed.filter(|(_, placed)| placed.id == LAMP);
    world.get::<LampState>(lamps.next().unwrap().0).unwrap().lit
}

fn is_broken(cellar: &Cellar, id: &str) -> bool {
    cellar.things().objects().is_broken(id)
}

impl Bot {
    fn new() -> Bot {
        let mut bot = Bot {
            runner: Runner::new(fresh(), SEED),
            log: InputLog::new(),
        };
        bot.wait(20);
        bot
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn says(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.wait(1);
    }

    fn looks_at(&mut self, [x, y, z]: [f64; 3]) {
        let eye = self.cellar().eye();
        let (dx, dy) = (x - eye.x.to_f64(), y - eye.y.to_f64());
        let mover: Mover = *self.cellar().player();
        let yaw = (dy.atan2(dx).to_degrees() * 100.0) as i32 - mover.yaw;
        let up = z - eye.z.to_f64();
        let pitch = (up.atan2(dx.hypot(dy)).to_degrees() * 100.0) as i32 - mover.pitch;
        let yaw = (yaw + 18_000).rem_euclid(36_000) - 18_000;
        self.says(Command::Look { yaw, pitch });
    }

    fn place(&self, id: &str) -> [f64; 3] {
        let world = self.cellar().what_there_is();
        let placed = world.query::<Placed>().into_iter();
        let mut placed = placed.filter(|(_, placed)| placed.id == id);
        let body: &Body = world.get(placed.next().unwrap().0).unwrap();
        let at = body.place.at;
        [at.x, at.y, at.z].map(|part| part.to_f64())
    }

    fn throws(&mut self, id: &str, at: [f64; 3]) {
        let [x, y, z] = self.place(id);
        self.looks_at([x, y, z + 5.0]);
        self.says(Command::Use);
        assert_eq!(self.cellar().holds(), Some(id));
        self.looks_at([x, y, 150.0]);
        self.wait(40);
        self.looks_at(at);
        self.wait(60);
        self.says(Command::Throw);
        self.wait(60);
    }

    fn save(&self) -> Save {
        let origin = Origin {
            game: "starter",
            start: Some(LEVEL),
            seed: SEED,
        };
        let bytes = self.runner.save(origin, &self.log).unwrap().to_bytes();
        Save::from_bytes(&bytes.unwrap()).unwrap()
    }
}

#[test]
fn a_thrown_bottle_breaks_is_heard_and_stays_broken_after_a_load() {
    let mut bot = Bot::new();
    assert!(is_lit(bot.cellar()));
    bot.throws(BOTTLE, WALL);
    assert!(is_broken(bot.cellar(), BOTTLE));
    assert!(!is_lit(bot.cellar()));
    assert_eq!(count(bot.cellar().what_there_is()), 7);
    let (mut loaded, _) = Runner::load(fresh(), &bot.save()).unwrap();
    for tick in 0..600 {
        let same = bot.runner.state_hash();
        assert_eq!(loaded.state_hash(), same, "{tick} ticks after the load");
        loaded.step(&bot.log);
        bot.wait(1);
    }
    assert!(is_broken(loaded.sim(), BOTTLE));
}

#[test]
fn what_broke_stays_broken_through_an_update_and_what_was_in_it_lies_there() {
    let mut bot = Bot::new();
    bot.throws(CRATE, [60.0, 330.0, 120.0]);
    assert!(is_broken(bot.cellar(), CRATE));
    let lies = bot.cellar().things().objects().dropped();
    assert_eq!(lies.len(), 1);
    assert_eq!(lies[0].item, "oil_flask");
    let parts = bot.cellar().progress().unwrap().unwrap();
    let mut told = Vec::new();
    let updated = fresh().with_progress(parts, &mut told).unwrap();
    assert_eq!(told, [""; 0]);
    assert!(is_broken(&updated, CRATE));
    assert_eq!(count(updated.what_there_is()), 7);
    let pieces = |cellar: &Cellar| {
        let drawn = cellar.things().objects().drawn(cellar.what_there_is());
        drawn.filter(|it| it.id.starts_with("piece:")).count()
    };
    assert!(pieces(&updated) > 0);
    assert_eq!(pieces(&updated), pieces(bot.cellar()));
    assert_eq!(updated.things().objects().dropped().len(), 1);
    let mut goes_on = Runner::new(updated, SEED);
    goes_on.run(&InputLog::new(), 120);
    assert!(is_broken(goes_on.sim(), CRATE));
}

#[test]
fn a_thrown_stone_breaks_a_board_across_the_doorway() {
    let mut bot = Bot::new();
    bot.throws(STONE, [290.0, 400.0, 128.0]);
    assert!(is_broken(bot.cellar(), HIGH_BOARD));
}

#[test]
fn the_scenario_of_the_breaking_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/breaking_room.json"])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{report}");
}
