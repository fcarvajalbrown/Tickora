use std::collections::BTreeSet;
use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value as Json;
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::save::Save;
use tickora_core::sim::{Origin, Runner};
use tickora_project::{Hundredths, Kinds, Type};

const LEVELS: [&str; 10] = [
    "workshop",
    "machine_room",
    "small_room",
    "graph_room",
    "hanging_room",
    "hiding_room",
    "breaking_room",
    "flooded_room",
    "rail_room",
    "socket_room",
];
const QUIET: [&str; 3] = ["mesh", "start", "arrival"];
const ONE_OF_EACH_IN: (&str, [&str; 4]) = ("rail_room", ["rope", "rail", "cart", "trolley"]);
const TICKS: u64 = 120;
const TOO_SLOW: Duration = Duration::from_secs(3);

fn copied() -> PathBuf {
    let home = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("setting-ends");
    let _ = fs::remove_dir_all(&root);
    for folder in ["levels", "items", "languages"] {
        fs::create_dir_all(root.join(folder)).unwrap();
        for entry in fs::read_dir(home.join(folder)).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), root.join(folder).join(entry.file_name())).unwrap();
        }
    }
    fs::copy(home.join("tickora.json"), root.join("tickora.json")).unwrap();
    root
}

fn ends(takes: &Type) -> Vec<Json> {
    let number = |end: &Hundredths| -> Json { serde_json::from_str(&end.to_string()).unwrap() };
    match takes {
        Type::Flag => vec![Json::Bool(true), Json::Bool(false)],
        Type::Whole { min, max } => vec![(*min).into(), (*max).into()],
        Type::Fixed { min, max } => [min, max].map(number).to_vec(),
        Type::Vector { min, max } => [min, max]
            .map(|end| Json::Array(vec![number(end); 3]))
            .to_vec(),
        Type::Choice(names) => names.iter().map(|name| name.as_str().into()).collect(),
        _ => Vec::new(),
    }
}

fn plays(root: &Path, level: &str) -> Result<(), String> {
    let place = Place {
        project: Some(root),
        start: Some(level),
    };
    let Ok(cellar) = Cellar::at(1, place) else {
        return Ok(());
    };
    let mut runner = Runner::new(cellar, 1);
    let mut log = InputLog::new();
    for (tick, command) in [
        (
            2,
            Command::Move {
                forward: 1,
                right: 0,
            },
        ),
        (30, Command::Use),
        (60, Command::Throw),
        (70, Command::Use),
    ] {
        log.push(tick, command);
    }
    runner.run(&log, TICKS);
    let origin = Origin {
        game: "setting-ends",
        start: Some(level),
        seed: 1,
    };
    let bytes = runner.save(origin, &log).unwrap().to_bytes().unwrap();
    let save = Save::from_bytes(&bytes).unwrap();
    let loaded = Runner::load(Cellar::at(1, place)?, &save);
    let (mut loaded, _) = loaded.map_err(|error| error.to_string())?;
    loaded.run(&log, 30);
    runner.run(&log, 30);
    if loaded.state_hash() == runner.state_hash() {
        Ok(())
    } else {
        Err("goes on otherwise after a load".to_string())
    }
}

#[test]
fn every_setting_at_either_end_of_what_it_may_be_plays_and_loads() {
    let root = copied();
    let kinds = Kinds::engine();
    let (mut wrong, mut count) = (Vec::new(), 0);
    for level in LEVELS {
        let file = root.join(format!("levels/{level}.level.json"));
        let before = fs::read(&file).unwrap();
        let whole: Json = serde_json::from_slice(&before).unwrap();
        let mut tried = BTreeSet::new();
        for (index, object) in whole["objects"].as_array().unwrap().iter().enumerate() {
            let name = object["kind"].as_str().unwrap();
            if QUIET.contains(&name) {
                continue;
            }
            let (room, kinds_tried) = ONE_OF_EACH_IN;
            let is_new = kinds_tried.contains(&name) && tried.insert(name);
            if level == room && !is_new {
                continue;
            }
            for setting in kinds.get(name).unwrap().settings() {
                for value in ends(&setting.takes) {
                    let mut changed = whole.clone();
                    changed["objects"][index]["set"][&setting.name] = value.clone();
                    fs::write(&file, serde_json::to_vec(&changed).unwrap()).unwrap();
                    let began = Instant::now();
                    let result = catch_unwind(AssertUnwindSafe(|| plays(&root, level)));
                    count += 1;
                    let said = match result {
                        Ok(Ok(())) if began.elapsed() < TOO_SLOW => continue,
                        Ok(Ok(())) => format!("took {:?}", began.elapsed()),
                        Ok(Err(reason)) => reason,
                        Err(panic) => {
                            let text = panic.downcast_ref::<String>().cloned();
                            format!("panic {text:?}")
                        }
                    };
                    wrong.push(format!("{level} {name} {} = {value}: {said}", setting.name));
                }
            }
        }
        fs::write(&file, &before).unwrap();
    }
    println!("{count} settings tried");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
