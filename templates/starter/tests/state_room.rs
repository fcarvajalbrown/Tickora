use std::path::{Path, PathBuf};
use std::process::Command as Process;

use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::level::home;
use starter_game::look;
use starter_game::parts::Outcome;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_objects::Drawn;
use tickora_project::graph::GraphFile;
use tickora_render::{AdapterChoice, Display, Renderer, ViewMode};

const GRAPH: &str = include_str!("../levels/state_room.graph.json");
const LEVEL: &str = "state_room";
const SEED: u64 = 1;
const TICKS: u64 = 900;
const WALKS_AT: u64 = 100;
const AFTER_THE_FIRST_STEP: [u64; 3] = [0, 9, 40];

fn log() -> InputLog<Command> {
    let mut log = InputLog::new();
    let look = Command::Look {
        yaw: 13_100,
        pitch: 0,
    };
    log.push(4, look);
    log
}

fn room(project: Option<&Path>) -> Runner<Cellar> {
    let place = Place {
        project,
        start: Some(LEVEL),
    };
    let cellar = Cellar::at(SEED, place).unwrap_or_else(|error| panic!("{error}"));
    Runner::new(cellar, SEED)
}

fn walker(cellar: &Cellar) -> Drawn {
    let objects = cellar.things().objects();
    let mut drawn = objects.drawn(cellar.what_there_is());
    drawn.find(|it| it.id == "creature-hd01").unwrap()
}

fn plays(cellar: &Cellar) -> String {
    walker(cellar).poses.pop().unwrap().animation
}

fn is_hunting(cellar: &Cellar) -> bool {
    let objects = cellar.things().objects();
    let mut creatures = objects.creatures(cellar.what_there_is());
    creatures.next().unwrap().is_hunting
}

fn changed(name: &str, from: &str, to: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["levels", "items", "languages"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
        for entry in std::fs::read_dir(home().join(folder)).unwrap() {
            let from = entry.unwrap().path();
            if from.is_file() {
                let to = root.join(folder).join(from.file_name().unwrap());
                std::fs::copy(&from, to).unwrap();
            }
        }
    }
    std::fs::copy(home().join("tickora.json"), root.join("tickora.json")).unwrap();
    let graph = GRAPH.replace(from, to);
    assert_ne!(graph, GRAPH);
    std::fs::write(root.join("levels/state_room.graph.json"), graph).unwrap();
    root
}

#[test]
fn the_scenario_of_the_state_room_passes() {
    let run = Process::new(env!("CARGO_BIN_EXE_starter-game-mcp"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["scenario", "scenarios/state_room.json"])
        .output()
        .expect("the scenario runner starts");
    let report = String::from_utf8_lossy(&run.stdout);
    let errors = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "{report}{errors}");
}

#[test]
fn the_state_machine_of_the_starter_is_written_back_with_the_same_bytes() {
    let (graph, warnings) = GraphFile::read(GRAPH).unwrap();
    assert_eq!(warnings, Vec::<String>::new());
    assert_eq!(graph.write(), GRAPH);
}

#[test]
fn the_walker_goes_from_walk_to_run_by_its_graph_when_it_hunts() {
    let mut runner = room(None);
    let log = log();
    let mut seen = vec![plays(runner.sim())];
    for tick in 0..TICKS {
        runner.step(&log);
        if runner.sim().outcome() != Outcome::Playing {
            break;
        }
        let now = plays(runner.sim());
        if now == "run" {
            assert!(is_hunting(runner.sim()), "tick {tick}");
        }
        if seen.last() != Some(&now) {
            seen.push(now);
        }
    }
    assert_eq!(seen[..2], ["still", "walk"]);
    let runs = seen.windows(2).any(|two| two == ["walk", "run"]);
    assert!(runs, "{seen:?}");
    let mistakes: Vec<&str> = runner.sim().things().mistakes().collect();
    assert_eq!(mistakes, Vec::<&str>::new());
}

#[test]
fn a_machine_changed_while_the_game_plays_acts_at_once_and_the_hash_stays() {
    let slower = changed("state-room-slower", "\"to\": 320", "\"to\": 1000");
    let (mut plain, mut other) = (room(None), room(None));
    let log = log();
    let mut ran = false;
    for tick in 0..TICKS {
        if tick == 60 {
            let place = Place {
                project: Some(&slower),
                start: Some(LEVEL),
            };
            other.sim_mut().change(place).unwrap();
        }
        plain.step(&log);
        other.step(&log);
        assert_eq!(plain.state_hash(), other.state_hash(), "tick {tick}");
        ran |= plays(plain.sim()) == "run";
        assert_ne!(plays(other.sim()), "run", "tick {tick}");
    }
    assert!(ran);
}

#[test]
fn pictures_of_the_walk_and_the_run_are_kept() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("state-room");
    std::fs::create_dir_all(&folder).unwrap();
    let renderer = Renderer::new(AdapterChoice::from_env().unwrap()).unwrap();
    let mut runner = room(None);
    let log = log();
    let mut pictures = Vec::new();
    let mut began = None;
    for tick in 1..=TICKS {
        runner.step(&log);
        if began.is_none() && plays(runner.sim()) == "run" {
            began = Some(tick);
        }
        let since = began.map(|began| tick - began);
        let is_kept = since.is_some_and(|since| AFTER_THE_FIRST_STEP.contains(&since));
        if tick != WALKS_AT && !is_kept {
            continue;
        }
        let scene = look::scene(runner.sim(), tick, look::eye(runner.sim()));
        let display = Display::default();
        let drawn = renderer.render3(&scene, &scene.camera, ViewMode::Lit, &display, 960, 540);
        let image = drawn.unwrap().0;
        let file = folder.join(format!("state-room-{tick}.png"));
        std::fs::write(file, image.to_png().unwrap()).unwrap();
        pictures.push(image);
    }
    assert_eq!(pictures.len(), 1 + AFTER_THE_FIRST_STEP.len());
    assert!(pictures.windows(2).all(|two| two[0] != two[1]));
}
