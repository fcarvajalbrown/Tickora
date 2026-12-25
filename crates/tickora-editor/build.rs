use std::process::Command;
use std::{env, io};

const ICON: &str = "../../assets/brand/tickora.ico";
const UNKNOWN: &str = "unknown";

fn said(program: &str, words: &[&str]) -> Option<String> {
    let output = Command::new(program).args(words).output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (output.status.success() && !text.is_empty()).then_some(text)
}

fn main() -> io::Result<()> {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={ICON}");
    for name in ["HEAD", "logs/HEAD"] {
        if let Some(file) = said("git", &["rev-parse", "--git-path", name]) {
            println!("cargo::rerun-if-changed={file}");
        }
    }
    let commit = said("git", &["rev-parse", "--short=12", "HEAD"]);
    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let rust = said(&rustc, &["--version"]);
    println!(
        "cargo::rustc-env=TICKORA_COMMIT={}",
        commit.as_deref().unwrap_or(UNKNOWN)
    );
    println!(
        "cargo::rustc-env=TICKORA_RUST={}",
        rust.as_deref().unwrap_or(UNKNOWN)
    );
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon(ICON)
            .compile()?;
    }
    Ok(())
}
