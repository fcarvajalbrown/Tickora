use tickora_core::input::InputLog;
use tickora_core::sim::Runner;
use tickora_mine::{Command, Eye, Mine, Outcome, look};

use crate::session::Summary;

pub const MAX_EYE_PITCH: f64 = 80.0;

pub struct Game {
    seed: u64,
    runner: Runner<Mine>,
    log: InputLog<Command>,
    previous: [f64; 3],
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let runner = Runner::new(Mine::new(seed), seed);
        let previous = look::eye(runner.sim()).location;
        Game {
            seed,
            runner,
            log: InputLog::new(),
            previous,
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

    pub fn summary(&self) -> Summary {
        Summary {
            seed: self.seed,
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
        if restarted {
            self.previous = look::eye(self.mine()).location;
        }
        restarted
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
        eye
    }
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
        let mut game = Game::new(1);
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
