use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use tickora_project::Json;

use crate::wire::{member, number, object, text};

pub const LINK_FILE: &str = "work/editor/link.json";
const IGNORED: &str = ".gitignore";
const EVERYTHING: &str = "*\n";
const FORMAT: &str = "tickora-link 1";
const SECRET_BYTES: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkFile {
    pub port: u16,
    pub secret: String,
    pub process: u32,
}

impl LinkFile {
    pub fn place(root: &Path) -> PathBuf {
        root.join(LINK_FILE)
    }

    pub fn new(port: u16) -> Result<LinkFile, String> {
        let mut bytes = [0u8; SECRET_BYTES];
        getrandom::fill(&mut bytes)
            .map_err(|error| format!("the system gave no random bytes: {error}"))?;
        let secret = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(LinkFile {
            port,
            secret,
            process: std::process::id(),
        })
    }

    pub fn read(root: &Path) -> Result<Option<LinkFile>, String> {
        let path = LinkFile::place(root);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(format!("{} cannot be read: {error}", path.display())),
        };
        let unreadable = || format!("{} is not a link file", path.display());
        let json = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| Json::parse(text).ok())
            .ok_or_else(unreadable)?;
        let known = member(&json, "format").and_then(Json::text) == Some(FORMAT);
        let port = member(&json, "port").and_then(number);
        let port = port.and_then(|port| u16::try_from(port).ok());
        let secret = member(&json, "secret").and_then(Json::text);
        let process = member(&json, "process").and_then(number);
        let process = process.and_then(|process| u32::try_from(process).ok());
        match (known, port, secret, process) {
            (true, Some(port), Some(secret), Some(process)) => Ok(Some(LinkFile {
                port,
                secret: secret.to_string(),
                process,
            })),
            _ => Err(unreadable()),
        }
    }

    pub fn write(&self, root: &Path) -> Result<(), String> {
        let path = LinkFile::place(root);
        let failed =
            |error: std::io::Error| format!("{} cannot be written: {error}", path.display());
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(failed)?;
            let ignored = folder.join(IGNORED);
            if !ignored.exists() {
                fs::write(&ignored, EVERYTHING).map_err(failed)?;
            }
        }
        let _ = fs::remove_file(&path);
        let json = object(vec![
            ("format", text(FORMAT)),
            ("port", Json::Number(self.port.to_string())),
            ("process", Json::Number(self.process.to_string())),
            ("secret", text(&self.secret)),
        ]);
        let mut file = for_the_owner_alone(&path).map_err(failed)?;
        file.write_all(json.print().as_bytes()).map_err(failed)
    }

    pub fn remove(&self, root: &Path) {
        if LinkFile::read(root).ok().flatten().as_ref() == Some(self) {
            let _ = fs::remove_file(LinkFile::place(root));
        }
    }
}

#[cfg(unix)]
fn for_the_owner_alone(path: &Path) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true).mode(0o600).open(path)
}

#[cfg(not(unix))]
fn for_the_owner_alone(path: &Path) -> std::io::Result<fs::File> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true).open(path)
}
