use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::home;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;

const LEVEL: &str = "table_room";
const TABLE: &str = "tables/shelf.csv";
const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};

struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Project {
        let root =
            std::env::temp_dir().join(format!("starter-table-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let project = Project(root);
        let level = format!("levels/{LEVEL}");
        for file in [
            "tickora.json",
            TABLE,
            &format!("{level}.level.json"),
            &format!("{level}.rhai"),
            &format!("{level}.tkc"),
        ] {
            let to = project.0.join(file);
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            fs::copy(home().join(file), to).unwrap();
        }
        project
    }

    fn place(&self) -> Place<'_> {
        Place {
            project: Some(&self.0),
            start: Some(LEVEL),
        }
    }

    fn write(&self, table: &str) {
        fs::write(self.0.join(TABLE), table).unwrap();
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn walked(mut runner: Runner<Cellar>) -> Runner<Cellar> {
    let mut log = InputLog::new();
    log.push(4, AHEAD);
    for _ in 0..600 {
        runner.step(&log);
    }
    runner
}

fn opened(place: Place) -> Runner<Cellar> {
    Runner::new(Cellar::at(1, place).unwrap(), 1)
}

fn mistakes(runner: &Runner<Cellar>) -> Vec<String> {
    let trace = runner.sim().things().objects().trace();
    let mistakes = trace.filter(|entry| entry.is_mistake);
    mistakes.map(|entry| entry.what.clone()).collect()
}

#[test]
fn the_scenario_of_the_table_room_passes() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(folder)
        .args(["scenario", "scenarios/table_room.json"])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{report}{errors}");
}

#[test]
fn a_script_reads_the_table_and_the_numbers_decide() {
    let project = Project::new("read");
    let first = walked(opened(project.place()));
    assert_eq!(mistakes(&first), Vec::<String>::new());
    assert_eq!(first.sim().outcome(), Outcome::Escaped);
    project.write("name,count,weight,wanted\nlantern,1,2.5,true\n");
    let other = walked(opened(project.place()));
    assert_eq!(other.sim().outcome(), Outcome::Playing);
}

#[test]
fn a_table_changed_while_the_game_runs_is_read_at_once() {
    let project = Project::new("live");
    project.write("name,count,weight,wanted\nlantern,1,2.5,true\n");
    let mut cellar = Cellar::at(1, project.place()).unwrap();
    fs::copy(home().join(TABLE), project.0.join(TABLE)).unwrap();
    cellar.change(project.place()).unwrap();
    let runner = walked(Runner::new(cellar, 1));
    assert_eq!(runner.sim().outcome(), Outcome::Escaped);
}

#[test]
fn a_table_that_is_gone_is_a_mistake_in_the_log_and_the_game_goes_on() {
    let project = Project::new("gone");
    fs::remove_file(project.0.join(TABLE)).unwrap();
    let runner = walked(opened(project.place()));
    let told = mistakes(&runner);
    assert!(told[0].contains("there is no table \"shelf\""), "{told:?}");
    assert_eq!(runner.sim().outcome(), Outcome::Playing);
    project.write("name,cost\n\"lamp\n");
    let plan = starter_game::level::open(project.place()).unwrap();
    let warnings: Vec<String> = plan.warnings.iter().map(ToString::to_string).collect();
    let is_told = |it: &String| it.contains(TABLE) && it.contains("line 2");
    assert!(warnings.iter().any(is_told), "{warnings:?}");
}
