use std::path::{Path, PathBuf};

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_project::Conversion;

const OLD_ONES: [&str; 2] = ["first", "last"];
const SEEDS_TRIED: u64 = 20;
const ENDS_AT: u64 = 1_200;
const WAY_OUT: [(u64, Keys); 16] = [
    (60, Keys::Turn(3_000)),
    (160, Keys::Stand),
    (161, Keys::Turn(-9_000)),
    (361, Keys::Stand),
    (362, Keys::Turn(9_000)),
    (512, Keys::Stand),
    (513, Keys::Turn(9_000)),
    (563, Keys::Stand),
    (564, Keys::Turn(-9_000)),
    (732, Keys::Stand),
    (745, Keys::Use),
    (791, Keys::Walk),
    (923, Keys::Stand),
    (942, Keys::Turn(9_000)),
    (1_092, Keys::Stand),
    (1_093, Keys::Use),
];

#[derive(Clone, Copy)]
enum Keys {
    Turn(i32),
    Walk,
    Stand,
    Use,
}

struct Project(PathBuf);

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_all(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

impl Project {
    fn new(old: &str) -> Project {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("old-project-{old}"));
        let _ = std::fs::remove_dir_all(&root);
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let old = here
            .join("../../crates/tickora-project/tests/old")
            .join(old);
        copy_all(&old, &root);
        copy_all(&here.join("assets"), &root.join("assets"));
        Project(root)
    }

    fn cellar(&self, seed: u64) -> Result<Cellar, String> {
        let place = Place {
            project: Some(&self.0),
            start: None,
        };
        Cellar::at(seed, place)
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn keys() -> InputLog<Command> {
    let goes = |forward| Command::Move { forward, right: 0 };
    let mut log = InputLog::new();
    for (at, keys) in WAY_OUT {
        match keys {
            Keys::Turn(yaw) => {
                log.push(at, Command::Look { yaw, pitch: 0 });
                log.push(at, goes(1));
            }
            Keys::Walk => log.push(at, goes(1)),
            Keys::Stand => log.push(at, goes(0)),
            Keys::Use => log.push(at, Command::Use),
        }
    }
    log
}

#[test]
fn an_old_game_of_letters_opens_after_the_conversion_and_is_won_by_the_way_it_always_had() {
    let log = keys();
    for old in OLD_ONES {
        let project = Project::new(old);
        assert!(project.cellar(1).is_err(), "{old} opens as it is");
        Conversion::look(&project.0).unwrap().convert().unwrap();
        let mut ends = Vec::new();
        for seed in 1..=SEEDS_TRIED {
            let cellar = project.cellar(seed);
            let cellar = cellar.unwrap_or_else(|error| panic!("{error}"));
            let mut runner = Runner::new(cellar, seed);
            runner.run(&log, ENDS_AT);
            ends.push(runner.sim().outcome());
            if ends.contains(&Outcome::Escaped) {
                break;
            }
        }
        assert!(ends.contains(&Outcome::Escaped), "{old}: {ends:?}");
    }
}
