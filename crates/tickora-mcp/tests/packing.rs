mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::{Client, Era, Folder};

const SERVER: &str = env!("CARGO_BIN_EXE_tickora-mcp");
const ENDS_WITHIN: Duration = Duration::from_secs(30);
const WITH_AN_ACCENT: &str = "Chifl\u{f3}n";
const IN_OTHER_LETTERS: &str = "\u{428}\u{430}\u{445}\u{442}\u{430}";
const PACKS_WHEN_TOLD: &str = r#"
import pathlib, sys, time
game = pathlib.Path(sys.argv[1])
with open(game / "runs.txt", "a") as runs:
    runs.write("run\n")
while not (game / "go").exists():
    time.sleep(0.02)
print(game / "archive.zip")
"#;

struct Agent(Client);

impl Agent {
    fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, String> {
        let result = self.0.call(Era::Modern, tool, arguments);
        if result["isError"] == json!(true) {
            return Err(result["content"][0]["text"].to_string());
        }
        Ok(result["structuredContent"].clone())
    }

    fn opens(&mut self, game: &str) {
        self.call("tickora_open_project", json!({ "path": game }))
            .unwrap();
    }

    fn packs(&mut self) -> Result<Value, String> {
        self.call("tickora_package", json!({ "wait_seconds": 0 }))
    }

    fn packs_to_the_end(&mut self) -> String {
        let began = Instant::now();
        loop {
            match self.packs() {
                Ok(told) if told["state"] == "done" => {
                    return told["archive"].as_str().unwrap().to_string();
                }
                Ok(_) => {}
                Err(why) => assert!(why.contains("still being packed"), "{why}"),
            }
            assert!(began.elapsed() < ENDS_WITHIN, "the package never ends");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn imitated_engine(folder: &Path) -> PathBuf {
    let engine = folder.join("engine");
    for (file, text) in [
        ("Cargo.lock", ""),
        ("templates/starter/Cargo.toml", ""),
        ("tools/package/package.py", PACKS_WHEN_TOLD),
    ] {
        let path = engine.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    engine
}

#[test]
fn a_finished_package_waits_for_its_own_game_and_holds_up_no_other() {
    let folder = Folder::new("packs-two");
    imitated_engine(&folder.path());
    let mut agent = Agent(Client::start(SERVER, &[], &folder.path()));
    let games = [WITH_AN_ACCENT, IN_OTHER_LETTERS];
    let inside = |game: &str, file: &str| folder.path().join(game).join(file);
    for game in games {
        let create = json!({ "path": game, "create": "Well" });
        agent.call("tickora_open_project", create).unwrap();
        agent.call("tickora_save_project", json!({})).unwrap();
        let manifest = "tickora-app = { path = \"../engine/crates/tickora-app\" }\n";
        fs::write(inside(game, "Cargo.toml"), manifest).unwrap();
    }
    let [first, second] = games;
    agent.opens(first);
    assert_eq!(agent.packs().unwrap()["state"], "building");
    agent.opens(second);
    let refused = agent.packs().unwrap_err();
    assert!(refused.contains("still being packed"), "{refused}");

    for game in games {
        fs::write(inside(game, "go"), "").unwrap();
    }
    let archive = agent.packs_to_the_end();
    assert!(
        archive.ends_with(&format!("{second}/archive.zip")),
        "{archive}"
    );
    agent.opens(first);
    let archive = agent.packs_to_the_end();
    assert!(
        archive.ends_with(&format!("{first}/archive.zip")),
        "{archive}"
    );
    let runs = fs::read_to_string(inside(first, "runs.txt")).unwrap();
    assert_eq!(runs.lines().count(), 1);
}
