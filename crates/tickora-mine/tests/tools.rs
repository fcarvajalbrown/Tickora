use tickora_audio::component::PlaySound;
use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Noise;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::component::{Collapse, Pickaxe, Prop};
use tickora_mine::grid::{PICKAXE, WEAK_WALL};
use tickora_mine::power::BREACH_TUNING;
use tickora_mine::{
    Command, FuelCan, Grid, LUMP_LIMIT, LUMP_LOUDNESS, Mine, Mode, Monster, Outcome, PROP_LOUDNESS,
    RUN_LOUDNESS, STRIKE_LOUDNESS, Start, Tile, Tools, WALL_LOUDNESS, WEAK_WARNING_TICKS, sounds,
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
const HOLD: Command = Command::Hold(true);
const LET_GO: Command = Command::Hold(false);
const STORE: &str = "#########\n#SpWs#LG#\n#####..##\n#M#######\n#########\n";
const OVERHEARD: &str = "#########\n#SpWs#LG#\n#.###..##\n#......M#\n#########\n";

const CRACKED: &str = "##########\n#STw...LG#\n#######.##\n#M######.#\n##########\n";
const HELD: &str = "##########\n#SP....LG#\n#######.##\n#M######.#\n##########\n";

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

    fn armed(layout: &str) -> Game {
        let mut game = Game::on(layout);
        game.press(&[EAST, AHEAD]);
        game.wait(74);
        game.press(&[STOP, Command::Use]);
        assert!(game.mine().has_pickaxe());
        game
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

    fn loudest(&self) -> Option<Fx> {
        let noises = self.mine().world().query::<Noise>();
        noises.into_iter().map(|(_, noise)| noise.loudness).max()
    }

    fn heard(&self, sound: &str) -> bool {
        let id = sounds::sound_bank().id(sound).unwrap();
        let plays = self.mine().world().query::<PlaySound>();
        plays.into_iter().any(|(_, play)| play.sound == id)
    }

    fn row_and_column(&self) -> (i32, i32) {
        let at = self.mine().location(self.mine().player());
        let tile = self.mine().grid().tile_at(at.x, at.y);
        (tile.row, tile.column)
    }
}

#[test]
fn the_wall_says_what_it_needs_and_only_a_pickaxe_breaks_it() {
    let mut game = Game::on(STORE);
    game.press(&[EAST, AHEAD]);
    game.wait(74);
    game.press(&[STOP]);
    assert_eq!(game.mine().prompt(), Some("E  TAKE THE PICKAXE"));
    let mut bare = Game::on(&STORE.replace('p', "."));
    bare.press(&[EAST, AHEAD]);
    bare.wait(74);
    bare.press(&[STOP, HOLD]);
    let needs = Some("FUEL BEHIND THIS WALL, IT NEEDS A PICKAXE");
    assert_eq!(bare.mine().prompt(), needs);
    bare.wait(600);
    assert!(bare.mine().walls().all(|wall| wall.blows == 0));
    game.press(&[Command::Use]);
    assert_eq!(
        game.mine().prompt(),
        Some("HOLD E  BREAK THE WALL, IT IS LOUD")
    );
    assert!(game.mine().world().query::<Pickaxe>().is_empty());
}

#[test]
fn each_blow_is_loud_and_the_last_one_opens_the_store() {
    let mut game = Game::armed(STORE);
    let wall = game.mine().grid().marked(WEAK_WALL)[0];
    assert!(game.mine().hunting_ground().blocks_walking(wall));
    game.press(&[HOLD]);
    let mut blows = 0;
    while !game.mine().walls().all(|wall| wall.broken) {
        game.wait(1);
        assert!(game.runner.tick() < 1_000);
        if game.heard(sounds::PICK_STRIKE) {
            blows += 1;
            assert_eq!(game.loudest(), Some(STRIKE_LOUDNESS));
        }
    }
    assert_eq!(blows, BREACH_TUNING.blows - 1);
    assert!(game.heard(sounds::WALL_BREAKS));
    assert_eq!(game.loudest(), Some(WALL_LOUDNESS));
    assert!(RUN_LOUDNESS < STRIKE_LOUDNESS && STRIKE_LOUDNESS < WALL_LOUDNESS);
    assert!(!game.mine().hunting_ground().blocks_walking(wall));
    game.press(&[LET_GO, AHEAD]);
    game.wait(150);
    game.press(&[STOP]);
    assert_eq!(game.row_and_column(), (1, 4));
    assert_eq!(game.mine().prompt(), Some("E  PICK UP FUEL"));
    assert_eq!(game.mine().world().query::<FuelCan>().len(), 2);
}

#[test]
fn walking_off_or_letting_go_keeps_the_blows_already_struck() {
    let mut game = Game::armed(STORE);
    game.press(&[HOLD]);
    game.wait(u64::from(BREACH_TUNING.swing_ticks) * 2);
    let blows = |game: &Game| game.mine().walls().next().unwrap().blows;
    assert_eq!(blows(&game), 2);
    game.press(&[AHEAD]);
    game.wait(100);
    assert_eq!(blows(&game), 2);
    game.press(&[STOP]);
    game.wait(u64::from(BREACH_TUNING.swing_ticks));
    assert_eq!(blows(&game), 3);
}

#[test]
fn the_first_blow_brings_the_monster() {
    let mut game = Game::armed(OVERHEARD);
    game.press(&[HOLD]);
    game.wait(u64::from(BREACH_TUNING.strike_at));
    let monster: &Monster = game.mine().get(game.mine().monster());
    assert_eq!(monster.mode, Mode::Investigate);
}

#[test]
fn a_restart_mends_the_wall_and_puts_the_pickaxe_back() {
    let mut game = Game::armed(STORE);
    game.press(&[HOLD]);
    game.wait(400);
    assert!(game.mine().walls().all(|wall| wall.broken));
    game.press(&[Command::Restart]);
    assert!(
        game.mine()
            .walls()
            .all(|wall| !wall.broken && wall.blows == 0)
    );
    assert!(!game.mine().has_pickaxe());
    assert_eq!(game.mine().world().query::<Pickaxe>().len(), 1);
}

#[test]
fn a_mine_without_the_pickaxe_has_no_trace_of_it() {
    let mine = Mine::supplied(3, Start::Underground, Tools::NONE);
    assert!(mine.world().query::<Pickaxe>().is_empty());
    assert_eq!(mine.walls().count(), 0);
    assert!(mine.world().query::<Prop>().is_empty());
    assert!(!mine.roofs().any(Collapse::is_propped));
    let whole = Mine::supplied(3, Start::Underground, Tools::ALL);
    assert_eq!(whole.outcome(), Outcome::Playing);
    let cans = |mine: &Mine| mine.world().query::<FuelCan>().len();
    assert_eq!(cans(&whole), cans(&mine) + 2);
    let tile: Tile = whole.grid().marked(PICKAXE)[0];
    assert!(!mine.grid().has_mark(tile, PICKAXE));
}

impl Game {
    fn laden() -> Game {
        let mut game = Game::on(CRACKED);
        game.press(&[EAST, AHEAD]);
        game.wait(74);
        game.press(&[STOP]);
        assert_eq!(game.mine().prompt(), Some("E  TAKE THE PROP"));
        game.press(&[Command::Use]);
        assert!(game.mine().has_prop());
        game
    }

    fn roof(&self) -> Collapse {
        *self.mine().roofs().next().unwrap()
    }
}

#[test]
fn a_prop_holds_the_roof_and_the_player_may_run_under_it() {
    let mut game = Game::laden();
    assert_eq!(game.mine().prompt(), Some("E  PROP THE ROOF"));
    game.press(&[Command::Use]);
    assert!(game.roof().is_propped() && !game.mine().has_prop());
    assert_eq!(game.loudest(), Some(PROP_LOUDNESS));
    game.press(&[AHEAD, Command::Run(true)]);
    game.wait(200);
    assert!(game.roof().is_propped());
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    assert!(game.row_and_column().1 > 4);
}

#[test]
fn a_prop_stops_a_roof_that_is_already_coming_down() {
    let mut game = Game::on(&CRACKED.replace("STw", "SwT"));
    game.press(&[EAST, AHEAD]);
    game.wait(150);
    game.press(&[STOP, Command::Use]);
    assert!(game.mine().has_prop());
    game.press(&[
        Command::Look {
            yaw: 18_000,
            pitch: 0,
        },
        AHEAD,
    ]);
    game.wait(44);
    game.press(&[Command::Run(true)]);
    assert!(!game.mine().has_prop());
    assert!(game.roof().is_cracking());
    assert_eq!(game.mine().world().query::<Prop>().len(), 1);
    game.press(&[STOP, Command::Run(false)]);
    assert_eq!(game.mine().prompt(), Some("THE ROOF IS COMING DOWN"));
    game.press(&[Command::Use]);
    assert_eq!(game.mine().prompt(), Some("E  PROP THE ROOF"));
    game.press(&[Command::Use]);
    assert!(game.roof().is_propped());
    game.wait(u64::from(WEAK_WARNING_TICKS) * 2);
    assert!(!game.roof().is_fallen());
}

#[test]
fn knocking_the_prop_out_drops_the_roof_behind_the_player() {
    let mut game = Game::on(HELD);
    game.press(&[EAST, AHEAD]);
    game.wait(110);
    game.press(&[STOP]);
    assert_eq!(
        game.mine().prompt(),
        Some("E  KNOCK THE PROP OUT, THE ROOF FALLS")
    );
    game.press(&[Command::Use, AHEAD]);
    assert_eq!(game.loudest(), Some(PROP_LOUDNESS));
    assert!(game.roof().is_cracking());
    game.wait(100);
    assert!(game.roof().is_fallen());
    assert_eq!(game.mine().outcome(), Outcome::Playing);
    assert!(
        game.mine()
            .hunting_ground()
            .blocks_walking(game.roof().tile)
    );
}

#[test]
fn working_with_both_hands_puts_the_prop_down() {
    let mut game =
        Game::on("##########\n#pT.Ws#LG#\n#S####..##\n##########\n#M########\n##########\n");
    game.press(&[AHEAD]);
    game.wait(74);
    game.press(&[STOP, Command::Use]);
    game.press(&[EAST, AHEAD]);
    game.wait(74);
    game.press(&[STOP, Command::Use]);
    assert!(game.mine().has_prop());
    game.press(&[AHEAD]);
    game.wait(74);
    game.press(&[STOP]);
    assert_eq!(
        game.mine().prompt(),
        Some("HOLD E  BREAK THE WALL, IT IS LOUD")
    );
    game.press(&[HOLD]);
    assert!(!game.mine().has_prop());
    game.wait(400);
    assert!(game.mine().walls().all(|wall| wall.broken));
}

const COAL: &str =
    "##############\n#Su.......LG.#\n#########.####\n#########...M#\n##############\n";

#[test]
fn a_thrown_lump_is_heard_where_it_lands_and_not_where_the_player_stands() {
    let mut game = Game::on(COAL);
    game.press(&[Command::Throw]);
    assert_eq!(game.mine().belt().throwing, 0);
    game.press(&[EAST, AHEAD]);
    game.wait(74);
    game.press(&[STOP]);
    assert_eq!(game.mine().prompt(), Some("E  TAKE COAL TO THROW WITH G"));
    game.press(&[Command::Use]);
    assert_eq!(game.mine().lumps(), LUMP_LIMIT);
    let stood = game.row_and_column();
    game.press(&[Command::Throw]);
    let mut landed = None;
    for _ in 0..200 {
        game.wait(1);
        if game.heard(sounds::COAL_LANDS) {
            landed = Some(game.mine().thrown()[0].1);
            break;
        }
    }
    let landed = landed.expect("the lump lands");
    assert_eq!(game.loudest(), Some(LUMP_LOUDNESS));
    assert_eq!(game.mine().lumps(), LUMP_LIMIT - 1);
    assert_eq!(game.row_and_column(), stood);
    let tile = game.mine().grid().tile_at(landed.x, landed.y);
    assert!(tile.column >= stood.1 + 3, "{tile:?}");
    let monster: &Monster = game.mine().get(game.mine().monster());
    assert_eq!(monster.mode, Mode::Investigate);
    assert_eq!(monster.target, tile);
    game.wait(620);
    assert!(game.mine().thrown().is_empty());
}

#[test]
fn a_throw_waits_for_the_last_one_and_for_free_hands() {
    let mut game =
        Game::on("##########\n#SuT...LG#\n#######.##\n##########\n#M########\n##########\n");
    game.press(&[EAST, AHEAD]);
    game.wait(74);
    game.press(&[STOP, Command::Use]);
    game.press(&[Command::Throw, Command::Throw]);
    game.wait(10);
    game.press(&[Command::Throw]);
    game.wait(40);
    assert_eq!(game.mine().lumps(), LUMP_LIMIT - 1);
    game.press(&[AHEAD]);
    game.wait(74);
    game.press(&[STOP, Command::Use]);
    assert!(game.mine().has_prop());
    game.press(&[Command::Throw]);
    game.wait(40);
    assert_eq!(game.mine().lumps(), LUMP_LIMIT - 1);
}
