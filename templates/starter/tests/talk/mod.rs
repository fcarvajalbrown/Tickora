use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};
use starter_game::level::home;

const SERVER: &str = env!("CARGO_BIN_EXE_starter-game-mcp");
const NOT_COPIED: [&str; 3] = ["target", "work", ".git"];

pub struct Copy(pub PathBuf);

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn copy_all(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let (name, path) = (entry.file_name(), entry.path());
        if NOT_COPIED.iter().any(|skipped| name == *skipped) {
            continue;
        }
        if path.is_dir() {
            copy_all(&path, &to.join(name));
        } else {
            fs::copy(&path, to.join(name)).unwrap();
        }
    }
}

pub struct Agent {
    server: Child,
    asks: ChildStdin,
    answers: BufReader<ChildStdout>,
}

impl Agent {
    pub fn start(folder: &Path) -> Agent {
        let mut server = Command::new(SERVER)
            .current_dir(folder)
            .env("CARGO_MANIFEST_DIR", folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let asks = server.stdin.take().unwrap();
        let answers = BufReader::new(server.stdout.take().unwrap());
        Agent {
            server,
            asks,
            answers,
        }
    }

    pub fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let meta = json!({
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        let params = json!({ "name": tool, "arguments": arguments, "_meta": meta });
        let line = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
        writeln!(self.asks, "{line}").unwrap();
        self.asks.flush().unwrap();
        let mut answer = String::new();
        self.answers.read_line(&mut answer).unwrap();
        let answer: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["result"]["isError"], false, "{tool}: {answer}");
        answer["result"]["structuredContent"].clone()
    }
}

impl Drop for Agent {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

pub fn a_copy_of_the_game(name: &str) -> Copy {
    let name = format!("starter-game-{name}-{}", std::process::id());
    let game = Copy(std::env::temp_dir().join(name));
    copy_all(&home(), &game.0);
    game
}
