use starter_game::cellar::Cellar;
use starter_game::command::Command;
use starter_game::parts::{Lamp, Outcome};
use starter_game::tuning::{LAMP_STARTS_WITH_SECONDS, TICKS_PER_SECOND};
use tickora_core::input::{InputCodec, InputLog};
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_play::Mover;

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Play {
    fn in_the(level: &str) -> Play {
        let cellar = Cellar::start_at(1, level).unwrap();
        Play {
            runner: Runner::new(cellar, 1),
            log: InputLog::new(),
        }
    }

    fn say(&mut self, command: Command) {
        self.log.push(self.runner.tick(), command);
        self.wait(1);
    }

    fn wait(&mut self, ticks: u32) {
        for _ in 0..ticks {
            self.runner.step(&self.log);
        }
    }

    fn cellar(&self) -> &Cellar {
        self.runner.sim()
    }
}

#[test]
fn the_lamp_runs_down_and_goes_out() {
    let mut play = Play::in_the("empty_room");
    assert!(play.cellar().lamp_shines());
    play.say(Command::Lamp);
    assert!(!play.cellar().player::<Lamp>().on);
    play.wait(60);
    play.say(Command::Lamp);
    assert!(play.cellar().lamp_shines());
    play.wait(LAMP_STARTS_WITH_SECONDS * TICKS_PER_SECOND);
    assert!(play.cellar().player::<Lamp>().on && !play.cellar().lamp_shines());
}

#[test]
fn starting_again_puts_the_player_back() {
    let mut play = Play::in_the("cellar");
    let start: Location = *play.cellar().player();
    let facing = play.cellar().player::<Mover>().yaw;
    play.say(Command::Look { yaw: 900, pitch: 0 });
    play.say(Command::Move {
        forward: 1,
        right: 0,
    });
    play.wait(40);
    assert_ne!(*play.cellar().player::<Location>(), start);
    play.say(Command::Restart);
    assert_eq!(*play.cellar().player::<Location>(), start);
    assert_eq!(play.cellar().player::<Mover>().yaw, facing);
    assert_eq!(play.cellar().outcome(), Outcome::Playing);
}

#[test]
fn every_command_can_be_saved_and_read_back() {
    for command in [
        Command::Move {
            forward: -1,
            right: 1,
        },
        Command::Run(true),
        Command::Look {
            yaw: -36_000,
            pitch: 120,
        },
        Command::Lamp,
        Command::Use,
        Command::Restart,
        Command::Lean {
            forward: -100,
            right: 35,
        },
    ] {
        let mut bytes = Vec::new();
        command.encode(&mut bytes);
        assert_eq!(Command::decode(&bytes), Some(command));
    }
}
