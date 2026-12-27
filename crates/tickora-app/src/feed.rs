use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use rtrb::{Consumer, Producer, RingBuffer};

use crate::sound::{LIMIT_MILLISECONDS, Ring, trim_towards};

const SECONDS_WAITING: usize = 1;
const LONGEST_BLOCK_SECONDS: usize = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    Frame([f32; 2]),
    EndOfBlock,
    Pause,
    Cut,
}

#[derive(Debug, Default)]
struct Seen {
    held: AtomicUsize,
    underruns: AtomicU64,
    dropped: AtomicU64,
}

#[derive(Debug)]
pub struct Feed {
    sends: Producer<Sent>,
    seen: Arc<Seen>,
    target: usize,
    room: usize,
    is_paused: bool,
    lost: u64,
}

#[derive(Debug)]
pub struct Playing {
    takes: Consumer<Sent>,
    seen: Arc<Seen>,
    block: Vec<[f32; 2]>,
    ring: Ring,
}

pub fn feed(rate: u32) -> (Feed, Playing) {
    let frames = rate as usize;
    let (sends, takes) = RingBuffer::new(frames * SECONDS_WAITING);
    let seen = Arc::new(Seen::default());
    let limit = frames * LIMIT_MILLISECONDS as usize / 1000;
    let longest_block = frames * LONGEST_BLOCK_SECONDS;
    let ring = Ring::with_room(rate, limit + longest_block);
    let feed = Feed {
        room: sends.slots(),
        sends,
        seen: Arc::clone(&seen),
        target: ring.target(),
        is_paused: false,
        lost: 0,
    };
    let playing = Playing {
        takes,
        seen,
        block: Vec::with_capacity(longest_block),
        ring,
    };
    (feed, playing)
}

impl Feed {
    pub fn push(&mut self, frames: &[[f32; 2]]) -> i64 {
        self.is_paused = false;
        if self.sends.slots() > frames.len() {
            for frame in frames {
                self.send(Sent::Frame(*frame));
            }
            self.send(Sent::EndOfBlock);
        } else {
            self.lost += frames.len() as u64;
        }
        trim_towards(self.target, self.waiting())
    }

    pub fn waiting(&self) -> usize {
        let sent = self.room - self.sends.slots();
        self.seen.held.load(Ordering::Relaxed) + sent
    }

    pub fn pause(&mut self) {
        if !self.is_paused {
            self.is_paused = self.send(Sent::Pause);
        }
    }

    pub fn cut(&mut self) {
        self.send(Sent::Cut);
    }

    pub fn underruns(&self) -> u64 {
        self.seen.underruns.load(Ordering::Relaxed)
    }

    pub fn dropped(&self) -> u64 {
        self.lost + self.seen.dropped.load(Ordering::Relaxed)
    }

    fn send(&mut self, sent: Sent) -> bool {
        self.sends.push(sent).is_ok()
    }
}

impl Playing {
    pub fn take_what_was_sent(&mut self) {
        while let Ok(sent) = self.takes.pop() {
            match sent {
                Sent::Frame(frame) if self.block.len() < self.block.capacity() => {
                    self.block.push(frame);
                }
                Sent::Frame(_) => {}
                Sent::EndOfBlock => {
                    self.ring.push(&self.block);
                    self.block.clear();
                }
                Sent::Pause => self.ring.pause(),
                Sent::Cut => self.ring.cut(),
            }
        }
    }

    pub fn pop(&mut self) -> [f32; 2] {
        self.ring.pop()
    }

    pub fn tell(&self) {
        self.seen.held.store(self.ring.len(), Ordering::Relaxed);
        let underruns = self.ring.underruns();
        self.seen.underruns.store(underruns, Ordering::Relaxed);
        let dropped = self.ring.dropped();
        self.seen.dropped.store(dropped, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1_000;

    fn play(playing: &mut Playing, count: usize) -> Vec<f32> {
        playing.take_what_was_sent();
        let heard = (0..count).map(|_| playing.pop()[0]).collect();
        playing.tell();
        heard
    }

    #[test]
    fn it_sounds_the_same_as_the_ring_it_feeds() {
        let mut ring = Ring::new(RATE);
        let (mut feed, mut playing) = feed(RATE);
        let mut frame = 0;
        for step in 0..200 {
            match step {
                50 | 51 => {
                    ring.pause();
                    feed.pause();
                }
                90 => {
                    ring.cut();
                    feed.cut();
                }
                _ => {
                    let block: Vec<[f32; 2]> = (0..15 + step % 5)
                        .map(|_| {
                            frame += 1;
                            [frame as f32; 2]
                        })
                        .collect();
                    ring.push(&block);
                    feed.push(&block);
                }
            }
            let wanted: Vec<f32> = (0..16).map(|_| ring.pop()[0]).collect();
            assert_eq!(play(&mut playing, 16), wanted, "{step}");
            assert_eq!(feed.underruns(), ring.underruns());
            assert_eq!(feed.dropped(), ring.dropped());
        }
    }

    #[test]
    fn the_audio_thread_never_needs_more_room_than_it_began_with() {
        let (mut feed, mut playing) = feed(RATE);
        let room = |playing: &Playing| (playing.block.capacity(), playing.ring.room());
        let before = room(&playing);
        for blocks in [1, 80, 3, 200] {
            for _ in 0..blocks {
                feed.push(&[[0.5; 2]; 17]);
            }
            play(&mut playing, 10);
        }
        feed.push(&[[0.5; 2]; 999]);
        feed.cut();
        play(&mut playing, 10);
        assert_eq!(room(&playing), before);
        assert!(feed.dropped() > 0);
    }

    #[test]
    fn what_waits_counts_for_the_pace() {
        let (mut feed, mut playing) = feed(RATE);
        assert_eq!(feed.push(&[[1.0; 2]; 49]), 0);
        play(&mut playing, 0);
        assert!(feed.push(&[[1.0; 2]; 20]) > 0);
        play(&mut playing, 60);
        assert!(feed.push(&[]) < 0);
    }
}
