use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use tickora_app::session::{Summary, sidecar};
use tickora_core::path::AssetPath;
use tickora_project::Author;

use crate::game::LinkedGame;
use crate::open::OpenProject;
use crate::play::{End, Handover, SESSION};

pub const AS_THE_GAME: &str = "--game";
pub const OUTPUT: &str = "output.txt";
pub const LOOKED_AT_EVERY: Duration = Duration::from_millis(100);
const TIME_TO_END: Duration = Duration::from_secs(3);
const DETAILS: &str = "Details: ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    InAWindow,
    Unseen { ticks: u64 },
}

pub struct Apart {
    child: Child,
    leash: Option<ChildStdin>,
    by: Author,
    file: AssetPath,
    folder: PathBuf,
    asked_to_end: Option<Instant>,
    was_killed: bool,
}

fn command(program: &Path, handover: &Handover, seed: u64, by: Author, shown: Shown) -> Command {
    let mut command = Command::new(program);
    command
        .arg(AS_THE_GAME)
        .arg("--project")
        .arg(&handover.folder)
        .arg("--data")
        .arg(&handover.folder)
        .arg("--start")
        .arg(&handover.start)
        .arg("--seed")
        .arg(seed.to_string())
        .arg("--record")
        .arg(handover.folder.join(SESSION))
        .arg("--until-input-ends");
    if by == Author::Agent {
        command.arg("--in-background");
    }
    if let Shown::Unseen { ticks } = shown {
        command
            .arg("--headless")
            .arg("--ticks")
            .arg(ticks.to_string());
    }
    command
}

#[cfg(windows)]
fn without_a_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    const WITHOUT_A_CONSOLE: u32 = 0x0800_0000;
    command.creation_flags(WITHOUT_A_CONSOLE);
}

#[cfg(not(windows))]
fn without_a_console(_: &mut Command) {}

fn reason(output: &str, status: ExitStatus) -> String {
    let after_details = output.rsplit_once(DETAILS).map(|(_, details)| details);
    let last_line = || output.lines().rfind(|line| !line.trim().is_empty());
    let words = after_details.or_else(last_line).unwrap_or_default().trim();
    if words.is_empty() {
        format!("it ended with {status}")
    } else {
        words.to_string()
    }
}

impl Apart {
    pub(crate) fn begin(
        game: &LinkedGame,
        project: &OpenProject,
        file: &AssetPath,
        seed: u64,
        by: Author,
        shown: Shown,
    ) -> Result<Apart, String> {
        let handover = Handover::write(project, file)?;
        let program = game.program();
        let failed =
            |error: std::io::Error| format!("{} cannot be started: {error}", program.display());
        let output = File::create(handover.folder.join(OUTPUT)).map_err(failed)?;
        let mut command = command(program, &handover, seed, by, shown);
        without_a_console(&mut command);
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(output.try_clone().map_err(failed)?)
            .stderr(output)
            .spawn()
            .map_err(failed)?;
        Ok(Apart {
            leash: child.stdin.take(),
            child,
            by,
            file: handover.file,
            folder: handover.folder,
            asked_to_end: None,
            was_killed: false,
        })
    }

    pub fn by(&self) -> Author {
        self.by
    }

    pub fn file(&self) -> &AssetPath {
        &self.file
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn is_ending(&self) -> bool {
        self.asked_to_end.is_some()
    }

    pub(crate) fn ask_to_end(&mut self) {
        self.leash = None;
        self.asked_to_end.get_or_insert_with(Instant::now);
    }

    pub(crate) fn step(&mut self) -> Option<End> {
        match self.child.try_wait() {
            Ok(Some(status)) => Some(self.end(status)),
            Ok(None) => {
                let too_late = self
                    .asked_to_end
                    .is_some_and(|asked| asked.elapsed() >= TIME_TO_END);
                if too_late && !self.was_killed {
                    self.was_killed = self.child.kill().is_ok();
                }
                None
            }
            Err(error) => Some(End::Broken(format!("it cannot be watched: {error}"))),
        }
    }

    fn end(&self, status: ExitStatus) -> End {
        if self.was_killed {
            End::Broken("it did not stop when asked and was ended".to_string())
        } else if status.success() {
            End::Stopped
        } else {
            let output = std::fs::read(self.folder.join(OUTPUT)).unwrap_or_default();
            End::Broken(reason(&String::from_utf8_lossy(&output), status))
        }
    }

    pub(crate) fn ticks(&self) -> u64 {
        std::fs::read_to_string(sidecar(&self.folder.join(SESSION)))
            .ok()
            .and_then(|text| Summary::parse(&text).ok())
            .map_or(0, |summary| summary.ticks)
    }
}

impl Drop for Apart {
    fn drop(&mut self) {
        self.ask_to_end();
        let last = Instant::now() + 2 * TIME_TO_END;
        while self.step().is_none() && Instant::now() < last {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(by: Author, shown: Shown) -> Vec<String> {
        let handover = Handover {
            file: AssetPath::new("levels/hall.level.json").unwrap(),
            start: "hall".to_string(),
            folder: PathBuf::from("a b"),
        };
        let command = command(Path::new("game"), &handover, 7, by, shown);
        let words = command.get_args().map(|word| word.to_str().unwrap());
        words.map(|word| word.replace('\\', "/")).collect()
    }

    #[test]
    fn a_window_is_asked_for_only_by_leaving_headless_out() {
        let window = given(Author::Person, Shown::InAWindow);
        let expected = [
            "--game",
            "--project",
            "a b",
            "--data",
            "a b",
            "--start",
            "hall",
            "--seed",
            "7",
            "--record",
            "a b/session.tkil",
            "--until-input-ends",
        ];
        assert_eq!(window, expected);
        let unseen = given(Author::Person, Shown::Unseen { ticks: 90 });
        assert_eq!(unseen[..window.len()], window);
        assert_eq!(unseen[window.len()..], ["--headless", "--ticks", "90"]);
        let by_the_agent = given(Author::Agent, Shown::InAWindow);
        assert_eq!(by_the_agent[..window.len()], window);
        assert_eq!(by_the_agent[window.len()..], ["--in-background"]);
        let offers = tickora_app::options::Offers {
            menu: false,
            project: true,
        };
        let read = |words: Vec<String>| {
            tickora_app::options::parse(words.into_iter().skip(1), offers).unwrap()
        };
        assert!(read(by_the_agent).in_background);
        let options = read(window);
        assert!(
            !options.in_background
                && !options.headless
                && options.until_input_ends
                && options.seed == Some(7)
        );
    }

    #[test]
    fn the_reason_is_what_the_game_said_last() {
        let status = ExitStatus::default();
        let says = |output| reason(output, status);
        assert_eq!(
            says("a\nDetails: the floor (a.rs:1:2)\n"),
            "the floor (a.rs:1:2)"
        );
        assert_eq!(says("session x\nno such level\n\n"), "no such level");
        assert!(says("").starts_with("it ended with"), "{}", says(""));
    }
}
