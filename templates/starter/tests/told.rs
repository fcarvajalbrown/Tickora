use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use starter_game::game::Window;
use tickora_app::{Game, KeyCode, KeyInput, Options, advance, report};

const WRONG_IN_THE_HALL: [&str; 4] = [
    "box_of_nothing",
    "meshes/no_such_door.glb",
    "hall.rhai",
    "Nobody at all",
];
const WRONG_IN_THE_YARD: &str = "meshes/no_such_bench.glb";
const SCRIPT: &str = "fn begin(me, who) {\n    object(\"Nobody at all\").open();\n}\n";
const BROKEN_SCRIPT: &str = "fn begin(me, who) {\n    object(\"Door\").open(;\n}\n";

fn level(objects: &[&str], on: &str) -> String {
    let floors = [100, 300, 500].map(|x| {
        format!(
            r#"{{"id": "mesh-{x}", "kind": "mesh", "at": [{x}, 100, 0], "set": {{"mesh": "meshes/floor.glb"}}}}"#
        )
    });
    let start = r#"{"id": "start-a", "kind": "start", "at": [100, 100, 0]}"#;
    let arrival = r#"{"id": "arrival-a", "kind": "arrival", "name": "Mat", "at": [120, 100, 0]}"#;
    let objects: Vec<&str> = floors
        .iter()
        .map(String::as_str)
        .chain([start, arrival])
        .chain(objects.iter().copied())
        .collect();
    format!(
        r#"{{"format": "tickora-level 0"{on}, "objects": [{}]}}"#,
        objects.join(",")
    )
}

fn project(name: &str, script: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("levels")).unwrap();
    let about = r#"{"format": "tickora-project 0", "name": "Test"}"#;
    std::fs::write(root.join("tickora.json"), about).unwrap();
    let hall = level(
        &[
            r#"{"id": "box_of_nothing-a", "kind": "box_of_nothing", "at": [300, 100, 0]}"#,
            r#"{"id": "door-a", "kind": "door", "name": "Door", "at": [500, 100, 0], "set": {"model": "meshes/no_such_door.glb"}}"#,
            r#"{"id": "exit-a", "kind": "exit", "at": [180, 100, 150], "set": {"leads_to": "levels/yard.level.json", "arrives_at": "Mat"}}"#,
        ],
        r#", "on": [{"when": "started", "run": "begin"}]"#,
    );
    let yard = level(
        &[
            r#"{"id": "mesh-bench", "kind": "mesh", "at": [500, 100, 0], "set": {"mesh": "meshes/no_such_bench.glb"}}"#,
        ],
        "",
    );
    std::fs::write(root.join("levels/hall.level.json"), hall).unwrap();
    std::fs::write(root.join("levels/yard.level.json"), yard).unwrap();
    std::fs::write(root.join("levels/hall.rhai"), script).unwrap();
    root
}

fn printed(root: &Path, how: &str) -> String {
    let run = Command::new(env!("CARGO_BIN_EXE_starter-game"))
        .args(how.split_whitespace())
        .args(["--start", "hall", "--project"])
        .arg(root)
        .output()
        .expect("the game starts");
    let said = String::from_utf8_lossy(&run.stderr).into_owned();
    assert!(run.status.success(), "{said}");
    said
}

fn lines_with<'a>(said: &'a str, words: &str) -> Vec<&'a str> {
    said.lines().filter(|line| line.contains(words)).collect()
}

fn each_line_is_told_once(said: &str) {
    for line in said.lines() {
        assert_eq!(lines_with(said, line).len(), 1, "{line}\n\n{said}");
    }
}

#[test]
fn a_game_says_what_is_wrong_with_its_level_once_drawn_or_not() {
    let missing = project("told-missing", SCRIPT);
    let broken = project("told-broken", BROKEN_SCRIPT);
    for how in [
        "--headless --ticks 5",
        "--headless --measure 0.3 --windowed-size 320x240",
    ] {
        let said = printed(&missing, how);
        for words in WRONG_IN_THE_HALL {
            assert!(
                !lines_with(&said, words).is_empty(),
                "{how}: {words}\n{said}"
            );
        }
        each_line_is_told_once(&said);
        let said = printed(&broken, how);
        assert!(!lines_with(&said, "hall.rhai").is_empty(), "{how}\n{said}");
        each_line_is_told_once(&said);
    }
}

fn press_e(game: &mut Window, pressed: bool) {
    game.key(KeyInput {
        code: KeyCode::KeyE,
        pressed,
        repeat: false,
        synthetic: false,
    });
}

#[test]
fn a_drawn_game_writes_it_into_its_log_as_each_level_opens() {
    let root = project("told-drawn", SCRIPT);
    let data = root.join("data");
    let log = report::open(&data).unwrap();
    let read = || std::fs::read_to_string(&log).unwrap();
    let options = Options {
        data: Some(data),
        project: Some(root.clone()),
        start: Some("hall".to_string()),
        skip_menu: true,
        ..Options::default()
    };
    let mut game = Window::new(1, &options);
    for words in WRONG_IN_THE_HALL {
        assert!(
            !lines_with(&read(), words).is_empty(),
            "{words}\n{}",
            read()
        );
    }
    assert!(lines_with(&read(), WRONG_IN_THE_YARD).is_empty());
    game.focus(true);
    let frames = |game: &mut Window, count: u32| {
        for _ in 0..count {
            advance(game, Duration::from_millis(17), |_, _| {});
            game.draw(320, 180);
        }
    };
    frames(&mut game, 20);
    assert!(lines_with(&read(), WRONG_IN_THE_YARD).is_empty());
    press_e(&mut game, true);
    frames(&mut game, 2);
    press_e(&mut game, false);
    frames(&mut game, 60);
    let here = game.stage().sim().plan().file().to_string();
    assert_eq!(here, "levels/yard.level.json");
    assert!(
        !lines_with(&read(), WRONG_IN_THE_YARD).is_empty(),
        "{}",
        read()
    );
    each_line_is_told_once(&read());
}
