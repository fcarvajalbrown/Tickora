use std::path::Path;
use std::process::Command;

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
