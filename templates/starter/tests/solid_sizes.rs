use std::fs;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use serde_json::{Value as Json, json};
use starter_game::cellar::Cellar;
use starter_game::command::Command;
use tickora_app::Place;
use tickora_core::input::InputLog;
use tickora_core::sim::Runner;

const LEVELS: [&str; 5] = [
    "workshop",
    "machine_room",
    "small_room",
    "graph_room",
    "hanging_room",
];
const SOLID: [(&str, Option<&str>, f64, f64); 6] = [
    ("drawer", None, 3.0, 200_000.0),
    ("lid", None, 1.0, 200_000.0),
    ("lift", None, 0.1, 200_000.0),
    ("loose_thing", Some("box"), 1.0, 200_000.0),
    ("loose_thing", Some("barrel"), 1.0, 500.0),
    ("loose_thing", Some("ball"), 1.0, 200_000.0),
];
const LONGEST: f64 = 200_000.0;
const TICKS: u64 = 120;

struct Room {
    root: PathBuf,
}

impl Room {
    fn copied(name: &str) -> Room {
        let home = Path::new(env!("CARGO_MANIFEST_DIR"));
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&root);
        for folder in ["levels", "items", "languages"] {
            fs::create_dir_all(root.join(folder)).unwrap();
            for entry in fs::read_dir(home.join(folder)).unwrap() {
                let entry = entry.unwrap();
                fs::copy(entry.path(), root.join(folder).join(entry.file_name())).unwrap();
            }
        }
        fs::copy(home.join("tickora.json"), root.join("tickora.json")).unwrap();
        Room { root }
    }

    fn opened_with(
        &self,
        (kind, shape): (&str, Option<&str>),
        size: [f64; 3],
    ) -> (String, String, Result<Cellar, String>) {
        let home = Path::new(env!("CARGO_MANIFEST_DIR"));
        for level in LEVELS {
            let inside = format!("levels/{level}.level.json");
            let bytes = fs::read(home.join(&inside)).unwrap();
            let mut whole: Json = serde_json::from_slice(&bytes).unwrap();
            let objects = whole["objects"].as_array_mut().unwrap();
            let Some(object) = objects.iter_mut().find(|object| object["kind"] == kind) else {
                continue;
            };
            object["set"]["size"] = json!(size);
            if let Some(shape) = shape {
                object["set"]["shape"] = json!(shape);
            }
            let id = object["id"].as_str().unwrap().to_string();
            let file = self.root.join(&inside);
            fs::write(&file, serde_json::to_vec(&whole).unwrap()).unwrap();
            let place = Place {
                project: Some(&self.root),
                start: Some(level),
            };
            let opened = Cellar::at(1, place);
            fs::write(&file, &bytes).unwrap();
            return (inside, id, opened);
        }
        panic!("no level of the starter has a {kind}");
    }
}

#[test]
fn a_solid_thing_of_a_wrong_size_is_refused_when_its_level_is_read() {
    let room = Room::copied("wrong-sizes");
    for (kind, shape, shortest, _) in SOLID {
        let longest = if kind == "loose_thing" {
            200_000.0
        } else {
            LONGEST
        };
        for wrong in [shortest - 0.01, longest + 0.01, 0.01, 10_000_000.0] {
            for axis in 0..3 {
                let mut size = [50.0; 3];
                size[axis] = wrong;
                let (file, id, opened) = room.opened_with((kind, shape), size);
                let found = (wrong * 100.0).round() / 100.0;
                let wanted = format!(
                    "{file}: {id}: \"size\" should be from {shortest} to {longest}, found {found}"
                );
                let said = opened.err().unwrap_or_default();
                assert!(
                    said.starts_with(&wanted),
                    "{kind} {shape:?} {size:?}: {said}"
                );
            }
        }
    }
}

#[test]
fn a_barrel_too_long_and_thin_to_build_is_refused_by_name() {
    let room = Room::copied("thin-barrels");
    let barrel = ("loose_thing", Some("barrel"));
    for size in [[1.0, 1.0, 100_000.0], [100_000.0, 100_000.0, 1.0]] {
        let (file, id, opened) = room.opened_with(barrel, size);
        let wanted = format!(
            "{file}: {id}: \"size\" makes a barrel the physics cannot build, it is too large or too long and thin; sides from 1 to 500 cm always build"
        );
        assert_eq!(opened.err(), Some(wanted), "{size:?}");
    }
}

#[test]
fn a_solid_thing_at_any_end_of_its_allowed_size_plays() {
    let room = Room::copied("end-sizes");
    let mut wrong = Vec::new();
    for (kind, shape, shortest, longest) in SOLID {
        let thing = (kind, shape);
        for corner in 0..8 {
            let size = [0, 1, 2].map(|axis| {
                if corner >> axis & 1 == 1 {
                    longest
                } else {
                    shortest
                }
            });
            let played = catch_unwind(AssertUnwindSafe(|| {
                let (_, _, opened) = room.opened_with(thing, size);
                opened.map(|cellar| {
                    Runner::new(cellar, 1).run(&InputLog::<Command>::new(), TICKS);
                })
            }));
            match played {
                Ok(Ok(())) => {}
                Ok(Err(reason)) => wrong.push(format!("{thing:?} {size:?}: {reason}")),
                Err(panic) => {
                    let said = panic.downcast_ref::<String>();
                    wrong.push(format!("{thing:?} {size:?}: panic {said:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
