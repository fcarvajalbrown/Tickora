use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use coal_mine::play::Play;
use tickora_app::{Game as _, KeyCode, KeyInput, advance};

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
