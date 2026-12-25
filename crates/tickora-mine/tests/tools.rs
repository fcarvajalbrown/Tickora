use tickora_core::fx::Fx;
use tickora_core::input::InputLog;
use tickora_core::noise::Noise;
use tickora_core::rng::Rng;
use tickora_core::sim::Runner;
use tickora_mine::component::{Collapse, Prop};
use tickora_mine::power::START_FUEL;
use tickora_mine::{Command, Grid, Mine, Outcome, PROP_LOUDNESS, WEAK_WARNING_TICKS};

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

    fn row_and_column(&self) -> (i32, i32) {
        let at = self.mine().location(self.mine().player());
        let tile = self.mine().grid().tile_at(at.x, at.y);
        (tile.row, tile.column)
    }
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
    game.wait(150);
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
    let layout = CRACKED.replace("STw...LG", "ST...LG#");
    let mut game = Game::on(
        &layout
            .replace("#######.##", "#####.####")
            .replace("######.#", "########"),
    );
    game.press(&[EAST, AHEAD]);
    game.wait(74);
    game.press(&[STOP, Command::Use, AHEAD]);
    assert!(game.mine().has_prop());
    game.wait(300);
    game.press(&[STOP]);
    game.wait(u64::from(START_FUEL));
    assert!(game.mine().at_the_crank() && game.mine().has_prop());
    game.press(&[Command::Hold(true)]);
    assert!(!game.mine().has_prop());
    game.wait(90);
    assert!(game.mine().crank().turning);
}

#[test]
fn a_prop_is_dropped_even_when_the_hands_were_ready_before_the_lift() {
    let mut game = Game::on("##########\n#ST..LG###\n#######.##\n#M######.#\n##########\n");
    game.press(&[EAST, AHEAD]);
    game.wait(74);
    game.press(&[STOP, Command::Use]);
    assert!(game.mine().has_prop());
    game.wait(u64::from(START_FUEL));
    game.press(&[Command::Hold(true), AHEAD]);
    assert!(game.mine().has_prop() && !game.mine().crank().turning);
    game.wait(150);
    game.press(&[STOP]);
    game.wait(90);
    let mine = game.mine();
    assert!(mine.crank().turning && !mine.has_prop());
    assert_eq!(mine.world().query::<Prop>().len(), 1);
}
