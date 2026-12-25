use std::path::{Path, PathBuf};
use std::time::Instant;

use tickora_core::input::log_of;
use tickora_core::save::file::write_beside_without_waiting;

use crate::behind::Behind;
use crate::report::tell;
use crate::session::{Summary, sidecar};

struct Piece {
    path: PathBuf,
    first: usize,
    events: usize,
    encoded: Vec<u8>,
    summary: String,
}

pub struct Recorder {
    path: PathBuf,
    given: usize,
    pub saved: Instant,
    reported: bool,
    writer: Behind<Piece, Result<(), String>>,
}

impl Recorder {
    pub fn new(path: PathBuf) -> Self {
        Recorder::writing_with(path, write_beside_without_waiting)
    }

    pub fn writing_with(
        path: PathBuf,
        mut write: impl FnMut(&Path, &[u8]) -> Result<(), String> + Send + 'static,
    ) -> Self {
        let mut whole = Vec::new();
        let writer = Behind::new(move |pieces: Vec<Piece>| {
            let mut results = Vec::new();
            let mut pieces = pieces.into_iter().peekable();
            while let Some(piece) = pieces.next() {
                if piece.first == 0 {
                    whole.clear();
                }
                whole.extend_from_slice(&piece.encoded);
                if pieces.peek().is_some_and(|next| next.path == piece.path) {
                    continue;
                }
                let written = write(&piece.path, &log_of(piece.events, &whole))
                    .and_then(|()| write(&sidecar(&piece.path), piece.summary.as_bytes()));
                results.push(written);
            }
            results
        });
        Recorder {
            path,
            given: 0,
            saved: Instant::now(),
            reported: false,
            writer,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn go_on_in(&mut self, path: PathBuf) {
        self.path = path;
        self.start_over();
    }

    pub fn start_over(&mut self) {
        self.given = 0;
    }

    pub fn save(&mut self, events: usize, encoded: &[u8], summary: &Summary) {
        self.saved = Instant::now();
        self.writer.give(Piece {
            path: self.path.clone(),
            first: self.given,
            events,
            encoded: encoded[self.given..].to_vec(),
            summary: summary.to_text(),
        });
        self.given = encoded.len();
        let said = self.writer.said();
        self.report(said);
    }

    fn report(&mut self, said: Vec<Result<(), String>>) {
        let error = said.into_iter().find_map(Result::err);
        if let (Some(error), false) = (error, self.reported) {
            self.reported = true;
            tell(format!("session not saved: {error}"));
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let said = self.writer.wait();
        self.report(said);
    }
}
