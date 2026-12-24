use std::io::{self, Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::thread;

const FAILED: u8 = 1;

fn main() -> ExitCode {
    match relay() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("cannot run the program beside this one: {error}");
            ExitCode::from(FAILED)
        }
    }
}

fn relay() -> io::Result<u8> {
    let program = std::env::current_exe()?.with_extension("exe");
    let mut game = Command::new(program)
        .args(std::env::args_os().skip(1))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let errors = game.stderr.take();
    let errors = thread::spawn(move || pass_on(errors, io::stderr()));
    pass_on(game.stdout.take(), io::stdout());
    let _ = errors.join();
    let code = game.wait()?.code().unwrap_or(FAILED.into());
    Ok(u8::try_from(code).unwrap_or(FAILED))
}

fn pass_on(from: Option<impl Read>, mut to: impl Write) {
    let Some(mut from) = from else {
        return;
    };
    let mut bytes = [0; 4096];
    while let Ok(count @ 1..) = from.read(&mut bytes) {
        let _ = to.write_all(&bytes[..count]);
        let _ = to.flush();
    }
}
