use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};
use tickora_new::{Engine, Order, check_name, create, title};

fn engine_folder() -> PathBuf {
    tickora_new::engine_folder(env!("CARGO_MANIFEST_DIR"))
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let unique = format!("tickora-new-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(unique);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }

    fn order(&self, name: &str) -> Order {
        Order {
            name: name.to_string(),
            path: Some(self.0.join(name)),
            engine: Engine::Here,
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn read(line: &str) -> Result<Order, String> {
    Order::read(line.split_whitespace().map(str::to_string))
}

fn texts(folder: &Path, found: &mut Vec<(PathBuf, String)>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            texts(&path, found);
        } else if let Ok(text) = String::from_utf8(fs::read(&path).unwrap()) {
            found.push((path, text));
        }
    }
}

#[test]
fn names_a_game_cannot_have_are_refused() {
    for name in ["drowned-chapel", "well", "floor-13", "a"] {
        assert_eq!(check_name(name), Ok(()));
    }
    for name in [
        "",
        "Chapel",
        "13-floor",
        "a--b",
        "a-",
        "-a",
        "a_b",
        "a b",
        "../a",
        "n\u{ed}spero",
        "test",
        "fn",
        "com1",
        "nul",
    ] {
        assert!(check_name(name).is_err(), "{name}");
    }
    assert!(check_name(&"a".repeat(41)).is_err());
    assert_eq!(title("floor-13-b"), "Floor 13 B");
}

#[test]
fn the_command_line_says_what_it_does_not_understand() {
    let order = read("well --path x/y --git https://example.org/e --rev abc").unwrap();
    assert_eq!(order.path, Some(PathBuf::from("x/y")));
    let engine = Engine::Git {
        url: "https://example.org/e".to_string(),
        rev: Some("abc".to_string()),
    };
    assert_eq!(order.engine, engine);
    assert_eq!(read("well").unwrap().engine, Engine::Here);
    for line in ["", "a b", "a --path", "a --fast", "a --rev abc"] {
        assert!(read(line).is_err(), "{line}");
    }
}

#[test]
fn an_existing_folder_is_left_alone() {
    let folder = Folder::new("taken");
    let order = folder.order("well");
    let path = order.path.clone().unwrap();
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("mine.txt"), "keep me").unwrap();
    let error = create(&engine_folder(), &order).unwrap_err();
    assert!(error.contains("already exists"), "{error}");
    assert_eq!(fs::read_dir(&path).unwrap().count(), 1);
    assert!(create(&engine_folder(), &folder.order("tickora-core")).is_err());
}

#[test]
fn the_name_is_replaced_everywhere_and_nothing_extra_is_copied() {
    let folder = Folder::new("names");
    let game = create(&engine_folder(), &folder.order("drowned-chapel")).unwrap();
    let mut found = Vec::new();
    texts(&game, &mut found);
    assert!(found.len() > 20);
    for (path, text) in &found {
        let lock = path.ends_with("Cargo.lock");
        for old in [
            "starter-game",
            "starter_game",
            "Starter Game",
            "Juego de Inicio",
        ] {
            assert!(lock || !text.contains(old), "{old} in {}", path.display());
            assert!(!path.to_string_lossy().contains(old));
        }
    }
    let manifest = fs::read_to_string(game.join("Cargo.toml")).unwrap();
    assert!(manifest.contains("name = \"drowned-chapel\""));
    assert!(manifest.ends_with("\n[workspace]\n") && !manifest.contains("../"));
    assert!(game.join("src/bin/drowned-chapel-mcp.rs").is_file());
    assert!(game.join("src/bin/drowned-chapel-editor.rs").is_file());
    let alias = fs::read_to_string(game.join(".cargo/config.toml")).unwrap();
    assert!(alias.contains("\"drowned-chapel-editor\""), "{alias}");
    let project = fs::read_to_string(game.join("tickora.json")).unwrap();
    assert!(
        project.contains("\"name\": \"Drowned Chapel\""),
        "{project}"
    );
    assert!(game.join("levels/empty_room.level.json").is_file());
    let spanish = fs::read_to_string(game.join("languages/es.json")).unwrap();
    assert!(spanish.contains("\"Drowned Chapel\": \"Drowned Chapel\""));
    assert!(game.join(".gitignore").is_file() && game.join(".mcp.json").is_file());
    assert!(!game.join("work").exists() && !game.join("target").exists());
    assert!(!game.join("tests/wider_room.rs").exists());
    assert!(!game.join("tests/after_an_update.rs").exists());
    assert!(!game.join("tests/saves").exists());
}

#[test]
fn a_new_game_names_the_folder_of_the_player_once_and_never_one_of_windows() {
    let folder = Folder::new("players");
    for (name, title, kept_in) in [
        ("drowned-chapel", "Drowned Chapel", "Drowned Chapel"),
        ("temp", "Temp", "Temp Game"),
    ] {
        let game = create(&engine_folder(), &folder.order(name)).unwrap();
        let has = |file: &str, line: String| {
            let text = fs::read_to_string(game.join(file)).unwrap();
            assert!(text.contains(&line), "{line} is not in {file}");
        };
        let constant = |of: &str, is: &str| format!("const {of}: &'static str = \"{is}\";");
        has("src/game.rs", constant("TITLE", title));
        has("src/game.rs", constant("FOLDER", kept_in));
        has("Cargo.toml", format!("\nfolder = \"{kept_in}\"\n"));
        has("README.md", format!("`%LOCALAPPDATA%\\{kept_in}`"));
        has("README.md", format!("`~/.local/share/{kept_in}`"));
    }
}

#[test]
fn a_game_can_take_the_engine_from_git() {
    let folder = Folder::new("git");
    let mut order = folder.order("well");
    order.engine = Engine::Git {
        url: "https://example.org/engine".to_string(),
        rev: Some("abc123".to_string()),
    };
    let game = create(&engine_folder(), &order).unwrap();
    let manifest = fs::read_to_string(game.join("Cargo.toml")).unwrap();
    let editor = "tickora-editor = { git = \"https://example.org/engine\", rev = \"abc123\", optional = true }\n";
    assert!(manifest.contains(editor), "{manifest}");
    let wanted = "tickora-play = { git = \"https://example.org/engine\", rev = \"abc123\" }\n";
    assert!(manifest.contains(wanted), "{manifest}");
    assert!(!manifest.contains("path = "));
}

#[test]
#[ignore = "builds a whole game; run it with --release -- --ignored"]
fn a_new_game_builds_plays_and_takes_a_picture() {
    let folder = Folder::new("whole");
    let game = create(&engine_folder(), &folder.order("drowned-chapel")).unwrap();
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).parent().unwrap();
    let cargo = |arguments: &[&str]| -> Output {
        let run = Command::new(env!("CARGO"))
            .current_dir(&game)
            .env("CARGO_TARGET_DIR", target)
            .args(arguments)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&run.stderr);
        let report = String::from_utf8_lossy(&run.stdout);
        assert!(run.status.success(), "{arguments:?}\n{report}\n{said}");
        run
    };
    cargo(&["test", "--release", "--offline", "-j", "4"]);
    let editor = [
        "test",
        "--release",
        "--offline",
        "-j",
        "4",
        "--features",
        "editor",
        "--test",
        "editor",
        "--test",
        "agent",
        "--bins",
    ];
    cargo(&editor);
    let server = [
        "run",
        "--release",
        "--offline",
        "-j",
        "4",
        "--bin",
        "drowned-chapel-mcp",
        "--",
    ];
    let scenario = |more: &[&str]| {
        let run = cargo(&[&server[..], &["scenario"], more].concat());
        String::from_utf8_lossy(&run.stdout).into_owned()
    };
    let report = scenario(&["scenarios/win.json", "scenarios/lose.json"]);
    assert_eq!(report.matches("PASS").count(), 2, "{report}");
    let report = scenario(&["--record", "scenarios/look.json"]);
    let pictures = report.matches("RECORDED").count();
    assert!(pictures > 0, "{report}");
    let mut drawn = Vec::new();
    for shot in fs::read_dir(game.join("work/look")).unwrap() {
        for picture in fs::read_dir(shot.unwrap().path()).unwrap() {
            drawn.push(fs::metadata(picture.unwrap().path()).unwrap().len());
        }
    }
    assert_eq!(drawn.len(), pictures);
    assert!(drawn.iter().all(|bytes| *bytes > 20_000), "{drawn:?}");
    let level = game.join("levels/cellar.level.json");
    let shipped: Value = serde_json::from_slice(&fs::read(&level).unwrap()).unwrap();
    for change in [
        crates_moved_in_the_last_room,
        last_room_made_wider,
        creature_behind_the_door,
    ] {
        let mut changed = shipped.clone();
        change(&mut changed);
        fs::write(&level, serde_json::to_string_pretty(&changed).unwrap()).unwrap();
        let rules = ["test", "--release", "--offline", "-j", "4", "--test"];
        cargo(&[&rules[..], &["cellar", "--test", "window"]].concat());
    }
    let mut changed = shipped.clone();
    wider_oil_room(&mut changed);
    fs::write(&level, serde_json::to_string_pretty(&changed).unwrap()).unwrap();
    let recorded = ["win", "lose", "look"].map(|name| format!("scenarios/{name}.json"));
    let [win, lose, look] = recorded.each_ref().map(String::as_str);
    let report = scenario(&["--record", "--new-hashes", win, lose, look]);
    assert_eq!(report.matches("WROTE").count(), 3, "{report}");
    cargo(&["test", "--release", "--offline", "-j", "4"]);
    cargo(&editor);
}

