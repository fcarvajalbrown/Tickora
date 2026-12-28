#![allow(dead_code)]

pub mod fuzz;
pub mod schema;

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub const TIME_LIMIT: Duration = Duration::from_secs(120);

pub struct Folder {
    outer: PathBuf,
}

impl Folder {
    pub fn new(name: &str) -> Self {
        let outer = std::env::temp_dir().join(format!("tickora-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&outer);
        fs::create_dir_all(outer.join("inside")).unwrap();
        Folder { outer }
    }

    pub fn path(&self) -> PathBuf {
        self.outer.join("inside")
    }

    pub fn assert_nothing_escaped(&self) {
        let found: Vec<_> = fs::read_dir(&self.outer)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(found, ["inside"]);
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.outer);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Era {
    Modern,
    Legacy(&'static str),
}

pub struct Client {
    server: Child,
    stdin: Option<ChildStdin>,
    replies: Receiver<String>,
    deadline: Instant,
    next_id: u64,
}

impl Client {
    pub fn start(binary: &str, args: &[&str], folder: &Path) -> Self {
        Client::start_for_a_person(binary, args, folder, &folder.join("nobody"))
    }

    pub fn start_for_a_person(binary: &str, args: &[&str], folder: &Path, data: &Path) -> Self {
        let mut server = Command::new(binary)
            .args(args)
            .current_dir(folder)
            .env("LOCALAPPDATA", data)
            .env("XDG_DATA_HOME", data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = server.stdin.take();
        let stdout = server.stdout.take().unwrap();
        let (sender, replies) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Client {
            server,
            stdin,
            replies,
            deadline: Instant::now() + TIME_LIMIT,
            next_id: 0,
        }
    }

    pub fn extend_time_limit(&mut self) {
        self.deadline = Instant::now() + TIME_LIMIT;
    }

    pub fn send(&mut self, line: &[u8]) {
        let stdin = self.stdin.as_mut().unwrap();
        stdin.write_all(line).unwrap();
        stdin.write_all(b"\n").unwrap();
        stdin.flush().unwrap();
    }

    pub fn receive(&mut self) -> Result<Value, String> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        let line = self
            .replies
            .recv_timeout(left)
            .map_err(|e| format!("no reply from the server: {e}"))?;
        serde_json::from_str(&line).map_err(|e| format!("the reply {line:?} is not JSON: {e}"))
    }

    pub fn request(&mut self, era: Era, method: &str, mut params: Value) -> Value {
        if era == Era::Modern {
            params["_meta"] = modern_meta();
        }
        let id = self.next_id;
        self.next_id += 1;
        let line = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.send(line.to_string().as_bytes());
        let reply = self.receive().unwrap();
        assert_eq!(reply["id"], id, "{reply}");
        assert!(reply.get("error").is_none(), "{reply}");
        reply["result"].clone()
    }

    pub fn open(&mut self, era: Era) -> Value {
        match era {
            Era::Modern => self.request(era, "server/discover", json!({})),
            Era::Legacy(version) => {
                let result = self.request(
                    era,
                    "initialize",
                    json!({
                        "protocolVersion": version,
                        "capabilities": {},
                        "clientInfo": { "name": "test", "version": "0" },
                    }),
                );
                self.send(br#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
                result
            }
        }
    }

    pub fn call(&mut self, era: Era, tool: &str, arguments: Value) -> Value {
        self.request(
            era,
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        )
    }

    pub fn finish(mut self) -> ExitStatus {
        drop(self.stdin.take());
        loop {
            if let Some(status) = self.server.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < self.deadline, "the server did not stop");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

pub fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "test", "version": "0" },
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

pub fn handshake(binary: &str, args: &[&str], host: &str) {
    for era in [Era::Legacy("2025-11-25"), Era::Modern] {
        let folder = Folder::new(&format!("handshake-{host}"));
        let mut client = Client::start(binary, args, &folder.path());
        let opened = client.open(era);
        assert!(opened["capabilities"]["tools"].is_object(), "{opened}");
        match era {
            Era::Modern => assert_eq!(opened["supportedVersions"], json!(["2026-07-28"])),
            Era::Legacy(version) => assert_eq!(opened["protocolVersion"], version),
        }
        let listed = client.request(era, "tools/list", json!({}));
        assert!(listed["tools"].as_array().unwrap().len() >= 12);
        let result = client.call(era, "tickora_state_hash", json!({}));
        assert_eq!(result["isError"], false, "{result}");
        assert_eq!(result["structuredContent"]["host"], host);
        assert_eq!(result["structuredContent"]["tick"], 0);
        assert!(client.finish().success());
    }
}
