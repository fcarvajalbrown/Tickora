#![cfg(windows)]

use std::fs;
use std::path::Path;
use std::process::Command;

#[test]
fn words_and_exit_code_of_the_program_beside_it_come_through() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("relay of a game");
    fs::create_dir_all(&folder).unwrap();
    let relay = folder.join("game.com");
    fs::copy(env!("CARGO_BIN_EXE_console-relay"), &relay).unwrap();
    let shell = std::env::var_os("ComSpec").unwrap();
    fs::copy(shell, folder.join("game.exe")).unwrap();
    let run = Command::new(&relay)
        .args(["/d", "/c", "echo seen& echo wrong 1>&2& exit 3"])
        .output()
        .unwrap();
    assert_eq!(run.status.code(), Some(3));
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "seen");
    assert_eq!(String::from_utf8_lossy(&run.stderr).trim(), "wrong");
    fs::remove_file(folder.join("game.exe")).unwrap();
    let run = Command::new(&relay).output().unwrap();
    assert_eq!(run.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&run.stderr).contains("cannot run the program"));
    fs::remove_dir_all(&folder).unwrap();
}
