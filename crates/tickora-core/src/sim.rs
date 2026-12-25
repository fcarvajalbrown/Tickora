use crate::hash::StateHasher;
use crate::input::{InputEvent, InputLog};
use crate::rng::Rng;

pub trait Sim {
    type Input;

    fn step(&mut self, tick: u64, inputs: &[InputEvent<Self::Input>], rng: &mut Rng);

    fn hash_state(&self, hasher: &mut StateHasher);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayHash {
    pub ticks: u64,
    pub hash: u64,
}

pub struct Runner<S: Sim> {
    sim: S,
    rng: Rng,
    tick: u64,
    state_hash: u64,
    chain: StateHasher,
}

impl<S: Sim> Runner<S> {
    pub fn new(sim: S, seed: u64) -> Self {
        let mut runner = Self {
            sim,
            rng: Rng::from_seed(seed),
            tick: 0,
            state_hash: 0,
            chain: StateHasher::new(),
        };
        runner.finish_tick(0);
        runner
    }

    pub fn sim(&self) -> &S {
        &self.sim
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn replay_hash(&self) -> ReplayHash {
        ReplayHash {
            ticks: self.tick,
            hash: self.chain.finish(),
        }
    }

    pub fn state_hash(&self) -> u64 {
        self.state_hash
    }

    pub fn reseed_and_give_up_replay(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
    }

    pub fn step(&mut self, log: &InputLog<S::Input>) -> u64 {
        self.sim.step(self.tick, log.at(self.tick), &mut self.rng);
        self.finish_tick(self.tick + 1)
    }

    pub fn run(&mut self, log: &InputLog<S::Input>, ticks: u64) -> ReplayHash {
        self.run_with(log, ticks, |_, _| {})
    }

    pub fn run_with(
        &mut self,
        log: &InputLog<S::Input>,
        ticks: u64,
        mut on_tick: impl FnMut(u64, u64),
    ) -> ReplayHash {
        for _ in 0..ticks {
            let state_hash = self.step(log);
            on_tick(self.tick, state_hash);
        }
        self.replay_hash()
    }

    fn snapshot_hasher(&self) -> StateHasher {
        let mut hasher = StateHasher::new();
        let (state, increment) = self.rng.raw_parts();
        hasher.write_u64(state);
        hasher.write_u64(increment);
        self.sim.hash_state(&mut hasher);
        hasher
    }

    fn finish_tick(&mut self, tick: u64) -> u64 {
        let state_hash = self.snapshot_hasher().finish();
        self.tick = tick;
        self.state_hash = state_hash;
        self.chain.write_u64(tick);
        self.chain.write_u64(state_hash);
        state_hash
    }
}

pub fn first_divergence(a: &[u64], b: &[u64]) -> Option<usize> {
    let shared = a.len().min(b.len());
    (0..shared)
        .find(|&index| a[index] != b[index])
        .or((a.len() != b.len()).then_some(shared))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Glass {
        filled: u64,
        breaks_when_hashed: bool,
    }

    impl Sim for Glass {
        type Input = bool;

        fn step(&mut self, _: u64, inputs: &[InputEvent<bool>], _: &mut Rng) {
            self.filled += 1;
            assert!(!inputs.iter().any(|event| event.input), "it broke");
        }

        fn hash_state(&self, hasher: &mut StateHasher) {
            assert!(!self.breaks_when_hashed || self.filled < 4, "it broke");
            hasher.write_u64(self.filled);
        }
    }

    #[test]
    fn a_tick_that_breaks_leaves_the_hashes_of_the_last_whole_one() {
        for breaks_when_hashed in [false, true] {
            let glass = Glass {
                filled: 0,
                breaks_when_hashed,
            };
            let mut runner = Runner::new(glass, 1);
            let mut log = InputLog::new();
            log.push(3, !breaks_when_hashed);
            runner.run(&log, 3);
            let before = (runner.replay_hash(), runner.state_hash());
            let step = std::panic::AssertUnwindSafe(|| runner.step(&log));
            assert!(std::panic::catch_unwind(step).is_err());
            assert_eq!((runner.replay_hash(), runner.state_hash()), before);
            assert_eq!((runner.tick(), runner.sim().filled), (3, 4));
        }
    }

    #[test]
    fn first_divergence_finds_index_and_length_mismatch() {
        assert_eq!(first_divergence(&[1, 2, 3], &[1, 2, 3]), None);
        assert_eq!(first_divergence(&[1, 2, 3], &[1, 9, 3]), Some(1));
        assert_eq!(first_divergence(&[1, 2], &[1, 2, 3]), Some(2));
    }
}
