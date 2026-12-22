use tickora_audio::component::{PlaySound, SoundEmitter};
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Noise;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::power::{CAN_FUEL, MAX_FUEL, START_FUEL};
use tickora_mine::{
    Command, Generator, Grid, Lamp, Mine, Monster, Outcome, Player, Tile, monster, movement, sounds,
};

const AHEAD: Command = Command::Move {
    forward: 1,
    right: 0,
};
const STOP: Command = Command::Move {
    forward: 0,
    right: 0,
};
const EAST: Command = Command::Look {
    yaw: 9_000,
    pitch: 0,
};
const SEALED: &str = "########\n#SF.GoL#\n########\n#M######\n########\n";
const LAMP_BY_GENERATOR: &str = "########\n#SFoG.L#\n########\n#M######\n########\n";
const GALLERY: &str = "#########\n#M....SG#\n#L#######\n#########\n";

struct Game {
    runner: Runner<Mine>,
    log: InputLog<Command>,
}

impl Game {
    fn on(layout: &str) -> Game {
        let mine = Mine::with_grid(Grid::parse(layout).unwrap(), Rng::from_seed(9));
        Game {
            runner: Runner::new(mine, 9),
            log: InputLog::new(),
        }
    }

    fn mine(&self) -> &Mine {
        self.runner.sim()
    }

    fn press(&mut self, commands: &[Command]) {
        for command in commands {
            self.log.push(self.runner.tick(), *command);
        }
        self.wait(1);
    }

    fn wait(&mut self, ticks: u64) {
        self.runner.run(&self.log, ticks);
    }

    fn generator(&self) -> Generator {
        *self.mine().get(self.mine().generator())
    }

    fn player(&self) -> Player {
        *self.mine().get(self.mine().player())
    }

    fn heard(&self) -> Vec<&'static str> {
        let bank = sounds::sound_bank();
        self.mine()
            .world()
            .query::<PlaySound>()
            .into_iter()
            .map(|(_, play)| bank.name(play.sound).unwrap())
            .collect()
    }

    fn noises(&self) -> usize {
        self.mine().world().query::<Noise>().len()
    }

    fn loops(&self) -> usize {
        self.mine().world().query::<SoundEmitter>().len()
    }
}

#[test]
fn walking_makes_a_step_every_150_cm_and_walking_into_rock_is_silent() {
    let mut game = Game::on(SEALED);
    game.press(&[EAST, AHEAD]);
    let mut steps = Vec::new();
    for tick in 1..76 {
        if game.heard().contains(&sounds::STEP_WALK) {
            assert_eq!(game.noises(), 1);
            steps.push(tick);
        }
        game.wait(1);
    }
    assert_eq!(steps, [38, 75]);
    game.press(&[Command::Look {
        yaw: -9_000,
        pitch: 0,
    }]);
    game.wait(100);
    for _ in 0..200 {
        game.wait(1);
        assert_eq!((game.noises(), game.heard().len()), (0, 0));
    }
}

#[test]
fn the_lit_lamp_clicks_loops_and_is_heard_twice_a_second() {
    let mut game = Game::on(SEALED);
    let quiet = game.loops();
    game.press(&[Command::Lamp]);
    assert_eq!(game.heard(), [sounds::LAMP_CLICK]);
    assert_eq!(game.loops(), quiet + 1);
    let mut noises = game.noises();
    for _ in 0..119 {
        game.wait(1);
        noises += game.noises();
    }
    assert_eq!(noises, 4);
    game.press(&[Command::Lamp]);
    assert_eq!(game.loops(), quiet);
    assert!(!game.mine().get::<Lamp>(game.mine().player()).on);
}

#[test]
fn cans_and_the_generator_answer_use_and_the_prompt_says_what_it_will_do() {
    let mut game = Game::on(SEALED);
    assert_eq!(game.mine().prompt(), None);
    game.press(&[EAST, AHEAD]);
    game.wait(39);
    game.press(&[STOP]);
    assert_eq!(game.mine().prompt(), Some("E  PICK UP FUEL"));
    game.press(&[Command::Use]);
    assert_eq!(game.heard(), [sounds::CAN_PICKUP]);
    assert_eq!(game.player().cans, 1);
    assert_eq!(game.mine().prompt(), None);
    game.press(&[AHEAD]);
    game.wait(109);
    game.press(&[STOP]);
    assert_eq!(game.mine().prompt(), Some("E  POUR FUEL"));
    let before = game.generator().fuel;
    game.press(&[Command::Use]);
    assert_eq!(game.generator().fuel, before + CAN_FUEL - 1);
    assert_eq!(game.player().cans, 0);
    assert_eq!(game.mine().prompt(), Some("E  STOP GENERATOR"));
    let loops = game.loops();
    game.press(&[Command::Use]);
    assert_eq!(game.heard(), [sounds::GENERATOR_STOP]);
    assert!(!game.mine().lamps_powered());
    assert_eq!(game.loops(), loops - 2);
    assert_eq!(game.mine().prompt(), Some("E  START GENERATOR"));
    game.press(&[Command::Use]);
    assert_eq!(game.heard(), [sounds::GENERATOR_START]);
    assert!(game.mine().lamps_powered());
    assert_eq!(game.loops(), loops);
}