const LAST_ROOM: &str = "Way out";

fn is_in_the_last_room(object: &Value) -> bool {
    object["folder"].as_str().unwrap().contains(LAST_ROOM)
}

fn objects_of(level: &mut Value) -> &mut Vec<Value> {
    level["objects"].as_array_mut().unwrap()
}

fn named<'a>(objects: &'a mut [Value], room: &str, names: &[&str]) -> &'a mut Value {
    let mut found = objects.iter_mut().filter(|object| {
        let folder = object["folder"].as_str().unwrap();
        folder.contains(room) && names.iter().any(|name| object["name"] == *name)
    });
    found.next().unwrap()
}

fn wider_oil_room(level: &mut Value) {
    let mut copies = Vec::new();
    let objects = objects_of(level);
    for object in objects.iter_mut() {
        let is_there = object["folder"].as_str().unwrap().contains("Oil room");
        if !is_there || object["kind"] != "mesh" {
            continue;
        }
        if object["at"][1] == 3_000 {
            object["at"][1] = json!(3_200);
        } else if object["at"][1] == 2_900 {
            let mut copy = object.clone();
            copy["at"][1] = json!(3_100);
            copy["id"] = json!(format!("mesh-oil{}", copies.len()));
            copies.push(copy);
        }
    }
    assert_eq!(copies.len(), 10);
    objects.extend(copies);
}

