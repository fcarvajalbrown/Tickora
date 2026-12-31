use crate::hash::StateHasher;
use crate::input::{InputCodec, InputEvent, InputLog};
use crate::rng::Rng;
use crate::save::{PROGRESS, Parts, Save, SaveError};

const DICE: &str = "dice";
const BEGAN_AT: &str = "began_at";
const ANOTHER_STATE: &str = "it comes back in another state than it was saved in";

pub trait Sim {
    type Input;

    fn step(&mut self, tick: u64, inputs: &[InputEvent<Self::Input>], rng: &mut Rng);

    fn hash_state(&self, hasher: &mut StateHasher);

    fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError>;

    fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError>;

    fn progress(&self) -> Result<Option<Parts>, SaveError> {
        Ok(None)
    }

    fn with_progress(&self, _: Parts, _told: &mut Vec<String>) -> Result<Self, SaveError>
    where
        Self: Sized,
    {
        Err(SaveError::Extra(PROGRESS.to_string()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loaded {
    Exactly,
    Differently,
    WithProgress { why: String, told: Vec<String> },
}

pub struct Opened<S: Sim> {
    pub runner: Runner<S>,
    pub log: InputLog<S::Input>,
    pub loaded: Loaded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReplayHash {
    pub ticks: u64,
    pub hash: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Origin<'a> {
    pub game: &'a str,
    pub start: Option<&'a str>,
    pub seed: u64,
}

pub struct Runner<S: Sim> {
    sim: S,
    rng: Rng,
    tick: u64,
    state_hash: u64,
    chain: StateHasher,
    began_at: u64,
}

struct Laid<I> {
    rng: Rng,
    began_at: u64,
    log: InputLog<I>,
}

fn lay_exactly<S>(sim: &mut S, save: &Save) -> Result<Laid<S::Input>, SaveError>
where
    S: Sim<Input: InputCodec>,
{
    let inputs = |error| SaveError::misfit("inputs", error);
    let log = InputLog::from_bytes(&save.inputs).map_err(inputs)?;
    let mut parts = save.parts.clone();
    let rng = parts.take(DICE)?;
    let began_at = parts.take_if_there(BEGAN_AT)?.unwrap_or(0);
    sim.load_state(&mut parts)?;
    parts.forget(PROGRESS);
    parts.finish()?;
    Ok(Laid { rng, began_at, log })
}

impl<S: Sim> Runner<S> {
    pub fn new(sim: S, seed: u64) -> Self {
        let mut runner = Self {
            sim,
            rng: Rng::from_seed(seed),
            tick: 0,
            state_hash: 0,
            chain: StateHasher::new(),
            began_at: 0,
        };
        runner.finish_tick(0);
        runner
    }

    pub fn sim(&self) -> &S {
        &self.sim
    }

    pub fn sim_mut(&mut self) -> &mut S {
        &mut self.sim
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub fn began_at(&self) -> u64 {
        self.began_at
    }

    pub fn replay_hash(&self) -> ReplayHash {
        ReplayHash {
            ticks: self.tick,
            hash: self.chain.finish(),
        }
    }

    pub fn save(&self, origin: Origin<'_>, log: &InputLog<S::Input>) -> Result<Save, SaveError>
    where
        S::Input: InputCodec,
    {
        self.save_with(origin, log.to_bytes())
    }

    pub fn save_with(&self, origin: Origin<'_>, inputs: Vec<u8>) -> Result<Save, SaveError> {
        let mut parts = Parts::default();
        parts.put(DICE, &self.rng)?;
        if self.began_at > 0 {
            parts.put(BEGAN_AT, &self.began_at)?;
        }
        self.sim.save_state(&mut parts)?;
        if let Some(progress) = self.sim.progress()? {
            parts.put_packed(PROGRESS, &progress)?;
        }
        Ok(Save {
            game: origin.game.to_string(),
            start: origin.start.map(str::to_string),
            seed: origin.seed,
            tick: self.tick,
            state_hash: self.state_hash(),
            replay_hash: self.chain.finish(),
            inputs,
            parts,
        })
    }

    pub fn load(mut sim: S, save: &Save) -> Result<(Self, InputLog<S::Input>), SaveError>
    where
        S::Input: InputCodec,
    {
        let laid = lay_exactly(&mut sim, save)?;
        let runner = Self::going_on(sim, laid.rng, laid.began_at, save);
        Ok((runner, laid.log))
    }

    pub fn open(mut sim: S, save: &Save) -> Result<Opened<S>, SaveError>
    where
        S::Input: InputCodec,
    {
        let (sim, why) = match lay_exactly(&mut sim, save) {
            Ok(Laid { rng, began_at, log }) => {
                let runner = Self::going_on(sim, rng, began_at, save);
                let is_the_same = runner.state_hash == save.state_hash;
                if is_the_same || !save.has_progress() {
                    let loaded = if is_the_same {
                        Loaded::Exactly
                    } else {
                        Loaded::Differently
                    };
                    return Ok(Opened {
                        runner,
                        log,
                        loaded,
                    });
                }
                (runner.sim, ANOTHER_STATE.to_string())
            }
            Err(error) if save.has_progress() => (sim, error.to_string()),
            Err(error) => return Err(error),
        };
        let mut parts = save.parts.clone();
        let mut told = Vec::new();
        let sim = sim.with_progress(parts.take(PROGRESS)?, &mut told)?;
        let rng = parts.take(DICE);
        let rng = rng.unwrap_or_else(|_| Rng::from_seed(save.seed));
        Ok(Opened {
            runner: Self::going_on(sim, rng, save.tick, save),
            log: InputLog::new(),
            loaded: Loaded::WithProgress { why, told },
        })
    }

    fn going_on(sim: S, rng: Rng, began_at: u64, save: &Save) -> Self {
        let mut runner = Self {
            sim,
            rng,
            tick: save.tick,
            state_hash: 0,
            chain: StateHasher::resume(save.replay_hash),
            began_at,
        };
        runner.state_hash = runner.snapshot_hasher().finish();
        runner
    }

    pub fn state_hash(&self) -> u64 {
        self.state_hash
    }

    pub fn reseed_and_give_up_replay(&mut self, seed: u64) {
        self.rng = Rng::from_seed(seed);
        self.state_hash = self.snapshot_hasher().finish();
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
        type Input = u8;

        fn step(&mut self, _: u64, inputs: &[InputEvent<u8>], _: &mut Rng) {
            self.filled += 1;
            assert!(!inputs.iter().any(|event| event.input > 0), "it broke");
        }

        fn hash_state(&self, hasher: &mut StateHasher) {
            assert!(!self.breaks_when_hashed || self.filled < 4, "it broke");
            hasher.write_u64(self.filled);
        }

        fn save_state(&self, parts: &mut Parts) -> Result<(), SaveError> {
            parts.put("filled", &self.filled)
        }

        fn load_state(&mut self, parts: &mut Parts) -> Result<(), SaveError> {
            self.filled = parts.take("filled")?;
            Ok(())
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
            log.push(3, u8::from(!breaks_when_hashed));
            runner.run(&log, 3);
            let before = (runner.replay_hash(), runner.state_hash());
            let step = std::panic::AssertUnwindSafe(|| runner.step(&log));
            assert!(std::panic::catch_unwind(step).is_err());
            assert_eq!((runner.replay_hash(), runner.state_hash()), before);
            assert_eq!((runner.tick(), runner.sim().filled), (3, 4));
        }
    }

    #[test]
    fn a_loaded_or_reseeded_game_has_the_hash_of_the_state_it_holds() {
        let glass = |filled| Glass {
            filled,
            breaks_when_hashed: false,
        };
        let mut runner = Runner::new(glass(0), 1);
        let log = InputLog::new();
        runner.run(&log, 3);
        let origin = |seed| Origin {
            game: "glass",
            start: None,
            seed,
        };
        let same = |runner: &Runner<Glass>, seed| {
            let save = runner.save(origin(seed), &log).unwrap();
            let (loaded, _) = Runner::load(glass(9), &save).unwrap();
            assert_eq!(loaded.state_hash(), runner.state_hash());
        };
        same(&runner, 1);
        runner.reseed_and_give_up_replay(2);
        same(&runner, 2);
    }

    #[test]
    fn first_divergence_finds_index_and_length_mismatch() {
        assert_eq!(first_divergence(&[1, 2, 3], &[1, 2, 3]), None);
        assert_eq!(first_divergence(&[1, 2, 3], &[1, 9, 3]), Some(1));
        assert_eq!(first_divergence(&[1, 2], &[1, 2, 3]), Some(2));
    }
}