#[test]
fn the_tank_runs_dry_the_lamps_go_out_and_an_empty_handed_player_reads_no_fuel() {
    let mut game = Game::on(LAMP_BY_GENERATOR);
    game.press(&[EAST, AHEAD]);
    game.wait(150);
    game.press(&[STOP]);
    assert!(game.mine().player_lit());
    game.wait(u64::from(START_FUEL) - game.runner.tick() - 1);
    assert_eq!(game.mine().fuel_fraction(), (1, MAX_FUEL));
    assert!(game.mine().lamps_powered());
    game.wait(1);
    assert_eq!(game.mine().fuel_fraction(), (0, MAX_FUEL));
    assert_eq!(game.heard(), [sounds::GENERATOR_STOP]);
    assert!(!game.mine().lamps_powered());
    assert!(!game.mine().player_lit());
    assert_eq!(game.mine().prompt(), Some("NO FUEL"));
    game.press(&[Command::Use]);
    assert_eq!(game.heard(), [sounds::DRY_CLICK]);
    assert!(!game.mine().lamps_powered());
}

#[test]
fn a_patrolling_monster_catches_a_lit_player_and_then_only_restart_acts() {
    let mut game = Game::on(GALLERY);
    game.press(&[Command::Lamp]);
    for _ in 0..3_000 {
        if game.mine().outcome() != Outcome::Playing {
            break;
        }
        game.wait(1);
    }
    assert_eq!(game.mine().outcome(), Outcome::Caught);
    assert!(game.heard().contains(&sounds::CAUGHT));
    assert_eq!(game.mine().prompt(), None);
    let snapshot = |game: &Game| {
        let mine = game.mine();
        (
            game.player(),
            game.generator(),
            *mine.get::<Monster>(mine.monster()),
            *mine.get::<Lamp>(mine.player()),
            mine.location(mine.player()),
            mine.location(mine.monster()),
        )
    };
    let frozen = snapshot(&game);
    game.press(&[AHEAD, EAST, Command::Run(true), Command::Lamp, Command::Use]);
    game.wait(120);
    assert_eq!(snapshot(&game), frozen);
    assert_eq!((game.noises(), game.heard().len()), (0, 0));
    game.press(&[Command::Restart]);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    assert_eq!(game.player(), Player::default());
    assert_eq!(game.generator().fuel, START_FUEL - 1);
}

#[test]
fn the_monster_reaches_every_walkable_tile_it_targets_without_entering_rock() {
    let grid = Grid::mine();
    let walkable: Vec<Tile> = grid
        .tiles()
        .filter(|tile| !grid.blocks_walking(*tile))
        .collect();
    let starts = (*b"MSL").map(|cell| grid.find(cell)[0]);
    for start in starts {
        for target in &walkable {
            let steps = grid.path(start, *target).expect("the mine is connected");
            let mut at = grid.centre(start);
            for _ in 0..=steps.len() * 4 {
                at = monster::advance(&grid, at, *target, Fx::from_int(130));
                assert!(!grid.blocks_walking(grid.tile_at(at.x, at.y)));
            }
            assert_eq!(at, grid.centre(*target), "{start:?} to {target:?}");
        }
    }
}

fn random_command(rng: &mut Rng) -> Command {
    match rng.below(40) {
        0..=15 => Command::Move {
            forward: rng.below(3) as i8 - 1,
            right: rng.below(3) as i8 - 1,
        },
        16..=20 => Command::Run(rng.chance(1, 2)),
        21..=28 => Command::Look {
            yaw: rng.below(72_001) as i32 - 36_000,
            pitch: rng.below(20_001) as i32 - 10_000,
        },
        29..=31 => Command::Lamp,
        32..=38 => Command::Use,
        _ => Command::Restart,
    }
}

fn random_log(seed: u64, ticks: u64) -> InputLog<Command> {
    let mut rng = Rng::from_seed(seed);
    let mut log = InputLog::new();
    for tick in 0..ticks {
        if rng.chance(1, 20) {
            log.push(tick, random_command(&mut rng));
        }
    }
    log
}

#[test]
fn random_play_keeps_everyone_out_of_the_rock_and_the_fuel_in_range() {
    for seed in 0..6 {
        let log = random_log(seed, 4_000);
        let mut runner = Runner::new(Mine::new(seed), seed);
        for _ in 0..4_000 {
            runner.step(&log);
            let mine = runner.sim();
            let at = mine.location(mine.player());
            assert!(movement::free(mine.grid(), at.x, at.y), "seed {seed}");
            let hunter = mine.location(mine.monster());
            let tile = mine.grid().tile_at(hunter.x, hunter.y);
            assert!(!mine.grid().blocks_walking(tile), "seed {seed}");
            let (fuel, most) = mine.fuel_fraction();
            assert!(fuel <= most);
            assert!(!mine.lamps_powered() || fuel > 0);
        }
    }
}

#[test]
fn a_saved_log_replays_to_the_same_hashes_through_restarts() {
    let mut log = random_log(3, 4_000);
    log.push(2_000, Command::Restart);
    let bytes = log.to_bytes();
    let loaded = InputLog::<Command>::from_bytes(&bytes).unwrap();
    assert_eq!(loaded, log);
    let replay = |log: &InputLog<Command>| {
        let mut runner = Runner::new(Mine::new(3), 3);
        let replay = runner.run(log, 4_000);
        (replay, runner.state_hash())
    };
    assert_eq!(replay(&log), replay(&loaded));
}
