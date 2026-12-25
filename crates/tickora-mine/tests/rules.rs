use tickora_audio::component::{PlaySound, SoundEmitter};
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Noise;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::grid::{LIFT, MONSTER, TILE_CM};
use tickora_mine::lantern::{Lantern, Light, SHUTTER_TICKS};
use tickora_mine::power::{
    CAN_FUEL, CRANK_TUNING, FLICKER_HEAVY_TICKS, FLICKER_RARE_TICKS, HOIST_TUNING,
    LAMP_CHARGE_TICKS, LAMP_WIND_PER_TICK, MAX_FUEL, START_FUEL,
};
use tickora_mine::{
    BELL_LOUDNESS, CLICK_LOUDNESS, CRANK_LOUDNESS, Command, Flicker, GENERATOR_START_LOUDNESS,
    Generator, Grid, Lamp, Mine, Mode, Monster, Outcome, PICKUP_LOUDNESS, POUR_LOUDNESS, Player,
    ROOF_LOUDNESS, RUN_LOUDNESS, Start, Tile, WIND_LOUDNESS, monster, movement, power, sounds,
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
        let mut heard = game.heard();
        heard.retain(|sound| *sound != sounds::SPUTTER);
        assert_eq!((game.noises(), heard.len()), (0, 0));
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
    assert_eq!(noises, 5);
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
    let fresh = Player {
        descended: true,
        ..Player::default()
    };
    assert_eq!(game.player(), fresh);
    assert_eq!(game.generator().fuel, START_FUEL - 1);
}

