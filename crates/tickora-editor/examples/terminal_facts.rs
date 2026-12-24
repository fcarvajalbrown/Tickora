use std::time::{Duration, Instant};

use tickora_editor::terminal::session::{Session, Size};
use tickora_editor::terminal::shells::local;

fn wait(session: &Session, seconds: f64) {
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(20));
        session.take_news();
    }
}

fn main() {
    let folder = std::env::current_dir().unwrap();
    for shell in local() {
        println!("== {} {:?}", shell.name, shell.program);
        let start = Instant::now();
        let session = Session::start(&shell, &folder, Size::new(100, 20), || {}).unwrap();
        println!("started in {:?}", start.elapsed());
        wait(&session, 4.0);
        session.write(b"echo tickora_works\r".to_vec());
        wait(&session, 1.0);
        println!("idle processes {:?}", session.processes());
        if shell.name == "Git Bash" {
            let line = "printf '\\e[?1000h\\e[?1006h\\e[?2004h\\e[?1049h'; cat -v\r";
            session.write(line.as_bytes().to_vec());
            wait(&session, 1.5);
            println!("mode {:?}", session.term().lock().mode());
            println!("busy {:?}", session.processes());
            session
                .write(b"\x1b[<0;5;5M\x1b[<0;5;5m\x1b[200~hi\x1b[201~\x1bOA\x1b[1;5C\n".to_vec());
            wait(&session, 1.0);
        }
        let term = session.term().lock();
        let palette = tickora_editor::terminal::palette::Palette::default();
        println!(
            "{}",
            tickora_editor::terminal::screen::Screen::read(&term, &palette).text()
        );
        println!("title {:?}", session.title());
        drop(term);
        let mut session = session;
        let start = Instant::now();
        session.end();
        println!(
            "gone {} in {:?}",
            session.wait_until_gone(Duration::from_secs(5)),
            start.elapsed()
        );
    }
}
