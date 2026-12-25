use std::sync::Arc;

use starter_game::cellar::{Action, Cellar};
use starter_game::command::Command;
use starter_game::layout::{CREATURE, DOOR, EXIT, OPEN_DOOR, START, parse};
use starter_game::level::{Plan, open};
use starter_game::parts::{Door, Lamp, Outcome};
use starter_game::tuning::{LAMP_STARTS_WITH_SECONDS, TICKS_PER_SECOND};
use tickora_app::Place;
use tickora_audio::component::audio_rng;
use tickora_core::input::{InputCodec, InputLog};
use tickora_core::noise::Location;
use tickora_core::sim::Runner;
use tickora_mcp::Playable;
use tickora_play::Mover;

const HASH_ON_TILES: u64 = 7_968_689_865_397_033_020;

const SMALL_MAP: &str = "
#########
#S......#
#########
#M..#.DE#
#########
";

struct Play {
    runner: Runner<Cellar>,
    log: InputLog<Command>,
}

impl Play {
    fn new() -> Play {
        Play::on(Cellar::start(1))
    }

    fn on(cellar: Cellar) -> Play {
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

fn small_cellar() -> Cellar {
    let rows: Vec<String> = SMALL_MAP
        .trim()
        .lines()
        .map(|row| format!("{row:?}"))
        .collect();
    let level = format!(
        r#"{{"format": "tickora-level 0", "name": "Small", "objects": [
            {{"id": "tiles-map", "kind": "tiles", "at": [0, 0, 0], "set": {{"rows": [{}]}}}}
        ]}}"#,
        rows.join(", ")
    );
    let plan = Plan::read(level.as_bytes()).unwrap();
    Cellar::new(Arc::new(plan), audio_rng(1))
}

#[test]
fn the_layout_can_be_won_and_the_door_is_in_the_way() {
    let mut grid = open(Place::named("cellar")).unwrap().grid;
    let tile = |mark: &str| grid.marked(mark)[0];
    let (start, creature, door, exit) = (tile(START), tile(CREATURE), tile(DOOR), tile(EXIT));
    assert!(
        grid.next_step(start, exit).is_none(),
        "levels/cellar.level.json: S can reach E without going through the door D"
    );
    grid.set_cell(door, OPEN_DOOR).unwrap();
    assert!(
        grid.next_step(start, exit).is_some(),
        "levels/cellar.level.json: S cannot reach E even with the door D open"
    );
    assert!(
        grid.next_step(creature, start).is_some(),
        "levels/cellar.level.json: M cannot reach S even with the door D open"
    );
}

#[test]
fn a_layout_with_a_mistake_is_refused() {
    let text = SMALL_MAP.trim();
    assert!(parse(text).is_ok());
    for (from, to) in [("S", "."), ("E", "."), ("D", "."), ("M", "?")] {
        assert!(parse(&text.replacen(from, to, 1)).is_err(), "{from}");
    }
}

#[test]
fn the_lamp_runs_down_and_goes_out() {
    let mut play = Play::on(small_cellar());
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
fn starting_again_puts_everything_back() {
    let mut play = Play::new();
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
    assert!(!play.cellar().door::<Door>().unwrap().open);
}

#[test]
fn nothing_is_in_reach_at_the_start() {
    assert_eq!(small_cellar().action(), None);
    let say = |action: Action| action.prompt();
    assert!(say(Action::OpenDoor).usable && !say(Action::DoorBlocked).usable);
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

#[test]
fn letters_with_nothing_solid_among_them_play_as_they_always_have() {
    let mut play = Play::new();
    play.say(Command::Look {
        yaw: 3_000,
        pitch: 0,
    });
    play.say(Command::Run(true));
    for (yaw, ticks) in [(0, 50), (-9_000, 100), (9_000, 100), (-9_000, 75)] {
        play.say(Command::Look { yaw, pitch: 0 });
        play.say(Command::Move {
            forward: 1,
            right: 0,
        });
        play.wait(ticks);
    }
    play.wait(300);
    assert_eq!(play.runner.state_hash(), HASH_ON_TILES);
}