#[test]
fn the_monster_reaches_every_walkable_tile_it_targets_without_entering_rock() {
    let grid = Grid::mine().hunting_ground();
    let walkable: Vec<Tile> = grid
        .tiles()
        .filter(|tile| !grid.blocks_walking(*tile))
        .collect();
    let [monster, lift] = [MONSTER, LIFT].map(|mark| grid.marked(mark)[0]);
    let starts = [monster, lift, Grid::mine().start_tile(Start::Underground)];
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

fn at_the_surface(seed: u64) -> Game {
    let mine = Mine::new(seed);
    Game {
        runner: Runner::new(mine, seed),
        log: InputLog::new(),
    }
}

fn walk_west(game: &mut Game, ticks: u64) {
    game.press(&[AHEAD]);
    game.wait(ticks);
    game.press(&[STOP]);
    game.wait(1);
}

#[test]
fn a_new_game_starts_in_the_lamp_room_without_a_lamp_and_nothing_running_down() {
    let mut game = at_the_surface(3);
    assert!(game.mine().on_surface());
    assert!(!game.mine().has_lamp());
    assert!(!game.mine().door().unwrap().open);
    game.press(&[Command::Lamp, Command::Wind(true)]);
    game.wait(600);
    let lamp: Lamp = *game.mine().get(game.mine().player());
    assert!(!lamp.on && !lamp.held);
    assert!(!game.player().winding);
    assert_eq!(game.generator().fuel, START_FUEL);
    assert_eq!(
        game.mine().location(game.mine().player()).z,
        Fx::from_int(500)
    );
}

#[test]
fn the_lamp_room_door_stays_shut_until_the_player_takes_a_lamp() {
    let mut game = at_the_surface(3);
    walk_west(&mut game, 400);
    let door = game.mine().door().unwrap().tile;
    let at = game.mine().location(game.mine().player());
    assert_eq!(
        game.mine().grid().tile_at(at.x, at.y),
        Tile::new(door.row, door.column + 1)
    );
    assert_eq!(game.mine().prompt(), Some("TAKE A LAMP FIRST"));
    game.press(&[Command::Use]);
    game.wait(1);
    assert!(!game.mine().has_lamp());
}

#[test]
fn taking_a_lamp_opens_the_door_and_a_restart_begins_at_the_surface_again() {
    let mut game = at_the_surface(3);
    let north = Command::Look {
        yaw: 9_000,
        pitch: 0,
    };
    game.press(&[north, AHEAD]);
    game.wait(75);
    game.press(&[STOP]);
    game.wait(1);
    assert_eq!(game.mine().prompt(), Some("E  TAKE A LAMP"));
    game.press(&[Command::Use]);
    assert!(game.mine().has_lamp() && game.mine().door().unwrap().open);
    assert!(game.mine().lamp_shining());
    let noisy = [sounds::CAN_PICKUP, sounds::CREAK];
    assert!(noisy.iter().all(|sound| game.heard().contains(sound)));
    assert_ne!(game.mine().prompt(), Some("E  TAKE A LAMP"));
    game.wait(u64::from(power::DOOR_TUNING.swing_ticks));
    assert_eq!(
        game.mine().door().unwrap().swing,
        power::DOOR_TUNING.swing_ticks
    );
    game.press(&[Command::Restart]);
    assert!(!game.mine().has_lamp() && !game.mine().door().unwrap().open);
    assert!(game.mine().on_surface());
}

#[test]
fn a_player_on_the_surface_is_neither_heard_nor_followed() {
    for seed in 0..6 {
        let mut game = at_the_surface(seed);
        let mut quiet = at_the_surface(seed);
        game.press(&[Command::Run(true), AHEAD]);
        quiet.wait(1);
        for _ in 0..1_800 {
            game.wait(1);
            quiet.wait(1);
            let monster = |game: &Game| {
                let mine = game.mine();
                let at = mine.location(mine.monster());
                assert!(!mine.grid().on_surface(mine.grid().tile_at(at.x, at.y)));
                (at, *mine.get::<Monster>(mine.monster()))
            };
            assert_eq!(monster(&game), monster(&quiet));
            assert_eq!(game.noises(), 0);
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
        let mut runner = Runner::new(Mine::starting(seed, Start::Underground), seed);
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
        let mut runner = Runner::new(Mine::starting(3, Start::Underground), 3);
        let replay = runner.run(log, 4_000);
        (replay, runner.state_hash())
    };
    assert_eq!(replay(&log), replay(&loaded));
}

const ENGINE_BESIDE_LIFT: &str = "######\n#FSL##\n##G###\n#M####\n######\n";
const DARK_AND_LIT: &str = "##########\n#S.......#\n#M...o...#\n#G......L#\n##########\n";
const WEST: Command = Command::Look {
    yaw: -9_000,
    pitch: 0,
};
const BACK: Command = Command::Move {
    forward: -1,
    right: 0,
};

const ASIDE: Command = Command::Move {
    forward: 0,
    right: -1,
};

impl Game {
    fn fuelled_by_the_lift() -> Game {
        let mut game = Game::on(ENGINE_BESIDE_LIFT);
        game.press(&[WEST, AHEAD]);
        game.wait(39);
        game.press(&[STOP, Command::Use]);
        game.press(&[BACK]);
        game.wait(39);
        game.press(&[STOP, Command::Use]);
        game.press(&[BACK]);
        game.wait(74);
        game.press(&[STOP]);
        game
    }

    fn beside_the_lift() -> Game {
        let mut game = Game::on(ENGINE_BESIDE_LIFT);
        game.press(&[WEST, BACK]);
        game.wait(74);
        game.press(&[STOP]);
        game
    }

    fn out_of_fuel_by_the_lift() -> Game {
        let mut game = Game::beside_the_lift();
        game.wait(u64::from(START_FUEL) - game.runner.tick());
        assert!(!game.mine().lamps_powered());
        game
    }

    fn take_the_crank(&mut self) {
        self.press(&[HOLD]);
        for _ in 0..400 {
            if self.mine().crank().turning {
                return;
            }
            self.wait(1);
        }
        panic!("the player never took hold of the crank");
    }

    fn loudest(&self) -> Option<Fx> {
        self.mine()
            .world()
            .query::<Noise>()
            .into_iter()
            .map(|(_, noise)| noise.loudness)
            .max()
    }
}

#[test]
fn a_tap_at_an_unpowered_lift_does_nothing_and_the_prompt_says_why() {
    let mut game = Game::on(ENGINE_BESIDE_LIFT);
    game.press(&[WEST, BACK]);
    game.wait(74);
    game.press(&[STOP]);
    game.wait(u64::from(START_FUEL));
    assert!(!game.mine().lamps_powered());
    assert_eq!(
        game.mine().prompt(),
        Some("HOLD E  NO POWER, CRANK IT BY HAND")
    );
    game.press(&[Command::Use]);
    assert!(game.heard().is_empty());
    assert_eq!(game.mine().cage_fraction().0, 0);
    assert!(!game.mine().hoist().called);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
}

#[test]
fn the_bell_rings_one_then_three_and_the_cage_travels_only_with_power() {
    let mut game = Game::fuelled_by_the_lift();
    assert_eq!(game.mine().prompt(), Some("E  RING FOR THE CAGE"));
    game.press(&[Command::Use]);
    assert_eq!(game.mine().prompt(), Some("THE CAGE IS COMING"));
    assert_eq!(game.loudest(), Some(BELL_LOUDNESS));
    assert!(BELL_LOUDNESS > RUN_LOUDNESS && BELL_LOUDNESS < ROOF_LOUDNESS);
    let mut strokes = vec![0];
    for tick in 1..=120 {
        game.wait(1);
        if game.heard().contains(&sounds::BELL) {
            strokes.push(tick);
        }
    }
    assert_eq!(strokes, [0, 72, 96, 120]);
    game.wait(100);
    let (travelled, needed) = game.mine().cage_fraction();
    assert_eq!((travelled, needed), (100, HOIST_TUNING.travel_ticks));
    assert_eq!(game.noises(), 0);
    game.press(&[WEST, WEST, AHEAD]);
    game.wait(60);
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    let at = game.mine().location(game.mine().player());
    assert!(movement::free(game.mine().grid(), at.x, at.y));
    game.wait(u64::from(needed) - 161 - 1);
    assert!(game.mine().cage_is_coming());
    game.wait(3);
    assert!(game.mine().cage_is_here());
    game.wait(60);
    assert_eq!(game.mine().outcome(), Outcome::Escaped);
}

#[test]
fn a_cage_that_loses_power_waits_where_it_is_and_an_arrived_one_still_takes_the_player_out() {
    let mut game = Game::beside_the_lift();
    game.press(&[Command::Use]);
    game.wait(u64::from(START_FUEL) + 200);
    assert!(!game.mine().lamps_powered());
    let (stopped, needed) = game.mine().cage_fraction();
    assert_eq!((stopped, needed), (needed, HOIST_TUNING.travel_ticks));
    assert!(game.mine().cage_is_here());
    assert_eq!(game.mine().prompt(), Some("STEP INTO THE CAGE"));
    game.press(&[BACK]);
    game.wait(60);
    assert_eq!(game.mine().outcome(), Outcome::Escaped);

    let mut late = Game::beside_the_lift();
    late.wait(u64::from(START_FUEL) - 400 - late.runner.tick());
    late.press(&[Command::Use]);
    late.wait(600);
    let (stopped, _) = late.mine().cage_fraction();
    assert!((250..300).contains(&stopped), "{stopped}");
    late.wait(300);
    assert_eq!(late.mine().cage_fraction().0, stopped);
}

const MONSTER_FROM_THE_CRANK: &str = "#############\n#GSL#########\n##.........M#\n#############\n";
const HOLD: Command = Command::Hold(true);
const LET_GO: Command = Command::Hold(false);

#[test]
fn the_crank_brings_the_cage_with_no_fuel_loudly_and_slower_than_the_motor() {
    let mut game = Game::out_of_fuel_by_the_lift();
    game.take_the_crank();
    assert_eq!(game.heard(), [sounds::CRANK]);
    assert_eq!(game.loudest(), Some(CRANK_LOUDNESS));
    assert!(CRANK_LOUDNESS > RUN_LOUDNESS && CRANK_LOUDNESS >= monster::LOUD);
    assert!(game.mine().crank().turning);
    let whole = u64::from(HOIST_TUNING.travel_ticks * CRANK_TUNING.pull_ticks);
    assert!(whole >= 3 * u64::from(HOIST_TUNING.travel_ticks));
    game.wait(whole - 2);
    assert!(!game.mine().cage_is_here() && !game.mine().lamps_powered());
    game.wait(1);
    assert!(game.mine().cage_is_here());
    assert!(game.heard().contains(&sounds::CAGE_LANDS));
    assert!(!game.mine().hoist().called);
    game.wait(1);
    assert!(!game.mine().crank().turning);
    game.press(&[LET_GO, AHEAD]);
    game.wait(60);
    assert_eq!(game.mine().outcome(), Outcome::Escaped);
}

#[test]
fn letting_go_of_the_crank_or_stepping_away_keeps_what_was_done() {
    let mut game = Game::out_of_fuel_by_the_lift();
    game.take_the_crank();
    game.wait(299);
    assert_eq!(game.mine().cage_fraction().0, 100);
    assert!(game.mine().cage_is_coming());
    game.press(&[ASIDE]);
    assert!(!game.mine().crank().turning);
    game.wait(20);
    game.press(&[LET_GO, STOP]);
    game.wait(300);
    assert_eq!(game.mine().cage_fraction().0, 100);
    game.take_the_crank();
    game.wait(29);
    assert_eq!(game.mine().cage_fraction().0, 110);
}

#[test]
fn the_crank_is_dead_while_the_motor_has_power() {
    let mut game = Game::beside_the_lift();
    assert!(game.mine().lamps_powered());
    game.press(&[HOLD]);
    game.wait(100);
    assert_eq!(game.mine().crank().turned, 0);
    assert_eq!(game.mine().cage_fraction().0, 0);
}

#[test]
fn turning_the_crank_draws_the_monster_and_shuts_it_out_of_the_shaft() {
    let mut game = Game::on(MONSTER_FROM_THE_CRANK);
    game.press(&[Command::Use, EAST, AHEAD]);
    game.wait(9);
    game.press(&[STOP]);
    assert!(!game.mine().lamps_powered() && game.mine().at_the_crank());
    let shaft = game.mine().grid().marked(LIFT)[0];
    assert!(!game.mine().hunting_ground().blocks_walking(shaft));
    game.take_the_crank();
    let monster: Monster = *game.mine().get(game.mine().monster());
    assert_eq!(monster.mode, Mode::Investigate);
    game.wait(4);
    assert!(game.mine().hunting_ground().blocks_walking(shaft));
}

#[test]
fn no_run_can_reach_the_cage_on_the_fuel_the_generator_starts_with() {
    let grid = Grid::mine();
    let ground = grid.hunting_ground();
    let from = grid.start_tile(Start::Underground);
    let steps = ground.path(from, grid.marked(LIFT)[0]).unwrap().len() as u32 - 2;
    let run = steps * TILE_CM as u32 * 100 / 750 * 7 / 10;
    let strokes = HOIST_TUNING.strokes.last().unwrap().0;
    assert!(run + strokes + HOIST_TUNING.travel_ticks > START_FUEL + 300);
}

#[test]
fn a_patrolling_monster_stays_out_of_lamp_light_and_ignores_quiet_noise() {
    let grid = Grid::parse(DARK_AND_LIT).unwrap();
    let lit = power::lit_tiles(&grid);
    assert!(!lit.is_empty());
    let mut game = Game::on(DARK_AND_LIT);
    for _ in 0..u64::from(START_FUEL) - 1 {
        game.wait(1);
        let at = game.mine().location(game.mine().monster());
        let monster: Monster = *game.mine().get(game.mine().monster());
        if monster.mode == Mode::Patrol && !monster.drawn {
            assert!(!lit.contains(&grid.tile_at(at.x, at.y)));
        }
        if game.mine().outcome() != Outcome::Playing {
            break;
        }
    }
}

#[test]
fn power_decides_whether_a_quiet_noise_draws_the_monster() {
    const APART: &str = "#########\n#S......#\n#####.###\n#M......#\n#G###L###\n#########\n";
    let after_the_lamp_hiss = |wait: u64| {
        let mut game = Game::on(APART);
        game.wait(wait);
        game.press(&[Command::Lamp]);
        game.wait(31);
        let monster: Monster = *game.mine().get(game.mine().monster());
        (game.mine().lamps_powered(), monster.mode)
    };
    assert_eq!(after_the_lamp_hiss(0), (true, Mode::Patrol));
    assert_eq!(
        after_the_lamp_hiss(u64::from(START_FUEL)),
        (false, Mode::Investigate)
    );
}

#[test]
fn starting_the_generator_draws_the_monster_to_it() {
    const APART: &str = "#########\n#S......#\n#G###.###\n#......M#\n#####L###\n#########\n";
    let mut game = Game::on(APART);
    game.press(&[Command::Use]);
    assert!(!game.mine().lamps_powered());
    assert_eq!(game.loudest(), None);
    game.press(&[Command::Use]);
    assert!(game.mine().lamps_powered());
    assert_eq!(game.loudest(), Some(GENERATOR_START_LOUDNESS));
    let monster: Monster = *game.mine().get(game.mine().monster());
    assert_eq!(monster.mode, Mode::Investigate);
    assert!(monster.drawn);
}

#[test]
fn handling_cans_and_the_lamp_makes_noise_quiet_medium_quiet() {
    assert!(CLICK_LOUDNESS < PICKUP_LOUDNESS && PICKUP_LOUDNESS < POUR_LOUDNESS);
    assert!(POUR_LOUDNESS < RUN_LOUDNESS);
    let mut game = Game::on(ENGINE_BESIDE_LIFT);
    game.press(&[Command::Lamp]);
    assert_eq!(game.loudest(), Some(CLICK_LOUDNESS));
    game.press(&[Command::Lamp, WEST, AHEAD]);
    game.wait(39);
    game.press(&[STOP, Command::Use]);
    assert_eq!(game.loudest(), Some(PICKUP_LOUDNESS));
    game.press(&[BACK]);
    game.wait(39);
    game.press(&[STOP, Command::Use]);
    assert_eq!(game.loudest(), Some(POUR_LOUDNESS));
}

#[test]
fn the_lamp_runs_down_goes_dark_and_winding_it_is_loud_and_stops_running() {
    let mut game = Game::on(SEALED);
    game.press(&[Command::Lamp]);
    let dark = game.loops() - 1;
    game.wait(u64::from(LAMP_CHARGE_TICKS));
    assert_eq!(game.mine().lamp_charge(), (0, LAMP_CHARGE_TICKS));
    assert!(!game.mine().lamp_shining());
    assert!(game.loops() <= dark);
    assert!(!game.mine().player_lit());
    game.press(&[Command::Run(true), Command::Wind(true)]);
    assert!(!game.player().sprinting());
    assert_eq!(game.loudest(), Some(WIND_LOUDNESS));
    assert!(game.heard().contains(&sounds::WIND_RATCHET));
    assert!(game.mine().lamp_shining());
    game.wait(u64::from(LAMP_CHARGE_TICKS / (LAMP_WIND_PER_TICK - 1)) + 2);
    assert_eq!(game.mine().lamp_charge().0 + 1, LAMP_CHARGE_TICKS);
    game.press(&[Command::Wind(false)]);
    assert!(game.player().sprinting());
}

#[test]
fn the_tank_is_read_as_a_fraction_and_a_flicker_stage() {
    let stage = |fuel| {
        power::flicker(Generator {
            running: true,
            fuel,
        })
    };
    assert_eq!(stage(FLICKER_RARE_TICKS + 1), Flicker::Steady);
    assert_eq!(stage(FLICKER_RARE_TICKS), Flicker::Rare);
    assert_eq!(stage(FLICKER_HEAVY_TICKS + 1), Flicker::Rare);
    assert_eq!(stage(FLICKER_HEAVY_TICKS), Flicker::Heavy);
    let game = Game::on(SEALED);
    assert_eq!(game.mine().fuel_fraction(), (START_FUEL, MAX_FUEL));
    assert_eq!(game.mine().flicker_stage(), Flicker::Rare);
}

const DEAD_END: &str = "\
#########
#S......#
#.......#
#.F...M.#
#.G...L.#
#########
";

#[test]
fn the_glow_gives_the_bearer_away_and_the_beam_only_what_it_falls_on() {
    let grid = Grid::parse(DEAD_END).unwrap();
    let lantern = |light, yaw| Lantern {
        light,
        at: grid.centre(Tile::new(1, 1)),
        yaw,
        pitch: 0,
    };
    let east = grid.centre(Tile::new(1, 1 + 600 / TILE_CM));
    let away = [0, 9_000, 18_000, 27_000];
    let lit = |light, height| away.map(|yaw| lantern(light, yaw).lights(&grid, east, height));
    assert_eq!(lit(None, 100), [false; 4]);
    assert_eq!(lit(Some(Light::Glow), 100), [true; 4]);
    let beam = lit(Some(Light::Beam), 100);
    assert_eq!(beam.iter().filter(|lit| **lit).count(), 1);
    assert_eq!(beam, away.map(|yaw| yaw == 9_000));
    assert!(lantern(Some(Light::Glow), 0).lights_its_bearer());
    assert!(!lantern(Some(Light::Beam), 0).lights_its_bearer());
}

#[test]
fn the_shutter_turns_with_a_click_and_moves_over_a_quarter_of_a_second() {
    let mut game = Game::on(SEALED);
    assert!(game.mine().get::<Lamp>(game.mine().player()).shut);
    let before = game.runner.state_hash();
    game.press(&[Command::Shutter]);
    assert_ne!(before, game.runner.state_hash());
    assert!(game.heard().contains(&sounds::LAMP_SHUTTER));
    let part = |game: &Game| game.mine().get::<Lamp>(game.mine().player()).shut_part();
    assert!(part(&game) > 0.5);
    game.wait(u64::from(SHUTTER_TICKS));
    assert_eq!(part(&game), 0.0);
    assert!(!game.mine().player_lit());
    game.press(&[Command::Lamp]);
    assert!(game.mine().player_lit());
    game.press(&[Command::Shutter]);
    assert!(!game.mine().player_lit());
    assert!(game.mine().lamp_shining());
}
