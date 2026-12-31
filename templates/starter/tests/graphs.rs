use std::path::{Path, PathBuf};
use std::process::Command;

use starter_game::cellar::Cellar;
use starter_game::command::Command as Input;
use starter_game::level::home;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_project::graph::{GraphFile, START, Step};

const GRAPH: &str = include_str!("../levels/graph_room.graph.json");

fn passes(scenario: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let run = Command::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(folder)
        .args(["scenario", scenario])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{report}{errors}");
}

#[test]
fn the_graph_of_the_starter_is_written_back_with_the_same_bytes() {
    let (graph, warnings) = GraphFile::read(GRAPH).unwrap();
    assert_eq!(warnings, Vec::<String>::new());
    assert_eq!(graph.write(), GRAPH);
    let scare = &graph.functions["door_scare"];
    let first = scare.next(START, None).unwrap();
    assert!(matches!(scare.boxes[first].step, Step::Do { .. }));
}

#[test]
fn a_trigger_whose_function_is_a_graph_shuts_the_door_waits_and_plays_a_sound() {
    passes("scenarios/door_scare.json");
}

fn with_a_wait_of(name: &str, seconds: &str) -> PathBuf {
    let home = home();
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["levels", "items", "languages"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
        for entry in std::fs::read_dir(home.join(folder)).unwrap() {
            let from = entry.unwrap().path();
            if from.is_file() {
                let to = root.join(folder).join(from.file_name().unwrap());
                std::fs::copy(&from, to).unwrap();
            }
        }
    }
    std::fs::copy(home.join("tickora.json"), root.join("tickora.json")).unwrap();
    let graph = GRAPH.replace("\"wait\": 1.5", &format!("\"wait\": {seconds}"));
    assert_ne!(graph, GRAPH);
    std::fs::write(root.join("levels/graph_room.graph.json"), graph).unwrap();
    root
}

fn room(project: &Path) -> Place<'_> {
    Place {
        project: Some(project),
        start: Some("graph_room"),
    }
}

fn walked(changed: Option<&Path>) -> (Vec<(u64, String)>, Vec<u32>) {
    let home = home();
    let mut runner = Runner::new(Cellar::at(1, room(&home)).unwrap(), 1);
    let mut log: InputLog<Input> = InputLog::new();
    log.push(
        60,
        Input::Look {
            yaw: 2660,
            pitch: 0,
        },
    );
    log.push(
        60,
        Input::Move {
            forward: 1,
            right: 0,
        },
    );
    log.push(
        182,
        Input::Move {
            forward: 0,
            right: 0,
        },
    );
    let (mut ran, mut left) = (Vec::new(), Vec::new());
    for tick in 0..300 {
        runner.step(&log);
        if let Some(changed) = changed.filter(|_| tick == 30) {
            runner.sim_mut().change(room(changed)).unwrap();
        }
        let run = runner.sim_mut().boxes_run();
        for (function, id) in run.ran {
            assert_eq!(function, "door_scare");
            ran.push((tick, id));
        }
        left.extend(run.waits.iter().map(|(_, _, ticks)| *ticks));
    }
    (ran, left)
}

#[test]
fn the_boxes_that_ran_are_told_and_a_wait_changed_while_playing_counts_the_next_time() {
    let order = ["do-k3f9", "wait-h6xs", "do-m2pq", "ask-w3np", "do-c8rt"];
    let ids =
        |ran: &[(u64, String)]| -> Vec<String> { ran.iter().map(|(_, id)| id.clone()).collect() };
    let (ran, left) = walked(None);
    assert_eq!(ids(&ran), order);
    assert_eq!((ran[1].0, ran[4].0), (ran[0].0, ran[2].0));
    assert_eq!(ran[2].0 - ran[0].0, 90);
    assert!(
        left.iter()
            .max()
            .is_some_and(|most| (88..=90).contains(most)),
        "{left:?}"
    );
    let shorter = with_a_wait_of("graph-changed", "0.5");
    let (ran, left) = walked(Some(&shorter));
    assert_eq!(ids(&ran), order);
    assert_eq!(ran[2].0 - ran[0].0, 30);
    assert!(
        left.iter()
            .max()
            .is_some_and(|most| (28..=30).contains(most)),
        "{left:?}"
    );
}
