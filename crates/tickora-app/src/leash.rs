use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::report::tell;

const TIME_TO_END: Duration = Duration::from_secs(5);
const NEVER_ENDED: i32 = 1;

#[derive(Clone, Debug, Default)]
pub struct Leash(Arc<AtomicBool>);

impl Leash {
    pub fn on_the_input() -> Leash {
        let leash = Leash::default();
        let far_end = leash.clone();
        std::thread::spawn(move || {
            far_end.wait_for(io::stdin().lock());
            std::thread::sleep(TIME_TO_END);
            tell("The game did not end when it was asked to.");
            std::process::exit(NEVER_ENDED);
        });
        leash
    }

    fn wait_for(&self, mut input: impl io::Read) {
        let _ = io::copy(&mut input, &mut io::sink());
        self.let_go();
    }

    pub fn let_go(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_let_go(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_does_not_let_go_but_the_end_does() {
        struct Watched<'a>(&'a Leash, usize);

        impl io::Read for Watched<'_> {
            fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
                assert!(!self.0.is_let_go());
                self.1 = self.1.saturating_sub(1);
                buffer[..self.1.min(1)].fill(b'x');
                Ok(self.1.min(1))
            }
        }

        let leash = Leash::default();
        leash.wait_for(Watched(&leash, 4));
        assert!(leash.is_let_go());
    }
}
