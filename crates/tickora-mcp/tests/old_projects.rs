mod support;

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use support::{Client, Era, Folder};

const SERVER: &str = env!("CARGO_BIN_EXE_tickora-mcp");
const CELLAR: &str = "levels/cellar.level.json";

fn repository(part: &str) -> PathBuf {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"));
    crates.join("../..").join(part)
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_all(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

fn open(client: &mut Client, arguments: Value) -> Value {
    client.call(Era::Modern, "tickora_open_project", arguments)
}

fn refused(result: &Value) -> &str {
    assert_eq!(result["isError"], true, "{result}");
    result["content"][0]["text"].as_str().unwrap()
}

#[test]
fn an_agent_sees_the_list_first_and_converts_when_it_says_so() {
    let folder = Folder::new("old-project");
    let root = folder.path();
    copy_all(&repository("crates/tickora-project/tests/old/last"), &root);
    copy_all(
        &repository("templates/starter/assets/meshes"),
        &root.join("assets/meshes"),
    );
    let read = || fs::read_to_string(root.join(CELLAR)).unwrap();
    let before = read();
    let mut client = Client::start(SERVER, &[], &root);

    let result = open(&mut client, json!({}));
    let told = refused(&result);
    assert!(told.contains("tiles-abqy") && told.contains("convert true"));
    assert_eq!(read(), before);
    assert!(!root.join("work").exists());
    let result = open(&mut client, json!({ "create": "New", "convert": true }));
    assert!(refused(&result).contains("create makes a new one"));

    let result = open(&mut client, json!({ "convert": true }));
    assert_eq!(result["isError"], false, "{result}");
    let opened = &result["structuredContent"];
    let converted = &opened["converted"];
    assert_eq!(converted["files"], json!([CELLAR]));
    assert_eq!(converted["changes"].as_array().unwrap().len(), 3);
    assert_eq!(opened["unsaved"], json!([]));
    assert_ne!(read(), before);
    let kept = root.join("work/editor/backups");
    let kept = kept.join(converted["backup"].as_str().unwrap());
    assert_eq!(fs::read_to_string(kept.join(CELLAR)).unwrap(), before);

    let result = open(&mut client, json!({ "convert": true }));
    assert_eq!(result["isError"], false, "{result}");
    assert!(result["structuredContent"].get("converted").is_none());
    assert!(client.finish().success());
}

#[test]
fn a_project_of_a_newer_engine_is_refused_even_with_convert() {
    let folder = Folder::new("newer-project");
    let root = folder.path();
    copy_all(&repository("crates/tickora-project/tests/old/first"), &root);
    let about = r#"{"format": "tickora-project 1", "name": "Later"}"#;
    fs::write(root.join("tickora.json"), about).unwrap();
    let mut client = Client::start(SERVER, &[], &root);
    let result = open(&mut client, json!({ "convert": true }));
    assert!(refused(&result).contains("a newer Tickora made this project"));
    assert_eq!(
        fs::read_to_string(root.join("tickora.json")).unwrap(),
        about
    );
    assert!(!root.join("work").exists());
    assert!(client.finish().success());
}