fn crates_moved_in_the_last_room(level: &mut Value) {
    named(objects_of(level), LAST_ROOM, &["Crates", "Barrels"])["at"] = json!([500, 300, 0]);
}

fn last_room_made_wider(level: &mut Value) {
    let objects = objects_of(level);
    let (wall, beside) = (1_000, 900);
    let mut copies = Vec::new();
    for object in objects
        .iter_mut()
        .filter(|object| is_in_the_last_room(object))
    {
        if object["at"][1] == json!(wall) {
            object["at"][1] = json!(wall + 200);
        } else if object["at"][1] == json!(beside) {
            let mut copy = object.clone();
            copy["at"][1] = json!(beside + 200);
            copy["id"] = json!(format!("mesh-wide{}", copies.len()));
            copies.push(copy);
        }
    }
    assert_eq!(copies.len(), 5, "{copies:?}");
    let mut north = named(&mut copies, LAST_ROOM, &["South wall"]).clone();
    north["at"] = json!([600, beside + 200, 0]);
    north["turn"] = json!([0, 180, 0]);
    north["id"] = json!("mesh-widenorth");
    objects.extend(copies);
    objects.push(north);
}

fn creature_behind_the_door(level: &mut Value) {
    named(objects_of(level), "", &["Creature"])["at"] = json!([500, 300, 0]);
}
