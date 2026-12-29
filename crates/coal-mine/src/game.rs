use tickora_app::Stage;
use tickora_app::session::Summary;
use tickora_core::input::InputLog;
use tickora_mine::{Command, Eye, Mine, Outcome, Start, creature, look};

pub const MAX_EYE_PITCH: f64 = 80.0;
pub const FACE_MONSTER_TICKS: f64 = 14.0;

pub struct Game {
    pub stage: Stage<Mine>,
    previous: Eye,
    creature: creature::Gait,
    hide: creature::hide::Gait,
    mare: creature::mare::Gait,
    passing: creature::passing::Gait,
    ended: Option<u64>,
    started: u64,
    cans: usize,
    supply: look::Supply,
}

impl Game {
    pub fn new(seed: u64) -> Self {
        Game::starting(seed, Start::Surface)
    }

    pub fn starting(seed: u64, start: Start) -> Self {
        Game::of(Mine::starting(seed, start), seed)
    }

    pub fn of(mine: Mine, seed: u64) -> Self {
        let start = mine.start();
        let stage = Stage::new(mine, seed).started_at(start.name());
        let previous = look::eye(stage.sim());
        let cans = remaining_cans(stage.sim());
        let creature = creature::Gait::new(stage.sim(), 0, previous.location);
        let hide = creature::hide::Gait::new(stage.sim(), 0, previous.location);
        let mare = creature::mare::Gait::new(stage.sim().dream(), 0, previous.location);
        let supply = look::Supply::of(stage.sim().lamps_powered());
        let passing = creature::passing::Gait::new(stage.sim(), 0);
        Game {
            supply,
            stage,
            previous,
            creature,
            hide,
            mare,
            passing,
            ended: None,
            started: 0,
            cans,
        }
    }

    pub fn mine(&self) -> &Mine {
        self.stage.sim()
    }

    pub fn ticks(&self) -> u64 {
        self.stage.ticks()
    }

    pub fn supply(&self) -> look::Supply {
        self.supply
    }

    pub fn log(&self) -> &InputLog<Command> {
        self.stage.log()
    }

    pub fn state_hash(&self) -> u64 {
        self.stage.state_hash()
    }

    pub fn summary(&self) -> Summary {
        self.stage.summary()
    }

    pub fn step(&mut self, commands: &[Command]) -> bool {
        let restarted = commands.iter().any(|command| command.starts_over());
        self.previous = look::eye(self.mine());
        self.stage.step(commands.iter().copied());
        let running = self.mine().lamps_powered();
        self.supply.step(running);
        if self.mine().story() == Outcome::Playing {
            self.ended = None;
        } else if self.ended.is_none() {
            self.ended = Some(self.stage.ticks());
        }
        let at = look::eye(self.mine()).location;
        self.creature.step(self.stage.sim(), self.stage.ticks(), at);
        self.hide.step(self.stage.sim(), self.stage.ticks(), at);
        let ticks = self.stage.ticks();
        self.mare.step(self.stage.sim().dream(), ticks, at);
        self.passing.step(self.stage.sim(), ticks);
        if restarted {
            self.passing = creature::passing::Gait::new(self.stage.sim(), ticks);
            self.previous = look::eye(self.mine());
            self.creature = creature::Gait::new(self.stage.sim(), self.stage.ticks(), at);
            self.hide = creature::hide::Gait::new(self.stage.sim(), self.stage.ticks(), at);
            self.mare = creature::mare::Gait::new(self.stage.sim().dream(), ticks, at);
            self.started = self.stage.ticks();
            self.supply = look::Supply::of(running);
        }
        restarted
    }

    pub fn creature(&self, alpha: f64) -> creature::Body {
        self.creature.sample(alpha)
    }

    pub fn hide(&self, alpha: f64) -> Option<creature::hide::Body> {
        self.hide.sample(alpha)
    }

    pub fn passing(&self, alpha: f64) -> Option<creature::mare::Body> {
        self.passing.sample(alpha)
    }

    pub fn mare(&self, alpha: f64) -> Option<creature::mare::Body> {
        self.mare.sample(alpha)
    }

    pub fn ticks_since_end(&self) -> u64 {
        self.ended
            .map_or(0, |ended| self.stage.ticks().saturating_sub(ended))
    }

    pub fn seed(&self) -> u64 {
        self.stage.seed()
    }

    pub fn run_ticks(&self) -> u64 {
        self.ended
            .unwrap_or_else(|| self.stage.ticks())
            .saturating_sub(self.started)
    }

    pub fn cans_found(&self) -> (usize, usize) {
        (
            self.cans.saturating_sub(remaining_cans(self.mine())),
            self.cans,
        )
    }

    fn turned_to_monster(&self, mut eye: Eye, alpha: f64) -> Eye {
        let at = match self.mine().dream() {
            Some(dream) => dream.mare_location(),
            None => Some(self.mine().location(self.mine().monster())),
        };
        let Some(at) = at else {
            return eye;
        };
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
        for (axis, previous) in eye.location.iter_mut().zip(self.previous.location) {
            *axis = previous + (*axis - previous) * alpha;
        }
        let brace = match self.mine().dream() {
            Some(dream) => dream.brace(),
            None => self.mine().brace(),
        };
        let led_by_the_rules = brace.is_engaged();
        if led_by_the_rules {
            let turn = (eye.yaw - self.previous.yaw + 180.0).rem_euclid(360.0) - 180.0;
            eye.yaw = self.previous.yaw + turn * alpha;
            eye.pitch = self.previous.pitch + (eye.pitch - self.previous.pitch) * alpha;
        } else if self.mine().story() == Outcome::Playing {
            eye.yaw += f64::from(pending_look.0) / 100.0;
            eye.pitch = (eye.pitch + f64::from(pending_look.1) / 100.0)
                .clamp(-MAX_EYE_PITCH, MAX_EYE_PITCH);
        }
        if self.mine().story() == Outcome::Caught {
            eye = self.turned_to_monster(eye, alpha);
        }
        eye
    }
}

pub(crate) fn remaining_cans(mine: &Mine) -> usize {
    mine.cans_left()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tickora_app::session::{load, new_path, replay, save};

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
    fn a_session_round_trips_and_replays_to_the_same_hashes() {
        let directory =
            std::env::temp_dir().join(format!("coal-mine-session-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        let mut game = Game::new(7);
        game.step(&[AHEAD]);
        for _ in 0..40 {
            game.step(&[Command::Look { yaw: 10, pitch: 0 }]);
        }
        let path = new_path(&directory, 100);
        save(&path, game.log(), &game.summary()).unwrap();
        save(&path, game.log(), &game.summary()).unwrap();
        assert_eq!(new_path(&directory, 100), directory.join("101.tkil"));
        let (log, summary) = load(&path).unwrap();
        assert_eq!(&log, game.log());
        assert_eq!(summary, game.summary());
        let start = Mine::new(summary.seed);
        let end = replay(Mine::new(summary.seed), &log, summary.seed, summary.ticks);
        assert_eq!(Summary::of(&end, summary.seed, Some("surface")), summary);
        assert_ne!(
            start.location(start.player()),
            end.sim().location(end.sim().player())
        );
        fs::remove_dir_all(&directory).unwrap();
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
