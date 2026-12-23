use tickora_core::input::InputLog;
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mine::component::{FuelCan, Player};
use tickora_mine::{Command, Eye, Mine, Outcome, Start, creature, look};

use crate::session::Summary;

pub const MAX_EYE_PITCH: f64 = 80.0;
pub const FACE_MONSTER_TICKS: f64 = 14.0;

pub struct Game {
    seed: u64,
    runner: Runner<Mine>,
    log: InputLog<Command>,
    previous: [f64; 3],
    creature: creature::Gait,
    ended: Option<u64>,
    started: u64,
    cans: usize,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        Game::starting(seed, Start::Surface)
    }

    pub fn starting(seed: u64, start: Start) -> Self {
        let runner = Runner::new(Mine::starting(seed, start), seed);
        let previous = look::eye(runner.sim()).location;
        let cans = remaining_cans(runner.sim());
        let creature = creature::Gait::new(runner.sim(), 0, previous);
        Game {
            seed,
            runner,
            log: InputLog::new(),
            previous,
            creature,
            ended: None,
            started: 0,
            cans,
        }
    }

    pub fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    pub fn ticks(&self) -> u64 {
        self.runner.tick()
    }

    pub fn log(&self) -> &InputLog<Command> {
        &self.log
    }

    pub fn state_hash(&self) -> u64 {
        self.runner.state_hash()
    }

    pub fn summary(&self) -> Summary {
        Summary {
            seed: self.seed,
            start: self.mine().start(),
            ticks: self.runner.tick(),
            state_hash: self.runner.state_hash(),
            replay_hash: self.runner.replay_hash().hash,
        }
    }

    pub fn step(&mut self, commands: &[Command]) -> bool {
        let restarted = commands.contains(&Command::Restart);
        for &command in commands {
            self.log.push(self.runner.tick(), command);
        }
        self.previous = look::eye(self.mine()).location;
        self.runner.step(&self.log);
        if self.mine().outcome() == Outcome::Playing {
            self.ended = None;
        } else if self.ended.is_none() {
            self.ended = Some(self.runner.tick());
        }
        let at = look::eye(self.mine()).location;
        self.creature
            .step(self.runner.sim(), self.runner.tick(), at);
        if restarted {
            self.previous = at;
            self.creature = creature::Gait::new(self.runner.sim(), self.runner.tick(), at);
            self.started = self.runner.tick();
        }
        restarted
    }

    pub fn creature(&self, alpha: f64) -> creature::Body {
        self.creature.sample(alpha)
    }

    pub fn ticks_since_end(&self) -> u64 {
        self.ended
            .map_or(0, |ended| self.runner.tick().saturating_sub(ended))
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    pub fn run_ticks(&self) -> u64 {
        self.ended
            .unwrap_or_else(|| self.runner.tick())
            .saturating_sub(self.started)
    }

    pub fn cans_carried(&self) -> u32 {
        self.mine().get::<Player>(self.mine().player()).cans
    }

    pub fn cans_found(&self) -> (usize, usize) {
        (
            self.cans.saturating_sub(remaining_cans(self.mine())),
            self.cans,
        )
    }

    fn turned_to_monster(&self, mut eye: Eye, alpha: f64) -> Eye {
        let at = self.mine().location(self.mine().monster());
        let across = at.x.to_f64() - eye.location[0];
        let along = at.y.to_f64() - eye.location[1];
        let turn = (along.atan2(across).to_degrees() - eye.yaw + 180.0).rem_euclid(360.0) - 180.0;
        let linear = ((self.ticks_since_end() as f64 + alpha) / FACE_MONSTER_TICKS).min(1.0);
        let eased = linear * linear * (3.0 - 2.0 * linear);
        eye.yaw += turn * eased;
        eye.pitch *= 1.0 - eased;
        eye
    }

    pub fn eye(&self, alpha: f64, pending_look: (i32, i32)) -> Eye {
        let mut eye = look::eye(self.mine());
        for (axis, previous) in eye.location.iter_mut().zip(self.previous) {
            *axis = previous + (*axis - previous) * alpha;
        }
        if self.mine().outcome() == Outcome::Playing {
            eye.yaw += f64::from(pending_look.0) / 100.0;
            eye.pitch = (eye.pitch + f64::from(pending_look.1) / 100.0)
                .clamp(-MAX_EYE_PITCH, MAX_EYE_PITCH);
        }
        if self.mine().outcome() == Outcome::Caught {
            eye = self.turned_to_monster(eye, alpha);
        }
        eye
    }
}

fn remaining_cans(mine: &Mine) -> usize {
    mine.world().query2::<FuelCan, Location>().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AHEAD: Command = Command::Move {
        forward: 1,
        right: 0,
    };

    #[test]
    fn the_eye_is_interpolated_and_the_latest_look_applies_at_once() {
        let mut game = Game::starting(1, Start::Underground);
        let start = game.eye(1.0, (0, 0));
        game.step(&[AHEAD]);
        let end = game.eye(1.0, (0, 0));
        assert!(end.location[0] > start.location[0]);
        let half = game.eye(0.5, (900, 0));
        let middle = (start.location[0] + end.location[0]) / 2.0;
        assert!((half.location[0] - middle).abs() < 1e-9);
        assert!((half.yaw - end.yaw - 9.0).abs() < 1e-9);
    }

    #[test]
    fn restart_is_not_interpolated() {
        let mut game = Game::new(1);
        let start = game.eye(1.0, (0, 0));
        for _ in 0..30 {
            game.step(&[AHEAD]);
        }
        assert!(game.step(&[Command::Restart]));
        assert_eq!(game.eye(0.0, (0, 0)).location, start.location);
        assert_eq!(game.eye(1.0, (0, 0)).location, start.location);
    }
}
