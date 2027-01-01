use std::collections::BTreeSet;
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_objects::RoundState;
use tickora_play::Mover;

const LEVEL: &str = "two_floors";
const UPSTAIRS: f64 = 300.0;
const ROUND: [&str; 4] = [
    "path_node-tf19",
    "path_node-tf20",
    "path_node-tf21",
    "path_node-tf22",
];
const INTO_THE_HALL: [[f64; 2]; 3] = [[150.0, 250.0], [520.0, 250.0], [900.0, 250.0]];
const ON_THE_LANDING: [f64; 3] = [1_500.0, 640.0, UPSTAIRS];

struct Walk {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

fn origin(seed: u64) -> Origin<'static> {
    Origin {
        game: "starter",
        start: Some(LEVEL),
        seed,
    }
}

fn walker(cellar: &Cellar) -> (Location, bool) {
    let creatures = cellar.things().objects();
    let mut creatures = creatures.creatures(cellar.what_there_is());
    let walker = creatures.next().unwrap();
    (walker.at, walker.is_hunting)
}

fn is_on(height: f64, at: Location) -> bool {
    (at.z.to_f64() - height).abs() < 40.0
}

impl Walk {
    fn new(seed: u64) -> Walk {
        let cellar = Cellar::at(seed, Place::named(LEVEL));
        let cellar = cellar.unwrap_or_else(|error| panic!("{error}"));
        Walk {
            runner: Runner::new(cellar, seed),
            log: InputLog::new(),
        }
    }

    fn feet(&self) -> Location {
        *self.runner.sim().player()
    }

    fn step(&mut self, forward: i8) {
        let walk = Command::Move { forward, right: 0 };
        self.log.push(self.runner.tick(), walk);
        self.runner.step(&self.log);
    }

    fn goes_to(&mut self, [x, y]: [f64; 2]) -> bool {
        for _ in 0..1_200 {
            if self.runner.sim().outcome() != Outcome::Playing {
                return false;
            }
            let feet = self.feet();
            let (x, y) = (x - feet.x.to_f64(), y - feet.y.to_f64());
            if x.hypot(y) < 15.0 {
                return true;
            }
            let yaw = (y.atan2(x).to_degrees() * 100.0) as i32;
            let yaw = yaw - self.runner.sim().player::<Mover>().yaw;
            let yaw = (yaw + 18_000).rem_euclid(36_000) - 18_000;
            let turn = Command::Look { yaw, pitch: 0 };
            self.log.push(self.runner.tick(), turn);
            self.step(1);
        }
        panic!("he is held up at {:?}", self.feet());
    }

    fn waits_until_it_is_at(&mut self, [x, y, z]: [f64; 3]) {
        let is_there =
            |at: Location| is_on(z, at) && (at.x.to_f64() - x).hypot(at.y.to_f64() - y) < 60.0;
        while !is_there(walker(self.runner.sim()).0) {
            self.step(0);
            assert!(self.runner.tick() < 9_000);
        }
        self.log.push(self.runner.tick(), Command::Run(true));
    }

    fn goes_along(&mut self, way: &[[f64; 2]]) -> bool {
        way.iter().all(|to| self.goes_to(*to))
    }
}

#[test]
fn it_walks_its_round_over_both_floors_over_the_bridge_and_under_it() {
    for seed in 1..=2 {
        let mut walk = Walk::new(seed);
        let (mut nodes, mut over, mut under) = (BTreeSet::new(), false, false);
        for _ in 0..9_000 {
            walk.step(0);
            let cellar = walk.runner.sim();
            let (at, is_hunting) = walker(cellar);
            assert!(!is_hunting, "seed {seed}: {at:?}");
            let (x, y) = (at.x.to_f64(), at.y.to_f64());
            let is_at_the_bridge = (720.0..1_380.0).contains(&x) && (570.0..710.0).contains(&y);
            over |= is_at_the_bridge && is_on(UPSTAIRS, at);
            under |= is_at_the_bridge && is_on(0.0, at);
            let rounds = cellar.what_there_is().query::<RoundState>();
            nodes.insert(rounds[0].1.goes_to.clone());
        }
        nodes.remove("");
        assert_eq!(nodes, ROUND.map(str::to_string).into());
        assert!(over && under, "seed {seed}: over {over}, under {under}");
    }
}

#[test]
fn it_comes_down_the_stairs_after_him() {
    for seed in 1..=3 {
        let mut walk = Walk::new(seed);
        walk.waits_until_it_is_at(ON_THE_LANDING);
        walk.goes_along(&INTO_THE_HALL);
        for _ in 0..1_200 {
            if walk.runner.sim().outcome() != Outcome::Playing {
                break;
            }
            walk.step(0);
        }
        assert_eq!(walk.runner.sim().outcome(), Outcome::Caught, "seed {seed}");
        let (feet, it) = (walk.feet(), walker(walk.runner.sim()).0);
        assert!(is_on(0.0, feet) && is_on(0.0, it), "{feet:?} {it:?}");
    }
}

#[test]
fn a_save_made_while_it_is_upstairs_goes_on_the_same() {
    let mut walk = Walk::new(1);
    while !is_on(UPSTAIRS, walker(walk.runner.sim()).0) {
        walk.step(0);
        assert!(walk.runner.tick() < 9_000);
    }
    let save = walk.runner.save(origin(1), &walk.log).unwrap();
    let save = Save::from_bytes(&save.to_bytes().unwrap()).unwrap();
    let fresh = Cellar::at(1, Place::named(LEVEL)).unwrap();
    let (mut loaded, _) = Runner::load(fresh, &save).unwrap();
    let nothing = InputLog::new();
    for _ in 0..1_200 {
        assert_eq!(loaded.state_hash(), walk.runner.state_hash());
        loaded.step(&nothing);
        walk.runner.step(&nothing);
    }
}

#[test]
fn the_scenario_of_the_two_floors_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/two_floors.json"])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{report}");
}
