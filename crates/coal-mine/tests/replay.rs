use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use coal_mine::play::Play;
use tickora_app::{Action, Game as _, KeyCode, KeyInput, Options, Running, advance};

fn scratch(name: &str) -> PathBuf {
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&directory);
    directory
}

fn replay(path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_coal-mine"))
        .arg("--replay")
        .arg(path)
        .output()
        .unwrap()
}

fn record(path: &Path) {
    let mut play = Play::new(1, 1.0);
    play.stage_mut().record_to(path.to_path_buf());
    play.focus(true);
    play.stage_mut().set_grabbed(true);
    let key = |play: &mut Play, code, pressed| {
        play.key(KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        });
    };
    let frames = |play: &mut Play, count| {
        for _ in 0..count {
            advance(play, Duration::from_millis(7), |_, _| {});
        }
    };
    frames(&mut play, 20);
    key(&mut play, KeyCode::KeyW, true);
    frames(&mut play, 140);
    key(&mut play, KeyCode::KeyW, false);
    for _ in 0..40 {
        play.mouse(10.0, 1.0);
        frames(&mut play, 1);
    }
    key(&mut play, KeyCode::KeyF, true);
    key(&mut play, KeyCode::ShiftLeft, true);
    key(&mut play, KeyCode::KeyW, true);
    frames(&mut play, 80);
}

#[test]
fn input_driven_play_replays_in_the_binary() {
    let path = scratch("replay").join("1.tkil");
    record(&path);
    let output = replay(&path);
    let text = String::from_utf8(output.stdout).unwrap();
    println!("{text}");
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert!(text.lines().any(|line| line == "match"));
    let player = text
        .lines()
        .find_map(|line| line.strip_prefix("player: start "))
        .unwrap();
    let (start, end) = player.split_once(" end ").unwrap();
    assert_ne!(start, end);
}

#[test]
fn a_session_is_found_by_name_in_the_data_folder_and_in_the_old_one() {
    let folder = scratch("replay-by-name");
    record(&folder.join("data/sessions/1.tkil"));
    record(&folder.join("work/sessions/2.tkil"));
    let code = |name: &str| {
        let run = Command::new(env!("CARGO_BIN_EXE_coal-mine"))
            .current_dir(&folder)
            .args(["--data", "data", "--replay", name])
            .output()
            .unwrap();
        run.status.code()
    };
    assert_eq!(code("1.tkil"), Some(0));
    assert_eq!(code("2.tkil"), Some(0));
    assert_eq!(code("3.tkil"), Some(2));
}

#[test]
fn a_wrong_sidecar_exits_1_and_an_unreadable_session_exits_2() {
    let directory = scratch("replay-wrong");
    let path = directory.join("1.tkil");
    record(&path);
    let sidecar = path.with_extension("txt");
    let text = fs::read_to_string(&sidecar).unwrap();
    fs::write(&sidecar, text.replace("state_hash=", "state_hash=1")).unwrap();
    assert_eq!(replay(&path).status.code(), Some(2));
    let changed: String = text
        .lines()
        .map(|line| match line.strip_prefix("state_hash=") {
            Some(_) => "state_hash=0000000000000000\n".to_string(),
            None => format!("{line}\n"),
        })
        .collect();
    fs::write(&sidecar, changed).unwrap();
    assert_eq!(replay(&path).status.code(), Some(1));
    assert_eq!(replay(&directory.join("none.tkil")).status.code(), Some(2));
}

#[test]
fn a_host_without_a_window_plays_the_mine_to_the_same_hashes() {
    let options = Options {
        seed: Some(1),
        sensitivity: Some(1.0),
        ..Options::default()
    };
    let mut running = Running::<Play>::start(1, &options).unwrap();
    assert_eq!(running.focus(true), Action::TakeMouse);
    running.hold_mouse(true);
    let key = |running: &mut Running<Play>, code, pressed| {
        running.key(KeyInput {
            code,
            pressed,
            repeat: false,
            synthetic: false,
        })
    };
    let frames = |running: &mut Running<Play>, count| {
        for _ in 0..count {
            assert_eq!(running.frame(Duration::from_millis(7)), Action::Stay);
        }
    };
    frames(&mut running, 20);
    key(&mut running, KeyCode::KeyW, true);
    frames(&mut running, 140);
    key(&mut running, KeyCode::KeyW, false);
    for _ in 0..40 {
        running.mouse(10.0, 1.0);
        frames(&mut running, 1);
    }
    key(&mut running, KeyCode::KeyF, true);
    key(&mut running, KeyCode::ShiftLeft, true);
    key(&mut running, KeyCode::KeyW, true);
    frames(&mut running, 80);
    let path = scratch("replay-hosted").join("1.tkil");
    record(&path);
    let saved = fs::read_to_string(path.with_extension("txt")).unwrap();
    assert_eq!(running.game().stage().summary().to_text(), saved);
    assert_eq!(
        key(&mut running, KeyCode::Escape, true),
        Action::ReleaseMouse
    );
    running.mouse(500.0, 0.0);
    assert_eq!(key(&mut running, KeyCode::Escape, true), Action::TakeMouse);
}
