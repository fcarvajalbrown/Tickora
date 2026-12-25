use std::path::PathBuf;
use std::process::Command as Process;

use tickora_core::input::InputLog;
use tickora_core::rng::Rng;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_mine::{Command, Mine, Start};

const SEEDS: u64 = 40;
const LONGEST: u32 = 6_000;
const TICKS_AFTER: u64 = 600;
const CHILD: &str = "TICKORA_MINE_SAVE_CHILD";

fn start(seed: u64) -> Start {
    if seed.is_multiple_of(2) {
        Start::Surface
    } else {
        Start::Underground
    }
}

fn pressed(seed: u64, tick: u64) -> Option<Command> {
    let mut rng = Rng::new(seed.wrapping_mul(7_919) ^ tick, 21);
    if !rng.chance(1, 25) {
        return None;
    }
    Some(match rng.below(12) {
        0..=3 => Command::Move {
            forward: 1,
            right: rng.below(3) as i8 - 1,
        },
        4..=6 => Command::Look {
            yaw: rng.below(18_000) as i32 - 9_000,
            pitch: 0,
        },
        7 => Command::Run(rng.chance(1, 2)),
        8 => Command::Wind(rng.chance(1, 2)),
        9 => Command::Lamp,
        _ => Command::Use,
    })
}

struct Play {
    seed: u64,
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Play {
    fn new(seed: u64) -> Play {
        let ticks = u64::from(Rng::new(seed, 4).below(LONGEST));
        let mut play = Play {
            seed,
            runner: Runner::new(Mine::starting(seed, start(seed)), seed),
            log: InputLog::new(),
        };
        play.go_on(ticks);
        play
    }

    fn loaded(bytes: &[u8]) -> Play {
        let save = Save::from_bytes(bytes).unwrap();
        let start = Start::from_name(save.start.as_deref().unwrap()).unwrap();
        let mine = Mine::starting(save.seed, start);
        let (runner, log) = Runner::load(mine, &save).unwrap();
        assert_eq!(runner.state_hash(), save.state_hash, "seed {}", save.seed);
        Play {
            seed: save.seed,
            runner,
            log,
        }
    }

    fn saved(&self) -> Vec<u8> {
        let origin = Origin {
            game: "mine",
            start: Some(start(self.seed).name()),
            seed: self.seed,
        };
        let save = self.runner.save(origin, &self.log).unwrap();
        save.to_bytes().unwrap()
    }

    fn go_on(&mut self, ticks: u64) {
        for _ in 0..ticks {
            if let Some(command) = pressed(self.seed, self.runner.tick()) {
                self.log.push(self.runner.tick(), command);
            }
            self.runner.step(&self.log);
        }
    }

    fn end(mut self) -> String {
        self.go_on(TICKS_AFTER);
        format!(
            "{} {:?} {:016x} {:?}\n",
            self.seed,
            self.runner.replay_hash(),
            self.runner.state_hash(),
            self.runner.sim().outcome()
        )
    }
}

#[test]
fn a_mine_saved_at_any_tick_goes_on_the_same_in_a_fresh_process() {
    if std::env::var_os(CHILD).is_some() {
        return;
    }
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("mine_saves");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut wanted = String::new();
    for seed in 0..SEEDS {
        let play = Play::new(seed);
        std::fs::write(folder.join(format!("{seed}.tksave")), play.saved()).unwrap();
        wanted += &play.end();
    }
    let child = Process::new(std::env::current_exe().unwrap())
        .args(["--exact", "the_other_process_goes_on"])
        .env(CHILD, &folder)
        .output()
        .unwrap();
    assert!(child.status.success(), "{child:?}");
    let found = std::fs::read_to_string(folder.join("ends.txt")).unwrap();
    assert_eq!(found, wanted);
}

#[test]
fn the_other_process_goes_on() {
    let Some(folder) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let ends: String = (0..SEEDS)
        .map(|seed| std::fs::read(folder.join(format!("{seed}.tksave"))).unwrap())
        .map(|bytes| Play::loaded(&bytes).end())
        .collect();
    std::fs::write(folder.join("ends.txt"), ends).unwrap();
}
