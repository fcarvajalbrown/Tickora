use tickora_core::fx::Fx;

use crate::math::mul_fx;
use crate::mixer::UNITY;

pub const SHORTEST_RING_MS: u32 = 100;
pub const LONGEST_RING_MS: u32 = 20_000;
pub const LONGEST_DELAY_MS: u32 = 100;
pub const LONGEST_FADE_MS: u32 = 60_000;
pub const MOST_AMOUNT: Fx = Fx::from_int(4);

const COMBS: [u32; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const SPREADERS: [u32; 4] = [556, 441, 341, 225];
const OTHER_EAR: u32 = 23;
const TUNED_AT: u32 = 44_100;
const SHARE_BITS: u32 = 16;
const SHARE_ONE: i64 = 1 << SHARE_BITS;
const FINER_BITS: u32 = 4;
const MOST_DULL: f64 = 0.7;
const ROOMS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Echo {
    pub ring_ms: u32,
    pub dullness: Fx,
    pub amount: Fx,
    pub delay_ms: u32,
    pub fade_ms: u32,
}

impl Default for Echo {
    fn default() -> Echo {
        Echo {
            ring_ms: 1_500,
            dullness: Fx::from_ratio(3, 10),
            amount: Fx::from_ratio(35, 100),
            delay_ms: 10,
            fade_ms: 1_000,
        }
    }
}

impl Echo {
    fn within_limits(self) -> Echo {
        Echo {
            ring_ms: self.ring_ms.clamp(SHORTEST_RING_MS, LONGEST_RING_MS),
            dullness: self.dullness.clamp(Fx::ZERO, Fx::ONE),
            amount: self.amount.clamp(Fx::ZERO, MOST_AMOUNT),
            delay_ms: self.delay_ms.min(LONGEST_DELAY_MS),
            fade_ms: self.fade_ms.min(LONGEST_FADE_MS),
        }
    }
}

fn towards_silence(product: i64) -> i64 {
    product / SHARE_ONE
}

fn stored(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn share(value: f64) -> i64 {
    (value * SHARE_ONE as f64) as i64
}

fn at_rate(tuned: u32, rate: u32) -> usize {
    (u64::from(tuned) * u64::from(rate) / u64::from(TUNED_AT)).max(1) as usize
}

#[derive(Clone, Debug)]
struct Line {
    samples: Box<[i32]>,
    length: usize,
    at: usize,
}

impl Line {
    fn new(length: usize) -> Line {
        Line {
            samples: vec![0; length.max(1)].into(),
            length: length.max(1),
            at: 0,
        }
    }

    fn oldest(&self) -> i64 {
        i64::from(self.samples[self.at])
    }

    fn put(&mut self, value: i64) {
        self.samples[self.at] = stored(value);
        self.at += 1;
        if self.at == self.length {
            self.at = 0;
        }
    }

    fn silence(&mut self) {
        self.samples.fill(0);
        self.at = 0;
    }
}

#[derive(Clone, Debug)]
struct Comb {
    line: Line,
    takes: i64,
    keeps: i64,
    dull: i64,
    held: i64,
}

impl Comb {
    fn new(length: usize) -> Comb {
        Comb {
            line: Line::new(length),
            takes: 0,
            keeps: 0,
            dull: 0,
            held: 0,
        }
    }

    fn tune(&mut self, echo: &Echo, rate: u32) {
        let seconds = f64::from(echo.ring_ms) / 1000.0;
        let turns = self.line.length as f64 / (seconds * f64::from(rate));
        let keeps = libm::pow(10.0, -3.0 * turns);
        let voices = COMBS.len() as f64;
        self.keeps = share(keeps);
        self.takes = share(libm::sqrt((1.0 - keeps * keeps) / voices));
        self.dull = share(echo.dullness.raw() as f64 / UNITY as f64 * MOST_DULL);
        self.held = 0;
        self.line.silence();
    }

    fn next(&mut self, input: i64) -> i64 {
        let out = self.line.oldest();
        self.held = towards_silence(out * (SHARE_ONE - self.dull) + self.held * self.dull);
        self.line
            .put(towards_silence(input * self.takes) + towards_silence(self.held * self.keeps));
        out
    }
}

fn spread(line: &mut Line, input: i64) -> i64 {
    let old = line.oldest();
    let kept = input + old / 2;
    line.put(kept);
    old - kept / 2
}

#[derive(Clone, Debug)]
struct Ear {
    combs: [Comb; COMBS.len()],
    spreaders: [Line; SPREADERS.len()],
}

impl Ear {
    fn new(apart: u32, rate: u32) -> Ear {
        Ear {
            combs: COMBS.map(|tuned| Comb::new(at_rate(tuned + apart, rate))),
            spreaders: SPREADERS.map(|tuned| Line::new(at_rate(tuned + apart, rate))),
        }
    }

    fn tune(&mut self, echo: &Echo, rate: u32) {
        for comb in &mut self.combs {
            comb.tune(echo, rate);
        }
        for line in &mut self.spreaders {
            line.silence();
        }
    }

    fn next(&mut self, input: i64) -> i64 {
        let ringing: i64 = self.combs.iter_mut().map(|comb| comb.next(input)).sum();
        self.spreaders
            .iter_mut()
            .fold(ringing, |value, line| spread(line, value))
    }
}

#[derive(Clone, Debug)]
struct Room {
    echo: Option<Echo>,
    gain: i64,
    amount: i64,
    delay: Line,
    ears: [Ear; 2],
}

impl Room {
    fn new(rate: u32) -> Room {
        let delay = u64::from(LONGEST_DELAY_MS) * u64::from(rate) / 1000;
        Room {
            echo: None,
            gain: 0,
            amount: 0,
            delay: Line::new(delay as usize),
            ears: [Ear::new(0, rate), Ear::new(OTHER_EAR, rate)],
        }
    }

    fn become_like(&mut self, echo: &Echo, rate: u32) {
        let delay = u64::from(echo.delay_ms) * u64::from(rate) / 1000;
        self.echo = Some(*echo);
        self.gain = 0;
        self.amount = echo.amount.raw();
        self.delay.silence();
        self.delay.length = (delay as usize).clamp(1, self.delay.samples.len());
        for ear in &mut self.ears {
            ear.tune(echo, rate);
        }
    }

    fn ring(&mut self, sent: &[i64], from: i64, into: &mut [[i64; 2]]) {
        let count = sent.len() as i64;
        for (index, (sent, frame)) in sent.iter().zip(into).enumerate() {
            let gain = from + (self.gain - from) * (index as i64 + 1) / count;
            let input = self.delay.oldest();
            self.delay.put(sent << FINER_BITS);
            for (ear, side) in self.ears.iter_mut().zip(frame) {
                let heard = mul_fx(ear.next(input), gain) / (1 << FINER_BITS);
                *side += mul_fx(heard, self.amount);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Echoes {
    rooms: [Room; ROOMS],
    wanted: Option<Echo>,
    fade_ms: u32,
    has_begun: bool,
    rate: u32,
    sent: Box<[i64]>,
}

impl Echoes {
    pub(crate) fn new(rate: u32, samples: usize) -> Echoes {
        Echoes {
            rooms: [Room::new(rate), Room::new(rate)],
            wanted: None,
            fade_ms: 0,
            has_begun: false,
            rate,
            sent: vec![0; samples].into(),
        }
    }

    pub(crate) fn listen_in(&mut self, echo: Option<Echo>) -> bool {
        let wanted = echo.map(Echo::within_limits);
        if wanted != self.wanted {
            self.fade_ms = wanted.or(self.wanted).map_or(0, |it| it.fade_ms);
            self.wanted = wanted;
        }
        let is_there = self.rooms.iter().any(|room| room.echo == wanted);
        if let Some(echo) = wanted.filter(|_| !is_there) {
            let free = self.rooms.iter_mut().find(|room| room.echo.is_none());
            if let Some(room) = free {
                room.become_like(&echo, self.rate);
            }
        }
        let is_heard = self.rooms.iter().any(|room| room.echo.is_some());
        if is_heard {
            self.sent.fill(0);
        }
        is_heard
    }

    pub(crate) fn send(&mut self, index: usize, value: i64) {
        self.sent[index] += value;
    }

    fn step(&self) -> i64 {
        if !self.has_begun {
            return UNITY;
        }
        let samples = u64::from(self.fade_ms) * u64::from(self.rate) / 1000;
        let blocks = samples.div_ceil(self.sent.len().max(1) as u64).max(1);
        (UNITY + blocks as i64 - 1) / blocks as i64
    }

    pub(crate) fn ring_into(&mut self, into: &mut [[i64; 2]]) {
        let step = self.step();
        self.has_begun = true;
        for room in &mut self.rooms {
            if room.echo.is_none() {
                continue;
            }
            let stays = room.echo == self.wanted;
            let from = room.gain;
            room.gain = if stays {
                (from + step).min(UNITY)
            } else {
                (from - step).max(0)
            };
            room.ring(&self.sent, from, into);
            if room.gain == 0 {
                room.echo = None;
            }
        }
    }
}

pub(crate) fn carried(distance_gain: i64) -> i64 {
    2 * distance_gain - mul_fx(distance_gain, distance_gain)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    const BLOCK: usize = 800;

    fn blocks(echoes: &mut Echoes, echo: Option<Echo>, sent: i64, count: usize) -> Vec<[i64; 2]> {
        let mut heard = Vec::new();
        for _ in 0..count {
            let mut frames = vec![[0; 2]; BLOCK];
            if echoes.listen_in(echo) {
                for index in 0..BLOCK {
                    echoes.send(index, sent);
                }
            }
            echoes.ring_into(&mut frames);
            heard.extend(frames);
        }
        heard
    }

    #[test]
    fn a_ring_ends_in_complete_silence() {
        let mut echoes = Echoes::new(RATE, BLOCK);
        let echo = Echo {
            ring_ms: 500,
            ..Echo::default()
        };
        let loud = blocks(&mut echoes, Some(echo), 8_000_000, 30);
        assert!(loud.iter().any(|frame| frame[0].abs() > 100_000));
        let quiet = blocks(&mut echoes, Some(echo), 0, 180);
        assert!(quiet[quiet.len() - BLOCK..].iter().all(|it| *it == [0; 2]));
    }

    #[test]
    fn the_longest_ring_never_grows_and_never_overflows() {
        let echo = Echo {
            ring_ms: u32::MAX,
            dullness: Fx::ZERO,
            amount: Fx::ONE,
            delay_ms: u32::MAX,
            fade_ms: 0,
        };
        let mut flooded = Echoes::new(RATE, BLOCK);
        let heard = blocks(&mut flooded, Some(echo), 1 << 40, 120);
        let most = i64::from(i32::MAX) * 8 * 8;
        assert!(heard.iter().flatten().all(|side| side.abs() < most));
        let mut echoes = Echoes::new(RATE, BLOCK);
        blocks(&mut echoes, Some(echo), 1 << 18, 120);
        let peak = |frames: &[[i64; 2]]| frames.iter().flatten().map(|it| it.abs()).max();
        let after = blocks(&mut echoes, Some(echo), 0, 240);
        assert!(peak(&after[after.len() - BLOCK..]) < peak(&after[8 * BLOCK..9 * BLOCK]));
    }

    #[test]
    fn nothing_is_computed_once_the_last_room_has_faded() {
        let mut echoes = Echoes::new(RATE, BLOCK);
        let echo = Echo {
            fade_ms: 100,
            ..Echo::default()
        };
        blocks(&mut echoes, Some(echo), 1_000_000, 10);
        assert!(echoes.listen_in(None));
        blocks(&mut echoes, None, 0, 6);
        assert!(!echoes.listen_in(None));
    }

    #[test]
    fn a_third_room_waits_until_one_of_the_two_has_faded() {
        let mut echoes = Echoes::new(RATE, BLOCK);
        let room = |ring_ms| {
            Some(Echo {
                ring_ms,
                fade_ms: 100,
                ..Echo::default()
            })
        };
        blocks(&mut echoes, room(500), 0, 10);
        blocks(&mut echoes, room(1_000), 0, 2);
        blocks(&mut echoes, room(2_000), 0, 1);
        assert!(echoes.rooms.iter().all(|it| it.echo != echoes.wanted));
        blocks(&mut echoes, room(2_000), 0, 20);
        let gains = echoes.rooms.iter().map(|it| (it.echo, it.gain));
        let gains: Vec<(Option<u32>, i64)> = gains
            .map(|(echo, gain)| (echo.map(|it| it.ring_ms), gain))
            .collect();
        assert!(gains.contains(&(Some(2_000), UNITY)), "{gains:?}");
        assert!(gains.contains(&(None, 0)), "{gains:?}");
    }

    #[test]
    fn what_is_far_away_is_mostly_echo_and_what_is_out_of_reach_is_silent() {
        assert_eq!(carried(UNITY), UNITY);
        assert_eq!(carried(0), 0);
        assert_eq!(carried(UNITY / 4), UNITY * 7 / 16);
    }
}
